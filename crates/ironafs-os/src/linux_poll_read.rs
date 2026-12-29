// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Site `linux-poll-read` (ADR 0005, row 30 and sheet 30): bounded
//! single-descriptor readability wait on Linux through `poll(2)`, glibc
//! and musl alike.
//!
//! Calls `poll(2)` once on one borrowed descriptor with `POLLIN` and a
//! whole-millisecond timeout in `1..=10`; zero and values above 10 are
//! refused before the call, and a negative timeout is never passed. The
//! socket stays non-blocking and no payload is consumed. `EINTR` is
//! returned as [`PollRead::Interrupted`] without retrying internally.
//! Every outcome is a hint only; the kernel may overrun the requested
//! timeout.

mod abi;

use core::ffi::c_int;
use std::os::fd::{AsRawFd, BorrowedFd};

use crate::poll_read::{PollFlags, PollRead, PollReadError, classify};
use abi::{POLLERR, POLLHUP, POLLIN, POLLNVAL, nfds_t, pollfd};

#[cfg(test)]
mod tests;

/// Smallest allowed timeout, in milliseconds (`arg(poll, 2, at_least(1))`).
const MIN_TIMEOUT_MS: c_int = 1;

/// Largest allowed timeout, in milliseconds (`arg(poll, 2, at_most(10))`).
const MAX_TIMEOUT_MS: c_int = 10;

// The layout `struct pollfd` has on every allowlisted 64-bit Linux target
// (glibc and musl alike; `check-abi` proves each field's offset and type).
const _: () = assert!(
    size_of::<pollfd>() == 8
        && align_of::<pollfd>() == 4
        && core::mem::offset_of!(pollfd, fd) == 0
        && core::mem::offset_of!(pollfd, events) == 4
        && core::mem::offset_of!(pollfd, revents) == 6
);

/// Waits until `socket` is readable or `timeout_ms` milliseconds (1 to 10)
/// elapse, without consuming any payload or changing the socket's mode.
///
/// Every outcome is a hint only; the kernel may overrun `timeout_ms`.
///
/// # Errors
///
/// Returns [`PollReadError::InvalidTimeout`] if `timeout_ms` is outside
/// `1..=10` (before calling `poll`), [`PollReadError::Socket`] if
/// `revents` carries `POLLERR`, `POLLHUP` or `POLLNVAL` without `POLLIN`,
/// [`PollReadError::Failed`] for any errno other than `EINTR`, and
/// [`PollReadError::Unexpected`] for an unexpected return status or
/// `revents` mask.
///
/// ```
/// use std::net::UdpSocket;
/// use std::os::fd::AsFd;
///
/// let socket = UdpSocket::bind("127.0.0.1:0")?;
/// let outcome = ironafs_os::poll_read(socket.as_fd(), 1)?;
/// assert_eq!(outcome, ironafs_os::PollRead::TimedOut);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub fn poll_read(socket: BorrowedFd<'_>, timeout_ms: u8) -> Result<PollRead, PollReadError> {
    poll_fd(socket.as_raw_fd(), timeout_ms)
}

/// One `poll(2)` call for `POLLIN` on `descriptor`, bounded to `1..=10` ms.
fn poll_fd(descriptor: c_int, timeout_ms: u8) -> Result<PollRead, PollReadError> {
    let mut entry = pollfd {
        fd: descriptor,
        events: POLLIN,
        revents: 0,
    };
    let pointer: *mut pollfd = &raw mut entry;
    let count: nfds_t = 1;
    let timeout: c_int = c_int::from(timeout_ms);
    #[expect(
        clippy::manual_range_contains,
        reason = "two comparisons on the binding passed: the bound form that holds at the site \
                  (ADR 0005, row 30)"
    )]
    if timeout < MIN_TIMEOUT_MS || timeout > MAX_TIMEOUT_MS {
        return Err(PollReadError::InvalidTimeout(timeout_ms));
    }
    #[expect(unsafe_code, reason = "linux-poll-read")]
    // SAFETY: `poll(2)` reads `nfds` (`1`) `struct pollfd` at `fds` and
    // writes only its `revents` field, reading and writing nothing else of
    // ours. `pointer` points to `entry`, a wrapper-owned local `pollfd`,
    // valid and unaliased for the whole call; nothing keeps the pointer
    // afterwards. `count` is `1`, matching the single entry, `events` is
    // `POLLIN`, `revents` starts at `0`, and `timeout` is checked to lie
    // in `1..=10` ms above (never negative). `fd` is an integer descriptor
    // (`poll_read` supplies an open `BorrowedFd`; an invalid or closed
    // descriptor is answered with `POLLNVAL` or ignored if negative, never
    // undefined behaviour). The call shares no state with other threads.
    // The declaration and constants are in `abi` and proved by `check-abi`.
    let status = unsafe { abi::poll(pointer, count, timeout) };
    // At once, with no call in between, on the thread that made it.
    let error = (status < 0).then(abi::last_error);
    let revents = entry.revents;
    let flags = PollFlags {
        err: (revents & POLLERR) != 0,
        hup: (revents & POLLHUP) != 0,
        nval: (revents & POLLNVAL) != 0,
    };
    classify(status, revents, (revents & POLLIN) != 0, flags, error)
}
