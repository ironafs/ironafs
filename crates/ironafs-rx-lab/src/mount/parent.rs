// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Timed parent supervision and bounded detach state machine
//! (first read-only mount §5.4, points 1 and 6, and §5.11, point 5).
//!
//! Process launches and `/proc/self/mountinfo` reads are plain local calls
//! without helper threads; the fixture's outside deadline bounds them.
//! The mount namespace is private and only the fixture mounts in it during a
//! run, so a recycled mount ID cannot name a replacement there.

use std::{
    io::{self, Write},
    path::Path,
    time::Duration,
};

use ironafs_time::{
    Awake, AwakeInstant, Boot, BootDeadline, BootInstant, Clock, ClockError, MonotonicClock,
    MonotonicInstant, Stamp,
};

use super::limit::{
    ChildEnd, RunTimes, RunVerdict, STEP, SampleFault, clean_sample, write_final_diagnostic,
};

#[cfg(test)]
pub(super) mod tests;

/// One parsed row of Linux `/proc/self/mountinfo`.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct MountEntry<'a> {
    pub(super) id: u64,
    pub(super) parent_id: u64,
    pub(super) path: &'a [u8],
    pub(super) options: &'a [u8],
    pub(super) filesystem: &'a [u8],
    pub(super) source: &'a [u8],
    pub(super) has_optional_fields: bool,
}

/// Parses Linux `/proc/self/mountinfo` rows, refusing empty or malformed input.
pub(super) fn mount_entries(table: &[u8]) -> io::Result<Vec<MountEntry<'_>>> {
    let mut entries = Vec::new();
    let invalid = io::ErrorKind::InvalidData;
    let parse_id = |word: Option<&[u8]>| {
        word.and_then(|word| str::from_utf8(word).ok())
            .and_then(|word| word.parse::<u64>().ok())
            .filter(|id| *id != 0)
            .ok_or(invalid)
    };
    for line in table
        .split(|byte| *byte == b'\n')
        .filter(|line| !line.is_empty())
    {
        let mut fields = line.split(|byte| *byte == b' ');
        let id = parse_id(fields.next())?;
        let parent_id = parse_id(fields.next())?;
        let path = fields.nth(2).ok_or(invalid)?;
        let options = fields.next().ok_or(invalid)?;
        let separator = fields.position(|field| field == b"-").ok_or(invalid)?;
        let filesystem = fields.next().ok_or(invalid)?;
        let source = fields.next().ok_or(invalid)?;
        let super_options = fields.next().ok_or(invalid)?;
        if [path, options, filesystem, source, super_options]
            .iter()
            .any(|field| field.is_empty())
        {
            return Err(invalid.into());
        }
        entries.push(MountEntry {
            id,
            parent_id,
            path,
            options,
            filesystem,
            source,
            has_optional_fields: separator != 0,
        });
    }
    if entries.is_empty() {
        return Err(invalid.into());
    }
    Ok(entries)
}

/// Encodes `target` with Linux `/proc/self/mountinfo` octal escapes.
pub(super) fn encode_mount_path(target: &Path) -> Vec<u8> {
    // The kernel quotes space, tab, newline and backslash as octal.
    let mut encoded = Vec::new();
    for &byte in target.as_os_str().as_encoded_bytes() {
        match byte {
            b' ' => encoded.extend(b"\\040"),
            b'\t' => encoded.extend(b"\\011"),
            b'\n' => encoded.extend(b"\\012"),
            b'\\' => encoded.extend(b"\\134"),
            byte => encoded.push(byte),
        }
    }
    encoded
}

/// SIGCHLD is signal 17 on `x86_64` and `aarch64` Linux (bit 16 in `SigIgn`).
const SIGCHLD_BIT: u64 = 1_u64 << (17 - 1);

/// Refuses to start a child when `/proc/self/status` shows `SIGCHLD` ignored,
/// or when the `SigIgn:` line is missing or malformed.
pub(super) fn check_sigchld_not_ignored(status: &str) -> io::Result<()> {
    let mut lines = status
        .lines()
        .filter_map(|line| line.strip_prefix("SigIgn:"));
    let (Some(value), None) = (lines.next(), lines.next()) else {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "missing or duplicate SigIgn line in process status",
        ));
    };
    let hex = value.trim();
    let mask = (!hex.is_empty() && hex.bytes().all(|byte| byte.is_ascii_hexdigit()))
        .then(|| u64::from_str_radix(hex, 16).ok())
        .flatten()
        .ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                "malformed SigIgn mask in process status",
            )
        })?;
    if mask & SIGCHLD_BIT != 0 {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "cannot supervise child while SIGCHLD is ignored",
        ));
    }
    Ok(())
}

