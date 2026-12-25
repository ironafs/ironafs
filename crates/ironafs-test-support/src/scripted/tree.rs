// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The scripted core's filesystem tree: directories, regular files with
//! optional per-context bytes, symbolic links, set-uid files and special
//! (device) entries, with their [`Attributes`], per-context access masks,
//! [`FsStatistics`] and per-node break counters.

use std::collections::BTreeMap;

use ironafs_vfs::{
    AccessMask, Attributes, ContextId, EntryName, FileSize, FsStatistics, LinkTarget, Name, NodeId,
    NodeKind, VfsError,
};

/// The rights a caller gets when no explicit mask was scripted for
/// `(node, context)`: read and execute, never write.
const DEFAULT_ACCESS_BITS: u32 = AccessMask::READ | AccessMask::EXECUTE;

/// Kind-specific payload of one scripted node.
#[derive(Clone, Debug)]
enum NodeData {
    Directory {
        parent: NodeId,
        entries: BTreeMap<Name, NodeId>,
        version: u64,
    },
    File {
        default_bytes: Vec<u8>,
        per_context: BTreeMap<ContextId, Vec<u8>>,
        unlinked_while_open: bool,
    },
    SymbolicLink {
        target: LinkTarget,
    },
    Special,
}

#[derive(Clone, Debug)]
struct Node {
    attributes: Attributes,
    data: NodeData,
}

/// One raw entry produced for a directory listing, before cookies are
/// assigned.
#[derive(Clone, Debug)]
pub(super) struct RawEntry {
    pub(super) name: EntryName,
    pub(super) display: u64,
    pub(super) kind: Option<NodeKind>,
}

/// The scripted tree behind [`super::ScriptedCore`].
#[derive(Debug)]
pub(super) struct Tree {
    nodes: BTreeMap<NodeId, Node>,
    access: BTreeMap<(NodeId, ContextId), AccessMask>,
    statistics: Option<FsStatistics>,
    break_counters: BTreeMap<NodeId, u64>,
}

impl Tree {
    pub(super) const fn new() -> Self {
        Self {
            nodes: BTreeMap::new(),
            access: BTreeMap::new(),
            statistics: None,
            break_counters: BTreeMap::new(),
        }
    }

    pub(super) fn add_directory(&mut self, attributes: Attributes) -> Result<(), VfsError> {
        if attributes.kind != NodeKind::Directory {
            return Err(VfsError::NotADirectory);
        }
        let id = attributes.node;
        self.nodes.insert(
            id,
            Node {
                attributes,
                data: NodeData::Directory {
                    parent: id,
                    entries: BTreeMap::new(),
                    version: 1,
                },
            },
        );
        Ok(())
    }

    pub(super) fn add_file(
        &mut self,
        mut attributes: Attributes,
        bytes: Vec<u8>,
    ) -> Result<(), VfsError> {
        if attributes.kind != NodeKind::File {
            return Err(VfsError::OutOfRange);
        }
        attributes.size = checked_file_size(bytes.len())?;
        let id = attributes.node;
        self.nodes.insert(
            id,
            Node {
                attributes,
                data: NodeData::File {
                    default_bytes: bytes,
                    per_context: BTreeMap::new(),
                    unlinked_while_open: false,
                },
            },
        );
        Ok(())
    }

    pub(super) fn set_file_bytes(
        &mut self,
        node: NodeId,
        context: ContextId,
        bytes: Vec<u8>,
    ) -> Result<(), VfsError> {
        let _ = checked_file_size(bytes.len())?;
        let entry = self.nodes.get_mut(&node).ok_or(VfsError::NotFound)?;
        match &mut entry.data {
            NodeData::File { per_context, .. } => {
                per_context.insert(context, bytes);
                Ok(())
            }
            NodeData::Directory { .. } => Err(VfsError::IsADirectory),
            NodeData::SymbolicLink { .. } | NodeData::Special => Err(VfsError::OutOfRange),
        }
    }

