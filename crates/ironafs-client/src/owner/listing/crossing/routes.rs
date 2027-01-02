// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The fixed names share an owner and at most one live request.

use ironafs_budget::ReserveError;
use ironafs_cache::{
    directory::{
        CheckedDirectoryStatus, DirectoryLimits, DirectoryStatus, FixedCombinedDirectories,
        ObservationUse,
    },
    location::LocationUse,
    proof::{CacheKey, Fence},
    routes::{
        Address, Entry, IdentityCheck, IdentityRefusal, LiveRoute, Replies, RequestMode,
        RouteError, RouteKey, RouteSerial, RouteValues, Routes, SiteIdentity,
    },
};
use ironafs_proto::{FileId, Operation, Procedure, VolumeId, fs::StatusRecord, vl::Site};
use ironafs_rx::NotSentCause;
use ironafs_time::{BootDeadline, Stamp, Watch};
use ironafs_vfs::{HandleId, VfsError};

use super::{
    EntryContext, EntryValues, FileObservation, Ledger, ListingError, Location, LocationEvidence,
    Owner, PublishError, Server, Ticket, VolumeSlot, volume_root,
};
use crate::{Context, Datagram, MountConfig, OwnerStop, owner::calls::check_time};

mod fill;
mod name;
mod open;
mod page;
use fill::LookupFill;
pub(in crate::owner::listing) use fill::{LookupDecoder, WholeFetch};
use name::KeptName;

// Maximum fresh listing workspace, including the crossing proof (byte account §5).
const FRESH: usize = 2_440_344;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct Pick {
    serial: RouteSerial,
    pub(super) location: Location,
    pub(super) evidence: LocationEvidence,
}

impl Pick {
    fn from_pair(
        pair: &ironafs_cache::routes::Pair,
        serial: RouteSerial,
    ) -> Result<Self, ListingError> {
        let (volume, ro, server) = pair
            .values()
            .complete()
            .ok_or(ListingError::VolumeMismatch)?;
        let core::net::IpAddr::V4(address) = pair.site().1.ip() else {
            return Err(ListingError::VolumeMismatch);
        };
        Ok(Self {
            serial,
            evidence: LocationEvidence {
                read_write_id: Some(volume),
                read_only_id: Some(ro),
                server: Some(server),
            },
            location: Location {
                root: volume_root(volume),
                address,
                // Only fresh proof interprets an entry's layout flags.
                flags: 0,
                site: Site {
                    row: pair.row(),
                    server,
                    flags: 0x14,
                },
            },
        })
    }

    fn check_pair(
        self,
        pair: &ironafs_cache::routes::Pair,
        live: &LiveRoute,
        combined: bool,
    ) -> Result<(), VfsError> {
        let file = live.file.ok_or(VfsError::Stale)?;
        pair.check_file(
            self.location.root.volume,
            self.location.site.server,
            file.peer,
        )?;
        if combined && Self::from_pair(pair, self.serial).ok() != Some(self) {
            return Err(VfsError::Stale);
        }
        Ok(())
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Source {
    Fresh(Option<RouteSerial>),
    Borrowed(Result<Pick, IdentityRefusal>),
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct Choice {
    pub(super) cursor: usize,
    pub(super) context: EntryContext,
    pub(super) source: Source,
}

pub(super) type Choices = [Option<Choice>; 2];

pub(in crate::owner) enum Store<'a> {
    One(Routes<'a, 'a, 1>),
    Two(Routes<'a, 'a, 2>),
    Combined {
        directories: FixedCombinedDirectories<'a>,
        routes: Routes<'a, 'a, 1>,
    },
}

// Keep the slot count in the cache type. Dispatch only at its boundary so
// that even a borrowed request uses the same decisions for either count.
macro_rules! with_store {
    ($store:expr, |$s:ident| $body:expr) => {
        match $store {
            Store::One($s) => $body,
            Store::Two($s) => $body,
            Store::Combined { routes: $s, .. } => $body,
        }
    };
}

impl<'a> Store<'a> {
    pub(in crate::owner) fn begin_request(
        &mut self,
        room: ironafs_budget::Reservation<'a>,
        mode: RequestMode,
        live: &LiveRoute,
    ) -> Result<(), ironafs_budget::Reservation<'a>> {
        if let Self::Combined {
            directories,
            routes,
        } = self
        {
            let directories = directories.directories();
            directories.begin_request(routes, room, mode, live)
        } else {
            with_store!(self, |store| store.begin_request(room, mode))
        }
    }

    pub(super) fn stage(&mut self) -> Result<bool, VfsError> {
        with_store!(self, |store| Ok(store.request()?.stage()))
    }
}

pub(in crate::owner) struct Trial<'a> {
    pub(in crate::owner) context: Context<'a>,
    pub(in crate::owner) store: Option<Store<'a>>,
    names: &'a [&'a str],
    keys: [RouteKey<'a>; 2],
    owner: u64,
    deadline: Option<BootDeadline>,
    pending: Option<VolumeSlot>,
    serial: Option<RouteSerial>,
    choices: Choices,
    end: Option<BootDeadline>,
    pub(in crate::owner) veto: Option<ironafs_rx::machine::CallId>,
    closed: bool,
    incarnation: Option<u64>,
    pub(super) finding: Option<Finding>,
    lookup_fill: Option<LookupFill>,
    pub(super) page_handle: Option<ironafs_vfs::HandleId>,
    provisional_open: Option<open::ProvisionalOpen>,
    kept: Option<KeptName>,
    kept_page: Option<page::RequiredPage>,
    pub(super) kind_veto: Option<bool>,
}

/// A checked location retirement still owed to this request.
#[derive(Clone, Copy)]
pub(super) struct Finding {
    pub(super) prefix: FindingPrefix,
    pre: Fence,
}

impl Finding {
    fn matches_fence(self, count: u64, period: u64) -> bool {
        self.pre.count.checked_add(1) == Some(count) && self.pre.period == period
    }
}

#[derive(Clone, Copy)]
pub(super) enum FindingPrefix {
    Entry(ironafs_rx::machine::CallId),
    Borrowed(RouteSerial),
    File(ironafs_rx::machine::CallId),
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum LocationDifference {
    Words,
    Identity(IdentityRefusal),
}

impl<'a, D> Owner<'a, D> {
    pub(crate) fn has_trial(&self) -> bool {
        self.trial.is_some()
    }

    pub(in crate::owner) fn single_trial(&self) -> bool {
        self.trial.as_ref().is_some_and(Trial::single)
    }

