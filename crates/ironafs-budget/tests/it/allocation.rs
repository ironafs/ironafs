// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The test containers have one allocation boundary, with an independent
//! observer. It records the logical request, exact allocation's returned
//! capacity, injected excess and injected failure. It reads the account
//! only to check invariants. It sees only allocations routed here, including
//! an uncharged call to this boundary. It cannot see hidden allocator
//! overhead, allocations elsewhere in the process, or an allocation that
//! also bypasses this boundary.

use std::alloc::Layout;
use std::cell::Cell;
use std::mem::size_of;

use ironafs_budget::{Account, Reservation, ReserveError};

pub(super) type Row = [u8; 2];

#[derive(Clone, Copy, Debug)]
pub(super) enum Injection {
    Exact,
    Excess(usize),
    Fail,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Attempt {
    Returned {
        requested: usize,
        capacity: usize,
        excess_injected: usize,
    },
    Failed {
        requested: usize,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Refused {
    Charge(ReserveError),
    Allocation,
}

pub(super) const BUSY: Refused = Refused::Charge(ReserveError::Busy);

impl From<ReserveError> for Refused {
    fn from(error: ReserveError) -> Self {
        Self::Charge(error)
    }
}

/// Records allocation and release independently of reservation lifetimes.
pub(super) struct Observer<'a> {
    account: &'a Account,
    pub(super) held: Cell<usize>,
    pub(super) attempts: Cell<usize>,
    pub(super) last: Cell<Option<Attempt>>,
    early_return: Cell<bool>,
    capacity_changed: Cell<bool>,
    pub(super) peak_unreconciled: Cell<usize>,
    on_admitted: &'a dyn Fn(usize),
}

impl<'a> Observer<'a> {
    pub(super) fn new(account: &'a Account, on_admitted: &'a dyn Fn(usize)) -> Self {
        Self {
            account,
            held: Cell::new(0),
            attempts: Cell::new(0),
            last: Cell::new(None),
            early_return: Cell::new(false),
            capacity_changed: Cell::new(false),
            peak_unreconciled: Cell::new(0),
            on_admitted,
        }
    }

    #[track_caller]
    pub(super) fn reconciled(&self) {
        let charged = self.account.reserved();
        assert!(
            !self.capacity_changed.get(),
            "storage grew outside the observed allocator"
        );
        assert!(!self.early_return.get(), "receipt returned before storage");
        assert_eq!(
            self.held.get(),
            charged,
            "held capacity differs from charge"
        );
        assert!(charged <= self.account.ceiling());
    }

    #[track_caller]
    fn allocate(
        &self,
        slots: usize,
        injection: Injection,
    ) -> Result<(Vec<Row>, Live<'_>), Refused> {
        let requested = slots * size_of::<Row>();
        let held = self.held.get();
        let charged = self.account.reserved();
        self.attempts.set(self.attempts.get() + 1);

        let mut rows = Vec::new();
        let extra_slots = match injection {
            Injection::Exact | Injection::Fail => 0,
            Injection::Excess(extra) => extra,
        };
        let failed = matches!(injection, Injection::Fail)
            || rows.try_reserve_exact(slots + extra_slots).is_err();
        let capacity = rows.capacity() * size_of::<Row>();
        self.last.set(Some(if failed {
            Attempt::Failed { requested }
        } else {
            Attempt::Returned {
                requested,
                capacity,
                excess_injected: extra_slots * size_of::<Row>(),
            }
        }));
        assert_eq!(
            held + requested,
            charged,
            "allocation lacks its full upfront charge"
        );
        assert!(charged <= self.account.ceiling());
        if failed {
            return Err(Refused::Allocation);
        }
        self.held.set(held + capacity);
        if capacity > requested {
            self.peak_unreconciled
                .set(self.peak_unreconciled.get().max(held + capacity));
        }
        Ok((
            rows,
            Live {
                observer: self,
                capacity,
                unreconciled: capacity - requested,
            },
        ))
    }
}

struct Live<'a> {
    observer: &'a Observer<'a>,
    capacity: usize,
    unreconciled: usize,
}

impl Drop for Live<'_> {
    fn drop(&mut self) {
        let held = self.observer.held.get();
        if held - self.unreconciled > self.observer.account.reserved() {
            self.observer.early_return.set(true);
        }
        self.observer.held.set(held - self.capacity);
    }
}