    pub(super) fn set_unlinked_while_open(
        &mut self,
        node: NodeId,
        unlinked: bool,
    ) -> Result<(), VfsError> {
        let entry = self.nodes.get_mut(&node).ok_or(VfsError::NotFound)?;
        match &mut entry.data {
            NodeData::File {
                unlinked_while_open,
                ..
            } => {
                *unlinked_while_open = unlinked;
                Ok(())
            }
            NodeData::Directory { .. } => Err(VfsError::IsADirectory),
            NodeData::SymbolicLink { .. } | NodeData::Special => Err(VfsError::OutOfRange),
        }
    }

    pub(super) fn add_symlink(
        &mut self,
        mut attributes: Attributes,
        target: LinkTarget,
    ) -> Result<(), VfsError> {
        if attributes.kind != NodeKind::SymbolicLink {
            return Err(VfsError::OutOfRange);
        }
        attributes.size = checked_file_size(target.as_bytes().len())?;
        let id = attributes.node;
        self.nodes.insert(
            id,
            Node {
                attributes,
                data: NodeData::SymbolicLink { target },
            },
        );
        Ok(())
    }

    pub(super) fn add_special(&mut self, attributes: Attributes) -> Result<(), VfsError> {
        if attributes.kind != NodeKind::Special {
            return Err(VfsError::OutOfRange);
        }
        let id = attributes.node;
        self.nodes.insert(
            id,
            Node {
                attributes,
                data: NodeData::Special,
            },
        );
        Ok(())
    }

    pub(super) fn link(
        &mut self,
        parent: NodeId,
        name: Name,
        child: NodeId,
    ) -> Result<(), VfsError> {
        if !self.nodes.contains_key(&child) {
            return Err(VfsError::NotFound);
        }
        let parent_node = self.nodes.get_mut(&parent).ok_or(VfsError::NotFound)?;
        match &mut parent_node.data {
            NodeData::Directory {
                entries, version, ..
            } => {
                entries.insert(name, child);
                *version = version.saturating_add(1);
            }
            NodeData::File { .. } | NodeData::SymbolicLink { .. } | NodeData::Special => {
                return Err(VfsError::NotADirectory);
            }
        }
        if let Some(child_node) = self.nodes.get_mut(&child)
            && let NodeData::Directory {
                parent: child_parent,
                ..
            } = &mut child_node.data
            && *child_parent == child
        {
            *child_parent = parent;
        }
        Ok(())
    }

    pub(super) fn unlink(&mut self, parent: NodeId, name: &Name) -> Result<NodeId, VfsError> {
        let parent_node = self.nodes.get_mut(&parent).ok_or(VfsError::NotFound)?;
        match &mut parent_node.data {
            NodeData::Directory {
                entries, version, ..
            } => {
                let removed = entries.remove(name).ok_or(VfsError::NotFound)?;
                *version = version.saturating_add(1);
                Ok(removed)
            }
            NodeData::File { .. } | NodeData::SymbolicLink { .. } | NodeData::Special => {
                Err(VfsError::NotADirectory)
            }
        }
    }

    pub(super) fn set_access(&mut self, node: NodeId, context: ContextId, mask: AccessMask) {
        self.access.insert((node, context), mask);
    }

    pub(super) fn effective_access_bits(&self, node: NodeId, context: ContextId) -> u32 {
        self.access
            .get(&(node, context))
            .copied()
            .map_or(DEFAULT_ACCESS_BITS, AccessMask::bits)
    }

    pub(super) fn set_statistics(&mut self, statistics: FsStatistics) {
        self.statistics = Some(statistics);
    }

    pub(super) const fn statistics(&self) -> Option<&FsStatistics> {
        self.statistics.as_ref()
    }

    pub(super) fn record_break(&mut self, node: NodeId) {
        let count = self.break_counters.entry(node).or_insert(0);
        *count = count.saturating_add(1);
    }

