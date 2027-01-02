// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Fixed-capacity storage and its byte receipt.

use alloc::vec::Vec;
use ironafs_budget::{Account, Allocation, ReserveError};

#[cfg(test)]
mod tests;

// Field order keeps the charge until after the vector is freed.
#[derive(Debug)]
pub(crate) struct Funded<'a, T> {
    pub(crate) storage: Vec<T>,
    charge: Allocation<'a>,
}

impl<'a, T> Funded<'a, T> {
    pub(crate) fn new(account: &'a Account, slots: usize) -> Result<Self, ReserveError> {
        Self::with_allocator(slots, |slots| account.fixed_vec(slots))
    }

    /// Transfers the allocation with its charge to another storage owner.
    pub(crate) fn into_parts(self) -> (Vec<T>, Allocation<'a>) {
        (self.storage, self.charge)
    }

    pub(super) fn with_allocator(
        slots: usize,
        allocate: impl FnOnce(usize) -> Result<(Vec<T>, Allocation<'a>), ReserveError>,
    ) -> Result<Self, ReserveError> {
        let (storage, charge) = allocate(slots)?;
        Self::exact(storage, charge, slots)
    }

    fn exact(storage: Vec<T>, charge: Allocation<'a>, slots: usize) -> Result<Self, ReserveError> {
        let funded = Self { storage, charge };
        if funded.storage.capacity() != slots {
            return Err(ReserveError::Busy);
        }
        Ok(funded)
    }
}
