// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Per-input checks of the `poll(2)` result validator, shared with the
//! fuzz target `ironafs-os_poll_read` (ADR 0017, `fixed_width 6`).

use crate::poll_read::{PollFlags, PollRead, PollReadError, checked};

/// The fixture's width (ADR 0017, `fixed_width 6`): little-endian
/// `status: i32` (bytes 0..4), then little-endian `revents: i16`
/// (bytes 4..6).
pub(super) const WIDTH: usize = 6;

/// Linux `<poll.h>` bitmasks stated afresh for the independent oracle.
const BIT_IN: i16 = 0x0001;
const BIT_ERR: i16 = 0x0008;
const BIT_HUP: i16 = 0x0010;
const BIT_NVAL: i16 = 0x0020;

/// The validator's outcome in a form two runs can compare directly.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Outcome {
    Readable,
    TimedOut,
    Socket(PollFlags),
    Unexpected {
        status: i32,
        revents: i16,
    },
    /// A variant `checked` must never return (`Interrupted` or `Failed`),
    /// which always fails the oracle assertion below.
    Other,
}

/// Reads the fixture's `(status, revents)` pair. Bytes past its end read
/// as zero; bytes past the width are not read.
fn decode(input: &[u8]) -> (i32, i16) {
    let mut bytes = [0; WIDTH];
    for (slot, byte) in bytes.iter_mut().zip(input) {
        *slot = *byte;
    }
    let [s0, s1, s2, s3, r0, r1] = bytes;
    (
        i32::from_le_bytes([s0, s1, s2, s3]),
        i16::from_le_bytes([r0, r1]),
    )
}

/// What `checked` must return, stated afresh from ADR 0005 sheet 30 and
/// ADR 0017.
fn expected(status: i32, revents: i16) -> Outcome {
    if status == 0 && revents == 0 {
        return Outcome::TimedOut;
    }
    if status == 1 {
        if (revents & BIT_IN) != 0 {
            return Outcome::Readable;
        }
        let err = (revents & BIT_ERR) != 0;
        let hup = (revents & BIT_HUP) != 0;
        let nval = (revents & BIT_NVAL) != 0;
        if err || hup || nval {
            return Outcome::Socket(PollFlags { err, hup, nval });
        }
    }
    Outcome::Unexpected { status, revents }
}

/// Converts `checked`'s result to a comparable [`Outcome`].
fn observe(result: &Result<PollRead, PollReadError>) -> Outcome {
    match result {
        Ok(PollRead::Readable) => Outcome::Readable,
        Ok(PollRead::TimedOut) => Outcome::TimedOut,
        Ok(PollRead::Interrupted) | Err(PollReadError::Failed(_)) => Outcome::Other,
        Err(PollReadError::Socket(flags)) => Outcome::Socket(*flags),
        Err(PollReadError::Unexpected { status, revents }) => Outcome::Unexpected {
            status: *status,
            revents: *revents,
        },
    }
}

/// Validates the fixture once and asserts it matches the oracle.
#[track_caller]
fn check(input: &[u8]) -> Outcome {
    let (status, revents) = decode(input);
    let wanted = expected(status, revents);
    let got = observe(&checked(status, revents));
    assert!(
        got == wanted,
        "poll_read::checked({status}, {revents:#x}) returned {got:?} where the oracle gives {wanted:?}"
    );
    got
}

/// Validates the fixture twice, checking each result against the oracle
/// and determinism, and returns it.
///
/// # Panics
///
/// Panics if the validator disagrees with the oracle or two runs differ.
#[track_caller]
pub(super) fn check_input(input: &[u8]) -> Outcome {
    crate::determinism::check_twice(input, check)
}
