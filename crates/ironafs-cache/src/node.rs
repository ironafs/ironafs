// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The node table (ADR 0004, C11; namespace specification, 5.6.1, 5.6.2,
//! point 6, 5.6.3, point 5, and 5.6.4, point 2): the node ids the core
//! hands the layers, what each one stands for, and what keeps it in the
//! table.
//!
//! - **Ids.** A [`NodeId`] is 64 bits, allocated in increasing order from
//!   1 and never reused within one table (C11, point 2). The daemon keeps
//!   one table for its whole life, so ids are unique within its instance.
//!   When the counter would pass `u64::MAX`, new nodes are refused, never
//!   wrapped.
//! - **Keys.** A node is one step of a path (C11, point 1): its
//!   [`NodeKey`] is the parent node, the name asked for, the object found,
//!   its kind, and, for a name found in the root directory of a volume
//!   entered through the parent, that root. A name that leads to another
//!   object, kind or root gives another node, and one object found in two
//!   places has two.
//! - **A volume's root has no node.** A layer holds the mount-point or
//!   entry node, which is shared by every context. What a context resolved
//!   it to is that context's own private state and is not in this table
//!   (C11, point 9).
//! - **A record never changes and decides nothing.** It holds no context,
//!   version, status or right. It names its parent and its anchor, the
//!   mount-point or entry node its volume was entered through, so `..` and
//!   the chain of mounts are read from the table.
//! - **One parent, no loop.** A key whose object is the directory it
//!   stands in, a directory above that one below the anchor, or the root
//!   of its volume is refused ([`NodeError::DirectoryCycle`]). A crossing
//!   past [`MAX_MOUNT_DEPTH`] mount points, or of one already crossed, is
//!   refused by [`NodeTable::check_crossing`], which the caller asks before
//!   it sends anything; no node is made past such a crossing either.
//! - **The reverse index** leads from an object, and from a volume, to
//!   every node whose key holds it (C11, point 3), and, through
//!   presentations, from a volume's root and from the volume to every node
//!   that shows that root in a binding ([`NodeTable::present`]).
//! - **Retention.** A record stays while another names it as its parent,
//!   while a binding holds it (by a reference, a pin or a handle), or while
//!   a request at work does. A node's anchor is above its parent or is its
//!   parent, so it stays too. The dynamic root always stays. The rest are
//!   removed when room is needed, or by [`NodeTable::remove_unheld`].
//! - **Charges** (C11, point 10; 5.6.1, point 8). A record is charged once,
//!   to the [`Payer`] whose operation made it, until it is removed. What a
//!   binding holds on a node, and a presentation, are charged the same way.
//!   What would pass the account's budget or the table's is refused with
//!   [`NodeError::Busy`], once no record is left that nothing holds and
//!   whose removal could make the room. For the account's budget those are
//!   its own records, and the ones below them that keep them: another
//!   account's other records would give it nothing, so they stay (C27,
//!   point 4). For the table's they are all. A release never needs room, and
//!   a held node is never removed to make any.
//! - **A record is made with its hold.** [`NodeTable::publish`] finds or
//!   makes a node and gives the binding its reference in one step, or does
//!   neither (5.6.2, point 6), so a refusal leaves no record behind that
//!   its payer never held.
//!
//! **Bounds**, in bytes, for each account and in all: [`Limits`]. The bytes
//! are the table's own count, [`RECORD_BYTES`], [`HOLD_BYTES`] and
//! [`PRESENTATION_BYTES`] and the length of a record's name, not a
//! measurement of the allocator. A walk up a path visits at most
//! [`MAX_PATH_DEPTH`] records, and one up a chain at most
//! [`MAX_MOUNT_DEPTH`].

mod holds;

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::sync::Arc;
use alloc::vec::Vec;
use core::fmt;
use core::mem::size_of;

use ironafs_vfs::{BindingId, MAX_NAME_BYTES, Name, NodeId};

use crate::{AccountId, CellIndex, FileId, PathKind, Uniquifier, Vnode, VolumeId};

