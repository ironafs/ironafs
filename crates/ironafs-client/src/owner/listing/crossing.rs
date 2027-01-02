// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Qualification and fences for mounts with fixed names.

use core::net::Ipv4Addr;
use ironafs_cache::location::LocationUse;
use std::sync::Arc;

use ironafs_proto::{
    DataVersion, Error, ErrorKind, FileId, ObjectKind, Operation, Procedure,
    fs::{self, FetchPlan, LinkKind, Status, StatusRecord, StatusReply},
    vl::{self, Lookup},
};
use ironafs_rx::Peer;
use ironafs_time::{Deadline, WatchRef};
use ironafs_vfs::{HandleId, Name};

use super::{
    ListingError, ListingFence, ListingRequest, Location, LocationEvidence, MAX_VOLUME_ID,
    ReadMode, VolumeRead, decode_entry, entry_evidence, invalid_link_target, known_status,
    link_status, require_kind, volume_root,
};
use crate::{
    Datagram, Owner, PublishError, Server, Ticket,
    mount_tables::{
        chains::{Edge, MAX_DEPTH, VolumeSlot},
        handles::Locations,
    },
};

mod proof;
mod routes;
pub(super) use proof::{Contents, Evidence, FetchProof, FileObservation, Ledger};
use proof::{EntryProof, MountText, Names, Origin, Qualification};
use routes::FindingPrefix;
pub(in crate::owner) use routes::Trial;
pub(super) use routes::{LookupDecoder, WholeFetch};

const STARTUP_TICKETS: usize = 6;

pub(super) fn check_range(length: u64) -> Result<(), ListingError> {
    if length > super::MAX_READ_RANGE {
        return Err(ListingError::Plan(Error {
            procedure: Procedure::FetchData64,
            kind: ErrorKind::RangeNotSupported,
            field: "range length",
        }));
    }
    Ok(())
}

fn valid_pair(binding: &[u8], second: &[u8]) -> bool {
    fs::valid_mount_volume_name(binding) && fs::valid_mount_volume_name(second) && binding != second
}

