// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Consume the proof in the order in which the request can make decisions.

use ironafs_proto::{
    ObjectKind,
    fs::{FileAssembly, LinkKind, Status, StatusReply},
};

use super::super::super::{check_mount_link_length, directory_kind, invalid_link_target};
use super::super::{
    CrossingClaim, CrossingOperation, PublishError, Server, address_route, check_attributes,
    root_directory,
};
use super::{
    Contents, Edge, EdgeProof, Evidence, FetchPlan, FileId, FileObservation, Ledger, ListingError,
    Location, MAX_DEPTH, MountText, Names, Observation, Operation, Peer, StatusRecord, Ticket,
    VolumeSlot, agreement, require_grant,
};

enum Failure {
    Stale,
    Refusal(ListingError),
}

impl From<ListingError> for Failure {
    fn from(error: ListingError) -> Self {
        Self::Refusal(error)
    }
}

type Checked<T> = Result<T, Failure>;

impl Ledger {
    pub(in super::super) fn verify(
        &self,
        tickets: &[Ticket],
        replay: &[Edge],
        names: Names,
        fixed: (Peer, bool),
        binding_root: FileId,
        claim: &CrossingClaim,
    ) -> Result<(), PublishError> {
        if self.names != names
            || self.kind != Some(claim.decision.operation)
            || claim.decision.component.is_some()
                != (claim.decision.operation == CrossingOperation::Lookup)
            || self.observations.len() != tickets.len()
            || !self
                .observations
                .iter()
                .zip(tickets)
                .all(|(observation, ticket)| observation.ticket.binds(ticket))
        {
            return Err(PublishError::Stale);
        }
        let mut proof = Claim {
            ledger: self,
            fixed,
            expected: claim,
            next: 0,
            edges: 0,
            started_operation: false,
            locations: [None; 2],
            slot: VolumeSlot::Binding,
            finished: false,
        };
        let outcome = match proof.replay(binding_root, replay) {
            Ok(()) => Ok(()),
            Err(Failure::Refusal(error)) => Err(error),
            Err(Failure::Stale) => return Err(PublishError::Stale),
        };
        if proof.next != tickets.len()
            || proof.edges != self.edges.len()
            || proof.started_operation != self.operation.is_some()
            || proof.finished != self.finished
            || outcome != claim.decision.outcome
        {
            return Err(PublishError::Stale);
        }
        Ok(())
    }
}

struct Claim<'a> {
    ledger: &'a Ledger,
    fixed: (Peer, bool),
    expected: &'a CrossingClaim,
    next: usize,
    edges: usize,
    started_operation: bool,
    locations: [Option<Location>; 2],
    slot: VolumeSlot,
    finished: bool,
}

