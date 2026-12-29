// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Per-input checks of the `poll(2)` result validator, shared with the
//! fuzz target `ironafs-os_poll_read` (ADR 0017, `fixed_width 6`).

use crate::poll_read::{PollFlags, PollRead, PollReadError, checked};

/// The fixture's width (ADR 0017, `fixed_width 6`): little-endian
/// `status: i32` (bytes 0..4), then little-endian `revents: i16`
/// (bytes 4..6).
pub(super) const WIDTH: usize = 6;

/// Bit 0 (`POLLIN`) and bits 3..=5 (`POLLERR | POLLHUP | POLLNVAL` =
/// `0x0038`) on Linux `<poll.h>`.
const MASK_IN: i16 = 0x0001;
const MASK_ERRORS: i16 = 0x0038;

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
    /// which always fails the outcome predicates below.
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

/// Re-encodes returned `PollFlags` into its 3-bit `<poll.h>` intersection
/// mask (`0x0038`) for inverse comparison against `revents & 0x0038`.
fn flag_bits(flags: PollFlags) -> i16 {
    (i16::from(flags.err) << 3) | (i16::from(flags.hup) << 4) | (i16::from(flags.nval) << 5)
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

/// Validates the fixture once and asserts biconditional outcome predicates:
/// - `TimedOut` iff `(status, revents) == (0, 0)`;
/// - `Readable` iff `status == 1 && (revents & 0x0001) != 0`;
/// - `Socket(flags)` iff `status == 1 && (revents & 0x0001) == 0 &&
///   (revents & 0x0038) != 0`, with `flag_bits(flags) == revents & 0x0038`;
/// - `Unexpected` iff none of the above, echoing `(status, revents)`.
#[track_caller]
fn check(input: &[u8]) -> Outcome {
    let (status, revents) = decode(input);
    let got = observe(&checked(status, revents));

    let is_timeout = status == 0 && revents == 0;
    let is_readable = status == 1 && (revents & MASK_IN) != 0;
    let error_intersection = revents & MASK_ERRORS;
    let is_socket = status == 1 && (revents & MASK_IN) == 0 && error_intersection != 0;

    assert_eq!(
        got == Outcome::TimedOut,
        is_timeout,
        "timeout predicate disagreed for ({status}, {revents:#x}): got {got:?}"
    );
    assert_eq!(
        got == Outcome::Readable,
        is_readable,
        "readable predicate disagreed for ({status}, {revents:#x}): got {got:?}"
    );
    assert_eq!(
        matches!(got, Outcome::Socket(_)),
        is_socket,
        "socket-error predicate disagreed for ({status}, {revents:#x}): got {got:?}"
    );
    match got {
        Outcome::Socket(flags) => {
            assert_eq!(
                flag_bits(flags),
                error_intersection,
                "socket flags {flags:?} did not match error intersection {error_intersection:#x}"
            );
        }
        Outcome::Unexpected {
            status: echoed_status,
            revents: echoed_revents,
        } => {
            assert!(
                !is_timeout && !is_readable && !is_socket,
                "unexpected returned when another predicate held for ({status}, {revents:#x})"
            );
            assert_eq!(
                (echoed_status, echoed_revents),
                (status, revents),
                "unexpected did not echo input fields"
            );
        }
        Outcome::TimedOut | Outcome::Readable => {}
        Outcome::Other => {
            assert_eq!(
                got,
                Outcome::Unexpected { status, revents },
                "poll_read::checked returned a wrapper-only outcome"
            );
        }
    }
    got
}

/// Validates the fixture twice, checking each result against the outcome
/// predicates and determinism, and returns it.
///
/// # Panics
///
/// Panics if the validator violates an outcome predicate or two runs
/// differ.
#[track_caller]
pub(super) fn check_input(input: &[u8]) -> Outcome {
    crate::determinism::check_twice(input, check)
}