/// Mount state observed at one target path in `/proc/self/mountinfo`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum MountAt {
    Empty,
    IronAfs(u64),
    Occupied,
}

/// Filters parsed `/proc/self/mountinfo` rows to those mounted at `target`.
pub(super) fn mount_entries_at<'a>(
    table: &'a [u8],
    target: &Path,
) -> io::Result<impl Iterator<Item = MountEntry<'a>> + use<'a>> {
    let encoded = encode_mount_path(target);
    Ok(mount_entries(table)?
        .into_iter()
        .filter(move |entry| entry.path == encoded))
}

/// Inspects the entries mounted at `target` in raw `/proc/self/mountinfo` bytes.
pub(super) fn mount_at_in(table: &[u8], target: &Path) -> io::Result<MountAt> {
    let mut matches = mount_entries_at(table, target)?;
    Ok(match (matches.next(), matches.next()) {
        (None, _) => MountAt::Empty,
        (Some(entry), None) if entry.filesystem == b"fuse" && entry.source == b"ironafs" => {
            MountAt::IronAfs(entry.id)
        }
        _ => MountAt::Occupied,
    })
}

/// Identifies the newly mounted filesystem or writes unconfirmed-detach
/// diagnostics naming `target` before returning the error.
pub(super) fn identify_new_mount(
    table: io::Result<Vec<u8>>,
    target: &Path,
    out: &mut impl Write,
) -> io::Result<u64> {
    let found = table.and_then(|bytes| mount_at_in(&bytes, target));
    match found {
        Ok(MountAt::IronAfs(mount_id)) => Ok(mount_id),
        Ok(MountAt::Empty | MountAt::Occupied) => {
            let error = io::Error::other("could not identify the new mount");
            DetachOutcome::unconfirmed(error.to_string()).write_diagnostics(target, out);
            Err(error)
        }
        Err(error) => {
            DetachOutcome::unconfirmed(format!("could not identify the new mount: {error}"))
                .write_diagnostics(target, out);
            Err(error)
        }
    }
}

/// Result of inspecting the whole private mount table for one recorded mount.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum MountCheck {
    /// Neither the target path nor the recorded ID (nor any child) appears.
    Absent,
    /// Only the recorded `fuse`/`ironafs` mount is at `target`, with no children.
    Matches,
    /// Another mount occupies `target`, the recorded ID moved, or it has children.
    Refused(String),
    /// The mount table could not be read or parsed.
    Unreadable(String),
}

/// Checks the whole private mount table for `mount_id` at `target`.
pub(super) fn inspect_mount_table(table: &[u8], target: &Path, mount_id: u64) -> MountCheck {
    let entries = match mount_entries(table) {
        Ok(entries) => entries,
        Err(error) => return MountCheck::Unreadable(format!("mount table unreadable: {error}")),
    };
    let encoded = encode_mount_path(target);
    let mut at_target = 0_usize;
    let mut target_matches = false;
    for entry in &entries {
        if entry.path == encoded {
            at_target += 1;
            if entry.id == mount_id && entry.filesystem == b"fuse" && entry.source == b"ironafs" {
                target_matches = true;
            }
        } else if entry.id == mount_id {
            return MountCheck::Refused(format!(
                "recorded mount {mount_id} is mounted at another path: {}",
                String::from_utf8_lossy(entry.path)
            ));
        }
        if entry.parent_id == mount_id && entry.id != mount_id {
            return MountCheck::Refused(format!(
                "recorded mount {mount_id} has child mount {} at {}",
                entry.id,
                String::from_utf8_lossy(entry.path)
            ));
        }
    }
    match at_target {
        0 => MountCheck::Absent,
        1 if target_matches => MountCheck::Matches,
        _ => MountCheck::Refused("mountpoint is occupied by another mount".into()),
    }
}

/// Which `umount` invocation the parent starts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum DetachKind {
    Ordinary,
    Lazy,
    ForcedLazy,
}

