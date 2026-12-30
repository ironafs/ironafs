// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Serving child outcomes and the SIGCHLD disposition check.

use super::*;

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
    assert_eq!(exit_status(&report), ExitCode::FAILURE);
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
    assert_eq!(exit_status(&report), ExitCode::FAILURE);
    assert_eq!(report.detach.status, DetachStatus::Confirmed);
    assert!(report.detach.timely);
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
