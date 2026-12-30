// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The isolated listing and mount programs, their clocks and transports, and
//! the model servers used to exercise the anonymous read path.

mod clock;
mod link;
mod listing;
pub mod model;
pub mod mount;
mod service;

#[cfg(target_os = "linux")]
pub use clock::OsTime;
pub use clock::{Source, SystemClock};
#[cfg(unix)]
pub use link::MountLink;
pub use link::{CALLBACK_PORT, LINK_ENDPOINT, Link};
pub use listing::{BadArgument, Counts, Plan, RunError, run};
#[cfg(target_os = "linux")]
pub use service::SystemRandom;
pub use service::{IDENTITY_QUESTION, Identity};

/// The arrival of a whole lab run, before its first server call.
struct Start {
    arrival: ironafs_time::Stamp,
}

impl Start {
    fn sample(clock: &dyn ironafs_time::Clock) -> Result<Self, ironafs_time::ClockError> {
        Ok(Self {
            arrival: clock.sample()?,
        })
    }
}
