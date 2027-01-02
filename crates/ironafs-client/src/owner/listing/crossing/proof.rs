// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Compact observations that can be checked again without RPCs or object buffers.

use core::net::SocketAddr;

use crate::mount_tables::handles::MAX_HANDLES;
use ironafs_cache::routes::RouteValues;
use ironafs_proto::{
    Decision, FileId, ObjectKind, Operation, Procedure,
    fs::{FetchPlan, StatusRecord},
};
use ironafs_rx::{Peer, machine::CallId};

use super::{
    CrossingCheck, CrossingClaim, CrossingOperation, Edge, EntryContext, EntryValues, ListingError,
    Location, LocationEvidence, MAX_DEPTH, Ticket, VolumeSlot, volume_root,
};

use super::super::require_extent;

mod claim;

#[cfg(test)]
mod tests;

const MAX_TICKETS: usize = 170;
const PROOF_BYTES: usize = 170 * 1024;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct Names {
    bytes: [[u8; 64]; 2],
    lengths: [usize; 2],
}

impl Names {
    pub(super) fn new(binding: &[u8], second: &[u8]) -> Self {
        let mut names = Self {
            bytes: [[0; 64]; 2],
            lengths: [0; 2],
        };
        for (slot, name) in [(VolumeSlot::Binding, binding), (VolumeSlot::Second, second)] {
            if let Some(dst) = slot.get_mut(&mut names.bytes).get_mut(..name.len()) {
                dst.copy_from_slice(name);
                *slot.get_mut(&mut names.lengths) = name.len();
            }
        }
        names
    }

    pub(super) fn get(&self, slot: VolumeSlot) -> &[u8] {
        slot.get(&self.bytes)
            .get(..*slot.get(&self.lengths))
            .unwrap_or_default()
    }

    pub(super) fn select(&self, name: &[u8]) -> Option<VolumeSlot> {
        [VolumeSlot::Binding, VolumeSlot::Second]
            .into_iter()
            .find(|&slot| self.get(slot) == name)
    }
}

/// The only text retained after the grant and syntax checks is a base name.
pub(crate) enum MountText {
    Nul,
    Unsupported,
    Name { bytes: [u8; 64], length: usize },
}

impl MountText {
    pub(super) fn inspect(text: &[u8]) -> Self {
        if text.contains(&0) {
            return Self::Nul;
        }
        let Some(name) = super::fs::read_write_mount_target(text) else {
            return Self::Unsupported;
        };
        let mut bytes = [0; 64];
        let Some(dst) = bytes.get_mut(..name.len()) else {
            return Self::Unsupported;
        };
        dst.copy_from_slice(name);
        Self::Name {
            bytes,
            length: name.len(),
        }
    }

