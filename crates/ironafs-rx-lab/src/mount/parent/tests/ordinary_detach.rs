// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Ordinary and lazy detach, including wait budgets and clock errors.

use super::*;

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
    assert_eq!(exit_status(&report), ExitCode::SUCCESS);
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
    assert_eq!(exit_status(&report), ExitCode::SUCCESS);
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
    assert_eq!(exit_status(&report), ExitCode::FAILURE);
    assert_eq!(report.detach.status, DetachStatus::Confirmed);
    assert!(report.detach.timed_out);
    assert_eq!(
        report.detach.unreaped,
        [Unreaped {
            kind: UnreapedKind::Command(DetachKind::Ordinary),
            name: "umount (pid 3001)".into(),
        }]
    );
    let ordinary_sleeps = sleeps_since_spawn(&log, DetachKind::Ordinary, true);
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
fn models_without_times_fail_after_ordinary_detach_times_out_and_lazy_succeeds() {
    let clock = new_clock();
    let log = Rc::new(RefCell::new(Vec::new()));
    let elapsed = Rc::new(RefCell::new(Duration::ZERO));
    let mut ops = StubOps::new(&clock, log, elapsed);
    ops.push_command(CommandSpec::hung(DetachKind::Ordinary, 3001));
    ops.push_command(CommandSpec::exits(
        DetachKind::Lazy,
        Duration::from_millis(10),
        true,
    ));

    let detach = run_ordinary_detach(
        Path::new(TARGET),
        MOUNT_ID,
        None,
        Duration::from_millis(21),
        &clock,
        &mut ops,
    );

    assert_eq!(detach.status, DetachStatus::Confirmed);
    let diag = diagnostics(&detach);
    assert!(diag.contains("detach timed out"), "{diag}");
    assert!(diag.contains("umount (pid 3001)"), "{diag}");
    assert_eq!(
        detach.into_untimed_result().unwrap_err().to_string(),
        "detach timed out"
    );
}

#[test]
fn models_without_times_fail_when_ordinary_wait_errors_and_lazy_succeeds() {
    let clock = new_clock();
    let mut ops = StubOps::new(&clock, Rc::default(), Rc::default());
    let mut ordinary = CommandSpec::hung(DetachKind::Ordinary, 3003);
    ordinary.fail_try_wait_at_call = Some(1);
    ops.push_command(ordinary);
    ops.push_command(CommandSpec::exits(DetachKind::Lazy, Duration::ZERO, true));

    let detach = run_ordinary_detach(
        Path::new(TARGET),
        MOUNT_ID,
        None,
        Duration::from_millis(100),
        &clock,
        &mut ops,
    );
    assert_eq!(detach.status, DetachStatus::Confirmed);
    assert!(!detach.timed_out);
    assert_eq!(detach.unreaped.len(), 1);
    assert!(diagnostics(&detach).contains("umount (pid 3003)"));
    let error = detach.into_untimed_result().unwrap_err().to_string();
    assert!(error.contains("umount wait failed:"), "{error}");
}

#[test]
fn models_without_times_fail_on_a_clock_error_or_awake_doubt_during_wait() {
    for doubt in [false, true] {
        let clock = new_clock();
        let mut ops = StubOps::new(&clock, Rc::default(), Rc::default());
        ops.push_command(CommandSpec::exits(
            DetachKind::Ordinary,
            Duration::from_millis(20),
            true,
        ));
        let failed_sample = FailSampleClock::new(&clock, 2);
        let observed_clock: &dyn Clock = if doubt {
            ops.on_sleep(|count, step, clock, _, _| {
                clock.advance(step).unwrap();
                if count == 1 {
                    clock.set_failing(ClockKind::Awake, true);
                    assert!(clock.awake().is_err());
                    clock.set_failing(ClockKind::Awake, false);
                }
            });
            &clock
        } else {
            &failed_sample
        };

        let detach = run_ordinary_detach(
            Path::new(TARGET),
            MOUNT_ID,
            None,
            Duration::from_millis(100),
            observed_clock,
            &mut ops,
        );
        assert_eq!(detach.status, DetachStatus::Confirmed);
        assert!(!detach.timed_out);
        assert_eq!(detach.unreaped, []);
        let error = detach.into_untimed_result().unwrap_err().to_string();
        let reason = if doubt {
            "detach clock became doubtful"
        } else {
            "clock sample failed during detach:"
        };
        assert!(error.contains(reason), "{error}");
    }
}