    pub(crate) fn combined_trial(&self) -> bool {
        self.trial.as_ref().is_some_and(Trial::combined)
    }

    pub(crate) fn unbind_routes(&mut self) {
        if self.combined_trial() && self.deferred_file_retirement.is_some() {
            self.deferred_after_unbind = true;
        }
        self.close_routes();
        if self.trial.take().is_some() {
            self.route_identity = None;
        }
    }

    pub(crate) fn finish_routes(&mut self) {
        self.finish_route_request(None);
    }

    fn finish_route_request(&mut self, live: Option<&LiveRoute>) {
        drop(self.take_route_receipt(live));
    }

    fn take_route_receipt(
        &mut self,
        live: Option<&LiveRoute>,
    ) -> Option<ironafs_budget::Reservation<'a>> {
        self.finish_provisional_open(false);
        let trial = self.trial.as_mut()?;
        trial.kept = None;
        trial.kept_page = None;
        trial.kind_veto = None;
        trial.page_handle = None;
        trial.pending = None;
        trial.choices = [None; 2];
        trial.end = None;
        trial.finding = None;
        trial.lookup_fill = None;
        trial.deadline.take()?;
        match trial.store.as_mut()? {
            Store::Combined {
                directories,
                routes,
            } => {
                let directories = directories.directories();
                directories.end_request(routes, live)
            }
            store => with_store!(store, |store| store.finish_request()),
        }
    }

    pub(in crate::owner) fn retire_route(&mut self, id: ironafs_rx::ConnId) {
        if let Some(store) = self.trial.as_mut().and_then(|trial| trial.store.as_mut()) {
            with_store!(store, |store| {
                store.retire_link(id.0);
            });
        }
    }

    pub(crate) fn close_routes(&mut self) {
        if let Some(trial) = &mut self.trial
            && let Some(store) = &mut trial.store
            && !trial.closed
        {
            if let Store::Combined {
                directories,
                routes,
            } = store
            {
                let directories = directories.directories();
                directories.close(routes);
            } else {
                with_store!(store, |store| store.close());
            }
            trial.closed = true;
        }
    }

    pub(in crate::owner) fn kind_route_end(&self) -> Option<BootDeadline> {
        self.route_end()
            .into_iter()
            .chain(self.trial.as_ref().and_then(Trial::optional_page_end))
            .min()
    }

    pub(in crate::owner) fn route_end(&self) -> Option<BootDeadline> {
        let trial = self.trial.as_ref()?;
        trial.end.into_iter().chain(trial.name_end()).min()
    }
}

impl<'a, D: Datagram> Owner<'a, D> {
    pub(crate) fn bind_routes<const COMBINED: bool>(
        &mut self,
        config: &MountConfig<'_>,
        names: &'a [&'a str],
        (owner, cell): (u64, u64),
    ) -> Result<(), VfsError> {
        let ([address], [binding, rest @ ..]) = (config.file_addresses, names) else {
            return Err(VfsError::OutOfRange);
        };
        if binding.as_bytes() != config.volume
            || COMBINED && (!rest.is_empty() || config.permitted_uid == 0)
        {
            return Err(VfsError::OutOfRange);
        }
        let second = match rest {
            [] => {
                let name = binding.as_bytes();
                super::Lookup::new(name, name, super::vl::Version::ReadWrite)
                    .map_err(|_| VfsError::OutOfRange)?;
                ""
            }
            [second] if super::valid_pair(binding.as_bytes(), second.as_bytes()) => *second,
            _ => return Err(VfsError::OutOfRange),
        };
        let context = self.permit().ok_or(VfsError::Stale)?;
        let limit = self.send_limit.as_ref().ok_or(VfsError::OutOfRange)?;
        if COMBINED && limit.endpoint(Server::Location) == limit.endpoint(Server::File) {
            return Err(VfsError::OutOfRange);
        }
        if self.used
            || self.sequence != 0
            || self.idle.is_none()
            || self.account.is_none()
            || self.stopped().is_some()
            || self.veto
            || self.shutdown
            || self.service_lost
            || context.credential != (config.context.0, config.generation.0)
            || *limit.endpoint(Server::Location).ip() != config.location
            || *limit.endpoint(Server::File).ip() != *address
            || limit
                .endpoints()
                .iter()
                .any(|&peer| peer.0.port() == 0 || self.check_endpoint(peer).is_err())
        {
            return Err(VfsError::OutOfRange);
        }
        self.set_route_identity(owner, cell, config.binding)
            .map_err(|_| VfsError::Stale)?;
        let scope = self
            .route_facts(|_| None)
            .inspect_err(|_| self.route_identity = None)
            .map_err(|_| VfsError::Stale)?
            .scope;
        self.trial = Some(Trial {
            context,
            names,
            owner,
            keys: [*binding, second].map(|name| RouteKey { scope, name }),
            store: None,
            deadline: None,
            choices: [None; 2],
            pending: None,
            serial: None,
            end: None,
            veto: None,
            closed: false,
            incarnation: Some(1),
            finding: None,
            lookup_fill: None,
            page_handle: None,
            provisional_open: None,
            kept: None,
            kept_page: None,
            kind_veto: None,
        });
        Ok(())
    }

    pub(crate) fn install_routes<const COMBINED: bool>(
        &mut self,
        root: FileId,
    ) -> Result<(), VfsError> {
        let live = self.live_route().map_err(|_| VfsError::Stale)?;
        let trial = self.trial.as_mut().ok_or(VfsError::Stale)?;
        let account = self.account.ok_or(VfsError::Busy)?;
        trial.store = Some(if COMBINED {
            let fresh = account.reserve(FRESH).map_err(|error| match error {
                ReserveError::Overflow => VfsError::OutOfRange,
                ReserveError::Busy => VfsError::Busy,
            })?;
            let routes = trial.new_routes(account, &live)?;
            let directories = FixedCombinedDirectories::new(
                account,
                directory_key(root, &live),
                DIRECTORY_LIMITS,
            )?;
            drop(fresh);
            Store::Combined {
                directories,
                routes,
            }
        } else if trial.single() {
            Store::One(trial.new_routes(account, &live)?)
        } else {
            Store::Two(trial.new_routes(account, &live)?)
        });
        Ok(())
    }

    /// Uses end facts only for a begun, still serving combined request.
    pub(crate) fn finish_serving_routes(&mut self) {
        let live = if self
            .trial
            .as_ref()
            .is_some_and(|trial| trial.combined() && !trial.closed && trial.deadline.is_some())
        {
            self.live_route().ok()
        } else {
            None
        };
        self.finish_route_request(live.as_ref());
    }

    /// Settles combined cleanup at an idle boundary, including after unbind.
    pub(in crate::owner) fn settle_combined_idle(&mut self) {
        if self.deferred_after_unbind
            || self
                .trial
                .as_ref()
                .is_some_and(|trial| trial.combined() && trial.deadline.is_none())
        {
            self.settle_crossing();
        }
    }

    /// Maintains an idle combined store using the idle step's own sample.
    pub(in crate::owner) fn reap_combined_idle(&mut self, now: Stamp) -> Result<(), PublishError> {
        if !self
            .trial
            .as_ref()
            .is_some_and(|trial| trial.combined() && !trial.closed && trial.deadline.is_none())
        {
            return Ok(());
        }
        let live = self.facts_at(now)?;
        if let Some(Store::Combined {
            directories,
            routes,
        }) = self.trial.as_mut().and_then(|trial| trial.store.as_mut())
        {
            let directories = directories.directories();
            routes.reap(&live);
            directories.reclaim_expired(routes, &live, now.boot);
        }
        Ok(())
    }

    pub(super) fn begin_routes(
        &mut self,
        deadline: ironafs_time::Deadline,
    ) -> Result<(), ListingError> {
        if self
            .trial
            .as_ref()
            .is_none_or(|trial| trial.store.is_none())
        {
            return Ok(());
        }
        let live = self.snapshot()?;
        if let Some(trial) = &mut self.trial
            && let Some(store) = &mut trial.store
        {
            let combined = matches!(store, Store::Combined { .. });
            if combined && trial.incarnation.is_none() {
                return Err(ListingError::Protocol(super::Error {
                    procedure: Procedure::GetEntryByName,
                    kind: super::ErrorKind::ReplyInvalid,
                    field: "volume incarnation",
                }));
            }
            if !combined {
                with_store!(store, |store| store.reap(&live));
            }
            let room = match self.account.map(|account| account.reserve(FRESH)) {
                Some(Ok(room)) => room,
                Some(Err(ReserveError::Overflow)) if combined => {
                    return Err(ListingError::AllocationOverflow);
                }
                _ if combined => return Err(ListingError::Allocation),
                _ => return Ok(()),
            };
            let end = deadline.boot_at().ok_or(ListingError::VolumeMismatch)?;
            store
                .begin_request(room, RequestMode::Serving, &live)
                .map_err(|_| ListingError::VolumeMismatch)?;
            trial.deadline = Some(end);
        }
        Ok(())
    }
}