impl<'a> Claim<'a> {
    fn take(&mut self) -> Checked<&'a Observation> {
        let observation = self
            .ledger
            .observations
            .get(self.next)
            .ok_or(Failure::Stale)?;
        self.next += 1;
        Ok(observation)
    }

    fn replay(&mut self, binding_root: FileId, replay: &[Edge]) -> Checked<()> {
        self.qualify(VolumeSlot::Binding, Some(binding_root))?;
        for recorded in replay {
            self.edge(recorded.holder, Some(recorded))?;
        }
        if self.ledger.operation != Some((self.next, self.expected.decision.file)) {
            return Err(Failure::Stale);
        }
        self.started_operation = true;
        if self.expected.decision.operation == CrossingOperation::Lookup {
            self.edge(self.expected.decision.file, None)
        } else {
            self.operation()
        }
    }

    fn qualify(&mut self, slot: VolumeSlot, expected: Option<FileId>) -> Checked<Location> {
        let entry_index = self.next;
        let entry = self.take()?;
        let Evidence::Entry(proof) = entry.evidence else {
            return Err(Failure::Stale);
        };
        let context = proof.context;
        let (route, finished) = context.route(proof.entry);
        if context.slot != slot
            || context.expected != expected
            || context.binding != *VolumeSlot::Binding.get(&self.locations)
            || context.opening != self.expected.opening
            || context.handle != self.expected.handle
            || !proof.entry.matches_decoder()
            || route != proof.route
            || entry.ticket.server != Server::Location
            || entry.ticket.planned_from.is_some()
            || entry.ticket.volume != proof.entry.evidence.read_write_id
            || slot.get(&self.locations).is_some()
        {
            return Err(Failure::Stale);
        }
        self.finished = finished;
        let (_, site) = route?;
        let address = self.take()?;
        let Evidence::Address {
            slot: resolved_slot,
            entry_index: planned,
            peer,
            site: resolved_site,
            allowed,
            route,
        } = address.evidence
        else {
            return Err(Failure::Stale);
        };
        let (fixed, allowed_now) = self.fixed;
        if slot != resolved_slot
            || planned != entry_index
            || site != resolved_site
            || address.ticket.server != Server::Location
            || address.ticket.resolved != peer
            || address.ticket.planned_from != Some(entry.ticket.call)
            || address.ticket.connection() != entry.ticket.connection()
            || allowed != allowed_now
            || address_route(peer, fixed, allowed) != route
        {
            return Err(Failure::Stale);
        }
        route?;
        let location = self
            .ledger
            .location(entry_index, fixed)
            .ok_or(Failure::Stale)?;
        *slot.get_mut(&mut self.locations) = Some(location);
        Ok(location)
    }

    fn file(&mut self, fid: FileId) -> Checked<(&'a FileObservation, &'a Ticket)> {
        let location = self.slot.get(&self.locations).ok_or(Failure::Stale)?;
        let index = self.next;
        let observation = self.take()?;
        let Evidence::File(file) = &observation.evidence else {
            return Err(Failure::Stale);
        };
        let ticket = &observation.ticket;
        if ticket.server != Server::File
            || ticket.volume != Some(fid.volume)
            || location.root.volume != fid.volume
            || location != file.location
            || file.slot != self.slot
            || file.fid != fid
            || matches!(file.record, StatusRecord::Known(status) if status.fid != fid)
            || ticket.peer() != self.fixed.0
            || file.agreement.is_some_and(|held| {
                self.ledger
                    .observations
                    .get(..index)
                    .is_none_or(|earlier| held != agreement(earlier, file))
            })
            || file
                .grant
                .is_some_and(|(op, required, held)| held != require_grant(file, op, required))
            || (self.expected.decision.operation == CrossingOperation::Search
                && self.ledger.operation == Some((index, fid))
                && self.ledger.search_status != Some(file.record))
        {
            return Err(Failure::Stale);
        }
        Ok((file, ticket))
    }

    fn status(&mut self, fid: FileId) -> Checked<(&'a FileObservation, &'a Ticket)> {
        let (file, ticket) = self.file(fid)?;
        if file.data.is_some() || ticket.planned_from.is_some() {
            return Err(Failure::Stale);
        }
        Self::agreed(file)?;
        Ok((file, ticket))
    }

    fn fetch(
        &mut self,
        fid: FileId,
        planning: &Ticket,
        plan: FetchPlan,
    ) -> Checked<&'a FileObservation> {
        let (file, ticket) = self.file(fid)?;
        let fetch = file.data.as_ref().ok_or(Failure::Stale)?;
        if fetch.planning != planning.call
            || ticket.planned_from != Some(planning.call)
            || ticket.connection() != planning.connection()
            || fetch.plan != plan
            || (fetch.verdict.is_err() && file.agreement.is_some())
            || plan.check_record(file.record, fetch.count).map(|_| ()) != fetch.verdict
        {
            return Err(Failure::Stale);
        }
        fetch.verdict.map_err(ListingError::from)?;
        Ok(file)
    }

    fn agreed(file: &FileObservation) -> Checked<()> {
        Ok(file.agreement.ok_or(Failure::Stale)??)
    }

    fn grant(file: &FileObservation, op: Operation, required: bool) -> Checked<()> {
        match file.grant {
            Some((held_op, held_required, decision))
                if held_op == op && held_required == required =>
            {
                Ok(decision?)
            }
            _ => Err(Failure::Stale),
        }
    }

    fn known(file: &FileObservation, replay: bool) -> Checked<StatusReply> {
        match file.record {
            StatusRecord::Known(status) => Ok(status),
            _ if replay => Err(ListingError::VolumeMismatch.into()),
            StatusRecord::UnknownKind { refusal, .. } => Err(ListingError::from(refusal).into()),
        }
    }

    fn directory(
        &mut self,
        fid: FileId,
        operation: Operation,
        replay: bool,
    ) -> Checked<(Status, usize)> {
        let (holder, planning) = self.status(fid)?;
        let status = Self::known(holder, replay)?;
        if replay && status.status.kind() != ObjectKind::Directory {
            return Err(ListingError::VolumeMismatch.into());
        }
        directory_kind(status)?;
        let plan = FetchPlan::from_status(status, 0).map_err(ListingError::Plan)?;
        Self::grant(holder, operation, false)?;
        let contents = self.fetch(fid, planning, plan)?;
        Self::agreed(contents)?;
        Self::grant(contents, operation, true)?;
        match contents.contents {
            Some(Ok(Contents::Directory(count))) => {
                Ok((Self::known(contents, false)?.status, count))
            }
            Some(Err(error @ ListingError::Directory(_))) => Err(error.into()),
            _ => Err(Failure::Stale),
        }
    }

    fn edge(&mut self, holder: FileId, recorded: Option<&Edge>) -> Checked<()> {
        let depth = self.edges;
        let edge = self.ledger.edges.get(depth).ok_or(Failure::Stale)?;
        self.edges += 1;
        if edge.start != self.next
            || edge.holder != holder
            || edge.recorded_point != recorded.map(|edge| edge.point)
            || recorded.map(Edge::name).or_else(|| {
                self.expected
                    .decision
                    .component
                    .as_ref()
                    .map(ironafs_vfs::Name::as_bytes)
            }) != Some(edge.component.name())
        {
            return Err(Failure::Stale);
        }
        match self.follow(edge, recorded, depth) {
            Ok(status) if recorded.is_none() => Ok(check_attributes(status)?),
            Ok(_) => Ok(()),
            Err(_) if edge.completed.is_some() => Err(Failure::Stale),
            Err(error) => Err(error),
        }
    }

    fn follow(
        &mut self,
        edge: &EdgeProof,
        recorded: Option<&Edge>,
        depth: usize,
    ) -> Checked<Status> {
        let replay = recorded.is_some();
        self.directory(edge.holder, Operation::Lookup, replay)?;
        let (index, selected) = edge.selected.ok_or(Failure::Stale)?;
        if index.checked_add(1) != Some(self.next) {
            return Err(Failure::Stale);
        }
        let Some(point) = selected else {
            return Err(if replay {
                ListingError::VolumeMismatch
            } else {
                ListingError::NameAbsent
            }
            .into());
        };
        if recorded.is_some_and(|record| record.point != point) {
            return Err(ListingError::VolumeMismatch.into());
        }
        let (point_status, planning) = self.status(point)?;
        let status = Self::known(point_status, replay)?;
        if status.status.kind() != ObjectKind::Link || status.status.link_kind(None).is_some() {
            return if replay {
                Err(ListingError::VolumeMismatch.into())
            } else if edge.text.is_none() && edge.root_attempt.is_none() && edge.completed.is_none()
            {
                Ok(status.status)
            } else {
                Err(Failure::Stale)
            };
        }
        let plan = FetchPlan::for_mount_text(status).map_err(ListingError::Plan)?;
        Self::grant(point_status, Operation::ReadMountText, false)?;
        let text_index = self.next;
        let text = self.fetch(point, planning, plan)?;
        Self::agreed(text)?;
        Self::grant(text, Operation::ReadMountText, false)?;
        let Some((index, decision)) = &edge.text else {
            return Err(Failure::Stale);
        };
        if *index != text_index {
            return Err(Failure::Stale);
        }
        if matches!(decision, MountText::Nul) {
            return Err(ListingError::from(invalid_link_target()).into());
        }
        let target = decision.target(self.ledger.names).ok_or(if replay {
            ListingError::VolumeMismatch
        } else {
            ListingError::LinkOrMount
        })?;
        if recorded.is_some_and(|record| record.target != target) {
            return Err(ListingError::VolumeMismatch.into());
        }
        if depth >= MAX_DEPTH
            || self.ledger.edges.iter().take(depth).any(|earlier| {
                earlier
                    .completed
                    .is_some_and(|(earlier, _, _)| earlier == point)
            })
        {
            return Err(ListingError::LinkOrMount.into());
        }
        let location = match *target.get(&self.locations) {
            Some(location) => location,
            None => self.qualify(target, recorded.map(|record| record.root))?,
        };
        let root = location.root;
        if recorded.is_some_and(|record| record.root != root) {
            return Err(ListingError::VolumeMismatch.into());
        }
        if edge.root_attempt != Some((self.next, target, root, replay)) {
            return Err(Failure::Stale);
        }
        self.slot = target;
        let (root_status, _) = self.status(root)?;
        let status = root_directory(root_status.record, replay)?;
        if edge.completed != Some((point, target, root)) {
            return Err(Failure::Stale);
        }
        Ok(status)
    }

    fn operation(&mut self) -> Checked<()> {
        let fid = self.expected.decision.file;
        let operation = self.expected.decision.operation;
        if let CrossingOperation::ReadDirectory(_) = operation {
            let (status, count) = self.directory(fid, Operation::ReadDirectory, false)?;
            return Ok(operation.directory_decision(status, count)?);
        }
        let (file, planning) = self.status(fid)?;
        let status = Self::known(file, false)?;
        match operation {
            CrossingOperation::Status
            | CrossingOperation::Access
            | CrossingOperation::Search
            | CrossingOperation::Information(_)
            | CrossingOperation::OpenDirectory => {
                operation.status_decision(status)?;
                if let Some(grant) = operation.status_grant(status.status.kind()) {
                    Self::grant(file, grant, true)?;
                }
                Ok(())
            }
            CrossingOperation::Read { offset, length } => {
                match status.status.kind() {
                    ObjectKind::Directory => return Err(ListingError::FileExpected.into()),
                    ObjectKind::Link => return Err(ListingError::LinkOrMount.into()),
                    ObjectKind::File => (),
                }
                let plans = FileAssembly::range_plans(status, offset, length)
                    .map_err(ListingError::Plan)?;
                for plan in plans {
                    let fetched = self.fetch(fid, planning, plan.map_err(ListingError::from)?)?;
                    Self::agreed(fetched)?;
                }
                if self.expected.opening {
                    check_attributes(status.status)?;
                }
                Ok(())
            }
            CrossingOperation::Link => {
                if status.status.link_kind(None) != Some(LinkKind::SymbolicLink) {
                    return Err(ListingError::LinkOrMount.into());
                }
                let (length, _) = status.status.extent().ok_or(Failure::Stale)?;
                check_mount_link_length(length).map_err(ListingError::Plan)?;
                let plan = FetchPlan::for_symbolic_link(status).map_err(ListingError::from)?;
                let fetched = self.fetch(fid, planning, plan)?;
                match fetched.contents {
                    Some(Ok(Contents::Link)) => Self::agreed(fetched),
                    Some(Err(ListingError::Protocol(error)))
                        if error == invalid_link_target() && fetched.agreement.is_none() =>
                    {
                        Err(ListingError::Protocol(error).into())
                    }
                    _ => Err(Failure::Stale),
                }
            }
            CrossingOperation::Lookup | CrossingOperation::ReadDirectory(_) => Err(Failure::Stale),
        }
    }
}