#[test]
fn models_without_times_accept_a_clean_detach_without_end_proof() {
    let detach = DetachOutcome {
        status: DetachStatus::Confirmed,
        timely: true,
        ..DetachOutcome::default()
    };
    detach.into_untimed_result().unwrap();
}

#[test]
fn models_without_times_report_the_refusal_after_an_earlier_note() {
    let detach = DetachOutcome {
        status: DetachStatus::Refused,
        notes: vec![
            "umount failed to start".into(),
            "mount target has a replacement mount".into(),
        ],
        ..DetachOutcome::default()
    };
    let error = detach.into_untimed_result().unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::AlreadyExists);
    assert_eq!(error.to_string(), "mount target has a replacement mount");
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
    assert_eq!(exit_status(&report), ExitCode::FAILURE);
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
    assert_eq!(exit_status(&report), ExitCode::FAILURE);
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
    assert_eq!(exit_status(&report), ExitCode::FAILURE);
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
    assert_eq!(exit_status(&report), ExitCode::FAILURE);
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
    assert_eq!(exit_status(&report), ExitCode::FAILURE);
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
fn f98c_late_awake_recovery_keeps_previously_charged_time() {
    let clock = new_clock();
    let end = BootDeadline::after(clock.boot().unwrap(), Duration::from_secs(30)).unwrap();
    clock.set_failing(ClockKind::Awake, true);
    let log = Rc::new(RefCell::new(Vec::new()));
    let elapsed = Rc::new(RefCell::new(Duration::ZERO));
    let mut ops = StubOps::new(&clock, Rc::clone(&log), Rc::clone(&elapsed));
    let mut ordinary = CommandSpec::hung(DetachKind::Ordinary, 3601);
    // Sleep 500 charges 5 s with no awake reading, then awake recovers.
    // Turn 501 observes 5 s on the boot clock and marks awake at 5 s, then sleeps 10 ms (sleep 501).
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
    assert_eq!(exit_status(&report), ExitCode::FAILURE);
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

#[test]
fn f98c_awake_fails_after_slow_launch_uses_boot_within_limit() {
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
    let mut ordinary = CommandSpec::hung(DetachKind::Ordinary, 3603);
    ordinary.spawn_cost = Duration::from_millis(9_990);
    ordinary.fail_clock_on_spawn = Some(ClockKind::Awake);
    ops.push_command(ordinary);
    ops.push_command(CommandSpec::exits(DetachKind::Lazy, Duration::ZERO, true));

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
    assert_eq!(exit_status(&report), ExitCode::FAILURE);
    assert_eq!(report.detach.status, DetachStatus::Confirmed);
    assert!(report.detach.timed_out);
    assert!(!report.detach.timely);
    assert_eq!(
        sleeps_since_spawn(&log, DetachKind::Ordinary, true),
        [Duration::from_millis(10)],
        "9.99 s launch followed by awake failure must end at 10 s using boot time"
    );
    assert_single_ordinary_clock_error(&report.detach);
}

#[test]
fn f98c_awake_never_works_slow_launch_and_first_poll_skips_further_sleep() {
    let clock = new_clock();
    let end = BootDeadline::after(clock.boot().unwrap(), Duration::from_secs(30)).unwrap();
    clock.set_failing(ClockKind::Awake, true);
    let log = Rc::new(RefCell::new(Vec::new()));
    let elapsed = Rc::new(RefCell::new(Duration::ZERO));
    let mut ops = StubOps::new(&clock, Rc::clone(&log), Rc::clone(&elapsed));
    let mut ordinary = CommandSpec::hung(DetachKind::Ordinary, 3604);
    ordinary.spawn_cost = Duration::from_millis(9_990);
    ordinary.advance_on_try_wait = Some((1, Duration::from_millis(10)));
    ops.push_command(ordinary);
    ops.push_command(CommandSpec::exits(DetachKind::Lazy, Duration::ZERO, true));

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
        sleeps_since_spawn(&log, DetachKind::Ordinary, true),
        [],
        "9.99 s launch plus 10 ms first poll reaches 10 s on boot time with no further sleep"
    );
    assert_single_ordinary_clock_error(&detach);
}