const DIRECTORY_LIMITS: DirectoryLimits = DirectoryLimits {
    bytes: 254_976,
    image_bytes: 51_200,
    records: 1_600,
    images: 2,
    opens: 8,
    pins: 4,
    first_send: core::time::Duration::from_secs(30),
};

fn directory_key(file: FileId, live: &LiveRoute) -> CacheKey {
    let scope = live.scope;
    CacheKey {
        context: scope.context,
        credential: scope.credential,
        binding: scope.binding,
        cell: scope.cell.cell,
        protocol: scope.cell.protocol,
        configuration: scope.cell.configuration,
        security: scope.security,
        file,
    }
}

fn directory_status(
    file: &FileObservation,
    incarnation: u64,
    live: &LiveRoute,
) -> Option<CheckedDirectoryStatus> {
    let (extent, version) = file.record.extent()?;
    let kind = match file.record {
        StatusRecord::Known(reply) => Some(reply.status.kind()),
        StatusRecord::UnknownKind { .. } => None,
    };
    Some(CheckedDirectoryStatus {
        status: DirectoryStatus {
            key: directory_key(file.fid, live),
            incarnation,
            kind,
            extent,
            version,
        },
        listing: file.listing_decision(Operation::ReadDirectory),
        lookup: file.listing_decision(Operation::Lookup),
    })
}

impl Trial<'_> {
    pub(super) fn cancel_candidate(&mut self) {
        self.pending = None;
        if self.deadline.is_some()
            && let Some(store) = &mut self.store
        {
            with_store!(store, |store| {
                if let Ok(mut request) = store.request() {
                    request.cancel_candidate();
                }
            });
        }
    }

    fn record(&mut self, ledger: &mut Ledger, choice: Choice) {
        let slot = choice.context.slot;
        *slot.get_mut(&mut ledger.routes) = Some(choice);
        *slot.get_mut(&mut self.choices) = Some(choice);
    }

    pub(in crate::owner) fn sent(
        &mut self,
        ticket: &Ticket,
        live: Option<&LiveRoute>,
    ) -> Result<(), VfsError> {
        if let Some(live) = live
            && ticket.planned_from.is_none()
            && let Some(Store::Combined { routes, .. }) = &mut self.store
        {
            let call = ticket.location_call(self.owner).ok_or(VfsError::Stale)?;
            let [key, _] = self.keys;
            self.serial = routes.request()?.first_send_with_fence(key, &call, live)?;
        }
        if let Some(slot) = self.pending.take() {
            let call = ticket.location_call(self.owner).ok_or(VfsError::Stale)?;
            let store = self.store.as_mut().ok_or(VfsError::Stale)?;
            self.serial = with_store!(store, |store| store
                .request()?
                .first_send(*slot.get(&self.keys), &call))?;
        }
        Ok(())
    }

    fn guard(&mut self, live: &LiveRoute) -> Result<(), VfsError> {
        let Some(deadline) = self.deadline else {
            return Ok(());
        };
        if let Some(finding) = self.finding {
            let now = live.sample.ok_or(VfsError::TimedOut)?.boot;
            if deadline.has_passed(now) {
                return Err(VfsError::TimedOut);
            }
            if self.closed {
                return Err(VfsError::Interrupted);
            }
            self.end = self.end.map(|end| live.bound(end));
            let [key, _] = self.keys;
            if live.scope != key.scope
                || live.owner != self.owner
                || !finding.matches_fence(live.fence.count, live.fence.period)
                || self.end.is_some_and(|end| end.has_passed(now))
                || self.name_end().is_some_and(|end| end.has_passed(now))
            {
                return Err(VfsError::Stale);
            }
            let deciding = match finding.prefix {
                FindingPrefix::Borrowed(serial) => Some(serial),
                FindingPrefix::File(_) | FindingPrefix::Entry(_) => None,
            };
            let Some(Store::Combined {
                directories,
                routes,
            }) = &mut self.store
            else {
                return Err(VfsError::Stale);
            };
            let end = directories.directories().check_retired_request(
                routes,
                key,
                (finding.pre, deciding),
                live,
                deadline,
            )?;
            if let Some(retired_end) = end {
                self.end = (retired_end < deadline).then_some(retired_end);
            }
            return Ok(());
        }
        let combined = self.combined();
        let store = self.store.as_mut().ok_or(VfsError::Stale)?;
        with_store!(store, |store| {
            let mut request = store.request()?;
            let end = request.check(live, deadline)?;
            self.end = (end < deadline).then_some(end);
            for choice in self.choices.iter().flatten() {
                if let Source::Borrowed(Ok(pick)) = choice.source {
                    let key = *choice.context.slot.get(&self.keys);
                    let pair = request.pair(key, pick.serial, live, deadline)?;
                    pick.check_pair(pair, live, combined)?;
                }
            }
        });
        self.check_kept(live, None)?;
        self.check_page(live, self.kept_page.as_ref().and_then(|page| page.right))?;
        self.check_lookup_fill(live, false, self.page_handle);
        Ok(())
    }
}