    pub(super) fn target(&self, names: Names) -> Option<VolumeSlot> {
        match self {
            Self::Name { bytes, length } => names.select(bytes.get(..*length)?),
            _ => None,
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) struct EntryProof {
    pub(super) context: EntryContext,
    pub(super) entry: EntryValues,
    pub(super) route: Result<(u32, ironafs_proto::vl::Site), ListingError>,
}

pub(crate) enum Evidence {
    Entry(EntryProof),
    Address {
        slot: VolumeSlot,
        entry_index: usize,
        peer: Option<Peer>,
        site: ironafs_proto::vl::Site,
        allowed: bool,
        route: Result<(), ListingError>,
    },
    File(FileObservation),
}

pub(crate) struct FileObservation {
    pub(super) slot: VolumeSlot,
    pub(in crate::owner::listing) fid: FileId,
    location: Location,
    pub(super) record: StatusRecord,
    pub(super) data: Option<FetchProof>,
    agreement: Option<Result<(), ListingError>>,
    pub(in crate::owner::listing) observed:
        Option<(Operation, ironafs_cache::directory::ObservationUse)>,
    grant: Option<(Operation, bool, Result<(), ListingError>)>,
    contents: Option<Result<Contents, ListingError>>,
}

/// The part of successfully decoded contents needed after the data is dropped.
#[derive(Clone, Copy)]
pub(crate) enum Contents {
    Directory(usize),
    Link,
}

impl FileObservation {
    pub(crate) fn new(
        slot: VolumeSlot,
        fid: FileId,
        record: StatusRecord,
        location: Location,
        data: Option<FetchProof>,
    ) -> Self {
        Self {
            slot,
            fid,
            record,
            location,
            data,
            agreement: None,
            observed: None,
            grant: None,
            contents: None,
        }
    }

    pub(super) fn listing_decision(&self, operation: Operation) -> Decision {
        match (self.record, operation) {
            (StatusRecord::Known(reply), Operation::Lookup | Operation::ReadDirectory) => {
                reply.status.grants().decision(operation)
            }
            _ => Decision::Undecided,
        }
    }

    pub(in crate::owner::listing) fn whole_directory(&self) -> bool {
        self.data.as_ref().is_some_and(|data| data.verdict.is_ok())
            && matches!(self.record, StatusRecord::Known(reply) if reply.status.kind() == ObjectKind::Directory)
    }

    pub(in crate::owner::listing) fn can_observe(&self) -> bool {
        self.record.extent().is_some()
            && self.data.as_ref().is_none_or(|fetch| {
                fetch.verdict.is_ok()
                    || fetch
                        .verdict
                        .is_err_and(|error| matches!(error.field, "kind" | "link kind"))
            })
    }
}

pub(crate) struct FetchProof {
    pub(crate) plan: FetchPlan,
    pub(crate) planning: CallId,
    pub(crate) count: u64,
    pub(crate) verdict: Result<(), ironafs_proto::Error>,
}

struct Observation {
    ticket: Ticket,
    evidence: Evidence,
}

/// Indices tie a component or text decision to the call that supplied it.
struct EdgeProof {
    holder: FileId,
    component: Edge,
    recorded_point: Option<FileId>,
    start: usize,
    selected: Option<(usize, Option<FileId>)>,
    text: Option<(usize, MountText)>,
    root_attempt: Option<(usize, VolumeSlot, FileId, bool)>,
    completed: Option<(FileId, VolumeSlot, FileId)>,
}

#[derive(PartialEq, Eq)]
pub(super) enum Qualification {
    Fresh,
    Routes,
    Combined,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Origin {
    Server,
    KeptName(Option<FileId>),
    KeptStart(ironafs_vfs::HandleId),
    KeptPage(ironafs_vfs::HandleId),
}

pub(crate) struct Ledger {
    pub(super) origin: Origin,
    pub(super) routes: super::routes::Choices,
    pub(super) qualification: Qualification,
    observations: Vec<Observation>,
    edges: Vec<EdgeProof>,
    pub(super) names: Names,
    pub(crate) current_slot: VolumeSlot,
    pub(crate) checked: bool,
    pub(super) finished: bool,
    pub(super) retired: Option<super::routes::LocationDifference>,
    pub(super) opens: Vec<RouteValues>,
    operation: Option<(usize, FileId)>,
    search_status: Option<StatusRecord>,
    pub(in crate::owner::listing) kind: Option<CrossingOperation>,
    pub(super) prospective_open: Option<ironafs_vfs::HandleId>,
}

// CrossingCheck includes both inline route choices. Count the replay and edge buffers too.
const PROOF_SIZE: usize = MAX_TICKETS * (size_of::<Observation>() + size_of::<Ticket>())
    + (MAX_DEPTH + 1) * size_of::<EdgeProof>()
    + MAX_DEPTH * size_of::<Edge>()
    + size_of::<CrossingCheck>()
    + size_of::<CrossingClaim>()
    + 2 * ironafs_vfs::MAX_NAME_BYTES;
const _: () = assert!(PROOF_SIZE <= PROOF_BYTES);
const _: () = assert!(
    PROOF_SIZE - (MAX_TICKETS - 7) * (size_of::<Observation>() + size_of::<Ticket>())
        + (MAX_HANDLES + 1) * size_of::<RouteValues>()
        <= PROOF_BYTES
);

fn reserve_proof<T>(storage: &mut Vec<T>, slots: usize) -> Result<(), ListingError> {
    storage
        .try_reserve_exact(slots)
        .map_err(|_| ListingError::Allocation)?;
    if storage.capacity() != slots {
        return Err(ListingError::Allocation);
    }
    Ok(())
}

impl Ledger {
    pub(super) fn new(binding: &[u8], second: &[u8]) -> Self {
        Self {
            routes: [None; 2],
            qualification: Qualification::Fresh,
            origin: Origin::Server,
            observations: Vec::new(),
            edges: Vec::new(),
            names: Names::new(binding, second),
            current_slot: VolumeSlot::Binding,
            checked: false,
            finished: false,
            retired: None,
            opens: Vec::new(),
            operation: None,
            search_status: None,
            kind: None,
            prospective_open: None,
        }
    }

    fn uses_routes(&self) -> bool {
        self.qualification != Qualification::Fresh
    }

    fn combined(&self) -> bool {
        self.qualification == Qualification::Combined
    }

    pub(super) fn kept_child_recorded(&self) -> bool {
        self.observations.last().is_some_and(|observed| {
            matches!(&observed.evidence,
            Evidence::File(file) if file.observed.is_some_and(|(_, verdict)|
                verdict == ironafs_cache::directory::ObservationUse::Proceed))
        })
    }

    pub(super) fn retry(&mut self) {
        self.routes = [None; 2];
        self.origin = Origin::Server;
        self.observations.clear();
        self.edges.clear();
        self.checked = false;
        self.operation = None;
    }

    pub(super) fn begin_operation(&mut self, fid: FileId) {
        self.operation = Some((self.observations.len(), fid));
    }

    pub(in crate::owner::listing) fn opening_directory(
        &self,
        fid: FileId,
    ) -> Option<ironafs_vfs::HandleId> {
        self.opening_directory_at(self.observations.len(), fid)
    }

    fn opening_directory_at(&self, index: usize, fid: FileId) -> Option<ironafs_vfs::HandleId> {
        self.prospective_open
            .filter(|_| self.operation == Some((index, fid)))
    }

    pub(super) fn reserve_workspace(
        &mut self,
        tickets: &mut Vec<Ticket>,
        operation: CrossingOperation,
        depth: usize,
    ) -> Result<(), ListingError> {
        if depth > MAX_DEPTH {
            return Err(ListingError::CallLimit);
        }
        let lookup = operation == CrossingOperation::Lookup;
        let crossing = depth != 0 || lookup && !self.single();
        let calls = match operation {
            CrossingOperation::Lookup if crossing => 5,
            CrossingOperation::Lookup => 3,
            CrossingOperation::Read { .. } => 5,
            CrossingOperation::Link | CrossingOperation::ReadDirectory(_) => 2,
            _ => 1,
        };
        // One pair of location calls per name, and up to five calls per edge.
        let slots = 2 + 2 * usize::from(crossing) + 5 * depth + calls;
        if slots > MAX_TICKETS {
            return Err(ListingError::CallLimit);
        }
        reserve_proof(tickets, slots)?;
        reserve_proof(&mut self.observations, slots)?;
        reserve_proof(&mut self.edges, depth + usize::from(lookup))
    }

    pub(super) fn reserve_combined(
        &mut self,
        tickets: &mut Vec<Ticket>,
        tables: &crate::mount_tables::MountTables,
        volume: ironafs_proto::VolumeId,
        replay: &[Edge],
    ) -> Result<(), ListingError> {
        if !replay.is_empty() || !self.single() {
            return Err(ListingError::VolumeMismatch);
        }
        reserve_proof(tickets, 7)?;
        reserve_proof(&mut self.observations, 7)?;
        reserve_proof(&mut self.edges, 1)?;
        reserve_proof(&mut self.opens, MAX_HANDLES + 1)?;
        for values in tables.binding_values(volume) {
            if self.opens.len() == MAX_HANDLES {
                return Err(ListingError::CallLimit);
            }
            self.opens.push(values);
        }
        Ok(())
    }

    pub(crate) fn reserve(&mut self, tickets: &Vec<Ticket>) -> Result<(), ListingError> {
        self.checked = false;
        if tickets.len() >= tickets.capacity()
            || self.observations.len() >= self.observations.capacity()
        {
            return Err(ListingError::CallLimit);
        }
        Ok(())
    }

    pub(crate) fn push(&mut self, ticket: &Ticket, evidence: Evidence) {
        self.observations.push(Observation {
            ticket: ticket.clone(),
            evidence,
        });
        self.checked = true;
    }

    #[cfg(test)]
    pub(in crate::owner::listing) fn test_files(
        &self,
    ) -> impl Iterator<Item = (&Ticket, &FileObservation)> {
        self.observations
            .iter()
            .filter_map(|item| match &item.evidence {
                Evidence::File(file) => Some((&item.ticket, file)),
                _ => None,
            })
    }

    pub(super) fn retired(&self) -> bool {
        self.retired.is_some() || self.retiring_file().is_some()
    }

    pub(super) fn retiring_file(&self) -> Option<CallId> {
        let last = self.observations.last()?;
        match &last.evidence {
            Evidence::File(file)
                if matches!(
                    file.observed,
                    Some((_, ironafs_cache::directory::ObservationUse::Retire))
                ) =>
            {
                Some(last.ticket.call)
            }
            _ => None,
        }
    }

    pub(crate) fn file(
        &mut self,
        ticket: &Ticket,
        mut observation: FileObservation,
        compare: bool,
    ) -> Result<(), ListingError> {
        let retired = matches!(
            observation.observed,
            Some((_, ironafs_cache::directory::ObservationUse::Retire))
        );
        let agreement = (compare && !retired).then(|| agreement(&self.observations, &observation));
        observation.agreement = agreement;
        if self.kind == Some(CrossingOperation::Search)
            && self.operation == Some((self.observations.len(), observation.fid))
        {
            self.search_status = Some(observation.record);
        }
        self.push(ticket, Evidence::File(observation));
        if retired {
            self.finished = self
                .routes
                .iter()
                .flatten()
                .any(|choice| choice.context.handle.is_some());
            return Err(ListingError::VolumeMismatch);
        }
        agreement.unwrap_or(Ok(()))
    }

    pub(in crate::owner::listing) fn destination(
        &self,
        location: Location,
        volume: ironafs_proto::VolumeId,
    ) -> Result<(), ListingError> {
        if location.root.volume != volume || self.qualified(self.current_slot) != Some(location) {
            return Err(ListingError::VolumeMismatch);
        }
        Ok(())
    }

    pub(in crate::owner::listing) fn fetch_target(
        &self,
        location: Location,
        planning: &Ticket,
        plan: FetchPlan,
    ) -> Result<(), ListingError> {
        let file = self.planning(planning)?;
        self.destination(location, file.fid.volume)?;
        if file.slot != self.current_slot
            || file.location != location
            || !matches!(file.record,StatusRecord::Known(status) if plan.matches_status(status))
        {
            return Err(ListingError::VolumeMismatch);
        }
        Ok(())
    }

    pub(crate) fn planned_file(&self, ticket: &Ticket) -> Result<FileId, ListingError> {
        self.planning(ticket).map(|file| file.fid)
    }

    fn planning(&self, ticket: &Ticket) -> Result<&FileObservation, ListingError> {
        self.observations
            .iter()
            .rev()
            .find_map(|observation| {
                if let Evidence::File(file) = &observation.evidence
                    && file.data.is_none()
                    && observation.ticket.binds(ticket)
                    && (!self.uses_routes() || observation.ticket.same_send(ticket))
                {
                    return Some(file);
                }
                None
            })
            .ok_or(ListingError::VolumeMismatch)
    }

    /// A checked revalidation verdict is applied after kind, bound and grant.
    pub(crate) fn check_revalidation(&self) -> Result<(), ListingError> {
        match self.observations.last().map(|item| &item.evidence) {
            Some(Evidence::File(file)) => self.check_file_revalidation(file),
            _ => Ok(()),
        }
    }

    fn check_file_revalidation(&self, file: &FileObservation) -> Result<(), ListingError> {
        use ironafs_cache::directory::ObservationUse;
        use ironafs_vfs::VfsError;

        if matches!(self.kind, Some(CrossingOperation::KeptDirectory(_)))
            && matches!(
                file.observed,
                Some((_, ObservationUse::Reject(VfsError::Stale)))
            )
        {
            return Err(ListingError::VolumeMismatch);
        }
        Ok(())
    }

    pub(crate) fn compare_last(&mut self, fid: FileId) -> Result<(), ListingError> {
        let Some((last, earlier)) = self.observations.split_last_mut() else {
            return Err(ListingError::VolumeMismatch);
        };
        let Evidence::File(file) = &mut last.evidence else {
            return Err(ListingError::VolumeMismatch);
        };
        if file.fid != fid {
            return Err(ListingError::VolumeMismatch);
        }
        let result = agreement(earlier, file);
        file.agreement = Some(result);
        result
    }

    pub(crate) fn replaying_edge(&self) -> bool {
        self.edges
            .last()
            .is_some_and(|edge| edge.recorded_point.is_some() && edge.completed.is_none())
    }

    pub(super) fn grant(
        &mut self,
        operation: Operation,
        required: bool,
    ) -> Result<(), ListingError> {
        let Some(Observation {
            evidence: Evidence::File(file),
            ..
        }) = self.observations.last_mut()
        else {
            return Err(ListingError::VolumeMismatch);
        };
        let decision = require_grant(file, operation, required);
        file.grant = Some((operation, required, decision));
        decision
    }

    pub(super) fn locations(&self) -> [Option<LocationEvidence>; 2] {
        let mut values = [VolumeSlot::Binding, VolumeSlot::Second]
            .map(|slot| self.hit(slot).map(|p| p.evidence));
        for observation in &self.observations {
            if let Evidence::Entry(entry) = observation.evidence {
                *entry.context.slot.get_mut(&mut values) = Some(entry.entry.evidence);
            }
        }
        values
    }

    pub(super) fn target_context(
        &self,
        binding: Location,
        expected: Option<FileId>,
    ) -> EntryContext {
        let context = self
            .routes
            .first()
            .and_then(Option::as_ref)
            .map(|choice| choice.context)
            .or_else(|| {
                self.observations
                    .first()
                    .and_then(|observed| match observed.evidence {
                        Evidence::Entry(entry) => Some(entry.context),
                        _ => None,
                    })
            })
            .unwrap_or_else(|| EntryContext::startup(None));
        EntryContext {
            slot: VolumeSlot::Second,
            binding: Some(binding),
            expected,
            ..context
        }
    }

    pub(super) fn binding(&self) -> Option<Location> {
        self.qualified(VolumeSlot::Binding)
    }

    pub(super) fn fresh(&self, cursor: usize) -> Option<(EntryProof, &Ticket)> {
        let item = self.observations.get(cursor)?;
        let Evidence::Entry(entry) = item.evidence else {
            return None;
        };
        Some((entry, &item.ticket))
    }

    fn hit(&self, slot: VolumeSlot) -> Option<super::routes::Pick> {
        let super::routes::Source::Borrowed(Ok(pick)) = self
            .routes
            .iter()
            .flatten()
            .find(|choice| choice.context.slot == slot)?
            .source
        else {
            return None;
        };
        Some(pick)
    }

    pub(super) fn qualified(&self, wanted: VolumeSlot) -> Option<Location> {
        if let Some(pick) = self.hit(wanted) {
            return Some(pick.location);
        }
        self.observations.iter().find_map(|observation| {
            let Evidence::Address {
                slot,
                entry_index,
                peer: Some(peer),
                route: Ok(()),
                ..
            } = observation.evidence
            else {
                return None;
            };
            (slot == wanted)
                .then(|| self.location(entry_index, peer))
                .flatten()
        })
    }

    fn location(&self, index: usize, peer: Peer) -> Option<Location> {
        let Evidence::Entry(entry) = self.observations.get(index)?.evidence else {
            return None;
        };
        let (flags, site) = entry.route.ok()?;
        let SocketAddr::V4(address) = peer.0 else {
            return None;
        };
        Some(Location {
            root: volume_root(entry.entry.evidence.read_write_id?),
            flags,
            site,
            address: *address.ip(),
        })
    }

    pub(super) fn start_edge(
        &mut self,
        holder: FileId,
        name: &[u8],
        recorded_point: Option<FileId>,
    ) -> Result<(), ListingError> {
        if self.edges.len() >= self.edges.capacity() {
            return Err(ListingError::CallLimit);
        }
        // The component uses the same bounded storage as a recorded edge.
        let component = Edge::new(holder, name, holder, VolumeSlot::Binding, holder)
            .map_err(|_| ListingError::VolumeMismatch)?;
        self.edges.push(EdgeProof {
            holder,
            component,
            recorded_point,
            start: self.observations.len(),
            selected: None,
            text: None,
            root_attempt: None,
            completed: None,
        });
        Ok(())
    }

    pub(super) fn selected(&mut self, file: Option<FileId>) {
        if let Some(edge) = self.edges.last_mut() {
            edge.selected = self
                .observations
                .len()
                .checked_sub(1)
                .map(|index| (index, file));
        }
    }

    pub(super) fn mount_text(&mut self, text: MountText) {
        if let Some(edge) = self.edges.last_mut() {
            edge.text = self
                .observations
                .len()
                .checked_sub(1)
                .map(|index| (index, text));
        }
    }

    pub(super) fn root_attempt(&mut self, slot: VolumeSlot, root: FileId, replay: bool) {
        if let Some(edge) = self.edges.last_mut() {
            edge.root_attempt = Some((self.observations.len(), slot, root, replay));
        }
    }

    pub(super) fn complete_edge(
        &mut self,
        point: FileId,
        target: VolumeSlot,
        root: FileId,
    ) -> Result<Edge, ListingError> {
        let edge = self.edges.last_mut().ok_or(ListingError::VolumeMismatch)?;
        let completed = Edge::new(edge.holder, edge.component.name(), point, target, root)
            .map_err(|_| ListingError::VolumeMismatch)?;
        edge.completed = Some((point, target, root));
        Ok(completed)
    }

    pub(super) fn completed_edges(&self) -> usize {
        self.edges
            .iter()
            .filter(|edge| edge.completed.is_some())
            .count()
    }

    /// Check the recorded destination before testing the path limits.
    pub(super) fn check_target(
        &self,
        target: Option<VolumeSlot>,
        recorded: Option<&Edge>,
        point: FileId,
        depth: usize,
    ) -> Result<VolumeSlot, ListingError> {
        let target = target.ok_or(if recorded.is_some() {
            ListingError::VolumeMismatch
        } else {
            ListingError::LinkOrMount
        })?;
        if recorded.is_some_and(|edge| edge.target != target) {
            return Err(ListingError::VolumeMismatch);
        }
        if depth >= MAX_DEPTH || self.repeated(point, depth) {
            return Err(ListingError::LinkOrMount);
        }
        Ok(target)
    }

    fn repeated(&self, point: FileId, before: usize) -> bool {
        self.edges.iter().take(before).any(|edge| {
            edge.completed
                .is_some_and(|(earlier, _, _)| earlier == point)
        })
    }

    pub(crate) fn contents(
        &mut self,
        result: Result<Contents, ListingError>,
    ) -> Result<(), ListingError> {
        let Some(Observation {
            evidence: Evidence::File(file),
            ..
        }) = self.observations.last_mut()
        else {
            return Err(ListingError::VolumeMismatch);
        };
        file.contents = Some(result);
        Ok(())
    }
}

fn agreement(earlier: &[Observation], current: &FileObservation) -> Result<(), ListingError> {
    require_extent(current.record)?;
    for previous in earlier {
        if let Evidence::File(file) = &previous.evidence
            && file.fid == current.fid
            && (file.agreement == Some(Ok(()))
                || current
                    .data
                    .as_ref()
                    .is_some_and(|data| data.planning == previous.ticket.call))
            && (file.record.extent() != current.record.extent()
                || !same_kind(file.record, current.record))
        {
            return Err(ListingError::VolumeMismatch);
        }
    }
    Ok(())
}

fn same_kind(first: StatusRecord, second: StatusRecord) -> bool {
    match (first, second) {
        (StatusRecord::Known(first), StatusRecord::Known(second)) => {
            first.status.kind() == second.status.kind()
                && first.status.link_kind(None) == second.status.link_kind(None)
        }
        (
            StatusRecord::UnknownKind {
                raw_kind: first, ..
            },
            StatusRecord::UnknownKind {
                raw_kind: second, ..
            },
        ) => first == second,
        (StatusRecord::Known(_), StatusRecord::UnknownKind { .. })
        | (StatusRecord::UnknownKind { .. }, StatusRecord::Known(_)) => false,
    }
}

fn require_grant(
    file: &FileObservation,
    operation: Operation,
    required: bool,
) -> Result<(), ListingError> {
    let StatusRecord::Known(reply) = file.record else {
        return Err(ListingError::VolumeMismatch);
    };
    match reply.status.grants().decision(operation) {
        Decision::Granted => Ok(()),
        Decision::Undecided if !required => Ok(()),
        Decision::Undecided => Err(ListingError::Undecided),
        Decision::Denied => Err(ListingError::Denied(if file.data.is_some() {
            Procedure::FetchData64
        } else {
            Procedure::FetchStatus
        })),
    }
}
