// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Stable replay of the tracked seeds through the fuzz target's checks,
//! each with its exact result.

use std::fs;
use std::path::Path;

use super::invariants::{Outcome, WIDTH, check_input};

/// Reads the named seed, checks it is the fixture's width and returns its
/// checked result.
///
/// # Panics
///
/// Panics if the seed cannot be read, is not 16 bytes long or violates an
/// invariant.
#[track_caller]
fn replay_seed(name: &str) -> Outcome {
    let directory =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fuzz/seeds/ironafs-os_statvfs");
    let input = fs::read(directory.join(name)).unwrap_or_else(|error| panic!("{name}: {error}"));
    assert_eq!(input.len(), WIDTH, "{name}");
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