impl LocationEvidence {
    fn values(self) -> RouteValues {
        RouteValues::checked(
            self.read_write_id.unwrap_or(VolumeId(0)),
            self.read_only_id.map_or(0, |id| id.0),
            self.server,
        )
    }
}

impl EntryContext {
    fn identity(&self) -> Result<IdentityCheck<'_>, ListingError> {
        let open = self
            .handle
            .map(|handle| handle.route(self.slot).ok_or(ListingError::VolumeMismatch))
            .transpose()?;
        Ok(IdentityCheck {
            open,
            require_open_values: self.opening || self.handle.is_some(),
            earlier: &[],
            recorded: self
                .expected
                .as_ref()
                .map_or(&[], |root| core::slice::from_ref(&root.volume)),
            binding: self
                .binding
                .map(|loc| RouteValues::checked(loc.root.volume, 0, Some(loc.site.server))),
        })
    }

    pub(super) fn qualify(self, entry: EntryValues) -> Result<(), RouteError> {
        self.qualify_with(entry, &[])
    }

    pub(super) fn qualify_with(
        self,
        entry: EntryValues,
        earlier: &[RouteValues],
    ) -> Result<(), RouteError> {
        self.qualify_values(entry.evidence.values(), entry.site.is_ok(), earlier)
    }

    pub(super) fn location_difference(
        self,
        entry: EntryValues,
        opens: &[RouteValues],
    ) -> Option<LocationDifference> {
        match self.qualify_with(entry, opens) {
            Err(RouteError::Identity(reason)) => Some(LocationDifference::Identity(reason)),
            _ => None,
        }
    }

    fn qualify_values(
        self,
        values: RouteValues,
        site: bool,
        earlier: &[RouteValues],
    ) -> Result<(), RouteError> {
        let mut identity = self
            .identity()
            .map_err(|_| RouteError::Request(VfsError::Stale))?;
        identity.earlier = earlier;
        identity.qualify(values, site, self.slot == VolumeSlot::Second)
    }
}

fn refused(error: VfsError) -> PublishError {
    match error {
        VfsError::TimedOut => PublishError::Refused(NotSentCause::Deadline),
        VfsError::Interrupted => PublishError::Refused(NotSentCause::Cancelled),
        _ => PublishError::Stale,
    }
}

fn check_comparison_cancel(cancel: &dyn Watch) -> Result<(), PublishError> {
    if cancel.is_set() {
        return Err(PublishError::Refused(NotSentCause::Cancelled));
    }
    Ok(())
}