use holds::Hold;

#[cfg(test)]
mod tests;

/// The most mount points crossed below a cell root, `ns.mount.depth_max`
/// (namespace specification, 5.2): crossing 32 is allowed, crossing the
/// 33rd is refused.
pub const MAX_MOUNT_DEPTH: usize = 32;

/// The most components of a node's path below the dynamic root,
/// `ns.path.depth_max` (namespace specification, 5.2).
pub const MAX_PATH_DEPTH: u16 = 255;

/// The id of the dynamic root, the first id allocated.
pub const DYNAMIC_ROOT: NodeId = NodeId(1);

/// What an entry of a B-tree is counted as, in entries: its nodes may be
/// less than half full and have links of their own `[OWN]`.
const TREE_FACTOR: u64 = 3;

/// The bytes a record is charged, besides its name's length: the record,
/// its shared key, and its entries in the table's maps and indexes.
pub const RECORD_BYTES: u64 = TREE_FACTOR
    * (size_of::<(NodeId, Record)>()
        + size_of::<(Arc<NodeKey>, NodeId)>()
        + size_of::<(FileId, NodeId)>()
        + size_of::<(Payer, NodeId)>()
        + size_of::<(Payer, u64)>()) as u64
    + (size_of::<NodeKey>() + 2 * size_of::<usize>()) as u64;

/// The bytes charged for what one binding holds on one node.
pub const HOLD_BYTES: u64 = TREE_FACTOR
    * (size_of::<((NodeId, BindingId), Hold)>()
        + size_of::<(BindingId, NodeId)>()
        + size_of::<(Payer, u64)>()) as u64;

/// The bytes a presentation is charged.
pub const PRESENTATION_BYTES: u64 = TREE_FACTOR
    * (size_of::<((NodeId, BindingId, FileId), Payer)>()
        + size_of::<(FileId, NodeId, BindingId)>()
        + size_of::<(Payer, u64)>()) as u64;

/// The smallest budget of an account: room for one node of any name, held
/// by one binding, with one presentation.
pub const MIN_ACCOUNT_BYTES: u64 =
    RECORD_BYTES + MAX_NAME_BYTES as u64 + HOLD_BYTES + PRESENTATION_BYTES;

/// The smallest table: the dynamic root and one account's smallest budget.
pub const MIN_NODE_BYTES: u64 = RECORD_BYTES + MIN_ACCOUNT_BYTES;

/// The largest table: 4 GiB `[OWN]`, millions of nodes, far above any
/// pinned working set one machine's kernels hold.
pub const MAX_NODE_BYTES: u64 = 1 << 32;

/// The table's bounds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Limits {
    /// The bytes in all: [`MIN_NODE_BYTES`] to [`MAX_NODE_BYTES`].
    pub bytes: u64,
    /// The bytes one account may be charged: [`MIN_ACCOUNT_BYTES`] to
    /// `bytes`.
    pub account_bytes: u64,
    /// The pins in all, over every binding.
    pub pins: u64,
}

/// Who is charged (C27, point 4).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Payer {
    /// The pool, for what is the client's own: the dynamic root, and what
    /// a binding holds on it without a caller. Only the table's own bound
    /// applies.
    Pool,
    /// A local account.
    Account(AccountId),
}

/// The kind of object a node names, as far as its key tells kinds apart
/// (namespace specification, 5.6.2, point 6).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ObjectKind {
    /// A directory.
    Directory,
    /// A mount point, before and after any crossing.
    MountPoint,
    /// A regular file.
    File,
    /// A symbolic link.
    SymbolicLink,
    /// Any other kind.
    Special,
}

