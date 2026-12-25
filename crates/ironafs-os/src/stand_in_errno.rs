// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The Linux Miri stand-ins that model errno share one cell per thread
//! (ADR 0005, point 6.5). Each stand-in keeps its own plans and
//! observations. This module holds no site.

use core::ffi::c_int;
use std::cell::Cell;
use std::io;

#[cfg(test)]
mod tests;

thread_local! {
    static ERRNO: Cell<c_int> = const { Cell::new(0) };
}

/// Sets this thread's errno.
pub(crate) fn set_errno(errno: c_int) {
    ERRNO.with(|cell| cell.set(errno));
}

/// The errno the last planned failure or refusal set.
pub(crate) fn last_error() -> io::Error {
    io::Error::from_raw_os_error(ERRNO.with(Cell::get))
}

/// A planned failure returns -1 with the requested errno.
pub(crate) fn failed(errno: c_int) -> c_int {
    set_errno(errno);
    -1
}

/// The next calls' answer for a stand-in that can interrupt or fail a call.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Plan {
    /// As the kernel answers.
    Answer,
    /// Interrupt at least once, even for a count of zero.
    Interrupt(usize),
    /// Fail once with this errno.
    Fail(c_int),
}

/// Takes one call from the stand-in's plan and sets errno on failure.
pub(crate) fn planned_failure(plan: &Cell<Plan>) -> bool {
    const EINTR: c_int = 4;
    let errno = match plan.replace(Plan::Answer) {
        Plan::Answer => return false,
        Plan::Interrupt(left) => {
            if left > 1 {
                plan.set(Plan::Interrupt(left - 1));
            }
            EINTR
        }
        Plan::Fail(errno) => errno,
    };
    set_errno(errno);
    true
}

/// `EINVAL`.
const EINVAL: c_int = 22;

/// A call of a shape a stand-in does not model: -1, with `EINVAL` as its
/// errno, so no earlier errno (such as a planned failure's) is reported
/// for it, and a caller that retries on `EINTR` cannot loop.
pub(crate) fn refused<T: From<i8>>() -> T {
    set_errno(EINVAL);
    T::from(-1)
}
