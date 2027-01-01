// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Stubbed tests for timed parent supervision, wait budget and whole-table
//! mount checks (F98b, F98c, F98d).

use std::{
    cell::RefCell,
    collections::VecDeque,
    path::{Path, PathBuf},
    process::ExitCode,
    rc::Rc,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    time::Duration,
};

use ironafs_test_support::{SeededClock, lock};
use ironafs_time::{
    AwakeInstant, BootInstant, Clock, ClockError, ClockKind, Deadline, Waited, WallTime, Watch,
};

use super::*;
use crate::mount::limit::{RunMode, finish_mount_result};

mod cutoff;
mod cutoff_budget;
mod mount_table;
mod ordinary_detach;
mod process;
mod reports;

const TARGET: &str = "/tmp/ironafs-test/mount";
const SIBLING: &str = "/tmp/ironafs-test/sibling";
const MOVED: &str = "/tmp/ironafs-test/moved";
const CHILD_SUB: &str = "/tmp/ironafs-test/mount/sub";
const ROOT_ID: u64 = 1;
const MOUNT_ID: u64 = 42;
const SIBLING_ID: u64 = 99;

#[derive(Clone, Debug, PartialEq, Eq)]
enum Event {
    ChildTryWait,
    ChildKill,
    MountTableRead,
    SpawnDetach(DetachKind, PathBuf),
    CommandTryWait(DetachKind),
    CommandKill(DetachKind),
    Sleep(Duration),
    FaultInjected,
}

type Log = Rc<RefCell<Vec<Event>>>;
type SharedLog = Arc<Mutex<Vec<Event>>>;

fn record_event(log: &Log, shared: Option<&SharedLog>, event: Event) {
    log.borrow_mut().push(event.clone());
    if let Some(shared) = shared {
        lock(shared).push(event);
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct TableRow {
    id: u64,
    parent_id: u64,
    path: String,
    filesystem: String,
    source: String,
}

impl TableRow {
    fn root() -> Self {
        Self {
            id: ROOT_ID,
            parent_id: ROOT_ID,
            path: "/".into(),
            filesystem: "tmpfs".into(),
            source: "tmpfs".into(),
        }
    }

    fn ironafs(id: u64, path: &str) -> Self {
        Self {
            id,
            parent_id: ROOT_ID,
            path: path.into(),
            filesystem: "fuse".into(),
            source: "ironafs".into(),
        }
    }

    fn tmpfs(id: u64, parent_id: u64, path: &str) -> Self {
        Self {
            id,
            parent_id,
            path: path.into(),
            filesystem: "tmpfs".into(),
            source: "tmpfs".into(),
        }
    }
}

fn format_table(rows: &[TableRow]) -> Vec<u8> {
    let mut out = Vec::new();
    for row in rows {
        let encoded = encode_mount_path(Path::new(&row.path));
        out.extend(format!("{} {} 0:2 / ", row.id, row.parent_id).as_bytes());
        out.extend(&encoded);
        out.extend(format!(" rw - {} {} rw\n", row.filesystem, row.source).as_bytes());
    }
    out
}

fn new_clock() -> SeededClock {
    SeededClock::starting_at(
        BootInstant::from_nanos(10_000_000_000),
        AwakeInstant::from_nanos(10_000_000_000),
        WallTime::UNIX_EPOCH,
    )
}

fn lab_times(clock: &SeededClock) -> RunTimes {
    RunTimes::new(clock, RunMode::Lab).unwrap()
}

fn custom_times(clock: &SeededClock, mark_after: Duration, end_after: Duration) -> RunTimes {
    let start = clock.boot().unwrap().as_nanos();
    let mark = start + u64::try_from(mark_after.as_nanos()).unwrap();
    let end = start + u64::try_from(end_after.as_nanos()).unwrap();
    RunTimes::from_nanos(start, mark, end)
}

fn exit_status(report: &ParentReport) -> ExitCode {
    finish_mount_result(Ok(report.verdict), &mut io::sink())
}

fn diagnostics(detach: &DetachOutcome) -> String {
    let mut bytes = Vec::new();
    detach.write_diagnostics(Path::new(TARGET), &mut bytes);
    String::from_utf8(bytes).unwrap()
}

enum StubRole {
    Child,
    Command {
        kind: DetachKind,
        target: PathBuf,
        removes_mount: bool,
        rows: Rc<RefCell<Vec<TableRow>>>,
    },
}

struct StubProcess<'a> {
    name: String,
    role: StubRole,
    log: Log,
    shared_log: Option<SharedLog>,
    clock: Option<&'a SeededClock>,
    spawned_at: Duration,
    exit_after: Option<(Duration, ChildEnd)>,
    exit_when: Option<(Arc<AtomicBool>, ChildEnd)>,
    elapsed: Rc<RefCell<Duration>>,
    fail_try_wait_at_call: Option<usize>,
    fail_try_wait_second_call: Option<usize>,
    fail_kill: bool,
    advance_on_try_wait: Option<(usize, Duration)>,
    try_wait_calls: usize,
    reaped: bool,
    max_try_waits: usize,
}

impl StubProcess<'static> {
    fn unreapable_child(log: Log, elapsed: Rc<RefCell<Duration>>) -> Self {
        StubProcess::new_child(log, None, elapsed)
    }

    fn child_exits_after(
        log: Log,
        elapsed: Rc<RefCell<Duration>>,
        after: Duration,
        end: ChildEnd,
    ) -> Self {
        let mut child = Self::unreapable_child(log, elapsed);
        child.exit_after = Some((after, end));
        child
    }
}

