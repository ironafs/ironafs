// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Per-input checks of the clock read conversion, shared with the fuzz target.

use std::io;

use crate::clock::{ClockError, OsClock, nanos};

/// The fixture's width (ADR 0008, `fixed_width 18`): the clock selector,
/// the result selector, then the seconds and nanoseconds, each a
/// little-endian `i64`.
pub(super) const WIDTH: usize = 18;

/// What one read returned, as the fixture states it.
struct Read {
    clock: OsClock,
    read: io::Result<(i64, i64)>,
}

/// Reads the fixture. Bytes past its end read as zero; bytes past the
/// width are not read.
fn read(input: &[u8]) -> Read {
    let mut bytes = [0; WIDTH];
    for (slot, byte) in bytes.iter_mut().zip(input) {
        *slot = *byte;
    }
    let [clock, result, rest @ ..] = bytes;
    let mut seconds = [0; 8];
    let mut part = [0; 8];
    let (head, tail) = rest.split_at(8);
    seconds.copy_from_slice(head);
    part.copy_from_slice(tail);
    let clock = if clock.is_multiple_of(2) {
        OsClock::Boot
    } else {
        OsClock::Awake
    };
    let read = if result.is_multiple_of(2) {
        Ok((i64::from_le_bytes(seconds), i64::from_le_bytes(part)))
    } else {
        // A refused read carries an errno, taken from the seconds' low bytes.
        let [a, b, c, d, ..] = seconds;
        Err(io::Error::from_raw_os_error(i32::from_le_bytes([
            a, b, c, d,
        ])))
    };
    Read { clock, read }
}

/// What the conversion must return, stated afresh with 128-bit arithmetic,
/// which cannot overflow for any two `i64`s.
fn expected(clock: OsClock, read: &io::Result<(i64, i64)>) -> Result<u64, ClockError> {
    let (seconds, nanos) = match read {
        Ok(pair) => *pair,
        Err(error) => {
            return Err(ClockError::Failed {
                clock,
                error: io::Error::from_raw_os_error(error.raw_os_error().unwrap_or_default()),
            });
        }
    };
    if seconds < 0 || !(0..1_000_000_000).contains(&nanos) {
        return Err(ClockError::Invalid {
            clock,
            seconds,
            nanos,
        });
    }
    let total = i128::from(seconds) * 1_000_000_000 + i128::from(nanos);
    u64::try_from(total).map_err(|_| ClockError::Overflow { clock })
}

/// Converts the fixture's read once and checks the result.
#[track_caller]
fn check(input: &[u8]) -> Result<u64, ClockError> {
    let Read { clock, read } = read(input);
    let wanted = expected(clock, &read);
    let got = nanos(clock, read);
    assert!(
        got == wanted,
        "the conversion returned {got:?} where the checks give {wanted:?}"
    );
    got
}

/// Converts the fixture's read twice, checking each result against the
/// conversion stated afresh, and returns it.
///
/// # Panics
///
/// Panics if a result differs from the one stated afresh, or the two runs
/// differ.
#[track_caller]
pub(super) fn check_input(input: &[u8]) -> Result<u64, ClockError> {
    let first = check(input);
    let second = check(input);
    assert!(first == second, "the same input gave another result");
    first
}
