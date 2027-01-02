// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Node identities and lookup references owned by the binding.

use ironafs_budget::SortedMap;
use ironafs_proto::{FileId, VolumeId};
use ironafs_vfs::{NodeId, VfsError};

use super::{
    Authority,
    chains::{ChainId, Identity, file_key},
};

const MAX_NODES: usize = 65_536;
pub(super) const ROOT: NodeId = NodeId(1);

pub(super) struct NodeRecord {
    pub(super) identity: Identity,
    pub(super) references: u64,
    pub(super) lookup: Option<Authority>,
}

impl NodeRecord {
    fn resolve(&self, authority: Authority) -> Result<Identity, VfsError> {
        if self.lookup.is_some_and(|lookup| lookup != authority) {
            return Err(VfsError::Stale);
        }
        Ok(self.identity)
    }
}

pub(super) struct Nodes {
    volume: VolumeId,
    pub(super) records: SortedMap<NodeId, NodeRecord>,
    pub(super) by_file: SortedMap<(ChainId, u32, u32, u32), NodeId>,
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
                identity: Identity {
                    file: root,
                    chain: ChainId::EMPTY,
                },
                references: 0,
                lookup: None,
            },
        );
        nodes.by_file.insert(
            node_key(Identity {
                file: root,
                chain: ChainId::EMPTY,
            }),
            ROOT,
        );
        nodes
    }

    pub(super) fn resolve(&self, node: NodeId, authority: Authority) -> Result<Identity, VfsError> {
        self.records
            .get(&node)
            .ok_or(VfsError::Stale)?
            .resolve(authority)
    }

    pub(super) fn prepare(
        &mut self,
        identity: Identity,
        authority: Authority,
    ) -> Result<LookupUpdate, VfsError> {
        if identity.chain == ChainId::EMPTY && identity.file.volume != self.volume {
            return Err(VfsError::CrossDevice);
        }
        if let Some(&node) = self.by_file.get(&node_key(identity)) {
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
            change: LookupChange::New(identity),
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
            LookupChange::New(identity) => {
                self.by_file.insert(node_key(identity), update.node);
                self.records.insert(
                    update.node,
                    NodeRecord {
                        identity,
                        references: 1,
                        lookup: Some(authority),
                    },
                );
            }
        }
    }

    pub(super) fn forget(&mut self, node: NodeId, count: u64) -> (bool, ChainId) {
        let Some(record) = self.records.get_mut(&node) else {
            return (count != 0, ChainId::EMPTY);
        };
        let excess = count > record.references;
        record.references = record.references.saturating_sub(count);
        if record.references == 0 && node != ROOT {
            let key = node_key(record.identity);
            let chain = record.identity.chain;
            self.records.remove(&node);
            self.by_file.remove(&key);
            return (excess, chain);
        }
        (excess, ChainId::EMPTY)
    }
}

/// Orders the full file identity for the reverse index.
fn node_key(identity: Identity) -> (ChainId, u32, u32, u32) {
    let (volume, vnode, uniquifier) = file_key(identity.file);
    (identity.chain, volume, vnode, uniquifier)
}

/// A new node or the next reference balance of a node already held.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct LookupUpdate {
    pub(super) node: NodeId,
    change: LookupChange,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum LookupChange {
    References(u64),
    New(Identity),
}

impl LookupUpdate {
    pub(super) fn new_user(&self) -> Option<ChainId> {
        match self.change {
            LookupChange::New(identity) => Some(identity.chain),
            LookupChange::References(_) => None,
        }
    }
}