impl DetachKind {
    #[cfg(target_os = "linux")]
    pub(super) const fn flags(self) -> &'static [&'static str] {
        match self {
            Self::Ordinary => &[],
            Self::Lazy => &["-l"],
            Self::ForcedLazy => &["--force", "--lazy"],
        }
    }

    pub(super) const fn label(self) -> &'static str {
        match self {
            Self::Ordinary => "umount",
            Self::Lazy => "umount -l",
            Self::ForcedLazy => "umount --force --lazy",
        }
    }
}

/// A process (the serving child or a `umount` command) supervised without
/// unbounded blocking.
pub(super) trait SupervisedProcess {
    /// Human-readable identity for unreaped-process diagnostics.
    fn name(&self) -> String;

    /// Nonblocking check for process exit.
    fn try_wait(&mut self) -> io::Result<Option<ChildEnd>>;

    /// Requests SIGKILL without waiting for exit.
    fn kill(&mut self) -> io::Result<()>;
}

/// Operating-system operations needed by the timed parent loop.
pub(super) trait ParentOps {
    type Command: SupervisedProcess;

    /// Reads the raw private mount table (`/proc/self/mountinfo`).
    fn mount_table(&mut self) -> io::Result<Vec<u8>>;

    /// Starts one `umount` command for `target` alone.
    fn spawn_detach(&mut self, kind: DetachKind, target: &Path) -> io::Result<Self::Command>;

    /// Sleeps for at most `duration` awake time.
    fn sleep(&mut self, duration: Duration);
}

/// Whether the mount was proved absent from the private mount table.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum DetachStatus {
    Confirmed,
    Refused,
    #[default]
    Unconfirmed,
}

/// Which kind of process remained unreaped for the fixture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum UnreapedKind {
    Child,
    Command(DetachKind),
}

/// A process left unreaped when the parent stopped waiting.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Unreaped {
    pub(super) kind: UnreapedKind,
    pub(super) name: String,
}

/// Detach outcome shared by ordinary cleanup and forced cutoff.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct DetachOutcome {
    pub(super) status: DetachStatus,
    pub(super) proved_before_end: bool,
    pub(super) timely: bool,
    pub(super) timed_out: bool,
    pub(super) unreaped: Vec<Unreaped>,
    pub(super) notes: Vec<String>,
}

impl DetachOutcome {
    /// Returns the cleanup result for a run without an absolute end.
    fn into_untimed_result(mut self) -> io::Result<()> {
        match self.status {
            DetachStatus::Confirmed if self.timed_out => Err(io::Error::other("detach timed out")),
            DetachStatus::Confirmed if self.timely => Ok(()),
            DetachStatus::Confirmed => {
                let reason = if self.notes.is_empty() {
                    "detach did not satisfy the wait bound".into()
                } else {
                    self.notes.join(", ")
                };
                Err(io::Error::other(reason))
            }
            DetachStatus::Refused => Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                self.notes.pop().unwrap_or_else(|| "detach refused".into()),
            )),
            DetachStatus::Unconfirmed => Err(io::Error::other(
                self.notes
                    .into_iter()
                    .next()
                    .unwrap_or_else(|| "mount remains after detach".into()),
            )),
        }
    }

    /// Builds an unconfirmed detach outcome with one explanatory note.
    pub(super) fn unconfirmed(note: impl Into<String>) -> Self {
        Self {
            status: DetachStatus::Unconfirmed,
            notes: vec![note.into()],
            ..Self::default()
        }
    }

    /// Writes any failure, unconfirmed detach or unreaped process diagnostics.
    pub(super) fn write_diagnostics(&self, target: &Path, out: &mut impl Write) {
        for note in &self.notes {
            write_final_diagnostic(out, format_args!("{note}"));
        }
        if self.timed_out {
            write_final_diagnostic(out, format_args!("detach timed out"));
        }
        match self.status {
            DetachStatus::Confirmed => {
                if !self.proved_before_end {
                    write_final_diagnostic(
                        out,
                        format_args!("detach was not proved before the run end"),
                    );
                }
            }
            DetachStatus::Refused => {
                write_final_diagnostic(
                    out,
                    format_args!("detach refused and is unconfirmed: {}", target.display()),
                );
            }
            DetachStatus::Unconfirmed => {
                write_final_diagnostic(
                    out,
                    format_args!("detach is unconfirmed: {}", target.display()),
                );
            }
        }
        for process in &self.unreaped {
            write_final_diagnostic(
                out,
                format_args!("unreaped process left for fixture: {}", process.name),
            );
        }
    }
}

