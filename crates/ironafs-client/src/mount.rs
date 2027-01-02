// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The serial request and submission boundary of an uncached read-only mount.

use core::{fmt, net::Ipv4Addr, time::Duration};

use ironafs_proto::{FileId, ObjectKind};
use ironafs_time::{Deadline, Rng, WatchRef};
use ironafs_vfs::{
    AccessMask, Attestation, BindingId, ByteRange, CallerCap, Completion, ContextId, Cookie,
    CredentialGeneration, Envelope, HandleCap, IgnoredExtensions, Ingress, ListingBudget, Mint,
    Name, NodeId, NodeKind, Open, RequestId, VfsError,
};

use crate::{
    Datagram, IdleStep, ListingRequest, Owner, OwnerStop,
    mount_tables::{MountTables, ReplyReservation},
};

mod error;
mod operations;
#[cfg(test)]
mod tests;

pub use crate::mount_tables::handles::HandleKind;

use error::{lasting_refusal, listing_error};
use operations::{Operations, ReadFence};

const REQUEST_TIME: Duration = Duration::from_secs(20);

/// One decoded request and the capability presented for it.
#[derive(Debug)]
pub enum MountRequest<'a> {
    /// Looks up a name in a directory.
    Lookup {
        caller: &'a CallerCap,
        parent: NodeId,
        name: Name,
    },
    /// Reads attributes by node id.
    GetAttributes { caller: &'a CallerCap, node: NodeId },
    /// Checks the requested access by node id.
    Access {
        caller: &'a CallerCap,
        node: NodeId,
        mask: AccessMask,
    },
    /// Opens a regular file.
    Open { caller: &'a CallerCap, open: Open },
    /// Opens a directory.
    OpenDirectory { caller: &'a CallerCap, node: NodeId },
    /// Requests a link target.
    ReadLink { caller: &'a CallerCap, node: NodeId },
    /// Reads attributes through an open.
    GetInformation { handle: &'a HandleCap, node: NodeId },
    /// Reads bytes through an open file.
    Read {
        handle: &'a HandleCap,
        node: NodeId,
        range: ByteRange,
    },
    /// Reads a page through an open directory.
    ReadDirectory {
        handle: &'a HandleCap,
        node: NodeId,
        cookie: Cookie,
        budget: ListingBudget,
    },
}

/// The encoded reply the driver holds for its submission check.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HeldReply {
    /// The original completion, including a refusal from the runner.
    Answer,
    /// An error supplied in place of the completion, or for failed attestation.
    Error,
}

/// What the driver could deliver of the runner's completion.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettledReply {
    /// The driver wrote the complete reply.
    Accepted {
        /// The number of directory records encoded, or zero for other replies.
        entries: usize,
    },
    /// The completion was replaced or the device did not accept the whole reply.
    NotAccepted,
}

/// The fixed volume, endpoints and authority of one mount.
pub struct MountConfig<'a> {
    /// Base volume name, in wire octets.
    pub volume: &'a [u8],
    /// The configured volume-location server.
    pub location: Ipv4Addr,
    /// Whether all configured volume-location servers are on loopback.
    pub location_loopback_only: bool,
    /// The only file-service addresses the mount may use.
    pub file_addresses: &'a [Ipv4Addr],
    /// The binding that owns these nodes and handles.
    pub binding: BindingId,
    /// The anonymous credential context.
    pub context: ContextId,
    /// The mount's sole credential generation.
    pub generation: CredentialGeneration,
    /// The nonzero uid permitted to make caller operations.
    pub permitted_uid: u32,
}

/// Shutdown verdict and the error, if any, for the request still in hand.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MountStopped {
    /// The first owner cause at the highest observed precedence.
    pub cause: Option<OwnerStop>,
    /// The owner shut down with no veto or terminal fault.
    pub closing_clean: bool,
    /// The error for an ordinary unfinished request.
    pub error: Option<VfsError>,
}

/// Drives one read-only request through prepare, check and settlement.
pub struct MountRunner<'a, 'owner, D: Datagram> {
    owner: &'a mut Owner<'owner, D>,
    config: MountConfig<'a>,
    second_volume: Option<&'a [u8]>,
    mint: Mint,
    random: &'a dyn Rng,
    cancel: WatchRef,
    tables: MountTables,
    request: Option<ActiveRequest>,
    stop: bool,
    settlement_failed: bool,
    stopped: Option<MountStopped>,
}

