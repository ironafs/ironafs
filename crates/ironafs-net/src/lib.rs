// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The sockets under the Rx machines.
//!
//! The crate moves datagrams and reports what the system said. The caller
//! decides what a read means and can require a final destination and clock
//! check at each send.

mod udp4;

pub use udp4::{RECEIVE_SIZE, Received, Udp4, Udp4Error, UdpWaitRead};
