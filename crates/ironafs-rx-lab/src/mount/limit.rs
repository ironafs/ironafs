// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Absolute mount times and decisions on observed process and detach results.

use std::{
    ffi::OsStr,
    fmt,
    io::{self, Read, Write},
    process::ExitCode,
    time::Duration,
};

use ironafs_client::{Cutoff, SendCutoff};
use ironafs_fuse::{driver::Device, init::Negotiated};
use ironafs_time::{BootDeadline, BootInstant, Clock, ClockError, Stamp};

#[cfg(test)]
pub(super) mod tests;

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
    pub(super) fn bounds(self) -> (Duration, Duration) {
        match self {
            Self::Lab => (Duration::from_secs(120), Duration::from_secs(30)),
            Self::Models => (Duration::from_secs(16), Duration::from_secs(2)),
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
        let start = clean_sample(clock).map_err(SampleFault::into_io)?.boot;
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

    pub(super) fn validate(self, clock: &dyn Clock, mode: RunMode) -> Result<Stamp, SampleFault> {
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
            Err(SampleFault::Handoff)
        }
    }

    pub(super) fn mark(self) -> BootDeadline {
        BootDeadline::at(self.mark)
    }

    pub(super) fn end(self) -> BootDeadline {
        BootDeadline::at(self.end)
    }
}

/// A stack-only fault on this clock history invalidates the rest of the run.
#[derive(Debug)]
pub(super) enum SampleFault {
    Read(ClockError),
    Doubt,
    Handoff,
}

impl SampleFault {
    pub(super) fn into_io(self) -> io::Error {
        match self {
            Self::Read(error) => io::Error::other(error),
            Self::Doubt => io::Error::other("doubtful mount boot time"),
            Self::Handoff => {
                io::Error::new(io::ErrorKind::InvalidInput, "invalid mount time handoff")
            }
        }
    }
}

pub(super) fn clean_sample(clock: &dyn Clock) -> Result<Stamp, SampleFault> {
    let stamp = clock.sample().map_err(SampleFault::Read)?;
    if stamp.doubt.boot != 0 {
        return Err(SampleFault::Doubt);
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
pub(super) fn watch_parent(pipe: &mut impl Read) {
    let mut byte = [0];
    loop {
        match pipe.read(&mut byte) {
            Err(error) => {
                let interrupted = error.kind() == io::ErrorKind::Interrupted;
                // The cutoff must not run a custom error's destructor.
                std::mem::forget(error);
                if !interrupted {
                    return;
                }
            }
            Ok(0 | 1..) => return,
        }
    }
}

/// The child may start only once dump suppression succeeds.
pub(super) fn with_dumps_disabled<T>(
    disable_dumps: impl FnOnce() -> io::Result<()>,
    start: impl FnOnce() -> io::Result<T>,
) -> io::Result<T> {
    disable_dumps()?;
    start()
}

/// The serving thread's independent check and the absolute times for the owner.
#[derive(Debug)]
#[cfg_attr(
    not(target_os = "linux"),
    expect(
        unreachable_pub,
        reason = "rule 15: tests on other hosts exercise the Linux limit"
    )
)]
pub struct ProcessLimit<C> {
    pub(super) times: RunTimes,
    pub(super) clock: C,
    #[cfg(target_os = "linux")]
    pub(super) handoff: Stamp,
    #[cfg(target_os = "linux")]
    pub(super) mode: RunMode,
    pub(super) cutoff: fn() -> !,
}

#[cfg_attr(
    not(target_os = "linux"),
    expect(
        unreachable_pub,
        reason = "rule 15: tests on other hosts exercise the Linux limit"
    )
)]
impl<C: Clock> ProcessLimit<C> {
    /// The limit to use for startup, requests, calls and waits.
    #[must_use]
    pub fn mark(&self) -> BootDeadline {
        self.times.mark()
    }

    /// The outer limit used to classify post-send observations.
    #[cfg(target_os = "linux")]
    #[must_use]
    pub fn end(&self) -> BootDeadline {
        self.times.end()
    }

    /// Ends the process if the serving thread cannot prove it is before the mark.
    pub fn check(&self) {
        if !clean_sample(&self.clock).is_ok_and(|now| !self.mark().has_passed(now.boot)) {
            (self.cutoff)();
        }
    }
}

impl<C: Clock> Cutoff for ProcessLimit<C> {
    fn stop(&self, _reason: SendCutoff) -> ! {
        (self.cutoff)()
    }
}

/// Checks the serving thread immediately before and after each device operation.
pub(super) struct TimedDevice<'a, D, C> {
    pub(super) device: D,
    pub(super) limit: &'a ProcessLimit<C>,
}

impl<D: Device, C: Clock> Device for TimedDevice<'_, D, C> {
    fn receive(&self, buffer: &mut [u8]) -> io::Result<usize> {
        self.limit.check();
        let received = self.device.receive(buffer);
        self.limit.check();
        received
    }

    fn send(&self, reply: &[u8]) -> io::Result<usize> {
        self.limit.check();
        let sent = self.device.send(reply);
        self.limit.check();
        sent
    }

    fn waiting(&self) {
        self.limit.check();
        self.device.waiting();
    }

    fn stopping(&self) {
        self.limit.check();
        self.device.stopping();
    }

    fn protocol_settled(&self, negotiated: Negotiated) {
        self.device.protocol_settled(negotiated);
    }
}

/// The observed end of the child process.
#[derive(Clone, Copy, Debug)]
pub(super) enum ChildEnd {
    Success,
    Aborted,
    Failure,
}

/// The parent's verdict for a timed mount run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunVerdict {
    /// Successful child exit before the mark and timely detach without a timeout.
    Good,
    /// The child ended on the abort signal, or the parent ran forced cutoff
    /// (possibly leaving the child or detach command unreaped for the fixture).
    CutOff,
    /// A late observation, unsuccessful exit, detach timeout, or missing timely detach proof.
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

/// Writes one final diagnostic line, ignoring write errors so a failing stderr
/// never prevents the caller from returning its chosen exit status.
pub fn write_final_diagnostic(out: &mut impl Write, line: fmt::Arguments<'_>) {
    let _ = writeln!(out, "{line}");
}

/// Writes the ordinary timed-parent failure diagnostic when needed, ignoring
/// write errors, and returns `verdict` unchanged.
#[must_use]
pub fn report_timed_verdict(verdict: RunVerdict, out: &mut impl Write) -> RunVerdict {
    if verdict == RunVerdict::Failed {
        write_final_diagnostic(
            out,
            format_args!("mount failed: child exit or detach did not satisfy the run limit"),
        );
    }
    verdict
}

/// Writes the final CLI diagnostic for a mount run, ignoring write errors, and
/// returns the required process exit code.
pub fn finish_mount_result(result: io::Result<RunVerdict>, out: &mut impl Write) -> ExitCode {
    match result {
        Ok(RunVerdict::Good) => ExitCode::SUCCESS,
        Ok(RunVerdict::CutOff) => {
            write_final_diagnostic(out, format_args!("mount failed: cut off"));
            ExitCode::FAILURE
        }
        Ok(RunVerdict::Failed) => ExitCode::FAILURE,
        Err(error) => {
            write_final_diagnostic(out, format_args!("mount failed: {error}"));
            ExitCode::FAILURE
        }
    }
}
