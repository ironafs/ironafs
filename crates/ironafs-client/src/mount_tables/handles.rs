// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Handle authority, location evidence and release.

use ironafs_budget::SortedMap;
use ironafs_proto::{DataVersion, FileId, ServerUuid, VolumeId, directory::Directory};
use ironafs_vfs::{
    BindingId, Cookie, HandleCap, HandleId, Listing, ListingBudget, Mint, NodeId, VfsError,
};

use super::{
    Authority, LocationEvidence, ReservedStep,
    chains::{ChainId, Chains, Edge, Identity, VolumeSlot},
    check_slot, count_fault,
    listing::{Marks, PageUpdate, Snapshot},
};

const MAX_HANDLES: usize = 1_024;

/// An object kind that this mount can open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HandleKind {
    /// A regular file.
    File,
    /// A directory.
    Directory,
}

/// The right that an open can retain in read-only mode.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum KeptRight {
    Read,
    List,
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct LocationCopy {
    read_write: VolumeId,
    read_only: VolumeId,
    server: ServerUuid,
}

impl LocationEvidence {
    pub(crate) fn require_complete(self) -> Result<(), VfsError> {
        self.complete().map(|_| ())
    }

    fn complete(self) -> Result<LocationCopy, VfsError> {
        match (self.read_write_id, self.read_only_id, self.server) {
            (Some(read_write), Some(read_only), Some(server)) => Ok(LocationCopy {
                read_write,
                read_only,
                server,
            }),
            _ => Err(VfsError::Offline),
        }
    }
}

impl LocationCopy {
    fn compare(self, evidence: LocationEvidence) -> Result<(), VfsError> {
        if evidence
            .read_write_id
            .is_some_and(|id| id != self.read_write)
            || evidence.read_only_id.is_some_and(|id| id != self.read_only)
            || evidence.server.is_some_and(|id| id != self.server)
        {
            return Err(VfsError::Stale);
        }
        evidence.require_complete()
    }
}

/// Complete location values from each name reached by an open.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct Locations([Option<LocationCopy>; 2]);

impl Locations {
    pub(crate) fn single(evidence: LocationEvidence) -> Result<Self, VfsError> {
        Self::new([Some(evidence), None])
    }

    pub(crate) fn new([binding, second]: [Option<LocationEvidence>; 2]) -> Result<Self, VfsError> {
        Ok(Self([
            Some(binding.ok_or(VfsError::Offline)?.complete()?),
            second.map(LocationEvidence::complete).transpose()?,
        ]))
    }

    pub(crate) fn route(self, slot: VolumeSlot) -> Option<ironafs_cache::routes::RouteValues> {
        let copy = (*slot.get(&self.0))?;
        Some(ironafs_cache::routes::RouteValues::checked(
            copy.read_write,
            copy.read_only.0,
            Some(copy.server),
        ))
    }

    pub(crate) fn compare(
        self,
        slot: VolumeSlot,
        evidence: LocationEvidence,
    ) -> Result<(), VfsError> {
        slot.get(&self.0).ok_or(VfsError::Stale)?.compare(evidence)
    }

    fn contains(self, volume: VolumeId) -> bool {
        self.0
            .into_iter()
            .flatten()
            .any(|location| location.read_write == volume)
    }
}

/// The kind fixes the open mode to read-only and selects its kept right.
/// Finishing a directory discards its snapshot but preserves its release kind.
pub(super) enum HandleState {
    File,
    Directory(Option<Snapshot>),
    Finished(HandleKind),
}

impl HandleState {
    const fn kind(&self) -> HandleKind {
        match self {
            Self::File => HandleKind::File,
            Self::Directory(_) => HandleKind::Directory,
            Self::Finished(kind) => *kind,
        }
    }
}

pub(super) struct HandleRecord {
    pub(super) id: HandleId,
    pub(super) authority: Authority,
    pub(super) identity: Option<Identity>,
    pub(super) node: NodeId,
    locations: Option<Locations>,
    pub(super) state: HandleState,
}

impl HandleRecord {
    fn chain(&self) -> ChainId {
        self.identity
            .map_or(ChainId::EMPTY, |identity| identity.chain)
    }

    fn matches(&self, binding: BindingId, cap: &HandleCap) -> bool {
        self.authority.binding == binding && cap.binding() == binding && cap.handle() == self.id
    }
}

pub(super) struct Handles {
    pub(super) records: SortedMap<u128, HandleRecord>,
    pub(super) last_handle: u64,
    pub(super) full: u64,
    pub(super) marks: Marks,
}

impl Handles {
    pub(super) const fn new() -> Self {
        Self {
            records: SortedMap::new(),
            last_handle: 0,
            full: 0,
            marks: Marks::new(),
        }
    }

    pub(super) fn has_nonce(&self, nonce: u128) -> bool {
        self.records.get(&nonce).is_some()
    }