struct ActiveRequest {
    id: RequestId,
    // Overflow still owes TimedOut, including through Closing.
    deadline: Option<Deadline>,
    stage: Stage,
    check: Option<ReadFence>,
    reservation: Option<ReplyReservation>,
    page: Option<Vec<FileId>>,
    stop_deadline: Option<Result<(), VfsError>>,
}

impl ActiveRequest {
    fn take_kind_prefix(&mut self, count: usize) -> Result<Vec<FileId>, VfsError> {
        if !matches!(self.stage, Stage::Answered { .. })
            || count == 0
            || self.page.as_ref().is_none_or(|ids| count > ids.len())
        {
            return Err(VfsError::Protocol);
        }
        let mut ids = self.page.take().ok_or(VfsError::Protocol)?;
        ids.truncate(count);
        Ok(ids)
    }
}

/// Only a checked original reply can record a reservation.
enum Stage {
    Arrived,
    Attested,
    AttestationFailed,
    Answered { local_refusal: bool },
    CheckedAnswer,
    CheckedReplacement,
    CheckStopped,
    Settled,
}

impl<'a, 'owner, D: Datagram> MountRunner<'a, 'owner, D> {
    /// Verifies the named read/write volume's root and attaches its file id.
    ///
    /// Supply an owner for the same fixed anonymous policy and allowed endpoints,
    /// and a request cancellation watch. With idle service, the owner has a
    /// separate stop watch. Call [`Self::stop`] before the last owed write in
    /// that mode. In blocking mode, drop the runner and close the owner after
    /// serving.
    ///
    /// # Errors
    ///
    /// Refuses unavailable roots, non-directories, call failures and failed fences.
    pub fn start(
        owner: &'a mut Owner<'owner, D>,
        config: MountConfig<'a>,
        mint: Mint,
        random: &'a dyn Rng,
        cancel: WatchRef,
    ) -> Result<Self, VfsError> {
        Self::start_mount::<false>(owner, config, None, mint, random, cancel)
    }

    /// Qualifies two read/write volumes under one startup deadline and attaches
    /// the root of the first. Supply a single allowed file-service address.
    ///
    /// The runner keeps both names and the binding root's file id. As with
    /// [`Self::start`], drop the runner after serving and close the owner.
    ///
    /// # Errors
    ///
    /// Refuses bad names, disqualified locations, unavailable or wrong-kind
    /// roots, call failures and failed startup fences.
    pub fn start_two_volumes(
        owner: &'a mut Owner<'owner, D>,
        config: MountConfig<'a>,
        second: &'a [u8],
        mint: Mint,
        random: &'a dyn Rng,
        cancel: WatchRef,
    ) -> Result<Self, VfsError> {
        Self::start_mount::<false>(owner, config, Some(second), mint, random, cancel)
    }

