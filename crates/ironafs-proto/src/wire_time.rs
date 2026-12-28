// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Wire-time conversions with a refusal local to the affected attribute.

use core::fmt;

use ironafs_time::WallTime;

/// The time word is outside the agreed range for its field.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TimeOutOfRange;

impl fmt::Display for TimeOutOfRange {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("wire time out of range")
    }
}

impl core::error::Error for TimeOutOfRange {}

/// WT1 is one Unix seconds word with one-second granularity.
/// Both signedness interpretations agree below 2³¹.
pub(crate) fn client_mtime(word: u32) -> Result<WallTime, TimeOutOfRange> {
    if word >= 1 << 31 {
        return Err(TimeOutOfRange);
    }
    WallTime::from_unix(i64::from(word), 0).ok_or(TimeOutOfRange)
}
