// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Scripted poll responses and call accounting shared by the Miri sites.

use core::ffi::{c_int, c_short};
use std::cell::Cell;
use std::io;

use crate::stand_in_errno::{failed, set_errno};

/// A reply for the next call on this thread.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Reply<const N: usize> {
    /// Reports this status and these output masks.
    Return(c_int, [c_short; N]),
    /// Reports a system failure with this errno.
    Fail(c_int),
    /// Reports a status and masks while leaving an unrelated errno.
    StaleErrnoReturn(c_int, [c_short; N], c_int),
}

/// Per-thread fixture state for a poll site.
#[derive(Debug)]
pub(crate) struct PollStandIn<const N: usize> {
    reply: Cell<Reply<N>>,
    calls: Cell<usize>,
    errno_calls: Cell<usize>,
}

impl<const N: usize> PollStandIn<N> {
    /// Creates a fixture that times out when no reply is queued.
    pub(crate) const fn new() -> Self {
        Self {
            reply: Cell::new(Reply::Return(0, [0; N])),
            calls: Cell::new(0),
            errno_calls: Cell::new(0),
        }
    }

    /// Queues one reply.
    pub(crate) fn plan(&self, reply: Reply<N>) {
        self.reply.set(reply);
    }

    /// Counts an attempt before any argument checks.
    pub(crate) fn enter(&self) {
        self.calls.set(self.calls.get() + 1);
    }

    /// Returns the number of attempts.
    pub(crate) fn calls(&self) -> usize {
        self.calls.get()
    }

    /// Returns the number of errno reads.
    pub(crate) fn errno_calls(&self) -> usize {
        self.errno_calls.get()
    }

    /// Returns the stand-in errno and counts the read.
    pub(crate) fn last_error(&self) -> io::Error {
        self.errno_calls.set(self.errno_calls.get() + 1);
        crate::stand_in_errno::last_error()
    }

    /// Consumes one reply, updating errno when instructed, and returns
    /// masks only for a scripted non-errno reply.
    pub(crate) fn answer(&self) -> (c_int, Option<[c_short; N]>) {
        match self.reply.replace(Reply::Return(0, [0; N])) {
            Reply::Return(status, revents) => (status, Some(revents)),
            Reply::Fail(errno) => (failed(errno), None),
            Reply::StaleErrnoReturn(status, revents, errno) => {
                set_errno(errno);
                (status, Some(revents))
            }
        }
    }
}
