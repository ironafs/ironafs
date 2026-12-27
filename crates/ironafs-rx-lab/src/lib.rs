// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the evidence runs of ADR 0015 need around the client's own code: a
//! clock over the operating system, the socket as the owner's transport, and
//! the answers to a fileserver's two questions at first contact, and one
//! anonymous root listing.

mod clock;
mod link;
mod listing;
mod service;

#[cfg(target_os = "linux")]
pub use clock::OsTime;
pub use clock::{Source, SystemClock};
pub use link::{LINK_ENDPOINT, Link};
pub use listing::{BadArgument, Counts, Plan, RunError, run};
pub use service::{IDENTITY_QUESTION, Identity};
