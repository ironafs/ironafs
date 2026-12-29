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
use crate::linux_poll_stand_in::{PollStandIn, Reply};
use crate::stand_in_errno::{EINTR, refused};

thread_local! {
    static POLL: PollStandIn<1> = const { PollStandIn::new() };
    static LAST_FD: Cell<Option<c_int>> = const { Cell::new(None) };
}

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
    let reply = match next {
        Plan::TimedOut => Reply::Return(0, [0]),
        Plan::Readable => Reply::Return(1, [POLLIN]),
        Plan::Interrupt => Reply::Fail(EINTR),
        Plan::Fail(errno) => Reply::Fail(errno),
        Plan::Return(status, revents) => Reply::Return(status, [revents]),
        Plan::StaleErrnoReturn(status, revents, errno) => {
            Reply::StaleErrnoReturn(status, [revents], errno)
        }
    };
    POLL.with(|poll| poll.plan(reply));
}

/// The `poll` calls made on this thread (counted on entry).
pub(in crate::linux_poll_read) fn calls() -> usize {
    POLL.with(PollStandIn::calls)
}

/// The `last_error` invocations made on this thread.
pub(in crate::linux_poll_read) fn errno_calls() -> usize {
    POLL.with(PollStandIn::errno_calls)
}

/// The last descriptor observed by `poll` on this thread.
pub(in crate::linux_poll_read) fn last_fd() -> Option<c_int> {
    LAST_FD.with(Cell::get)
}

/// Returns this thread's planned errno and counts the accessor call.
pub(in crate::linux_poll_read) fn last_error() -> io::Error {
    POLL.with(PollStandIn::last_error)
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
    POLL.with(PollStandIn::enter);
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
    let (status, revents) = POLL.with(PollStandIn::answer);
    let Some([revents]) = revents else {
        return status;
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
