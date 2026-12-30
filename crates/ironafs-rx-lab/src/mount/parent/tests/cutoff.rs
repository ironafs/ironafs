// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Marked cutoff, forced detach and the final process observations.

use super::*;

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
    assert_eq!(exit_status(&report), ExitCode::FAILURE);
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

pub(super) fn forced_detach_after_suspend() -> ParentReport {
    let clock = new_clock();
    completed_forced_detach(&clock, lab_times(&clock), |ops| {
        ops.on_sleep(|count, step, clock, _, _| {
            if count == 1 {
                clock.suspend(Duration::from_secs(125)).unwrap();
            } else {
                clock.advance(step).unwrap();
            }
        });
    })
}

pub(super) fn forced_detach_at_boot_doubt() -> ParentReport {
    let clock = new_clock();
    let times = custom_times(&clock, Duration::from_millis(10), Duration::from_millis(20));
    completed_forced_detach(&clock, times, |_| {
        let _ = clock.sample().unwrap();
        clock
            .regress(ClockKind::Boot, Duration::from_nanos(1))
            .unwrap();
    })
}

fn completed_forced_detach(
    clock: &SeededClock,
    times: RunTimes,
    configure: impl FnOnce(&mut StubOps<'_>),
) -> ParentReport {
    let log = Rc::new(RefCell::new(Vec::new()));
    let elapsed = Rc::new(RefCell::new(Duration::ZERO));
    let mut child = StubProcess::unreapable_child(Rc::clone(&log), Rc::clone(&elapsed));
    let mut ops = StubOps::new(clock, Rc::clone(&log), Rc::clone(&elapsed));
    ops.push_command(CommandSpec::exits(
        DetachKind::ForcedLazy,
        Duration::from_millis(40),
        true,
    ));
    configure(&mut ops);

    supervise_timed_parent(
        Path::new(TARGET),
        MOUNT_ID,
        times,
        RunMode::Lab.detach_wait(),
        clock,
        &mut child,
        &mut ops,
    )
}

#[test]
fn f98b_past_lab_end_drops_lab_cap_and_keeps_awake_bound() {
    let report = forced_detach_after_suspend();

    assert_eq!(report.verdict, RunVerdict::CutOff);
    assert_eq!(exit_status(&report), ExitCode::FAILURE);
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
    let report = forced_detach_at_boot_doubt();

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

pub(super) fn forced_detach_at_trigger_failure(
    trigger_wait_fail: bool,
    command_pid: u32,
) -> (ParentReport, Log, usize) {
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
    ops.push_command(CommandSpec::hung(DetachKind::ForcedLazy, command_pid));

    let report = supervise_timed_parent(
        Path::new(TARGET),
        MOUNT_ID,
        times,
        RunMode::Lab.detach_wait(),
        &clock,
        &mut child,
        &mut ops,
    );
    (report, log, ops.sleeps)
}

#[test]
fn f98b_failed_sample_or_wait_at_trigger_kills_starts_force_checks_once_and_reports() {
    for trigger_wait_fail in [false, true] {
        let (report, log, sleeps) = forced_detach_at_trigger_failure(trigger_wait_fail, 2004);

        assert_eq!(report.verdict, RunVerdict::CutOff);
        assert_eq!(exit_status(&report), ExitCode::FAILURE);
        assert_eq!(report.detach.status, DetachStatus::Unconfirmed);
        assert_eq!(sleeps, 0, "must not sleep after trigger failure");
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
        assert_eq!(exit_status(&report), ExitCode::FAILURE, "{mode:?}");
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
    assert_eq!(exit_status(&report), ExitCode::FAILURE);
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
    assert_eq!(exit_status(&report), ExitCode::FAILURE);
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