    /// Starts the fixed-name route trial. Supply one or two configured names in
    /// binding order, a process-unique owner number and a canonical cell ID.
    ///
    /// # Errors
    ///
    /// Refuses unsupported geometry or missing idle, budget, policy or
    /// transport prerequisites, and propagates startup failures.
    pub fn start_routes(
        owner: &'a mut Owner<'owner, D>,
        config: MountConfig<'a>,
        names: &'owner [&'owner str],
        identity: (u64, u64),
        mint: Mint,
        random: &'a dyn Rng,
        cancel: WatchRef,
    ) -> Result<Self, VfsError> {
        Self::start_trial::<false>(owner, config, names, identity, mint, random, cancel)
    }

    /// Starts the combined idle-service lab trial for its one configured name.
    /// The identity supplies the process-unique owner and canonical cell number.
    ///
    /// # Errors
    ///
    /// Refuses unsupported geometry or missing idle, budget, policy or
    /// transport prerequisites, and closes on failed startup after binding.
    pub fn start_combined(
        owner: &'a mut Owner<'owner, D>,
        config: MountConfig<'a>,
        names: &'owner [&'owner str; 1],
        identity: (u64, u64),
        mint: Mint,
        random: &'a dyn Rng,
        cancel: WatchRef,
    ) -> Result<Self, VfsError> {
        Self::start_trial::<true>(owner, config, names, identity, mint, random, cancel)
    }

    /// Starts the selected fixed-name trial through the common startup fence.
    pub(crate) fn start_trial<const COMBINED: bool>(
        owner: &'a mut Owner<'owner, D>,
        config: MountConfig<'a>,
        names: &'owner [&'owner str],
        identity: (u64, u64),
        mint: Mint,
        random: &'a dyn Rng,
        cancel: WatchRef,
    ) -> Result<Self, VfsError> {
        owner.bind_routes::<COMBINED>(&config, names, identity)?;
        // A present slice selects the ledger. No valid second name is empty.
        let second = names.get(1).map_or(&[][..], |name| name.as_bytes());
        let runner =
            Self::start_mount::<COMBINED>(owner, config, Some(second), mint, random, cancel)?;
        let root = runner.tables.node(runner.root())?;
        runner
            .owner
            .install_routes::<COMBINED>(root)
            .inspect_err(|_| {
                if COMBINED {
                    close_failed_trial::<COMBINED, D>(runner.owner);
                }
            })?;
        Ok(runner)
    }

    fn start_mount<const COMBINED: bool>(
        owner: &'a mut Owner<'owner, D>,
        config: MountConfig<'a>,
        second_volume: Option<&'a [u8]>,
        mint: Mint,
        random: &'a dyn Rng,
        cancel: WatchRef,
    ) -> Result<Self, VfsError> {
        let root = Self::start_root::<COMBINED>(owner, &config, second_volume, &cancel)
            .inspect_err(|_| close_failed_trial::<COMBINED, D>(owner))?;
        let tables = MountTables::attach(
            config.binding,
            config.context,
            config.generation,
            root,
            config.permitted_uid,
        );
        Ok(Self {
            owner,
            config,
            second_volume,
            mint,
            random,
            cancel,
            tables,
            request: None,
            stop: false,
            settlement_failed: false,
            stopped: None,
        })
    }

    fn start_root<const COMBINED: bool>(
        owner: &mut Owner<'_, D>,
        config: &MountConfig<'_>,
        second_volume: Option<&[u8]>,
        cancel: &WatchRef,
    ) -> Result<FileId, VfsError> {
        let (ingress, deadline) = owner
            .mount_ingress(RequestId(0), cancel.clone(), REQUEST_TIME)
            .map_err(error::not_sent)?;
        if owner.stopped().is_some() {
            return Err(VfsError::Stale);
        }
        let deadline = deadline.ok_or(VfsError::TimedOut)?;
        let request = config.listing_request(deadline, ingress.cancel);
        if let Some(second) = second_volume {
            owner
                .start_crossing::<COMBINED>(&request, second)
                .map_err(listing_error)
        } else {
            Self::start_single(owner, &request)
        }
    }

    fn start_single(
        owner: &mut Owner<'_, D>,
        request: &ListingRequest<'_>,
    ) -> Result<FileId, VfsError> {
        let read = owner.prepare_mount_status(
            request,
            None,
            crate::owner::CrossingOperation::Status,
            |_| Ok(()),
        );
        let (answer, check) = match read {
            Ok(read) => read.into_unchecked_parts(),
            Err(error) => {
                owner
                    .claim_deadline(request.deadline)
                    .map_err(error::publish_error)?;
                return Err(listing_error(error.error));
            }
        };
        owner
            .check_read(check)
            .map_err(|error| listing_error(error.error))?;
        let root = answer.map_err(|error| listing_error(error.error))?.value;
        if root.1.kind() != ObjectKind::Directory {
            return Err(operations::wrong_directory_kind(root.1.kind()));
        }
        Ok(root.0)
    }

    /// Returns the node held by the mount itself.
    #[must_use]
    pub const fn root(&self) -> NodeId {
        MountTables::root()
    }

    /// Records the arrival and holds the request's deadline through submission.
    ///
    /// # Errors
    ///
    /// Returns `TimedOut` when no deadline can be built, `Busy` if a request
    /// still occupies the slot, or `Stale` after the runner has stopped.
    /// After a successful arrival sample, an ordinary stop or overflow
    /// refuses work and leaves the request available for settlement.
    pub fn arrive(&mut self, id: RequestId) -> Result<Ingress, VfsError> {
        if self.stop || self.settlement_failed || self.stopped.is_some() {
            self.discard_request();
            return Err(VfsError::Stale);
        }
        if self.request.is_some() {
            self.discard_request();
            return Err(VfsError::Busy);
        }
        let (ingress, deadline) = self
            .owner
            .mount_ingress(id, self.cancel.clone(), REQUEST_TIME)
            .map_err(error::not_sent)?;
        let stopped = self.owner.stopped().is_some();
        self.request = Some(ActiveRequest {
            id,
            deadline,
            stage: if stopped || deadline.is_none() {
                Stage::CheckStopped
            } else {
                Stage::Arrived
            },
            check: None,
            reservation: None,
            page: None,
            stop_deadline: None,
        });
        match deadline {
            None => Err(VfsError::TimedOut),
            Some(_) if stopped => Err(VfsError::Interrupted),
            Some(_) => Ok(ingress),
        }
    }

    /// Attests the current request's caller.
    ///
    /// # Errors
    ///
    /// Refuses a request outside its attestation step, a uid outside this
    /// mount's policy, a nonce collision or a failed capability draw.
    pub fn attest(&mut self, who: Attestation) -> Result<CallerCap, VfsError> {
        let active = self.request.as_mut().ok_or(VfsError::Stale)?;
        if !matches!(active.stage, Stage::Arrived) {
            self.discard_request();
            return Err(VfsError::Stale);
        }
        let result = self
            .tables
            .attest(&self.mint, who, || operations::draw_nonce(self.random));
        active.stage = if result.is_ok() {
            Stage::Attested
        } else {
            Stage::AttestationFailed
        };
        result
    }

    /// Builds the completion and holds any read check and recording reservation.
    pub fn answer(&mut self, envelope: &Envelope, operation: MountRequest<'_>) -> Completion {
        let ignored_extensions =
            IgnoredExtensions::new(envelope.extensions.ignored_tags(&[])).unwrap_or_default();
        let outcome = (|| {
            let active = self.request.as_mut().ok_or(VfsError::TimedOut)?;
            if !matches!(active.stage, Stage::Arrived | Stage::Attested) {
                self.discard_request();
                return Err(VfsError::Stale);
            }
            let request = self.config.listing_request(
                active.deadline.ok_or(VfsError::TimedOut)?,
                self.cancel.clone(),
            );
            let (mut outcome, mut check, local) = if envelope.binding != self.config.binding
                || envelope.ingress.request != active.id
            {
                (Err(VfsError::Stale), None, true)
            } else if self.owner.mount_refused() {
                self.stop = true;
                (Err(VfsError::Stale), None, true)
            } else {
                let crossing = self
                    .second_volume
                    .map(|second| {
                        self.tables
                            .node(MountTables::root())
                            .map(|root| (root, second))
                    })
                    .transpose()?;
                let mut operations =
                    Operations::new(self.owner, &request, &self.mint, self.random, crossing);
                let outcome = operations.answer(&mut self.tables, &envelope.extensions, operation);
                self.stop |= operations.stop;
                let local = operations.check.local();
                let held = operations.check.hold(outcome, &mut self.tables);
                if matches!(held.0, Ok(ironafs_vfs::Reply::Listing(_))) {
                    active.page = operations.page;
                }
                (held.0, held.1, local)
            };
            match self.tables.reserve_reply(&outcome) {
                Ok(reservation) => active.reservation = reservation,
                Err(error) => {
                    let _ = self.tables.settle(None);
                    check = None;
                    outcome = Err(error);
                }
            }
            if check.is_none() {
                self.owner.discard_directory_work();
            }
            if !matches!(outcome, Ok(ironafs_vfs::Reply::DirectoryOpened(_))) {
                self.owner.finish_provisional_open(false);
            }
            if let Some(ReadFence::Crossing(proof, ..)) = &mut check {
                proof.bind_request(active.id);
            }
            active.check = check;
            active.stage = Stage::Answered {
                local_refusal: local && outcome.is_err(),
            };
            outcome
        })();
        self.record_refusal();
        Completion {
            outcome,
            ignored_extensions,
        }
    }

    /// Fills hints for the fitted prefix of the current directory page.
    ///
    /// # Errors
    ///
    /// Returns `Protocol` for a missing or consumed page, or an invalid count.
    /// Returns a local kind-call refusal for the driver to hold as an error.
    pub fn directory_kinds(&mut self, count: usize) -> Result<Vec<Option<NodeKind>>, VfsError> {
        let active = self.request.as_mut().ok_or(VfsError::Protocol)?;
        let deadline = active.deadline.ok_or(VfsError::Protocol)?;
        let ids = active.take_kind_prefix(count)?;
        let tickets = match active.check.as_ref().ok_or(VfsError::Protocol)? {
            ReadFence::Legacy(check) => check.kind_tickets(),
            ReadFence::Crossing(check, ..) => check.kind_tickets(),
        };
        let evidence = self.owner.page_evidence(tickets);
        let (kinds, refusal) = self
            .owner
            .page_kinds(&ids, evidence, deadline, &self.cancel);
        if let Some(cause) = refusal {
            return Err(error::not_sent(cause));
        }
        Ok(kinds)
    }

    /// Claims the deadline and checks a held answer immediately before writing.
    ///
    /// # Errors
    ///
    /// A failed check replaces the reply and discards its reservation. Each
    /// successful arrival allows only one check.
    pub fn check(&mut self, held: HeldReply) -> Result<(), VfsError> {
        self.check_held(held, false).0
    }

    fn check_held(
        &mut self,
        held: HeldReply,
        idle: bool,
    ) -> (Result<(), VfsError>, Option<OwnerStop>) {
        let result = self.validate_held(held, idle);
        let stopped = if idle || matches!(result, Err(VfsError::Stale | VfsError::TimedOut)) {
            self.stopped()
        } else {
            None
        };
        if let Some(active) = &mut self.request {
            if stopped.is_some() || !matches!(active.stage, Stage::CheckedAnswer) {
                let _ = self.tables.settle(None);
                self.owner.discard_directory_work();
            }
            if stopped.is_some() {
                active.stage = Stage::CheckStopped;
            }
        }
        (result, stopped)
    }

    fn validate_held(&mut self, held: HeldReply, idle: bool) -> Result<(), VfsError> {
        let active = self.request.as_mut().ok_or(VfsError::TimedOut)?;
        let deadline = active.deadline.ok_or(VfsError::TimedOut)?;
        let stage = core::mem::replace(&mut active.stage, Stage::CheckedReplacement);
        let check = active.check.take();
        let mut deadline_checked = false;
        let mut claim_time = false;
        let mut result = match (stage, held, check) {
            (Stage::Answered { .. }, HeldReply::Answer, Some(ReadFence::Legacy(check)))
                if idle || !(self.stop || self.owner.mount_refused()) =>
            {
                let result = self
                    .owner
                    .check_read_at(check, (!idle).then_some(deadline))
                    .map_err(|error| {
                        self.stop |= lasting_refusal(error.error);
                        listing_error(error.error)
                    });
                // An ordinary owner refusal can fence the drain before the
                // one-volume check gets to sample the original deadline.
                claim_time = !idle
                    && result == Err(VfsError::Stale)
                    && (self.stop || self.owner.mount_refused());
                result
            }
            (
                Stage::Answered { .. },
                HeldReply::Answer,
                Some(ReadFence::Crossing(check, decision, authority, finished)),
            ) => match (self.second_volume, self.config.file_addresses) {
                (Some(second), [address]) if check.matches_request(active.id) => {
                    let (opening, handle) = authority.context();
                    self.owner
                        .check_crossing(
                            check,
                            (deadline, &mut deadline_checked),
                            (self.config.volume, second),
                            *address,
                            &crate::owner::CrossingClaim {
                                decision,
                                opening,
                                handle,
                            },
                            || authority.reply_right(&self.tables, finished, active.reservation),
                        )
                        .map_err(|error| {
                            self.stop |= lasting_refusal(crate::ListingError::Publish(error));
                            error::publish_error(error)
                        })
                }
                _ => self
                    .owner
                    .claim_deadline(deadline)
                    .map_err(error::publish_error)
                    .and(Err(VfsError::Stale)),
            },
            (Stage::Answered { .. }, _, _)
            | (Stage::Arrived | Stage::Attested | Stage::AttestationFailed, HeldReply::Error, _) => {
                claim_time = true;
                Ok(())
            }
            (_, _, check) => {
                drop(check);
                self.discard_request();
                return Err(VfsError::Stale);
            }
        };
        if claim_time {
            result = self
                .owner
                .claim_deadline(deadline)
                .map_err(error::publish_error);
            deadline_checked = result.is_ok();
        }
        if !idle {
            self.stop |= self.owner.mount_refused();
            if self.stop {
                result = result.and(Err(VfsError::Stale));
            }
        }
        if result.is_ok() && held == HeldReply::Answer {
            result = self
                .tables
                .claim_page(active.reservation, self.owner.start_is_kept())
                .map(|reservation| {
                    active.reservation = reservation;
                    active.stage = Stage::CheckedAnswer;
                });
        }

        if result == Err(VfsError::TimedOut) {
            active.stop_deadline = Some(result);
        } else if deadline_checked {
            active.stop_deadline = Some(Ok(()));
        }
        self.record_refusal();
        result
    }

    /// Withdraws effective policy while the mount holds the owner.
    pub fn withdraw_policy(&mut self) {
        self.owner.close(crate::Close::Policy(None));
    }

    /// Checks a held reply in idle mode, turning once for a core-local refusal.
    ///
    /// # Errors
    ///
    /// Returns the observed stop if the reply cannot be claimed.
    pub fn check_idle(&mut self, held: HeldReply) -> Result<Option<VfsError>, OwnerStop> {
        if held == HeldReply::Answer
            && self.request.as_ref().is_some_and(|active| {
                matches!(
                    active.stage,
                    Stage::Answered {
                        local_refusal: true
                    }
                )
            })
        {
            self.turn();
        }
        let (verdict, stopped) = self.check_held(held, true);
        stopped.map_or_else(|| Ok(verdict.err()), Err)
    }

    /// Records only an original answer that passed its check and was accepted.
    pub fn settle(&mut self, reply: SettledReply) {
        let Some(active) = &mut self.request else {
            return;
        };
        match (core::mem::replace(&mut active.stage, Stage::Settled), reply) {
            (Stage::CheckedAnswer, SettledReply::Accepted { entries }) => {
                if self
                    .tables
                    .settle_answer(active.reservation, entries)
                    .is_err()
                {
                    self.owner.discard_directory_work();
                    self.settlement_failed = true;
                } else {
                    self.owner.finish_provisional_open(true);
                    self.settlement_failed |= !self.owner.settle_directory_fill(
                        active.reservation.is_some_and(ReplyReservation::is_page),
                    );
                }
            }
            // A written replacement also arrives as NotAccepted. The check
            // already dropped its reservation.
            (Stage::CheckedReplacement | Stage::CheckStopped, SettledReply::NotAccepted) => {}
            (Stage::Answered { .. } | Stage::CheckedAnswer, SettledReply::NotAccepted)
                if self.stopped.is_some() =>
            {
                let _ = self.tables.settle(None);
                self.owner.discard_directory_work();
            }
            _ => {
                self.discard_request();
                self.settlement_failed = true;
            }
        }
        self.owner.settle_crossing();
    }

    /// Drops node references without sampling time.
    pub fn forget(&mut self, node: NodeId, count: u64) {
        self.discard_request();
        self.tables.forget(node, count);
    }

    /// Releases a capability without sampling time.
    ///
    /// # Errors
    ///
    /// Returns `Stale` if a known handle belongs to another kind or node.
    pub fn release(
        &mut self,
        kind: HandleKind,
        node: NodeId,
        handle: &HandleCap,
    ) -> Result<(), VfsError> {
        self.discard_request();
        if let Some(id) = self.tables.release(kind, node, handle)?
            && kind == HandleKind::Directory
        {
            self.owner.release_directory_open(id);
        }
        Ok(())
    }

    /// Clears the request and caller slot. Returns true when serving must end.
    pub fn end(&mut self) -> bool {
        self.clear_request();
        self.owner.settle_crossing();
        self.owner.finish_serving_routes();
        self.stop |= self.owner.mount_refused();
        self.record_refusal();
        self.stop || self.settlement_failed
    }

    /// Whether the driver tried to record an impossible settlement.
    #[must_use]
    pub fn settlement_failed(&self) -> bool {
        self.settlement_failed
    }

    /// Observes the owner's highest-ranked stop or a recorded mount refusal.
    #[must_use]
    pub fn stopped(&self) -> Option<OwnerStop> {
        if let Some(stopped) = self.stopped {
            return stopped.cause;
        }
        self.owner
            .stopped()
            .or_else(|| self.stop.then_some(OwnerStop::OwnerRefusal))
    }

    /// Delegates one idle step, preserving the owner's descriptor verdict.
    #[must_use]
    pub fn idle_step(&mut self, no_progress: bool) -> IdleStep {
        self.owner.idle_step(no_progress)
    }

    /// Runs one non-waiting turn before a local completion.
    pub fn turn(&mut self) {
        self.owner.turn();
        self.stop |= self.owner.mount_refused();
        self.record_refusal();
    }

    fn record_refusal(&mut self) {
        if self.stop && self.stopped.is_none() {
            self.owner.request_stop(OwnerStop::OwnerRefusal);
        }
    }

    /// Shuts down the owner once and closes the transport before selecting
    /// any owed request error. The caller keeps the runner through the final
    /// device write, then drops it to release all binding holds.
    /// Only an idle-service caller should supply a terminal cause. Such a
    /// cause suppresses the owed error even if the owner recorded no stop.
    pub fn stop(&mut self, cause: OwnerStop, close_transport: impl FnOnce(&mut D)) -> MountStopped {
        if let Some(stopped) = self.stopped {
            return stopped;
        }
        self.owner.request_stop_resolved(cause);
        self.owner.close_mount_transport(close_transport);
        let cause = self.owner.stopped().unwrap_or(cause);
        let error = self.request.as_ref().and_then(|active| {
            if cause.terminal()
                || matches!(
                    active.stage,
                    Stage::CheckedAnswer | Stage::CheckedReplacement | Stage::Settled
                )
            {
                return None;
            }
            let time = active
                .stop_deadline
                .filter(|_| cause == OwnerStop::OwnerRefusal)
                .unwrap_or_else(|| {
                    self.owner
                        .check_stopping_deadline(active.deadline)
                        .map_err(error::not_sent)
                });
            Some(time.err().unwrap_or(if cause == OwnerStop::OwnerRefusal {
                VfsError::Stale
            } else {
                VfsError::Interrupted
            }))
        });
        // The deadline sample takes the same terminal fault and cutoff paths
        // as other serving samples.
        let cause = self.owner.stopped();
        let verdict = MountStopped {
            cause,
            closing_clean: self.owner.closing_clean(),
            error: if cause.is_some_and(OwnerStop::terminal) {
                None
            } else {
                error
            },
        };
        self.stopped = Some(verdict);
        verdict
    }

    fn discard_request(&mut self) {
        self.clear_request();
        if !self.owner.combined_trial() {
            self.owner.settle_crossing();
        }
        #[cfg(test)]
        tests::before_route_receipt();
        self.owner.finish_routes();
    }

    fn clear_request(&mut self) {
        self.request = None;
        self.tables.end_request();
    }
}

