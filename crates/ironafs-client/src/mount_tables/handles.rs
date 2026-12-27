// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Handle authority, location evidence and release.

use std::collections::{BTreeMap, btree_map::Entry};

use ironafs_proto::{DataVersion, FileId, ServerUuid, VolumeId, directory::Directory};
use ironafs_vfs::{
    BindingId, Cookie, HandleCap, HandleId, Listing, ListingBudget, Mint, NodeId, VfsError,
};

use super::{
    Authority, ReservedStep, check_slot, count_fault,
    listing::{Marks, PageUpdate, Snapshot},
};

const MAX_HANDLES: usize = 1_024;

/// An object kind that this mount can open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum HandleKind {
    File,
    Directory,
}

/// The right that an open can retain in read-only mode.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum KeptRight {
    Read,
    List,
}

/// Known values from an accepted location reply. The runner qualifies each
/// value independently and keeps site and address errors apart until comparison.
#[derive(Clone, Copy)]
pub(crate) struct LocationEvidence {
    pub(crate) read_write: Option<VolumeId>,
    pub(crate) read_only: Option<VolumeId>,
    pub(crate) server: Option<ServerUuid>,
}

#[derive(Clone, Copy)]
struct LocationCopy {
    read_write: VolumeId,
    read_only: VolumeId,
    server: ServerUuid,
}

impl LocationEvidence {
    fn complete(self) -> Result<LocationCopy, VfsError> {
        match (self.read_write, self.read_only, self.server) {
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
        if evidence.read_write.is_some_and(|id| id != self.read_write)
            || evidence.read_only.is_some_and(|id| id != self.read_only)
            || evidence.server.is_some_and(|id| id != self.server)
        {
            return Err(VfsError::Stale);
        }
        evidence.complete().map(|_| ())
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
    pub(super) file: FileId,
    pub(super) node: NodeId,
    location: LocationCopy,
    pub(super) state: HandleState,
}

impl HandleRecord {
    fn matches(&self, binding: BindingId, cap: &HandleCap) -> bool {
        self.authority.binding == binding && cap.binding() == binding && cap.handle() == self.id
    }
}

pub(super) struct Handles {
    pub(super) records: BTreeMap<u128, HandleRecord>,
    pub(super) last_handle: u64,
    pub(super) marks: Marks,
}

impl Handles {
    pub(super) const fn new() -> Self {
        Self {
            records: BTreeMap::new(),
            last_handle: 0,
            marks: Marks::new(),
        }
    }

    pub(super) fn has_nonce(&self, nonce: u128) -> bool {
        self.records.contains_key(&nonce)
    }

    pub(super) fn check_room(&self) -> Result<HandleId, VfsError> {
        if self.records.len() >= MAX_HANDLES {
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
        target: (NodeId, FileId),
        kind: HandleKind,
        authority: Authority,
        evidence: LocationEvidence,
        nonce: u128,
    ) -> Result<(HandleCap, HandleUpdate), VfsError> {
        let (node, file) = target;
        if evidence.read_write.is_some_and(|id| id != file.volume) {
            return Err(VfsError::Stale);
        }
        let location = evidence.complete()?;
        let id = self.check_room()?;
        if self.has_nonce(nonce) {
            return Err(VfsError::Busy);
        }
        let record = HandleRecord {
            id,
            authority,
            file,
            node,
            location,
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
        })
    }

    pub(super) fn release(
        &mut self,
        binding: BindingId,
        kind: HandleKind,
        node: NodeId,
        cap: &HandleCap,
        faults: &mut u64,
    ) -> Result<(), VfsError> {
        if let Entry::Occupied(entry) = self.records.entry(cap.nonce())
            && entry.get().matches(binding, cap)
        {
            if entry.get().state.kind() != kind || entry.get().node != node {
                return Err(VfsError::Stale);
            }
            entry.remove();
        } else {
            count_fault(faults);
        }
        Ok(())
    }
}

/// A new open and its reserved capability lookup key.
pub(super) struct HandleUpdate {
    pub(super) nonce: u128,
    record: HandleRecord,
}

/// A presented capability matched its record. Extensions can be checked
/// before the runner asks whether the record can serve the named node.
pub(crate) struct PresentedHandle<'a> {
    record: &'a mut HandleRecord,
    authority: Authority,
    marks: &'a mut Marks,
    nonce: u128,
    reserved: &'a mut Option<ReservedStep>,
}

impl<'a> PresentedHandle<'a> {
    /// Checks the header node, liveness and authority of this open.
    ///
    /// # Errors
    ///
    /// Returns `Stale` if the handle cannot serve the named node.
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "rule 6: the runner validates handle operations after extensions"
        )
    )]
    pub(crate) fn for_node(self, node: NodeId) -> Result<HandleUse<'a>, VfsError> {
        if self.record.node != node
            || self.record.authority != self.authority
            || matches!(self.record.state, HandleState::Finished(_))
        {
            return Err(VfsError::Stale);
        }
        Ok(HandleUse {
            record: self.record,
            marks: self.marks,
            nonce: self.nonce,
            reserved: self.reserved,
        })
    }
}

/// The open that serves a handle operation, independent of the node table.
pub(crate) struct HandleUse<'a> {
    record: &'a mut HandleRecord,
    marks: &'a mut Marks,
    nonce: u128,
    reserved: &'a mut Option<ReservedStep>,
}

#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "rule 6: the runner checks rights and location and builds pages"
    )
)]
impl HandleUse<'_> {
    /// The identity for this request's new calls.
    pub(crate) const fn file(&self) -> FileId {
        self.record.file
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
        let comparison = self.record.location.compare(evidence);
        if comparison == Err(VfsError::Stale) {
            *self.reserved = None;
            self.record.state = HandleState::Finished(self.kind());
        }
        comparison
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
    ) -> Result<Listing, VfsError> {
        check_slot(self.reserved.as_ref())?;
        self.check_right(KeptRight::List)?;
        let HandleState::Directory(snapshot) = &self.record.state else {
            return Err(VfsError::Stale);
        };
        let (page, update) = self.marks.prepare(
            *snapshot,
            cookie,
            version,
            directory.entries().count(),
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
