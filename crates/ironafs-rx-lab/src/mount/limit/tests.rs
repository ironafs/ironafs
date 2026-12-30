// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The boot handoff, watcher decisions and parent verdict without a mount.

use std::{
    cell::{Cell, RefCell},
    panic::{AssertUnwindSafe, catch_unwind, resume_unwind},
    sync::atomic::{AtomicBool, AtomicUsize, Ordering},
};

use ironafs_test_support::SeededClock;
use ironafs_time::{AwakeInstant, ClockKind, WallTime};

use super::*;

fn clock(boot: u64) -> SeededClock {
    SeededClock::starting_at(
        BootInstant::from_nanos(boot),
        AwakeInstant::from_nanos(0),
        WallTime::UNIX_EPOCH,
    )
}

#[test]
fn parent_sets_absolute_times_and_refuses_overflow() {
    let start = 1_000_000_000;
    let times = RunTimes::new(&clock(start), RunMode::Lab).unwrap();
    assert!(
        times
            .mark()
            .has_passed(BootInstant::from_nanos(91_000_000_000))
    );
    assert!(
        times
            .end()
            .has_passed(BootInstant::from_nanos(121_000_000_000))
    );
    assert_eq!(
        times,
        RunTimes::from_nanos(start, 91_000_000_000, 121_000_000_000)
    );
    assert!(RunTimes::new(&clock(u64::MAX), RunMode::Lab).is_err());
}

#[test]
fn handoff_refuses_each_bound_independently() {
    let clock = clock(0);
    let seconds = |start: u64, mark: u64, end: u64| {
        RunTimes::from_nanos(
            start * 1_000_000_000,
            mark * 1_000_000_000,
            end * 1_000_000_000,
        )
    };
    assert!(seconds(0, 90, 120).validate(&clock, RunMode::Lab).is_ok());
    assert!(seconds(0, 90, 121).validate(&clock, RunMode::Lab).is_err());
    assert!(seconds(0, 91, 120).validate(&clock, RunMode::Lab).is_err());
    assert!(seconds(0, 14, 16).validate(&clock, RunMode::Models).is_ok());
    assert!(
        seconds(0, 14, 17)
            .validate(&clock, RunMode::Models)
            .is_err()
    );
    assert!(
        seconds(0, 15, 16)
            .validate(&clock, RunMode::Models)
            .is_err()
    );
    assert_eq!(RunMode::Lab.detach_wait(), Duration::from_secs(10));
    assert!(RunMode::Models.detach_wait() * 2 < Duration::from_secs(2));
}

#[test]
fn handoff_requires_order_and_a_clean_sample() {
    let now = 1_000;
    let clock = clock(now);
    let end = 30_000_002_000;
    let good = RunTimes::from_nanos(now - 1, now + 1, end);
    let validated = good.validate(&clock, RunMode::Lab).unwrap();
    assert_eq!(validated.boot, BootInstant::from_nanos(now));
    assert_eq!(validated.doubt.boot, 0);
    for times in [
        RunTimes::from_nanos(now + 1, now + 2, end),
        RunTimes::from_nanos(now - 1, now, end),
        RunTimes::from_nanos(now - 1, end + 1, end),
    ] {
        assert!(times.validate(&clock, RunMode::Lab).is_err(), "{times:?}");
    }
    clock.set_failing(ClockKind::Boot, true);
    assert!(good.validate(&clock, RunMode::Lab).is_err());
    clock.set_failing(ClockKind::Boot, false);
    assert!(good.validate(&clock, RunMode::Lab).is_err());
}

#[test]
fn mark_waits_in_short_steps_on_boot_time() {
    let clock = clock(0);
    let steps = RefCell::new(Vec::new());
    let mark = BootDeadline::at(BootInstant::from_nanos(25_000_000));
    watch_mark(&clock, mark, |step| {
        steps.borrow_mut().push(step);
        clock.advance(step).unwrap();
        assert!(steps.borrow().len() <= 3);
    });
    assert_eq!(steps.into_inner(), [10, 10, 5].map(Duration::from_millis));
}

#[test]
fn mark_watcher_stops_after_a_suspend_crosses_the_mark() {
    let clock = clock(0);
    let steps = RefCell::new(Vec::new());
    let mark = BootDeadline::at(BootInstant::from_nanos(100_000_000));
    watch_mark(&clock, mark, |step| {
        assert!(steps.borrow().is_empty());
        steps.borrow_mut().push(step);
        clock.suspend(Duration::from_secs(2)).unwrap();
    });
    assert_eq!(steps.into_inner(), [STEP]);
    assert_eq!(clock.awake().unwrap().as_nanos(), 0);
}

#[test]
fn mark_watcher_continues_after_a_suspend_that_ends_before_the_mark() {
    let clock = clock(0);
    let steps = RefCell::new(Vec::new());
    let mark = BootDeadline::at(BootInstant::from_nanos(100_000_000));
    watch_mark(&clock, mark, |step| {
        assert!(steps.borrow().len() < 2);
        steps.borrow_mut().push(step);
        if steps.borrow().len() == 1 {
            clock.suspend(Duration::from_millis(97)).unwrap();
        } else {
            clock.advance(step).unwrap();
        }
    });
    assert_eq!(steps.into_inner(), [10, 3].map(Duration::from_millis));
    assert_eq!(clock.awake().unwrap().as_nanos(), 3_000_000);
}

