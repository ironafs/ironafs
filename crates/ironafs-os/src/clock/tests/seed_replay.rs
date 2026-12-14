// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Stable replay of the tracked seeds through the fuzz target's checks,
//! each with its exact result.

use std::fs;
use std::io;
use std::path::Path;

use super::invariants::{WIDTH, check_input};
use crate::clock::{ClockError, OsClock};

/// Reads the named seed, checks it is the fixture's width and returns its
/// checked result.
///
/// # Panics
///
/// Panics if the seed cannot be read, is not 18 bytes long or violates an
/// invariant.
#[track_caller]
fn replay_seed(name: &str) -> Result<u64, ClockError> {
    let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fuzz/seeds/ironafs-os_clock");
    let input = fs::read(directory.join(name)).unwrap_or_else(|error| panic!("{name}: {error}"));
    assert_eq!(input.len(), WIDTH, "{name}");
    check_input(&input)
}

#[test]
fn replay_valid_max_part() {
    assert_eq!(replay_seed("valid-max-part"), Ok(3_999_999_999));
}

#[test]
fn replay_valid_at_limit() {
    assert_eq!(replay_seed("valid-at-limit"), Ok(u64::MAX));
}

#[test]
fn replay_overflow_past_limit() {
    assert_eq!(
        replay_seed("overflow-past-limit"),
        Err(ClockError::Overflow {
            clock: OsClock::Awake
        })
    );
}

#[test]
fn replay_overflow_seconds() {
    assert_eq!(
        replay_seed("overflow-seconds"),
        Err(ClockError::Overflow {
            clock: OsClock::Boot
        })
    );
}

#[test]
fn replay_invalid_part_one_second() {
    assert_eq!(
        replay_seed("invalid-part-one-second"),
        Err(ClockError::Invalid {
            clock: OsClock::Boot,
            seconds: 0,
            nanos: 1_000_000_000
        })
    );
}

#[test]
fn replay_invalid_part_negative() {
    assert_eq!(
        replay_seed("invalid-part-negative"),
        Err(ClockError::Invalid {
            clock: OsClock::Awake,
            seconds: 0,
            nanos: -1
        })
    );
}

#[test]
fn replay_invalid_seconds_negative() {
    assert_eq!(
        replay_seed("invalid-seconds-negative"),
        Err(ClockError::Invalid {
            clock: OsClock::Boot,
            seconds: -1,
            nanos: 0
        })
    );
}

#[test]
fn replay_failed() {
    assert_eq!(
        replay_seed("failed"),
        Err(ClockError::Failed {
            clock: OsClock::Awake,
            error: io::Error::from_raw_os_error(22)
        })
    );
}