    pub(super) fn break_counter(&self, node: NodeId) -> u64 {
        self.break_counters.get(&node).copied().unwrap_or(0)
    }

    pub(super) fn kind(&self, node: NodeId) -> Option<NodeKind> {
        self.nodes.get(&node).map(|entry| entry.attributes.kind)
    }

    pub(super) fn is_unlinked_while_open(&self, node: NodeId) -> bool {
        let Some(entry) = self.nodes.get(&node) else {
            return false;
        };
        matches!(
            entry.data,
            NodeData::File {
                unlinked_while_open: true,
                ..
            }
        )
    }

    pub(super) fn attributes_for(
        &self,
        node: NodeId,
        context: ContextId,
    ) -> Result<Attributes, VfsError> {
        let entry = self.nodes.get(&node).ok_or(VfsError::Stale)?;
        let mut attributes = entry.attributes.clone();
        if let NodeData::File {
            default_bytes,
            per_context,
            ..
        } = &entry.data
        {
            let bytes = per_context.get(&context).unwrap_or(default_bytes);
            attributes.size = checked_file_size(bytes.len())?;
        }
        Ok(attributes)
    }

    pub(super) fn lookup(&self, parent: NodeId, name: &Name) -> Result<NodeId, VfsError> {
        let parent_node = self.nodes.get(&parent).ok_or(VfsError::Stale)?;
        match &parent_node.data {
            NodeData::Directory { entries, .. } => {
                entries.get(name).copied().ok_or(VfsError::NotFound)
            }
            NodeData::File { .. } | NodeData::SymbolicLink { .. } | NodeData::Special => {
                Err(VfsError::NotADirectory)
            }
        }
    }

    pub(super) fn read_link(&self, node: NodeId) -> Result<LinkTarget, VfsError> {
        let entry = self.nodes.get(&node).ok_or(VfsError::Stale)?;
        match &entry.data {
            NodeData::SymbolicLink { target } => Ok(target.clone()),
            NodeData::Directory { .. } | NodeData::File { .. } | NodeData::Special => {
                Err(VfsError::OutOfRange)
            }
        }
    }

    pub(super) fn file_bytes(&self, node: NodeId, context: ContextId) -> Result<&[u8], VfsError> {
        let entry = self.nodes.get(&node).ok_or(VfsError::Stale)?;
        match &entry.data {
            NodeData::File {
                default_bytes,
                per_context,
                ..
            } => Ok(per_context
                .get(&context)
                .map_or(default_bytes.as_slice(), Vec::as_slice)),
            NodeData::Directory { .. } => Err(VfsError::IsADirectory),
            NodeData::SymbolicLink { .. } | NodeData::Special => Err(VfsError::OutOfRange),
        }
    }

    pub(super) fn directory_entries(&self, node: NodeId) -> Result<(u64, Vec<RawEntry>), VfsError> {
        let entry = self.nodes.get(&node).ok_or(VfsError::Stale)?;
        match &entry.data {
            NodeData::Directory {
                parent,
                entries,
                version,
            } => {
                let mut list = Vec::with_capacity(entries.len().saturating_add(2));
                list.push(RawEntry {
                    name: EntryName::Dot,
                    display: node.0,
                    kind: Some(NodeKind::Directory),
                });
                list.push(RawEntry {
                    name: EntryName::DotDot,
                    display: parent.0,
                    kind: Some(NodeKind::Directory),
                });
                for (name, child) in entries {
                    list.push(RawEntry {
                        name: EntryName::Name(name.clone()),
                        display: child.0,
                        kind: self.kind(*child),
                    });
                }
                Ok((*version, list))
            }
            NodeData::File { .. } | NodeData::SymbolicLink { .. } | NodeData::Special => {
                Err(VfsError::NotADirectory)
            }
        }
    }
}

fn checked_file_size(len: usize) -> Result<FileSize, VfsError> {
    u64::try_from(len)
        .map_err(|_| VfsError::Protocol)
        .and_then(FileSize::new)
}