/// What a node is: its key in the table (C11, point 1).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum NodeKey {
    /// `/afs`, the client's own directory of cells.
    DynamicRoot,
    /// A name in the dynamic root, which leads to a cell on one path. It
    /// holds no file object.
    Entry {
        /// The name exactly as the layer asked for it.
        name: Name,
        /// The cell it led to.
        cell: CellIndex,
        /// The path it enters.
        path: PathKind,
    },
    /// An object found by name in a directory of a volume.
    Object {
        /// The node of the directory it was found in; for a volume's root
        /// directory, the mount-point or entry node the volume was entered
        /// through.
        parent: NodeId,
        /// The name exactly as the layer asked for it.
        name: Name,
        /// The object found.
        object: FileId,
        /// Its kind.
        kind: ObjectKind,
        /// The root of the volume entered through `parent`, if the object
        /// was found in that root directory.
        crossed: Option<FileId>,
    },
}

impl NodeKey {
    /// The object, for a node that has one.
    #[must_use]
    pub const fn object(&self) -> Option<FileId> {
        match self {
            Self::Object { object, .. } => Some(*object),
            Self::DynamicRoot | Self::Entry { .. } => None,
        }
    }

    /// The bytes a record with this key is charged.
    fn cost(&self) -> Option<u64> {
        let name = match self {
            Self::DynamicRoot => 0,
            Self::Entry { name, .. } | Self::Object { name, .. } => name.as_bytes().len(),
        };
        u64::try_from(name).ok()?.checked_add(RECORD_BYTES)
    }
}

/// Why the node table refused a change. A refusal makes no node and
/// changes no hold; one for want of room has removed records that nothing
/// held.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum NodeError {
    /// Crossing would pass [`MAX_MOUNT_DEPTH`] mount points.
    MountDepthExceeded,
    /// Crossing would repeat a mount point already in the chain.
    MountCycle,
    /// The path would have more than [`MAX_PATH_DEPTH`] components.
    PathDepthExceeded,
    /// The object is the directory it stands in, one above it in its
    /// volume, or its volume's root.
    DirectoryCycle,
    /// No room in the account's budget or in the table, the pins in all at
    /// their limit, or a count at its maximum: retry later.
    Busy,
    /// No node id is left: the counter reached `u64::MAX`.
    IdsExhausted,
    /// The node is not in the table.
    UnknownNode,
    /// The binding does not hold the node.
    NotHeld,
    /// A volume id of 0, which names no volume.
    VersionAbsent,
    /// The node cannot anchor a volume: only a mount-point node or an entry
    /// node can.
    NotAnAnchor,
    /// The parent is not the node of a directory in a volume.
    NotADirectory,
    /// An entry node's root must be in the entry's own cell.
    CellMismatch,
    /// The object is not in the volume of the directory it was found in.
    NotInVolume,
    /// Limits out of range.
    InvalidLimits,
}

impl fmt::Display for NodeError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::MountDepthExceeded => "too many mount points crossed",
            Self::MountCycle => "mount point already crossed",
            Self::PathDepthExceeded => "path too deep",
            Self::DirectoryCycle => "directory inside itself",
            Self::Busy => "busy, try again",
            Self::IdsExhausted => "node ids exhausted",
            Self::UnknownNode => "unknown node",
            Self::NotHeld => "node not held by the binding",
            Self::VersionAbsent => "volume version absent",
            Self::NotAnAnchor => "node cannot anchor a volume",
            Self::NotADirectory => "parent is not a directory",
            Self::CellMismatch => "root in another cell",
            Self::NotInVolume => "object not in the directory's volume",
            Self::InvalidLimits => "limits out of range",
        })
    }
}

impl core::error::Error for NodeError {}

/// One node's record. Everything but the counts is fixed when it is made.
#[derive(Debug)]
struct Record {
    key: Arc<NodeKey>,
    /// `None` for the dynamic root alone.
    parent: Option<NodeId>,
    /// `None` for the dynamic root and the entry nodes.
    anchor: Option<NodeId>,
    /// The components of its path below the dynamic root.
    components: u16,
    payer: Payer,
    /// How many records name this one as their parent.
    named_by: u32,
    /// How many bindings hold it.
    bindings: u32,
    /// How many holds requests at work have on it.
    work: u32,
}

impl Record {
    /// Whether a binding or a request at work holds it.
    const fn is_held(&self) -> bool {
        self.bindings > 0 || self.work > 0
    }
}