impl<'a> StubProcess<'a> {
    fn new_child(log: Log, clock: Option<&'a SeededClock>, elapsed: Rc<RefCell<Duration>>) -> Self {
        Self {
            name: "serving child (pid 1001)".into(),
            role: StubRole::Child,
            log,
            shared_log: None,
            clock,
            spawned_at: Duration::ZERO,
            exit_after: None,
            exit_when: None,
            elapsed,
            fail_try_wait_at_call: None,
            fail_try_wait_second_call: None,
            fail_kill: false,
            advance_on_try_wait: None,
            try_wait_calls: 0,
            reaped: false,
            max_try_waits: 50_000,
        }
    }
}

impl SupervisedProcess for StubProcess<'_> {
    fn name(&self) -> String {
        self.name.clone()
    }

    fn try_wait(&mut self) -> io::Result<Option<ChildEnd>> {
        self.try_wait_calls += 1;
        assert!(
            self.try_wait_calls <= self.max_try_waits,
            "{} try_wait polled {} times without bound",
            self.name,
            self.try_wait_calls
        );
        match &self.role {
            StubRole::Child => {
                record_event(&self.log, self.shared_log.as_ref(), Event::ChildTryWait);
            }
            StubRole::Command { kind, .. } => {
                record_event(
                    &self.log,
                    self.shared_log.as_ref(),
                    Event::CommandTryWait(*kind),
                );
            }
        }
        if let Some((call, delta)) = self.advance_on_try_wait
            && call == self.try_wait_calls
        {
            if let Some(clock) = self.clock {
                clock.advance(delta).unwrap();
            }
            *self.elapsed.borrow_mut() += delta;
        }
        if self.fail_try_wait_at_call == Some(self.try_wait_calls)
            || self.fail_try_wait_second_call == Some(self.try_wait_calls)
        {
            record_event(&self.log, self.shared_log.as_ref(), Event::FaultInjected);
            return Err(io::Error::new(io::ErrorKind::BrokenPipe, "wait error"));
        }
        if self.reaped {
            return Ok(None);
        }
        let exited = if let Some((flag, end)) = &self.exit_when
            && flag.load(Ordering::Relaxed)
        {
            Some(*end)
        } else if let Some((after, end)) = self.exit_after
            && self.elapsed.borrow().saturating_sub(self.spawned_at) >= after
        {
            Some(end)
        } else {
            None
        };
        if let Some(end) = exited {
            self.reaped = true;
            if let StubRole::Command {
                target,
                removes_mount: true,
                rows,
                ..
            } = &self.role
            {
                let target_str = target.to_string_lossy();
                rows.borrow_mut().retain(|row| row.path != target_str);
            }
            return Ok(Some(end));
        }
        Ok(None)
    }

    fn kill(&mut self) -> io::Result<()> {
        match &self.role {
            StubRole::Child => record_event(&self.log, self.shared_log.as_ref(), Event::ChildKill),
            StubRole::Command { kind, .. } => {
                record_event(
                    &self.log,
                    self.shared_log.as_ref(),
                    Event::CommandKill(*kind),
                );
            }
        }
        if self.fail_kill {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "kill error",
            ));
        }
        Ok(())
    }
}

#[derive(Clone)]
struct CommandSpec {
    kind: DetachKind,
    name: String,
    exit_after: Option<(Duration, ChildEnd, bool)>,
    exit_when: Option<(Arc<AtomicBool>, ChildEnd, bool)>,
    fail_spawn: bool,
    fail_kill: bool,
    fail_try_wait_at_call: Option<usize>,
    advance_on_try_wait: Option<(usize, Duration)>,
    spawn_cost: Duration,
    fail_clock_on_spawn: Option<ClockKind>,
}

impl CommandSpec {
    fn exits(kind: DetachKind, after: Duration, removes_mount: bool) -> Self {
        Self::exits_with(kind, after, ChildEnd::Success, removes_mount)
    }

