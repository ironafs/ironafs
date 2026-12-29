// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests of `linux-poll-read` (ADR 0005, sheet 30) that only the Miri
//! stand-in can run, since it answers as planned: readable, mixed
//! `POLLIN` with error flags, timeout, `EINTR` without retry, error flags
//! (including closed-descriptor `POLLNVAL`) without `POLLIN`, errno
//! failure, impossible `(status, revents)` pairs (`-2` with stale `EINTR`,
//! `0` with `POLLIN`, unknown-only mask), and zero attempts on an invalid
//! timeout.

use std::os::fd::AsFd;
use std::os::unix::net::UnixStream;

use super::super::abi::stand_in::{Plan, calls, plan};
use super::super::abi::{POLLERR, POLLHUP, POLLIN, POLLNVAL};
use super::super::poll_read;
use crate::poll_read::{PollFlags, PollRead, PollReadError};

/// `EINTR` on Linux.
const EINTR: i32 = 4;

/// A `revents` flag outside `{POLLIN, POLLERR, POLLHUP, POLLNVAL}` (`POLLOUT`).
const UNKNOWN_MASK: i16 = 0x0004;

#[test]
fn invalid_timeout_makes_no_poll_call() {
    let (socket, _peer) = UnixStream::pair().unwrap();
    let before = calls();
    assert!(matches!(
        poll_read(socket.as_fd(), 0),
        Err(PollReadError::InvalidTimeout(0))
    ));
    assert!(matches!(
        poll_read(socket.as_fd(), 11),
        Err(PollReadError::InvalidTimeout(11))
    ));
    assert_eq!(calls(), before);
}

#[test]
fn readable_and_mixed_pollin_return_readable() {
    let (socket, _peer) = UnixStream::pair().unwrap();
    plan(Plan::Readable);
    assert_eq!(poll_read(socket.as_fd(), 1).unwrap(), PollRead::Readable);

    plan(Plan::Return(1, POLLIN | POLLERR | POLLHUP));
    assert_eq!(poll_read(socket.as_fd(), 1).unwrap(), PollRead::Readable);
}

#[test]
fn interrupted_returns_without_retrying() {
    let (socket, _peer) = UnixStream::pair().unwrap();
    let before = calls();
    plan(Plan::Interrupt);
    assert_eq!(poll_read(socket.as_fd(), 1).unwrap(), PollRead::Interrupted);
    assert_eq!(calls() - before, 1);
}

#[test]
fn error_flags_without_pollin_return_socket_error() {
    let (socket, _peer) = UnixStream::pair().unwrap();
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
            poll_read(socket.as_fd(), 1),
            Err(PollReadError::Socket(got)) if got == expected
        ));
    }
}

#[test]
fn failed_and_unexpected_results_surface_with_details() {
    let (socket, _peer) = UnixStream::pair().unwrap();
    plan(Plan::Fail(12));
    assert!(matches!(
        poll_read(socket.as_fd(), 1),
        Err(PollReadError::Failed(error)) if error.raw_os_error() == Some(12)
    ));
    // `-2` must not read stale `EINTR` from an earlier failure.
    plan(Plan::StaleErrnoReturn(-2, 0, EINTR));
    assert!(matches!(
        poll_read(socket.as_fd(), 1),
        Err(PollReadError::Unexpected {
            status: -2,
            revents: 0
        })
    ));
    // `0` with nonzero `revents` is outside the one-descriptor contract.
    plan(Plan::Return(0, POLLIN));
    assert!(matches!(
        poll_read(socket.as_fd(), 1),
        Err(PollReadError::Unexpected {
            status: 0,
            revents
        }) if revents == POLLIN
    ));
    plan(Plan::Return(1, 0));
    assert!(matches!(
        poll_read(socket.as_fd(), 1),
        Err(PollReadError::Unexpected {
            status: 1,
            revents: 0
        })
    ));
    plan(Plan::Return(1, UNKNOWN_MASK));
    assert!(matches!(
        poll_read(socket.as_fd(), 1),
        Err(PollReadError::Unexpected {
            status: 1,
            revents: UNKNOWN_MASK
        })
    ));
    plan(Plan::Return(2, POLLIN));
    assert!(matches!(
        poll_read(socket.as_fd(), 1),
        Err(PollReadError::Unexpected {
            status: 2,
            revents
        }) if revents == POLLIN
    ));
}
