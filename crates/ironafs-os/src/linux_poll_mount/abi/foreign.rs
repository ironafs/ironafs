// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The row-local Linux mount wait declaration.

use core::ffi::c_int;
use std::io;

use super::{nfds_t, pollfd};

/// The errno from the failed call on this thread.
pub(in crate::linux_poll_mount) fn last_error() -> io::Error {
    io::Error::last_os_error()
}

// SAFETY: poll.h declares this synchronous libc call, with the Linux
// pollfd and nfds_t types in abi. fds must point to readable, writable
// storage for nfds entries throughout the call. The wrapper owns that
// storage and borrows the descriptors until poll returns.
#[expect(unsafe_code, reason = "linux-poll-mount")]
unsafe extern "C" {
    pub(in crate::linux_poll_mount) fn poll(
        fds: *mut pollfd,
        nfds: nfds_t,
        timeout: c_int,
    ) -> c_int;
}
