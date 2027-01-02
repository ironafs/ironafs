// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Sorted table entries with capacity that can be reserved before publication.

use alloc::vec::Vec;

use crate::{Account, Allocation, ReserveError};

/// A key-ordered table whose vector capacity can be reserved before publication.
#[derive(Debug)]
pub struct SortedMap<K, V> {
    entries: Vec<(K, V)>,
}

impl<K: Ord, V> SortedMap<K, V> {
    /// Creates an empty table without allocating.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            entries: Vec::new(),
        }
    }

    /// Returns the entry count.
    #[must_use]
    pub const fn len(&self) -> usize {
        self.entries.len()
    }

    /// Returns the usable allocation capacity in entries.
    #[must_use]
    pub fn capacity(&self) -> usize {
        self.entries.capacity()
    }

    /// Whether the table contains no entries.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Allocates an empty table with its capacity funded at startup.
    /// Store the receipt after the table in its owner so the storage drops
    /// first. The table type does not enforce the funded capacity.
    ///
    /// # Errors
    ///
    /// Returns a layout, funding or allocation refusal as in [`Account::fixed_vec`].
    #[must_use = "keep the receipt with its funded storage"]
    pub fn fixed(account: &Account, slots: usize) -> Result<(Self, Allocation<'_>), ReserveError> {
        let (entries, charge) = account.fixed_vec(slots)?;
        Ok((Self { entries }, charge))
    }

    /// Reserves one insertion slot for a caller that enforces its own cap.
    ///
    /// # Errors
    ///
    /// Returns Busy if the allocation fails.
    pub fn reserve_one(&mut self) -> Result<(), ReserveError> {
        self.entries.try_reserve(1).map_err(|_| ReserveError::Busy)
    }

    /// Reserves one insertion slot under the given entry limit.
    ///
    /// # Errors
    ///
    /// Returns Busy on allocation failure or a full table.
    pub fn reserve_bounded(&mut self, limit: usize) -> Result<(), ReserveError> {
        reserve_bounded(&mut self.entries, limit)
    }

    /// Reserves one insertion slot, keeping both tables funded through replacement.
    ///
    /// # Errors
    ///
    /// Returns a capacity or funding refusal without changing the table.
    pub fn reserve_funded<'a>(
        &mut self,
        limit: usize,
        account: &'a Account,
        charge: &mut Option<Allocation<'a>>,
    ) -> Result<(), ReserveError> {
        if let Some(target) = growth_target(&self.entries, limit)? {
            let (mut replacement, receipt) = Self::fixed(account, target)?;
            replacement.entries.append(&mut self.entries);
            *self = replacement;
            *charge = Some(receipt);
        }
        Ok(())
    }

    /// Iterates over entries in ascending key order.
    pub fn iter(&self) -> impl Iterator<Item = &(K, V)> {
        self.entries.iter()
    }

    /// Iterates over values in ascending key order.
    pub fn values(&self) -> impl Iterator<Item = &V> {
        self.iter().map(|(_, value)| value)
    }

    /// Iterates over mutable values in ascending key order.
    pub fn values_mut(&mut self) -> impl Iterator<Item = &mut V> {
        self.entries.iter_mut().map(|(_, value)| value)
    }

    /// Whether the key is present.
    #[must_use]
    pub fn contains_key(&self, key: &K) -> bool {
        self.position(key).is_ok()
    }

    fn position(&self, key: &K) -> Result<usize, usize> {
        self.entries.binary_search_by(|(stored, _)| stored.cmp(key))
    }

    /// Looks up a key by binary search.
    pub fn get(&self, key: &K) -> Option<&V> {
        let index = self.position(key).ok()?;
        self.entries.get(index).map(|(_, value)| value)
    }

    /// Looks up a mutable value by binary search.
    pub fn get_mut(&mut self, key: &K) -> Option<&mut V> {
        let index = self.position(key).ok()?;
        self.entries.get_mut(index).map(|(_, value)| value)
    }

    /// Inserts at the binary search position. Publication callers reserve a
    /// slot first and serialize any change between reserve and insert.
    pub fn insert(&mut self, key: K, value: V) {
        match self.position(&key) {
            Ok(index) => {
                if let Some((_, stored)) = self.entries.get_mut(index) {
                    *stored = value;
                }
            }
            Err(index) => self.entries.insert(index, (key, value)),
        }
    }

    /// Removes the key and returns the value without shrinking capacity.
    pub fn remove(&mut self, key: &K) -> Option<V> {
        let index = self.position(key).ok()?;
        Some(self.entries.remove(index).1)
    }
}

impl<K: Ord, V> Default for SortedMap<K, V> {
    fn default() -> Self {
        Self::new()
    }
}

/// Reserves a slot with geometric growth capped at the table's slot limit.
///
/// # Errors
///
/// Returns Busy on allocation failure or a full table.
pub fn reserve_bounded<T>(entries: &mut Vec<T>, limit: usize) -> Result<(), ReserveError> {
    if let Some(target) = growth_target(entries, limit)? {
        entries
            .try_reserve_exact(target - entries.len())
            .map_err(|_| ReserveError::Busy)?;
    }
    Ok(())
}

fn growth_target<T>(entries: &Vec<T>, limit: usize) -> Result<Option<usize>, ReserveError> {
    let len = entries.len();
    if len >= limit {
        return Err(ReserveError::Busy);
    }
    Ok((len == entries.capacity()).then(|| len.saturating_mul(2).max(1).min(limit)))
}
