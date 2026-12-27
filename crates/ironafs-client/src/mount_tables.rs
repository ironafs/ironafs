// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Nodes and read handles held by one binding.

use std::{
    collections::{BTreeMap, btree_map::Entry},
    fmt,
};

use ironafs_proto::{FileId, ObjectKind, VolumeId};
use ironafs_vfs::{
    AccessMode, BindingId, CallerCap, ContextId, CredentialGeneration, HandleCap, HandleId, Mint,
    NodeId, VfsError,
};

#[cfg(test)]
mod tests;

const MAX_NODES: usize = 65_536;
const MAX_HANDLES: usize = 1_024;
const ROOT: NodeId = NodeId(1);

struct NodeRecord {
    file: FileId,
    references: u64,
}

struct HandleRecord {
    id: HandleId,
    read: ReadHandle,
}

impl HandleRecord {
    fn matches(&self, binding: BindingId, cap: &HandleCap) -> bool {
        cap.binding() == binding && cap.handle() == self.id
    }
}

/// The file and access retained by a live read handle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReadHandle {
    /// The file or directory the handle retains.
    pub file: FileId,
    /// The kind proved at open.
    pub kind: ObjectKind,
    /// The access granted at open.
    pub access: AccessMode,
}

/// One unpublished lookup reference. Dropping this value keeps the reference.
///
/// ```compile_fail,E0382
/// use ironafs_client::mount_tables::{LookupReference, MountTables};
/// fn undo_twice(tables: &mut MountTables, token: LookupReference) {
///     tables.undo_lookup(token);
///     tables.undo_lookup(token);
/// }
/// ```
#[derive(Debug)]
#[must_use = "use the node id for the lookup reply or undo the reference"]
pub struct LookupReference {
    binding: BindingId,
    node: NodeId,
}

impl LookupReference {
    /// The node id for the lookup reply.
    #[must_use]
    pub const fn node(&self) -> NodeId {
        self.node
    }
}

/// Plain state for one binding, volume, and credential context at one generation.
///
/// The runner selects this table by the request's binding. It attests the caller
/// before attach and decides when to commit a reference or handle.
pub struct MountTables {
    binding: BindingId,
    context: ContextId,
    generation: CredentialGeneration,
    caller_nonce: u128,
    volume: VolumeId,
    nodes: BTreeMap<NodeId, NodeRecord>,
    by_file: BTreeMap<(u32, u32, u32), NodeId>,
    handles: BTreeMap<u128, HandleRecord>,
    last_node: u64,
    last_handle: u64,
    layer_faults: u64,
}

impl MountTables {
    /// Records the binding's directory root and mints its attested caller.
    ///
    /// The runner supplies a fresh binding id and nonce, and the identity of a
    /// directory it verified as the volume root.
    #[must_use]
    pub fn attach(
        mint: &Mint,
        binding: BindingId,
        context: ContextId,
        generation: CredentialGeneration,
        root: FileId,
        nonce: u128,
    ) -> (Self, CallerCap) {
        let tables = Self {
            binding,
            context,
            generation,
            caller_nonce: nonce,
            volume: root.volume,
            nodes: BTreeMap::from([(
                ROOT,
                NodeRecord {
                    file: root,
                    references: 0,
                },
            )]),
            by_file: BTreeMap::from([(file_key(root), ROOT)]),
            handles: BTreeMap::new(),
            last_node: ROOT.0,
            last_handle: 0,
            layer_faults: 0,
        };
        (tables, mint.caller(binding, context, generation, nonce))
    }

    /// The node id the binding holds from attach through teardown.
    #[must_use]
    pub const fn root(&self) -> NodeId {
        ROOT
    }

    /// The number of layer faults recorded against this binding.
    #[must_use]
    pub const fn layer_faults(&self) -> u64 {
        self.layer_faults
    }

    /// Validates the caller against this binding's recorded context and generation.
    ///
    /// # Errors
    ///
    /// Returns [`VfsError::Stale`] if the capability does not match the record.
    pub fn check_caller(&mut self, cap: &CallerCap) -> Result<(), VfsError> {
        if self.caller_nonce != cap.nonce() {
            return Err(VfsError::Stale);
        }
        if self.binding != cap.binding() {
            self.layer_faults = self.layer_faults.saturating_add(1);
            return Err(VfsError::Stale);
        }
        if self.context != cap.context() || self.generation != cap.generation() {
            return Err(VfsError::Stale);
        }
        Ok(())
    }

    /// Resolves a node id to the file that the binding currently holds.
    ///
    /// # Errors
    ///
    /// Returns [`VfsError::Stale`] for an id the binding does not hold.
    pub fn node(&self, id: NodeId) -> Result<FileId, VfsError> {
        self.nodes
            .get(&id)
            .map(|record| record.file)
            .ok_or(VfsError::Stale)
    }

