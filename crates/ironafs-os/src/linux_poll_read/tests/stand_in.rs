// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests of `linux-poll-read` (ADR 0005, sheet 30) that only the Miri
//! stand-in can run, since it answers as planned: exact borrowed
//! descriptor and fixed 1 ms timeout, readable, mixed `POLLIN` with error
//! flags, timeout, `EINTR` without retry, error flags (including injected
//! `POLLNVAL` on a live borrow) without `POLLIN`, errno failure with one
//! errno accessor call, and impossible `(status, revents)` pairs (`-2`
//! with stale `EINTR` and zero errno accessor calls, `0` with `POLLIN`,
//! unknown-only mask).

use std::os::fd::{AsFd, AsRawFd};
use std::os::unix::net::UnixStream;

use super::super::abi::stand_in::{Plan, calls, errno_calls, last_fd, plan};
use super::super::abi::{POLLERR, POLLHUP, POLLIN, POLLNVAL};
use super::super::poll_read;
use crate::poll_read::{PollFlags, PollRead, PollReadError};

/// `EINTR` on Linux.
const EINTR: i32 = 4;

/// A `revents` flag outside `{POLLIN, POLLERR, POLLHUP, POLLNVAL}` (`POLLOUT`).
const UNKNOWN_MASK: i16 = 0x0004;

#[test]
fn wrapper_passes_exact_borrowed_descriptor_and_one_ms_timeout() {
    let (first, second) = UnixStream::pair().unwrap();
    assert_ne!(first.as_raw_fd(), second.as_raw_fd());

    let before_calls = calls();
    let before_errno = errno_calls();
    plan(Plan::TimedOut);
    assert_eq!(poll_read(first.as_fd()).unwrap(), PollRead::TimedOut);
    assert_eq!(calls() - before_calls, 1);
    assert_eq!(errno_calls() - before_errno, 0);
    assert_eq!(last_fd(), Some(first.as_raw_fd()));

    plan(Plan::TimedOut);
    assert_eq!(poll_read(second.as_fd()).unwrap(), PollRead::TimedOut);
    assert_eq!(calls() - before_calls, 2);
    assert_eq!(errno_calls() - before_errno, 0);
    assert_eq!(last_fd(), Some(second.as_raw_fd()));
}

#[test]
fn readable_and_mixed_pollin_return_readable() {
    let (socket, _peer) = UnixStream::pair().unwrap();
    let before_errno = errno_calls();
    plan(Plan::Readable);
    assert_eq!(poll_read(socket.as_fd()).unwrap(), PollRead::Readable);
    assert_eq!(last_fd(), Some(socket.as_raw_fd()));

    plan(Plan::Return(1, POLLIN | POLLERR | POLLHUP));
    assert_eq!(poll_read(socket.as_fd()).unwrap(), PollRead::Readable);
    assert_eq!(errno_calls() - before_errno, 0);
}

#[test]
fn interrupted_returns_without_retrying() {
    let (socket, _peer) = UnixStream::pair().unwrap();
    let before_calls = calls();
    let before_errno = errno_calls();
    plan(Plan::Interrupt);
    assert_eq!(poll_read(socket.as_fd()).unwrap(), PollRead::Interrupted);
    assert_eq!(calls() - before_calls, 1);
    assert_eq!(errno_calls() - before_errno, 1);
}

#[test]
fn error_flags_without_pollin_return_socket_error() {
    let (socket, _peer) = UnixStream::pair().unwrap();
    let before_errno = errno_calls();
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
    ] {
        plan(Plan::Return(1, mask));
        assert!(matches!(
            poll_read(socket.as_fd()),
            Err(PollReadError::Socket(got)) if got == expected
        ));
    }
    assert_eq!(errno_calls() - before_errno, 0);
}

#[test]
fn failed_and_unexpected_results_surface_with_details() {
    let (socket, _peer) = UnixStream::pair().unwrap();
    let before_errno = errno_calls();
    plan(Plan::Fail(12));
    assert!(matches!(
        poll_read(socket.as_fd()),
        Err(PollReadError::Failed(error)) if error.raw_os_error() == Some(12)
    ));
    assert_eq!(errno_calls() - before_errno, 1);

    // `-2` must not read stale `EINTR` from an earlier failure: zero errno
    // accessor calls.
    let before_stale = errno_calls();
    plan(Plan::StaleErrnoReturn(-2, 0, EINTR));
    assert!(matches!(
        poll_read(socket.as_fd()),
        Err(PollReadError::Unexpected {
            status: -2,
            revents: 0
        })
    ));
    assert_eq!(errno_calls() - before_stale, 0);

    // `0` with nonzero `revents` is outside the one-descriptor contract.
    plan(Plan::Return(0, POLLIN));
    assert!(matches!(
        poll_read(socket.as_fd()),
        Err(PollReadError::Unexpected {
            status: 0,
            revents
        }) if revents == POLLIN
    ));
    plan(Plan::Return(1, 0));
    assert!(matches!(
        poll_read(socket.as_fd()),
        Err(PollReadError::Unexpected {
            status: 1,
            revents: 0
        })
    ));
    plan(Plan::Return(1, UNKNOWN_MASK));
    assert!(matches!(
        poll_read(socket.as_fd()),
        Err(PollReadError::Unexpected {
            status: 1,
            revents: UNKNOWN_MASK
        })
    ));
    plan(Plan::Return(2, POLLIN));
    assert!(matches!(
        poll_read(socket.as_fd()),
        Err(PollReadError::Unexpected {
            status: 2,
            revents
        }) if revents == POLLIN
    ));
    assert_eq!(errno_calls() - before_stale, 0);
}