impl<D: Datagram> Owner<'_, D> {
    /// Qualifies all names before opening the file connection.
    pub(crate) fn start_crossing<const COMBINED: bool>(
        &mut self,
        request: &ListingRequest<'_>,
        second: &[u8],
    ) -> Result<FileId, ListingError> {
        let single = self.single_trial();
        let target = (!single).then_some(second);
        let prepared = self.prepare_roots(request, target);
        if single && prepared.is_err() {
            self.claim_deadline(request.deadline)?;
        }
        let (tickets, binding, root) = prepared?;
        self.claim_crossing::<COMBINED>(request, &tickets)?;
        if single {
            root_directory(root, false)?;
        }
        Ok(binding)
    }

    fn prepare_roots(
        &mut self,
        request: &ListingRequest<'_>,
        second: Option<&[u8]>,
    ) -> Result<(Vec<Ticket>, FileId, StatusRecord), ListingError> {
        let binding = request.volume;
        if second.is_some_and(|name| !valid_pair(binding, name)) {
            return Err(ListingError::Plan(Error {
                procedure: Procedure::GetEntryByName,
                kind: ErrorKind::NameInvalid,
                field: "mount volume names",
            }));
        }
        let [fixed_address] = request.file_addresses else {
            return Err(offline(Procedure::GetAddrs, "fixed fileserver address"));
        };
        let mut tickets = Vec::new();
        self.begin_listing(request)?;
        let location =
            self.qualify_crossing(request, binding, *fixed_address, None, (&mut tickets, None))?;
        let target = second
            .map(|name| {
                self.qualify_crossing(
                    request,
                    name,
                    *fixed_address,
                    Some(location),
                    (&mut tickets, None),
                )
            })
            .transpose()?;
        let connection = self.listing_connection(
            Procedure::FetchStatus,
            location.address,
            Some(location.site.server),
        )?;
        let mut read = VolumeRead::new(
            request,
            ReadMode::Startup(VolumeSlot::Binding),
            location,
            connection,
            tickets,
        );
        let (root, _, _) = read.status_record(self, location.root)?;
        if let Some(target) = target {
            root_directory(root, false)?;
            read.mode = ReadMode::Startup(VolumeSlot::Second);
            read.crossing_root(self, target, false)?;
        }
        Ok((read.tickets, location.root, root))
    }

    pub(super) fn retire_changed_file(
        &mut self,
        server: Option<ironafs_proto::ServerUuid>,
        peer: Option<Peer>,
    ) -> Result<(), ListingError> {
        if let Some((id, previous)) = self.file_connection
            && (server.is_some_and(|server| server != previous)
                || peer.is_some_and(|peer| {
                    self.links
                        .get(&id)
                        .is_some_and(|link| link.wire.peer != peer)
                }))
        {
            self.retire(id)
                .map_err(|cause| ListingError::Close(Server::File, cause))?;
        }
        Ok(())
    }

    /// Check the entry before resolving its address. A single name owns
    /// the file link exclusively, even when its new route is refused.
    fn qualify_crossing(
        &mut self,
        request: &ListingRequest<'_>,
        name: &[u8],
        fixed_address: Ipv4Addr,
        binding: Option<Location>,
        (tickets, mut live): (&mut Vec<Ticket>, Option<(&mut Ledger, EntryContext)>),
    ) -> Result<Location, ListingError> {
        let context = live
            .as_ref()
            .map_or(EntryContext::startup(binding), |(_, ctx)| *ctx);
        if let Some((ledger, _)) = &mut live
            && let Some(hit) = self.select_route(
                ledger,
                context,
                tickets.len(),
                name,
                request.cancel.as_ref(),
            )?
        {
            return Ok(hit);
        }
        reserve_crossing_call(tickets, &mut live)?;
        let connection =
            self.listing_connection(Procedure::GetEntryByName, request.location, None)?;
        let lookup = Lookup::new(name, name, vl::Version::ReadWrite)?;
        let reply =
            self.entry_reply(request, connection, lookup, ListingFence::Checked(tickets))?;
        let mut ticket = reply
            .ticket
            .ok_or(ListingError::Stale(Procedure::GetEntryByName))?;
        let decoded = self.checked_reply(
            connection,
            decode_entry(lookup, &reply.reply.bytes).map_err(ListingError::from),
        )?;
        let entry = EntryValues::decoded(&decoded);
        let evidence = entry.evidence;
        ticket.volume = evidence.read_write_id;
        let entry_index = tickets.len();
        let (flags, site, record) = self.record_entry(
            context,
            (entry, &decoded),
            (&ticket, reply.comparison_refusal),
            tickets,
            live.as_mut().map(|(ledger, _)| &mut **ledger),
            request.cancel.as_ref(),
        )?;
        reserve_crossing_call(tickets, &mut live)?;
        let (address, address_ticket, returned) = self.site_reply(
            request,
            connection,
            site,
            &ticket,
            ListingFence::Checked(tickets),
        )?;
        if !self.combined_trial() {
            self.crossing_fence(tickets, request.cancel.as_ref())?;
        }
        let mut address_ticket = address_ticket.ok_or(ListingError::Stale(Procedure::GetAddrs))?;
        let resolved = address.map(|address| self.server_peer(Server::File, address));
        address_ticket
            .record_resolution(resolved)
            .map_err(|cause| ListingError::NotSent(Procedure::GetAddrs, cause))?;
        if self.single_trial() && !self.combined_trial() {
            self.retire_changed_file(None, resolved)?;
        }
        let peer = self.server_peer(Server::File, fixed_address);
        let allowed = self.check_listing_peer(Server::File, peer).is_ok();
        let route = address_route(resolved, peer, allowed);
        let location = Location {
            root: volume_root(evidence.read_write_id.ok_or(ListingError::VolumeMismatch)?),
            flags,
            site,
            address: fixed_address,
        };
        let opens = live
            .as_ref()
            .map_or(&[][..], |(ledger, _)| ledger.opens.as_slice());
        self.admit_route(
            context,
            entry,
            (&ticket, &address_ticket),
            returned,
            (route.is_ok().then_some(location), record, opens),
        )?;
        if let Some((ledger, _)) = &mut live {
            ledger.push(
                &address_ticket,
                Evidence::Address {
                    slot: context.slot,
                    entry_index,
                    peer: resolved,
                    site,
                    allowed,
                    route,
                },
            );
        }
        tickets.push(address_ticket);
        route?;
        Ok(location)
    }

    fn record_entry(
        &mut self,
        context: EntryContext,
        (entry, decoded): (EntryValues, &vl::LookupReply<'_>),
        (ticket, refusal): (&Ticket, Option<super::CallError>),
        tickets: &mut Vec<Ticket>,
        mut ledger: Option<&mut Ledger>,
        cancel: &dyn ironafs_time::Watch,
    ) -> Result<(u32, vl::Site, Option<LocationUse>), ListingError> {
        let evidence = entry.evidence;
        let (record, use_reply) = if self.combined_trial() {
            let ledger = ledger.as_deref_mut().ok_or(ListingError::VolumeMismatch)?;
            (
                Some(self.observe_combined_entry(
                    context,
                    entry,
                    (ticket, refusal),
                    &decoded.location_words(),
                    (ledger, tickets),
                    cancel,
                )?),
                Ok(()),
            )
        } else {
            (
                None,
                self.fresh_entry(
                    context,
                    entry,
                    (ticket, refusal),
                    (ledger.as_deref_mut(), tickets),
                    cancel,
                )?,
            )
        };
        let retired = record == Some(LocationUse::Retire);
        let (route, finished) = if retired {
            (Err(ListingError::VolumeMismatch), context.handle.is_some())
        } else {
            context.route(entry, self.has_trial())
        };
        if !retired && (finished || context.changed(evidence)) {
            self.idle_change();
        }
        if let Some(ledger) = &mut ledger {
            ledger.finished |= finished;
        }
        use_reply?;
        if self.single_trial() {
            let retirement = self.retire_changed_file(evidence.server, None);
            if route.is_ok() {
                retirement?;
            }
        }
        if let Some(ledger) = ledger {
            ledger.push(
                ticket,
                Evidence::Entry(EntryProof {
                    context,
                    entry,
                    route,
                }),
            );
        }
        tickets.push(ticket.clone());
        route.map(|(flags, site)| (flags, site, record))
    }

    fn claim_crossing<const COMBINED: bool>(
        &mut self,
        request: &ListingRequest<'_>,
        tickets: &[Ticket],
    ) -> Result<(), ListingError> {
        let drained = self.drain(tickets, request.cancel.as_ref(), Some(request.deadline));
        let now = self
            .claim_sample(request.deadline)
            .map_err(ListingError::Publish)?;
        self.crossing_claim_evidence(tickets, request.cancel.as_ref(), now, drained, COMBINED)?;
        self.crossing_at(tickets, request.cancel.as_ref(), Some(now))?;
        self.check(Server::File, None, false)
            .map_err(|cause| ListingError::Publish(PublishError::Refused(cause)))
    }
}

