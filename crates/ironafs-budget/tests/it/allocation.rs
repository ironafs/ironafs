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
    on_peak: &'a dyn Fn(usize),
}

impl<'a> Observer<'a> {
    pub(super) fn new(account: &'a Account, on_peak: &'a dyn Fn(usize)) -> Self {
        Self {
            account,
            held: Cell::new(0),
            attempts: Cell::new(0),
            last: Cell::new(None),
            early_return: Cell::new(false),
            on_peak,
        }
    }

    #[track_caller]
    pub(super) fn reconciled(&self) {
        let charged = self.account.reserved();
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
        // This is the only interval where held capacity may exceed the charge.
        (self.on_peak)(self.held.get());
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
        Ok(Self {
            allocation,
            _requested: requested,
            _excess: excess,
        })
    }

    pub(super) fn rows(&self) -> &Vec<Row> {
        &self.allocation.0
    }

    pub(super) fn rows_mut(&mut self) -> &mut Vec<Row> {
        &mut self.allocation.0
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
        replacement.rows_mut().extend_from_slice(old.rows());
    }
    *storage = Some(replacement);
    Ok(())
}
