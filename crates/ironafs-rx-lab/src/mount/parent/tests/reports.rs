// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Cutoff and detach verdicts and diagnostics.

use super::*;

#[cfg(unix)]
#[test]
fn untimed_mount_reports_child_and_detach_failures_together() {
    use std::os::unix::process::ExitStatusExt as _;
    use std::process::ExitStatus;

    for (child, reason) in [
        (Ok(ExitStatus::from_raw(7 << 8)), "exit status: 7"),
        (
            Err(io::Error::other("child wait broke")),
            "child wait broke",
        ),
    ] {
        let detach = DetachOutcome {
            status: DetachStatus::Confirmed,
            timed_out: true,
            ..DetachOutcome::default()
        };
        let error = finish_untimed_mount(child, detach).unwrap_err().to_string();
        assert!(error.contains(reason), "{error}");
        assert!(error.contains("detach timed out"), "{error}");
    }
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
    assert_eq!(exit_status(&report), ExitCode::FAILURE);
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
    assert_eq!(exit_status(&report), ExitCode::FAILURE);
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
    assert_eq!(exit_status(&report), ExitCode::FAILURE);
    assert_eq!(report.detach.status, DetachStatus::Confirmed);
    assert!(!report.detach.timely);
    let diag = diagnostics(&report.detach);
    assert!(
        diag.contains("detach was not proved before the run end"),
        "{diag}"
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
    let (report, _, _) = super::cutoff::forced_detach_at_trigger_failure(false, 3502);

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
