// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Deadline construction from recorded arrival and fresh time.

use core::time::Duration;
use ironafs_time::{Clock, ClockKind, Deadline, DeadlineError, Stamp};

/// Builds a monotonic deadline counted from a recorded arrival.
///
/// # Errors
///
/// Refuses a failed sample, a wall clock, overflow or an unusable arrival.
#[expect(
    clippy::disallowed_methods,
    reason = "rule 7: the one deadline sampling function"
)]
pub fn deadline_after(
    clock: &dyn Clock,
    kind: ClockKind,
    from: &Stamp,
    duration: Duration,
) -> Result<Deadline, DeadlineError> {
    let now = clock.sample().map_err(DeadlineError::Clock)?;
    match kind {
        ClockKind::Boot => Deadline::boot_after(&now, from, duration),
        ClockKind::Awake => Deadline::awake_after(&now, from, duration),
        ClockKind::Wall => Err(DeadlineError::Clock(ironafs_time::ClockError::new(kind))),
    }
}
