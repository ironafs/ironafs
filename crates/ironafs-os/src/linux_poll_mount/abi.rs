// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The row-local poll declarations proved against Linux poll.h.

use core::ffi::{c_int, c_short};

/// The Linux C library's unsigned descriptor count.
#[expect(
    non_camel_case_types,
    reason = "the C name, which the ABI check matches"
)]
pub(super) type nfds_t = u64;

/// One poll.h descriptor and its input and output masks.
#[repr(C)]
#[derive(Debug)]
pub(super) struct pollfd {
    pub(super) fd: c_int,
    pub(super) events: c_short,
    pub(super) revents: c_short,
}

pub(super) const POLLIN: c_short = 1;
pub(super) const POLLERR: c_short = 8;
pub(super) const POLLHUP: c_short = 16;
pub(super) const POLLNVAL: c_short = 32;

#[cfg(not(miri))]
mod foreign;
#[cfg(miri)]
pub(super) mod stand_in;

#[cfg(not(miri))]
pub(super) use foreign::{last_error, poll};
#[cfg(miri)]
pub(super) use stand_in::{last_error, poll};
