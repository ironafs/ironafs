// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests of `linux-poll-read` (ADR 0005, sheet 30) that Miri runs too,
//! through the call's stand-in: timeout bounds and the single-descriptor
//! call path. The stand-in's planned responses are in `stand_in`, and the
//! loopback kernel tests are in `kernel`.

use std::os::fd::AsFd;
use std::os::unix::net::UnixStream;

use super::poll_read;
use crate::poll_read::{PollRead, PollReadError};

#[cfg(not(miri))]
mod kernel;
#[cfg(miri)]
mod stand_in;

#[test]
fn timeouts_outside_one_to_ten_ms_are_refused() {
    let (socket, _peer) = UnixStream::pair().unwrap();
    for bad in [0_u8, 11, 255] {
        assert!(matches!(
            poll_read(socket.as_fd(), bad),
            Err(PollReadError::InvalidTimeout(got)) if got == bad
        ));
    }
}

#[test]
fn a_quiet_descriptor_times_out_for_valid_bounds() {
    let (socket, _peer) = UnixStream::pair().unwrap();
    for valid in [1_u8, 10] {
        assert_eq!(
            poll_read(socket.as_fd(), valid).unwrap(),
            PollRead::TimedOut
        );
    }
}