impl<D: Datagram> Owner<'_, D> {
    pub(in crate::owner) fn guard_routes(&mut self, now: Stamp) -> Result<(), PublishError> {
        if self.trial.as_ref().is_none_or(|t| t.deadline.is_none()) {
            return Ok(());
        }
        let result = self.facts_at(now).and_then(|live| {
            let trial = self.trial.as_mut().ok_or(PublishError::Stale)?;
            trial.guard(&live).map_err(refused)
        });
        if result.is_err() {
            self.veto_kind_page();
        }
        result
    }

    pub(in crate::owner) fn begin_kind_page(&mut self) {
        if let Some(trial) = self.trial.as_mut().filter(|trial| trial.combined()) {
            trial.kind_veto = Some(false);
        }
    }

    pub(in crate::owner) fn veto_kind_page(&mut self) {
        if let Some(veto) = self
            .trial
            .as_mut()
            .and_then(|trial| trial.kind_veto.as_mut())
        {
            *veto = true;
        }
    }

    fn retire_combined_volume(
        &mut self,
        prefix: FindingPrefix,
        pre: Fence,
    ) -> Result<(), ListingError> {
        let trial = self.trial.as_mut().ok_or(ListingError::VolumeMismatch)?;
        trial.lookup_fill = None;
        trial.provisional_open = None;
        trial.finding = Some(Finding { prefix, pre });
        trial.incarnation = trial.incarnation.and_then(|value| value.checked_add(1));
        self.advance_count();
        Ok(())
    }

    pub(in crate::owner) fn retired_file_fence(&self) -> Option<Fence> {
        let finding = self.trial.as_ref()?.finding?;
        (matches!(finding.prefix, FindingPrefix::File(_))
            && finding.matches_fence(self.count, self.period))
        .then_some(finding.pre)
    }

    /// Checks only the reply that can supply comparison evidence at this stamp.
    /// An unstamped crossing has already checked the deadline at take.
    pub(in crate::owner) fn check_observation_ticket(
        &mut self,
        ticket: &Ticket,
        earlier: &[Ticket],
        at: Option<Stamp>,
        cancel: &dyn Watch,
    ) -> Result<Option<LiveRoute>, PublishError> {
        if let Some(now) = at {
            check_time(ticket.deadline, now, core::time::Duration::ZERO)
                .map_err(PublishError::Refused)?;
        }
        check_comparison_cancel(cancel)?;
        let live = if self.combined_trial() {
            Some(self.facts_at(at.ok_or(PublishError::Stale)?)?)
        } else {
            None
        };
        self.check_ticket_link(ticket, true)
            .map_err(PublishError::Refused)?
            .ok_or(PublishError::Stale)?;
        match ticket.server {
            Server::Location => {
                self.check_fresh(ticket, at)?;
                if let Some(call) = ticket.planned_from {
                    let now = at.ok_or(PublishError::Stale)?;
                    let entry = earlier
                        .last()
                        .filter(|entry| entry.server == Server::Location && entry.call == call)
                        .ok_or(PublishError::Stale)?;
                    check_time(entry.deadline, now, core::time::Duration::ZERO)
                        .map_err(PublishError::Refused)?;
                    self.check_fresh(entry, Some(now))?;
                }
            }
            Server::File => {
                let now = at.ok_or(PublishError::Stale)?;
                let live = live.as_ref().ok_or(PublishError::Stale)?;
                if ticket.file_fence() != Some(live.fence)
                    || ticket
                        .observation(live)
                        .is_none_or(|own| own.permit_end.has_passed(now.boot))
                {
                    return Err(PublishError::Stale);
                }
                self.check_observation_route(ticket, earlier, live, now)?;
            }
        }
        Ok(live)
    }

    fn check_observation_route(
        &mut self,
        ticket: &Ticket,
        earlier: &[Ticket],
        live: &LiveRoute,
        now: Stamp,
    ) -> Result<(), PublishError> {
        let trial = self.trial.as_mut().ok_or(PublishError::Stale)?;
        let [Some(choice), _] = trial.choices else {
            return Err(PublishError::Stale);
        };
        match choice.source {
            Source::Borrowed(Ok(pick)) => {
                let [key, _] = trial.keys;
                let deadline = trial.deadline.ok_or(PublishError::Stale)?;
                let Some(Store::Combined { routes, .. }) = &mut trial.store else {
                    return Err(PublishError::Stale);
                };
                let mut request = routes.request().map_err(refused)?;
                let pair = request
                    .pair(key, pick.serial, live, deadline)
                    .map_err(refused)?;
                pick.check_pair(pair, live, true).map_err(refused)
            }
            Source::Fresh(_) => {
                let Some([entry, address, ..]) = earlier.get(choice.cursor..) else {
                    return Err(PublishError::Stale);
                };
                if address.planned_from != Some(entry.call)
                    || address.resolved() != Some(ticket.peer())
                {
                    return Err(PublishError::Stale);
                }
                for route in [entry, address] {
                    check_time(route.deadline, now, core::time::Duration::ZERO)
                        .map_err(PublishError::Refused)?;
                    self.check_fresh(route, Some(now))?;
                }
                Ok(())
            }
            Source::Borrowed(Err(_)) => Err(PublishError::Stale),
        }
    }

    /// Preserve the dependent refusal through observation, including a veto
    /// recorded when the completed call was taken.
    pub(in crate::owner::listing) fn settled_observation(
        &mut self,
        (ticket, refusal): (&Ticket, Option<crate::CallError>),
        earlier: &[Ticket],
        cancel: &dyn Watch,
        procedure: Procedure,
    ) -> Result<(LiveRoute, Result<(), ListingError>), ListingError> {
        let now = self.sample().map_err(PublishError::Refused)?;
        let live = self
            .check_observation_ticket(ticket, earlier, Some(now), cancel)?
            .ok_or(PublishError::Stale)?;
        let dependencies = self.crossing_after_reply(earlier, now);
        if let Some(cause) = self.deadline_stop() {
            return Err(PublishError::Refused(cause).into());
        }
        let use_reply = match refusal {
            Some(error) => Err(ListingError::call(procedure, &error)),
            None => dependencies.map_err(ListingError::from),
        };
        Ok((live, use_reply))
    }

    /// Applies one checked fileserver observation at the settled guard stamp.
    pub(in crate::owner::listing) fn observe_combined_file(
        &mut self,
        tickets: &[Ticket],
        file: &FileObservation,
        operation: Operation,
        (whole, open, refusal): (
            Option<WholeFetch<'_, '_>>,
            Option<HandleId>,
            Option<crate::CallError>,
        ),
        cancel: &dyn Watch,
    ) -> Result<Option<ObservationUse>, ListingError> {
        let (ticket, earlier) = tickets.split_last().ok_or(ListingError::VolumeMismatch)?;
        let procedure = if file.data.is_some() {
            Procedure::FetchData64
        } else {
            Procedure::FetchStatus
        };
        let (live, use_reply) =
            self.settled_observation((ticket, refusal), earlier, cancel, procedure)?;
        let fence = ticket.file_fence().ok_or(ListingError::VolumeMismatch)?;
        if !file.can_observe() {
            use_reply?;
            return Ok(None);
        }
        let incarnation = self
            .trial
            .as_ref()
            .and_then(|trial| trial.incarnation)
            .ok_or(ListingError::VolumeMismatch)?;
        let checked =
            directory_status(file, incarnation, &live).ok_or(ListingError::VolumeMismatch)?;
        let grants = if use_reply.is_ok()
            && (operation == Operation::Lookup || self.has_start_fill())
            && (whole.is_some() || file.data.is_none())
        {
            self.lookup_grants(ticket, file, checked, &live, operation)
        } else {
            None
        };
        let open_grant = open.filter(|_| use_reply.is_ok()).and_then(|_| {
            super::directory_plan(file.record, false, true, false).ok()?;
            let mark = BootDeadline::at(self.send_limit.as_ref()?.mark);
            Some((
                self.directory_grant(ticket, file, checked, &live, Operation::ReadDirectory)?,
                mark,
            ))
        });
        let trial = self.trial.as_mut().ok_or(ListingError::VolumeMismatch)?;
        let Some(Store::Combined {
            directories,
            routes,
        }) = &mut trial.store
        else {
            return Err(ListingError::VolumeMismatch);
        };
        let directories = directories.directories();
        let page = trial
            .kept_page
            .as_mut()
            .filter(|page| page.revalidating && page.key.file == file.fid);
        let result = match (page, whole) {
            (Some(page), whole) => page.observe(
                directories,
                routes,
                checked,
                fence,
                whole.map(|(bytes, _)| bytes),
            ),
            (None, None) if let Some(handle) = open => {
                trial.admit_open(handle, checked, fence, &live, open_grant)
            }
            (None, None) if use_reply.is_ok() && trial.kept.is_some() && file.data.is_none() => {
                trial.observe_child(&live, checked, tickets)
            }
            (None, Some((bytes, Some(decoder)))) if use_reply.is_ok() => trial.stage_lookup(
                checked,
                (fence, &live),
                bytes,
                decoder,
                grants,
                ticket.planned_from,
            ),
            (None, Some((bytes, _))) => {
                directories.observe_fetch(routes, checked, operation, fence, bytes)
            }
            (None, None) => {
                let result = directories.observe_status(routes, checked, operation, fence);
                if use_reply.is_ok() && result == ObservationUse::Proceed && file.data.is_none() {
                    trial.begin_lookup(checked, &live, grants);
                }
                result
            }
        };
        if result == ObservationUse::Retire {
            // Only a checked change of kind can reach observation from an invalid fetch.
            if file.data.as_ref().is_some_and(|data| data.verdict.is_err()) {
                self.deferred_file_retirement = Some(ticket.connection());
            }
            self.retire_combined_volume(FindingPrefix::File(ticket.call), fence)?;
        } else {
            use_reply?;
            if trial.kept.is_some() && result == ObservationUse::Reject(VfsError::Stale) {
                trial.check_kept(&live, None).map_err(refused)?;
                return Err(PublishError::Stale.into());
            }
        }
        Ok(Some(result))
    }

    fn facts_at(&mut self, now: Stamp) -> Result<LiveRoute, PublishError> {
        self.check_route_stop()
            .and_then(|()| self.route_facts(|_| Some(now)))
            .map_err(|error| self.snapshot_error(error))
    }

    fn snapshot(&mut self) -> Result<LiveRoute, PublishError> {
        self.live_route()
            .map_err(|error| self.snapshot_error(error))
    }

    fn snapshot_error(&mut self, error: super::super::RouteSnapshotError) -> PublishError {
        if error == super::super::RouteSnapshotError::Unavailable {
            self.latch(OwnerStop::OwnerRefusal);
        }
        PublishError::Refused(NotSentCause::Closed)
    }

    fn selected(
        &mut self,
        context: EntryContext,
        live: &LiveRoute,
    ) -> Result<Option<Source>, ListingError> {
        let identity = context.identity()?;
        let trial = self.trial.as_mut().ok_or(ListingError::VolumeMismatch)?;
        let Some(deadline) = trial.deadline else {
            return Ok(None);
        };
        let key = *context.slot.get(&trial.keys);
        let store = trial.store.as_mut().ok_or(ListingError::VolumeMismatch)?;
        with_store!(store, |store| {
            let mut request = store.request().map_err(refused)?;
            Ok(Some(match request.select(key, identity, live, deadline) {
                Err(RouteError::Request(e)) => return Err(refused(e).into()),
                Err(RouteError::Identity(reason)) => Source::Borrowed(Err(reason)),
                Ok(None) => return Ok(None),
                Ok(Some(serial)) => {
                    let pair = request.pair(key, serial, live, deadline).map_err(refused)?;
                    Source::Borrowed(Ok(Pick::from_pair(pair, serial)?))
                }
            }))
        })
    }

    pub(super) fn select_route(
        &mut self,
        ledger: &mut Ledger,
        context: EntryContext,
        cursor: usize,
        name: &[u8],
        cancel: &dyn Watch,
    ) -> Result<Option<Location>, ListingError> {
        if self.trial.is_none() {
            return Ok(None);
        }
        ledger.checked = false;
        let live = self.snapshot()?;
        let trial = self.trial.as_ref().ok_or(ListingError::VolumeMismatch)?;
        if context.slot.get(&trial.keys).name.as_bytes() != name
            || context.slot.get(&trial.choices).is_some()
        {
            return Err(ListingError::VolumeMismatch);
        }
        if trial.deadline.is_none() {
            return Ok(None);
        }
        if trial.combined() {
            if trial.kept.is_some() {
                self.crossing_at(&[], cancel, live.sample)?;
            }
            return check_comparison_cancel(cancel)
                .map_err(ListingError::from)
                .and_then(|()| self.select_combined(ledger, context, cursor, &live));
        }
        let source = self.selected(context, &live)?;
        if let Some(Source::Borrowed(Err(reason))) = source {
            ledger.finished |= reason == IdentityRefusal::Open;
            if matches!(
                reason,
                IdentityRefusal::Open | IdentityRefusal::Recorded | IdentityRefusal::Earlier
            ) {
                self.idle_change();
            }
        }
        let trial = self.trial.as_mut().ok_or(ListingError::VolumeMismatch)?;
        let Some(Source::Borrowed(result)) = source else {
            let store = trial.store.as_mut().ok_or(ListingError::VolumeMismatch)?;
            let _ = store.stage().map_err(refused)?;
            trial.pending = Some(context.slot);
            trial.serial = None;
            return Ok(None);
        };
        let choice = Choice {
            cursor,
            context,
            source: Source::Borrowed(result),
        };
        trial.record(ledger, choice);
        trial.guard(&live).map_err(refused)?;
        ledger.checked = true;
        result
            .map(|pick| Some(pick.location))
            .map_err(|_| ListingError::VolumeMismatch)
    }

    /// Selects once, saving the bare-route decision for the guard and claim.
    fn select_combined(
        &mut self,
        ledger: &mut Ledger,
        context: EntryContext,
        cursor: usize,
        live: &LiveRoute,
    ) -> Result<Option<Location>, ListingError> {
        let mut identity = context.identity()?;
        identity.earlier = &ledger.opens;
        let trial = self.trial.as_mut().ok_or(ListingError::VolumeMismatch)?;
        let deadline = trial.deadline.ok_or(ListingError::VolumeMismatch)?;
        let [key, _] = trial.keys;
        let Some(Store::Combined {
            directories,
            routes,
        }) = &mut trial.store
        else {
            return Err(ListingError::VolumeMismatch);
        };
        let (result, retired) = match directories
            .directories()
            .select_route(routes, key, identity, live, deadline)
        {
            Ok(None) => {
                let _ = routes.request().map_err(refused)?.stage();
                return Ok(None);
            }
            Ok(Some(serial)) => {
                let mut request = routes.request().map_err(refused)?;
                let pair = request.pair(key, serial, live, deadline).map_err(refused)?;
                (Ok(Pick::from_pair(pair, serial)?), None)
            }
            Err(RouteError::Identity(reason)) => {
                let serial = routes
                    .request()
                    .map_err(refused)?
                    .borrowed_serial()
                    .ok_or(ListingError::VolumeMismatch)?;
                ledger.retired = Some(LocationDifference::Identity(reason));
                ledger.finished = context.handle.is_some();
                (Err(reason), Some(serial))
            }
            Err(RouteError::Request(error)) => return Err(refused(error).into()),
        };
        trial.record(
            ledger,
            Choice {
                cursor,
                context,
                source: Source::Borrowed(result),
            },
        );
        if let Some(serial) = retired {
            self.retire_combined_volume(FindingPrefix::Borrowed(serial), live.fence)?;
            self.settle_crossing();
        }
        self.guard_routes(live.sample.ok_or(ListingError::VolumeMismatch)?)?;
        ledger.checked = true;
        result
            .map(|selected| Some(selected.location))
            .map_err(|_| ListingError::VolumeMismatch)
    }

    /// Keeps the original fences and stamps. A dependent refusal can
    /// still leave a location reply qualified for comparison at that stamp.
    pub(super) fn fresh_entry(
        &mut self,
        context: EntryContext,
        entry: EntryValues,
        (ticket, refusal): (&Ticket, Option<crate::CallError>),
        (ledger, earlier): (Option<&mut Ledger>, &[Ticket]),
        cancel: &dyn Watch,
    ) -> Result<Result<(), ListingError>, ListingError> {
        if let Some(error) = refusal {
            return Ok(Err(ListingError::call(Procedure::GetEntryByName, &error)));
        }
        if !self.has_trial() {
            return match self.crossing_fence(earlier, cancel) {
                Ok(()) => Ok(Ok(())),
                Err(error) => self.entry_use_at(ticket, None, cancel, error.into()),
            };
        }
        let now = self.sample().map_err(PublishError::Refused)?;
        let decoded = self.crossing_evidence(core::slice::from_ref(ticket), Some(now));
        if let Err(error) = decoded {
            return self.entry_use_at(ticket, Some(now), cancel, error.into());
        }
        let now = self.sample().map_err(PublishError::Refused)?;
        if let Err(error) = self.crossing_at(earlier, cancel, Some(now)) {
            return self.entry_use_at(ticket, Some(now), cancel, error.into());
        }
        let live = self.snapshot()?;
        self.check_fresh(ticket, live.sample)?;
        let trial = self.trial.as_mut().ok_or(ListingError::VolumeMismatch)?;
        let Some(deadline) = trial.deadline else {
            return Ok(Ok(()));
        };
        let ledger = ledger.ok_or(ListingError::VolumeMismatch)?;
        let result = trial.entry(context, entry, ticket, &live, deadline)?;
        let choice = Choice {
            cursor: earlier.len(),
            context,
            source: Source::Fresh(trial.serial),
        };
        trial.record(ledger, choice);
        if let Err(error) = check_decision(context, entry, result) {
            return self.entry_use_at(ticket, Some(live.sample.ok_or(error)?), cancel, error);
        }
        Ok(Ok(()))
    }

    fn entry_use_at(
        &mut self,
        ticket: &Ticket,
        at: Option<Stamp>,
        cancel: &dyn Watch,
        error: ListingError,
    ) -> Result<Result<(), ListingError>, ListingError> {
        self.check_observation_ticket(ticket, &[], at, cancel)
            .map(|_| Err(error))
            .map_err(|_| error)
    }

    /// Compares the checked wire record and every captured open before using a site.
    pub(super) fn observe_combined_entry(
        &mut self,
        context: EntryContext,
        entry: EntryValues,
        (ticket, refusal): (&Ticket, Option<crate::CallError>),
        words: &[u32; ironafs_cache::location::LOCATION_WORDS],
        (ledger, earlier): (&mut Ledger, &[Ticket]),
        cancel: &dyn Watch,
    ) -> Result<LocationUse, ListingError> {
        let (live, use_reply) = self.settled_observation(
            (ticket, refusal),
            earlier,
            cancel,
            Procedure::GetEntryByName,
        )?;
        let trial = self.trial.as_mut().ok_or(ListingError::VolumeMismatch)?;
        let deadline = trial.deadline.ok_or(ListingError::VolumeMismatch)?;
        let observation = trial.observation(context, entry, ticket)?;
        let Some(Store::Combined {
            directories,
            routes,
        }) = &mut trial.store
        else {
            return Err(ListingError::VolumeMismatch);
        };
        let difference = context.location_difference(entry, &ledger.opens);
        let record = directories.directories().observe_location(
            routes,
            &live,
            Some(words),
            entry.site.is_ok() && !observation.releasing,
            difference.is_some(),
        );
        let qualified = if record == LocationUse::Retire {
            Ok(())
        } else {
            use_reply.and_then(|()| {
                let decision = routes.request().map_err(refused)?.check_entry(
                    &observation,
                    context.identity()?,
                    &live,
                    deadline,
                );
                check_decision(context, entry, decision)
            })
        };
        trial.record(
            ledger,
            Choice {
                cursor: earlier.len(),
                context,
                source: Source::Fresh(trial.serial),
            },
        );
        if record == LocationUse::Retire {
            self.retire_combined_volume(FindingPrefix::Entry(ticket.call), live.fence)?;
            ledger.retired = Some(difference.unwrap_or(LocationDifference::Words));
            self.settle_crossing();
        }
        if qualified.is_err() {
            let _ = self.retire_changed_file(entry.evidence.server, None);
        }
        qualified?;
        Ok(record)
    }

    pub(super) fn admit_route(
        &mut self,
        context: EntryContext,
        entry: EntryValues,
        tickets: (&Ticket, &Ticket),
        returned: ironafs_proto::ServerUuid,
        (location, record, opened_values): (Option<Location>, Option<LocationUse>, &[RouteValues]),
    ) -> Result<(), ListingError> {
        if self.trial.is_none() {
            return Ok(());
        }
        let (first, second) = tickets;
        if self.trial.as_ref().is_some_and(|t| t.deadline.is_some())
            && let Some(loc) = location
        {
            self.listing_connection(Procedure::FetchStatus, loc.address, Some(loc.site.server))?;
        }
        let live = self.snapshot()?;
        self.check_fresh(first, live.sample)?;
        self.check_fresh(second, live.sample)?;
        let trial = self.trial.as_mut().ok_or(ListingError::VolumeMismatch)?;
        let Some(deadline) = trial.deadline else {
            return Ok(());
        };
        let entry = trial.observation(context, entry, first)?;
        let address = if let Some(loc) = location {
            Some(Address {
                call: second
                    .location_call(trial.owner)
                    .ok_or(ListingError::VolumeMismatch)?,
                entry_call: second.planned_from.ok_or(ListingError::VolumeMismatch)?.0,
                site: SiteIdentity {
                    key: entry.key,
                    volume: loc.root.volume,
                    server: loc.site.server,
                },
                returned,
                peer: second.resolved().ok_or(ListingError::VolumeMismatch)?.0,
            })
        } else {
            None
        };
        let mut identity = context.identity()?;
        identity.earlier = opened_values;
        let replies = Replies {
            entry,
            address,
            file: live.file,
            check: identity,
        };
        let store = trial.store.as_mut().ok_or(ListingError::VolumeMismatch)?;
        if let Store::Combined { routes, .. } = store {
            let record = record.ok_or(ListingError::VolumeMismatch)?;
            let result = routes
                .request()
                .map_err(refused)?
                .admit_directory(&replies, &live, deadline, record);
            if !matches!(result, Ok(true)) {
                trial.serial = None;
            }
            return checked_admission(result, location.is_some());
        }
        let result = with_store!(store, |store| store
            .request()
            .map_err(refused)?
            .admit(&replies, &live, deadline));
        checked_admission(result, location.is_some())
    }

    pub(super) fn recheck_routes(
        &mut self,
        ledger: &Ledger,
        now: Stamp,
    ) -> Result<Option<LiveRoute>, PublishError> {
        let Some(trial) = &self.trial else {
            return Ok(None);
        };
        if trial.choices != ledger.routes {
            return Err(PublishError::Stale);
        }
        let Some(deadline) = trial.deadline else {
            return Ok(None);
        };
        let live = self.facts_at(now)?;
        let combined = self.combined_trial();
        for choice in ledger.routes.iter().flatten() {
            let context = choice.context;
            match choice.source {
                Source::Borrowed(result) if combined => {
                    if let Ok(pick) = result {
                        context
                            .qualify_values(pick.evidence.values(), true, &ledger.opens)
                            .map_err(|_| PublishError::Stale)?;
                    }
                }
                Source::Borrowed(_) => {
                    if self.selected(context, &live).ok() != Some(Some(choice.source)) {
                        return Err(PublishError::Stale);
                    }
                }
                Source::Fresh(_) => {
                    let (proof, ticket) = ledger.fresh(choice.cursor).ok_or(PublishError::Stale)?;
                    if proof.context != context {
                        return Err(PublishError::Stale);
                    }
                    if combined && ledger.retired.is_some() {
                        continue;
                    }
                    let decision = context.qualify_with(proof.entry, &ledger.opens);
                    if combined && matches!(decision, Err(RouteError::Identity(_))) {
                        return Err(PublishError::Stale);
                    }
                    if decision.is_err() && {
                        let trial = self.trial.as_mut().ok_or(PublishError::Stale)?;
                        trial
                            .entry(context, proof.entry, ticket, &live, deadline)
                            .ok()
                            != Some(decision)
                    } {
                        return Err(PublishError::Stale);
                    }
                }
            }
        }
        Ok(Some(live))
    }
}

