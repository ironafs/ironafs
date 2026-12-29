// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Stable replay of the tracked seeds through the fuzz target's checks,
//! each with its exact result.

use super::invariants::{Outcome, WIDTH, check_input};
use crate::tests::read_fixed_seed;

/// Reads the named seed, checks it is the fixture's width and returns its
/// checked result.
///
/// # Panics
///
/// Panics if the seed cannot be read, is not 16 bytes long or violates an
/// invariant.
#[track_caller]
fn replay_seed(name: &str) -> Outcome {
    let input = read_fixed_seed("ironafs-os_statvfs", name, WIDTH);
    check_input(&input)
}

#[test]
fn replay_fits_typical() {
    assert_eq!(replay_seed("fits-typical"), Ok(4_096_000));
}

#[test]
fn replay_fits_at_limit() {
    assert_eq!(replay_seed("fits-at-limit"), Ok(u64::MAX));
}

#[test]
fn replay_zero_fragment() {
    assert_eq!(replay_seed("zero-fragment"), Ok(0));
}

#[test]
fn replay_overflow_past_limit() {
    assert_eq!(
        replay_seed("overflow-past-limit"),
        Err(Some((1 << 32, 1 << 32)))
    );
}

#[test]
fn replay_overflow_largest() {
    assert_eq!(
        replay_seed("overflow-largest"),
        Err(Some((u64::MAX, u64::MAX)))
    );
}