    pub(super) fn check_room(&mut self) -> Result<HandleId, VfsError> {
        if self.records.len() >= MAX_HANDLES {
            self.full = self.full.saturating_add(1);
            return Err(VfsError::Busy);
        }
        self.last_handle
            .checked_add(1)
            .map(HandleId)
            .ok_or(VfsError::Busy)
    }

    pub(super) fn prepare(
        &mut self,
        mint: &Mint,
        target: (NodeId, Identity),
        kind: HandleKind,
        authority: Authority,
        locations: Locations,
        nonce: u128,
    ) -> Result<(HandleCap, HandleUpdate), VfsError> {
        let (node, identity) = target;
        if !locations.contains(identity.file.volume) {
            return Err(VfsError::Stale);
        }
        let id = self.check_room()?;
        if self.has_nonce(nonce) {
            return Err(VfsError::Busy);
        }
        self.records.reserve_one()?;
        let record = HandleRecord {
            id,
            authority,
            identity: Some(identity),
            node,
            locations: Some(locations),
            state: match kind {
                HandleKind::File => HandleState::File,
                HandleKind::Directory => HandleState::Directory(None),
            },
        };
        let cap = mint.handle(authority.binding, id, nonce);
        self.last_handle = id.0;
        Ok((cap, HandleUpdate { nonce, record }))
    }

    pub(super) fn record(&mut self, update: HandleUpdate) {
        self.records.insert(update.nonce, update.record);
    }

    pub(super) fn record_page(&mut self, nonce: u128, update: PageUpdate, delivered: usize) {
        // Release and finishing clear the reservation before it can be settled.
        if let Some(record) = self.records.get_mut(&nonce)
            && let HandleState::Directory(snapshot) = &mut record.state
        {
            update.apply(snapshot, delivered);
        }
    }

    pub(super) fn present<'a>(
        &'a mut self,
        cap: &HandleCap,
        authority: Authority,
        faults: &mut u64,
        reserved: &'a mut Option<ReservedStep>,
        chains: &'a mut Chains,
    ) -> Result<PresentedHandle<'a>, VfsError> {
        let record = self.records.get_mut(&cap.nonce()).ok_or(VfsError::Stale)?;
        if !record.matches(authority.binding, cap) {
            count_fault(faults);
            return Err(VfsError::Stale);
        }
        Ok(PresentedHandle {
            record,
            authority,
            marks: &mut self.marks,
            nonce: cap.nonce(),
            reserved,
            chains,
        })
    }

    pub(super) fn release(
        &mut self,
        binding: BindingId,
        kind: HandleKind,
        node: NodeId,
        cap: &HandleCap,
        faults: &mut u64,
    ) -> Result<ChainId, VfsError> {
        let nonce = cap.nonce();
        if let Some(record) = self.records.get(&nonce)
            && record.matches(binding, cap)
        {
            if record.state.kind() != kind || record.node != node {
                return Err(VfsError::Stale);
            }
            let chain = record.chain();
            self.records.remove(&nonce);
            return Ok(chain);
        }
        count_fault(faults);
        Ok(ChainId::EMPTY)
    }
}

/// The admitted open's identity, including the release key it keeps if finished.
pub(crate) struct HandleClaim {
    nonce: u128,
    id: HandleId,
    authority: Authority,
    node: NodeId,
    identity: Identity,
    pub(crate) locations: Option<Locations>,
}

impl HandleClaim {
    pub(super) fn matches(&self, handles: &Handles, authority: Authority, finished: bool) -> bool {
        self.authority == authority
            && handles.records.get(&self.nonce).is_some_and(|record| {
                self.id == record.id
                    && self.authority == record.authority
                    && self.node == record.node
                    && if finished {
                        matches!(record.state, HandleState::Finished(_))
                    } else {
                        record.identity == Some(self.identity) && record.locations == self.locations
                    }
            })
    }
}

/// A new open and its reserved capability lookup key.
pub(super) struct HandleUpdate {
    pub(super) nonce: u128,
    record: HandleRecord,
}

impl HandleUpdate {
    pub(super) fn chain(&self) -> ChainId {
        self.record.chain()
    }
}

/// A presented capability matched its record. Extensions can be checked
/// before the runner asks whether the record can serve the named node.
pub(crate) struct PresentedHandle<'a> {
    record: &'a mut HandleRecord,
    authority: Authority,
    marks: &'a mut Marks,
    nonce: u128,
    reserved: &'a mut Option<ReservedStep>,
    chains: &'a mut Chains,
}

impl<'a> PresentedHandle<'a> {
    /// Checks the header node, liveness and authority of this open.
    ///
    /// # Errors
    ///
    /// Returns `Stale` if the handle cannot serve the named node.
    pub(crate) fn for_node(self, node: NodeId) -> Result<HandleUse<'a>, VfsError> {
        if self.record.node != node
            || self.record.authority != self.authority
            || matches!(self.record.state, HandleState::Finished(_))
        {
            return Err(VfsError::Stale);
        }
        Ok(HandleUse {
            identity: self.record.identity.ok_or(VfsError::Stale)?,
            record: self.record,
            marks: self.marks,
            nonce: self.nonce,
            reserved: self.reserved,
            chains: self.chains,
        })
    }
}