    fn exits_with(kind: DetachKind, after: Duration, end: ChildEnd, removes_mount: bool) -> Self {
        Self {
            kind,
            name: format!("{} (pid 2001)", kind.label()),
            exit_after: Some((after, end, removes_mount)),
            exit_when: None,
            fail_spawn: false,
            fail_kill: false,
            fail_try_wait_at_call: None,
            advance_on_try_wait: None,
            spawn_cost: Duration::ZERO,
            fail_clock_on_spawn: None,
        }
    }

    fn hung(kind: DetachKind, pid: u32) -> Self {
        Self {
            kind,
            name: format!("{} (pid {pid})", kind.label()),
            exit_after: None,
            exit_when: None,
            fail_spawn: false,
            fail_kill: false,
            fail_try_wait_at_call: None,
            advance_on_try_wait: None,
            spawn_cost: Duration::ZERO,
            fail_clock_on_spawn: None,
        }
    }
}

type SleepHook<'a> = Box<dyn FnMut(usize, Duration, &SeededClock, &mut Vec<TableRow>, &Log) + 'a>;

struct StubOps<'a> {
    clock: &'a SeededClock,
    log: Log,
    shared_log: Option<SharedLog>,
    elapsed: Rc<RefCell<Duration>>,
    rows: Rc<RefCell<Vec<TableRow>>>,
    commands: VecDeque<CommandSpec>,
    sleeps: usize,
    max_sleeps: usize,
    table_reads: usize,
    advance_on_table_read: Option<(usize, Duration)>,
    on_sleep: Option<SleepHook<'a>>,
}

impl<'a> StubOps<'a> {
    fn new(clock: &'a SeededClock, log: Log, elapsed: Rc<RefCell<Duration>>) -> Self {
        let rows = vec![TableRow::root(), TableRow::ironafs(MOUNT_ID, TARGET)];
        Self {
            clock,
            log,
            shared_log: None,
            elapsed,
            rows: Rc::new(RefCell::new(rows)),
            commands: VecDeque::new(),
            sleeps: 0,
            max_sleeps: 50_000,
            table_reads: 0,
            advance_on_table_read: None,
            on_sleep: None,
        }
    }

    fn with_sibling(self) -> Self {
        self.rows
            .borrow_mut()
            .push(TableRow::ironafs(SIBLING_ID, SIBLING));
        self
    }

    fn push_command(&mut self, spec: CommandSpec) {
        self.commands.push_back(spec);
    }

    fn on_sleep(
        &mut self,
        hook: impl FnMut(usize, Duration, &SeededClock, &mut Vec<TableRow>, &Log) + 'a,
    ) {
        self.on_sleep = Some(Box::new(hook));
    }
}

impl<'a> ParentOps for StubOps<'a> {
    type Command = StubProcess<'a>;

    fn mount_table(&mut self) -> io::Result<Vec<u8>> {
        self.table_reads += 1;
        record_event(&self.log, self.shared_log.as_ref(), Event::MountTableRead);
        if let Some((call, delta)) = self.advance_on_table_read
            && call == self.table_reads
        {
            self.clock.advance(delta).unwrap();
            *self.elapsed.borrow_mut() += delta;
        }
        Ok(format_table(&self.rows.borrow()))
    }

    fn spawn_detach(&mut self, kind: DetachKind, target: &Path) -> io::Result<Self::Command> {
        record_event(
            &self.log,
            self.shared_log.as_ref(),
            Event::SpawnDetach(kind, target.to_path_buf()),
        );
        let spec = self
            .commands
            .pop_front()
            .unwrap_or_else(|| panic!("unexpected spawn_detach({kind:?}, {})", target.display()));
        assert_eq!(
            spec.kind, kind,
            "spawned {:?} when test expected {:?}",
            kind, spec.kind
        );
        if !spec.spawn_cost.is_zero() {
            self.clock.advance(spec.spawn_cost).unwrap();
            *self.elapsed.borrow_mut() += spec.spawn_cost;
        }
        if let Some(clock_kind) = spec.fail_clock_on_spawn {
            self.clock.set_failing(clock_kind, true);
        }
        if spec.fail_spawn {
            return Err(io::Error::new(io::ErrorKind::WouldBlock, "spawn failed"));
        }
        let (exit_after, exit_when, removes_mount) = match (spec.exit_after, spec.exit_when) {
            (Some((after, end, removes)), None) => (Some((after, end)), None, removes),
            (None, Some((flag, end, removes))) => (None, Some((flag, end)), removes),
            (None, None) => (None, None, false),
            (Some(_), Some(_)) => panic!("command spec sets both exit_after and exit_when"),
        };
        Ok(StubProcess {
            name: spec.name,
            role: StubRole::Command {
                kind: spec.kind,
                target: target.to_path_buf(),
                removes_mount,
                rows: Rc::clone(&self.rows),
            },
            log: Rc::clone(&self.log),
            shared_log: self.shared_log.clone(),
            clock: Some(self.clock),
            spawned_at: *self.elapsed.borrow(),
            exit_after,
            exit_when,
            elapsed: Rc::clone(&self.elapsed),
            fail_try_wait_at_call: spec.fail_try_wait_at_call,
            fail_try_wait_second_call: None,
            fail_kill: spec.fail_kill,
            advance_on_try_wait: spec.advance_on_try_wait,
            try_wait_calls: 0,
            reaped: false,
            max_try_waits: 50_000,
        })
    }