#[cfg(unix)]
pub(super) fn finish_untimed_mount(
    child: io::Result<std::process::ExitStatus>,
    detach: DetachOutcome,
) -> io::Result<std::process::ExitStatus> {
    let Err(detach) = detach.into_untimed_result() else {
        return child;
    };
    let child_failure = match child {
        Ok(status) if status.success() => return Err(detach),
        Ok(status) => format!("mount serving process ended with {status}"),
        Err(error) => format!("mount serving process failed: {error}"),
    };
    Err(io::Error::new(
        detach.kind(),
        format!("{child_failure}, {detach}"),
    ))
}

/// Complete parent supervision verdict and detach outcome.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct ParentReport {
    pub(super) verdict: RunVerdict,
    pub(super) detach: DetachOutcome,
}

/// Awake and boot readings taken together, each present or absent.
#[derive(Clone, Copy, Debug)]
struct ClockReadings {
    awake: Option<AwakeInstant>,
    boot: Option<BootInstant>,
}

impl ClockReadings {
    fn from_stamp(stamp: Stamp) -> Self {
        Self {
            awake: Some(stamp.awake),
            boot: Some(stamp.boot),
        }
    }

    /// Prefers a full sample; on failure, reads awake and boot one by one.
    fn sample(clock: &dyn Clock) -> (Result<Stamp, ClockError>, Self) {
        match clock.sample() {
            Ok(stamp) => (Ok(stamp), Self::from_stamp(stamp)),
            Err(error) => (
                Err(error),
                Self {
                    awake: clock.awake().ok(),
                    boot: clock.boot().ok(),
                },
            ),
        }
    }
}

/// Last good reading of one monotonic clock and the elapsed time at that reading.
#[derive(Clone, Copy, Debug)]
struct ClockMark<C: MonotonicClock> {
    reading: MonotonicInstant<C>,
    elapsed: Duration,
}

impl<C: MonotonicClock> ClockMark<C> {
    fn at_start(reading: Option<MonotonicInstant<C>>) -> Option<Self> {
        reading.map(|reading| Self {
            reading,
            elapsed: Duration::ZERO,
        })
    }

    fn candidate(mark: Option<Self>, now: Option<MonotonicInstant<C>>) -> Option<Duration> {
        let (mark, now) = (mark?, now?);
        let delta = now.checked_duration_since(mark.reading)?;
        Some(mark.elapsed.saturating_add(delta))
    }

    fn advance(
        slot: &mut Option<Self>,
        now: Option<MonotonicInstant<C>>,
        candidate: Option<Duration>,
        elapsed: Duration,
    ) {
        if let Some(reading) = now {
            *slot = Some(Self {
                reading,
                elapsed: candidate.unwrap_or(elapsed).max(elapsed),
            });
        }
    }
}

/// Awake wait budget shared by both detach paths.
///
/// Each clock keeps a mark holding its last good reading and an elapsed figure
/// at that reading, starting at zero for each clock read before the launch.
/// Each observation computes each marked clock's candidate
/// `mark.elapsed + (now - mark.reading)` when it moved forward, raises
/// `elapsed` to at least the awake candidate if present else the boot
/// candidate, and updates each read clock's mark to
/// `(now, max(elapsed, its own candidate))`, or `(now, elapsed)` if it had no
/// candidate. An unread clock keeps its mark. A sleep adds its step and
/// `elapsed` never falls. Boot's own figure may contain a suspend, so falling
/// back to it can only end an attempt earlier.
///
/// Three limits remain. Time between two readings that no single clock spans
/// is not measured, so only sleeps count. A clock that supplies the
/// measurement, goes back and has already passed its old reading again hides
/// the time it lost. At the turn where a clock recovers, the time between the
/// readings of that one sample can be counted twice or not at all.
#[derive(Clone, Copy, Debug)]
struct WaitBudget {
    limit: Duration,
    elapsed: Duration,
    awake: Option<ClockMark<Awake>>,
    boot: Option<ClockMark<Boot>>,
}

impl WaitBudget {
    fn new(limit: Duration, start: ClockReadings) -> Self {
        Self {
            limit,
            elapsed: Duration::ZERO,
            awake: ClockMark::at_start(start.awake),
            boot: ClockMark::at_start(start.boot),
        }
    }

