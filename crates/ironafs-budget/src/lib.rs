// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! A thread-confined account for usable allocation capacity.
//!
//! Check the byte count and allocation layout, reserve the request, then
//! allocate fallibly with an exact request. Read the returned capacity and
//! reserve any excess immediately, before use, publication or another
//! allocation. If that charge is refused, drop the allocation first.
//!
//! During growth, keep the old allocation and its receipt while making and
//! reconciling the replacement. Move the contents only after reconciliation
//! and drop the old storage before returning its charge.
//!
//! ```
//! use ironafs_budget::{Account, ReserveError};
//!
//! let account = Account::new(8);
//! let receipt = account.reserve(8)?;
//! assert_eq!(account.reserve(1).unwrap_err(), ReserveError::Busy);
//! drop(receipt);
//! assert_eq!(account.reserved(), 0);
//! # Ok::<(), ReserveError>(())
//! ```

#![no_std]

extern crate alloc;

use alloc::{
    collections::{TryReserveError, VecDeque},
    rc::Rc,
    vec::Vec,
};
use core::{alloc::Layout, cell::Cell, error::Error, fmt, marker::PhantomData};

mod sorted_map;
pub use sorted_map::{SortedMap, reserve_bounded};

#[cfg(test)]
mod tests;

/// The working process byte ceiling for one-reader setup.
pub const PROCESS_BYTES: usize = 134_217_728;

/// The charges against one fixed ceiling.
///
/// The account stays on its creating thread.
///
/// ```compile_fail,E0277
/// fn send<T: Send>() {}
/// send::<ironafs_budget::Account>();
/// ```
///
/// ```compile_fail,E0277
/// fn share<T: Sync>() {}
/// share::<ironafs_budget::Account>();
/// ```
#[derive(Debug)]
pub struct Account {
    ceiling: usize,
    reserved: Cell<usize>,
    faults: Cell<usize>,
    thread: PhantomData<Rc<()>>,
}

impl Account {
    /// Starts an empty account without allocating.
    #[must_use]
    pub const fn new(ceiling: usize) -> Self {
        Self {
            ceiling,
            reserved: Cell::new(0),
            faults: Cell::new(0),
            thread: PhantomData,
        }
    }

    /// Charges `bytes` without waiting or allocating. Zero always succeeds.
    ///
    /// # Errors
    ///
    /// Returns [`ReserveError::Overflow`] if the sum is unrepresentable or
    /// [`ReserveError::Busy`] if it exceeds the ceiling. Either refusal
    /// leaves the account unchanged.
    pub fn reserve(&self, bytes: usize) -> Result<Reservation<'_>, ReserveError> {
        let total = self
            .reserved
            .get()
            .checked_add(bytes)
            .ok_or(ReserveError::Overflow)?;
        if total > self.ceiling {
            return Err(ReserveError::Busy);
        }
        self.reserved.set(total);
        Ok(Reservation {
            account: self,
            bytes,
        })
    }

    /// Allocates an empty vector with funded capacity for at least `slots`.
    /// Store the receipt after the vector in its owner so the storage drops
    /// first. The collection type does not enforce the funded capacity.
    ///
    /// # Errors
    ///
    /// Returns Overflow for an invalid layout or Busy if funding or allocation fails.
    #[must_use = "keep the receipt with its funded storage"]
    pub fn fixed_vec<T>(&self, slots: usize) -> Result<(Vec<T>, Allocation<'_>), ReserveError> {
        self.allocate::<T, _>(slots, |slots| {
            let mut storage = Vec::new();
            storage.try_reserve_exact(slots)?;
            let capacity = storage.capacity();
            Ok((storage, capacity))
        })
    }

    /// Allocates an empty queue with funded capacity for at least `slots`.
    /// Store the receipt after the queue in its owner so the storage drops
    /// first. The collection type does not enforce the funded capacity.
    ///
    /// # Errors
    ///
    /// Returns Overflow for an invalid layout or Busy if funding or allocation fails.
    #[must_use = "keep the receipt with its funded storage"]
    pub fn fixed_queue<T>(
        &self,
        slots: usize,
    ) -> Result<(VecDeque<T>, Allocation<'_>), ReserveError> {
        self.allocate::<T, _>(slots, |slots| {
            let mut storage = VecDeque::new();
            storage.try_reserve_exact(slots)?;
            let capacity = storage.capacity();
            Ok((storage, capacity))
        })
    }

    fn allocate<T, S>(
        &self,
        slots: usize,
        exact: impl FnOnce(usize) -> Result<(S, usize), TryReserveError>,
    ) -> Result<(S, Allocation<'_>), ReserveError> {
        let bytes = |count| {
            Layout::array::<T>(count)
                .map(|layout| layout.size())
                .map_err(|_| ReserveError::Overflow)
        };
        let requested = self.reserve(bytes(slots)?)?;
        let (storage, capacity) = exact(slots).map_err(|_| ReserveError::Busy)?;
        let extra = bytes(capacity)?
            .checked_sub(requested.bytes())
            .ok_or(ReserveError::Overflow)?;
        let excess = if extra == 0 {
            None
        } else {
            Some(self.reserve(extra)?)
        };
        Ok((
            storage,
            Allocation {
                _requested: requested,
                _excess: excess,
            },
        ))
    }

    /// Returns the fixed ceiling in bytes.
    #[must_use]
    pub const fn ceiling(&self) -> usize {
        self.ceiling
    }

    /// Returns the bytes currently charged.
    #[must_use]
    pub fn reserved(&self) -> usize {
        self.reserved.get()
    }

    /// Returns the number of invalid refunds, saturated at `usize::MAX`.
    #[must_use]
    pub fn faults(&self) -> usize {
        self.faults.get()
    }

    fn refund(&self, bytes: usize) {
        if let Some(total) = self.reserved.get().checked_sub(bytes) {
            self.reserved.set(total);
        } else {
            self.faults.set(self.faults.get().saturating_add(1));
        }
    }
}

