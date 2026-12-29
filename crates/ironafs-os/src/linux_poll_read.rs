// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Site `linux-poll-read` (ADR 0005, row 30 and sheet 30): bounded
//! single-descriptor readability wait on Linux through `poll(2)`, glibc
//! and musl alike.
//!
//! Calls `poll(2)` once on one borrowed descriptor with `POLLIN` and a
//! fixed timeout of 1 ms. The wrapper leaves the borrowed descriptor's
//! mode unchanged and consumes no payload. The direct IPv4 caller supplies
//! its owned nonblocking UDP socket. On `-1`, errno is read immediately on
//! the calling thread: `EINTR` returns [`PollRead::Interrupted`] without
//! retrying internally, and any other errno returns
//! [`PollReadError::Failed`]. Every non-`-1` `(status, revents)` pair is
//! passed to safe [`crate::poll_read::checked`]. Every result is a hint
//! only. A rejected datagram can produce readiness without a successful
//! receive. Non-renewal under rejected ingress was observed in the Linux
//! Arm64 test; see ADR 0005, sheet 30, for x86-64. Kernel rounding and
//! scheduling can delay the return.

mod abi;

use core::ffi::c_int;
use std::os::fd::{AsRawFd, BorrowedFd};

use crate::poll_read::{PollRead, PollReadError, checked, classify_error};
use abi::{POLLERR, POLLHUP, POLLIN, POLLNVAL, nfds_t, pollfd};

#[cfg(test)]
mod tests;

// The layout `struct pollfd` has on every allowlisted 64-bit Linux target
// (glibc and musl alike; `check-abi` proves each field's offset and type),
// and agreement between the proved ABI flags and `poll_read::checked`'s
// bitmasks.
const _: () = assert!(
    size_of::<pollfd>() == 8
        && align_of::<pollfd>() == 4
        && core::mem::offset_of!(pollfd, fd) == 0
        && core::mem::offset_of!(pollfd, events) == 4
        && core::mem::offset_of!(pollfd, revents) == 6
        && POLLIN == crate::poll_read::POLLIN
        && POLLERR == crate::poll_read::POLLERR
        && POLLHUP == crate::poll_read::POLLHUP
        && POLLNVAL == crate::poll_read::POLLNVAL
);

/// Waits until `socket` is readable or 1 ms elapses.
///
/// Returns [`PollRead::Readable`] for status `1` when `revents` carries
/// `POLLIN` (whatever else is set), [`PollRead::TimedOut`] for status `0`
/// with zero `revents`, and [`PollRead::Interrupted`] for `-1` with
/// `EINTR` (without retrying internally).
///
/// The wrapper leaves the borrowed descriptor's mode unchanged and
/// consumes no payload. Every result is a hint only; kernel rounding and
/// scheduling can delay the return.
///
/// # Errors
///
/// Returns [`PollReadError::Socket`] for status `1` when `revents`
/// carries `POLLERR`, `POLLHUP` or `POLLNVAL` without `POLLIN`,
/// [`PollReadError::Failed`] for `-1` with any errno other than `EINTR`,
/// and [`PollReadError::Unexpected`] for any other `(status, revents)`
/// pair.
///
/// ```
/// use std::net::UdpSocket;
/// use std::os::fd::AsFd;
///
/// let socket = UdpSocket::bind("127.0.0.1:0")?;
/// let outcome = ironafs_os::poll_read(socket.as_fd())?;
/// assert_eq!(outcome, ironafs_os::PollRead::TimedOut);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub fn poll_read(socket: BorrowedFd<'_>) -> Result<PollRead, PollReadError> {
    poll_fd(socket)
}

/// One `poll(2)` call for `POLLIN` on `socket`, with a fixed 1 ms timeout.
fn poll_fd(socket: BorrowedFd<'_>) -> Result<PollRead, PollReadError> {
    let descriptor: c_int = socket.as_raw_fd();
    let mut entry = pollfd {
        fd: descriptor,
        events: POLLIN,
        revents: 0,
    };
    let pointer: *mut pollfd = &raw mut entry;
    let count: nfds_t = 1;
    let timeout: c_int = 1;
    #[expect(unsafe_code, reason = "linux-poll-read")]
    // SAFETY: `poll(2)` reads `nfds` (`1`) `struct pollfd` at `fds` and
    // writes only its `revents` field, reading and writing nothing else of
    // ours. Only the wrapper's local `pollfd` is passed as Rust memory;
    // `pointer` points to `entry`, valid and unaliased for the whole call,
    // and nothing keeps the pointer afterwards. `count` is `1`, `events`
    // is `POLLIN`, `revents` starts at `0`, and `timeout` is `1` ms (never
    // negative). The descriptor is borrowed for the whole call, and errno
    // is read on the calling thread only when `status == -1`. The
    // declaration and constants are in `abi` and require point 5.6's
    // native check on each allowlisted Linux target.
    let status = unsafe { abi::poll(pointer, count, timeout) };
    if status == -1 {
        // At once, with no call in between, on the calling thread, for -1 only.
        return classify_error(abi::last_error());
    }
    checked(status, entry.revents)
}
