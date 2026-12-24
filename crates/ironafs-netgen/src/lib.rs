// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! IronAFS's network generation (docs/specs/network-generation.md; ADR
//! 0004, C23, point 2): a counter that moves whenever the host's links,
//! addresses, routes, policy rules or nexthops change, or whenever the
//! monitor cannot be sure it saw every change; the hooks of the consumers
//! that must drop what they kept under an older generation; and the Linux
//! monitor's route-netlink decoder and state machine.
//!
//! This crate does no I/O. A driver owns the sockets, hands each datagram
//! to [`Monitor`] with a clock sample, and sends the requests it commits.

#![no_std]

extern crate alloc;

mod attempt;
mod consumer;
mod generation;
mod monitor;
mod netlink;

pub use attempt::{
    AttemptId, BARRIER_DEADLINE, DUMP_DEADLINE, Dispatch, Due, Instance, Sample, Side,
};
pub use consumer::{Cause, Change, Consumer, Consumers, Loss, Move};
pub use generation::{NetworkGeneration, Reader, StopRequest, Stopped, Unavailable};
pub use monitor::{Monitor, Received, Work};
