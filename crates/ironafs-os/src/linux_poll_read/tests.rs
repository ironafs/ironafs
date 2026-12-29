// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests of `linux-poll-read` (ADR 0005, sheet 30) that Miri runs too,
//! through the call's stand-in: the single-descriptor 1 ms call path. The
//! stand-in's planned responses are in `stand_in`, and the loopback kernel
//! tests are in `kernel`.

use std::os::fd::AsFd;
use std::os::unix::net::UnixStream;

use super::poll_read;
use crate::poll_read::PollRead;

#[cfg(not(miri))]
mod kernel;
#[cfg(miri)]
mod stand_in;

#[test]
fn a_quiet_descriptor_times_out() {
    let (socket, _peer) = UnixStream::pair().unwrap();
    assert_eq!(poll_read(socket.as_fd()).unwrap(), PollRead::TimedOut);
}