    /// Commits one reference after an authorised lookup.
    ///
    /// # Errors
    ///
    /// Returns [`VfsError::CrossDevice`] for another volume or [`VfsError::Busy`]
    /// if the reference count, node counter or node budget is exhausted.
    pub fn commit_lookup(&mut self, file: FileId) -> Result<LookupReference, VfsError> {
        if file.volume != self.volume {
            return Err(VfsError::CrossDevice);
        }
        let key = file_key(file);
        let node = if let Some((id, record)) = self
            .by_file
            .get(&key)
            .and_then(|id| self.nodes.get_mut(id).map(|record| (*id, record)))
        {
            let references = record.references.checked_add(1).ok_or(VfsError::Busy)?;
            record.references = references;
            id
        } else {
            if self.nodes.len() >= MAX_NODES {
                return Err(VfsError::Busy);
            }
            let next = self.last_node.checked_add(1).ok_or(VfsError::Busy)?;
            let id = NodeId(next);
            self.nodes.insert(
                id,
                NodeRecord {
                    file,
                    references: 1,
                },
            );
            self.by_file.insert(key, id);
            self.last_node = next;
            id
        };
        Ok(LookupReference {
            binding: self.binding,
            node,
        })
    }

    /// Drops up to `count` lookup references and counts an excess as a layer fault.
    pub fn forget(&mut self, node: NodeId, count: u64) {
        if self.subtract_references(node, count) {
            self.layer_faults = self.layer_faults.saturating_add(1);
        }
    }

    /// Takes back the reference for an unwritten reply.
    ///
    /// The runner gives up the token once it delivers the reply. Until then,
    /// layer forgets account for references from earlier, delivered replies.
    #[expect(
        clippy::needless_pass_by_value,
        reason = "rule 13: take back the reference by consuming its token"
    )]
    pub fn undo_lookup(&mut self, reference: LookupReference) {
        if reference.binding == self.binding {
            self.subtract_references(reference.node, 1);
        }
    }

    /// Subtracts references and reports whether the count exceeded the balance.
    fn subtract_references(&mut self, node: NodeId, count: u64) -> bool {
        let Some(record) = self.nodes.get_mut(&node) else {
            return count != 0;
        };
        let excess = count > record.references;
        record.references = record.references.saturating_sub(count);
        if record.references == 0 && node != ROOT {
            let key = file_key(record.file);
            self.nodes.remove(&node);
            self.by_file.remove(&key);
        }
        excess
    }

    /// Records a read handle after the runner has verified the open's authority and kind.
    ///
    /// # Errors
    ///
    /// Returns [`VfsError::Stale`] if the node is gone, [`VfsError::NotSupported`]
    /// for a link, [`VfsError::IsADirectory`] for a file handle on the root,
    /// [`VfsError::Conflict`] for a live nonce or [`VfsError::Busy`] if the
    /// handle budget or id counter is exhausted.
    pub fn commit_handle(
        &mut self,
        mint: &Mint,
        node: NodeId,
        kind: ObjectKind,
        nonce: u128,
    ) -> Result<HandleCap, VfsError> {
        let file = self.node(node)?;
        if kind == ObjectKind::Link {
            return Err(VfsError::NotSupported);
        }
        if node == ROOT && kind != ObjectKind::Directory {
            return Err(VfsError::IsADirectory);
        }
        if self.handles.len() >= MAX_HANDLES {
            return Err(VfsError::Busy);
        }
        if nonce == self.caller_nonce || self.handles.contains_key(&nonce) {
            return Err(VfsError::Conflict);
        }
        let next = self.last_handle.checked_add(1).ok_or(VfsError::Busy)?;
        let id = HandleId(next);
        self.handles.insert(
            nonce,
            HandleRecord {
                id,
                read: ReadHandle {
                    file,
                    kind,
                    access: AccessMode::Read,
                },
            },
        );
        self.last_handle = next;
        Ok(mint.handle(self.binding, id, nonce))
    }

    /// Checks the handle capability and copies the authority held by its record.
    ///
    /// # Errors
    ///
    /// Returns [`VfsError::Stale`] for a capability that does not match a live record.
    pub fn check_handle(&mut self, cap: &HandleCap) -> Result<ReadHandle, VfsError> {
        let record = self.handles.get(&cap.nonce()).ok_or(VfsError::Stale)?;
        if !record.matches(self.binding, cap) {
            self.layer_faults = self.layer_faults.saturating_add(1);
            return Err(VfsError::Stale);
        }
        Ok(record.read)
    }

    /// Consumes the capability and ends its handle. An unmatched release counts as a layer fault.
    pub fn release(&mut self, cap: HandleCap) {
        if !self.remove_handle(cap) {
            self.layer_faults = self.layer_faults.saturating_add(1);
        }
    }

    /// Consumes the capability for an unwritten reply and takes back its handle.
    pub fn undo_handle(&mut self, cap: HandleCap) {
        self.remove_handle(cap);
    }

    #[expect(
        clippy::needless_pass_by_value,
        reason = "rule 13: consume the capability as the release contract requires"
    )]
    fn remove_handle(&mut self, cap: HandleCap) -> bool {
        if let Entry::Occupied(entry) = self.handles.entry(cap.nonce())
            && entry.get().matches(self.binding, &cap)
        {
            entry.remove();
            return true;
        }
        false
    }
}

impl fmt::Debug for MountTables {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("MountTables")
            .field("binding", &self.binding)
            .field("nodes", &self.nodes.len())
            .field("handles", &self.handles.len())
            .field("layer_faults", &self.layer_faults)
            .finish_non_exhaustive()
    }
}

/// Orders the full file identity for the reverse index.
fn file_key(file: FileId) -> (u32, u32, u32) {
    (file.volume.0, file.vnode.0, file.uniquifier.0)
}
