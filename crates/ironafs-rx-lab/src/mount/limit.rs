// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Absolute mount times and decisions on observed process and detach results.

use std::{
    ffi::OsStr,
    io::{self, Read},
    time::Duration,
};

use ironafs_time::{BootDeadline, BootInstant, Clock, Stamp};

#[cfg(test)]
mod tests;

/// The maximum awake sleep between boot-clock observations.
pub(super) const STEP: Duration = Duration::from_millis(10);

/// Time bounds fixed by the mount mode.
#[derive(Clone, Copy, Debug)]
pub enum RunMode {
    /// The bounds required for the isolated lab.
    Lab,
    /// Short bounds for the in-process model fixture.
    Models,
}

impl RunMode {
    fn bounds(self) -> (Duration, Duration) {
        match self {
            Self::Lab => (Duration::from_secs(120), Duration::from_secs(30)),
            Self::Models => (Duration::from_secs(8), Duration::from_secs(2)),
        }
    }

    pub(super) fn detach_wait(self) -> Duration {
        match self {
            Self::Lab => super::DETACH_WAIT,
            Self::Models => Duration::from_millis(750),
        }
    }
}

/// The absolute boot times sent across exec, in nanoseconds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RunTimes {
    start: BootInstant,
    mark: BootInstant,
    end: BootInstant,
}

impl RunTimes {
    /// Decodes the three instants. The child must still validate them against its clock.
    #[must_use]
    pub fn from_nanos(start: u64, mark: u64, end: u64) -> Self {
        Self {
            start: BootInstant::from_nanos(start),
            mark: BootInstant::from_nanos(mark),
            end: BootInstant::from_nanos(end),
        }
    }

    /// Parses the parent's three absolute nanosecond arguments.
    ///
    /// # Errors
    ///
    /// Refuses a word that is not a boot instant in nanoseconds.
    pub fn parse(start: &OsStr, mark: &OsStr, end: &OsStr) -> io::Result<Self> {
        use super::number;
        Ok(Self::from_nanos(
            number(start)?,
            number(mark)?,
            number(end)?,
        ))
    }

    pub(super) fn new(clock: &dyn Clock, mode: RunMode) -> io::Result<Self> {
        let start = clean_sample(clock)?.boot;
        let (total, reserve) = mode.bounds();
        let overflow = || io::Error::other("mount times overflow");
        let sending = total.checked_sub(reserve).ok_or_else(overflow)?;
        let mark = start.checked_add(sending).ok_or_else(overflow)?;
        let end = start.checked_add(total).ok_or_else(overflow)?;
        Ok(Self { start, mark, end })
    }

    #[cfg(target_os = "linux")]
    pub(super) fn arguments(self) -> [String; 3] {
        [self.start, self.mark, self.end].map(|instant| instant.as_nanos().to_string())
    }

    pub(super) fn validate(self, clock: &dyn Clock, mode: RunMode) -> io::Result<Stamp> {
        let sample = clean_sample(clock)?;
        let now = sample.boot;
        let (total, reserve) = mode.bounds();
        if self.start <= now
            && now < self.mark
            && self.mark < self.end
            && self
                .end
                .checked_duration_since(self.start)
                .is_some_and(|elapsed| elapsed <= total)
            && self
                .end
                .checked_duration_since(self.mark)
                .is_some_and(|elapsed| elapsed >= reserve)
        {
            Ok(sample)
        } else {
            Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "invalid mount time handoff",
            ))
        }
    }

    pub(super) fn mark(self) -> BootDeadline {
        BootDeadline::at(self.mark)
    }

    pub(super) fn end(self) -> BootDeadline {
        BootDeadline::at(self.end)
    }
}

/// A fault on this clock history invalidates the rest of the run.
pub(super) fn clean_sample(clock: &dyn Clock) -> io::Result<Stamp> {
    let stamp = clock.sample().map_err(io::Error::other)?;
    if stamp.doubt.boot != 0 {
        return Err(io::Error::other("doubtful mount boot time"));
    }
    Ok(stamp)
}

/// Returns only when the watcher has grounds to cut off the process.
pub(super) fn watch_mark(clock: &dyn Clock, mark: BootDeadline, sleep: impl Fn(Duration)) {
    while let Ok(now) = clean_sample(clock) {
        let left = mark.remaining(now.boot);
        if left.is_zero() {
            return;
        }
        sleep(left.min(STEP));
    }
}

/// EOF, a byte, or a permanent read error all end the run.
pub(super) fn watch_parent(mut pipe: impl Read) {
    let mut byte = [0];
    loop {
        match pipe.read(&mut byte) {
            Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
            _ => return,
        }
    }
}

/// The observed end of the child process.
#[derive(Clone, Copy, Debug)]
pub(super) enum ChildEnd {
    Success,
    Aborted,
    Failure,
}

/// The parent's verdict for a reaped child and a completed detach.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunVerdict {
    /// Successful child exit and timely proof of detach.
    Good,
    /// The child ended on the abort signal.
    CutOff,
    /// A late observation, unsuccessful exit or missing timely detach proof.
    Failed,
}

impl RunVerdict {
    pub(super) fn from_observations(child: ChildEnd, before_mark: bool, before_end: bool) -> Self {
        match child {
            ChildEnd::Aborted => Self::CutOff,
            ChildEnd::Success if before_mark && before_end => Self::Good,
            _ => Self::Failed,
        }
    }
}

/// Caps one detach poll by the two clock budgets.
pub(super) fn detach_step(
    now: Stamp,
    end: BootDeadline,
    attempt: ironafs_time::AwakeDeadline,
) -> Duration {
    STEP.min(end.remaining(now.boot))
        .min(attempt.remaining(now.awake))
}