impl VolumeRead<'_> {
    fn crossing_root(
        &mut self,
        owner: &mut Owner<'_, impl Datagram>,
        location: Location,
        replay: bool,
    ) -> Result<Status, ListingError> {
        self.location = location;
        let (root, _, _) = self.status_record(owner, location.root)?;
        root_directory(root, replay)
    }
}

fn root_directory(status: StatusRecord, replay: bool) -> Result<Status, ListingError> {
    match status {
        StatusRecord::Known(root) if root.status.kind() == ObjectKind::Directory => Ok(root.status),
        _ if replay => Err(ListingError::VolumeMismatch),
        StatusRecord::Known(root) if root.status.kind() == ObjectKind::File => {
            Err(ListingError::DirectoryExpected)
        }
        _ => Err(ListingError::LinkOrMount),
    }
}

pub(super) fn reserve_startup_ticket(tickets: &mut Vec<Ticket>) -> Result<(), ListingError> {
    if tickets.len() >= STARTUP_TICKETS {
        return Err(ListingError::CallLimit);
    }
    tickets
        .try_reserve_exact(1)
        .map_err(|_| ListingError::Allocation)
}

fn offline(procedure: Procedure, field: &'static str) -> ListingError {
    offline_error(procedure, field).into()
}

fn offline_error(procedure: Procedure, field: &'static str) -> Error {
    Error {
        procedure,
        kind: ErrorKind::Offline,
        field,
    }
}

#[derive(Clone, Copy)]
struct EntryValues {
    evidence: LocationEvidence,
    site: Result<(u32, vl::Site), Error>,
}

impl EntryValues {
    fn decoded(decoded: &vl::LookupReply<'_>) -> Self {
        Self {
            evidence: entry_evidence(decoded),
            site: decoded.entry.and_then(|entry| {
                entry
                    .sites()
                    .next()
                    .map(|site| (entry.flags, site))
                    .ok_or_else(|| offline_error(Procedure::GetEntryByName, "read/write site"))
            }),
        }
    }