    fn observe(&mut self, now: ClockReadings) {
        let awake = ClockMark::candidate(self.awake, now.awake);
        let boot = ClockMark::candidate(self.boot, now.boot);
        if let Some(candidate) = awake.or(boot) {
            self.elapsed = self.elapsed.max(candidate);
        }
        ClockMark::advance(&mut self.awake, now.awake, awake, self.elapsed);
        ClockMark::advance(&mut self.boot, now.boot, boot, self.elapsed);
    }

    fn left(self) -> Duration {
        self.limit.saturating_sub(self.elapsed)
    }

    fn expired(self) -> bool {
        self.left().is_zero()
    }

    fn step(self, boot_cap: Option<Duration>) -> Duration {
        let step = STEP.min(self.left());
        match boot_cap {
            Some(boot_left) => step.min(boot_left),
            None => step,
        }
    }

    fn record_sleep(&mut self, step: Duration) {
        self.elapsed = self.elapsed.saturating_add(step);
    }
}

struct DetachContext<'a, O> {
    target: &'a Path,
    mount_id: u64,
    end: Option<BootDeadline>,
    wait: Duration,
    clock: &'a dyn Clock,
    ops: &'a mut O,
}

impl<O: ParentOps> DetachContext<'_, O> {
    fn check_mount(&mut self) -> MountCheck {
        match self.ops.mount_table() {
            Ok(table) => inspect_mount_table(&table, self.target, self.mount_id),
            Err(error) => MountCheck::Unreadable(format!("mount table unreadable: {error}")),
        }
    }

    /// Checks the mount table before spawning a detach command.
    /// Returns `true` only when the recorded mount is still authorized for detach.
    fn authorize_detach(&mut self, outcome: &mut DetachOutcome) -> bool {
        match self.check_mount() {
            MountCheck::Matches => true,
            MountCheck::Absent => {
                outcome.status = DetachStatus::Confirmed;
                false
            }
            MountCheck::Refused(message) => {
                outcome.notes.push(message);
                outcome.status = DetachStatus::Refused;
                false
            }
            MountCheck::Unreadable(message) => {
                outcome.notes.push(message);
                false
            }
        }
    }

    fn confirm_mount(&mut self, outcome: &mut DetachOutcome) {
        if self.authorize_detach(outcome) {
            outcome.notes.push("mount remains after detach".into());
            outcome.status = DetachStatus::Unconfirmed;
        }
    }

    /// Samples the clock on the cutoff path. Observes any readable fallback
    /// clock before returning `None` on sample failure.
    fn sample_cutoff(
        &self,
        budget: &mut WaitBudget,
        cap_by_end: &mut bool,
        outcome: &mut DetachOutcome,
    ) -> Option<CutoffSample> {
        let (sample, readings) = ClockReadings::sample(self.clock);
        budget.observe(readings);
        let now = match sample {
            Ok(now) => now,
            Err(error) => {
                if budget.expired() {
                    outcome.timed_out = true;
                }
                outcome
                    .notes
                    .push(format!("clock sample failed during detach: {error}"));
                return None;
            }
        };
        if now.doubt.boot != 0 {
            *cap_by_end = false;
        }
        let boot_left = self
            .end
            .filter(|_| *cap_by_end)
            .map(|end| end.remaining(now.boot));
        let step = budget.step(boot_left);
        if step.is_zero() {
            outcome.timed_out = true;
        }
        let before_end =
            now.doubt.boot == 0 && self.end.is_some_and(|end| !end.has_passed(now.boot));
        Some(CutoffSample { step, before_end })
    }

    /// Samples the clock for ordinary detach, recording the first clock error
    /// once. Returns `true` only on a clean full sample within budget.
    fn observe_ordinary(
        &self,
        budget: &mut WaitBudget,
        outcome: &mut DetachOutcome,
        clock_error_noted: &mut bool,
    ) -> bool {
        let (sample, readings) = ClockReadings::sample(self.clock);
        budget.observe(readings);
        let clean = match sample {
            Ok(now) if now.doubt.awake == 0 => true,
            Ok(_) => {
                if !*clock_error_noted {
                    *clock_error_noted = true;
                    outcome
                        .notes
                        .push("detach clock became doubtful during wait".into());
                }
                false
            }
            Err(error) => {
                note_ordinary_clock_error(outcome, clock_error_noted, error);
                false
            }
        };
        if budget.expired() {
            outcome.timed_out = true;
            return false;
        }
        clean
    }

    fn finish_ordinary(
        &self,
        all_in_time: bool,
        outcome: &mut DetachOutcome,
        clock_error_noted: &mut bool,
    ) {
        let before_end = self.end.is_none_or(|end| match clean_sample(self.clock) {
            Ok(now) => !end.has_passed(now.boot),
            Err(SampleFault::Read(error)) => {
                note_ordinary_clock_error(outcome, clock_error_noted, error);
                false
            }
            Err(SampleFault::Doubt | SampleFault::Handoff) => false,
        });
        outcome.proved_before_end = matches!(outcome.status, DetachStatus::Confirmed) && before_end;
        outcome.timely = all_in_time
            && !outcome.timed_out
            && outcome.unreaped.is_empty()
            && outcome.proved_before_end;
    }
}

