// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The accepted crossings and the users that keep their prefixes live.

use ironafs_proto::FileId;
use ironafs_vfs::VfsError;

use ironafs_budget::{SortedMap, reserve_bounded};

#[cfg(test)]
mod tests;

pub(crate) const MAX_DEPTH: usize = 32;
const MAX_RECORDS: usize = 65_536;
const MAX_USERS: usize = 132_096;

/// A configured name slot, independent of the volume currently named by it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum VolumeSlot {
    Binding,
    Second,
}

impl VolumeSlot {
    pub(crate) fn get<T>(self, pair: &[T; 2]) -> &T {
        match pair {
            [binding, second] => match self {
                Self::Binding => binding,
                Self::Second => second,
            },
        }
    }

    pub(crate) fn get_mut<T>(self, pair: &mut [T; 2]) -> &mut T {
        match pair {
            [binding, second] => match self {
                Self::Binding => binding,
                Self::Second => second,
            },
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct ChainId(u64);

impl ChainId {
    pub(crate) const EMPTY: Self = Self(0);
}

/// The exact component and identities that a fresh request has to recheck.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Edge {
    pub(crate) holder: FileId,
    pub(crate) point: FileId,
    pub(crate) target: VolumeSlot,
    pub(crate) root: FileId,
    name: [u8; 255],
    length: u8,
}

impl Edge {
    pub(crate) fn new(
        holder: FileId,
        name: &[u8],
        point: FileId,
        target: VolumeSlot,
        root: FileId,
    ) -> Result<Self, VfsError> {
        let length = u8::try_from(name.len()).map_err(|_| VfsError::Protocol)?;
        let mut edge = Self {
            holder,
            point,
            target,
            root,
            name: [0; 255],
            length,
        };
        edge.name
            .get_mut(..name.len())
            .ok_or(VfsError::Protocol)?
            .copy_from_slice(name);
        Ok(edge)
    }

    pub(crate) fn name(&self) -> &[u8] {
        self.name
            .get(..usize::from(self.length))
            .unwrap_or_default()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Identity {
    pub(crate) file: FileId,
    pub(crate) chain: ChainId,
}

struct Record {
    prefix: ChainId,
    edge: Edge,
    users: usize,
}

pub(super) struct ChainUpdate {
    pub(super) id: ChainId,
    record: Option<Record>,
}

#[derive(Default)]
pub(super) struct Chains {
    records: SortedMap<ChainId, Record>,
    // Only ids move when this index inserts or removes a key.
    by_edge: Vec<ChainId>,
    last_id: u64,
    users: usize,
    full: u64,
}

// Each live or reserved slot includes its index key and the component bytes.
const SLOT_BYTES: usize = size_of::<(ChainId, Record)>() + size_of::<ChainId>();
const _: () = assert!(SLOT_BYTES <= 512 && MAX_RECORDS * SLOT_BYTES <= 32 * 1024 * 1024);

pub(super) fn file_key(file: FileId) -> (u32, u32, u32) {
    (file.volume.0, file.vnode.0, file.uniquifier.0)
}

fn edge_key(prefix: ChainId, edge: &Edge) -> impl Ord + use<'_> {
    (
        prefix,
        file_key(edge.holder),
        file_key(edge.point),
        edge.target == VolumeSlot::Second,
        file_key(edge.root),
        edge.name(),
    )
}

impl Chains {
    pub(super) fn reserve_edge(
        &mut self,
        prefix: ChainId,
        edge: &Edge,
    ) -> Result<ChainUpdate, VfsError> {
        if let Ok(position) = self.edge_position(prefix, edge)
            && let Some(&id) = self.by_edge.get(position)
        {
            return Ok(ChainUpdate { id, record: None });
        }
        self.check_users(if prefix == ChainId::EMPTY { 1 } else { 2 })?;
        let next = self.last_id.checked_add(1).ok_or_else(|| self.full())?;
        self.records
            .reserve_bounded(MAX_RECORDS)
            .map_err(|_| self.full())?;
        reserve_bounded(&mut self.by_edge, MAX_RECORDS).map_err(|_| self.full())?;
        self.last_id = next;
        Ok(ChainUpdate {
            id: ChainId(next),
            record: Some(Record {
                prefix,
                edge: *edge,
                users: 0,
            }),
        })
    }

    fn edge_position(&self, prefix: ChainId, edge: &Edge) -> Result<usize, usize> {
        let key = Some(edge_key(prefix, edge));
        self.by_edge.binary_search_by(|id| {
            self.records
                .get(id)
                .map(|record| edge_key(record.prefix, &record.edge))
                .cmp(&key)
        })
    }

    pub(super) fn reserve_users(
        &mut self,
        chain: ChainId,
        edge: Option<&ChainUpdate>,
        new_user: bool,
    ) -> Result<(), VfsError> {
        let prefix_user = edge
            .and_then(|update| update.record.as_ref())
            .is_some_and(|record| record.prefix != ChainId::EMPTY);
        let additional = usize::from(new_user && chain != ChainId::EMPTY)
            .checked_add(usize::from(prefix_user))
            .ok_or(VfsError::Busy)?;
        self.check_users(additional)
    }

    fn check_users(&mut self, additional: usize) -> Result<(), VfsError> {
        if self
            .users
            .checked_add(additional)
            .is_none_or(|total| total > MAX_USERS)
        {
            return Err(self.full());
        }
        Ok(())
    }

    fn full(&mut self) -> VfsError {
        self.full = self.full.saturating_add(1);
        VfsError::Busy
    }

    pub(super) fn record_edge(&mut self, update: ChainUpdate) {
        if let Some(record) = update.record
            && let Err(position) = self.edge_position(record.prefix, &record.edge)
        {
            self.add_user(record.prefix);
            self.by_edge.insert(position, update.id);
            self.records.insert(update.id, record);
        }
    }

    pub(super) fn add_user(&mut self, id: ChainId) {
        if let Some(record) = self.records.get_mut(&id) {
            // The single pending effect has reserved both counts.
            record.users += 1;
            self.users += 1;
        }
    }

    pub(super) fn drop_user(&mut self, mut id: ChainId) {
        while let Some(record) = self.records.get_mut(&id) {
            record.users -= 1;
            self.users -= 1;
            if record.users != 0 {
                break;
            }
            let (prefix, edge) = (record.prefix, record.edge);
            if let Ok(position) = self.edge_position(prefix, &edge) {
                self.by_edge.remove(position);
            }
            self.records.remove(&id);
            id = prefix;
        }
    }

    pub(super) fn replay(&self, mut id: ChainId) -> Result<Vec<Edge>, VfsError> {
        let mut edges = Vec::new();
        if id != ChainId::EMPTY {
            edges
                .try_reserve_exact(MAX_DEPTH)
                .map_err(|_| VfsError::Busy)?;
            if edges.capacity() != MAX_DEPTH {
                return Err(VfsError::Busy);
            }
        }
        while id != ChainId::EMPTY {
            if edges.len() == MAX_DEPTH {
                return Err(VfsError::Stale);
            }
            let record = self.records.get(&id).ok_or(VfsError::Stale)?;
            edges.push(record.edge);
            id = record.prefix;
        }
        edges.reverse();
        Ok(edges)
    }
}
