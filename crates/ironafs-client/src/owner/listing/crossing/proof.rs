// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Compact observations that can be checked again without RPCs or object buffers.

use core::net::SocketAddr;

use ironafs_proto::{
    DataVersion, Decision, FileId, ObjectKind, Operation, Procedure,
    fs::{FetchPlan, StatusRecord},
};
use ironafs_rx::{Peer, machine::CallId};

use super::{
    Edge, EntryContext, EntryValues, ListingError, Location, LocationEvidence, MAX_DEPTH,
    PublishError, Server, Ticket, VolumeSlot, address_route, root_directory, volume_root,
};

use super::super::require_extent;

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
    pub(super) fid: FileId,
    location: Location,
    pub(super) record: StatusRecord,
    pub(super) data: Option<FetchProof>,
    agreement: Option<Result<(), ListingError>>,
    grant: Option<(Operation, bool, Result<(), ListingError>)>,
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
            grant: None,
        }
    }

    fn usable_extent(&self) -> Option<(u64, DataVersion)> {
        (self.agreement == Some(Ok(())))
            .then(|| self.record.extent())
            .flatten()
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

pub(crate) struct Ledger {
    observations: Vec<Observation>,
    edges: Vec<EdgeProof>,
    pub(super) names: Names,
    pub(crate) current_slot: VolumeSlot,
    pub(crate) checked: bool,
    pub(super) finished: bool,
    operation: Option<(usize, FileId)>,
}

// Include the replay record and edge proof in the request's byte allowance.
const _: () = assert!(
    MAX_TICKETS * (size_of::<Observation>() + size_of::<Ticket>())
        + (MAX_DEPTH + 1) * size_of::<EdgeProof>()
        + MAX_DEPTH * size_of::<Edge>()
        + size_of::<Ledger>()
        <= PROOF_BYTES
);

impl Ledger {
    pub(super) fn new(binding: &[u8], second: &[u8]) -> Self {
        Self {
            observations: Vec::new(),
            edges: Vec::new(),
            names: Names::new(binding, second),
            current_slot: VolumeSlot::Binding,
            checked: false,
            finished: false,
            operation: None,
        }
    }

    pub(super) fn begin_operation(&mut self, fid: FileId) {
        self.operation = Some((self.observations.len(), fid));
    }

    pub(crate) fn reserve(&mut self, tickets: &mut Vec<Ticket>) -> Result<(), ListingError> {
        self.checked = false;
        if tickets.len() >= MAX_TICKETS {
            return Err(ListingError::CallLimit);
        }
        tickets
            .try_reserve_exact(1)
            .map_err(|_| ListingError::Allocation)?;
        self.observations
            .try_reserve_exact(1)
            .map_err(|_| ListingError::Allocation)
    }

    pub(crate) fn push(&mut self, ticket: &Ticket, evidence: Evidence) {
        self.observations.push(Observation {
            ticket: ticket.clone(),
            evidence,
        });
        self.checked = true;
    }

    pub(crate) fn file(
        &mut self,
        ticket: &Ticket,
        mut observation: FileObservation,
        compare: bool,
    ) -> Result<(), ListingError> {
        let agreement = compare.then(|| agreement(&self.observations, &observation));
        observation.agreement = agreement;
        self.push(ticket, Evidence::File(observation));
        agreement.unwrap_or(Ok(()))
    }

    pub(crate) fn planned_file(&self, ticket: &Ticket) -> Result<FileId, ListingError> {
        self.observations
            .iter()
            .rev()
            .find_map(|observation| {
                if let Evidence::File(file) = &observation.evidence
                    && file.data.is_none()
                    && observation.ticket.binds(ticket)
                {
                    return Some(file.fid);
                }
                None
            })
            .ok_or(ListingError::VolumeMismatch)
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
        let mut values = [None; 2];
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
            .observations
            .first()
            .and_then(|observed| match observed.evidence {
                Evidence::Entry(entry) => Some(entry.context),
                _ => None,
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

    pub(super) fn qualified(&self, wanted: VolumeSlot) -> Option<Location> {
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
        if self.edges.len() > MAX_DEPTH {
            return Err(ListingError::CallLimit);
        }
        self.edges
            .try_reserve_exact(1)
            .map_err(|_| ListingError::Allocation)?;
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

    pub(super) fn repeated(&self, point: FileId) -> bool {
        self.edges.iter().any(|edge| {
            edge.completed
                .is_some_and(|(earlier, _, _)| earlier == point)
        })
    }

    pub(super) fn verify(
        &self,
        tickets: &[Ticket],
        replay: &[Edge],
        names: Names,
        (fixed, allowed_now): (Peer, bool),
        binding_root: FileId,
    ) -> Result<(), PublishError> {
        if self.names != names || self.observations.len() != tickets.len() || tickets.is_empty() {
            return Err(PublishError::Stale);
        }
        let mut locations = [None; 2];
        let mut entries = [None; 2];
        let mut finished = false;
        for (index, (observation, ticket)) in self.observations.iter().zip(tickets).enumerate() {
            let earlier = self.observations.get(..index).ok_or(PublishError::Stale)?;
            if !observation.ticket.binds(ticket) {
                return Err(PublishError::Stale);
            }
            match &observation.evidence {
                Evidence::Entry(entry) => {
                    let (route, difference) = entry.context.route(entry.entry);
                    let slot = entry.context.slot;
                    let expected = match slot {
                        VolumeSlot::Binding => Some(binding_root),
                        VolumeSlot::Second => replay
                            .iter()
                            .find(|edge| edge.target == slot)
                            .map(|edge| edge.root),
                    };
                    if entry.entry.evidence.server.is_some_and(|server| {
                        entry
                            .entry
                            .site
                            .is_ok_and(|(_, site)| site.server != server)
                    }) || entry.context.expected != expected
                        || route != entry.route
                        || ticket.server != Server::Location
                        || ticket.planned_from.is_some()
                        || ticket.volume != entry.entry.evidence.read_write_id
                        || slot.get(&entries).is_some()
                        || entry.context.binding != *VolumeSlot::Binding.get(&locations)
                    {
                        return Err(PublishError::Stale);
                    }
                    *slot.get_mut(&mut entries) = Some(index);
                    finished |= difference;
                }
                Evidence::Address {
                    slot,
                    entry_index,
                    peer,
                    site,
                    allowed,
                    route,
                } => {
                    let entry = earlier.get(*entry_index).ok_or(PublishError::Stale)?;
                    if !matches!(entry.evidence, Evidence::Entry(proof)
                        if proof.route.is_ok_and(|(_, selected)| selected == *site))
                        || ticket.server != Server::Location
                        || ticket.resolved != *peer
                        || ticket.planned_from != Some(entry.ticket.call)
                        || ticket.connection() != entry.ticket.connection()
                        || *slot.get(&entries) != Some(*entry_index)
                        || *allowed != allowed_now
                        || address_route(*peer, fixed, *allowed) != *route
                    {
                        return Err(PublishError::Stale);
                    }
                    if route.is_ok() {
                        *slot.get_mut(&mut locations) = self.location(*entry_index, fixed);
                    }
                }
                Evidence::File(file) => {
                    let location: Location = slot_location(file.slot, &locations)?;
                    if ticket.server != Server::File
                        || ticket.volume != Some(file.fid.volume)
                        || location.root.volume != file.fid.volume
                        || location != file.location
                        || matches!(file.record, StatusRecord::Known(status) if status.fid != file.fid)
                        || ticket.peer() != fixed
                    {
                        return Err(PublishError::Stale);
                    }
                    Self::verify_file(earlier, ticket, file)?;
                }
            }
        }
        if self.finished != finished {
            return Err(PublishError::Stale);
        }
        let slot = self.verify_edges(replay, *VolumeSlot::Second.get(&entries))?;
        if let Some((index, id)) = self.operation {
            let file = self.file_at(index)?;
            let live_slot = replay
                .last()
                .map_or(VolumeSlot::Binding, |edge| edge.target);
            if file.data.is_some() || file.fid != id || file.slot != live_slot {
                return Err(PublishError::Stale);
            }
            if self.edges.get(replay.len()).is_none() && slot != live_slot {
                return Err(PublishError::Stale);
            }
        }
        Ok(())
    }

    fn verify_file(
        earlier: &[Observation],
        ticket: &Ticket,
        file: &FileObservation,
    ) -> Result<(), PublishError> {
        if let Some(fetch) = &file.data {
            Self::verify_fetch(earlier, ticket, file, fetch)?;
        } else if ticket.planned_from.is_some() || file.agreement.is_none() {
            return Err(PublishError::Stale);
        }
        if file
            .agreement
            .is_some_and(|held| held != agreement(earlier, file))
            || file
                .grant
                .is_some_and(|(op, required, held)| held != require_grant(file, op, required))
        {
            return Err(PublishError::Stale);
        }
        Ok(())
    }

    fn verify_fetch(
        earlier: &[Observation],
        ticket: &Ticket,
        file: &FileObservation,
        fetch: &FetchProof,
    ) -> Result<(), PublishError> {
        let planning = earlier
            .iter()
            .rev()
            .find(|observation| observation.ticket.call == fetch.planning)
            .ok_or(PublishError::Stale)?;
        let Evidence::File(status) = &planning.evidence else {
            return Err(PublishError::Stale);
        };
        if status.data.is_some()
            || status.fid != file.fid
            || status.slot != file.slot
            || ticket.planned_from != Some(fetch.planning)
            || ticket.connection() != planning.ticket.connection()
            || !matches!(status.record, StatusRecord::Known(status) if fetch.plan.matches_status(status))
            || (fetch.verdict.is_err() && file.agreement.is_some())
            || fetch
                .plan
                .check_record(file.record, fetch.count)
                .map(|_| ())
                != fetch.verdict
        {
            return Err(PublishError::Stale);
        }
        Ok(())
    }

    fn verify_edges(
        &self,
        replay: &[Edge],
        second_entry: Option<usize>,
    ) -> Result<VolumeSlot, PublishError> {
        let mut slot = VolumeSlot::Binding;
        let mut reached_second = None;
        for (depth, edge) in self.edges.iter().enumerate() {
            let recorded = replay.get(depth);
            if edge.recorded_point != recorded.map(|edge| edge.point)
                || recorded.is_some_and(|record| {
                    record.holder != edge.holder || record.name() != edge.component.name()
                })
            {
                return Err(PublishError::Stale);
            }
            let holder = self.file_at(edge.start)?;
            if holder.data.is_some() || holder.fid != edge.holder || holder.slot != slot {
                return Err(PublishError::Stale);
            }
            let Some((index, selected)) = edge.selected else {
                continue;
            };
            let contents = self.file_at(index)?;
            if edge.start.checked_add(1) != Some(index)
                || contents.fid != edge.holder
                || contents.grant != Some((Operation::Lookup, true, Ok(())))
            {
                return Err(PublishError::Stale);
            }
            let Some(point) = selected else { continue };
            let point_index = index.checked_add(1).ok_or(PublishError::Stale)?;
            if recorded.is_some_and(|record| record.point != point) {
                if self.observations.get(point_index).is_some() {
                    return Err(PublishError::Stale);
                }
                continue;
            }
            let point_status = self.file_at(point_index)?;
            if point_status.data.is_some() || point_status.fid != point || point_status.slot != slot
            {
                return Err(PublishError::Stale);
            }
            let Some((text_index, decision)) = &edge.text else {
                continue;
            };
            let text_index = *text_index;
            self.verify_text(index, point_status, text_index, point)?;
            let target = decision.target(self.names);
            let admissible = target.is_some()
                && depth < MAX_DEPTH
                && recorded
                    .is_none_or(|record| Some(record.target) == target && record.point == point)
                && !self
                    .edges
                    .get(..depth)
                    .ok_or(PublishError::Stale)?
                    .iter()
                    .any(|earlier| {
                        earlier
                            .completed
                            .is_some_and(|(earlier, _, _)| earlier == point)
                    });
            if admissible && target == Some(VolumeSlot::Second) && reached_second.is_none() {
                reached_second = text_index.checked_add(1);
            }
            let Some((root_index, selected_slot, root, replaying)) = edge.root_attempt else {
                continue;
            };
            let root_status = self.file_at(root_index)?;
            if !admissible
                || target != Some(selected_slot)
                || root_status.fid != root
                || root_status.slot != selected_slot
                || root_status.data.is_some()
                || root_index <= text_index
                || replaying != recorded.is_some()
                || recorded.is_some_and(|record| record.root != root)
            {
                return Err(PublishError::Stale);
            }
            let directory = root_status.agreement == Some(Ok(()))
                && root_directory(root_status.record, replaying).is_ok();
            if directory != edge.completed.is_some() {
                return Err(PublishError::Stale);
            }
            if edge
                .completed
                .is_some_and(|completed| completed != (point, selected_slot, root))
            {
                return Err(PublishError::Stale);
            }
            slot = selected_slot;
        }
        if second_entry.is_some() && second_entry != reached_second {
            return Err(PublishError::Stale);
        }
        Ok(slot)
    }

    fn verify_text(
        &self,
        contents: usize,
        point_status: &FileObservation,
        text_index: usize,
        point: FileId,
    ) -> Result<(), PublishError> {
        let text = self.file_at(text_index)?;
        if contents.checked_add(2) != Some(text_index)
            || text.fid != point
            || point_status.grant != Some((Operation::ReadMountText, false, Ok(())))
            || text.grant != Some((Operation::ReadMountText, false, Ok(())))
            || !matches!(text.record, StatusRecord::Known(status)
                if status.status.kind() == ObjectKind::Link && status.status.link_kind(None).is_none())
        {
            return Err(PublishError::Stale);
        }
        Ok(())
    }

    fn file_at(&self, index: usize) -> Result<&FileObservation, PublishError> {
        match self
            .observations
            .get(index)
            .map(|observation| &observation.evidence)
        {
            Some(Evidence::File(file)) => Ok(file),
            _ => Err(PublishError::Stale),
        }
    }
}

fn slot_location(
    slot: VolumeSlot,
    locations: &[Option<Location>; 2],
) -> Result<Location, PublishError> {
    slot.get(locations).ok_or(PublishError::Stale)
}

fn agreement(earlier: &[Observation], current: &FileObservation) -> Result<(), ListingError> {
    require_extent(current.record)?;
    for previous in earlier {
        if let Evidence::File(file) = &previous.evidence
            && file.fid == current.fid
            && file
                .usable_extent()
                .is_some_and(|extent| Some(extent) != current.record.extent())
        {
            return Err(ListingError::VolumeMismatch);
        }
    }
    Ok(())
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
