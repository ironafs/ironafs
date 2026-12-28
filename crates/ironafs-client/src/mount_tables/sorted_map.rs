// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Sorted table entries with capacity that can be reserved before publication.

use ironafs_vfs::VfsError;

/// The mount needs both deterministic keys and allocation-free recording.
pub(super) struct SortedMap<K, V> {
    entries: Vec<(K, V)>,
}

impl<K: Ord, V> SortedMap<K, V> {
    pub(super) const fn new() -> Self {
        Self {
            entries: Vec::new(),
        }
    }

    pub(super) const fn len(&self) -> usize {
        self.entries.len()
    }

    #[cfg(test)]
    pub(super) fn capacity(&self) -> usize {
        self.entries.capacity()
    }

    pub(super) fn reserve_one(&mut self) -> Result<(), VfsError> {
        self.entries.try_reserve(1).map_err(|_| VfsError::Busy)
    }

    pub(super) fn reserve_bounded(&mut self, limit: usize) -> Result<(), VfsError> {
        reserve_bounded(&mut self.entries, limit)
    }

    #[cfg(test)]
    pub(super) fn iter(&self) -> impl Iterator<Item = &(K, V)> {
        self.entries.iter()
    }

    fn position(&self, key: &K) -> Result<usize, usize> {
        self.entries.binary_search_by(|(stored, _)| stored.cmp(key))
    }

    pub(super) fn get(&self, key: &K) -> Option<&V> {
        let index = self.position(key).ok()?;
        self.entries.get(index).map(|(_, value)| value)
    }

    pub(super) fn get_mut(&mut self, key: &K) -> Option<&mut V> {
        let index = self.position(key).ok()?;
        self.entries.get_mut(index).map(|(_, value)| value)
    }

    /// Inserts at the binary search position. Publication callers reserve a
    /// slot first and serialize any change between reserve and insert.
    pub(super) fn insert(&mut self, key: K, value: V) {
        match self.position(&key) {
            Ok(index) => {
                if let Some((_, stored)) = self.entries.get_mut(index) {
                    *stored = value;
                }
            }
            Err(index) => self.entries.insert(index, (key, value)),
        }
    }

    pub(super) fn remove(&mut self, key: &K) {
        if let Ok(index) = self.position(key) {
            self.entries.remove(index);
        }
    }
}

impl<K: Ord, V> Default for SortedMap<K, V> {
    fn default() -> Self {
        Self::new()
    }
}

/// Reserves a slot with geometric growth capped at the table's slot limit.
pub(super) fn reserve_bounded<T>(entries: &mut Vec<T>, limit: usize) -> Result<(), VfsError> {
    let len = entries.len();
    if len >= limit {
        return Err(VfsError::Busy);
    }
    if len == entries.capacity() {
        let target = len.saturating_mul(2).max(1).min(limit);
        entries
            .try_reserve_exact(target - len)
            .map_err(|_| VfsError::Busy)?;
    }
    Ok(())
}