#[test]
fn mark_watcher_stops_on_a_failed_or_regressed_read() {
    for fail in [false, true] {
        let clock = clock(100);
        let mark = BootDeadline::at(BootInstant::from_nanos(1_000));
        let steps = RefCell::new(Vec::new());
        watch_mark(&clock, mark, |step| {
            assert!(steps.borrow().is_empty());
            steps.borrow_mut().push(step);
            if fail {
                clock.set_failing(ClockKind::Boot, true);
            } else {
                clock
                    .regress(ClockKind::Boot, Duration::from_nanos(1))
                    .unwrap();
            }
        });
        assert_eq!(steps.into_inner(), [Duration::from_nanos(900)]);
    }
}

#[test]
fn pipe_retries_only_an_interrupted_read() {
    for result in [Ok(0), Ok(1), Err(io::ErrorKind::BrokenPipe)] {
        let mut reads = [Err(io::ErrorKind::Interrupted), result]
            .into_iter()
            .map(|result| result.map_err(io::Error::from));
        watch_parent(&mut PipeScript(&mut reads));
        assert!(reads.next().is_none());
    }
}

struct PipeScript<'a>(&'a mut dyn Iterator<Item = io::Result<usize>>);

impl Read for PipeScript<'_> {
    fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
        self.0.next().unwrap()
    }
}

#[test]
fn pipe_does_not_drop_a_permanent_read_error() {
    #[derive(Debug)]
    struct ErrorOnDrop;

    impl Drop for ErrorOnDrop {
        fn drop(&mut self) {
            panic!("pipe watcher dropped the read error before cutoff");
        }
    }

    impl std::fmt::Display for ErrorOnDrop {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str("scripted pipe error")
        }
    }

    impl std::error::Error for ErrorOnDrop {}

    let mut reads = [Err(io::Error::other(ErrorOnDrop))].into_iter();
    watch_parent(&mut PipeScript(&mut reads));
    assert!(reads.next().is_none());
}

#[test]
fn dump_suppression_failure_refuses_to_start() {
    let started = Cell::new(false);
    let error = with_dumps_disabled(
        || Err(io::ErrorKind::PermissionDenied.into()),
        || {
            started.set(true);
            Ok(())
        },
    )
    .unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::PermissionDenied);
    assert!(!started.get());
}

struct ReplyProbe<'a> {
    writes: &'a AtomicUsize,
    during_io: &'a (dyn Fn() + Send + Sync),
}

impl Device for ReplyProbe<'_> {
    fn receive(&self, _: &mut [u8]) -> io::Result<usize> {
        (self.during_io)();
        Ok(0)
    }

    fn send(&self, reply: &[u8]) -> io::Result<usize> {
        self.writes.fetch_add(1, Ordering::Relaxed);
        (self.during_io)();
        Ok(reply.len())
    }
}

#[test]
fn serving_thread_cuts_off_before_writing_at_mark_or_on_clock_fault() {
    for fault in ["mark", "regressed", "failed"] {
        let writes = AtomicUsize::new(0);
        let clock = clock(100);
        let limit = ProcessLimit {
            times: RunTimes::from_nanos(100, 101, 102),
            #[cfg(target_os = "linux")]
            handoff: clock.sample().unwrap(),
            #[cfg(target_os = "linux")]
            mode: RunMode::Models,
            clock,
            cutoff: || resume_unwind(Box::new("cut off")),
        };
        let device = TimedDevice {
            device: ReplyProbe {
                writes: &writes,
                during_io: &|| {},
            },
            limit: &limit,
        };
        let clock = &limit.clock;
        assert_eq!(device.send(b"first").unwrap(), 5);
        match fault {
            "mark" => clock.advance(Duration::from_nanos(1)).unwrap(),
            "regressed" => clock
                .regress(ClockKind::Boot, Duration::from_nanos(1))
                .unwrap(),
            _ => clock.set_failing(ClockKind::Boot, true),
        }
        let cutoff = catch_unwind(AssertUnwindSafe(|| device.send(b"owed")))
            .expect_err("serving thread returned to the driver");
        assert_eq!(cutoff.downcast_ref::<&str>(), Some(&"cut off"));
        assert_eq!(
            writes.load(Ordering::Relaxed),
            1,
            "owed reply escaped on {fault}"
        );
    }
}