/// The open that serves a handle operation, independent of the node table.
pub(crate) struct HandleUse<'a> {
    identity: Identity,
    record: &'a mut HandleRecord,
    marks: &'a mut Marks,
    nonce: u128,
    reserved: &'a mut Option<ReservedStep>,
    chains: &'a mut Chains,
}

impl HandleUse<'_> {
    /// The identity for this request's new calls.
    pub(crate) const fn file(&self) -> FileId {
        self.identity.file
    }

    /// The kind that a fresh status must match.
    pub(crate) const fn kind(&self) -> HandleKind {
        self.record.state.kind()
    }

    /// Checks the retained right before the runner asks for a fresh grant.
    /// Attributes use the open without this check.
    ///
    /// # Errors
    ///
    /// Returns `Access` for the other right or `Stale` if finished.
    pub(crate) fn check_right(&self, right: KeptRight) -> Result<(), VfsError> {
        let kept = match self.record.state {
            HandleState::File => KeptRight::Read,
            HandleState::Directory(_) => KeptRight::List,
            HandleState::Finished(_) => return Err(VfsError::Stale),
        };
        if kept == right {
            Ok(())
        } else {
            Err(VfsError::Access)
        }
    }

    /// A known difference ends the handle and all of its cookies at once.
    ///
    /// # Errors
    ///
    /// Returns `Stale` for a difference or a finished handle and `Offline`
    /// if some evidence is missing and none differs.
    pub(crate) fn check_location(&mut self, evidence: LocationEvidence) -> Result<(), VfsError> {
        if matches!(self.record.state, HandleState::Finished(_)) {
            return Err(VfsError::Stale);
        }
        let comparison = self.locations()?.compare(VolumeSlot::Binding, evidence);
        if comparison == Err(VfsError::Stale) {
            self.finish();
        }
        comparison
    }

    pub(crate) fn claim(&self) -> HandleClaim {
        HandleClaim {
            nonce: self.nonce,
            id: self.record.id,
            authority: self.record.authority,
            node: self.record.node,
            identity: self.identity,
            locations: self.record.locations,
        }
    }

    pub(crate) fn replay(&self) -> Result<Vec<Edge>, VfsError> {
        self.chains.replay(self.identity.chain)
    }

    pub(crate) fn locations(&self) -> Result<Locations, VfsError> {
        self.record.locations.ok_or(VfsError::Stale)
    }

    pub(crate) fn finish(&mut self) {
        *self.reserved = None;
        self.record.state = HandleState::Finished(self.kind());
        self.record.locations = None;
        if let Some(identity) = self.record.identity.take() {
            self.chains.drop_user(identity.chain);
        }
    }

    /// Checks a listing cookie before the runner makes any call.
    ///
    /// # Errors
    ///
    /// Returns `Stale` for an invalid cookie or finished handle,
    /// or `Access` if the open lacks the list right.
    pub(crate) fn check_cookie(&self, cookie: Cookie) -> Result<(), VfsError> {
        self.check_right(KeptRight::List)?;
        if let HandleState::Directory(snapshot) = &self.record.state {
            Snapshot::position(*snapshot, cookie)?;
        }
        Ok(())
    }

    /// Returns the version and count for a continuation after cookie admission.
    pub(crate) fn page_snapshot(
        &self,
        cookie: Cookie,
    ) -> Result<Option<(DataVersion, usize)>, VfsError> {
        if cookie == Cookie::START {
            return Ok(None);
        }
        let HandleState::Directory(Some(snapshot)) = &self.record.state else {
            return Err(VfsError::Stale);
        };
        Ok(Some((snapshot.version, snapshot.count)))
    }

    /// Builds a page from the freshly granted directory and reserves its effect.
    ///
    /// # Errors
    ///
    /// Returns `Stale` for a bad cookie or changed listing, `Access` for
    /// the wrong right, `Busy` if an effect is waiting or marks are exhausted, or
    /// `Protocol` when an entry cannot be carried.
    pub(crate) fn prepare_page(
        self,
        cookie: Cookie,
        version: DataVersion,
        directory: &Directory,
        budget: ListingBudget,
    ) -> Result<(Listing, Vec<FileId>), VfsError> {
        check_slot(self.reserved.as_ref())?;
        self.check_right(KeptRight::List)?;
        let HandleState::Directory(snapshot) = &self.record.state else {
            return Err(VfsError::Stale);
        };
        let (page, update) = self.marks.prepare(
            *snapshot,
            cookie,
            version,
            directory.entry_count(),
            directory.entries(),
            budget,
        )?;
        *self.reserved = Some(ReservedStep::Page {
            nonce: self.nonce,
            update,
        });
        Ok(page)
    }
}
