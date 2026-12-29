// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The foreign declaration of site `linux-poll-read`.

use core::ffi::c_int;
use std::io;

use super::{nfds_t, pollfd};

/// The errno the last failed call on this thread set. Kept as a thin
/// wrapper to match `abi::stand_in::last_error` across the `miri` cfg pair
/// required by `check-os`'s closed grammar (same pattern as
/// `linux_statvfs` and `linux_mount`).
pub(in crate::linux_poll_read) fn last_error() -> io::Error {
    io::Error::last_os_error()
}

// SAFETY: `int poll(struct pollfd *fds, nfds_t nfds, int timeout)`, as
// `poll(2)` and `<poll.h>` declare it in glibc and musl, with the struct
// and `nfds_t` of `abi`. It is in the C library itself, so no `#[link]`
// is needed beyond the C library the standard library links. It is
// declared unsafe to call: `fds` must point to memory valid for `nfds`
// `struct pollfd` entries; `crate::linux_poll_read` passes one local
// `struct pollfd` with `nfds == 1`.
#[expect(unsafe_code, reason = "linux-poll-read")]
unsafe extern "C" {
    pub(in crate::linux_poll_read) fn poll(fds: *mut pollfd, nfds: nfds_t, timeout: c_int)
    -> c_int;
}
