// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests of `poll_read` (ADR 0005, sheet 30; ADR 0017): every
//! classification branch, error formatting, wrapper errno classification
//! and seed replay, running on every target without a socket.

use std::error::Error;
use std::io;

use super::{
    POLLERR, POLLHUP, POLLIN, POLLNVAL, PollFlags, PollRead, PollReadError, checked, classify_error,
};

#[cfg(not(miri))]
mod invariants;
// The replay reads files from the checkout. The tests below run under Miri
// isolation with in-memory inputs.
#[cfg(not(miri))]
mod seed_replay;

const UNKNOWN_FLAG: i16 = 0x0004;

#[test]
fn readable_wins_even_when_error_flags_are_also_set() {
    assert_eq!(checked(1, POLLIN).unwrap(), PollRead::Readable);
    let mixed = POLLIN | POLLERR | POLLHUP | POLLNVAL;
    assert_eq!(checked(1, mixed).unwrap(), PollRead::Readable);
}

#[test]
fn zero_status_with_zero_revents_is_timed_out() {
    assert_eq!(checked(0, 0).unwrap(), PollRead::TimedOut);
}

#[test]
fn zero_status_with_nonzero_revents_is_unexpected() {
    assert!(matches!(
        checked(0, POLLIN),
        Err(PollReadError::Unexpected {
            status: 0,
            revents
        }) if revents == POLLIN
    ));
}

#[test]
fn interrupted_errno_is_returned_not_failed() {
    let eintr = io::Error::from(io::ErrorKind::Interrupted);
    assert_eq!(classify_error(eintr).unwrap(), PollRead::Interrupted);
}

#[test]
fn other_errno_is_failed_with_source() {
    let error = io::Error::from(io::ErrorKind::InvalidInput);
    let result = classify_error(error).unwrap_err();
    assert!(matches!(
        result,
        PollReadError::Failed(ref inner) if inner.kind() == io::ErrorKind::InvalidInput
    ));
    assert!(result.source().is_some());
    assert!(result.to_string().contains("poll failed"));
}

#[test]
fn negative_statuses_passed_to_checked_are_unexpected() {
    for status in [-1, -2, i32::MIN] {
        assert!(matches!(
            checked(status, 0),
            Err(PollReadError::Unexpected {
                status: got,
                revents: 0
            }) if got == status
        ));
    }
}

#[test]
fn socket_error_flags_without_pollin_return_socket_error() {
    for (mask, expected) in [
        (
            POLLERR,
            PollFlags {
                err: true,
                hup: false,
                nval: false,
            },
        ),
        (
            POLLHUP,
            PollFlags {
                err: false,
                hup: true,
                nval: false,
            },
        ),
        (
            POLLNVAL,
            PollFlags {
                err: false,
                hup: false,
                nval: true,
            },
        ),
        (
            POLLERR | POLLHUP,
            PollFlags {
                err: true,
                hup: true,
                nval: false,
            },
        ),
    ] {
        let err = checked(1, mask).unwrap_err();
        assert!(matches!(err, PollReadError::Socket(got) if got == expected));
        assert!(err.source().is_none());
        assert!(err.to_string().contains("without POLLIN"));
    }
}

#[test]
fn unexpected_status_or_revents_returns_unexpected() {
    assert!(matches!(
        checked(1, 0),
        Err(PollReadError::Unexpected {
            status: 1,
            revents: 0
        })
    ));
    assert!(matches!(
        checked(1, UNKNOWN_FLAG),
        Err(PollReadError::Unexpected {
            status: 1,
            revents
        }) if revents == UNKNOWN_FLAG
    ));
    assert!(matches!(
        checked(2, POLLIN),
        Err(PollReadError::Unexpected {
            status: 2,
            revents
        }) if revents == POLLIN
    ));
    let unexpected = PollReadError::Unexpected {
        status: 2,
        revents: 0,
    };
    assert!(unexpected.source().is_none());
    assert!(unexpected.to_string().contains("unexpected status 2"));
}
