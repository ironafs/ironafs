// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests of `poll_read` (ADR 0005, sheet 30): every classification branch
//! and error formatting, running on every target without a socket.

use std::error::Error;
use std::io;

use super::{PollFlags, PollRead, PollReadError, classify};

const CLEAR: PollFlags = PollFlags {
    err: false,
    hup: false,
    nval: false,
};

#[test]
fn readable_wins_even_when_error_flags_are_also_set() {
    assert_eq!(
        classify(1, 0x01, true, CLEAR, None).unwrap(),
        PollRead::Readable
    );
    let mixed = PollFlags {
        err: true,
        hup: true,
        nval: true,
    };
    assert_eq!(
        classify(1, 0x39, true, mixed, None).unwrap(),
        PollRead::Readable
    );
}

#[test]
fn zero_status_is_timed_out() {
    assert_eq!(
        classify(0, 0, false, CLEAR, None).unwrap(),
        PollRead::TimedOut
    );
}

#[test]
fn interrupted_error_is_returned_not_failed() {
    let eintr = io::Error::from(io::ErrorKind::Interrupted);
    assert_eq!(
        classify(-1, 0, false, CLEAR, Some(eintr)).unwrap(),
        PollRead::Interrupted
    );
}

#[test]
fn other_errno_is_failed_with_source() {
    let error = io::Error::from(io::ErrorKind::InvalidInput);
    let result = classify(-1, 0, false, CLEAR, Some(error)).unwrap_err();
    assert!(matches!(
        result,
        PollReadError::Failed(ref inner) if inner.kind() == io::ErrorKind::InvalidInput
    ));
    assert!(result.source().is_some());
    assert!(result.to_string().contains("poll failed"));
}

#[test]
fn negative_status_without_error_still_fails() {
    let result = classify(-1, 0, false, CLEAR, None).unwrap_err();
    assert!(matches!(result, PollReadError::Failed(_)));
}

#[test]
fn socket_error_flags_without_pollin_return_socket_error() {
    for flags in [
        PollFlags {
            err: true,
            hup: false,
            nval: false,
        },
        PollFlags {
            err: false,
            hup: true,
            nval: false,
        },
        PollFlags {
            err: false,
            hup: false,
            nval: true,
        },
        PollFlags {
            err: true,
            hup: true,
            nval: false,
        },
    ] {
        let err = classify(1, 0x08, false, flags, None).unwrap_err();
        assert!(matches!(err, PollReadError::Socket(got) if got == flags));
        assert!(err.source().is_none());
        assert!(err.to_string().contains("without POLLIN"));
    }
}

#[test]
fn unexpected_status_or_revents_returns_unexpected() {
    assert!(matches!(
        classify(1, 0, false, CLEAR, None),
        Err(PollReadError::Unexpected {
            status: 1,
            revents: 0
        })
    ));
    assert!(matches!(
        classify(2, 1, true, CLEAR, None),
        Err(PollReadError::Unexpected {
            status: 2,
            revents: 1
        })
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
