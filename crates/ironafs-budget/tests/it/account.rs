// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Reservations, refusals and ownership through the public interface.

use ironafs_budget::{Account, PROCESS_BYTES, ReserveError};

#[test]
fn process_ceiling_is_128_mib() {
    assert_eq!(PROCESS_BYTES, 134_217_728);
    assert_eq!(Account::new(PROCESS_BYTES).ceiling(), PROCESS_BYTES);
}

#[test]
fn overflowing_sum_is_out_of_range_even_above_the_ceiling() {
    let account = Account::new(2);
    let receipt = account.reserve(1).unwrap();
    assert_eq!(
        account.reserve(usize::MAX).unwrap_err(),
        ReserveError::Overflow
    );
    assert_eq!(account.reserve(2).unwrap_err(), ReserveError::Busy);
    assert_eq!(account.reserved(), 1);
    drop(receipt);
}

#[test]
fn reservation_error_display_names_each_refusal() {
    assert_eq!(ReserveError::Busy.to_string(), "byte account is full");
    assert_eq!(
        ReserveError::Overflow.to_string(),
        "byte account total overflows"
    );
}

#[test]
fn reservations_compete_for_one_ceiling() {
    let account = Account::new(5);
    assert_eq!(account.ceiling(), 5);
    assert_eq!(account.reserved(), 0);
    let first = account.reserve(3).unwrap();
    assert_eq!(first.bytes(), 3);
    assert_eq!(account.reserve(3).unwrap_err(), ReserveError::Busy);
    assert_eq!(account.reserved(), 3);
    let second = account.reserve(2).unwrap();
    assert_eq!(account.reserved(), 5);
    drop(first);
    assert_eq!(account.reserved(), 2);
    drop(second);
    assert_eq!(account.reserved(), 0);
    assert_eq!(account.faults(), 0);
}

#[test]
fn reservation_overflow_leaves_the_charge_intact() {
    let account = Account::new(usize::MAX);
    let receipt = account.reserve(1).unwrap();
    assert_eq!(
        account.reserve(usize::MAX).unwrap_err(),
        ReserveError::Overflow
    );
    assert_eq!(account.reserved(), 1);
    drop(receipt);
    assert_eq!(account.reserved(), 0);
}

#[test]
fn zero_reservation_succeeds_at_the_ceiling() {
    let account = Account::new(0);
    let empty = account.reserve(0).unwrap();
    assert_eq!(empty.bytes(), 0);
    drop(empty);
    assert_eq!(account.reserved(), 0);
    assert_eq!(account.faults(), 0);
}

#[test]
fn leaked_receipt_keeps_its_charge() {
    let account = Account::new(1);
    core::mem::forget(account.reserve(1).unwrap());
    assert_eq!(account.reserved(), 1);
    assert_eq!(account.reserve(1).unwrap_err(), ReserveError::Busy);
    assert_eq!(account.faults(), 0);
}
