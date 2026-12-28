// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The accepted crossings and the users that keep their prefixes live.

use ironafs_proto::FileId;
use ironafs_vfs::VfsError;

use super::sorted_map::SortedMap;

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
    last_id: u64,
    users: usize,
    full: u64,
}

// Each live or reserved slot includes its index key and the component bytes.
const _: () = assert!(size_of::<(ChainId, Record)>() <= 512);

impl Chains {
    pub(super) fn reserve_edge(
        &mut self,
        prefix: ChainId,
        edge: &Edge,
    ) -> Result<ChainUpdate, VfsError> {
        if let Some((id, _)) = self
            .records
            .iter()
            .find(|(_, record)| record.prefix == prefix && record.edge == *edge)
        {
            return Ok(ChainUpdate {
                id: *id,
                record: None,
            });
        }
        if self.records.len() >= MAX_RECORDS {
            return Err(self.full());
        }
        self.check_users(if prefix == ChainId::EMPTY { 1 } else { 2 })?;
        let next = self.last_id.checked_add(1).ok_or_else(|| self.full())?;
        self.records.reserve_one_exact()?;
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
        if let Some(record) = update.record {
            self.add_user(record.prefix);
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
            let prefix = record.prefix;
            self.records.remove(&id);
            id = prefix;
        }
    }

    pub(super) fn replay(&self, mut id: ChainId) -> Result<Vec<Edge>, VfsError> {
        let mut edges = Vec::new();
        while id != ChainId::EMPTY {
            if edges.len() == MAX_DEPTH {
                return Err(VfsError::Stale);
            }
            let record = self.records.get(&id).ok_or(VfsError::Stale)?;
            edges.try_reserve_exact(1).map_err(|_| VfsError::Busy)?;
            edges.push(record.edge);
            id = record.prefix;
        }
        edges.reverse();
        Ok(edges)
    }
}
