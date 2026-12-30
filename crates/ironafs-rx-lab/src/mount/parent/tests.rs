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
use crate::mount::limit::RunMode;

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

fn exit_status(report: &ParentReport) -> i32 {
    match report.verdict {
        RunVerdict::Good => 0,
        RunVerdict::CutOff | RunVerdict::Failed => 1,
    }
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

#[test]
fn f98b_unreapable_child_at_mark_requests_kill_before_forced_detach_without_waiting() {
    let clock = new_clock();
    let times = custom_times(&clock, Duration::from_millis(25), Duration::from_secs(30));
    let log = Rc::new(RefCell::new(Vec::new()));
    let elapsed = Rc::new(RefCell::new(Duration::ZERO));
    let mut child = StubProcess::unreapable_child(Rc::clone(&log), Rc::clone(&elapsed));
    let mut ops = StubOps::new(&clock, Rc::clone(&log), Rc::clone(&elapsed));
    ops.push_command(CommandSpec::exits(
        DetachKind::ForcedLazy,
        Duration::from_millis(15),
        true,
    ));

    let report = supervise_timed_parent(
        Path::new(TARGET),
        MOUNT_ID,
        times,
        RunMode::Lab.detach_wait(),
        &clock,
        &mut child,
        &mut ops,
    );

    assert_eq!(report.verdict, RunVerdict::CutOff);
    assert_eq!(exit_status(&report), 1);
    assert_eq!(report.detach.status, DetachStatus::Confirmed);
    assert!(!report.detach.timed_out);
    assert_eq!(
        report.detach.unreaped,
        [Unreaped {
            kind: UnreapedKind::Child,
            name: "serving child (pid 1001)".into(),
        }]
    );
    let diag = diagnostics(&report.detach);
    assert!(diag.contains("serving child (pid 1001)"), "{diag}");
    assert!(!diag.contains("unconfirmed"), "{diag}");

    let events = log.borrow();
    let kill_at = events.iter().position(|e| *e == Event::ChildKill).unwrap();
    let spawn_at = events
        .iter()
        .position(|e| *e == Event::SpawnDetach(DetachKind::ForcedLazy, PathBuf::from(TARGET)))
        .unwrap();
    assert!(
        kill_at < spawn_at,
        "kill must precede forced detach: {events:?}"
    );
    assert!(
        !events[kill_at..spawn_at].contains(&Event::ChildTryWait),
        "must not wait for child exit before forced detach: {events:?}"
    );
    assert!(
        !events[kill_at..spawn_at]
            .iter()
            .any(|e| matches!(e, Event::Sleep(_))),
        "must not sleep between kill and forced detach: {events:?}"
    );
}

#[test]
fn f98b_past_lab_end_drops_lab_cap_and_keeps_awake_bound() {
    let clock = new_clock();
    let times = lab_times(&clock);
    let log = Rc::new(RefCell::new(Vec::new()));
    let elapsed = Rc::new(RefCell::new(Duration::ZERO));
    let mut child = StubProcess::unreapable_child(Rc::clone(&log), Rc::clone(&elapsed));
    let mut ops = StubOps::new(&clock, Rc::clone(&log), Rc::clone(&elapsed));
    ops.push_command(CommandSpec::exits(
        DetachKind::ForcedLazy,
        Duration::from_millis(40),
        true,
    ));
    ops.on_sleep(|count, step, clock, _, _| {
        if count == 1 {
            clock.suspend(Duration::from_secs(125)).unwrap();
        } else {
            clock.advance(step).unwrap();
        }
    });

    let report = supervise_timed_parent(
        Path::new(TARGET),
        MOUNT_ID,
        times,
        RunMode::Lab.detach_wait(),
        &clock,
        &mut child,
        &mut ops,
    );

    assert_eq!(report.verdict, RunVerdict::CutOff);
    assert_eq!(exit_status(&report), 1);
    assert_eq!(report.detach.status, DetachStatus::Confirmed);
    assert!(!report.detach.timed_out);
    assert_eq!(report.detach.unreaped.len(), 1);
    assert_eq!(report.detach.unreaped[0].kind, UnreapedKind::Child);

    // Hung force command past lab end still gets the full 10 s awake bound, then stops.
    let clock = new_clock();
    let times = lab_times(&clock);
    let log = Rc::new(RefCell::new(Vec::new()));
    let elapsed = Rc::new(RefCell::new(Duration::ZERO));
    let mut child = StubProcess::unreapable_child(Rc::clone(&log), Rc::clone(&elapsed));
    let mut ops = StubOps::new(&clock, Rc::clone(&log), Rc::clone(&elapsed));
    ops.push_command(CommandSpec::hung(DetachKind::ForcedLazy, 2002));
    clock.suspend(Duration::from_secs(125)).unwrap();
    let awake_before = clock.awake().unwrap();

    let report = supervise_timed_parent(
        Path::new(TARGET),
        MOUNT_ID,
        times,
        RunMode::Lab.detach_wait(),
        &clock,
        &mut child,
        &mut ops,
    );

    let waited = clock
        .awake()
        .unwrap()
        .checked_duration_since(awake_before)
        .unwrap();
    assert_eq!(waited, Duration::from_secs(10));
    assert_eq!(report.verdict, RunVerdict::CutOff);
    assert_eq!(report.detach.status, DetachStatus::Unconfirmed);
    assert!(report.detach.timed_out);
    assert_eq!(report.detach.unreaped.len(), 2);
    let diag = diagnostics(&report.detach);
    assert!(diag.contains("detach is unconfirmed"), "{diag}");
    assert!(diag.contains("umount --force --lazy (pid 2002)"), "{diag}");
    assert!(diag.contains("serving child (pid 1001)"), "{diag}");
}

#[test]
fn f98b_boot_doubt_drops_lab_cap_and_keeps_awake_bound() {
    // Subcase 1: boot doubt triggers cutoff with lab end 20 ms away; force finishes at 40 ms.
    let clock = new_clock();
    let times = custom_times(&clock, Duration::from_millis(10), Duration::from_millis(20));
    let log = Rc::new(RefCell::new(Vec::new()));
    let elapsed = Rc::new(RefCell::new(Duration::ZERO));
    let mut child = StubProcess::unreapable_child(Rc::clone(&log), Rc::clone(&elapsed));
    let mut ops = StubOps::new(&clock, Rc::clone(&log), Rc::clone(&elapsed));
    ops.push_command(CommandSpec::exits(
        DetachKind::ForcedLazy,
        Duration::from_millis(40),
        true,
    ));
    let _ = clock.sample().unwrap();
    clock
        .regress(ClockKind::Boot, Duration::from_nanos(1))
        .unwrap();

    let report = supervise_timed_parent(
        Path::new(TARGET),
        MOUNT_ID,
        times,
        RunMode::Lab.detach_wait(),
        &clock,
        &mut child,
        &mut ops,
    );

    assert_eq!(report.verdict, RunVerdict::CutOff);
    assert_eq!(report.detach.status, DetachStatus::Confirmed);
    assert!(!report.detach.timed_out);

    // Subcase 2: boot doubt arises mid-detach while lab end is 25 ms away; finishes at 45 ms.
    let clock = new_clock();
    let times = custom_times(&clock, Duration::from_millis(10), Duration::from_millis(35));
    let log = Rc::new(RefCell::new(Vec::new()));
    let elapsed = Rc::new(RefCell::new(Duration::ZERO));
    let mut child = StubProcess::unreapable_child(Rc::clone(&log), Rc::clone(&elapsed));
    let mut ops = StubOps::new(&clock, Rc::clone(&log), Rc::clone(&elapsed));
    ops.push_command(CommandSpec::exits(
        DetachKind::ForcedLazy,
        Duration::from_millis(45),
        true,
    ));
    ops.on_sleep(|count, step, clock, _, _| {
        clock.advance(step).unwrap();
        if count == 2 {
            clock
                .regress(ClockKind::Boot, step + Duration::from_nanos(1))
                .unwrap();
        }
    });

    let report = supervise_timed_parent(
        Path::new(TARGET),
        MOUNT_ID,
        times,
        RunMode::Lab.detach_wait(),
        &clock,
        &mut child,
        &mut ops,
    );

    assert_eq!(report.verdict, RunVerdict::CutOff);
    assert_eq!(report.detach.status, DetachStatus::Confirmed);
    assert!(!report.detach.timed_out);
}

#[test]
fn f98b_awake_regression_cannot_lengthen_wait_budget() {
    let clock = new_clock();
    let times = custom_times(&clock, Duration::from_millis(10), Duration::from_secs(30));
    let log = Rc::new(RefCell::new(Vec::new()));
    let elapsed = Rc::new(RefCell::new(Duration::ZERO));
    let mut child = StubProcess::unreapable_child(Rc::clone(&log), Rc::clone(&elapsed));
    let mut ops = StubOps::new(&clock, Rc::clone(&log), Rc::clone(&elapsed));
    ops.push_command(CommandSpec::hung(DetachKind::ForcedLazy, 2008));
    // After the mark, every sleep regresses the awake clock by 50 ms so awake never moves forward.
    ops.on_sleep(|count, step, clock, _, _| {
        if count == 1 {
            clock.advance(step).unwrap();
        } else {
            clock
                .regress(ClockKind::Awake, Duration::from_millis(50))
                .unwrap();
        }
    });

    let report = supervise_timed_parent(
        Path::new(TARGET),
        MOUNT_ID,
        times,
        Duration::from_millis(100),
        &clock,
        &mut child,
        &mut ops,
    );

    assert_eq!(report.verdict, RunVerdict::CutOff);
    assert_eq!(report.detach.status, DetachStatus::Unconfirmed);
    assert!(report.detach.timed_out);
    // 1 sleep to mark (10 ms) + 10 sleeps of 10 ms = 100 ms total budget; never lengthened.
    assert_eq!(ops.sleeps, 11);
    assert_eq!(*elapsed.borrow(), Duration::from_millis(110));
}

#[test]
fn f98b_late_forced_completion_reports_confirmed_and_bound_passed() {
    // Subcase 1: suspend crosses lab end while force command finishes -> confirmed, bound passed.
    let clock = new_clock();
    let times = custom_times(&clock, Duration::from_millis(10), Duration::from_millis(30));
    let log = Rc::new(RefCell::new(Vec::new()));
    let elapsed = Rc::new(RefCell::new(Duration::ZERO));
    let mut child = StubProcess::unreapable_child(Rc::clone(&log), Rc::clone(&elapsed));
    let mut ops = StubOps::new(&clock, Rc::clone(&log), Rc::clone(&elapsed));
    ops.push_command(CommandSpec::exits(
        DetachKind::ForcedLazy,
        Duration::from_millis(10),
        true,
    ));
    ops.on_sleep(|count, step, clock, _, _| {
        if count == 2 {
            // Suspend past the 30 ms lab end before the command completion is checked.
            clock.suspend(Duration::from_millis(50)).unwrap();
        } else {
            clock.advance(step).unwrap();
        }
    });

    let report = supervise_timed_parent(
        Path::new(TARGET),
        MOUNT_ID,
        times,
        RunMode::Lab.detach_wait(),
        &clock,
        &mut child,
        &mut ops,
    );

    assert_eq!(report.verdict, RunVerdict::CutOff);
    assert_eq!(report.detach.status, DetachStatus::Confirmed);
    assert!(report.detach.timed_out);
    assert!(!report.detach.timely);
    assert_eq!(
        report.detach.unreaped,
        [Unreaped {
            kind: UnreapedKind::Child,
            name: "serving child (pid 1001)".into(),
        }]
    );
    let diag = diagnostics(&report.detach);
    assert!(diag.contains("detach timed out"), "{diag}");
    assert!(!diag.contains("unconfirmed"), "{diag}");

    // Subcase 2: slow spawn spends the whole awake budget before first poll -> confirmed, bound passed.
    let clock = new_clock();
    let times = custom_times(&clock, Duration::from_millis(10), Duration::from_secs(30));
    let log = Rc::new(RefCell::new(Vec::new()));
    let elapsed = Rc::new(RefCell::new(Duration::ZERO));
    let mut child = StubProcess::unreapable_child(Rc::clone(&log), Rc::clone(&elapsed));
    let mut ops = StubOps::new(&clock, Rc::clone(&log), Rc::clone(&elapsed));
    let mut spec = CommandSpec::exits(DetachKind::ForcedLazy, Duration::ZERO, true);
    spec.spawn_cost = Duration::from_millis(100);
    ops.push_command(spec);

    let report = supervise_timed_parent(
        Path::new(TARGET),
        MOUNT_ID,
        times,
        Duration::from_millis(100),
        &clock,
        &mut child,
        &mut ops,
    );

    assert_eq!(report.verdict, RunVerdict::CutOff);
    assert_eq!(report.detach.status, DetachStatus::Confirmed);
    assert!(report.detach.timed_out);
    assert!(!report.detach.timely);
}

#[test]
fn f98b_failed_sample_or_wait_at_trigger_kills_starts_force_checks_once_and_reports() {
    for trigger_wait_fail in [false, true] {
        let clock = new_clock();
        let times = lab_times(&clock);
        let log = Rc::new(RefCell::new(Vec::new()));
        let elapsed = Rc::new(RefCell::new(Duration::ZERO));
        let mut child = StubProcess::unreapable_child(Rc::clone(&log), Rc::clone(&elapsed));
        if trigger_wait_fail {
            child.fail_try_wait_at_call = Some(1);
        } else {
            clock.set_failing(ClockKind::Boot, true);
        }
        let mut ops = StubOps::new(&clock, Rc::clone(&log), Rc::clone(&elapsed));
        ops.push_command(CommandSpec::hung(DetachKind::ForcedLazy, 2004));

        let report = supervise_timed_parent(
            Path::new(TARGET),
            MOUNT_ID,
            times,
            RunMode::Lab.detach_wait(),
            &clock,
            &mut child,
            &mut ops,
        );

        assert_eq!(report.verdict, RunVerdict::CutOff);
        assert_eq!(exit_status(&report), 1);
        assert_eq!(report.detach.status, DetachStatus::Unconfirmed);
        assert_eq!(ops.sleeps, 0, "must not sleep after trigger failure");
        assert_eq!(
            report.detach.unreaped,
            [
                Unreaped {
                    kind: UnreapedKind::Command(DetachKind::ForcedLazy),
                    name: "umount --force --lazy (pid 2004)".into(),
                },
                Unreaped {
                    kind: UnreapedKind::Child,
                    name: "serving child (pid 1001)".into(),
                },
            ]
        );
        let mut expected = vec![Event::ChildTryWait];
        if trigger_wait_fail {
            expected.push(Event::FaultInjected);
        }
        expected.extend([
            Event::ChildKill,
            Event::MountTableRead,
            Event::SpawnDetach(DetachKind::ForcedLazy, PathBuf::from(TARGET)),
            Event::CommandTryWait(DetachKind::ForcedLazy),
            Event::ChildTryWait,
        ]);
        assert_eq!(*log.borrow(), expected);
        let diag = diagnostics(&report.detach);
        assert!(diag.contains("detach is unconfirmed"), "{diag}");
        assert!(diag.contains("umount --force --lazy (pid 2004)"), "{diag}");
        assert!(diag.contains("serving child (pid 1001)"), "{diag}");
    }
}

#[test]
fn f98b_failed_sample_or_wait_during_detach_checks_once_and_reports_at_once() {
    #[derive(Clone, Copy, Debug)]
    enum FailPoint {
        Sample,
        CommandWait,
        ChildWait,
    }

    for mode in [
        FailPoint::Sample,
        FailPoint::CommandWait,
        FailPoint::ChildWait,
    ] {
        let clock = new_clock();
        let times = custom_times(&clock, Duration::from_millis(10), Duration::from_secs(30));
        let log = Rc::new(RefCell::new(Vec::new()));
        let shared = Arc::new(Mutex::new(Vec::new()));
        let elapsed = Rc::new(RefCell::new(Duration::ZERO));
        let mut child = StubProcess::unreapable_child(Rc::clone(&log), Rc::clone(&elapsed));
        child.shared_log = Some(Arc::clone(&shared));
        let mut ops = StubOps::new(&clock, Rc::clone(&log), Rc::clone(&elapsed));
        ops.shared_log = Some(Arc::clone(&shared));
        let mut spec = CommandSpec::hung(DetachKind::ForcedLazy, 2005);
        // Sample 1: t=0; Sample 2: mark at t=10 ms; Sample 3: turn 1 of wait_cutoff_detach;
        // Sample 4: turn 2 of wait_cutoff_detach (fails right after pending polls).
        let sample_clock = FailSampleClock::new(&clock, 4).with_log(Arc::clone(&shared));
        match mode {
            FailPoint::Sample => {}
            FailPoint::CommandWait => {
                spec.fail_try_wait_at_call = Some(2);
            }
            FailPoint::ChildWait => {
                child.fail_try_wait_at_call = Some(4);
            }
        }
        ops.push_command(spec);

        let clock_ref: &dyn Clock = match mode {
            FailPoint::Sample => &sample_clock,
            FailPoint::CommandWait | FailPoint::ChildWait => &clock,
        };
        let report = supervise_timed_parent(
            Path::new(TARGET),
            MOUNT_ID,
            times,
            RunMode::Lab.detach_wait(),
            clock_ref,
            &mut child,
            &mut ops,
        );

        assert_eq!(report.verdict, RunVerdict::CutOff, "{mode:?}");
        assert_eq!(exit_status(&report), 1, "{mode:?}");
        assert_eq!(report.detach.status, DetachStatus::Unconfirmed, "{mode:?}");
        assert_eq!(ops.sleeps, 2, "{mode:?}: waited on after failure");
        assert_eq!(report.detach.notes.len(), 1, "{mode:?}: unexpected notes");
        let events = lock(&shared).clone();
        let fault_at = events
            .iter()
            .position(|e| *e == Event::FaultInjected)
            .unwrap();
        assert_eq!(
            &events[fault_at + 1..],
            [
                Event::CommandTryWait(DetachKind::ForcedLazy),
                Event::ChildTryWait,
            ],
            "{mode:?}: exact single post-fault look required"
        );
        assert_eq!(report.detach.unreaped.len(), 2, "{mode:?}");
        let diag = diagnostics(&report.detach);
        assert!(diag.contains("detach is unconfirmed"), "{mode:?}: {diag}");
        assert!(
            diag.contains("umount --force --lazy (pid 2005)"),
            "{mode:?}: {diag}"
        );
        assert!(
            diag.contains("serving child (pid 1001)"),
            "{mode:?}: {diag}"
        );
    }
}

#[test]
fn f98b_hung_force_command_stops_at_each_bound_and_names_unreaped() {
    // Bound 1: lab end cap (25 ms after mark) is shorter than 10 s awake bound.
    let clock = new_clock();
    let times = custom_times(&clock, Duration::from_millis(10), Duration::from_millis(35));
    let log = Rc::new(RefCell::new(Vec::new()));
    let elapsed = Rc::new(RefCell::new(Duration::ZERO));
    let mut child = StubProcess::unreapable_child(Rc::clone(&log), Rc::clone(&elapsed));
    let mut ops = StubOps::new(&clock, Rc::clone(&log), Rc::clone(&elapsed));
    ops.push_command(CommandSpec::hung(DetachKind::ForcedLazy, 2006));
    let start_boot = clock.boot().unwrap();

    let report = supervise_timed_parent(
        Path::new(TARGET),
        MOUNT_ID,
        times,
        RunMode::Lab.detach_wait(),
        &clock,
        &mut child,
        &mut ops,
    );

    assert_eq!(
        clock
            .boot()
            .unwrap()
            .checked_duration_since(start_boot)
            .unwrap(),
        Duration::from_millis(35)
    );
    assert_eq!(report.verdict, RunVerdict::CutOff);
    assert_eq!(exit_status(&report), 1);
    assert_eq!(report.detach.status, DetachStatus::Unconfirmed);
    assert!(report.detach.timed_out);
    assert_eq!(
        report.detach.unreaped,
        [
            Unreaped {
                kind: UnreapedKind::Command(DetachKind::ForcedLazy),
                name: "umount --force --lazy (pid 2006)".into(),
            },
            Unreaped {
                kind: UnreapedKind::Child,
                name: "serving child (pid 1001)".into(),
            },
        ]
    );
    let diag = diagnostics(&report.detach);
    assert!(diag.contains("detach is unconfirmed"), "{diag}");
    assert!(diag.contains("umount --force --lazy (pid 2006)"), "{diag}");
    assert!(diag.contains("serving child (pid 1001)"), "{diag}");

    // Bound 2: 10 s awake bound is shorter than 30 s remaining to lab end.
    let clock = new_clock();
    let times = custom_times(&clock, Duration::from_millis(10), Duration::from_secs(30));
    let log = Rc::new(RefCell::new(Vec::new()));
    let elapsed = Rc::new(RefCell::new(Duration::ZERO));
    let mut child = StubProcess::unreapable_child(Rc::clone(&log), Rc::clone(&elapsed));
    let mut ops = StubOps::new(&clock, Rc::clone(&log), Rc::clone(&elapsed));
    ops.push_command(CommandSpec::hung(DetachKind::ForcedLazy, 2007));
    let start_awake = clock.awake().unwrap();

    let report = supervise_timed_parent(
        Path::new(TARGET),
        MOUNT_ID,
        times,
        RunMode::Lab.detach_wait(),
        &clock,
        &mut child,
        &mut ops,
    );

    assert_eq!(
        clock
            .awake()
            .unwrap()
            .checked_duration_since(start_awake)
            .unwrap(),
        Duration::from_millis(10) + Duration::from_secs(10)
    );
    assert_eq!(report.verdict, RunVerdict::CutOff);
    assert_eq!(report.detach.status, DetachStatus::Unconfirmed);
    assert_eq!(
        report.detach.unreaped[0].name,
        "umount --force --lazy (pid 2007)"
    );
    assert_eq!(report.detach.unreaped[1].name, "serving child (pid 1001)");
}

#[test]
fn f98c_clean_exit_before_mark_succeeds_with_ordinary_or_timely_lazy_detach() {
    // Subcase 1: ordinary umount succeeds in time -> lazy is not run.
    let clock = new_clock();
    let times = lab_times(&clock);
    let log = Rc::new(RefCell::new(Vec::new()));
    let elapsed = Rc::new(RefCell::new(Duration::ZERO));
    let mut child = StubProcess::child_exits_after(
        Rc::clone(&log),
        Rc::clone(&elapsed),
        Duration::from_millis(20),
        ChildEnd::Success,
    );
    let mut ops = StubOps::new(&clock, Rc::clone(&log), Rc::clone(&elapsed));
    ops.push_command(CommandSpec::exits(
        DetachKind::Ordinary,
        Duration::from_millis(10),
        true,
    ));

    let report = supervise_timed_parent(
        Path::new(TARGET),
        MOUNT_ID,
        times,
        RunMode::Lab.detach_wait(),
        &clock,
        &mut child,
        &mut ops,
    );

    assert_eq!(report.verdict, RunVerdict::Good);
    assert_eq!(exit_status(&report), 0);
    assert_eq!(report.detach.status, DetachStatus::Confirmed);
    assert!(report.detach.timely);
    assert!(!report.detach.timed_out);
    assert_eq!(report.detach.unreaped, []);
    assert_eq!(diagnostics(&report.detach), "");

    // Subcase 2: ordinary umount exits nonzero (Failure) in time; lazy succeeds before end.
    let clock = new_clock();
    let times = lab_times(&clock);
    let log = Rc::new(RefCell::new(Vec::new()));
    let elapsed = Rc::new(RefCell::new(Duration::ZERO));
    let mut child = StubProcess::child_exits_after(
        Rc::clone(&log),
        Rc::clone(&elapsed),
        Duration::from_millis(20),
        ChildEnd::Success,
    );
    let mut ops = StubOps::new(&clock, Rc::clone(&log), Rc::clone(&elapsed));
    ops.push_command(CommandSpec::exits_with(
        DetachKind::Ordinary,
        Duration::from_millis(10),
        ChildEnd::Failure,
        false,
    ));
    ops.push_command(CommandSpec::exits(
        DetachKind::Lazy,
        Duration::from_millis(10),
        true,
    ));

    let report = supervise_timed_parent(
        Path::new(TARGET),
        MOUNT_ID,
        times,
        RunMode::Lab.detach_wait(),
        &clock,
        &mut child,
        &mut ops,
    );

    assert_eq!(report.verdict, RunVerdict::Good);
    assert_eq!(exit_status(&report), 0);
    assert_eq!(report.detach.status, DetachStatus::Confirmed);
    assert!(report.detach.timely);
    assert!(!report.detach.timed_out);
    assert_eq!(report.detach.unreaped, []);
    let spawns: Vec<_> = log
        .borrow()
        .iter()
        .filter_map(|e| match e {
            Event::SpawnDetach(kind, _) => Some(*kind),
            _ => None,
        })
        .collect();
    assert_eq!(spawns, [DetachKind::Ordinary, DetachKind::Lazy]);
}

#[test]
fn f98c_ordinary_umount_timeout_fails_and_names_unreaped_even_if_lazy_succeeds() {
    let clock = new_clock();
    let times = lab_times(&clock);
    let log = Rc::new(RefCell::new(Vec::new()));
    let elapsed = Rc::new(RefCell::new(Duration::ZERO));
    let mut child = StubProcess::child_exits_after(
        Rc::clone(&log),
        Rc::clone(&elapsed),
        Duration::from_millis(10),
        ChildEnd::Success,
    );
    let mut ops = StubOps::new(&clock, Rc::clone(&log), Rc::clone(&elapsed));
    ops.push_command(CommandSpec::hung(DetachKind::Ordinary, 3001));
    ops.push_command(CommandSpec::exits(
        DetachKind::Lazy,
        Duration::from_millis(10),
        true,
    ));
    // 21 ms leaves a final 1 ms slice shorter than one 10 ms poll step.
    let wait = Duration::from_millis(21);

    let report = supervise_timed_parent(
        Path::new(TARGET),
        MOUNT_ID,
        times,
        wait,
        &clock,
        &mut child,
        &mut ops,
    );

    assert_eq!(report.verdict, RunVerdict::Failed);
    assert_eq!(exit_status(&report), 1);
    assert_eq!(report.detach.status, DetachStatus::Confirmed);
    assert!(report.detach.timed_out);
    assert_eq!(
        report.detach.unreaped,
        [Unreaped {
            kind: UnreapedKind::Command(DetachKind::Ordinary),
            name: "umount (pid 3001)".into(),
        }]
    );
    let events = log.borrow();
    let spawn_pos = events
        .iter()
        .position(|event| matches!(event, Event::SpawnDetach(DetachKind::Ordinary, _)))
        .expect("ordinary detach spawn");
    let kill_pos = events
        .iter()
        .position(|event| matches!(event, Event::CommandKill(DetachKind::Ordinary)))
        .expect("ordinary detach kill");
    let ordinary_sleeps: Vec<Duration> = events[spawn_pos..kill_pos]
        .iter()
        .filter_map(|event| match event {
            Event::Sleep(step) => Some(*step),
            _ => None,
        })
        .collect();
    assert_eq!(
        ordinary_sleeps,
        [
            Duration::from_millis(10),
            Duration::from_millis(10),
            Duration::from_millis(1),
        ]
    );
    assert_eq!(ordinary_sleeps.into_iter().sum::<Duration>(), wait);
    let diag = diagnostics(&report.detach);
    assert!(diag.contains("detach timed out"), "{diag}");
    assert!(diag.contains("umount (pid 3001)"), "{diag}");
}

#[test]
fn f98c_late_ordinary_completion_after_budget_still_latches_timeout() {
    let clock = new_clock();
    let times = lab_times(&clock);
    let log = Rc::new(RefCell::new(Vec::new()));
    let elapsed = Rc::new(RefCell::new(Duration::ZERO));
    let mut child = StubProcess::child_exits_after(
        Rc::clone(&log),
        Rc::clone(&elapsed),
        Duration::from_millis(10),
        ChildEnd::Success,
    );
    let mut ops = StubOps::new(&clock, Rc::clone(&log), Rc::clone(&elapsed));
    // Spawn + execution takes the full 10 s awake budget before completion is polled.
    let mut spec = CommandSpec::exits(DetachKind::Ordinary, Duration::ZERO, true);
    spec.spawn_cost = RunMode::Lab.detach_wait();
    ops.push_command(spec);

    let report = supervise_timed_parent(
        Path::new(TARGET),
        MOUNT_ID,
        times,
        RunMode::Lab.detach_wait(),
        &clock,
        &mut child,
        &mut ops,
    );

    assert_eq!(report.verdict, RunVerdict::Failed);
    assert_eq!(exit_status(&report), 1);
    assert_eq!(report.detach.status, DetachStatus::Confirmed);
    assert!(report.detach.timed_out);
    assert!(!report.detach.timely);
    assert_eq!(report.detach.unreaped, []);
    let diag = diagnostics(&report.detach);
    assert!(diag.contains("detach timed out"), "{diag}");
}

#[test]
fn f98c_ordinary_detach_finishes_under_awake_budget_when_clock_fails_or_regresses() {
    // Subcase 1: boot clock fails during ordinary detach -> umount + umount -l still complete,
    // mount is absent, timely is false, verdict is Failed.
    let clock = new_clock();
    let times = lab_times(&clock);
    let log = Rc::new(RefCell::new(Vec::new()));
    let elapsed = Rc::new(RefCell::new(Duration::ZERO));
    let mut child = StubProcess::child_exits_after(
        Rc::clone(&log),
        Rc::clone(&elapsed),
        Duration::from_millis(10),
        ChildEnd::Success,
    );
    let mut ops = StubOps::new(&clock, Rc::clone(&log), Rc::clone(&elapsed));
    ops.push_command(CommandSpec::exits_with(
        DetachKind::Ordinary,
        Duration::from_millis(20),
        ChildEnd::Failure,
        false,
    ));
    ops.push_command(CommandSpec::exits(
        DetachKind::Lazy,
        Duration::from_millis(20),
        true,
    ));
    ops.on_sleep(|count, step, clock, _, _| {
        clock.advance(step).unwrap();
        if count == 2 {
            clock.set_failing(ClockKind::Boot, true);
        }
    });

    let report = supervise_timed_parent(
        Path::new(TARGET),
        MOUNT_ID,
        times,
        Duration::from_millis(100),
        &clock,
        &mut child,
        &mut ops,
    );

    assert_eq!(report.verdict, RunVerdict::Failed);
    assert_eq!(exit_status(&report), 1);
    assert_eq!(report.detach.status, DetachStatus::Confirmed);
    assert!(!report.detach.timely);
    assert!(!report.detach.timed_out);
    assert_eq!(report.detach.unreaped, []);
    assert_single_ordinary_clock_error(&report.detach);

    // Subcase 2: hung ordinary umount with failing clock still bounds at wait budget and runs lazy.
    let clock = new_clock();
    let end = BootDeadline::after(clock.boot().unwrap(), Duration::from_secs(30)).unwrap();
    clock.set_failing(ClockKind::Boot, true);
    let log = Rc::new(RefCell::new(Vec::new()));
    let elapsed = Rc::new(RefCell::new(Duration::ZERO));
    let mut ops = StubOps::new(&clock, Rc::clone(&log), Rc::clone(&elapsed));
    ops.push_command(CommandSpec::hung(DetachKind::Ordinary, 3002));
    ops.push_command(CommandSpec::exits(
        DetachKind::Lazy,
        Duration::from_millis(20),
        true,
    ));

    let detach = run_ordinary_detach(
        Path::new(TARGET),
        MOUNT_ID,
        end,
        Duration::from_millis(50),
        &clock,
        &mut ops,
    );

    assert_eq!(detach.status, DetachStatus::Confirmed);
    assert!(detach.timed_out);
    assert!(!detach.timely);
    assert_eq!(
        detach.unreaped,
        [Unreaped {
            kind: UnreapedKind::Command(DetachKind::Ordinary),
            name: "umount (pid 3002)".into(),
        }]
    );
    assert_single_ordinary_clock_error(&detach);
}

#[track_caller]
fn assert_single_ordinary_clock_error(detach: &DetachOutcome) {
    let diag = diagnostics(detach);
    assert!(
        diag.contains("clock sample failed during detach:"),
        "ordinary cleanup must keep the first clock error in notes: {diag}"
    );
    assert_eq!(
        detach
            .notes
            .iter()
            .filter(|note| note.starts_with("clock sample failed during detach:"))
            .count(),
        1,
        "first clock error must be recorded once: {:?}",
        detach.notes
    );
}

#[test]
fn f98c_ordinary_try_wait_failure_names_command_and_falls_back_to_lazy() {
    let clock = new_clock();
    let times = lab_times(&clock);
    let log = Rc::new(RefCell::new(Vec::new()));
    let elapsed = Rc::new(RefCell::new(Duration::ZERO));
    let mut child = StubProcess::child_exits_after(
        Rc::clone(&log),
        Rc::clone(&elapsed),
        Duration::from_millis(10),
        ChildEnd::Success,
    );
    let mut ops = StubOps::new(&clock, Rc::clone(&log), Rc::clone(&elapsed));
    let mut ordinary = CommandSpec::hung(DetachKind::Ordinary, 3003);
    ordinary.fail_try_wait_at_call = Some(1);
    ops.push_command(ordinary);
    ops.push_command(CommandSpec::exits(
        DetachKind::Lazy,
        Duration::from_millis(10),
        true,
    ));

    let report = supervise_timed_parent(
        Path::new(TARGET),
        MOUNT_ID,
        times,
        RunMode::Lab.detach_wait(),
        &clock,
        &mut child,
        &mut ops,
    );

    assert_eq!(report.verdict, RunVerdict::Failed);
    assert_eq!(exit_status(&report), 1);
    assert_eq!(report.detach.status, DetachStatus::Confirmed);
    assert_eq!(
        report.detach.unreaped,
        [Unreaped {
            kind: UnreapedKind::Command(DetachKind::Ordinary),
            name: "umount (pid 3003)".into(),
        }]
    );
    let diag = diagnostics(&report.detach);
    assert!(diag.contains("umount (pid 3003)"), "{diag}");
}

#[test]
fn f98c_late_exit_and_early_helper_failure_fail_despite_timely_detach() {
    // Subcase 1: child exits cleanly, but observed after mark (suspend crossed mark before end).
    let clock = new_clock();
    let times = lab_times(&clock);
    let log = Rc::new(RefCell::new(Vec::new()));
    let elapsed = Rc::new(RefCell::new(Duration::ZERO));
    let mut child = StubProcess::child_exits_after(
        Rc::clone(&log),
        Rc::clone(&elapsed),
        Duration::from_millis(10),
        ChildEnd::Success,
    );
    let mut ops = StubOps::new(&clock, Rc::clone(&log), Rc::clone(&elapsed));
    ops.push_command(CommandSpec::exits(
        DetachKind::Ordinary,
        Duration::from_millis(10),
        true,
    ));
    ops.on_sleep(|count, step, clock, _, _| {
        if count == 1 {
            clock.suspend(Duration::from_secs(95)).unwrap();
        } else {
            clock.advance(step).unwrap();
        }
    });

    let report = supervise_timed_parent(
        Path::new(TARGET),
        MOUNT_ID,
        times,
        RunMode::Lab.detach_wait(),
        &clock,
        &mut child,
        &mut ops,
    );

    assert_eq!(report.verdict, RunVerdict::Failed);
    assert_eq!(exit_status(&report), 1);
    assert_eq!(report.detach.status, DetachStatus::Confirmed);
    assert!(report.detach.timely);

    // Subcase 2: early helper failure (non-zero exit before mark) with timely detach.
    let clock = new_clock();
    let times = lab_times(&clock);
    let log = Rc::new(RefCell::new(Vec::new()));
    let elapsed = Rc::new(RefCell::new(Duration::ZERO));
    let mut child = StubProcess::child_exits_after(
        Rc::clone(&log),
        Rc::clone(&elapsed),
        Duration::from_millis(10),
        ChildEnd::Failure,
    );
    let mut ops = StubOps::new(&clock, Rc::clone(&log), Rc::clone(&elapsed));
    ops.push_command(CommandSpec::exits(
        DetachKind::Ordinary,
        Duration::from_millis(10),
        true,
    ));

    let report = supervise_timed_parent(
        Path::new(TARGET),
        MOUNT_ID,
        times,
        RunMode::Lab.detach_wait(),
        &clock,
        &mut child,
        &mut ops,
    );

    assert_eq!(report.verdict, RunVerdict::Failed);
    assert_eq!(exit_status(&report), 1);
    assert_eq!(report.detach.status, DetachStatus::Confirmed);
    assert!(report.detach.timely);
}

#[test]
fn f98c_child_abort_reports_cut_off_and_unproved_detach_fails() {
    // Subcase 1: child abort reports CutOff (exit status 1).
    let clock = new_clock();
    let times = lab_times(&clock);
    let log = Rc::new(RefCell::new(Vec::new()));
    let elapsed = Rc::new(RefCell::new(Duration::ZERO));
    let mut child = StubProcess::child_exits_after(
        Rc::clone(&log),
        Rc::clone(&elapsed),
        Duration::from_millis(10),
        ChildEnd::Aborted,
    );
    let mut ops = StubOps::new(&clock, Rc::clone(&log), Rc::clone(&elapsed));
    ops.push_command(CommandSpec::exits(
        DetachKind::Ordinary,
        Duration::from_millis(10),
        true,
    ));

    let report = supervise_timed_parent(
        Path::new(TARGET),
        MOUNT_ID,
        times,
        RunMode::Lab.detach_wait(),
        &clock,
        &mut child,
        &mut ops,
    );

    assert_eq!(report.verdict, RunVerdict::CutOff);
    assert_eq!(exit_status(&report), 1);
    assert_eq!(report.detach.status, DetachStatus::Confirmed);

    // Subcase 2: mount still present after both ordinary and lazy detach -> Failed, unconfirmed.
    let clock = new_clock();
    let times = lab_times(&clock);
    let log = Rc::new(RefCell::new(Vec::new()));
    let elapsed = Rc::new(RefCell::new(Duration::ZERO));
    let mut child = StubProcess::child_exits_after(
        Rc::clone(&log),
        Rc::clone(&elapsed),
        Duration::from_millis(10),
        ChildEnd::Success,
    );
    let mut ops = StubOps::new(&clock, Rc::clone(&log), Rc::clone(&elapsed));
    ops.push_command(CommandSpec::exits(
        DetachKind::Ordinary,
        Duration::from_millis(10),
        false,
    ));
    ops.push_command(CommandSpec::exits(
        DetachKind::Lazy,
        Duration::from_millis(10),
        false,
    ));

    let report = supervise_timed_parent(
        Path::new(TARGET),
        MOUNT_ID,
        times,
        RunMode::Lab.detach_wait(),
        &clock,
        &mut child,
        &mut ops,
    );

    assert_eq!(report.verdict, RunVerdict::Failed);
    assert_eq!(exit_status(&report), 1);
    assert_eq!(report.detach.status, DetachStatus::Unconfirmed);
    let diag = diagnostics(&report.detach);
    assert!(diag.contains("detach is unconfirmed"), "{diag}");

    // Subcase 3: ordinary detach finishes after lab end -> unproved before end -> Failed.
    let clock = new_clock();
    let times = custom_times(&clock, Duration::from_millis(20), Duration::from_millis(30));
    let log = Rc::new(RefCell::new(Vec::new()));
    let elapsed = Rc::new(RefCell::new(Duration::ZERO));
    let mut child = StubProcess::child_exits_after(
        Rc::clone(&log),
        Rc::clone(&elapsed),
        Duration::from_millis(10),
        ChildEnd::Success,
    );
    let mut ops = StubOps::new(&clock, Rc::clone(&log), Rc::clone(&elapsed));
    ops.push_command(CommandSpec::exits(
        DetachKind::Ordinary,
        Duration::from_millis(30),
        true,
    ));

    let report = supervise_timed_parent(
        Path::new(TARGET),
        MOUNT_ID,
        times,
        RunMode::Lab.detach_wait(),
        &clock,
        &mut child,
        &mut ops,
    );

    assert_eq!(report.verdict, RunVerdict::Failed);
    assert_eq!(exit_status(&report), 1);
    assert_eq!(report.detach.status, DetachStatus::Confirmed);
    assert!(!report.detach.timely);
    let diag = diagnostics(&report.detach);
    assert!(
        diag.contains("detach was not proved before the run end"),
        "{diag}"
    );
}

#[test]
fn f98d_replaced_mount_id_refuses_detach() {
    for (replacement, cutoff) in [
        (vec![TableRow::ironafs(MOUNT_ID + 1, TARGET)], true),
        (
            vec![
                TableRow::ironafs(MOUNT_ID, TARGET),
                TableRow::tmpfs(MOUNT_ID + 1, ROOT_ID, TARGET),
            ],
            true,
        ),
        (vec![TableRow::ironafs(MOUNT_ID + 1, TARGET)], false),
    ] {
        let clock = new_clock();
        let times = custom_times(&clock, Duration::from_millis(20), Duration::from_secs(30));
        let log = Rc::new(RefCell::new(Vec::new()));
        let elapsed = Rc::new(RefCell::new(Duration::ZERO));
        let mut child = if cutoff {
            StubProcess::unreapable_child(Rc::clone(&log), Rc::clone(&elapsed))
        } else {
            StubProcess::child_exits_after(
                Rc::clone(&log),
                Rc::clone(&elapsed),
                Duration::from_millis(10),
                ChildEnd::Success,
            )
        };
        let mut ops = StubOps::new(&clock, Rc::clone(&log), Rc::clone(&elapsed)).with_sibling();
        ops.on_sleep(move |count, step, clock, rows, _| {
            clock.advance(step).unwrap();
            if count == 1 {
                rows.retain(|row| row.path != TARGET);
                rows.extend(replacement.clone());
            }
        });

        let report = supervise_timed_parent(
            Path::new(TARGET),
            MOUNT_ID,
            times,
            RunMode::Lab.detach_wait(),
            &clock,
            &mut child,
            &mut ops,
        );

        assert_eq!(
            report.verdict,
            if cutoff {
                RunVerdict::CutOff
            } else {
                RunVerdict::Failed
            }
        );
        assert_eq!(exit_status(&report), 1);
        assert_eq!(report.detach.status, DetachStatus::Refused);
        assert!(
            !log.borrow()
                .iter()
                .any(|e| matches!(e, Event::SpawnDetach(_, _))),
            "must not start umount when mount ID changed"
        );
        assert!(
            ops.rows
                .borrow()
                .iter()
                .any(|row| row.id == SIBLING_ID && row.path == SIBLING)
        );
        let diag = diagnostics(&report.detach);
        assert!(diag.contains("detach refused and is unconfirmed"), "{diag}");
    }
}

#[test]
fn f98d_moved_mount_id_refuses_detach_and_names_path() {
    for cutoff in [true, false] {
        let clock = new_clock();
        let times = custom_times(&clock, Duration::from_millis(20), Duration::from_secs(30));
        let log = Rc::new(RefCell::new(Vec::new()));
        let elapsed = Rc::new(RefCell::new(Duration::ZERO));
        let mut child = if cutoff {
            StubProcess::unreapable_child(Rc::clone(&log), Rc::clone(&elapsed))
        } else {
            StubProcess::child_exits_after(
                Rc::clone(&log),
                Rc::clone(&elapsed),
                Duration::from_millis(10),
                ChildEnd::Success,
            )
        };
        let mut ops = StubOps::new(&clock, Rc::clone(&log), Rc::clone(&elapsed)).with_sibling();
        ops.on_sleep(|count, step, clock, rows, _| {
            clock.advance(step).unwrap();
            if count == 1 {
                for row in rows.iter_mut() {
                    if row.id == MOUNT_ID {
                        row.path = MOVED.into();
                    }
                }
            }
        });

        let report = supervise_timed_parent(
            Path::new(TARGET),
            MOUNT_ID,
            times,
            RunMode::Lab.detach_wait(),
            &clock,
            &mut child,
            &mut ops,
        );

        assert_eq!(
            report.verdict,
            if cutoff {
                RunVerdict::CutOff
            } else {
                RunVerdict::Failed
            }
        );
        assert_eq!(report.detach.status, DetachStatus::Refused);
        assert!(
            !log.borrow()
                .iter()
                .any(|e| matches!(e, Event::SpawnDetach(_, _))),
            "must not spawn umount when recorded ID moved"
        );
        let diag = diagnostics(&report.detach);
        assert!(diag.contains(MOVED), "must name moved path: {diag}");
        assert!(diag.contains("detach refused and is unconfirmed"), "{diag}");
    }
}

#[test]
fn f98d_child_mount_below_recorded_id_refuses_detach() {
    for cutoff in [true, false] {
        let clock = new_clock();
        let times = custom_times(&clock, Duration::from_millis(20), Duration::from_secs(30));
        let log = Rc::new(RefCell::new(Vec::new()));
        let elapsed = Rc::new(RefCell::new(Duration::ZERO));
        let mut child = if cutoff {
            StubProcess::unreapable_child(Rc::clone(&log), Rc::clone(&elapsed))
        } else {
            StubProcess::child_exits_after(
                Rc::clone(&log),
                Rc::clone(&elapsed),
                Duration::from_millis(10),
                ChildEnd::Success,
            )
        };
        let mut ops = StubOps::new(&clock, Rc::clone(&log), Rc::clone(&elapsed)).with_sibling();
        ops.rows
            .borrow_mut()
            .push(TableRow::tmpfs(200, MOUNT_ID, CHILD_SUB));

        let report = supervise_timed_parent(
            Path::new(TARGET),
            MOUNT_ID,
            times,
            RunMode::Lab.detach_wait(),
            &clock,
            &mut child,
            &mut ops,
        );

        assert_eq!(
            report.verdict,
            if cutoff {
                RunVerdict::CutOff
            } else {
                RunVerdict::Failed
            }
        );
        assert_eq!(report.detach.status, DetachStatus::Refused);
        assert!(
            !log.borrow()
                .iter()
                .any(|e| matches!(e, Event::SpawnDetach(_, _))),
            "must refuse before any detach command when child mount exists"
        );
        let diag = diagnostics(&report.detach);
        assert!(diag.contains(CHILD_SUB), "must name child mount: {diag}");
        assert!(diag.contains("detach refused and is unconfirmed"), "{diag}");
    }
}

#[test]
fn f98d_original_mount_id_detaches_only_its_own_target_path() {
    for cutoff in [true, false] {
        let clock = new_clock();
        let times = custom_times(&clock, Duration::from_millis(20), Duration::from_secs(30));
        let log = Rc::new(RefCell::new(Vec::new()));
        let elapsed = Rc::new(RefCell::new(Duration::ZERO));
        let mut child = if cutoff {
            StubProcess::unreapable_child(Rc::clone(&log), Rc::clone(&elapsed))
        } else {
            StubProcess::child_exits_after(
                Rc::clone(&log),
                Rc::clone(&elapsed),
                Duration::from_millis(10),
                ChildEnd::Success,
            )
        };
        let mut ops = StubOps::new(&clock, Rc::clone(&log), Rc::clone(&elapsed)).with_sibling();
        let expected_kind = if cutoff {
            DetachKind::ForcedLazy
        } else {
            DetachKind::Ordinary
        };
        ops.push_command(CommandSpec::exits(
            expected_kind,
            Duration::from_millis(10),
            true,
        ));

        let report = supervise_timed_parent(
            Path::new(TARGET),
            MOUNT_ID,
            times,
            RunMode::Lab.detach_wait(),
            &clock,
            &mut child,
            &mut ops,
        );

        assert_eq!(report.detach.status, DetachStatus::Confirmed);
        let spawned_targets: Vec<_> = log
            .borrow()
            .iter()
            .filter_map(|e| match e {
                Event::SpawnDetach(kind, path) => Some((*kind, path.clone())),
                _ => None,
            })
            .collect();
        assert_eq!(spawned_targets, [(expected_kind, PathBuf::from(TARGET))]);
        assert!(
            !ops.rows.borrow().iter().any(|row| row.id == MOUNT_ID),
            "recorded mount must be absent"
        );
        assert!(
            ops.rows
                .borrow()
                .iter()
                .any(|row| row.id == SIBLING_ID && row.path == SIBLING),
            "sibling mount must stay untouched"
        );
    }
}

#[test]
fn post_mount_identify_failure_names_target_and_reports_unconfirmed() {
    let target = Path::new(TARGET);
    let good = format_table(&[TableRow::root(), TableRow::ironafs(MOUNT_ID, TARGET)]);
    let mut out = Vec::new();
    assert_eq!(
        identify_new_mount(Ok(good), target, &mut out).unwrap(),
        MOUNT_ID
    );
    assert_eq!(out, [] as [u8; 0]);

    let empty = format_table(&[TableRow::root()]);
    let wrong = format_table(&[TableRow::root(), TableRow::tmpfs(55, ROOT_ID, TARGET)]);
    for (label, table, expected_kind) in [
        (
            "read error (EMFILE)",
            Err(io::Error::from_raw_os_error(24)),
            io::ErrorKind::Other,
        ),
        (
            "malformed table",
            Ok(b"bad line\n".to_vec()),
            io::ErrorKind::InvalidData,
        ),
        ("mount missing", Ok(empty), io::ErrorKind::Other),
        ("other mount at target", Ok(wrong), io::ErrorKind::Other),
    ] {
        let mut out = Vec::new();
        let error = identify_new_mount(table, target, &mut out).unwrap_err();
        if label == "read error (EMFILE)" {
            assert_eq!(error.raw_os_error(), Some(24));
        } else {
            assert_eq!(error.kind(), expected_kind, "{label}: {error}");
        }
        let diag = String::from_utf8(out).unwrap();
        assert!(diag.contains(TARGET), "{label}: must name target: {diag}");
        assert!(
            diag.contains("detach is unconfirmed"),
            "{label}: must report unconfirmed detach: {diag}"
        );
    }
}

#[test]
fn f98c_ordinary_completion_crossing_budget_inside_poll_latches_timeout() {
    let clock = new_clock();
    let times = lab_times(&clock);
    let log = Rc::new(RefCell::new(Vec::new()));
    let elapsed = Rc::new(RefCell::new(Duration::ZERO));
    let mut child = StubProcess::child_exits_after(
        Rc::clone(&log),
        Rc::clone(&elapsed),
        Duration::from_millis(10),
        ChildEnd::Success,
    );
    let mut ops = StubOps::new(&clock, Rc::clone(&log), Rc::clone(&elapsed));
    // Pre-poll sample is 1 ms short of the 10 s awake budget; clock crosses 10 s
    // *inside* command.try_wait() just as umount finishes.
    let mut spec = CommandSpec::exits(DetachKind::Ordinary, Duration::ZERO, true);
    spec.spawn_cost = RunMode::Lab
        .detach_wait()
        .checked_sub(Duration::from_millis(1))
        .unwrap();
    spec.advance_on_try_wait = Some((1, Duration::from_millis(5)));
    ops.push_command(spec);

    let report = supervise_timed_parent(
        Path::new(TARGET),
        MOUNT_ID,
        times,
        RunMode::Lab.detach_wait(),
        &clock,
        &mut child,
        &mut ops,
    );

    assert_eq!(report.verdict, RunVerdict::Failed);
    assert_eq!(exit_status(&report), 1);
    assert_eq!(report.detach.status, DetachStatus::Confirmed);
    assert!(report.detach.timed_out);
    assert!(!report.detach.timely);
    assert_eq!(report.detach.unreaped, []);
    let diag = diagnostics(&report.detach);
    assert!(diag.contains("detach timed out"), "{diag}");
}

#[test]
fn f98c_ordinary_poll_error_after_budget_still_latches_timeout() {
    let clock = new_clock();
    let times = lab_times(&clock);
    let log = Rc::new(RefCell::new(Vec::new()));
    let elapsed = Rc::new(RefCell::new(Duration::ZERO));
    let mut child = StubProcess::child_exits_after(
        Rc::clone(&log),
        Rc::clone(&elapsed),
        Duration::from_millis(10),
        ChildEnd::Success,
    );
    let mut ops = StubOps::new(&clock, Rc::clone(&log), Rc::clone(&elapsed));
    let mut ordinary = CommandSpec::hung(DetachKind::Ordinary, 3101);
    ordinary.spawn_cost = RunMode::Lab.detach_wait();
    ordinary.fail_try_wait_at_call = Some(1);
    ops.push_command(ordinary);
    ops.push_command(CommandSpec::exits(
        DetachKind::Lazy,
        Duration::from_millis(10),
        true,
    ));

    let report = supervise_timed_parent(
        Path::new(TARGET),
        MOUNT_ID,
        times,
        RunMode::Lab.detach_wait(),
        &clock,
        &mut child,
        &mut ops,
    );

    assert_eq!(report.verdict, RunVerdict::Failed);
    assert_eq!(report.detach.status, DetachStatus::Confirmed);
    assert!(
        report.detach.timed_out,
        "expired budget must be latched before inspecting a poll error"
    );
    assert!(!report.detach.timely);
    assert_eq!(
        report.detach.unreaped,
        [Unreaped {
            kind: UnreapedKind::Command(DetachKind::Ordinary),
            name: "umount (pid 3101)".into(),
        }]
    );
}

#[test]
fn f98b_cutoff_completion_or_proof_crossing_bound_inside_poll_or_table_latches_timeout() {
    // Subcase 1: pre-poll sample is inside the awake bound, but clock crosses
    // the 10 s bound *inside* command.try_wait().
    let clock = new_clock();
    let times = lab_times(&clock);
    let log = Rc::new(RefCell::new(Vec::new()));
    let elapsed = Rc::new(RefCell::new(Duration::ZERO));
    let mut child = StubProcess::unreapable_child(Rc::clone(&log), Rc::clone(&elapsed));
    let mut ops = StubOps::new(&clock, Rc::clone(&log), Rc::clone(&elapsed));
    let mut spec = CommandSpec::exits(DetachKind::ForcedLazy, Duration::ZERO, true);
    spec.spawn_cost = RunMode::Lab
        .detach_wait()
        .checked_sub(Duration::from_millis(1))
        .unwrap();
    spec.advance_on_try_wait = Some((1, Duration::from_millis(5)));
    ops.push_command(spec);

    let report = supervise_timed_parent(
        Path::new(TARGET),
        MOUNT_ID,
        times,
        RunMode::Lab.detach_wait(),
        &clock,
        &mut child,
        &mut ops,
    );

    assert_eq!(report.verdict, RunVerdict::CutOff);
    assert_eq!(report.detach.status, DetachStatus::Confirmed);
    assert!(report.detach.timed_out);
    assert!(!report.detach.timely);
    let diag = diagnostics(&report.detach);
    assert!(diag.contains("detach timed out"), "{diag}");
    assert!(
        !diag.contains("detach was not proved before the run end"),
        "awake timeout before boot end must not report missing boot proof: {diag}"
    );
    assert!(!diag.contains("detach is unconfirmed"), "{diag}");

    // Subcase 2: command.try_wait() finishes in time, then clock crosses the
    // bound *inside* the mount_table() confirmation read.
    let clock = new_clock();
    let times = lab_times(&clock);
    let log = Rc::new(RefCell::new(Vec::new()));
    let elapsed = Rc::new(RefCell::new(Duration::ZERO));
    let mut child = StubProcess::unreapable_child(Rc::clone(&log), Rc::clone(&elapsed));
    let mut ops = StubOps::new(&clock, Rc::clone(&log), Rc::clone(&elapsed));
    let mut spec = CommandSpec::exits(DetachKind::ForcedLazy, Duration::ZERO, true);
    spec.spawn_cost = RunMode::Lab
        .detach_wait()
        .checked_sub(Duration::from_millis(1))
        .unwrap();
    ops.push_command(spec);
    // Read 1 authorizes detach; read 2 confirms mount absent and crosses the bound.
    ops.advance_on_table_read = Some((2, Duration::from_millis(5)));

    let report = supervise_timed_parent(
        Path::new(TARGET),
        MOUNT_ID,
        times,
        RunMode::Lab.detach_wait(),
        &clock,
        &mut child,
        &mut ops,
    );

    assert_eq!(report.verdict, RunVerdict::CutOff);
    assert_eq!(report.detach.status, DetachStatus::Confirmed);
    assert!(
        report.detach.timed_out,
        "proof crossing the bound inside mount_table() must latch timeout"
    );
    assert!(!report.detach.timely);
}

#[test]
fn f98b_cutoff_poll_error_and_pre_spawn_table_read_latch_timeout() {
    // Subcase 1: bound already passed before command.try_wait() returns Err.
    let clock = new_clock();
    let times = lab_times(&clock);
    let log = Rc::new(RefCell::new(Vec::new()));
    let elapsed = Rc::new(RefCell::new(Duration::ZERO));
    let mut child = StubProcess::unreapable_child(Rc::clone(&log), Rc::clone(&elapsed));
    let mut ops = StubOps::new(&clock, Rc::clone(&log), Rc::clone(&elapsed));
    let mut spec = CommandSpec::hung(DetachKind::ForcedLazy, 2101);
    spec.spawn_cost = RunMode::Lab.detach_wait();
    spec.fail_try_wait_at_call = Some(1);
    ops.push_command(spec);

    let report = supervise_timed_parent(
        Path::new(TARGET),
        MOUNT_ID,
        times,
        RunMode::Lab.detach_wait(),
        &clock,
        &mut child,
        &mut ops,
    );

    assert_eq!(report.verdict, RunVerdict::CutOff);
    assert!(
        report.detach.timed_out,
        "known bound must be latched even when try_wait errors"
    );
    assert!(!report.detach.timely);

    // Subcase 2: mount already absent on pre-spawn table read, which crosses
    // the bound before proving absence.
    let clock = new_clock();
    let times = custom_times(&clock, Duration::from_millis(20), Duration::from_secs(30));
    let log = Rc::new(RefCell::new(Vec::new()));
    let elapsed = Rc::new(RefCell::new(Duration::ZERO));
    let mut child = StubProcess::unreapable_child(Rc::clone(&log), Rc::clone(&elapsed));
    let mut ops = StubOps::new(&clock, Rc::clone(&log), Rc::clone(&elapsed));
    ops.rows.borrow_mut().retain(|row| row.id != MOUNT_ID);
    ops.advance_on_table_read = Some((1, RunMode::Lab.detach_wait()));

    let report = supervise_timed_parent(
        Path::new(TARGET),
        MOUNT_ID,
        times,
        RunMode::Lab.detach_wait(),
        &clock,
        &mut child,
        &mut ops,
    );

    assert_eq!(report.verdict, RunVerdict::CutOff);
    assert_eq!(report.detach.status, DetachStatus::Confirmed);
    assert!(report.detach.timed_out);
    assert!(!report.detach.timely);
}

#[test]
fn f98c_transient_clock_failure_does_not_double_charge_awake_budget() {
    let clock = new_clock();
    let times = RunTimes::new(&clock, RunMode::Models).unwrap();
    let log = Rc::new(RefCell::new(Vec::new()));
    let elapsed = Rc::new(RefCell::new(Duration::ZERO));
    let mut child = StubProcess::child_exits_after(
        Rc::clone(&log),
        Rc::clone(&elapsed),
        Duration::from_millis(10),
        ChildEnd::Success,
    );
    let mut ops = StubOps::new(&clock, Rc::clone(&log), Rc::clone(&elapsed));
    // Models detach_wait is 750 ms; ordinary umount finishes at 700 ms while
    // every odd poll suffers a transient boot-clock read failure. Per-round
    // double-charging would spend ~1050 ms and kill umount early.
    ops.push_command(CommandSpec::exits(
        DetachKind::Ordinary,
        Duration::from_millis(700),
        true,
    ));
    ops.on_sleep(|count, step, clock, _, _| {
        clock.advance(step).unwrap();
        // Leave clock healthy when umount finishes at sleep ~71.
        let fail = (2..=68).contains(&count) && count % 2 == 0;
        clock.set_failing(ClockKind::Boot, fail);
    });

    let report = supervise_timed_parent(
        Path::new(TARGET),
        MOUNT_ID,
        times,
        RunMode::Models.detach_wait(),
        &clock,
        &mut child,
        &mut ops,
    );

    // The failed boot reads make the run not timely, but umount itself finishes
    // within its 750 ms awake budget without timing out or spawning lazy fallback.
    assert_eq!(report.verdict, RunVerdict::Failed);
    assert_eq!(report.detach.status, DetachStatus::Confirmed);
    assert!(!report.detach.proved_before_end);
    assert!(!report.detach.timed_out);
    assert!(!report.detach.timely);
    assert_eq!(report.detach.unreaped, []);
    let spawned: Vec<_> = log
        .borrow()
        .iter()
        .filter_map(|event| match event {
            Event::SpawnDetach(kind, _) => Some(*kind),
            _ => None,
        })
        .collect();
    assert_eq!(spawned, [DetachKind::Ordinary]);
}

#[test]
fn sigchld_disposition_check_accepts_only_unignored_valid_mask() {
    for ok in [
        "Name:\tironafs\nSigIgn:\t0000000000000000\n",
        "SigIgn:\t0000000000001000\n", // SIGPIPE ignored, SIGCHLD not ignored
        "SigIgn:\tfffffffffffeffff\n", // every bit except SIGCHLD (bit 16)
    ] {
        check_sigchld_not_ignored(ok).unwrap_or_else(|e| panic!("should accept {ok:?}: {e}"));
    }

    for ignored in [
        "Name:\tironafs\nSigIgn:\t0000000000010000\n",
        "SigIgn:\t0000000000011000\n",
        "SigIgn:\tffffffffffffffff\n",
    ] {
        assert_eq!(
            check_sigchld_not_ignored(ignored).unwrap_err().kind(),
            io::ErrorKind::PermissionDenied,
            "should refuse ignored SIGCHLD: {ignored:?}"
        );
    }

    for malformed in [
        "",
        "Name:\tironafs\nSigBlk:\t0000000000000000\n",
        "SigIgn:\t0000000000000000\nSigIgn:\t0000000000000000\n",
        "SigIgn:\t\n",
        "SigIgn:\tzzzz\n",
        "SigIgn:\t0x0000000000000000\n",
        "SigIgn:\t+0\n",
        "SigIgn:\t10000000000000000\n",
    ] {
        assert_eq!(
            check_sigchld_not_ignored(malformed).unwrap_err().kind(),
            io::ErrorKind::InvalidData,
            "should refuse missing/malformed SigIgn: {malformed:?}"
        );
    }
}

struct FailSampleClock<'a> {
    inner: &'a SeededClock,
    fail_at: usize,
    samples: AtomicUsize,
    shared_log: Option<SharedLog>,
    trigger_exit: Option<Arc<AtomicBool>>,
}

