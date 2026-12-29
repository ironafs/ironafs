// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests of the determinism check shared by the validators' fixtures.

use std::fs;
use std::panic::{self, AssertUnwindSafe};
use std::path::Path;

pub(crate) mod determinism;
pub(crate) mod fixed_bytes;
#[cfg(target_os = "linux")]
pub(crate) mod poll_mount;

use determinism::check_twice;
use fixed_bytes::fixed_bytes;

/// Reads a named fixed-width seed from `fuzz/seeds/<corpus>/` and checks
/// its exact byte length.
///
/// # Panics
///
/// Panics if the seed cannot be read or does not match `width`.
#[track_caller]
pub(crate) fn read_fixed_seed(corpus: &str, name: &str, width: usize) -> Vec<u8> {
    let directory = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fuzz/seeds")
        .join(corpus);
    let input = fs::read(directory.join(name)).unwrap_or_else(|error| panic!("{name}: {error}"));
    assert_eq!(input.len(), width, "{name}");
    input
}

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

#[test]
fn fixed_bytes_zero_fills_short_inputs_and_truncates_long_ones() {
    assert_eq!(fixed_bytes::<4>(&[]), [0, 0, 0, 0]);
    assert_eq!(fixed_bytes::<4>(&[1, 2]), [1, 2, 0, 0]);
    assert_eq!(fixed_bytes::<4>(&[1, 2, 3, 4]), [1, 2, 3, 4]);
    assert_eq!(fixed_bytes::<4>(&[1, 2, 3, 4, 5, 6]), [1, 2, 3, 4]);
}
