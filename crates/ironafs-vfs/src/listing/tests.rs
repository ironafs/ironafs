// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests for the cap of a listing's budget.

use super::{Cookie, ListingBudget, MAX_LISTING_BYTES};
use crate::VfsError;

#[test]
fn listing_budget_keeps_its_bytes_up_to_the_cap() {
    assert_eq!(MAX_LISTING_BYTES, 1_048_576);
    for bytes in [0, 1, 4096, 1_048_576] {
        assert_eq!(
            ListingBudget::new(bytes).map(|budget| u64::from(budget.bytes())),
            Ok(bytes)
        );
    }
}

#[test]
fn listing_budget_refuses_more_than_the_cap() {
    // The last two would pass if only their low 32 bits were read.
    for bytes in [1_048_577, u64::from(u32::MAX), 1 << 32, (1 << 32) | 4096] {
        assert_eq!(
            ListingBudget::new(bytes),
            Err(VfsError::OutOfRange),
            "{bytes}"
        );
    }
}

#[test]
fn listing_starts_at_cookie_zero() {
    assert_eq!(Cookie::START, Cookie(0));
}
