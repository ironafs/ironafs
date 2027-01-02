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

pub(crate) const MAX_HANDLES: usize = 1_024;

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

    fn finish(&mut self, chains: &mut Chains) {
        self.state = HandleState::Finished(self.state.kind());
        self.locations = None;
        if let Some(identity) = self.identity.take() {
            chains.drop_user(identity.chain);
        }
    }
}

pub(super) struct Handles {
    pub(super) records: SortedMap<u128, HandleRecord>,
    pub(super) last_handle: u64,
    pub(super) full: u64,
    pub(super) marks: Marks,
}

impl Handles {
    pub(super) fn binding_values(
        &self,
        volume: VolumeId,
    ) -> impl Iterator<Item = ironafs_cache::routes::RouteValues> {
        self.records.values().filter_map(move |record| {
            record
                .identity
                .filter(|identity| identity.file.volume == volume)?;
            record.locations?.route(VolumeSlot::Binding)
        })
    }

    pub(super) fn reconcile_pins(
        &mut self,
        mut has_pin: impl FnMut(HandleId) -> bool,
        mut claim: Option<&mut HandleClaim>,
        continuation_ending: bool,
    ) {
        for record in self.records.values_mut() {
            if let HandleState::Directory(snapshot) = &mut record.state
                && snapshot.is_some_and(|snapshot| snapshot.source == super::listing::Source::Kept)
                && !has_pin(record.id)
            {
                if let Some(claim) = claim.as_deref_mut()
                    && claim.id == record.id
                    && claim
                        .page
                        .is_some_and(|(_, admitted)| admitted == *snapshot)
                {
                    if claim
                        .page
                        .is_some_and(|(cookie, _)| cookie == Cookie::START)
                    {
                        claim.page_ended = true;
                    } else if continuation_ending {
                        claim.continuation_ended = true;
                    }
                }
                *snapshot = None;
            }
        }
    }

    pub(super) fn finish_volume(&mut self, volume: VolumeId, chains: &mut Chains) {
        for record in self.records.values_mut() {
            if record
                .identity
                .is_some_and(|identity| identity.file.volume == volume)
            {
                record.finish(chains);
            }
        }
    }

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
    ) -> Result<Option<(ChainId, HandleId)>, VfsError> {
        let nonce = cap.nonce();
        if let Some(record) = self.records.get(&nonce)
            && record.matches(binding, cap)
        {
            if record.state.kind() != kind || record.node != node {
                return Err(VfsError::Stale);
            }
            let released = (record.chain(), record.id);
            self.records.remove(&nonce);
            return Ok(Some(released));
        }
        count_fault(faults);
        Ok(None)
    }
}

/// The admitted open's identity, including the release key it keeps if finished.
pub(crate) struct HandleClaim {
    nonce: u128,
    id: HandleId,
    authority: Authority,
    node: NodeId,
    identity: Identity,
    kind: HandleKind,
    page: Option<(Cookie, Option<Snapshot>)>,
    // Reconciliation removed this exact admitted kept Start snapshot.
    page_ended: bool,
    continuation_ended: bool,
    pub(crate) locations: Option<Locations>,
}

impl HandleClaim {
    pub(crate) fn page_right(&self) -> Option<HandleId> {
        (self.kind == HandleKind::Directory && self.page.is_some()).then_some(self.id)
    }

    pub(super) fn matches(&self, handles: &Handles, authority: Authority, finished: bool) -> bool {
        self.authority == authority
            && handles.records.get(&self.nonce).is_some_and(|record| {
                self.id == record.id
                    && self.authority == record.authority
                    && self.node == record.node
                    && self.kind == record.state.kind()
                    && if finished {
                        matches!(record.state, HandleState::Finished(_))
                    } else {
                        record.identity == Some(self.identity)
                            && record.locations == self.locations
                            && self.page.is_none_or(|(cookie, admitted)| {
                                matches!(record.state, HandleState::Directory(snapshot)
                                    if (snapshot == admitted || (self.page_ended || self.continuation_ended) && snapshot.is_none())
                                        && Snapshot::position(admitted, cookie).is_ok())
                            })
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

    pub(super) fn reply_key(&self) -> (NodeId, HandleId, u128, HandleKind, BindingId) {
        (
            self.record.node,
            self.record.id,
            self.nonce,
            self.record.state.kind(),
            self.record.authority.binding,
        )
    }

    pub(super) fn matches_reply(
        &self,
        cap: &HandleCap,
        node: Option<NodeId>,
        kind: HandleKind,
    ) -> bool {
        cap.nonce() == self.nonce
            && self.record.matches(self.record.authority.binding, cap)
            && self.record.state.kind() == kind
            && node.is_none_or(|node| node == self.record.node)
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
            kind: self.kind(),
            page: None,
            page_ended: false,
            continuation_ended: false,
            locations: self.record.locations,
        }
    }

    /// Captures the checked cookie and snapshot for a directory claim.
    ///
    /// # Errors
    ///
    /// Returns the same wrong-right and stale-cookie errors as cookie admission.
    pub(crate) fn claim_page(&self, cookie: Cookie) -> Result<HandleClaim, VfsError> {
        self.check_cookie(cookie)?;
        let HandleState::Directory(snapshot) = self.record.state else {
            return Err(VfsError::Stale);
        };
        let mut claim = self.claim();
        claim.page = Some((cookie, snapshot));
        Ok(claim)
    }

    pub(crate) fn replay(&self) -> Result<Vec<Edge>, VfsError> {
        self.chains.replay(self.identity.chain)
    }

    pub(crate) fn locations(&self) -> Result<Locations, VfsError> {
        self.record.locations.ok_or(VfsError::Stale)
    }

    pub(crate) fn finish(&mut self) {
        *self.reserved = None;
        self.record.finish(self.chains);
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
    ) -> Result<Option<super::listing::Source>, VfsError> {
        if cookie == Cookie::START {
            return Ok(None);
        }
        let HandleState::Directory(Some(snapshot)) = &self.record.state else {
            return Err(VfsError::Stale);
        };
        Ok(Some(snapshot.source))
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
        self.prepare_entries(
            cookie,
            version,
            directory.entry_count(),
            directory.indexed_entries().map(|entry| {
                entry
                    .map(|(entry, _)| entry)
                    .map_err(|_| VfsError::Protocol)
            }),
            budget,
        )
    }

    pub(crate) fn prepare_entries<'d>(
        self,
        cookie: Cookie,
        version: DataVersion,
        count: usize,
        entries: impl Iterator<Item = Result<ironafs_proto::directory::DirectoryEntry<'d>, VfsError>>,
        budget: ListingBudget,
    ) -> Result<(Listing, Vec<FileId>), VfsError> {
        check_slot(self.reserved.as_ref())?;
        self.check_right(KeptRight::List)?;
        let HandleState::Directory(snapshot) = &self.record.state else {
            return Err(VfsError::Stale);
        };
        let (page, update) = self
            .marks
            .prepare(*snapshot, cookie, version, count, entries, budget)?;
        #[cfg(test)]
        super::tests::page_built();
        *self.reserved = Some(ReservedStep::Page {
            nonce: self.nonce,
            update,
        });
        Ok(page)
    }
}