fn checked_admission(
    result: Result<bool, RouteError>,
    has_location: bool,
) -> Result<(), ListingError> {
    match result {
        Ok(_) if has_location => Ok(()),
        Err(RouteError::Request(VfsError::Offline)) if !has_location => Ok(()),
        Err(RouteError::Request(error)) => Err(refused(error).into()),
        _ => Err(ListingError::VolumeMismatch),
    }
}

impl<'a> Trial<'a> {
    fn single(&self) -> bool {
        self.names.len() == 1
    }

    fn combined(&self) -> bool {
        matches!(self.store, Some(Store::Combined { .. }))
    }

    fn new_routes<const N: usize>(
        &self,
        account: &'a ironafs_budget::Account,
        live: &LiveRoute,
    ) -> Result<Routes<'a, 'a, N>, VfsError> {
        let file = live.file.ok_or(VfsError::Stale)?;
        Routes::new(
            account,
            live.scope,
            self.names,
            self.owner,
            file.peer,
            file.link.expires,
        )
    }

    fn observation(
        &self,
        context: EntryContext,
        entry: EntryValues,
        ticket: &Ticket,
    ) -> Result<Entry<'a>, ListingError> {
        Ok(Entry {
            key: *context.slot.get(&self.keys),
            call: ticket
                .location_call(self.owner)
                .ok_or(ListingError::VolumeMismatch)?,
            values: entry.evidence.values(),
            site: entry.site.ok().map(|(_, site)| site.row),
            // The accepted RW layouts carry no release flag.
            releasing: false,
        })
    }

    fn entry(
        &mut self,
        context: EntryContext,
        entry: EntryValues,
        ticket: &Ticket,
        live: &LiveRoute,
        deadline: BootDeadline,
    ) -> Result<Result<(), RouteError>, ListingError> {
        let observation = self.observation(context, entry, ticket)?;
        let store = self.store.as_mut().ok_or(ListingError::VolumeMismatch)?;
        Ok(with_store!(store, |store| store
            .request()
            .map_err(refused)?
            .check_entry(
                &observation,
                context.identity()?,
                live,
                deadline
            )))
    }
}

