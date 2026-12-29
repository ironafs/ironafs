// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The Miri stand-in for `poll` (ADR 0005, point 6.5), built only under
//! Miri, which cannot call the C library. It counts every call on entry,
//! checks `nfds == 1`, `events == POLLIN`, `revents == 0` and
//! `timeout == 1`, records the observed descriptor, and on a planned
//! result writes just the `revents` field through the original pointer,
//! keeping `fd` and `events` untouched. A test can [`plan`] the next
//! call's answer, and inspect [`calls`], [`errno_calls`] and [`last_fd`]
//! on this thread.
//!
//! A call of a shape a stand-in does not model is refused with -1 and
//! `EINVAL`, so no earlier errno is reported for it.

use core::ffi::{c_int, c_short};
use std::cell::Cell;
use std::io;

use super::{POLLIN, nfds_t, pollfd};
use crate::stand_in_errno::{failed, refused, set_errno};

thread_local! {
    static PLAN: Cell<Plan> = const { Cell::new(Plan::TimedOut) };
    static CALLS: Cell<usize> = const { Cell::new(0) };
    static ERRNO_CALLS: Cell<usize> = const { Cell::new(0) };
    static LAST_FD: Cell<Option<c_int>> = const { Cell::new(None) };
}

/// `EINTR`.
pub(in crate::linux_poll_read) const EINTR: c_int = 4;

/// The next call's answer.
#[derive(Clone, Copy, Debug)]
pub(in crate::linux_poll_read) enum Plan {
    /// Return 0 with `revents = 0`.
    TimedOut,
    /// Return 1 with `revents = POLLIN`.
    Readable,
    /// Return -1 with `EINTR`, once.
    Interrupt,
    /// Return -1 with this errno, once.
    Fail(c_int),
    /// Return `status` after writing `revents`, once.
    Return(c_int, c_short),
    /// Set `errno` first, then return `status` after writing `revents`,
    /// once (for testing stale errno on non-`-1` returns).
    StaleErrnoReturn(c_int, c_short, c_int),
}

/// Plans the next call's answer on this thread.
pub(in crate::linux_poll_read) fn plan(next: Plan) {
    PLAN.with(|plan| plan.set(next));
}

/// The `poll` calls made on this thread (counted on entry).
pub(in crate::linux_poll_read) fn calls() -> usize {
    CALLS.with(Cell::get)
}

/// The `last_error` invocations made on this thread.
pub(in crate::linux_poll_read) fn errno_calls() -> usize {
    ERRNO_CALLS.with(Cell::get)
}

/// The last descriptor observed by `poll` on this thread.
pub(in crate::linux_poll_read) fn last_fd() -> Option<c_int> {
    LAST_FD.with(Cell::get)
}

/// Returns this thread's planned errno and counts the accessor call.
pub(in crate::linux_poll_read) fn last_error() -> io::Error {
    ERRNO_CALLS.with(|calls| calls.set(calls.get() + 1));
    crate::stand_in_errno::last_error()
}

/// Models one single-descriptor `poll` call on `fds`.
///
/// # Safety
///
/// As the foreign function's: `fds` is valid for reading one `struct
/// pollfd` and writing its `revents` field.
#[expect(unsafe_code, reason = "linux-poll-read: Miri stand-in")]
pub(in crate::linux_poll_read) unsafe fn poll(
    fds: *mut pollfd,
    nfds: nfds_t,
    timeout: c_int,
) -> c_int {
    CALLS.with(|calls| calls.set(calls.get() + 1));
    if fds.is_null() || nfds != 1 || timeout != 1 {
        return refused();
    }
    #[expect(unsafe_code, reason = "linux-poll-read: Miri stand-in")]
    // SAFETY: the caller promises `fds` is valid for reading one aligned
    // `struct pollfd`; Miri checks it.
    let entry = unsafe { core::ptr::read(fds) };
    LAST_FD.with(|slot| slot.set(Some(entry.fd)));
    if entry.events != POLLIN || entry.revents != 0 {
        return refused();
    }
    let plan = PLAN.with(|cell| cell.replace(Plan::TimedOut));
    let (status, revents) = match plan {
        Plan::TimedOut => (0, 0),
        Plan::Readable => (1, POLLIN),
        Plan::Interrupt => return failed(EINTR),
        Plan::Fail(errno) => return failed(errno),
        Plan::Return(status, revents) => (status, revents),
        Plan::StaleErrnoReturn(status, revents, errno) => {
            set_errno(errno);
            (status, revents)
        }
    };
    let revents_ptr: *mut c_short = fds
        .wrapping_byte_add(core::mem::offset_of!(pollfd, revents))
        .cast();
    #[expect(unsafe_code, reason = "linux-poll-read: Miri stand-in")]
    // SAFETY: the caller promises `fds` is valid for writing the `revents`
    // field of one aligned `struct pollfd`; Miri checks it, leaving `fd`
    // and `events` untouched.
    let () = unsafe { core::ptr::write(revents_ptr, revents) };
    status
}