#[test]
fn f98c_neither_clock_before_launch_ends_attempt_by_sleeps_alone() {
    let clock = new_clock();
    let end = BootDeadline::after(clock.boot().unwrap(), Duration::from_secs(30)).unwrap();
    clock.set_failing(ClockKind::Awake, true);
    clock.set_failing(ClockKind::Boot, true);
    let log = Rc::new(RefCell::new(Vec::new()));
    let elapsed = Rc::new(RefCell::new(Duration::ZERO));
    let mut ops = StubOps::new(&clock, Rc::clone(&log), Rc::clone(&elapsed));
    ops.max_sleeps = 10;
    ops.push_command(CommandSpec::hung(DetachKind::Ordinary, 3605));
    ops.push_command(CommandSpec::exits(DetachKind::Lazy, Duration::ZERO, true));

    let detach = run_ordinary_detach(
        Path::new(TARGET),
        MOUNT_ID,
        end,
        Duration::from_millis(35),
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
            name: "umount (pid 3605)".into(),
        }]
    );
    assert_eq!(
        sleeps_since_spawn(&log, DetachKind::Ordinary, true),
        [
            Duration::from_millis(10),
            Duration::from_millis(10),
            Duration::from_millis(10),
            Duration::from_millis(5),
        ],
        "with neither clock available before launch, sleeps alone must end the attempt"
    );
    assert_single_ordinary_clock_error(&detach);
}

