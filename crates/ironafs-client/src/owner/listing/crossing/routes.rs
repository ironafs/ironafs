// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The fixed names share an owner and at most one live request.

use ironafs_cache::routes::{
    Address, Entry, IdentityCheck, IdentityRefusal, LiveRoute, Replies, RequestMode, RouteError,
    RouteKey, RouteSerial, RouteValues, Routes, SiteIdentity,
};
use ironafs_proto::{
    Procedure, VolumeId, fs,
    vl::{GetAddrs, Lookup, Site},
};
use ironafs_rx::NotSentCause;
use ironafs_time::{BootDeadline, Stamp};
use ironafs_vfs::VfsError;

use super::{
    CrossingOperation, EntryContext, EntryValues, Ledger, ListingError, Location, LocationEvidence,
    Owner, PublishError, Server, Ticket, VolumeSlot, volume_root,
};
use crate::{Context, Datagram, MountConfig, OwnerStop};

// Maximum fresh listing workspace, including the crossing proof (byte account §5).
const FRESH: usize = 2_440_344;
// Old prefix plus gaps fit in one reply cap, and a replacement fits in a second.
// The request receipt leaves before the first reply allocation.
pub(super) const RX_PART: usize = 2 * 1_050_624;
const FRESH_READ: usize = 2_271_248;
const READ_RX_PART: usize = 2 * 264_192;
const _: () = {
    assert!(RX_PART as u64 == 2 * fs::REPLY_MAX);
    assert!(READ_RX_PART as u64 == 2 * fs::FileAssembly::RANGE_REPLY_MAX);
    assert!((FRESH_READ - READ_RX_PART) as u64 >= super::super::MAX_READ_RANGE);
    assert!(READ_RX_PART >= ironafs_rx::packet::PAYLOAD_MAX);
    assert!(READ_RX_PART as u64 >= 2 * Lookup::REPLY_CAP as u64);
    assert!(READ_RX_PART as u64 >= 2 * GetAddrs::REPLY_CAP as u64);
    assert!(READ_RX_PART as u64 >= 2 * fs::FetchStatus::REPLY_CAP as u64);
};

const fn rx_part(range: bool) -> usize {
    if range { READ_RX_PART } else { RX_PART }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct Pick {
    serial: RouteSerial,
    pub(super) location: Location,
    pub(super) evidence: LocationEvidence,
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
}

// Keep the slot count in the cache type. Dispatch only at its boundary so
// that even a borrowed request uses the same decisions for either count.
macro_rules! with_store {
    ($store:expr, |$s:ident| $body:expr) => {
        match $store {
            Store::One($s) => $body,
            Store::Two($s) => $body,
        }
    };
}

impl<'a> Store<'a> {
    pub(in crate::owner) fn begin_request(
        &mut self,
        room: ironafs_budget::Reservation<'a>,
        mode: RequestMode,
    ) -> Result<(), ironafs_budget::Reservation<'a>> {
        with_store!(self, |store| store.begin_request(room, mode))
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
    range_workspace: bool,
    closed: bool,
}

impl<D> Owner<'_, D> {
    pub(crate) fn has_trial(&self) -> bool {
        self.trial.is_some()
    }

    pub(in crate::owner) fn single_trial(&self) -> bool {
        self.trial.as_ref().is_some_and(Trial::single)
    }

    pub(crate) fn unbind_routes(&mut self) {
        self.close_routes();
        if self.trial.take().is_some() {
            self.route_identity = None;
        }
    }

    pub(crate) fn finish_routes(&mut self) {
        if let Some(trial) = &mut self.trial {
            if trial.deadline.take().is_some()
                && let Some(store) = &mut trial.store
            {
                with_store!(store, |store| {
                    drop(store.finish_request());
                });
            }
            trial.pending = None;
            trial.choices = [None; 2];
            trial.end = None;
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
            with_store!(store, |store| {
                store.close();
            });
            trial.closed = true;
        }
    }

    pub(in crate::owner) fn route_end(&self) -> Option<BootDeadline> {
        self.trial.as_ref()?.end
    }
}