fn check_decision(
    context: EntryContext,
    entry: EntryValues,
    result: Result<(), RouteError>,
) -> Result<(), ListingError> {
    if result == context.qualify(entry) {
        return Ok(());
    }
    match result {
        Err(RouteError::Request(e)) => Err(refused(e).into()),
        _ => Err(ListingError::VolumeMismatch),
    }
}

#[cfg(test)]
impl<'a, D: Datagram> Owner<'a, D> {
    pub(crate) fn test_finish_with_receipt(
        &mut self,
    ) -> (Option<ironafs_budget::Reservation<'a>>, bool) {
        let receipt = self.take_route_receipt(None);
        (
            receipt,
            self.trial
                .as_ref()
                .is_some_and(|trial| trial.kept.is_some()),
        )
    }

    pub(crate) fn test_with_combined_store<T>(
        &mut self,
        apply: impl FnOnce(
            &mut FixedCombinedDirectories<'a>,
            &mut Routes<'a, 'a, 1>,
            RouteKey<'a>,
            &LiveRoute,
            &'a ironafs_budget::Account,
        ) -> T,
    ) -> Option<T> {
        let account = self.account?;
        let Ok(live) = self.live_route() else {
            return None;
        };
        let trial = self.trial.as_mut()?;
        let Some(Store::Combined {
            directories,
            routes,
        }) = &mut trial.store
        else {
            return None;
        };
        let [key, _] = trial.keys;
        Some(apply(directories, routes, key, &live, account))
    }

    /// Supplies or inspects a raw record without simulating a kept result.
    pub(crate) fn test_combined_location(&mut self, words: Option<&[u32; 197]>) -> bool {
        if let Some(seed) = words {
            return self
                .test_with_combined_store(|directories, routes, _, live, _| {
                    let directories = directories.directories();
                    directories.observe_location(routes, live, Some(seed), true, false);
                    directories.has_location()
                })
                .unwrap_or(false);
        }
        let Some(Store::Combined { directories, .. }) =
            self.trial.as_mut().and_then(|trial| trial.store.as_mut())
        else {
            return false;
        };
        directories.directories().has_location()
    }
}