pub(super) struct Storage<'a> {
    // The tuple drops the vector before reporting its release. Both drop
    // before the receipts, in field order.
    allocation: (Vec<Row>, Live<'a>),
    _requested: Reservation<'a>,
    _excess: Reservation<'a>,
}

impl<'a> Storage<'a> {
    pub(super) fn allocate(
        observer: &'a Observer<'a>,
        slots: usize,
        injection: Injection,
    ) -> Result<Self, Refused> {
        let bytes = Layout::array::<Row>(slots)
            .map_err(|_| ReserveError::Overflow)?
            .size();
        let requested = observer.account.reserve(bytes)?;
        let mut allocation = observer.allocate(slots, injection)?;
        let excess_bytes = allocation.0.capacity() * size_of::<Row>() - bytes;
        let excess = observer.account.reserve(excess_bytes)?;
        allocation.1.unreconciled = 0;
        observer.reconciled();
        (observer.on_admitted)(observer.held.get());
        Ok(Self {
            allocation,
            _requested: requested,
            _excess: excess,
        })
    }

    pub(super) fn rows(&self) -> &[Row] {
        &self.allocation.0
    }

    pub(super) fn rows_mut(&mut self) -> &mut [Row] {
        &mut self.allocation.0
    }

    pub(super) fn capacity(&self) -> usize {
        self.allocation.0.capacity()
    }

    pub(super) fn insert(&mut self, index: usize, row: Row) {
        assert!(self.rows().len() < self.capacity());
        self.allocation.0.insert(index, row);
    }

    pub(super) fn remove(&mut self, index: usize) {
        self.allocation.0.remove(index);
    }

    pub(super) fn extend(&mut self, rows: &[Row]) {
        assert!(rows.len() <= self.capacity() - self.rows().len());
        self.allocation.0.extend_from_slice(rows);
    }

    pub(super) fn fill_to_capacity(&mut self, row: Row) {
        self.allocation.0.resize(self.capacity(), row);
    }
}

impl Drop for Storage<'_> {
    fn drop(&mut self) {
        let (rows, live) = &self.allocation;
        // An in-place allocation would bypass the observer's attempt record.
        if rows.capacity() * size_of::<Row>() != live.capacity {
            live.observer.capacity_changed.set(true);
        }
    }
}

pub(super) fn replace<'a>(
    storage: &mut Option<Storage<'a>>,
    observer: &'a Observer<'a>,
    slots: usize,
    injection: Injection,
) -> Result<(), Refused> {
    let mut replacement = Storage::allocate(observer, slots, injection)?;
    if let Some(old) = storage.as_ref() {
        assert!(old.rows().len() <= slots);
        replacement.extend(old.rows());
    }
    *storage = Some(replacement);
    Ok(())
}

#[test]
fn admitted_samples_skip_refused_allocator_excess() {
    let account = Account::new(8);
    let peak = Cell::new(0);
    let sample = |held| peak.set(peak.get().max(held));
    let observer = Observer::new(&account, &sample);
    let first = Storage::allocate(&observer, 2, Injection::Exact).unwrap();
    assert_eq!(peak.get(), 4);
    assert_eq!(
        Storage::allocate(&observer, 1, Injection::Excess(3)).err(),
        Some(BUSY),
    );
    assert_eq!(peak.get(), 4, "sampled unadmitted allocator excess");
    assert!(observer.peak_unreconciled.get() >= 12);
    observer.reconciled();
    drop(first);
    observer.reconciled();
}

#[test]
fn bounded_mutations_preserve_observed_capacity() {
    let account = Account::new(4);
    let observer = Observer::new(&account, &|_| {});
    let mut storage = Storage::allocate(&observer, 2, Injection::Exact).unwrap();
    storage.extend(&[[1, 2]]);
    storage.insert(0, [3, 4]);
    storage.rows_mut()[1] = [5, 6];
    storage.remove(0);
    assert_eq!(storage.rows(), &[[5, 6]]);
    observer.reconciled();
    drop(storage);
    observer.reconciled();
}