enum CutoffTrigger {
    Sample(Stamp),
    ChildWaitFailed(io::Error),
    ClockFailed(ClockError),
}

/// Supervises the timed child without blocking and detaches under §5.4 points 1 and 6.
pub(super) fn supervise_timed_parent(
    target: &Path,
    mount_id: u64,
    times: RunTimes,
    detach_wait: Duration,
    clock: &dyn Clock,
    child: &mut impl SupervisedProcess,
    ops: &mut impl ParentOps,
) -> ParentReport {
    let trigger = loop {
        match child.try_wait() {
            Ok(Some(child_end)) => {
                let before_mark =
                    clean_sample(clock).is_ok_and(|now| !times.mark().has_passed(now.boot));
                let detach =
                    run_ordinary_detach(target, mount_id, times.end(), detach_wait, clock, ops);
                let timely_clean = matches!(detach.status, DetachStatus::Confirmed)
                    && detach.timely
                    && !detach.timed_out;
                let verdict = RunVerdict::from_observations(child_end, before_mark, timely_clean);
                return ParentReport { verdict, detach };
            }
            Err(error) => break CutoffTrigger::ChildWaitFailed(error),
            Ok(None) => {}
        }

        let now = match clock.sample() {
            Ok(now) => now,
            Err(error) => break CutoffTrigger::ClockFailed(error),
        };
        if now.doubt.boot != 0 {
            break CutoffTrigger::Sample(now);
        }
        let left = times.mark().remaining(now.boot);
        if left.is_zero() {
            break CutoffTrigger::Sample(now);
        }
        ops.sleep(STEP.min(left));
    };

    let mut ctx = DetachContext {
        target,
        mount_id,
        end: Some(times.end()),
        wait: detach_wait,
        clock,
        ops,
    };
    cutoff_detach(&mut ctx, child, trigger)
}

fn cutoff_detach<O: ParentOps>(
    ctx: &mut DetachContext<'_, O>,
    child: &mut impl SupervisedProcess,
    trigger: CutoffTrigger,
) -> ParentReport {
    let mut outcome = DetachOutcome::default();
    let trigger_stamp = match trigger {
        CutoffTrigger::Sample(stamp) => Some(stamp),
        CutoffTrigger::ChildWaitFailed(error) => {
            outcome
                .notes
                .push(format!("child wait failed before detach: {error}"));
            None
        }
        CutoffTrigger::ClockFailed(error) => {
            outcome
                .notes
                .push(format!("clock sample failed before detach: {error}"));
            None
        }
    };
    let mut budget =
        trigger_stamp.map(|stamp| WaitBudget::new(ctx.wait, ClockReadings::from_stamp(stamp)));

    // Request SIGKILL first and start forced detach without waiting for child exit.
    if let Err(error) = child.kill() {
        outcome.notes.push(format!("child kill failed: {error}"));
    }

    if ctx.authorize_detach(&mut outcome) {
        match ctx.ops.spawn_detach(DetachKind::ForcedLazy, ctx.target) {
            Ok(mut command) => {
                if let (Some(stamp), Some(budget)) = (trigger_stamp, budget.as_mut()) {
                    wait_cutoff_detach(ctx, child, &mut command, stamp, budget, &mut outcome);
                } else {
                    final_look(ctx, Some(&mut command), Some(child), &mut outcome);
                }
            }
            Err(error) => {
                outcome
                    .notes
                    .push(format!("forced detach failed to start: {error}"));
                check_process_once(child, UnreapedKind::Child, &mut outcome);
            }
        }
    } else {
        if matches!(outcome.status, DetachStatus::Confirmed)
            && let (Some(stamp), Some(budget)) = (trigger_stamp, budget.as_mut())
        {
            let mut cap_by_end =
                stamp.doubt.boot == 0 && ctx.end.is_some_and(|end| !end.has_passed(stamp.boot));
            outcome.proved_before_end = ctx
                .sample_cutoff(budget, &mut cap_by_end, &mut outcome)
                .is_some_and(|sample| sample.before_end);
            outcome.timely = outcome.proved_before_end && !outcome.timed_out;
        }
        check_process_once(child, UnreapedKind::Child, &mut outcome);
    }
    ParentReport {
        verdict: RunVerdict::CutOff,
        detach: outcome,
    }
}