/// Receipts for the requested and any additional usable allocation capacity.
#[derive(Debug)]
#[must_use = "keep the receipts until their storage is freed"]
pub struct Allocation<'a> {
    _requested: Reservation<'a>,
    _excess: Option<Reservation<'a>>,
}

impl<'a> Allocation<'a> {
    /// Combines the receipts for this allocation into one without reserving again.
    pub fn into_receipt(self) -> Reservation<'a> {
        let Self {
            _requested: mut requested,
            _excess: excess,
        } = self;
        if let Some(mut extra) = excess {
            // Both are parts of one already-funded capacity on the same account.
            requested.bytes += core::mem::take(&mut extra.bytes);
        }
        requested
    }
}

/// The owner of one byte charge.
///
/// Drop the storage before dropping its receipt. For shared storage the
/// final owner returns the charge. Borrowing adds no charge, and making
/// an independent copy needs a new receipt. Leaking a receipt keeps its
/// charge.
///
/// ```compile_fail,E0277
/// fn cloneable<T: Clone>() {}
/// cloneable::<ironafs_budget::Reservation<'_>>();
/// ```
///
/// ```compile_fail,E0277
/// fn send<T: Send>() {}
/// send::<ironafs_budget::Reservation<'_>>();
/// ```
#[derive(Debug)]
#[must_use = "keep the reservation until its storage is freed"]
pub struct Reservation<'a> {
    account: &'a Account,
    bytes: usize,
}

impl Reservation<'_> {
    /// Returns the bytes charged by this receipt.
    #[must_use]
    pub const fn bytes(&self) -> usize {
        self.bytes
    }

    /// Takes ownership of another charge on this account.
    ///
    /// # Errors
    ///
    /// Returns the other receipt intact on a different account or overflow.
    pub fn merge(&mut self, mut other: Self) -> Result<(), Self> {
        if core::ptr::eq(self.account, other.account)
            && let Some(total) = self.bytes.checked_add(other.bytes)
        {
            self.bytes = total;
            other.bytes = 0;
            Ok(())
        } else {
            Err(other)
        }
    }

    /// Returns part of this charge after the corresponding storage is dropped.
    ///
    /// # Errors
    ///
    /// Returns Overflow if the receipt does not own that many bytes.
    pub fn release(&mut self, bytes: usize) -> Result<(), ReserveError> {
        self.bytes = self
            .bytes
            .checked_sub(bytes)
            .ok_or(ReserveError::Overflow)?;
        self.account.refund(bytes);
        Ok(())
    }
}

impl Drop for Reservation<'_> {
    fn drop(&mut self) {
        self.account.refund(self.bytes);
    }
}

/// Why an account refused a charge.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ReserveError {
    /// The requested total exceeds the ceiling.
    Busy,
    /// The requested total cannot be represented.
    Overflow,
}

impl fmt::Display for ReserveError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Busy => "byte account is full",
            Self::Overflow => "byte account total overflows",
        })
    }
}

impl Error for ReserveError {}
