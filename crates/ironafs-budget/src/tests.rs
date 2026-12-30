// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Invalid returns at the account's private refund boundary.

use super::Account;

#[test]
fn repeated_return_below_zero_counts_a_fault_without_refunding() {
    let account = Account::new(3);
    let first = account.reserve(2).unwrap();
    let remaining = account.reserve(1).unwrap();
    drop(first);
    account.refund(2);
    assert_eq!(account.reserved(), 1);
    assert_eq!(account.faults(), 1);
    account.refund(2);
    assert_eq!(account.reserved(), 1);
    assert_eq!(account.faults(), 2);
    drop(remaining);
    assert_eq!(account.reserved(), 0);
}

#[test]
fn invalid_refunds_saturate_the_fault_count() {
    let account = Account::new(1);
    let remaining = account.reserve(1).unwrap();
    account.faults.set(usize::MAX - 1);
    account.refund(2);
    assert_eq!(account.faults(), usize::MAX);
    account.refund(2);
    assert_eq!(account.faults(), usize::MAX);
    assert_eq!(account.reserved(), 1);
    drop(remaining);
    assert_eq!(account.reserved(), 0);
}

#[test]
fn fixed_capacity_is_charged_before_allocation_and_excess_is_refused() {
    use crate::ReserveError;
    use alloc::vec::Vec;

    let account = Account::new(8);
    let result = account.allocate::<u8, _>(8, |slots| {
        assert_eq!(account.reserved(), 8);
        let mut bytes = Vec::<u8>::new();
        bytes.try_reserve_exact(slots + 1)?;
        let capacity = bytes.capacity();
        Ok((bytes, capacity))
    });
    assert_eq!(result.unwrap_err(), ReserveError::Busy);
    assert_eq!(account.reserved(), 0);
    assert_eq!(account.faults(), 0);

    let held = account.reserve(1).unwrap();
    let result = account.allocate::<u8, Vec<u8>>(8, |_| panic!("allocation after refusal"));
    assert_eq!(result.unwrap_err(), ReserveError::Busy);
    assert_eq!(account.reserved(), 1);
    drop(held);
    assert_eq!(account.reserved(), 0);
}

#[test]
fn allocation_failure_returns_only_its_startup_charge() {
    use crate::ReserveError;
    use alloc::vec::Vec;

    let account = Account::new(12);
    let held = account.reserve(4).unwrap();
    let result = account.allocate::<u8, ()>(8, |slots| {
        assert_eq!(slots, 8);
        assert_eq!(account.reserved(), 12);
        // Produce a fallible allocation error without asking the allocator
        // to exhaust memory.
        Vec::<u8>::new().try_reserve_exact(usize::MAX)?;
        Ok(((), 0))
    });
    assert_eq!(result.unwrap_err(), ReserveError::Busy);
    assert_eq!(account.reserved(), 4);
    drop(held);
    assert_eq!(account.reserved(), 0);
    assert_eq!(account.faults(), 0);
}