/// Result of one cutoff clock sample, keeping the two facts apart:
/// - `step`: how long cleanup may continue waiting (`Duration::ZERO` latches timeout),
/// - `before_end`: whether this sample proves we are before the lab's absolute end
///   on a clean boot clock.
struct CutoffSample {
    step: Duration,
    before_end: bool,
}

fn wait_cutoff_detach<O: ParentOps>(
    ctx: &mut DetachContext<'_, O>,
    child: &mut impl SupervisedProcess,
    command: &mut O::Command,
    trigger: Stamp,
    budget: &mut WaitBudget,
    outcome: &mut DetachOutcome,
) {
    let mut cap_by_end =
        trigger.doubt.boot == 0 && ctx.end.is_some_and(|end| !end.has_passed(trigger.boot));
    let mut child_reaped = false;
    loop {
        // (a) Poll every process still outstanding.
        let command_exited = match command.try_wait() {
            Ok(Some(_)) => true,
            Ok(None) => false,
            Err(error) => {
                outcome
                    .notes
                    .push(format!("forced detach wait failed: {error}"));
                let _ = ctx.sample_cutoff(budget, &mut cap_by_end, outcome);
                final_look(
                    ctx,
                    Some(command),
                    (!child_reaped).then_some(child),
                    outcome,
                );
                return;
            }
        };
        if !child_reaped {
            match child.try_wait() {
                Ok(Some(_)) => child_reaped = true,
                Ok(None) => {}
                Err(error) => {
                    outcome
                        .notes
                        .push(format!("child wait failed during detach: {error}"));
                    let _ = ctx.sample_cutoff(budget, &mut cap_by_end, outcome);
                    final_look(
                        ctx,
                        (!command_exited).then_some(command),
                        Some(child),
                        outcome,
                    );
                    return;
                }
            }
        }

        // (b) Take one clock sample and charge it.
        let Some(sample) = ctx.sample_cutoff(budget, &mut cap_by_end, outcome) else {
            final_look(
                ctx,
                (!command_exited).then_some(command),
                (!child_reaped).then_some(child),
                outcome,
            );
            return;
        };

        // (c) Decide: finished, bound reached, or sleep the step from that sample.
        if command_exited {
            ctx.confirm_mount(outcome);
            let after_proof = ctx.sample_cutoff(budget, &mut cap_by_end, outcome);
            outcome.proved_before_end = sample.before_end
                && after_proof.is_some_and(|after| after.before_end)
                && matches!(outcome.status, DetachStatus::Confirmed);
            outcome.timely = outcome.proved_before_end && !outcome.timed_out;
            if !child_reaped {
                check_process_once(child, UnreapedKind::Child, outcome);
            }
            return;
        }

        if outcome.timed_out {
            ctx.confirm_mount(outcome);
            outcome.unreaped.push(Unreaped {
                kind: UnreapedKind::Command(DetachKind::ForcedLazy),
                name: command.name(),
            });
            if !child_reaped {
                check_process_once(child, UnreapedKind::Child, outcome);
            }
            return;
        }

        ctx.ops.sleep(sample.step);
        budget.record_sleep(sample.step);
    }
}

fn note_ordinary_clock_error(outcome: &mut DetachOutcome, noted: &mut bool, error: ClockError) {
    if !*noted {
        *noted = true;
        outcome
            .notes
            .push(format!("clock sample failed during detach: {error}"));
    }
}