impl<'a, D: Datagram> Owner<'a, D> {
    pub(crate) fn bind_routes(
        &mut self,
        config: &MountConfig<'_>,
        names: &'a [&'a str],
        (owner, cell): (u64, u64),
    ) -> Result<(), VfsError> {
        let ([address], [binding, rest @ ..]) = (config.file_addresses, names) else {
            return Err(VfsError::OutOfRange);
        };
        if binding.as_bytes() != config.volume {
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
            range_workspace: false,
            choices: [None; 2],
            pending: None,
            serial: None,
            end: None,
            veto: None,
            closed: false,
        });
        Ok(())
    }

    pub(crate) fn install_routes(&mut self) -> Result<(), VfsError> {
        let live = self.live_route().map_err(|_| VfsError::Stale)?;
        let trial = self.trial.as_mut().ok_or(VfsError::Stale)?;
        let account = self.account.ok_or(VfsError::Busy)?;
        trial.store = Some(if trial.single() {
            Store::One(trial.new_routes(account, &live)?)
        } else {
            Store::Two(trial.new_routes(account, &live)?)
        });
        Ok(())
    }

    pub(super) fn begin_routes(
        &mut self,
        deadline: ironafs_time::Deadline,
        operation: CrossingOperation,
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
            with_store!(store, |store| store.reap(&live));
            let reading = matches!(operation, CrossingOperation::Read { length: 1.., .. });
            let fresh = if reading { FRESH_READ } else { FRESH };
            if let Some(mut room) = self.account.and_then(|a| a.reserve(fresh).ok()) {
                room.release(rx_part(reading))
                    .map_err(|_| ListingError::Allocation)?;
                let end = deadline.boot_at().ok_or(ListingError::VolumeMismatch)?;
                store
                    .begin_request(room, RequestMode::Serving)
                    .map_err(|_| ListingError::VolumeMismatch)?;
                trial.deadline = Some(end);
                trial.range_workspace = reading;
            } else if reading {
                return Err(ListingError::Allocation);
            }
        }
        Ok(())
    }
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

    pub(in crate::owner) fn sent(&mut self, ticket: &Ticket) -> Result<(), VfsError> {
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
        let store = self.store.as_mut().ok_or(VfsError::Stale)?;
        with_store!(store, |store| {
            let mut request = store.request()?;
            let end = request.check(live, deadline)?;
            self.end = (end < deadline).then_some(end);
            for choice in self.choices.iter().flatten() {
                if let Source::Borrowed(Ok(pick)) = choice.source {
                    let key = *choice.context.slot.get(&self.keys);
                    let pair = request.pair(key, pick.serial, live, deadline)?;
                    let file = live.file.ok_or(VfsError::Stale)?;
                    pair.check_file(
                        pick.location.root.volume,
                        pick.location.site.server,
                        file.peer,
                    )?;
                }
            }
        });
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
        self.identity()
            .map_err(|_| RouteError::Request(VfsError::Stale))?
            .qualify(
                entry.evidence.values(),
                entry.site.is_ok(),
                self.slot == VolumeSlot::Second,
            )
    }
}

fn refused(error: VfsError) -> PublishError {
    match error {
        VfsError::TimedOut => PublishError::Refused(NotSentCause::Deadline),
        VfsError::Interrupted => PublishError::Refused(NotSentCause::Cancelled),
        _ => PublishError::Stale,
    }
}