#[test]
fn f98c_recovered_awake_takes_over_when_boot_fails() {
    let clock = new_clock();
    let end = BootDeadline::after(clock.boot().unwrap(), Duration::from_secs(30)).unwrap();
    clock.set_failing(ClockKind::Awake, true);
    let log = Rc::new(RefCell::new(Vec::new()));
    let elapsed = Rc::new(RefCell::new(Duration::ZERO));
    let mut ops = StubOps::new(&clock, Rc::clone(&log), Rc::clone(&elapsed));
    let mut ordinary = CommandSpec::hung(DetachKind::Ordinary, 3606);
    ordinary.advance_on_try_wait = Some((3, Duration::from_millis(9_980)));
    ops.push_command(ordinary);
    ops.push_command(CommandSpec::exits(DetachKind::Lazy, Duration::ZERO, true));
    ops.on_sleep(|count, step, clock, _, _| {
        clock.advance(step).unwrap();
        if count == 1 {
            clock.set_failing(ClockKind::Awake, false);
        } else if count == 2 {
            clock.set_failing(ClockKind::Boot, true);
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
        sleeps_since_spawn(&log, DetachKind::Ordinary, true),
        [Duration::from_millis(10), Duration::from_millis(10)],
        "recovered awake clock must measure the slow poll after boot fails"
    );
    assert_single_ordinary_clock_error(&detach);
}

#[test]
fn f98c_regressed_awake_falls_back_to_boot_on_slow_poll() {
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
    let mut ordinary = CommandSpec::hung(DetachKind::Ordinary, 3607);
    ordinary.advance_on_try_wait = Some((2, Duration::from_millis(9_990)));
    ops.push_command(ordinary);
    ops.push_command(CommandSpec::exits(DetachKind::Lazy, Duration::ZERO, true));
    ops.on_sleep(|count, step, clock, _, _| {
        clock.advance(step).unwrap();
        if count == 1 {
            clock
                .regress(ClockKind::Awake, Duration::from_millis(10_001))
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

    assert_eq!(report.verdict, RunVerdict::Failed);
    assert_eq!(exit_status(&report), ExitCode::FAILURE);
    assert_eq!(report.detach.status, DetachStatus::Confirmed);
    assert!(report.detach.timed_out);
    assert!(!report.detach.timely);
    assert_eq!(
        sleeps_since_spawn(&log, DetachKind::Ordinary, true),
        [Duration::from_millis(10)],
        "when awake goes back, boot difference must still bound the slow poll"
    );
}

#[test]
fn f98c_single_awake_gap_with_boot_dead_counts_time_across_recovery() {
    let clock = new_clock();
    let end = BootDeadline::after(clock.boot().unwrap(), Duration::from_secs(30)).unwrap();
    clock.set_failing(ClockKind::Boot, true);
    let log = Rc::new(RefCell::new(Vec::new()));
    let elapsed = Rc::new(RefCell::new(Duration::ZERO));
    let mut ops = StubOps::new(&clock, Rc::clone(&log), Rc::clone(&elapsed));
    let mut ordinary = CommandSpec::hung(DetachKind::Ordinary, 3608);
    ordinary.advance_on_try_wait = Some((2, Duration::from_millis(9_980)));
    ops.push_command(ordinary);
    ops.push_command(CommandSpec::exits(DetachKind::Lazy, Duration::ZERO, true));
    ops.on_sleep(|count, step, clock, _, _| {
        clock.advance(step).unwrap();
        if count == 1 {
            clock.set_failing(ClockKind::Awake, true);
        } else if count == 2 {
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
        sleeps_since_spawn(&log, DetachKind::Ordinary, true),
        [Duration::from_millis(10), Duration::from_millis(10)],
        "a single failed awake observation must keep the prior awake mark across recovery"
    );
    assert_single_ordinary_clock_error(&detach);
}

#[test]
fn f98c_after_awake_regression_later_awake_time_counts_again() {
    let clock = new_clock();
    let end = BootDeadline::after(clock.boot().unwrap(), Duration::from_secs(30)).unwrap();
    clock.set_failing(ClockKind::Boot, true);
    let log = Rc::new(RefCell::new(Vec::new()));
    let elapsed = Rc::new(RefCell::new(Duration::ZERO));
    let mut ops = StubOps::new(&clock, Rc::clone(&log), Rc::clone(&elapsed));
    let mut ordinary = CommandSpec::hung(DetachKind::Ordinary, 3609);
    ordinary.advance_on_try_wait = Some((3, Duration::from_millis(9_980)));
    ops.push_command(ordinary);
    ops.push_command(CommandSpec::exits(DetachKind::Lazy, Duration::ZERO, true));
    ops.on_sleep(|count, step, clock, _, _| {
        clock.advance(step).unwrap();
        if count == 1 {
            clock
                .regress(ClockKind::Awake, Duration::from_secs(10))
                .unwrap();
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
        sleeps_since_spawn(&log, DetachKind::Ordinary, true),
        [Duration::from_millis(10), Duration::from_millis(10)],
        "after awake goes back, later awake progress from the regressed reading must count"
    );
    assert_single_ordinary_clock_error(&detach);
}

#[test]
fn f98c_staggered_sample_keeps_boot_elapsed_when_awake_later_fails() {
    let base = new_clock();
    let end = BootDeadline::after(base.boot().unwrap(), Duration::from_secs(30)).unwrap();
    // Sample 1: start before launch (0 ms);
    // Sample 2: turn 1 after 9,981 ms launch, staggered so awake=9,981 ms and boot=9,990 ms;
    // Sleep 1 (10 ms) advances boot to 10,000 ms and fails awake -> no further sleep.
    let clock = FailSampleClock::new(&base, 0).with_boot_skew(2, Duration::from_millis(9));
    let log = Rc::new(RefCell::new(Vec::new()));
    let elapsed = Rc::new(RefCell::new(Duration::ZERO));
    let mut ops = StubOps::new(&base, Rc::clone(&log), Rc::clone(&elapsed));
    let mut ordinary = CommandSpec::hung(DetachKind::Ordinary, 3610);
    ordinary.spawn_cost = Duration::from_millis(9_981);
    ops.push_command(ordinary);
    ops.push_command(CommandSpec::exits(DetachKind::Lazy, Duration::ZERO, true));
    ops.on_sleep(|count, step, clock, _, _| {
        clock.advance(step).unwrap();
        if count == 1 {
            clock.set_failing(ClockKind::Awake, true);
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
        sleeps_since_spawn(&log, DetachKind::Ordinary, true),
        [Duration::from_millis(10)],
        "boot reading at 9,990 ms plus 10 ms sleep reaches 10,000 ms with no further sleep"
    );
    assert_single_ordinary_clock_error(&detach);
}

#[test]
fn f98c_suspend_not_charged_while_awake_works_then_boot_bounds_after_awake_fails() {
    let clock = new_clock();
    let end = BootDeadline::after(clock.boot().unwrap(), Duration::from_secs(30)).unwrap();
    let log = Rc::new(RefCell::new(Vec::new()));
    let elapsed = Rc::new(RefCell::new(Duration::ZERO));
    let mut ops = StubOps::new(&clock, Rc::clone(&log), Rc::clone(&elapsed));
    ops.push_command(CommandSpec::hung(DetachKind::Ordinary, 3611));
    ops.push_command(CommandSpec::exits(DetachKind::Lazy, Duration::ZERO, true));
    ops.on_sleep(|count, step, clock, _, _| {
        if count == 1 {
            clock.suspend(Duration::from_secs(125)).unwrap();
        }
        clock.advance(step).unwrap();
        if count == 2 {
            clock.set_failing(ClockKind::Awake, true);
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
        sleeps_since_spawn(&log, DetachKind::Ordinary, true),
        [Duration::from_millis(10), Duration::from_millis(10)],
        "suspend must not be charged while awake works, and boot's figure ends the wait once awake fails"
    );
    assert_single_ordinary_clock_error(&detach);
}

#[test]
fn f98c_late_boot_mark_adopts_larger_elapsed_measured_by_awake() {
    let clock = new_clock();
    let end = BootDeadline::after(clock.boot().unwrap(), Duration::from_secs(30)).unwrap();
    // 0 ms: awake only (boot failing);
    // 5,000 ms: boot only (first boot reading after launch);
    // 5,010 ms: both clocks (awake measures the whole 5,010 ms gap);
    // 10,000 ms: boot only (4,990 ms after 5,010 ms -> reaches 10 s limit).
    clock.set_failing(ClockKind::Boot, true);
    let log = Rc::new(RefCell::new(Vec::new()));
    let elapsed = Rc::new(RefCell::new(Duration::ZERO));
    let mut ops = StubOps::new(&clock, Rc::clone(&log), Rc::clone(&elapsed));
    let mut ordinary = CommandSpec::hung(DetachKind::Ordinary, 3612);
    ordinary.advance_on_try_wait = Some((4, Duration::from_millis(4_980)));
    ops.push_command(ordinary);
    ops.push_command(CommandSpec::exits(DetachKind::Lazy, Duration::ZERO, true));
    ops.on_sleep(|count, step, clock, _, _| match count {
        1 => {
            clock.advance(Duration::from_millis(5_000)).unwrap();
            clock.set_failing(ClockKind::Awake, true);
            clock.set_failing(ClockKind::Boot, false);
        }
        2 => {
            clock.advance(step).unwrap();
            clock.set_failing(ClockKind::Awake, false);
        }
        3 => {
            clock.advance(step).unwrap();
            clock.set_failing(ClockKind::Awake, true);
        }
        _ => clock.advance(step).unwrap(),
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
        sleeps_since_spawn(&log, DetachKind::Ordinary, true),
        [
            Duration::from_millis(10),
            Duration::from_millis(10),
            Duration::from_millis(10),
        ],
        "boot mark at 5,010 ms must adopt the larger elapsed measured by awake so 10,000 ms ends the wait"
    );
    assert_single_ordinary_clock_error(&detach);
}
