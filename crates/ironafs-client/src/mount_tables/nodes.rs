// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Node identities and lookup references owned by the binding.

use ironafs_proto::{FileId, VolumeId};
use ironafs_vfs::{NodeId, VfsError};

use super::{Authority, sorted_map::SortedMap};

const MAX_NODES: usize = 65_536;
pub(super) const ROOT: NodeId = NodeId(1);

pub(super) struct NodeRecord {
    pub(super) file: FileId,
    pub(super) references: u64,
    pub(super) lookup: Option<Authority>,
}

impl NodeRecord {
    fn resolve(&self, authority: Authority) -> Result<FileId, VfsError> {
        if self.lookup.is_some_and(|lookup| lookup != authority) {
            return Err(VfsError::Stale);
        }
        Ok(self.file)
    }
}

pub(super) struct Nodes {
    volume: VolumeId,
    pub(super) records: SortedMap<NodeId, NodeRecord>,
    pub(super) by_file: SortedMap<(u32, u32, u32), NodeId>,
    pub(super) last_node: u64,
    pub(super) full: u64,
}

impl Nodes {
    pub(super) fn new(root: FileId) -> Self {
        let mut nodes = Self {
            volume: root.volume,
            records: SortedMap::new(),
            by_file: SortedMap::new(),
            last_node: ROOT.0,
            full: 0,
        };
        nodes.records.insert(
            ROOT,
            NodeRecord {
                file: root,
                references: 0,
                lookup: None,
            },
        );
        nodes.by_file.insert(file_key(root), ROOT);
        nodes
    }

    pub(super) fn resolve(&self, node: NodeId, authority: Authority) -> Result<FileId, VfsError> {
        self.records
            .get(&node)
            .ok_or(VfsError::Stale)?
            .resolve(authority)
    }

    pub(super) fn prepare(
        &mut self,
        file: FileId,
        authority: Authority,
    ) -> Result<LookupUpdate, VfsError> {
        if file.volume != self.volume {
            return Err(VfsError::CrossDevice);
        }
        if let Some(&node) = self.by_file.get(&file_key(file)) {
            let record = self.records.get(&node).ok_or(VfsError::Stale)?;
            record.resolve(authority)?;
            let references = record.references.checked_add(1).ok_or(VfsError::Busy)?;
            return Ok(LookupUpdate {
                node,
                change: LookupChange::References(references),
            });
        }
        if self.records.len() >= MAX_NODES {
            self.full = self.full.saturating_add(1);
            return Err(VfsError::Busy);
        }
        let next = self.last_node.checked_add(1).ok_or(VfsError::Busy)?;
        // An accepted reply must be recordable without allocating.
        self.records.reserve_one()?;
        self.by_file.reserve_one()?;
        self.last_node = next;
        Ok(LookupUpdate {
            node: NodeId(next),
            change: LookupChange::New(file),
        })
    }

    pub(super) fn record(&mut self, update: &LookupUpdate, authority: Authority) {
        match update.change {
            LookupChange::References(references) => {
                // Forget clears the reservation before it can change this balance.
                if let Some(record) = self.records.get_mut(&update.node) {
                    record.references = references;
                }
            }
            LookupChange::New(file) => {
                self.by_file.insert(file_key(file), update.node);
                self.records.insert(
                    update.node,
                    NodeRecord {
                        file,
                        references: 1,
                        lookup: Some(authority),
                    },
                );
            }
        }
    }

    pub(super) fn forget(&mut self, node: NodeId, count: u64) -> bool {
        let Some(record) = self.records.get_mut(&node) else {
            return count != 0;
        };
        let excess = count > record.references;
        record.references = record.references.saturating_sub(count);
        if record.references == 0 && node != ROOT {
            let key = file_key(record.file);
            self.records.remove(&node);
            self.by_file.remove(&key);
        }
        excess
    }
}

/// Orders the full file identity for the reverse index.
fn file_key(file: FileId) -> (u32, u32, u32) {
    (file.volume.0, file.vnode.0, file.uniquifier.0)
}

/// A new node or the next reference balance of a node already held.
pub(super) struct LookupUpdate {
    pub(super) node: NodeId,
    change: LookupChange,
}

enum LookupChange {
    References(u64),
    New(FileId),
}
