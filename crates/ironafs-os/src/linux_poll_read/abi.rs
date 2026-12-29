// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The C declarations of site `linux-poll-read`, named as the C headers
//! name them, written from `poll(2)` and `<poll.h>`, and proved on each
//! Linux target by `cargo xtask check-abi` (ADR 0005, point 5.6), with
//! `foreign`.

use core::ffi::{c_int, c_short};

/// `nfds_t`: count of descriptors in `poll(2)`, `unsigned long` (64-bit
/// unsigned) on the allowlisted 64-bit Linux targets in glibc and musl.
#[expect(
    non_camel_case_types,
    reason = "the C name, which the ABI check matches"
)]
pub(super) type nfds_t = u64;

/// `struct pollfd` (`poll(2)`): `int fd; short events; short revents;`.
#[repr(C)]
#[derive(Debug)]
pub(super) struct pollfd {
    pub(super) fd: c_int,
    pub(super) events: c_short,
    pub(super) revents: c_short,
}

/// `POLLIN`: data available to read.
pub(super) const POLLIN: c_short = 1;

/// `POLLERR`: error condition (returned in `revents` only).
pub(super) const POLLERR: c_short = 8;

/// `POLLHUP`: hang up (returned in `revents` only).
pub(super) const POLLHUP: c_short = 16;

/// `POLLNVAL`: invalid request, descriptor not open (returned in `revents`
/// only).
pub(super) const POLLNVAL: c_short = 32;

// The foreign function, or under Miri, which cannot call it, the in-crate
// stand-in of ADR 0005, point 6.5, with the same signature, so the
// wrapper's pointer, bounds check and classification run unchanged.
#[cfg(not(miri))]
mod foreign;
#[cfg(miri)]
pub(super) mod stand_in;

#[cfg(not(miri))]
pub(super) use foreign::{last_error, poll};
#[cfg(miri)]
pub(super) use stand_in::{last_error, poll};
