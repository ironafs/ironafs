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
