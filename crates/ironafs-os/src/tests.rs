// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests of the determinism check shared by the validators' fixtures, and
//! the reader their fuzz inputs share.

use std::panic::{self, AssertUnwindSafe};

pub(crate) mod bytes;
pub(crate) mod determinism;

use determinism::check_twice;

/// The trailing byte of a `-sentinel` seed: not zero, so it differs from
/// the zero the reader supplies past an input's end.
pub(crate) const SENTINEL: u8 = 0xA5;

#[test]
fn check_twice_checks_the_original_slice_twice_and_returns_the_first_result() {
    #[derive(PartialEq)]
    struct Outcome(Vec<u8>);

    let input = b"fixture";
    let mut calls = Vec::new();
    let mut allocations = Vec::new();
    let first = check_twice(input, |bytes| {
        calls.push((bytes.as_ptr(), bytes.len()));
        let outcome = Outcome(bytes.to_vec());
        allocations.push(outcome.0.as_ptr());
        outcome
    });
    assert_eq!(calls.len(), 2);
    for call in calls {
        assert_eq!(call, (input.as_ptr(), input.len()));
    }
    assert!(first == Outcome(input.to_vec()));
    assert_ne!(allocations[0], allocations[1]);
    assert_eq!(first.0.as_ptr(), allocations[0]);
}

#[test]
fn check_twice_panics_when_the_results_differ() {
    let mut calls = 0;
    let result = panic::catch_unwind(AssertUnwindSafe(|| {
        check_twice(&[], |_| {
            calls += 1;
            calls
        })
    }));
    assert_eq!(calls, 2);
    let panic = result.unwrap_err();
    assert_eq!(
        panic.downcast_ref::<&str>().copied(),
        Some("the same input gave another result")
    );
}