fn close_failed_trial<const COMBINED: bool, D: Datagram>(owner: &mut Owner<'_, D>) {
    owner.unbind_routes();
    if COMBINED {
        owner.close(crate::Close::Shutdown);
        owner.finish_close();
    }
}

impl<D: Datagram> Drop for MountRunner<'_, '_, D> {
    fn drop(&mut self) {
        let combined = self.owner.combined_trial();
        if self.owner.has_trial() {
            self.discard_request();
            self.owner.unbind_routes();
        }
        if !combined {
            self.owner.settle_crossing();
        }
    }
}

impl<D: Datagram> fmt::Debug for MountRunner<'_, '_, D> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MountRunner")
            .field("binding", &self.config.binding)
            .field(
                "two_volumes",
                &self.second_volume.is_some_and(|name| !name.is_empty()),
            )
            .field("stopped", &self.stop)
            .finish_non_exhaustive()
    }
}

impl fmt::Debug for MountConfig<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MountConfig").finish_non_exhaustive()
    }
}

impl MountConfig<'_> {
    fn listing_request(&self, deadline: Deadline, cancel: WatchRef) -> ListingRequest<'_> {
        ListingRequest {
            volume: self.volume,
            location: self.location,
            location_loopback_only: self.location_loopback_only,
            file_addresses: self.file_addresses,
            deadline,
            cancel,
        }
    }
}
