// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests of `poll_read` (ADR 0005, sheet 30): every classification branch
//! and error formatting from one mask representation, running on every
//! target without a socket.

use std::error::Error;
use std::io;

use super::{EventBits, PollFlags, PollRead, PollReadError, classify};

const BITS: EventBits = EventBits {
    readable: 0x0001,
    err: 0x0008,
    hup: 0x0010,
    nval: 0x0020,
};

const UNKNOWN_FLAG: i16 = 0x0004;

#[test]
fn readable_wins_even_when_error_flags_are_also_set() {
    assert_eq!(
        classify(1, BITS.readable, BITS, None).unwrap(),
        PollRead::Readable
    );
    let mixed = BITS.readable | BITS.err | BITS.hup | BITS.nval;
    assert_eq!(classify(1, mixed, BITS, None).unwrap(), PollRead::Readable);
}

#[test]
fn zero_status_with_zero_revents_is_timed_out() {
    assert_eq!(classify(0, 0, BITS, None).unwrap(), PollRead::TimedOut);
}

#[test]
fn zero_status_with_nonzero_revents_is_unexpected() {
    assert!(matches!(
        classify(0, BITS.readable, BITS, None),
        Err(PollReadError::Unexpected {
            status: 0,
            revents
        }) if revents == BITS.readable
    ));
}

#[test]
fn minus_one_interrupted_is_returned_not_failed() {
    let eintr = io::Error::from(io::ErrorKind::Interrupted);
    assert_eq!(
        classify(-1, 0, BITS, Some(eintr)).unwrap(),
        PollRead::Interrupted
    );
}

#[test]
fn minus_two_is_unexpected_even_with_stale_interrupted() {
    let eintr = io::Error::from(io::ErrorKind::Interrupted);
    assert!(matches!(
        classify(-2, 0, BITS, Some(eintr)),
        Err(PollReadError::Unexpected {
            status: -2,
            revents: 0
        })
    ));
}

#[test]
fn other_errno_is_failed_with_source() {
    let error = io::Error::from(io::ErrorKind::InvalidInput);
    let result = classify(-1, 0, BITS, Some(error)).unwrap_err();
    assert!(matches!(
        result,
        PollReadError::Failed(ref inner) if inner.kind() == io::ErrorKind::InvalidInput
    ));
    assert!(result.source().is_some());
    assert!(result.to_string().contains("poll failed"));
}

#[test]
fn minus_one_without_error_still_fails() {
    let result = classify(-1, 0, BITS, None).unwrap_err();
    assert!(matches!(result, PollReadError::Failed(_)));
}

#[test]
fn socket_error_flags_without_pollin_return_socket_error() {
    for (mask, expected) in [
        (
            BITS.err,
            PollFlags {
                err: true,
                hup: false,
                nval: false,
            },
        ),
        (
            BITS.hup,
            PollFlags {
                err: false,
                hup: true,
                nval: false,
            },
        ),
        (
            BITS.nval,
            PollFlags {
                err: false,
                hup: false,
                nval: true,
            },
        ),
        (
            BITS.err | BITS.hup,
            PollFlags {
                err: true,
                hup: true,
                nval: false,
            },
        ),
    ] {
        let err = classify(1, mask, BITS, None).unwrap_err();
        assert!(matches!(err, PollReadError::Socket(got) if got == expected));
        assert!(err.source().is_none());
        assert!(err.to_string().contains("without POLLIN"));
    }
}

#[test]
fn unexpected_status_or_revents_returns_unexpected() {
    assert!(matches!(
        classify(1, 0, BITS, None),
        Err(PollReadError::Unexpected {
            status: 1,
            revents: 0
        })
    ));
    assert!(matches!(
        classify(1, UNKNOWN_FLAG, BITS, None),
        Err(PollReadError::Unexpected {
            status: 1,
            revents
        }) if revents == UNKNOWN_FLAG
    ));
    assert!(matches!(
        classify(2, BITS.readable, BITS, None),
        Err(PollReadError::Unexpected {
            status: 2,
            revents
        }) if revents == BITS.readable
    ));
    let invalid = PollReadError::InvalidTimeout(0);
    assert!(invalid.source().is_none());
    assert!(invalid.to_string().contains("0 ms"));
    let unexpected = PollReadError::Unexpected {
        status: 2,
        revents: 0,
    };
    assert!(unexpected.source().is_none());
    assert!(unexpected.to_string().contains("unexpected status 2"));
}