impl<'a> FailSampleClock<'a> {
    fn new(inner: &'a SeededClock, fail_at: usize) -> Self {
        Self {
            inner,
            fail_at,
            samples: AtomicUsize::new(0),
            shared_log: None,
            trigger_exit: None,
        }
    }

    fn with_log(mut self, log: SharedLog) -> Self {
        self.shared_log = Some(log);
        self
    }

    fn with_trigger_exit(mut self, flag: Arc<AtomicBool>) -> Self {
        self.trigger_exit = Some(flag);
        self
    }

    fn sample_calls(&self) -> usize {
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

#[test]
fn f98b_failed_sample_after_forced_completion_runs_final_look_without_resampling() {
    let base = new_clock();
    let times = custom_times(&base, Duration::from_millis(10), Duration::from_secs(30));
    let log = Rc::new(RefCell::new(Vec::new()));
    let shared = Arc::new(Mutex::new(Vec::new()));
    // Sample 1: child loop at t=0; Sample 2: child loop at mark (t=10 ms);
    // Sample 3: post-completion sample in wait_cutoff_detach.
    let clock = FailSampleClock::new(&base, 3).with_log(Arc::clone(&shared));
    let elapsed = Rc::new(RefCell::new(Duration::ZERO));
    let mut child = StubProcess::unreapable_child(Rc::clone(&log), Rc::clone(&elapsed));
    child.shared_log = Some(Arc::clone(&shared));
    let mut ops = StubOps::new(&base, Rc::clone(&log), Rc::clone(&elapsed));
    ops.shared_log = Some(Arc::clone(&shared));
    ops.push_command(CommandSpec::exits(
        DetachKind::ForcedLazy,
        Duration::ZERO,
        true,
    ));

    let report = supervise_timed_parent(
        Path::new(TARGET),
        MOUNT_ID,
        times,
        RunMode::Lab.detach_wait(),
        &clock,
        &mut child,
        &mut ops,
    );

    assert_eq!(report.verdict, RunVerdict::CutOff);
    assert_eq!(report.detach.status, DetachStatus::Confirmed);
    assert!(!report.detach.timely);
    assert_eq!(
        report.detach.unreaped,
        [Unreaped {
            kind: UnreapedKind::Child,
            name: "serving child (pid 1001)".into(),
        }],
        "already-reaped force command must not be named as unreaped"
    );
    assert_eq!(
        clock.sample_calls(),
        3,
        "must not take another clock sample after the post-completion sample fails"
    );
    let events = lock(&shared).clone();
    let reap_pos = events
        .iter()
        .rposition(|event| matches!(event, Event::CommandTryWait(DetachKind::ForcedLazy)))
        .expect("expected forced command try_wait");
    assert_eq!(
        &events[reap_pos + 1..],
        &[
            Event::ChildTryWait,
            Event::FaultInjected,
            Event::ChildTryWait,
            Event::MountTableRead,
        ],
        "under the unified order, the turn polls child before the failed sample, then final_look checks child once and confirms the mount: {events:?}"
    );
    let diag = diagnostics(&report.detach);
    assert!(
        diag.contains("detach was not proved before the run end"),
        "missing timely proof must be written even when child is unreaped: {diag}"
    );
    assert!(
        crate::mount::tests::validate_cut_off_diagnostic(&format!("{diag}mount failed: cut off\n"))
            .is_err(),
        "fixture reader must refuse missing timely-detach proof: {diag}"
    );
}

#[test]
fn f98c_ordinary_failed_initial_full_sample_uses_awake_clock_for_slow_launch() {
    let base = new_clock();
    let times = lab_times(&base);
    // Sample 1: before_mark check after clean child exit;
    // Sample 2: pre-spawn full sample in run_ordinary_detach (fails, while awake() succeeds).
    let clock = FailSampleClock::new(&base, 2);
    let log = Rc::new(RefCell::new(Vec::new()));
    let elapsed = Rc::new(RefCell::new(Duration::ZERO));
    let mut child = StubProcess::child_exits_after(
        Rc::clone(&log),
        Rc::clone(&elapsed),
        Duration::ZERO,
        ChildEnd::Success,
    );
    let mut ops = StubOps::new(&base, Rc::clone(&log), Rc::clone(&elapsed));
    let mut spec = CommandSpec::exits(DetachKind::Ordinary, Duration::ZERO, true);
    spec.spawn_cost = RunMode::Lab.detach_wait();
    ops.push_command(spec);

    let report = supervise_timed_parent(
        Path::new(TARGET),
        MOUNT_ID,
        times,
        RunMode::Lab.detach_wait(),
        &clock,
        &mut child,
        &mut ops,
    );

    assert_eq!(report.verdict, RunVerdict::Failed);
    assert_eq!(report.detach.status, DetachStatus::Confirmed);
    assert!(
        report.detach.timed_out,
        "slow launch after a failed initial full sample must still record timeout"
    );
    assert!(!report.detach.timely);
    assert!(diagnostics(&report.detach).contains("detach timed out"));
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

#[test]
fn f98c_slow_launch_then_persistent_boot_failure_stays_within_awake_budget() {
    // Subcase 1: slow launch (9.99 s), then boot reads fail for good while awake works.
    let clock = new_clock();
    let times = lab_times(&clock);
    let log = Rc::new(RefCell::new(Vec::new()));
    let elapsed = Rc::new(RefCell::new(Duration::ZERO));
    let mut child = StubProcess::child_exits_after(
        Rc::clone(&log),
        Rc::clone(&elapsed),
        Duration::ZERO,
        ChildEnd::Success,
    );
    let mut ops = StubOps::new(&clock, Rc::clone(&log), Rc::clone(&elapsed));
    let mut ordinary = CommandSpec::hung(DetachKind::Ordinary, 3201);
    ordinary.spawn_cost = Duration::from_millis(9_980);
    ops.push_command(ordinary);
    ops.push_command(CommandSpec::exits(
        DetachKind::Lazy,
        Duration::from_millis(10),
        true,
    ));
    ops.on_sleep(|count, step, clock, _, _| {
        clock.advance(step).unwrap();
        if count == 1 {
            // After 9.99 s total, boot reads fail for good while awake stays available.
            clock.set_failing(ClockKind::Boot, true);
        }
    });

    let report = supervise_timed_parent(
        Path::new(TARGET),
        MOUNT_ID,
        times,
        RunMode::Lab.detach_wait(),
        &clock,
        &mut child,
        &mut ops,
    );

    assert_eq!(report.verdict, RunVerdict::Failed);
    assert_eq!(report.detach.status, DetachStatus::Confirmed);
    assert!(report.detach.timed_out);
    assert!(!report.detach.timely);
    assert_eq!(
        sleeps_since_spawn(&log, DetachKind::Ordinary, true),
        [Duration::from_millis(10), Duration::from_millis(10)],
        "ordinary cleanup must stop at 10 s total, not restart from 0 after boot failure"
    );

    // Subcase 2: slow launch (9.99 s), then both boot and awake fail for good.
    for (fail_before_spawn, fail_awake, spawn_ms, want_sleeps) in [
        (false, true, 9_980, vec![10, 10]),
        (true, false, 9_990, vec![10]),
    ] {
        let clock = new_clock();
        let end = BootDeadline::after(clock.boot().unwrap(), Duration::from_secs(30)).unwrap();
        if fail_before_spawn {
            clock.set_failing(ClockKind::Boot, true);
        }
        let log = Rc::new(RefCell::new(Vec::new()));
        let elapsed = Rc::new(RefCell::new(Duration::ZERO));
        let mut ops = StubOps::new(&clock, Rc::clone(&log), Rc::clone(&elapsed));
        let mut ordinary = CommandSpec::hung(DetachKind::Ordinary, 3202);
        ordinary.spawn_cost = Duration::from_millis(spawn_ms);
        ops.push_command(ordinary);
        ops.push_command(CommandSpec::exits(
            DetachKind::Lazy,
            Duration::from_millis(10),
            true,
        ));
        if fail_awake {
            ops.on_sleep(|count, step, clock, _, _| {
                clock.advance(step).unwrap();
                if count == 1 {
                    clock.set_failing(ClockKind::Boot, true);
                    clock.set_failing(ClockKind::Awake, true);
                }
            });
        }

        let detach = run_ordinary_detach(
            Path::new(TARGET),
            MOUNT_ID,
            end,
            RunMode::Lab.detach_wait(),
            &clock,
            &mut ops,
        );

        assert_eq!(detach.status, DetachStatus::Confirmed);
        assert!(detach.timed_out);
        assert!(!detach.timely);
        let want: Vec<Duration> = want_sleeps.into_iter().map(Duration::from_millis).collect();
        assert_eq!(
            sleeps_since_spawn(&log, DetachKind::Ordinary, true),
            want,
            "fail_before_spawn={fail_before_spawn}, fail_awake={fail_awake}"
        );
    }
}

#[test]
fn f98c_failed_launch_past_budget_latches_timeout_even_when_lazy_succeeds() {
    // Subcase 1: launch spends the full budget and errors; lazy succeeds -> Failed, timed_out.
    let clock = new_clock();
    let times = lab_times(&clock);
    let log = Rc::new(RefCell::new(Vec::new()));
    let elapsed = Rc::new(RefCell::new(Duration::ZERO));
    let mut child = StubProcess::child_exits_after(
        Rc::clone(&log),
        Rc::clone(&elapsed),
        Duration::ZERO,
        ChildEnd::Success,
    );
    let mut ops = StubOps::new(&clock, Rc::clone(&log), Rc::clone(&elapsed));
    let mut ordinary = CommandSpec::hung(DetachKind::Ordinary, 3301);
    ordinary.spawn_cost = RunMode::Lab.detach_wait();
    ordinary.fail_spawn = true;
    ops.push_command(ordinary);
    ops.push_command(CommandSpec::exits(
        DetachKind::Lazy,
        Duration::from_millis(10),
        true,
    ));

    let report = supervise_timed_parent(
        Path::new(TARGET),
        MOUNT_ID,
        times,
        RunMode::Lab.detach_wait(),
        &clock,
        &mut child,
        &mut ops,
    );

    assert_eq!(report.verdict, RunVerdict::Failed);
    assert_eq!(exit_status(&report), 1);
    assert_eq!(report.detach.status, DetachStatus::Confirmed);
    assert!(report.detach.timed_out);
    assert!(!report.detach.timely);
    let diag = diagnostics(&report.detach);
    assert!(diag.contains("detach timed out"), "{diag}");
    assert!(diag.contains("umount failed to start"), "{diag}");

    // Subcase 2: fast launch error in time followed by timely lazy -> still Good.
    let clock = new_clock();
    let times = lab_times(&clock);
    let log = Rc::new(RefCell::new(Vec::new()));
    let elapsed = Rc::new(RefCell::new(Duration::ZERO));
    let mut child = StubProcess::child_exits_after(
        Rc::clone(&log),
        Rc::clone(&elapsed),
        Duration::ZERO,
        ChildEnd::Success,
    );
    let mut ops = StubOps::new(&clock, Rc::clone(&log), Rc::clone(&elapsed));
    let mut ordinary = CommandSpec::hung(DetachKind::Ordinary, 3302);
    ordinary.fail_spawn = true;
    ops.push_command(ordinary);
    ops.push_command(CommandSpec::exits(
        DetachKind::Lazy,
        Duration::from_millis(10),
        true,
    ));

    let report = supervise_timed_parent(
        Path::new(TARGET),
        MOUNT_ID,
        times,
        RunMode::Lab.detach_wait(),
        &clock,
        &mut child,
        &mut ops,
    );

    assert_eq!(report.verdict, RunVerdict::Good);
    assert_eq!(report.detach.status, DetachStatus::Confirmed);
    assert!(!report.detach.timed_out);
    assert!(report.detach.timely);
}

#[test]
fn f98b_f98c_pending_poll_crossing_bound_does_not_sleep_again() {
    // Cutoff loop: pending poll crossing awake bound or lab end cap sleeps nothing after spawn.
    for (end_after, detach_wait, spawn_ms, poll_ms, want_sleeps) in [
        (
            Duration::from_secs(30),
            Duration::from_millis(100),
            95,
            5,
            vec![],
        ),
        (
            Duration::from_millis(20),
            RunMode::Lab.detach_wait(),
            5,
            5,
            vec![],
        ),
        (
            Duration::from_secs(30),
            Duration::from_millis(100),
            95,
            3,
            vec![2],
        ),
    ] {
        let clock = new_clock();
        let times = custom_times(&clock, Duration::from_millis(10), end_after);
        let log = Rc::new(RefCell::new(Vec::new()));
        let elapsed = Rc::new(RefCell::new(Duration::ZERO));
        let mut child = StubProcess::unreapable_child(Rc::clone(&log), Rc::clone(&elapsed));
        let mut ops = StubOps::new(&clock, Rc::clone(&log), Rc::clone(&elapsed));
        let mut forced = CommandSpec::hung(DetachKind::ForcedLazy, 3401);
        forced.spawn_cost = Duration::from_millis(spawn_ms);
        forced.advance_on_try_wait = Some((1, Duration::from_millis(poll_ms)));
        ops.push_command(forced);

        let report = supervise_timed_parent(
            Path::new(TARGET),
            MOUNT_ID,
            times,
            detach_wait,
            &clock,
            &mut child,
            &mut ops,
        );

        assert_eq!(report.verdict, RunVerdict::CutOff);
        assert!(report.detach.timed_out);
        assert!(!report.detach.timely);
        let want: Vec<Duration> = want_sleeps.into_iter().map(Duration::from_millis).collect();
        assert_eq!(
            sleeps_since_spawn(&log, DetachKind::ForcedLazy, false),
            want,
            "cutoff loop must compute step from post-poll reading"
        );
    }

    // Ordinary loop: pending poll crossing awake bound sleeps nothing; partial advance shrinks step.
    for (poll_ms, want_sleeps) in [(5, vec![]), (3, vec![2])] {
        let clock = new_clock();
        let times = lab_times(&clock);
        let log = Rc::new(RefCell::new(Vec::new()));
        let elapsed = Rc::new(RefCell::new(Duration::ZERO));
        let mut child = StubProcess::child_exits_after(
            Rc::clone(&log),
            Rc::clone(&elapsed),
            Duration::ZERO,
            ChildEnd::Success,
        );
        let mut ops = StubOps::new(&clock, Rc::clone(&log), Rc::clone(&elapsed));
        let mut ordinary = CommandSpec::hung(DetachKind::Ordinary, 3403);
        ordinary.spawn_cost = Duration::from_millis(95);
        ordinary.advance_on_try_wait = Some((1, Duration::from_millis(poll_ms)));
        ops.push_command(ordinary);
        ops.push_command(CommandSpec::exits(DetachKind::Lazy, Duration::ZERO, true));

        let report = supervise_timed_parent(
            Path::new(TARGET),
            MOUNT_ID,
            times,
            Duration::from_millis(100),
            &clock,
            &mut child,
            &mut ops,
        );

        assert_eq!(report.verdict, RunVerdict::Failed);
        assert!(report.detach.timed_out);
        let want: Vec<Duration> = want_sleeps.into_iter().map(Duration::from_millis).collect();
        assert_eq!(
            sleeps_since_spawn(&log, DetachKind::Ordinary, true),
            want,
            "ordinary loop must compute step from post-poll reading"
        );
    }
}

#[test]
fn f98b_dropped_lab_cap_keeps_cleanup_running_but_never_proves_timely_detach() {
    // Subcase 1: suspend crosses lab end before cutoff; forced detach finishes in 40 ms.
    let clock = new_clock();
    let times = lab_times(&clock);
    let log = Rc::new(RefCell::new(Vec::new()));
    let elapsed = Rc::new(RefCell::new(Duration::ZERO));
    let mut child = StubProcess::unreapable_child(Rc::clone(&log), Rc::clone(&elapsed));
    let mut ops = StubOps::new(&clock, Rc::clone(&log), Rc::clone(&elapsed));
    ops.push_command(CommandSpec::exits(
        DetachKind::ForcedLazy,
        Duration::from_millis(40),
        true,
    ));
    ops.on_sleep(|count, step, clock, _, _| {
        if count == 1 {
            clock.suspend(Duration::from_secs(125)).unwrap();
        } else {
            clock.advance(step).unwrap();
        }
    });

    let report = supervise_timed_parent(
        Path::new(TARGET),
        MOUNT_ID,
        times,
        RunMode::Lab.detach_wait(),
        &clock,
        &mut child,
        &mut ops,
    );

    assert_eq!(report.verdict, RunVerdict::CutOff);
    assert_eq!(report.detach.status, DetachStatus::Confirmed);
    assert!(!report.detach.timed_out);
    assert!(
        !report.detach.timely,
        "detach past lab end must never be marked timely"
    );
    let diag = diagnostics(&report.detach);
    assert!(
        diag.contains("detach was not proved before the run end"),
        "missing timely proof must be written even when child is unreaped: {diag}"
    );
    assert!(
        crate::mount::tests::validate_cut_off_diagnostic(&format!("{diag}mount failed: cut off\n"))
            .is_err(),
        "fixture reader must refuse detach confirmed past lab end: {diag}"
    );

    // Subcase 2: boot doubt drops lab cap; forced detach finishes in 40 ms.
    let clock = new_clock();
    let times = custom_times(&clock, Duration::from_millis(10), Duration::from_millis(20));
    let log = Rc::new(RefCell::new(Vec::new()));
    let elapsed = Rc::new(RefCell::new(Duration::ZERO));
    let mut child = StubProcess::unreapable_child(Rc::clone(&log), Rc::clone(&elapsed));
    let mut ops = StubOps::new(&clock, Rc::clone(&log), Rc::clone(&elapsed));
    ops.push_command(CommandSpec::exits(
        DetachKind::ForcedLazy,
        Duration::from_millis(40),
        true,
    ));
    let _ = clock.sample().unwrap();
    clock
        .regress(ClockKind::Boot, Duration::from_nanos(1))
        .unwrap();

    let report = supervise_timed_parent(
        Path::new(TARGET),
        MOUNT_ID,
        times,
        RunMode::Lab.detach_wait(),
        &clock,
        &mut child,
        &mut ops,
    );

    assert_eq!(report.verdict, RunVerdict::CutOff);
    assert_eq!(report.detach.status, DetachStatus::Confirmed);
    assert!(!report.detach.timed_out);
    assert!(
        !report.detach.timely,
        "detach under boot doubt must never be marked timely"
    );
    let diag = diagnostics(&report.detach);
    assert!(
        diag.contains("detach was not proved before the run end"),
        "missing timely proof must be written under boot doubt: {diag}"
    );
    assert!(
        crate::mount::tests::validate_cut_off_diagnostic(&format!("{diag}mount failed: cut off\n"))
            .is_err(),
        "fixture reader must refuse detach confirmed under boot doubt: {diag}"
    );
}

#[test]
fn f98b_f98c_report_retains_trigger_cause_kill_error_and_final_wait_error() {
    // Subcase 1: child wait fails at trigger, child kill fails, and both final waits fail.
    let clock = new_clock();
    let times = lab_times(&clock);
    let log = Rc::new(RefCell::new(Vec::new()));
    let elapsed = Rc::new(RefCell::new(Duration::ZERO));
    let mut child = StubProcess::unreapable_child(Rc::clone(&log), Rc::clone(&elapsed));
    child.fail_try_wait_at_call = Some(1);
    child.fail_try_wait_second_call = Some(2);
    child.fail_kill = true;
    let mut ops = StubOps::new(&clock, Rc::clone(&log), Rc::clone(&elapsed));
    let mut forced = CommandSpec::hung(DetachKind::ForcedLazy, 3501);
    forced.fail_try_wait_at_call = Some(1);
    ops.push_command(forced);

    let report = supervise_timed_parent(
        Path::new(TARGET),
        MOUNT_ID,
        times,
        RunMode::Lab.detach_wait(),
        &clock,
        &mut child,
        &mut ops,
    );

    assert_eq!(report.verdict, RunVerdict::CutOff);
    assert_eq!(report.detach.status, DetachStatus::Unconfirmed);
    let diag = diagnostics(&report.detach);
    assert!(
        diag.contains("child wait failed before detach: wait error"),
        "missing trigger child-wait cause: {diag}"
    );
    assert!(
        diag.contains("child kill failed: kill error"),
        "missing child kill error: {diag}"
    );
    assert!(
        diag.contains("final umount --force --lazy wait failed: wait error"),
        "missing final command wait error: {diag}"
    );
    assert!(
        diag.contains("final child wait failed: wait error"),
        "missing final child wait error: {diag}"
    );

    // Subcase 2: clock fails at trigger -> retains clock failure cause.
    let clock = new_clock();
    let times = lab_times(&clock);
    clock.set_failing(ClockKind::Boot, true);
    let log = Rc::new(RefCell::new(Vec::new()));
    let elapsed = Rc::new(RefCell::new(Duration::ZERO));
    let mut child = StubProcess::unreapable_child(Rc::clone(&log), Rc::clone(&elapsed));
    let mut ops = StubOps::new(&clock, Rc::clone(&log), Rc::clone(&elapsed));
    ops.push_command(CommandSpec::hung(DetachKind::ForcedLazy, 3502));

    let report = supervise_timed_parent(
        Path::new(TARGET),
        MOUNT_ID,
        times,
        RunMode::Lab.detach_wait(),
        &clock,
        &mut child,
        &mut ops,
    );

    assert_eq!(report.verdict, RunVerdict::CutOff);
    let diag = diagnostics(&report.detach);
    assert!(
        diag.contains("clock sample failed before detach:"),
        "missing trigger clock-failure cause: {diag}"
    );

    // Subcase 3: ordinary detach command kill fails on timeout -> retains kill error.
    let clock = new_clock();
    let times = lab_times(&clock);
    let log = Rc::new(RefCell::new(Vec::new()));
    let elapsed = Rc::new(RefCell::new(Duration::ZERO));
    let mut child = StubProcess::child_exits_after(
        Rc::clone(&log),
        Rc::clone(&elapsed),
        Duration::ZERO,
        ChildEnd::Success,
    );
    let mut ops = StubOps::new(&clock, Rc::clone(&log), Rc::clone(&elapsed));
    let mut ordinary = CommandSpec::hung(DetachKind::Ordinary, 3503);
    ordinary.fail_kill = true;
    ops.push_command(ordinary);
    ops.push_command(CommandSpec::exits(DetachKind::Lazy, Duration::ZERO, true));

    let report = supervise_timed_parent(
        Path::new(TARGET),
        MOUNT_ID,
        times,
        Duration::from_millis(20),
        &clock,
        &mut child,
        &mut ops,
    );

    assert_eq!(report.verdict, RunVerdict::Failed);
    assert!(report.detach.timed_out);
    let diag = diagnostics(&report.detach);
    assert!(
        diag.contains("umount kill failed: kill error"),
        "missing ordinary kill error: {diag}"
    );
}

#[test]
fn write_diagnostics_ignores_failing_sink() {
    let outcome = DetachOutcome {
        status: DetachStatus::Confirmed,
        proved_before_end: false,
        timely: false,
        timed_out: true,
        unreaped: vec![Unreaped {
            kind: UnreapedKind::Child,
            name: "serving child (pid 1001)".into(),
        }],
        notes: vec!["clock sample failed during detach".into()],
    };
    let mut sink = crate::mount::limit::tests::FailingSink::always(io::ErrorKind::BrokenPipe);
    outcome.write_diagnostics(Path::new(TARGET), &mut sink);
}

#[test]
fn f98b_failed_sample_after_pending_poll_reaps_exited_command_and_confirms_mount() {
    let base = new_clock();
    let times = custom_times(&base, Duration::from_millis(10), Duration::from_secs(30));
    let log = Rc::new(RefCell::new(Vec::new()));
    let shared = Arc::new(Mutex::new(Vec::new()));
    let elapsed = Rc::new(RefCell::new(Duration::ZERO));
    let exit_now = Arc::new(AtomicBool::new(false));
    let mut child = StubProcess::unreapable_child(Rc::clone(&log), Rc::clone(&elapsed));
    child.shared_log = Some(Arc::clone(&shared));
    let mut ops = StubOps::new(&base, Rc::clone(&log), Rc::clone(&elapsed));
    ops.shared_log = Some(Arc::clone(&shared));
    let mut spec = CommandSpec::hung(DetachKind::ForcedLazy, 2008);
    spec.exit_when = Some((Arc::clone(&exit_now), ChildEnd::Success, true));
    ops.push_command(spec);
    // Sample 1: t=0; Sample 2: mark at t=10 ms; Sample 3: turn 1 of wait_cutoff_detach;
    // Sample 4: turn 2 fails after pending poll, and the command exits before final_look.
    let clock = FailSampleClock::new(&base, 4)
        .with_log(Arc::clone(&shared))
        .with_trigger_exit(exit_now);

    let report = supervise_timed_parent(
        Path::new(TARGET),
        MOUNT_ID,
        times,
        RunMode::Lab.detach_wait(),
        &clock,
        &mut child,
        &mut ops,
    );

    assert_eq!(report.verdict, RunVerdict::CutOff);
    assert_eq!(exit_status(&report), 1);
    assert_eq!(report.detach.status, DetachStatus::Confirmed);
    assert!(!report.detach.timely);
    assert_eq!(
        report.detach.unreaped,
        [Unreaped {
            kind: UnreapedKind::Child,
            name: "serving child (pid 1001)".into(),
        }],
        "command that exited before final_look must be reaped, not left unreaped"
    );
    let events = lock(&shared).clone();
    let fault_at = events
        .iter()
        .position(|e| *e == Event::FaultInjected)
        .unwrap();
    assert_eq!(
        &events[fault_at + 1..],
        [
            Event::CommandTryWait(DetachKind::ForcedLazy),
            Event::ChildTryWait,
            Event::MountTableRead,
        ],
        "final_look after failed sample must check command, child, and confirm mount: {events:?}"
    );
    let diag = diagnostics(&report.detach);
    assert!(
        diag.contains("clock sample failed during detach:"),
        "{diag}"
    );
    assert!(
        diag.contains("detach was not proved before the run end"),
        "{diag}"
    );
    assert!(!diag.contains("detach is unconfirmed"), "{diag}");
    assert!(!diag.contains("umount --force --lazy"), "{diag}");
}

#[test]
fn f98b_child_poll_consuming_remaining_bound_shrinks_or_skips_sleep() {
    for (end_after, detach_wait, spawn_ms, child_poll_ms, want_sleeps) in [
        // Awake bound: 5 ms left after spawn; child poll consumes all 5 ms -> no sleep.
        (
            Duration::from_secs(30),
            Duration::from_millis(100),
            95,
            5,
            vec![],
        ),
        // Awake bound: 5 ms left after spawn; child poll consumes 3 ms -> sleep 2 ms.
        (
            Duration::from_secs(30),
            Duration::from_millis(100),
            95,
            3,
            vec![2],
        ),
        // Lab end cap: 5 ms left after spawn; child poll consumes all 5 ms -> no sleep.
        (
            Duration::from_millis(20),
            RunMode::Lab.detach_wait(),
            5,
            5,
            vec![],
        ),
        // Lab end cap: 5 ms left after spawn; child poll consumes 3 ms -> sleep 2 ms.
        (
            Duration::from_millis(20),
            RunMode::Lab.detach_wait(),
            5,
            3,
            vec![2],
        ),
    ] {
        let clock = new_clock();
        let times = custom_times(&clock, Duration::from_millis(10), end_after);
        let log = Rc::new(RefCell::new(Vec::new()));
        let elapsed = Rc::new(RefCell::new(Duration::ZERO));
        let mut child = StubProcess::new_child(Rc::clone(&log), Some(&clock), Rc::clone(&elapsed));
        // Calls 1 and 2 happen in supervise_timed_parent; call 3 is turn 1 of wait_cutoff_detach.
        child.advance_on_try_wait = Some((3, Duration::from_millis(child_poll_ms)));
        let mut ops = StubOps::new(&clock, Rc::clone(&log), Rc::clone(&elapsed));
        let mut forced = CommandSpec::hung(DetachKind::ForcedLazy, 3405);
        forced.spawn_cost = Duration::from_millis(spawn_ms);
        ops.push_command(forced);

        let report = supervise_timed_parent(
            Path::new(TARGET),
            MOUNT_ID,
            times,
            detach_wait,
            &clock,
            &mut child,
            &mut ops,
        );

        assert_eq!(report.verdict, RunVerdict::CutOff);
        assert!(report.detach.timed_out);
        let want: Vec<Duration> = want_sleeps.into_iter().map(Duration::from_millis).collect();
        assert_eq!(
            sleeps_since_spawn(&log, DetachKind::ForcedLazy, false),
            want,
            "child poll consuming {child_poll_ms} ms must shrink or skip sleep"
        );
    }
}

#[test]
fn f98c_late_awake_recovery_keeps_previously_charged_time() {
    let clock = new_clock();
    let end = BootDeadline::after(clock.boot().unwrap(), Duration::from_secs(30)).unwrap();
    clock.set_failing(ClockKind::Awake, true);
    let log = Rc::new(RefCell::new(Vec::new()));
    let elapsed = Rc::new(RefCell::new(Duration::ZERO));
    let mut ops = StubOps::new(&clock, Rc::clone(&log), Rc::clone(&elapsed));
    let mut ordinary = CommandSpec::hung(DetachKind::Ordinary, 3601);
    // Sleep 500 charges 5 s with no awake reading, then awake recovers.
    // Turn 501 establishes the late origin and sleeps 10 ms (sleep 501).
    // Turn 502's poll consumes 5 s -> total >= 10 s -> must stop with no further sleep.
    ordinary.advance_on_try_wait = Some((502, Duration::from_secs(5)));
    ops.push_command(ordinary);
    ops.push_command(CommandSpec::exits(DetachKind::Lazy, Duration::ZERO, true));
    ops.on_sleep(|count, step, clock, _, _| {
        clock.advance(step).unwrap();
        if count == 500 {
            clock.set_failing(ClockKind::Awake, false);
        }
    });

    let detach = run_ordinary_detach(
        Path::new(TARGET),
        MOUNT_ID,
        end,
        RunMode::Lab.detach_wait(),
        &clock,
        &mut ops,
    );

    assert_eq!(detach.status, DetachStatus::Confirmed);
    assert!(detach.timed_out);
    assert!(!detach.timely);
    assert_eq!(
        sleeps_since_spawn(&log, DetachKind::Ordinary, true).len(),
        501,
        "after 5 s charged without awake clock, recovery, and a 5 s poll, no further sleep may run"
    );
}

#[test]
fn f98b_f98c_awake_timeout_and_boot_end_proof_reported_independently() {
    for (hang_ordinary, cross_end, want_timed_out, want_proved_before_end) in [
        // Ordinary awake timeout before boot end -> timeout only, not missing boot proof.
        (true, false, true, true),
        // Past boot end without awake timeout -> missing boot proof only, not timeout.
        (false, true, false, false),
        // Both awake timeout and past boot end -> both reported truthfully.
        (true, true, true, false),
    ] {
        let clock = new_clock();
        let times = lab_times(&clock);
        let log = Rc::new(RefCell::new(Vec::new()));
        let elapsed = Rc::new(RefCell::new(Duration::ZERO));
        let mut child = StubProcess::child_exits_after(
            Rc::clone(&log),
            Rc::clone(&elapsed),
            Duration::ZERO,
            ChildEnd::Success,
        );
        let mut ops = StubOps::new(&clock, Rc::clone(&log), Rc::clone(&elapsed));
        let detach_wait = if hang_ordinary {
            ops.push_command(CommandSpec::hung(DetachKind::Ordinary, 3701));
            ops.push_command(CommandSpec::exits(
                DetachKind::Lazy,
                Duration::from_millis(10),
                true,
            ));
            Duration::from_millis(20)
        } else {
            ops.push_command(CommandSpec::exits(
                DetachKind::Ordinary,
                Duration::from_millis(20),
                true,
            ));
            RunMode::Lab.detach_wait()
        };
        if cross_end {
            ops.on_sleep(|count, step, clock, _, _| {
                if count == 1 {
                    clock.suspend(Duration::from_secs(125)).unwrap();
                }
                clock.advance(step).unwrap();
            });
        }

        let report = supervise_timed_parent(
            Path::new(TARGET),
            MOUNT_ID,
            times,
            detach_wait,
            &clock,
            &mut child,
            &mut ops,
        );

        assert_eq!(report.verdict, RunVerdict::Failed);
        assert_eq!(report.detach.status, DetachStatus::Confirmed);
        assert_eq!(report.detach.timed_out, want_timed_out);
        assert_eq!(report.detach.proved_before_end, want_proved_before_end);
        assert!(!report.detach.timely);
        let diag = diagnostics(&report.detach);
        assert_eq!(diag.contains("detach timed out"), want_timed_out, "{diag}");
        assert_eq!(
            diag.contains("detach was not proved before the run end"),
            !want_proved_before_end,
            "{diag}"
        );
    }
}

#[test]
fn selective_sink_failure_on_missing_proof_line_preserves_exit_status_one() {
    // Aborted child is reaped, ordinary cleanup confirms mount absence,
    // and the final boot sample is past the run end so only the missing-proof
    // line is emitted by DetachOutcome.
    let clock = new_clock();
    let times = lab_times(&clock);
    let log = Rc::new(RefCell::new(Vec::new()));
    let elapsed = Rc::new(RefCell::new(Duration::ZERO));
    let mut child = StubProcess::child_exits_after(
        Rc::clone(&log),
        Rc::clone(&elapsed),
        Duration::ZERO,
        ChildEnd::Aborted,
    );
    let mut ops = StubOps::new(&clock, Rc::clone(&log), Rc::clone(&elapsed));
    ops.push_command(CommandSpec::exits(
        DetachKind::Ordinary,
        Duration::from_millis(10),
        true,
    ));
    ops.on_sleep(|count, step, clock, _, _| {
        if count == 1 {
            clock.suspend(Duration::from_secs(125)).unwrap();
        }
        clock.advance(step).unwrap();
    });

    let report = supervise_timed_parent(
        Path::new(TARGET),
        MOUNT_ID,
        times,
        RunMode::Lab.detach_wait(),
        &clock,
        &mut child,
        &mut ops,
    );

    assert_eq!(report.verdict, RunVerdict::CutOff);
    assert_eq!(report.detach.status, DetachStatus::Confirmed);
    assert!(!report.detach.timely);

    let mut sink = crate::mount::limit::tests::FailingSink::matching(
        io::ErrorKind::BrokenPipe,
        b"detach was not proved before the run end",
    );
    report
        .detach
        .write_diagnostics(Path::new(TARGET), &mut sink);
    let verdict = crate::mount::limit::report_timed_verdict(report.verdict, &mut sink);
    let status = crate::mount::limit::finish_mount_result(Ok(verdict), &mut sink);

    assert_eq!(sink.failed, 1, "missing-proof line must hit the fault");
    assert_eq!(
        String::from_utf8(sink.written).unwrap(),
        "mount failed: cut off\n",
        "later diagnostic line must still succeed after the failed missing-proof write"
    );
    assert_eq!(status, ExitCode::FAILURE, "exit status must stay 1");
}

#[test]
fn f98c_slow_launch_without_initial_awake_clock_recovers_within_limit() {
    let clock = new_clock();
    let times = lab_times(&clock);
    let log = Rc::new(RefCell::new(Vec::new()));
    let elapsed = Rc::new(RefCell::new(Duration::ZERO));
    let mut child = StubProcess::child_exits_after(
        Rc::clone(&log),
        Rc::clone(&elapsed),
        Duration::from_millis(10),
        ChildEnd::Success,
    );
    let mut ops = StubOps::new(&clock, Rc::clone(&log), Rc::clone(&elapsed));
    let mut ordinary = CommandSpec::hung(DetachKind::Ordinary, 3602);
    ordinary.spawn_cost = Duration::from_millis(9_990);
    ops.push_command(ordinary);
    ops.push_command(CommandSpec::exits(DetachKind::Lazy, Duration::ZERO, true));
    ops.on_sleep(|count, step, clock, _, _| {
        clock.advance(step).unwrap();
        if count == 1 {
            // Awake reads fail before ordinary launch while boot reads stay available.
            clock.set_failing(ClockKind::Awake, true);
        } else if count == 2 {
            // Awake recovers after the first ordinary detach sleep (10 ms).
            clock.set_failing(ClockKind::Awake, false);
        }
    });

    let report = supervise_timed_parent(
        Path::new(TARGET),
        MOUNT_ID,
        times,
        RunMode::Lab.detach_wait(),
        &clock,
        &mut child,
        &mut ops,
    );

    assert_eq!(report.verdict, RunVerdict::Failed);
    assert_eq!(exit_status(&report), 1);
    assert_eq!(report.detach.status, DetachStatus::Confirmed);
    assert!(report.detach.timed_out);
    assert!(!report.detach.timely);
    assert_eq!(
        sleeps_since_spawn(&log, DetachKind::Ordinary, true),
        [Duration::from_millis(10)],
        "9.99 s launch + 10 ms sleep must end ordinary attempt at 10 s after awake recovery"
    );
}

#[test]
fn f98b_failed_sample_after_last_permitted_sleep_latches_timeout() {
    let base = new_clock();
    let times = custom_times(&base, Duration::from_millis(10), Duration::from_secs(30));
    // Sample 1: t=0; Sample 2: mark at t=10 ms;
    // Sample 3: cutoff turn 1 (sleep 10 ms -> 10 ms charged);
    // Sample 4: cutoff turn 2 (last permitted 10 ms sleep -> 20 ms charged = limit);
    // Sample 5: cutoff turn 3 fails right after the budget is exhausted.
    let clock = FailSampleClock::new(&base, 5);
    let log = Rc::new(RefCell::new(Vec::new()));
    let elapsed = Rc::new(RefCell::new(Duration::ZERO));
    let mut child = StubProcess::unreapable_child(Rc::clone(&log), Rc::clone(&elapsed));
    let mut ops = StubOps::new(&base, Rc::clone(&log), Rc::clone(&elapsed));
    ops.push_command(CommandSpec::hung(DetachKind::ForcedLazy, 2009));

    let report = supervise_timed_parent(
        Path::new(TARGET),
        MOUNT_ID,
        times,
        Duration::from_millis(20),
        &clock,
        &mut child,
        &mut ops,
    );

    assert_eq!(report.verdict, RunVerdict::CutOff);
    assert_eq!(exit_status(&report), 1);
    assert_eq!(ops.sleeps, 3);
    assert!(
        report.detach.timed_out,
        "already-exhausted awake budget must latch timeout on failed sample"
    );
    assert!(!report.detach.timely);
    let diag = diagnostics(&report.detach);
    assert!(diag.contains("detach timed out"), "{diag}");
    assert!(
        diag.contains("clock sample failed during detach:"),
        "{diag}"
    );
}

#[test]
fn f98c_single_failed_pending_poll_sample_retains_specific_clock_error_once() {
    let base = new_clock();
    let end = BootDeadline::after(base.boot().unwrap(), Duration::from_secs(30)).unwrap();
    // Sample 1: read_awake before launch (succeeds);
    // Sample 2: first pending-poll sample in observe_ordinary_clock (fails with Boot);
    // Samples 3..=5: recovered samples during later poll, exit poll, and final proof.
    let clock = FailSampleClock::new(&base, 2);
    let log = Rc::new(RefCell::new(Vec::new()));
    let elapsed = Rc::new(RefCell::new(Duration::ZERO));
    let mut ops = StubOps::new(&base, Rc::clone(&log), Rc::clone(&elapsed));
    ops.push_command(CommandSpec::exits(
        DetachKind::Ordinary,
        Duration::from_millis(20),
        true,
    ));

    let detach = run_ordinary_detach(
        Path::new(TARGET),
        MOUNT_ID,
        end,
        Duration::from_millis(100),
        &clock,
        &mut ops,
    );

    assert_eq!(clock.sample_calls(), 5);
    assert_eq!(detach.status, DetachStatus::Confirmed);
    assert!(!detach.timed_out);
    assert!(!detach.proved_before_end);
    assert!(!detach.timely);
    assert_eq!(
        detach.notes,
        [format!(
            "clock sample failed during detach: {}",
            ClockError::new(ClockKind::Boot)
        )]
    );
}