    fn sleep(&mut self, duration: Duration) {
        self.sleeps += 1;
        assert!(
            self.sleeps <= self.max_sleeps,
            "parent slept {} times without bound",
            self.sleeps
        );
        record_event(&self.log, self.shared_log.as_ref(), Event::Sleep(duration));
        if let Some(hook) = self.on_sleep.as_mut() {
            hook(
                self.sleeps,
                duration,
                self.clock,
                &mut self.rows.borrow_mut(),
                &self.log,
            );
        } else {
            self.clock.advance(duration).unwrap();
        }
        *self.elapsed.borrow_mut() += duration;
    }
}

pub(in crate::mount) struct FailSampleClock<'a> {
    inner: &'a SeededClock,
    fail_at: usize,
    stagger_boot_at: Option<(usize, Duration)>,
    samples: AtomicUsize,
    shared_log: Option<SharedLog>,
    trigger_exit: Option<Arc<AtomicBool>>,
}

impl<'a> FailSampleClock<'a> {
    /// Fails on a one-based sample number, or counts all samples if zero.
    pub(in crate::mount) fn new(inner: &'a SeededClock, fail_at: usize) -> Self {
        Self {
            inner,
            fail_at,
            stagger_boot_at: None,
            samples: AtomicUsize::new(0),
            shared_log: None,
            trigger_exit: None,
        }
    }

    fn with_boot_skew(mut self, at: usize, skew: Duration) -> Self {
        self.stagger_boot_at = Some((at, skew));
        self
    }

    fn with_log(mut self, log: SharedLog) -> Self {
        self.shared_log = Some(log);
        self
    }

    fn with_trigger_exit(mut self, flag: Arc<AtomicBool>) -> Self {
        self.trigger_exit = Some(flag);
        self
    }

    pub(in crate::mount) fn sample_calls(&self) -> usize {
        self.samples.load(Ordering::Relaxed)
    }
}

impl Clock for FailSampleClock<'_> {
    fn boot(&self) -> Result<BootInstant, ClockError> {
        self.inner.boot()
    }

    fn awake(&self) -> Result<AwakeInstant, ClockError> {
        self.inner.awake()
    }

    fn wall(&self) -> Result<WallTime, ClockError> {
        self.inner.wall()
    }

    fn sample(&self) -> Result<Stamp, ClockError> {
        let call = self.samples.fetch_add(1, Ordering::Relaxed) + 1;
        if let Some((at, skew)) = self.stagger_boot_at
            && call == at
        {
            let mut stamp = self.inner.sample()?;
            self.inner.advance(skew).unwrap();
            stamp.boot = self.inner.boot()?;
            return Ok(stamp);
        }
        if call == self.fail_at {
            if let Some(shared) = &self.shared_log {
                lock(shared).push(Event::FaultInjected);
            }
            if let Some(flag) = &self.trigger_exit {
                flag.store(true, Ordering::Relaxed);
            }
            self.inner.set_failing(ClockKind::Boot, true);
            let result = self.inner.sample();
            self.inner.set_failing(ClockKind::Boot, false);
            return result;
        }
        self.inner.sample()
    }

    fn wait(&self, signal: &dyn Watch, deadline: &Deadline, cancel: &dyn Watch) -> Waited {
        self.inner.wait(signal, deadline, cancel)
    }
}

fn sleeps_since_spawn(log: &Log, kind: DetachKind, stop_at_kill: bool) -> Vec<Duration> {
    let events = log.borrow();
    let start = events
        .iter()
        .position(|e| matches!(e, Event::SpawnDetach(k, _) if *k == kind))
        .unwrap();
    let end = if stop_at_kill {
        events
            .iter()
            .position(|e| matches!(e, Event::CommandKill(k) if *k == kind))
            .unwrap()
    } else {
        events.len()
    };
    events[start..end]
        .iter()
        .filter_map(|e| match e {
            Event::Sleep(step) => Some(*step),
            _ => None,
        })
        .collect()
}