/// Runs ordinary detach (`umount`, then `umount -l` on failure or timeout)
/// under `detach_wait` awake seconds per attempt, continuing even on clock errors.
pub(super) fn run_ordinary_detach(
    target: &Path,
    mount_id: u64,
    end: impl Into<Option<BootDeadline>>,
    detach_wait: Duration,
    clock: &dyn Clock,
    ops: &mut impl ParentOps,
) -> DetachOutcome {
    let mut ctx = DetachContext {
        target,
        mount_id,
        end: end.into(),
        wait: detach_wait,
        clock,
        ops,
    };
    let mut outcome = DetachOutcome::default();
    let mut all_in_time = true;
    let mut clock_error_noted = false;

    for kind in [DetachKind::Ordinary, DetachKind::Lazy] {
        if !ctx.authorize_detach(&mut outcome) {
            ctx.finish_ordinary(all_in_time, &mut outcome, &mut clock_error_noted);
            return outcome;
        }

        let (sample, start) = ClockReadings::sample(ctx.clock);
        if let Err(error) = sample {
            note_ordinary_clock_error(&mut outcome, &mut clock_error_noted, error);
        }
        let mut budget = WaitBudget::new(ctx.wait, start);
        let mut command = match ctx.ops.spawn_detach(kind, ctx.target) {
            Ok(command) => command,
            Err(error) => {
                outcome
                    .notes
                    .push(format!("{} failed to start: {error}", kind.label()));
                all_in_time &=
                    ctx.observe_ordinary(&mut budget, &mut outcome, &mut clock_error_noted);
                continue;
            }
        };
        all_in_time &= wait_ordinary_attempt(
            &mut ctx,
            kind,
            &mut budget,
            &mut command,
            &mut outcome,
            &mut clock_error_noted,
        );
    }

    ctx.confirm_mount(&mut outcome);
    ctx.finish_ordinary(all_in_time, &mut outcome, &mut clock_error_noted);
    outcome
}

fn wait_ordinary_attempt<O: ParentOps>(
    ctx: &mut DetachContext<'_, O>,
    kind: DetachKind,
    budget: &mut WaitBudget,
    command: &mut impl SupervisedProcess,
    outcome: &mut DetachOutcome,
    clock_error_noted: &mut bool,
) -> bool {
    let mut in_time = true;
    loop {
        // (a) Poll every process still outstanding.
        let command_exited = match command.try_wait() {
            Ok(Some(_)) => true,
            Ok(None) => false,
            Err(error) => {
                let _ = ctx.observe_ordinary(budget, outcome, clock_error_noted);
                outcome
                    .notes
                    .push(format!("{} wait failed: {error}", kind.label()));
                outcome.unreaped.push(Unreaped {
                    kind: UnreapedKind::Command(kind),
                    name: command.name(),
                });
                return false;
            }
        };

        // (b) Take one clock sample and charge it.
        in_time &= ctx.observe_ordinary(budget, outcome, clock_error_noted);

        // (c) Decide: finished, bound reached, or sleep the step from that sample.
        if command_exited {
            return in_time;
        }
        if budget.expired() {
            if let Err(error) = command.kill() {
                outcome
                    .notes
                    .push(format!("{} kill failed: {error}", kind.label()));
            }
            outcome.unreaped.push(Unreaped {
                kind: UnreapedKind::Command(kind),
                name: command.name(),
            });
            return false;
        }

        let step = budget.step(None);
        ctx.ops.sleep(step);
        budget.record_sleep(step);
    }
}

fn final_look<O: ParentOps>(
    ctx: &mut DetachContext<'_, O>,
    command: Option<&mut O::Command>,
    child: Option<&mut impl SupervisedProcess>,
    outcome: &mut DetachOutcome,
) {
    let command_exited = match command {
        Some(command) => check_process_once(
            command,
            UnreapedKind::Command(DetachKind::ForcedLazy),
            outcome,
        ),
        None => true,
    };
    if let Some(child) = child {
        check_process_once(child, UnreapedKind::Child, outcome);
    }
    if command_exited {
        ctx.confirm_mount(outcome);
    }
}

fn check_process_once(
    process: &mut impl SupervisedProcess,
    kind: UnreapedKind,
    outcome: &mut DetachOutcome,
) -> bool {
    match process.try_wait() {
        Ok(Some(_)) => true,
        Ok(None) => {
            outcome.unreaped.push(Unreaped {
                kind,
                name: process.name(),
            });
            false
        }
        Err(error) => {
            let label = match kind {
                UnreapedKind::Child => "child",
                UnreapedKind::Command(detach_kind) => detach_kind.label(),
            };
            outcome
                .notes
                .push(format!("final {label} wait failed: {error}"));
            outcome.unreaped.push(Unreaped {
                kind,
                name: process.name(),
            });
            false
        }
    }
}