impl<D: Datagram> Owner<'_, D> {
    pub(in crate::owner) fn guard_routes(&mut self, now: Stamp) -> Result<(), PublishError> {
        if self.trial.as_ref().is_none_or(|t| t.deadline.is_none()) {
            return Ok(());
        }
        let live = self.facts_at(now)?;
        self.trial
            .as_mut()
            .ok_or(PublishError::Stale)?
            .guard(&live)
            .map_err(refused)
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
                    let (volume, ro, server) = pair
                        .values()
                        .complete()
                        .ok_or(ListingError::VolumeMismatch)?;
                    let core::net::IpAddr::V4(address) = pair.site().1.ip() else {
                        return Err(ListingError::VolumeMismatch);
                    };
                    Source::Borrowed(Ok(Pick {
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
                    }))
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
            if let Some(_rx) = self
                .account
                .and_then(|account| account.reserve(rx_part(trial.range_workspace)).ok())
            {
                let _ = store.stage().map_err(refused)?;
            }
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

    pub(super) fn fresh_entry(
        &mut self,
        context: EntryContext,
        entry: EntryValues,
        ticket: &Ticket,
        ledger: Option<(&mut Ledger, usize)>,
    ) -> Result<bool, ListingError> {
        if self.trial.is_none() {
            return Ok(false);
        }
        let live = self.snapshot()?;
        self.check_fresh(ticket, live.sample)?;
        let trial = self.trial.as_mut().ok_or(ListingError::VolumeMismatch)?;
        let Some(deadline) = trial.deadline else {
            return Ok(false);
        };
        let (ledger, cursor) = ledger.ok_or(ListingError::VolumeMismatch)?;
        let result = trial.entry(context, entry, ticket, &live, deadline)?;
        let finished = result == Err(RouteError::Identity(IdentityRefusal::Open));
        let choice = Choice {
            cursor,
            context,
            source: Source::Fresh(trial.serial),
        };
        trial.record(ledger, choice);
        if finished {
            ledger.finished = true;
            self.idle_change();
        }
        check_decision(context, entry, result)?;
        Ok(finished)
    }

    pub(super) fn admit_route(
        &mut self,
        context: EntryContext,
        entry: EntryValues,
        tickets: (&Ticket, &Ticket),
        returned: ironafs_proto::ServerUuid,
        location: Option<Location>,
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
        let replies = Replies {
            entry,
            address,
            file: live.file,
            check: context.identity()?,
        };
        let store = trial.store.as_mut().ok_or(ListingError::VolumeMismatch)?;
        let rx = self
            .account
            .and_then(|account| account.reserve(rx_part(trial.range_workspace)).ok());
        match with_store!(store, |store| {
            let mut request = store.request().map_err(refused)?;
            if rx.is_none() {
                request.release_staging();
            }
            request.admit(&replies, &live, deadline)
        }) {
            Ok(_) if location.is_some() => Ok(()),
            Err(RouteError::Request(VfsError::Offline)) if location.is_none() => Ok(()),
            Err(RouteError::Request(e)) => Err(refused(e).into()),
            _ => Err(ListingError::VolumeMismatch),
        }
    }

    pub(super) fn recheck_routes(
        &mut self,
        ledger: &Ledger,
        now: Stamp,
    ) -> Result<(), PublishError> {
        let Some(trial) = &self.trial else {
            return Ok(());
        };
        if trial.choices != ledger.routes {
            return Err(PublishError::Stale);
        }
        let Some(deadline) = trial.deadline else {
            return Ok(());
        };
        let live = self.facts_at(now)?;
        for choice in ledger.routes.iter().flatten() {
            let context = choice.context;
            match choice.source {
                Source::Borrowed(_) => {
                    if self.selected(context, &live).ok() != Some(Some(choice.source)) {
                        return Err(PublishError::Stale);
                    }
                }
                Source::Fresh(_) => {
                    let (proof, ticket) = ledger.fresh(choice.cursor).ok_or(PublishError::Stale)?;
                    if proof.context != context
                        || context.qualify(proof.entry).is_err() && {
                            let trial = self.trial.as_mut().ok_or(PublishError::Stale)?;
                            trial
                                .entry(context, proof.entry, ticket, &live, deadline)
                                .ok()
                                != Some(context.qualify(proof.entry))
                        }
                    {
                        return Err(PublishError::Stale);
                    }
                }
            }
        }
        Ok(())
    }
}

impl<'a> Trial<'a> {
    fn single(&self) -> bool {
        self.names.len() == 1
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
