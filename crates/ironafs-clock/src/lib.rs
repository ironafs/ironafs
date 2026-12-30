// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The safe production [`ironafs_time::Clock`] driver over raw monotonic clock
//! reads from `ironafs-os` and wall time from the standard library
//! (ADR 0004, C4, points 3 and 7; C37).
//!
//! Each clock instance owns its sample history, failure episode state and
//! doubt counts (C37, point 8). The clock type and its host constructor exist
//! only on targets that supply a raw monotonic clock pair (Linux first).
//! [`pause`] is available on every target for composing programs' helper
//! threads.

use std::time::Duration;

#[cfg_attr(
    all(not(target_os = "linux"), not(test)),
    expect(
        dead_code,
        reason = "used by the Linux host clock and unit tests; other targets join with their raw pairs"
    )
)]
mod driver;

#[cfg(target_os = "linux")]
pub use driver::SystemClock;

/// Pauses the calling thread for about `duration`.
///
/// Intended for a composing program's helper threads. Reads no clock, moves no
/// count and judges no deadline (ADR 0004, C37, point 8).
///
/// ```
/// ironafs_clock::pause(std::time::Duration::ZERO);
/// ```
pub fn pause(duration: Duration) {
    std::thread::sleep(duration);
}
