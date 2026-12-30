// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Cutoff wait budgets, clock faults and polling boundaries.

use super::*;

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
fn f98b_failed_sample_after_slow_launch_observes_boot_and_latches_timeout() {
    let clock = new_clock();
    let times = custom_times(&clock, Duration::from_millis(10), Duration::from_secs(30));
    let log = Rc::new(RefCell::new(Vec::new()));
    let elapsed = Rc::new(RefCell::new(Duration::ZERO));
    let mut child = StubProcess::unreapable_child(Rc::clone(&log), Rc::clone(&elapsed));
    let mut ops = StubOps::new(&clock, Rc::clone(&log), Rc::clone(&elapsed));
    let mut forced = CommandSpec::hung(DetachKind::ForcedLazy, 2010);
    forced.spawn_cost = Duration::from_millis(9_990);
    forced.fail_clock_on_spawn = Some(ClockKind::Awake);
    forced.advance_on_try_wait = Some((1, Duration::from_millis(10)));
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
    assert_eq!(exit_status(&report), 1);
    assert_eq!(ops.sleeps, 1, "must not sleep after failed cutoff sample");
    assert!(
        report.detach.timed_out,
        "expired budget observed via boot on failed cutoff sample must report timed out"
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
fn f98b_regressed_awake_falls_back_to_boot_on_slow_poll() {
    let clock = new_clock();
    let times = custom_times(&clock, Duration::from_millis(10), Duration::from_secs(30));
    let log = Rc::new(RefCell::new(Vec::new()));
    let elapsed = Rc::new(RefCell::new(Duration::ZERO));
    let mut child = StubProcess::unreapable_child(Rc::clone(&log), Rc::clone(&elapsed));
    let mut ops = StubOps::new(&clock, Rc::clone(&log), Rc::clone(&elapsed));
    let mut forced = CommandSpec::hung(DetachKind::ForcedLazy, 2011);
    forced.advance_on_try_wait = Some((2, Duration::from_millis(9_990)));
    ops.push_command(forced);
    ops.on_sleep(|count, step, clock, _, _| {
        clock.advance(step).unwrap();
        if count == 2 {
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

    assert_eq!(report.verdict, RunVerdict::CutOff);
    assert_eq!(exit_status(&report), 1);
    assert!(report.detach.timed_out);
    assert!(!report.detach.timely);
    assert_eq!(
        sleeps_since_spawn(&log, DetachKind::ForcedLazy, false),
        [Duration::from_millis(10)],
        "cutoff path must fall back to boot when awake regresses before a slow poll"
    );
}