/// Where a new node stands.
#[derive(Clone, Copy, Debug)]
struct Place {
    parent: NodeId,
    anchor: Option<NodeId>,
    components: u16,
}

/// The bounded node table.
#[derive(Debug)]
pub struct NodeTable {
    limits: Limits,
    /// The next id to allocate; `None` once `u64::MAX` is allocated.
    next_id: Option<u64>,
    records: BTreeMap<NodeId, Record>,
    keys: BTreeMap<Arc<NodeKey>, NodeId>,
    /// (object, node) for every node whose key holds an object.
    objects: BTreeSet<(FileId, NodeId)>,
    /// The nodes nothing keeps, by who is charged for them.
    unheld: BTreeSet<(Payer, NodeId)>,
    /// The nodes that only the nodes below them keep, in the same way.
    branches: BTreeSet<(Payer, NodeId)>,
    /// What each binding holds on each node.
    holds: BTreeMap<(NodeId, BindingId), Hold>,
    /// The same pairs, by binding.
    held: BTreeSet<(BindingId, NodeId)>,
    /// The pins in all.
    pins: u64,
    /// Each presentation, and who is charged for it.
    presentations: BTreeMap<(NodeId, BindingId, FileId), Payer>,
    /// The same, by root.
    shown: BTreeSet<(FileId, NodeId, BindingId)>,
    /// The bytes charged in all, and to each payer that has any.
    bytes: u64,
    charges: BTreeMap<Payer, u64>,
}

/// The least and the greatest file id of a volume.
const fn volume_range(cell: CellIndex, volume: VolumeId) -> (FileId, FileId) {
    let first = FileId {
        cell,
        volume,
        vnode: Vnode(0),
        uniquifier: Uniquifier(0),
    };
    let last = FileId {
        cell,
        volume,
        vnode: Vnode(u32::MAX),
        uniquifier: Uniquifier(u32::MAX),
    };
    (first, last)
}

/// Whether two file ids are in one volume of one cell.
fn same_volume(one: &FileId, other: &FileId) -> bool {
    (one.cell, one.volume) == (other.cell, other.volume)
}

/// Whether `charged` and `cost` together are at most `limit`.
fn within(charged: u64, cost: u64, limit: u64) -> bool {
    charged
        .checked_add(cost)
        .is_some_and(|total| total <= limit)
}

impl NodeTable {
    /// A table holding only the dynamic root, [`DYNAMIC_ROOT`], charged to
    /// the pool.
    ///
    /// # Errors
    ///
    /// [`NodeError::InvalidLimits`] if a limit is out of range.
    pub fn new(limits: Limits) -> Result<Self, NodeError> {
        if !(MIN_NODE_BYTES..=MAX_NODE_BYTES).contains(&limits.bytes)
            || !(MIN_ACCOUNT_BYTES..=limits.bytes).contains(&limits.account_bytes)
        {
            return Err(NodeError::InvalidLimits);
        }
        let mut table = Self {
            limits,
            next_id: Some(DYNAMIC_ROOT.0),
            records: BTreeMap::new(),
            keys: BTreeMap::new(),
            objects: BTreeSet::new(),
            unheld: BTreeSet::new(),
            branches: BTreeSet::new(),
            holds: BTreeMap::new(),
            held: BTreeSet::new(),
            pins: 0,
            presentations: BTreeMap::new(),
            shown: BTreeSet::new(),
            bytes: 0,
            charges: BTreeMap::new(),
        };
        table.insert(NodeKey::DynamicRoot, None, Payer::Pool, 0)?;
        Ok(table)
    }

    /// The number of records, the dynamic root included.
    #[must_use]
    pub fn len(&self) -> usize {
        self.records.len()
    }

