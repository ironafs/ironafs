// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests of `linux-poll-read` (ADR 0005, sheet 30) that only the Miri
//! stand-in can run, since it answers as planned: readable, mixed
//! `POLLIN` with error flags, timeout, `EINTR` without retry, error flags
//! without `POLLIN`, errno failure, unexpected returns and no syscall on
//! an invalid timeout.

use std::os::fd::AsFd;
use std::os::unix::net::UnixStream;

use super::super::abi::stand_in::{Plan, calls, plan};
use super::super::abi::{POLLERR, POLLHUP, POLLIN, POLLNVAL};
use super::super::poll_read;
use crate::poll_read::{PollFlags, PollRead, PollReadError};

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
    plan(Plan::Return(1, POLLERR));
    assert!(matches!(
        poll_read(socket.as_fd(), 1),
        Err(PollReadError::Socket(PollFlags {
            err: true,
            hup: false,
            nval: false
        }))
    ));
    plan(Plan::Return(1, POLLHUP));
    assert!(matches!(
        poll_read(socket.as_fd(), 1),
        Err(PollReadError::Socket(PollFlags {
            err: false,
            hup: true,
            nval: false
        }))
    ));
    plan(Plan::Return(1, POLLNVAL));
    assert!(matches!(
        poll_read(socket.as_fd(), 1),
        Err(PollReadError::Socket(PollFlags {
            err: false,
            hup: false,
            nval: true
        }))
    ));
}

#[test]
fn failed_and_unexpected_results_surface_with_details() {
    let (socket, _peer) = UnixStream::pair().unwrap();
    plan(Plan::Fail(12));
    assert!(matches!(
        poll_read(socket.as_fd(), 1),
        Err(PollReadError::Failed(error)) if error.raw_os_error() == Some(12)
    ));
    plan(Plan::Return(1, 0));
    assert!(matches!(
        poll_read(socket.as_fd(), 1),
        Err(PollReadError::Unexpected {
            status: 1,
            revents: 0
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