    /// Checks the retained shape of an accepted read/write lookup.
    fn matches_decoder(self) -> bool {
        let LocationEvidence {
            read_write_id,
            read_only_id,
            server,
        } = self.evidence;
        if [read_write_id, read_only_id]
            .into_iter()
            .flatten()
            .any(|id| !(1..=MAX_VOLUME_ID).contains(&id.0))
        {
            return false;
        }
        match self.site {
            Ok((
                0x1000 | 0x3000,
                vl::Site {
                    server: chosen,
                    flags: 0x14,
                    row: 0,
                },
            )) => read_write_id.is_some() && server == Some(chosen),
            Err(Error {
                procedure: Procedure::GetEntryByName,
                kind: ErrorKind::Offline,
                field: "site flags",
            }) => server.is_none(),
            Err(Error {
                procedure: Procedure::GetEntryByName,
                kind: ErrorKind::Offline,
                field: "volume id",
            }) => read_write_id.is_none() && server.is_some(),
            _ => false,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct EntryContext {
    slot: VolumeSlot,
    binding: Option<Location>,
    expected: Option<FileId>,
    opening: bool,
    handle: Option<Locations>,
}

impl EntryContext {
    fn startup(binding: Option<Location>) -> Self {
        Self {
            slot: if binding.is_some() {
                VolumeSlot::Second
            } else {
                VolumeSlot::Binding
            },
            binding,
            expected: None,
            opening: false,
            handle: None,
        }
    }

    fn changed(self, evidence: LocationEvidence) -> bool {
        self.expected
            .zip(evidence.read_write_id)
            .is_some_and(|(root, id)| root.volume != id)
    }

    fn route(
        self,
        entry: EntryValues,
        trial: bool,
    ) -> (Result<(u32, vl::Site), ListingError>, bool) {
        if trial {
            use ironafs_cache::routes::{IdentityRefusal, RouteError};
            return match self.qualify(entry) {
                Ok(()) => (entry.site.map_err(ListingError::from), false),
                Err(RouteError::Identity(reason)) => (
                    Err(ListingError::VolumeMismatch),
                    reason == IdentityRefusal::Open,
                ),
                Err(RouteError::Request(ironafs_vfs::VfsError::Offline)) => (
                    Err(offline(Procedure::GetEntryByName, "incarnation evidence")),
                    false,
                ),
                Err(_) => (Err(ListingError::VolumeMismatch), false),
            };
        }
        let evidence = entry.evidence;
        if let Some(handle) = self.handle
            && handle.compare(self.slot, evidence) == Err(ironafs_vfs::VfsError::Stale)
        {
            return (Err(ListingError::VolumeMismatch), true);
        }
        let route = (|| {
            if let Some(id) = evidence.read_write_id
                && (self.expected.is_some_and(|root| root.volume != id)
                    || self
                        .binding
                        .is_some_and(|binding| binding.root.volume == id))
            {
                return Err(ListingError::VolumeMismatch);
            }
            if evidence.read_write_id.is_none()
                || ((self.opening || self.handle.is_some()) && evidence.require_complete().is_err())
            {
                return Err(offline(Procedure::GetEntryByName, "incarnation evidence"));
            }
            let (flags, site) = entry.site?;
            if self
                .binding
                .is_some_and(|binding| binding.site.server != site.server)
            {
                return Err(ListingError::VolumeMismatch);
            }
            Ok((flags, site))
        })();
        (route, false)
    }
}

fn address_route(returned: Option<Peer>, fixed: Peer, allowed: bool) -> Result<(), ListingError> {
    if returned != Some(fixed) {
        return Err(offline(Procedure::GetAddrs, "fixed fileserver address"));
    }
    if !allowed {
        return Err(offline(Procedure::GetAddrs, "fixed fileserver peer"));
    }
    Ok(())
}

fn reserve_crossing_call(
    tickets: &mut Vec<Ticket>,
    live: &mut Option<(&mut Ledger, EntryContext)>,
) -> Result<(), ListingError> {
    if let Some((ledger, _)) = live {
        ledger.reserve(tickets)
    } else {
        reserve_startup_ticket(tickets)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum CrossingOperation {
    Lookup,
    Status,
    Access,
    Search,
    Information(ObjectKind),
    OpenDirectory,
    ReadDirectory(Option<(DataVersion, usize)>),
    KeptDirectory(ironafs_vfs::Cookie),
    Read { offset: u64, length: u64 },
    Link,
}

impl Ledger {
    pub(super) fn single(&self) -> bool {
        self.names.get(VolumeSlot::Second).is_empty()
    }

    fn follows(&self, status: Status) -> bool {
        !self.single() && needs_mount_text(status)
    }
}

impl CrossingOperation {
    pub(super) fn status_decision(
        self,
        status: StatusReply,
        single: bool,
    ) -> Result<(), ListingError> {
        match self {
            Self::Status => check_attributes(status.status),
            Self::Information(kind) if status.status.kind() == kind => {
                check_attributes(status.status)
            }
            Self::OpenDirectory => {
                require_kind(status, ObjectKind::Directory, single)?;
                FetchPlan::from_status(status, 0)
                    .map(|_| ())
                    .map_err(ListingError::Plan)
            }
            Self::Search => match status.status.kind() {
                ObjectKind::Directory => Ok(()),
                ObjectKind::Link
                    if status.status.link_kind(None) != Some(LinkKind::SymbolicLink) =>
                {
                    Err(ListingError::LinkOrMount)
                }
                ObjectKind::File | ObjectKind::Link => {
                    Err(ListingError::Denied(Procedure::FetchStatus))
                }
            },
            Self::Access if status.status.kind() == ObjectKind::Link => link_status(status),
            Self::Access => FetchPlan::from_status(status, 0)
                .map(|_| ())
                .map_err(ListingError::Plan),
            Self::Information(_)
            | Self::Lookup
            | Self::ReadDirectory(_)
            | Self::KeptDirectory(_)
            | Self::Read { .. }
            | Self::Link => Err(ListingError::VolumeMismatch),
        }
    }

    pub(super) fn status_grant(self, kind: ObjectKind) -> Option<Operation> {
        match self {
            Self::Search if kind == ObjectKind::Directory => Some(Operation::Search),
            Self::OpenDirectory if kind == ObjectKind::Directory => Some(Operation::ReadDirectory),
            Self::Lookup
            | Self::Status
            | Self::Access
            | Self::Search
            | Self::Information(_)
            | Self::OpenDirectory
            | Self::ReadDirectory(_)
            | Self::KeptDirectory(_)
            | Self::Read { .. }
            | Self::Link => None,
        }
    }

    pub(super) fn directory_decision(
        self,
        status: Status,
        count: usize,
    ) -> Result<(), ListingError> {
        if let Self::ReadDirectory(Some(previous)) = self
            && status.extent().map(|(_, version)| (version, count)) != Some(previous)
        {
            return Err(ListingError::VolumeMismatch);
        }
        Ok(())
    }
}

/// Replay needs the same directory. New paths use the mount's kind and size order.
pub(super) fn directory_plan(
    record: StatusRecord,
    replay: bool,
    single: bool,
    revalidation: bool,
) -> Result<(StatusReply, FetchPlan), ListingError> {
    super::require_extent(record)?;
    let status = known_status(record, replay)?;
    if (replay || revalidation) && status.status.kind() != ObjectKind::Directory {
        return Err(ListingError::VolumeMismatch);
    }
    require_kind(status, ObjectKind::Directory, single)?;
    let plan = FetchPlan::from_status(status, 0).map_err(ListingError::Plan)?;
    Ok((status, plan))
}

fn selected_child(
    selected: Option<FileId>,
    recorded: Option<FileId>,
) -> Result<FileId, ListingError> {
    match (selected, recorded) {
        (None, None) => Err(ListingError::NameAbsent),
        (Some(child), Some(point)) if child != point => Err(ListingError::VolumeMismatch),
        (Some(child), _) => Ok(child),
        (None, Some(_)) => Err(ListingError::VolumeMismatch),
    }
}

fn needs_mount_text(status: Status) -> bool {
    status.kind() == ObjectKind::Link && status.link_kind(None).is_none()
}

pub(crate) fn check_attributes(status: Status) -> Result<(), ListingError> {
    if needs_mount_text(status) {
        return Err(ListingError::LinkOrMount);
    }
    status.client_mtime().map(|_| ()).map_err(|_| {
        Error {
            procedure: Procedure::FetchStatus,
            kind: ErrorKind::ReplyInvalid,
            field: "status.client_mtime",
        }
        .into()
    })
}

pub(crate) struct CrossingDecision {
    pub(crate) file: FileId,
    pub(crate) operation: CrossingOperation,
    pub(crate) outcome: Result<(), ListingError>,
    pub(crate) component: Option<Name>,
}

pub(crate) struct CrossingClaim {
    pub(crate) decision: CrossingDecision,
    pub(crate) opening: bool,
    pub(crate) handle: Option<Locations>,
}

pub(crate) struct CrossingInput<'a> {
    pub(crate) second: &'a [u8],
    pub(crate) name: Option<&'a Name>,
    pub(crate) binding_root: FileId,
    pub(crate) file: FileId,
    pub(crate) operation: CrossingOperation,
    pub(crate) replay: Vec<Edge>,
    pub(crate) opening: bool,
    pub(crate) prospective_open: Option<HandleId>,
    pub(crate) page_handle: Option<HandleId>,
    pub(crate) handle: Option<Locations>,
    pub(crate) tables: Option<&'a crate::mount_tables::MountTables>,
}

pub(crate) struct CrossingOutcome<T> {
    pub(crate) answer: Result<T, ListingError>,
    pub(crate) check: Option<CrossingCheck>,
    pub(crate) locations: [Option<LocationEvidence>; 2],
    pub(crate) finished: bool,
    pub(crate) retired: bool,
}

pub(crate) struct CrossingCheck {
    owner: Arc<()>,
    sequence: u64,
    deadline: Deadline,
    cancel: WatchRef,
    ledger: Ledger,
    tickets: Vec<Ticket>,
    replay: Vec<Edge>,
    binding_root: FileId,
    request: Option<ironafs_vfs::RequestId>,
    #[cfg(test)]
    pub(crate) disposed: DisposalFlag,
}

#[cfg(test)]
#[derive(Default)]
pub(crate) struct DisposalFlag(pub(crate) Arc<std::sync::atomic::AtomicBool>);

#[cfg(test)]
impl Drop for DisposalFlag {
    fn drop(&mut self) {
        self.0.store(true, std::sync::atomic::Ordering::Relaxed);
    }
}

impl CrossingCheck {
    pub(crate) fn bind_request(&mut self, request: ironafs_vfs::RequestId) {
        self.request = Some(request);
    }

    pub(crate) fn matches_request(&self, request: ironafs_vfs::RequestId) -> bool {
        self.request == Some(request)
    }

    pub(crate) fn kind_tickets(&self) -> &[Ticket] {
        &self.tickets
    }

    #[cfg(test)]
    pub(crate) fn test_files(
        &self,
    ) -> impl Iterator<
        Item = (
            FileId,
            StatusRecord,
            Option<ironafs_cache::proof::Fence>,
            Option<(Operation, ironafs_cache::directory::ObservationUse)>,
        ),
    > + '_ {
        self.ledger
            .test_files()
            .map(|(ticket, file)| (file.fid, file.record, ticket.file_fence(), file.observed))
    }

    #[cfg(test)]
    pub(crate) fn test_open_values(&self) -> &[ironafs_cache::routes::RouteValues] {
        &self.ledger.opens
    }
}

impl<D: Datagram> Owner<'_, D> {
    /// Drains and funds the walk before selecting a retained or fresh parent.
    fn begin_crossing(
        &mut self,
        request: &ListingRequest<'_>,
        input: &CrossingInput<'_>,
        tickets: &mut Vec<Ticket>,
        ledger: &mut Ledger,
        tables: Option<&crate::mount_tables::MountTables>,
    ) -> Result<(), ListingError> {
        if self.single_trial() {
            if let CrossingOperation::Read { length, .. } = input.operation {
                check_range(length)?;
            }
            fs::FetchStatus::new(input.file)?;
        }
        self.begin_listing(request)?;
        self.begin_routes(request.deadline)?;
        if let Some(trial) = &mut self.trial {
            trial.page_handle = input
                .page_handle
                .filter(|_| input.operation == CrossingOperation::ReadDirectory(None));
        }
        if self.combined_trial() {
            let tables = tables
                .or(input.tables)
                .ok_or(ListingError::VolumeMismatch)?;
            ledger.reserve_combined(tickets, tables, input.binding_root.volume, &input.replay)?;
        } else {
            ledger.reserve_workspace(tickets, input.operation, input.replay.len())?;
        }
        ledger.qualification = if self.combined_trial() {
            Qualification::Combined
        } else if self.has_trial() {
            Qualification::Routes
        } else {
            Qualification::Fresh
        };
        if self.combined_trial()
            && let Some(name) = input.name
            && let Some((child, values)) =
                self.select_kept_name(input.file, name, request.cancel.as_ref())?
        {
            ledger.opens.push(values);
            ledger.origin = Origin::KeptName(child);
        }
        Ok(())
    }

    fn crossing_binding(
        &mut self,
        request: &ListingRequest<'_>,
        input: &CrossingInput<'_>,
        tickets: &mut Vec<Ticket>,
        ledger: &mut Ledger,
    ) -> Result<Location, ListingError> {
        let [fixed] = request.file_addresses else {
            return Err(offline(Procedure::GetAddrs, "fixed fileserver address"));
        };
        let context = EntryContext {
            slot: VolumeSlot::Binding,
            binding: None,
            expected: Some(input.binding_root),
            opening: input.opening,
            handle: input.handle,
        };
        self.qualify_crossing(
            request,
            request.volume,
            *fixed,
            None,
            (tickets, Some((ledger, context))),
        )
    }

    pub(crate) fn prepare_crossing<T>(
        &mut self,
        request: &ListingRequest<'_>,
        input: CrossingInput<'_>,
        operation: impl FnMut(&mut Self, &mut VolumeRead<'_>) -> Result<T, ListingError>,
    ) -> CrossingOutcome<T> {
        self.prepare_crossing_with_local(request, input, operation, |_, _| Ok(None), None)
    }

    pub(crate) fn prepare_crossing_with_local<T>(
        &mut self,
        request: &ListingRequest<'_>,
        input: CrossingInput<'_>,
        mut operation: impl FnMut(&mut Self, &mut VolumeRead<'_>) -> Result<T, ListingError>,
        mut local: impl FnMut(
            &mut Self,
            &mut crate::mount_tables::MountTables,
        ) -> Result<Option<T>, ListingError>,
        mut tables: Option<&mut crate::mount_tables::MountTables>,
    ) -> CrossingOutcome<T> {
        self.pending_read = None;
        let mut tickets = Vec::new();
        let mut ledger = Ledger::new(request.volume, input.second);
        ledger.kind = Some(input.operation);
        ledger.prospective_open = input.prospective_open;
        let mut locations = [None; 2];
        let mut ready = self.begin_crossing(
            request,
            &input,
            &mut tickets,
            &mut ledger,
            tables.as_deref(),
        );
        let answer = loop {
            let current = ready.and_then(|()| {
                if ledger.origin == Origin::KeptName(None) {
                    ledger.checked = true;
                    return Err(ListingError::NameAbsent);
                }
                if let Some(tables) = tables.as_deref_mut() {
                    let prepared = local(self, tables);
                    if self.kept_page_active() {
                        let handle = input.page_handle.ok_or(ListingError::VolumeMismatch)?;
                        ledger.origin =
                            if matches!(input.operation, CrossingOperation::KeptDirectory(_)) {
                                Origin::KeptPage(handle)
                            } else {
                                Origin::KeptStart(handle)
                            };
                    }
                    if let Some(value) = prepared? {
                        ledger.checked = true;
                        return Ok(value);
                    }
                }
                let binding = self.crossing_binding(request, &input, &mut tickets, &mut ledger)?;
                ledger.checked = false;
                let connection = self.listing_connection(
                    Procedure::FetchStatus,
                    binding.address,
                    Some(binding.site.server),
                )?;
                let mut read = VolumeRead::new(
                    request,
                    ReadMode::Mount,
                    binding,
                    connection,
                    core::mem::take(&mut tickets),
                );
                read.crossing = Some(core::mem::replace(
                    &mut ledger,
                    Ledger::new(request.volume, input.second),
                ));
                let answer = read
                    .replay_crossing(self, &input, binding, binding.address)
                    .and_then(|()| {
                        read.ledger()?.begin_operation(input.file);
                        operation(self, &mut read)
                    });
                tickets = read.tickets;
                ledger = read.crossing.ok_or(ListingError::VolumeMismatch)?;
                locations = ledger.locations();
                answer
            });
            if !matches!(
                ledger.origin,
                Origin::KeptName(_) | Origin::KeptStart(_) | Origin::KeptPage(_)
            ) || !matches!(
                current,
                Err(ListingError::Stale(_) | ListingError::Publish(PublishError::Stale))
            ) {
                break current;
            }
            ready = match self.retry_kept_name(request.deadline, request.cancel.as_ref()) {
                Ok(false) => break current,
                result => result.map(|_| ()),
            };
            tickets.clear();
            ledger.retry();
            locations = [None; 2];
        };
        if input.operation == CrossingOperation::Lookup
            && ledger.origin == Origin::Server
            && !matches!(answer, Ok(_) | Err(ListingError::NameAbsent))
        {
            self.discard_directory_work();
        }
        self.finish_crossing(request, input, (tickets, ledger, locations), answer)
    }

    /// Seals the reached prefix and request identity for the single claim.
    fn finish_crossing<T>(
        &mut self,
        request: &ListingRequest<'_>,
        input: CrossingInput<'_>,
        (tickets, ledger, locations): (Vec<Ticket>, Ledger, [Option<LocationEvidence>; 2]),
        answer: Result<T, ListingError>,
    ) -> CrossingOutcome<T> {
        let finished = ledger.finished;
        let retired = ledger.retired();
        let check = if ledger.checked
            && !matches!(
                answer,
                Err(ListingError::CallLimit | ListingError::Allocation)
            ) {
            self.pending_read = Some(self.sequence);
            Some(CrossingCheck {
                owner: self.identity.clone(),
                sequence: self.sequence,
                deadline: request.deadline,
                cancel: request.cancel.clone(),
                ledger,
                tickets,
                replay: input.replay,
                binding_root: input.binding_root,
                request: None,
                #[cfg(test)]
                disposed: DisposalFlag::default(),
            })
        } else {
            // A generic failure has no deciding prefix left to replay.
            if let Some(trial) = &mut self.trial {
                trial.cancel_candidate();
            }
            None
        };
        CrossingOutcome {
            answer,
            check,
            locations,
            finished,
            retired,
        }
    }

    pub(crate) fn guard_prepared_page(
        &mut self,
        check: &CrossingCheck,
    ) -> Result<(), PublishError> {
        self.crossing_fence(&check.tickets, check.cancel.as_ref())
    }

    pub(crate) fn check_crossing(
        &mut self,
        check: CrossingCheck,
        deadline: (Deadline, &mut bool),
        names: (&[u8], &[u8]),
        address: Ipv4Addr,
        claim: &CrossingClaim,
        admission: impl FnOnce() -> Result<Option<HandleId>, PublishError>,
    ) -> Result<(), PublishError> {
        let (deadline, deadline_checked) = deadline;
        let drained = self.drain(&check.tickets, check.cancel.as_ref(), Some(deadline));
        let current = self.pending_read == Some(check.sequence);
        let now = self.claim_sample(deadline)?;
        *deadline_checked = true;
        self.crossing_claim_evidence(
            &check.tickets,
            check.cancel.as_ref(),
            now,
            drained,
            self.combined_trial(),
        )?;
        if !current || !Arc::ptr_eq(&check.owner, &self.identity) || check.deadline != deadline {
            return Err(PublishError::Stale);
        }
        let open_right = admission()?;
        if check
            .tickets
            .iter()
            .any(|ticket| ticket.deadline != deadline)
        {
            return Err(PublishError::Stale);
        }
        self.crossing_at(&check.tickets, check.cancel.as_ref(), Some(now))?;
        let finding = self.trial.as_ref().and_then(|trial| trial.finding);
        if check.ledger.retired() != finding.is_some()
            || finding.is_some_and(|finding| match finding.prefix {
                FindingPrefix::Entry(call) => {
                    !matches!(check.tickets.as_slice(), [ticket] if ticket.call == call)
                }
                FindingPrefix::Borrowed(_) => !check.tickets.is_empty(),
                FindingPrefix::File(call) => {
                    check.ledger.retiring_file() != Some(call)
                        || check
                            .tickets
                            .last()
                            .is_none_or(|ticket| ticket.call != call)
                }
            })
        {
            return Err(PublishError::Stale);
        }
        let live = self.recheck_routes(&check.ledger, now)?;
        self.claim_page_origin(&check.ledger, claim, (live.as_ref(), open_right))?;
        if let Origin::KeptName(child) = check.ledger.origin {
            self.claim_kept_name(
                live.as_ref().ok_or(PublishError::Stale)?,
                (claim.decision.file, claim.decision.component.as_ref()),
                child,
                child.is_none()
                    || claim.decision.outcome.is_ok()
                    || check.ledger.kept_child_recorded(),
            )?;
        }
        self.check(Server::File, None, false)
            .map_err(PublishError::Refused)?;
        let fixed = self.server_peer(Server::File, address);
        let allowed = self.check_listing_peer(Server::File, fixed).is_ok();
        let result = check.ledger.verify(
            &check.tickets,
            &check.replay,
            Names::new(names.0, names.1),
            (fixed, allowed),
            check.binding_root,
            claim,
        );
        if result.is_ok()
            && check.ledger.origin == Origin::Server
            && claim.decision.operation == CrossingOperation::Lookup
            && matches!(
                claim.decision.outcome,
                Ok(()) | Err(ListingError::NameAbsent)
            )
        {
            self.claim_directory_fill(live.as_ref(), None);
        }
        if result.is_ok()
            && claim.decision.outcome.is_ok()
            && claim.decision.operation == CrossingOperation::OpenDirectory
        {
            self.claim_provisional_open(live.as_ref(), open_right);
        }
        if result.is_ok()
            && claim.decision.outcome.is_ok()
            && matches!(
                claim.decision.operation,
                CrossingOperation::ReadDirectory(None)
            )
            && !matches!(
                check.ledger.origin,
                Origin::KeptStart(_) | Origin::KeptPage(_)
            )
        {
            self.claim_directory_fill(live.as_ref(), open_right);
        }
        drop(check);
        result
    }

    fn crossing_claim_evidence(
        &self,
        tickets: &[Ticket],
        cancel: &dyn ironafs_time::Watch,
        now: ironafs_time::Stamp,
        drained: Result<(), PublishError>,
        combined: bool,
    ) -> Result<(), PublishError> {
        if combined {
            self.publication_fence(&[], cancel, false)?;
            self.check(Server::File, None, false)
                .map_err(PublishError::Refused)?;
        }
        drained?;
        self.claim_evidence(tickets, now)
    }

    pub(crate) fn settle_crossing(&mut self) {
        self.deferred_after_unbind = false;
        if let Some(id) = self.deferred_file_retirement.take() {
            let _ = self.retire(id);
        }
    }
}

impl VolumeRead<'_> {
    fn replay_crossing(
        &mut self,
        owner: &mut Owner<'_, impl Datagram>,
        input: &CrossingInput<'_>,
        binding: Location,
        fixed: Ipv4Addr,
    ) -> Result<(), ListingError> {
        for (depth, edge) in input.replay.iter().enumerate() {
            let directory =
                self.crossing_lookup(owner, edge.holder, edge.name(), Some(edge.point))?;
            let _ = self.follow_edge(owner, directory, Some(edge), (binding, fixed), depth)?;
        }
        Ok(())
    }

    pub(crate) fn lookup_crossing(
        &mut self,
        owner: &mut Owner<'_, impl Datagram>,
        parent: FileId,
        name: &[u8],
    ) -> Result<(FileId, Status, Option<Edge>), ListingError> {
        super::check_path(&[name])?;
        let child = if let Origin::KeptName(child) = self.ledger()?.origin {
            let (status, _, _) =
                self.status_record(owner, child.ok_or(ListingError::VolumeMismatch)?)?;
            known_status(status, false)?
        } else {
            self.crossing_lookup(owner, parent, name, None)?
        };
        if !self.ledger()?.follows(child.status) {
            check_attributes(child.status)?;
            return Ok((child.fid, child.status, None));
        }
        let ledger = self.ledger()?;
        let depth = ledger.completed_edges();
        let binding = ledger.binding().ok_or(ListingError::VolumeMismatch)?;
        let (root, edge) =
            self.follow_edge(owner, child, None, (binding, binding.address), depth)?;
        check_attributes(root)?;
        Ok((edge.root, root, Some(edge)))
    }

    fn crossing_lookup(
        &mut self,
        owner: &mut Owner<'_, impl Datagram>,
        holder: FileId,
        name: &[u8],
        recorded: Option<FileId>,
    ) -> Result<StatusReply, ListingError> {
        self.ledger()?.start_edge(holder, name, recorded)?;
        let (directory, _, _) = self.directory(owner, holder, Operation::Lookup, false)?;
        #[cfg(test)]
        let directory = super::tests::SelectedDirectory(directory);
        let selected = directory.lookup(name)?.map(|entry| entry.id);
        drop(directory);
        self.ledger()?.selected(selected);
        let child = selected_child(selected, recorded)?;
        let (status, _, _) = self.status_record(owner, child)?;
        known_status(status, recorded.is_some())
    }

    fn follow_edge(
        &mut self,
        owner: &mut Owner<'_, impl Datagram>,
        child: StatusReply,
        recorded: Option<&Edge>,
        (binding, fixed): (Location, Ipv4Addr),
        depth: usize,
    ) -> Result<(Status, Edge), ListingError> {
        if !self.ledger()?.follows(child.status) {
            return Err(ListingError::VolumeMismatch);
        }
        let plan = FetchPlan::for_mount_text(child).map_err(ListingError::Plan)?;
        self.observe_grant(Operation::ReadMountText, false)?;
        let planning = self
            .tickets
            .last()
            .ok_or(ListingError::VolumeMismatch)?
            .clone();
        let (mut result, _) = self.data(owner, plan, &planning, |_| true)?;
        let fetched = self.decode_crossing_data(
            owner,
            plan,
            &planning,
            &mut result,
            Operation::ReadMountText,
        )?;
        self.observe_grant(Operation::ReadMountText, false)?;
        let text = MountText::inspect(fetched.data());
        let nul = matches!(text, MountText::Nul);
        let ledger = self.ledger()?;
        let target = text.target(ledger.names);
        ledger.mount_text(text);
        if nul {
            return self.defer_refusal(owner, invalid_link_target().into());
        }
        let target = ledger.check_target(target, recorded, child.fid, depth)?;
        let location = if let Some(location) = self.ledger()?.qualified(target) {
            location
        } else {
            let request = self.request;
            let ledger = self.crossing.as_mut().ok_or(ListingError::VolumeMismatch)?;
            let context = ledger.target_context(binding, recorded.map(|edge| edge.root));
            let names = ledger.names;
            owner.qualify_crossing(
                request,
                names.get(target),
                fixed,
                Some(binding),
                (&mut self.tickets, Some((ledger, context))),
            )?
        };
        if recorded.is_some_and(|edge| edge.root != location.root) {
            return Err(ListingError::VolumeMismatch);
        }
        self.ledger()?
            .root_attempt(target, location.root, recorded.is_some());
        self.ledger()?.current_slot = target;
        let root = self.crossing_root(owner, location, recorded.is_some())?;
        let edge = self
            .ledger()?
            .complete_edge(child.fid, target, location.root)?;
        Ok((root, edge))
    }

    pub(super) fn ledger(&mut self) -> Result<&mut Ledger, ListingError> {
        self.crossing.as_mut().ok_or(ListingError::VolumeMismatch)
    }

    pub(super) fn observe_grant(
        &mut self,
        operation: Operation,
        required: bool,
    ) -> Result<(), ListingError> {
        self.ledger()?.grant(operation, required)
    }

    pub(super) fn defer_refusal<T>(
        &self,
        owner: &mut Owner<'_, impl Datagram>,
        error: ListingError,
    ) -> Result<T, ListingError> {
        owner.deferred_file_retirement = Some(self.connection);
        Err(error)
    }
}