    /// Never true: the dynamic root is always present.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.records.is_empty()
    }

    /// The bytes charged in all.
    #[must_use]
    pub const fn bytes(&self) -> u64 {
        self.bytes
    }

    /// The bytes charged to `payer`.
    #[must_use]
    pub fn charged(&self, payer: Payer) -> u64 {
        self.charges.get(&payer).copied().unwrap_or(0)
    }

    /// What `node` stands for, or `None` if it is not in the table.
    #[must_use]
    pub fn key(&self, node: NodeId) -> Option<&NodeKey> {
        self.records.get(&node).map(|record| &*record.key)
    }

    /// The answer to `..` (namespace specification, 5.6.4, point 2): the
    /// node's own parent, and the dynamic root for the dynamic root;
    /// `None` for a node not in the table.
    #[must_use]
    pub fn parent(&self, node: NodeId) -> Option<NodeId> {
        self.records
            .get(&node)
            .map(|record| record.parent.unwrap_or(DYNAMIC_ROOT))
    }

    /// The mount-point or entry node through which the volume `node` stands
    /// in was entered; `None` for the dynamic root, an entry node, or a node
    /// not in the table.
    #[must_use]
    pub fn anchor(&self, node: NodeId) -> Option<NodeId> {
        self.records.get(&node)?.anchor
    }

    /// Whether the volume behind `node`, a mount-point or entry node, may
    /// be entered (namespace specification, 5.6.1, points 1 to 4). It is
    /// asked before anything is sent. An entry node's always may.
    ///
    /// # Errors
    ///
    /// [`NodeError::UnknownNode`]; [`NodeError::NotAnAnchor`];
    /// [`NodeError::MountDepthExceeded`], tested first, then
    /// [`NodeError::MountCycle`].
    pub fn check_crossing(&self, node: NodeId) -> Result<(), NodeError> {
        let record = self.records.get(&node).ok_or(NodeError::UnknownNode)?;
        let mount_point = match &*record.key {
            NodeKey::Entry { .. } => return Ok(()),
            NodeKey::Object {
                object,
                kind: ObjectKind::MountPoint,
                ..
            } => object,
            NodeKey::Object { .. } | NodeKey::DynamicRoot => return Err(NodeError::NotAnAnchor),
        };
        // An entry node ends the chain and is no mount point.
        let above = core::iter::successors(record.anchor, |node| self.anchor(*node))
            .take(MAX_MOUNT_DEPTH)
            .filter_map(|node| self.key(node)?.object());
        let mut depth = 0_usize;
        let mut repeated = false;
        for crossed in above {
            depth = depth.saturating_add(1);
            repeated |= crossed == *mount_point;
        }
        if depth >= MAX_MOUNT_DEPTH {
            Err(NodeError::MountDepthExceeded)
        } else if repeated {
            Err(NodeError::MountCycle)
        } else {
            Ok(())
        }
    }

    /// The node with this key, if the table has one.
    #[must_use]
    pub fn find(&self, key: &NodeKey) -> Option<NodeId> {
        self.keys.get(key).copied()
    }

    /// The node with this key, made if absent, with one more reference of
    /// `binding` on it: what a claimed reply that names a node adds to the
    /// table, in one step (namespace specification, 5.6.2, point 6). A new
    /// record, and the first hold of a binding on a node, are charged to
    /// `payer`; a node that is found stays charged to whoever first made it.
    /// A named open calls [`NodeTable::open_handle`] next, which then needs
    /// no room.
    ///
    /// # Errors
    ///
    /// Nothing is made and nothing is held. For a node that is not there
    /// yet: [`NodeError::UnknownNode`] for its parent;
    /// [`NodeError::NotADirectory`] or [`NodeError::NotAnAnchor`] for a
    /// parent of the wrong kind; [`NodeError::VersionAbsent`] and
    /// [`NodeError::CellMismatch`] for the root crossed into;
    /// [`NodeError::NotInVolume`]; [`NodeError::PathDepthExceeded`]; what
    /// [`NodeTable::check_crossing`] refuses; [`NodeError::DirectoryCycle`];
    /// [`NodeError::IdsExhausted`]. For any: [`NodeError::Busy`], without
    /// room for the record and the hold together, or at the maximum of a
    /// count.
    pub fn publish(
        &mut self,
        binding: BindingId,
        key: NodeKey,
        payer: Payer,
    ) -> Result<NodeId, NodeError> {
        let node = self.find_or_make(key, payer, HOLD_BYTES)?;
        self.reference(binding, node, payer)?;
        Ok(node)
    }

    /// The node with this key, made if absent. A new one is made only if
    /// there is room for its record and for `then` bytes more, which the
    /// caller charges next; nothing holds it yet.
    fn find_or_make(&mut self, key: NodeKey, payer: Payer, then: u64) -> Result<NodeId, NodeError> {
        if let Some(node) = self.find(&key) {
            return Ok(node);
        }
        let place = self.place(&key)?;
        self.insert(key, Some(place), payer, then)
    }

    /// Every node of `object`: what a break or a local change of it
    /// reaches, with [`NodeTable::showing`] (C11, point 3), in increasing
    /// id order.
    #[must_use]
    pub fn aliases(&self, object: &FileId) -> Vec<NodeId> {
        self.objects
            .range((*object, NodeId(0))..=(*object, NodeId(u64::MAX)))
            .map(|&(_, node)| node)
            .collect()
    }

    /// Every node whose object is in `volume` of `cell`, in file id order.
    #[must_use]
    pub fn volume_nodes(&self, cell: CellIndex, volume: VolumeId) -> Vec<NodeId> {
        let (first, last) = volume_range(cell, volume);
        self.objects
            .range((first, NodeId(0))..=(last, NodeId(u64::MAX)))
            .map(|&(_, node)| node)
            .collect()
    }

    /// Removes every record that nothing keeps, each leaf before its
    /// parent, and returns how many (namespace specification, 5.6.1, point
    /// 8).
    pub fn remove_unheld(&mut self) -> usize {
        let before = self.len();
        while let Some(&(_, node)) = self.unheld.first() {
            self.remove(node);
        }
        before.saturating_sub(self.len())
    }

    /// Where a node with `key` stands, or why it cannot be made.
    fn place(&self, key: &NodeKey) -> Result<Place, NodeError> {
        let (parent, found) = match key {
            // The table is never without it, so it is always found.
            NodeKey::DynamicRoot => return Err(NodeError::NotADirectory),
            NodeKey::Entry { .. } => (DYNAMIC_ROOT, None),
            NodeKey::Object {
                parent,
                object,
                crossed,
                ..
            } => (*parent, Some((object, crossed.as_ref()))),
        };
        let above = self.records.get(&parent).ok_or(NodeError::UnknownNode)?;
        let anchor = match found {
            None => None,
            Some((object, Some(root))) => {
                Self::check_root(&above.key, root)?;
                if !same_volume(object, root) {
                    return Err(NodeError::NotInVolume);
                }
                Some(parent)
            }
            Some((object, None)) => {
                let NodeKey::Object {
                    object: directory,
                    kind: ObjectKind::Directory,
                    ..
                } = &*above.key
                else {
                    return Err(NodeError::NotADirectory);
                };
                if !same_volume(object, directory) {
                    return Err(NodeError::NotInVolume);
                }
                above.anchor
            }
        };
        let components = above.components.saturating_add(1);
        if components > MAX_PATH_DEPTH {
            return Err(NodeError::PathDepthExceeded);
        }
        match found {
            None => {}
            Some((object, Some(root))) => {
                self.check_crossing(parent)?;
                if object == root {
                    return Err(NodeError::DirectoryCycle);
                }
            }
            Some((object, None)) => self.check_loop(parent, object)?,
        }
        Ok(Place {
            parent,
            anchor,
            components,
        })
    }

    /// Whether the volume of `root` can be entered through a node with the
    /// key `through`.
    fn check_root(through: &NodeKey, root: &FileId) -> Result<(), NodeError> {
        let entry_cell = match through {
            NodeKey::Entry { cell, .. } => Some(*cell),
            NodeKey::Object {
                kind: ObjectKind::MountPoint,
                ..
            } => None,
            NodeKey::Object { .. } | NodeKey::DynamicRoot => return Err(NodeError::NotAnAnchor),
        };
        if root.volume.0 == 0 {
            return Err(NodeError::VersionAbsent);
        }
        if entry_cell.is_some_and(|cell| cell != root.cell) {
            return Err(NodeError::CellMismatch);
        }
        Ok(())
    }

    /// Refuses `object` as an entry of `directory` if it is that directory,
    /// one above it below their anchor, or the root of their volume
    /// (namespace specification, 5.6.4, point 2).
    fn check_loop(&self, directory: NodeId, object: &FileId) -> Result<(), NodeError> {
        let mut at = directory;
        for _ in 0..MAX_PATH_DEPTH {
            let Some(NodeKey::Object {
                parent,
                object: above,
                crossed,
                ..
            }) = self.key(at)
            else {
                return Err(NodeError::UnknownNode);
            };
            if above == object || crossed.as_ref() == Some(object) {
                return Err(NodeError::DirectoryCycle);
            }
            if crossed.is_some() {
                return Ok(());
            }
            at = *parent;
        }
        Err(NodeError::PathDepthExceeded)
    }

    /// Makes the record of a key the table does not have, if there is room
    /// for it and for `then` bytes more.
    fn insert(
        &mut self,
        key: NodeKey,
        place: Option<Place>,
        payer: Payer,
        then: u64,
    ) -> Result<NodeId, NodeError> {
        let id = self.next_id.ok_or(NodeError::IdsExhausted)?;
        let cost = key.cost().ok_or(NodeError::Busy)?;
        let needed = cost.checked_add(then).ok_or(NodeError::Busy)?;
        let parent = place.map(|place| place.parent);
        let above = parent.and_then(|parent| self.records.get(&parent));
        if above.is_some_and(|above| above.named_by == u32::MAX) {
            return Err(NodeError::Busy);
        }
        self.make_room(payer, needed, parent)?;
        if let Some(above) = parent.and_then(|parent| self.records.get_mut(&parent)) {
            above.named_by = above.named_by.saturating_add(1);
        }
        self.charge(payer, cost);
        self.next_id = id.checked_add(1);
        let node = NodeId(id);
        if let Some(object) = key.object() {
            self.objects.insert((object, node));
        }
        let key = Arc::new(key);
        self.keys.insert(Arc::clone(&key), node);
        self.records.insert(
            node,
            Record {
                key,
                parent,
                anchor: place.and_then(|place| place.anchor),
                components: place.map_or(0, |place| place.components),
                payer,
                named_by: 0,
                bindings: 0,
                work: 0,
            },
        );
        self.settle(node);
        if let Some(parent) = parent {
            self.settle(parent);
        }
        Ok(node)
    }

    /// Makes room for `cost` bytes more, charged to `payer`, by removing
    /// records that nothing keeps, never `keep`: the payer's own first, so
    /// that an account's need falls on itself where it can (C27, point 4).
    /// If it is the account's budget that has no room, the only others are
    /// those below a record of the payer's that nothing else keeps; if it is
    /// the table, any.
    fn make_room(
        &mut self,
        payer: Payer,
        cost: u64,
        keep: Option<NodeId>,
    ) -> Result<(), NodeError> {
        let mut from = NodeId(0);
        loop {
            let account = self.account_has_room(payer, cost);
            if account && self.table_has_room(cost) {
                return Ok(());
            }
            let free = |entry: &&(Payer, NodeId)| Some(entry.1) != keep;
            let own = (payer, NodeId(0))..=(payer, NodeId(u64::MAX));
            let node = if let Some(&(_, node)) = self.unheld.range(own).find(free) {
                Some(node)
            } else if account {
                self.unheld.iter().find(free).map(|&(_, node)| node)
            } else {
                self.leaf_below_own(payer, keep, &mut from)
            };
            self.remove(node.ok_or(NodeError::Busy)?);
        }
    }

    /// A record that nothing keeps, below a record of `payer`'s that only
    /// the records below it keep. `from` is where to start among those: one
    /// with something held below it stays while room is made, so it is
    /// looked at once.
    fn leaf_below_own(
        &self,
        payer: Payer,
        keep: Option<NodeId>,
        from: &mut NodeId,
    ) -> Option<NodeId> {
        let own = (payer, *from)..=(payer, NodeId(u64::MAX));
        self.branches.range(own).find_map(|&(_, branch)| {
            *from = branch;
            self.unheld_leaf(branch, keep)
        })
    }

    /// The leaf reached from `top` by the first name in each record, or
    /// `None` if `keep`, or a record that something holds, is on the way:
    /// `top` stays as long as that does.
    fn unheld_leaf(&self, top: NodeId, keep: Option<NodeId>) -> Option<NodeId> {
        let mut at = top;
        for _ in 0..=MAX_PATH_DEPTH {
            let record = self.records.get(&at)?;
            if Some(at) == keep || record.is_held() {
                return None;
            }
            if record.named_by == 0 {
                return Some(at);
            }
            at = self.first_below(at)?;
        }
        None
    }

    /// The first record, in key order, that names `parent` as its parent;
    /// `parent` is not the dynamic root.
    fn first_below(&self, parent: NodeId) -> Option<NodeId> {
        // The least key below `parent`: a name has no octet below 1.
        let least = NodeKey::Object {
            parent,
            name: Name::new(&[1]).ok()?,
            object: FileId::default(),
            kind: ObjectKind::Directory,
            crossed: None,
        };
        let (key, &node) = self.keys.range::<NodeKey, _>(&least..).next()?;
        matches!(&**key, NodeKey::Object { parent: above, .. } if *above == parent).then_some(node)
    }

    /// Whether `cost` more fits in the table.
    fn table_has_room(&self, cost: u64) -> bool {
        within(self.bytes, cost, self.limits.bytes)
    }

    /// Whether `cost` more fits in `payer`'s budget; the pool has none.
    fn account_has_room(&self, payer: Payer, cost: u64) -> bool {
        payer == Payer::Pool || within(self.charged(payer), cost, self.limits.account_bytes)
    }

    /// Charges `cost` bytes, for which [`Self::make_room`] found room.
    fn charge(&mut self, payer: Payer, cost: u64) {
        self.bytes = self.bytes.saturating_add(cost);
        let charged = self.charges.entry(payer).or_insert(0);
        *charged = charged.saturating_add(cost);
    }

    /// Ends a charge of `cost` bytes.
    fn discharge(&mut self, payer: Payer, cost: u64) {
        self.bytes = self.bytes.saturating_sub(cost);
        if let Some(charged) = self.charges.get_mut(&payer) {
            *charged = charged.saturating_sub(cost);
            if *charged == 0 {
                self.charges.remove(&payer);
            }
        }
    }

    /// Lists `node` as unheld, as a branch, or as neither, as its counts now
    /// say.
    fn settle(&mut self, node: NodeId) {
        let Some(record) = self.records.get(&node) else {
            return;
        };
        let entry = (record.payer, node);
        self.unheld.remove(&entry);
        self.branches.remove(&entry);
        if node == DYNAMIC_ROOT || record.is_held() {
            return;
        }
        if record.named_by > 0 {
            self.branches.insert(entry);
        } else {
            self.unheld.insert(entry);
        }
    }

    /// Removes a record that nothing keeps and ends its charge.
    fn remove(&mut self, node: NodeId) {
        let Some(record) = self.records.remove(&node) else {
            return;
        };
        self.unheld.remove(&(record.payer, node));
        self.keys.remove(&record.key);
        if let Some(object) = record.key.object() {
            self.objects.remove(&(object, node));
        }
        self.discharge(record.payer, record.key.cost().unwrap_or(0));
        if let Some(parent) = record.parent {
            if let Some(above) = self.records.get_mut(&parent) {
                above.named_by = above.named_by.saturating_sub(1);
            }
            self.settle(parent);
        }
    }
}