#[test]
fn serving_thread_checks_before_receive_and_after_device_io() {
    for (operation, already_at_mark) in [("receive", true), ("receive", false), ("send", false)] {
        let clock = clock(100);
        let limit = ProcessLimit {
            times: RunTimes::from_nanos(100, 101, 102),
            #[cfg(target_os = "linux")]
            handoff: clock.sample().unwrap(),
            #[cfg(target_os = "linux")]
            mode: RunMode::Models,
            clock,
            cutoff: || resume_unwind(Box::new("cut off")),
        };
        let entered = AtomicBool::new(false);
        let writes = AtomicUsize::new(0);
        let device = TimedDevice {
            device: ReplyProbe {
                writes: &writes,
                during_io: &|| {
                    entered.store(true, Ordering::Relaxed);
                    limit.clock.advance(Duration::from_nanos(1)).unwrap();
                },
            },
            limit: &limit,
        };
        if already_at_mark {
            limit.clock.advance(Duration::from_nanos(1)).unwrap();
        }
        let verdict = catch_unwind(AssertUnwindSafe(|| {
            if operation == "receive" {
                device.receive(&mut []).unwrap()
            } else {
                device.send(b"owed").unwrap()
            }
        }));
        assert_eq!(
            entered.load(Ordering::Relaxed),
            !already_at_mark,
            "{operation} entered the device at the mark"
        );
        assert_eq!(
            writes.load(Ordering::Relaxed),
            usize::from(operation == "send")
        );
        let cutoff = verdict
            .err()
            .unwrap_or_else(|| panic!("{operation} returned to the driver at the mark"));
        assert_eq!(cutoff.downcast_ref::<&str>(), Some(&"cut off"));
    }
}

#[test]
fn parent_verdict_requires_both_timely_observations_and_success() {
    for (child, before_mark, before_end, want) in [
        (ChildEnd::Success, true, true, RunVerdict::Good),
        (ChildEnd::Failure, true, true, RunVerdict::Failed),
        (ChildEnd::Success, false, true, RunVerdict::Failed),
        (ChildEnd::Success, true, false, RunVerdict::Failed),
        (ChildEnd::Aborted, true, true, RunVerdict::CutOff),
        (ChildEnd::Aborted, false, false, RunVerdict::CutOff),
    ] {
        assert_eq!(
            RunVerdict::from_observations(child, before_mark, before_end),
            want
        );
    }
}

pub(in crate::mount) struct FailingSink {
    kind: io::ErrorKind,
    only_matching: Option<&'static [u8]>,
    pub(in crate::mount) failed: usize,
    pub(in crate::mount) written: Vec<u8>,
}

impl FailingSink {
    pub(in crate::mount) const fn always(kind: io::ErrorKind) -> Self {
        Self {
            kind,
            only_matching: None,
            failed: 0,
            written: Vec::new(),
        }
    }

    pub(in crate::mount) const fn matching(kind: io::ErrorKind, needle: &'static [u8]) -> Self {
        Self {
            kind,
            only_matching: Some(needle),
            failed: 0,
            written: Vec::new(),
        }
    }
}

impl Write for FailingSink {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let should_fail = match self.only_matching {
            None => true,
            Some(needle) => buf.windows(needle.len()).any(|w| w == needle),
        };
        if should_fail {
            self.failed += 1;
            return Err(io::Error::new(self.kind, "sink write failed"));
        }
        self.written.extend_from_slice(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        if self.only_matching.is_none() {
            return Err(io::Error::new(self.kind, "sink flush failed"));
        }
        Ok(())
    }
}

#[test]
fn final_diagnostics_ignore_sink_failure_and_preserve_exit_status() {
    for kind in [io::ErrorKind::BrokenPipe, io::ErrorKind::StorageFull] {
        let mut sink = FailingSink::always(kind);
        write_final_diagnostic(&mut sink, format_args!("final line"));
        assert_eq!(
            report_timed_verdict(RunVerdict::Failed, &mut sink),
            RunVerdict::Failed
        );
        assert_eq!(
            report_timed_verdict(RunVerdict::CutOff, &mut sink),
            RunVerdict::CutOff
        );
        assert_eq!(
            report_timed_verdict(RunVerdict::Good, &mut sink),
            RunVerdict::Good
        );
        assert_eq!(
            finish_mount_result(Ok(RunVerdict::Good), &mut sink),
            ExitCode::SUCCESS
        );
        assert_eq!(
            finish_mount_result(Ok(RunVerdict::CutOff), &mut sink),
            ExitCode::FAILURE
        );
        assert_eq!(
            finish_mount_result(Ok(RunVerdict::Failed), &mut sink),
            ExitCode::FAILURE
        );
        assert_eq!(
            finish_mount_result(Err(io::Error::other("startup failed")), &mut sink),
            ExitCode::FAILURE
        );
    }

    let mut out = Vec::new();
    assert_eq!(
        report_timed_verdict(RunVerdict::Failed, &mut out),
        RunVerdict::Failed
    );
    assert_eq!(
        String::from_utf8(out).unwrap(),
        "mount failed: child exit or detach did not satisfy the run limit\n"
    );

    let mut out = Vec::new();
    assert_eq!(
        finish_mount_result(Ok(RunVerdict::CutOff), &mut out),
        ExitCode::FAILURE
    );
    assert_eq!(String::from_utf8(out).unwrap(), "mount failed: cut off\n");

    let mut out = Vec::new();
    assert_eq!(
        finish_mount_result(Err(io::Error::other("boom")), &mut out),
        ExitCode::FAILURE
    );
    assert_eq!(String::from_utf8(out).unwrap(), "mount failed: boom\n");
}
