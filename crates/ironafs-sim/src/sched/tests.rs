// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The baton scheduler, in one process: tasks run one at a time in an
//! order drawn from the seed; grants, wakes and panics never lose the
//! baton; time moves by step cost and jumps; fairness, the budget and the
//! live-task cap hold.

use std::io::{self, Write};
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;

use ironafs_time::{Clock, ClockError, ClockKind, Deadline, Stamp, Waited};

use super::{
    Body, Config, Failure, Outcome, Polled, Push, Run, SchedPlants, Served, Setup, Shared, State,
    TaskCx, Wait, World, prepare, run, task,
};
use crate::replay::Replay;
use crate::scenario::{boot_deadline, pause, segregation};
use crate::trace::{
    Entry, EventKind, How, TaskId, chosen_identities, decisions, terminal, waited_name,
};

#[track_caller]
fn boot_in(cx: &TaskCx, after: Duration) -> Deadline {
    boot_deadline(cx, after).unwrap()
}

#[track_caller]
#[expect(
    clippy::disallowed_methods,
    reason = "the tests count the awake deadline from their starting sample"
)]
fn awake_in(start: &Stamp, after: Duration) -> Deadline {
    Deadline::awake_after(start, start, after).unwrap()
}

/// Yields once, to a deadline that has already passed.
#[track_caller]
fn step(cx: &TaskCx) {
    pause(cx, Duration::ZERO).unwrap();
}

fn run_with(config: &Config, scenario: impl FnOnce(&mut Setup)) -> Outcome {
    run(config, None, None, scenario)
}

#[test]
fn one_task_runs_to_its_end() {
    let outcome = run_with(&Config::new("one", 5), |setup| {
        setup.task("only", |cx: &TaskCx| cx.op("hello", "world", None));
    });
    assert_eq!(outcome.failure, None);
    assert_eq!(
        outcome.trace,
        "ironafs-sim trace 3\n\
         d0 sched run one seed=5 incarnation=0 plants=-\n\
         d0 sched spawn t0 only\n\
         d0 sched decide [t0] pick=0 drawn draws=1 at="
            .to_owned()
            + &decisions(&outcome.trace)[0].at.to_string()
            + "\nd0 t0 op hello world\n\
               d0 t0 end returned\n\
               d1 sched end ok\n"
    );
}

struct RefuseLine(&'static [u8]);

impl Write for RefuseLine {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        if bytes.ends_with(self.0) {
            return Err(io::ErrorKind::BrokenPipe.into());
        }
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[test]
fn a_failed_terminal_write_reports_a_host_failure() {
    let outcome = run(
        &Config::new("terminal-write", 1),
        Some(Box::new(RefuseLine(b" sched end ok"))),
        None,
        |setup| setup.task("worker", |_| {}),
    );
    assert_eq!(outcome.failure, Some(Failure::Host("trace-output")));
    assert_eq!(
        terminal(&outcome.trace),
        Some("end failed host:trace-output")
    );

    let mut stderr = Vec::new();
    let exit = crate::child::main(
        ["run", "sample", "1"].map(str::to_owned),
        &mut io::empty(),
        Box::new(RefuseLine(b" sched end ok")),
        &mut stderr,
    );
    assert_eq!(exit, crate::child::Exit::SimulatorError);
    assert!(stderr.starts_with(b"host:trace-output\n"));
}

#[test]
fn a_terminal_replay_mismatch_takes_precedence_over_a_failed_write() {
    let config = Config::new("terminal-replay", 1);
    let scenario = |setup: &mut Setup| setup.task("worker", |_| {});
    let original = run_with(&config, scenario);
    let prefix = original.trace.strip_suffix("d1 sched end ok\n").unwrap();
    let edited = format!("{prefix}d1 sched end failed invariant:planted\n");
    let outcome = run(
        &config,
        Some(Box::new(RefuseLine(b" sched end ok"))),
        Some(Replay::from_trace(&edited)),
        scenario,
    );
    assert_eq!(outcome.failure, Some(Failure::Diverged { decision: 1 }));
}

/// Leave live slots with no threads to return their grants.
fn run_without_threads(names: &[&'static str]) -> Run {
    let mut config = Config::new("teardown", 1);
    config.plants.grant_before_spawn = true;
    config.watchdog = Duration::ZERO;
    let mut run = Run::new(&config, None, None, None);
    let worker = |name| -> (&'static str, Body) { (name, Box::new(|_| {})) };
    run.start(names.iter().copied().map(worker).collect());
    for slot in run.shared.lock().tasks.values_mut() {
        slot.unspawned = None;
    }
    run
}

#[track_caller]
fn failed_teardown(failure: Option<Failure>, replay: Option<&str>) -> Outcome {
    let run = run_without_threads(&["worker"]);
    let shared = Arc::clone(&run.shared);
    shared.lock().replay = replay.map(Replay::from_trace);
    let outcome = run.finish(failure);
    assert_eq!(shared.lock().holder, Some(TaskId(0)));
    outcome
}

#[test]
fn a_failed_teardown_grant_preserves_replay_divergence() {
    let mismatch = failed_teardown(Some(Failure::Budget), Some("d0 sched end ok\n"));
    let unused = failed_teardown(None, Some("d0 sched end ok\nd1 sched end ok\n"));
    let diverged = Some(Failure::Diverged { decision: 0 });
    assert_eq!(
        [mismatch.failure, unused.failure],
        [diverged.clone(), diverged]
    );
}

#[test]
fn a_failed_teardown_grant_fails_an_otherwise_clean_run() {
    let exhausted = failed_teardown(None, Some("d0 sched end ok\n"));
    let plain = failed_teardown(None, None);
    let lost = Some(Failure::LostBaton {
        task: TaskId(0),
        last_yield: None,
        decision: 0,
    });
    assert_eq!([exhausted.failure, plain.failure], [lost.clone(), lost]);
    for trace in [exhausted.trace, plain.trace] {
        assert_eq!(terminal(&trace), Some("end failed lost-baton:t0"));
        assert_eq!(trace.matches(" sched end ").count(), 1);
    }
}

#[test]
fn a_late_task_end_leaves_the_teardown_baton_with_its_holder() {
    let run = run_without_threads(&["late", "worker"]);
    let shared = Arc::clone(&run.shared);
    let late = TaskId(0);
    let worker = TaskId(1);
    let gate = Arc::clone(&shared.lock().tasks[&late].condvar);
    let failure = run.grant(shared.lock(), late).err();
    let outcome = run.finish(failure);
    assert_eq!(
        outcome.failure,
        Some(Failure::LostBaton {
            task: late,
            last_yield: None,
            decision: 0,
        })
    );
    assert_eq!(shared.lock().holder, Some(worker));
    // The late task sees its posted grant only after teardown grants the worker.
    task::main(Arc::clone(&shared), late, gate, Box::new(|_| {}));
    assert_eq!(shared.lock().holder, Some(worker));
}

#[test]
fn a_failed_grant_preserves_an_earlier_trace_write_failure() {
    let mut run = run_without_threads(&["worker"]);
    let shared = Arc::clone(&run.shared);
    // The decision write runs out of space before the grant times out.
    shared.lock().sink = Some(Box::new(&mut [] as &mut [u8]));
    let failure = run.drive(&mut [], &mut []);
    let outcome = run.finish(failure);
    assert_eq!(outcome.failure, Some(Failure::Host("trace-output")));
    assert_eq!(
        terminal(&outcome.trace),
        Some("end failed host:trace-output")
    );
    assert_eq!(shared.lock().tasks[&TaskId(0)].grants, 1);
}

#[test]
fn same_seed_gives_the_same_trace_and_seeds_explore_schedules() {
    let first = run_with(&Config::new("three", 1), segregation);
    let second = run_with(&Config::new("three", 1), segregation);
    assert_eq!(first.failure, None);
    assert_eq!(first.trace, second.trace);
    let schedules: std::collections::BTreeSet<Vec<Entry>> = (0..16)
        .map(|seed| chosen_identities(&run_with(&Config::new("three", seed), segregation).trace))
        .collect();
    assert!(schedules.len() > 8, "only {} schedules", schedules.len());
}

#[test]
fn grant_posted_before_the_thread_exists_is_kept() {
    let plain = run_with(&Config::new("three", 3), segregation);
    let mut config = Config::new("three", 3);
    config.plants = SchedPlants {
        grant_before_spawn: true,
        ..SchedPlants::default()
    };
    let planted = run_with(&config, segregation);
    assert_eq!(planted.failure, None);
    assert_eq!(planted.trace, plain.trace);
}

#[test]
fn spurious_wakes_change_nothing() {
    let plain = run_with(&Config::new("three", 4), segregation);
    let mut config = Config::new("three", 4);
    config.plants.spurious_wakes = true;
    let planted = run_with(&config, segregation);
    assert_eq!(planted.failure, None);
    assert_eq!(planted.trace, plain.trace);
}

#[test]
fn signal_raised_before_the_wait_is_not_lost() {
    for seed in 0..8 {
        let cell = Arc::new(Mutex::new(None));
        let raiser = Arc::clone(&cell);
        let outcomes = Arc::new(Mutex::new(Vec::new()));
        let record = Arc::clone(&outcomes);
        let outcome = run_with(&Config::new("signal", seed), move |setup| {
            setup.task("raiser", move |cx: &TaskCx| {
                let signal = cx.signal();
                cx.raise(signal);
                *raiser.lock().unwrap() = Some(signal);
            });
            setup.task("waiter", move |cx: &TaskCx| {
                let signal = loop {
                    if let Some(signal) = *cell.lock().unwrap() {
                        break signal;
                    }
                    step(cx);
                };
                let waited = cx.wait(Wait {
                    signal: Some(signal),
                    cancel: None,
                    deadline: boot_in(cx, Duration::from_secs(3_600)),
                });
                record.lock().unwrap().push(waited);
            });
        });
        assert_eq!(outcome.failure, None, "seed {seed}");
        assert_eq!(
            *outcomes.lock().unwrap(),
            vec![Waited::Signalled],
            "seed {seed}"
        );
    }
}

#[test]
fn lowering_a_raised_signal_clears_it_for_the_next_wait() {
    let outcome = run_with(&Config::new("lower", 1), |setup| {
        setup.task("waiter", |cx: &TaskCx| {
            let signal = cx.signal();
            cx.raise(signal);
            cx.lower(signal);
            let waited = cx.wait(Wait {
                signal: Some(signal),
                cancel: None,
                deadline: boot_in(cx, Duration::from_secs(1)),
            });
            assert_eq!(waited, Waited::DeadlinePassed);
        });
    });
    assert_eq!(outcome.failure, None, "{}", outcome.trace);
}

#[test]
fn cancel_takes_precedence_over_a_raised_signal_and_a_passed_deadline() {
    let outcomes = Arc::new(Mutex::new(Vec::new()));
    let record = Arc::clone(&outcomes);
    let outcome = run_with(&Config::new("precedence", 1), move |setup| {
        setup.task("waiter", move |cx: &TaskCx| {
            let signal = cx.signal();
            let cancel = cx.signal();
            cx.raise(signal);
            let both = |cx: &TaskCx| Wait {
                signal: Some(signal),
                cancel: Some(cancel),
                deadline: boot_in(cx, Duration::ZERO),
            };
            let mut seen = vec![cx.wait(Wait {
                deadline: boot_in(cx, Duration::from_secs(1)),
                ..both(cx)
            })];
            seen.push(cx.wait(both(cx)));
            cx.raise(cancel);
            seen.push(cx.wait(both(cx)));
            *record.lock().unwrap() = seen;
        });
    });
    assert_eq!(outcome.failure, None);
    assert_eq!(
        *outcomes.lock().unwrap(),
        vec![Waited::Signalled, Waited::DeadlinePassed, Waited::Cancelled]
    );
}

#[test]
fn a_parked_waiter_stays_enabled_after_a_clock_failure_clears() {
    let mut run = Run::new(&Config::new("clock", 1), None, None, None);
    let clock = Arc::clone(&run.shared.clock);
    run.start(vec![(
        "waiter",
        Box::new(|cx| {
            let waited = cx.wait(Wait {
                signal: None,
                cancel: None,
                deadline: boot_in(cx, Duration::from_secs(1)),
            });
            assert_eq!(waited, Waited::ClockFailed);
        }),
    )]);
    // Fail a different clock after the waiter parks and recover before
    // the scheduler reads the enabled list.
    let failure = run.drive(
        &mut [Box::new(move || {
            clock.set_failing(ClockKind::Wall, true);
            assert_eq!(clock.wall(), Err(ClockError::new(ClockKind::Wall)));
            clock.set_failing(ClockKind::Wall, false);
            clock.sample().unwrap();
            Ok(())
        })],
        &mut [],
    );
    let outcome = run.finish(failure);
    assert_eq!(outcome.failure, None);
    assert!(outcome.trace.contains("d1 t0 waited clock-failed\n"));
    assert!(!outcome.trace.contains(" sched time "));
}

#[test]
fn a_boot_failure_wakes_a_lone_awake_waiter_without_a_jump() {
    let mut run = Run::new(&Config::new("clock", 1), None, None, None);
    let clock = Arc::clone(&run.shared.clock);
    run.start(vec![(
        "awake",
        Box::new(|cx| {
            let deadline = awake_in(&cx.clock().sample().unwrap(), Duration::from_secs(1));
            assert_eq!(
                cx.wait(Wait {
                    signal: None,
                    cancel: None,
                    deadline
                }),
                Waited::ClockFailed
            );
        }),
    )]);
    let failure = run.drive(
        &mut [Box::new(move || {
            clock.set_failing(ClockKind::Boot, true);
            Ok(())
        })],
        &mut [],
    );
    let outcome = run.finish(failure);
    assert_eq!(outcome.failure, None, "{}", outcome.trace);
    assert!(outcome.trace.contains("d1 t0 waited clock-failed\n"));
    assert!(!outcome.trace.contains(" sched time "));
}

#[test]
fn a_boot_failure_enables_both_waiters_in_either_order_and_replays() {
    for kinds in [
        [ClockKind::Awake, ClockKind::Boot],
        [ClockKind::Boot, ClockKind::Awake],
    ] {
        let once = |replay| {
            let mut run = Run::new(&Config::new("clock", 1), None, replay, None);
            let clock = Arc::clone(&run.shared.clock);
            let waiter = |kind| -> Body {
                let clock = Arc::clone(&clock);
                Box::new(move |cx| {
                    let delay = Duration::from_secs(1);
                    let deadline = if kind == ClockKind::Boot {
                        boot_in(cx, delay)
                    } else {
                        awake_in(&cx.clock().sample().unwrap(), delay)
                    };
                    assert_eq!(
                        cx.wait(Wait {
                            signal: None,
                            cancel: None,
                            deadline
                        }),
                        Waited::ClockFailed
                    );
                    // The other task is still parked when the reads recover.
                    clock.set_failing(ClockKind::Boot, false);
                })
            };
            let [first, second] = kinds;
            run.start(vec![("first", waiter(first)), ("second", waiter(second))]);
            let mut steps = 0;
            let failure = run.drive(
                &mut [Box::new(move || {
                    steps += 1;
                    if steps == 2 {
                        clock.set_failing(ClockKind::Boot, true);
                    }
                    Ok(())
                })],
                &mut [],
            );
            run.finish(failure)
        };
        let outcome = once(None);
        assert_eq!(outcome.failure, None, "{}", outcome.trace);
        assert_eq!(
            decisions(&outcome.trace)[2].enabled,
            [Entry::Task(TaskId(0)), Entry::Task(TaskId(1))],
            "{kinds:?}\n{}",
            outcome.trace
        );
        assert_replays(&outcome, once);
    }
}

#[test]
fn an_awake_regression_wakes_only_the_boot_waiter() {
    let mut run = Run::new(&Config::new("clock", 1), None, None, None);
    let clock = Arc::clone(&run.shared.clock);
    let delay = Duration::from_millis(5);
    run.start(vec![
        (
            "boot",
            Box::new(move |cx| {
                assert_eq!(
                    cx.wait(Wait {
                        signal: None,
                        cancel: None,
                        deadline: boot_in(cx, delay),
                    }),
                    Waited::ClockFailed
                );
            }),
        ),
        (
            "awake",
            Box::new(move |cx| {
                let start = cx.clock().sample().unwrap();
                assert_eq!(
                    cx.wait(Wait {
                        signal: None,
                        cancel: None,
                        deadline: awake_in(&start, delay),
                    }),
                    Waited::DeadlinePassed
                );
                let end = cx.clock().awake().unwrap();
                assert_eq!(end.checked_duration_since(start.awake), Some(delay));
            }),
        ),
    ]);
    let mut steps = 0;
    let failure = run.drive(
        &mut [Box::new(move || {
            steps += 1;
            if steps == 2 {
                clock
                    .regress(ClockKind::Awake, Duration::from_millis(1))
                    .unwrap();
            }
            Ok(())
        })],
        &mut [],
    );
    let outcome = run.finish(failure);
    assert_eq!(outcome.failure, None, "{}", outcome.trace);
    assert!(
        !outcome.trace.contains("d2 sched time "),
        "{}",
        outcome.trace
    );
    assert_eq!(
        decisions(&outcome.trace)[2].enabled,
        [Entry::Task(TaskId(0))],
        "{}",
        outcome.trace
    );
}

#[test]
fn a_task_panic_fails_the_run_and_returns_the_baton() {
    let mut config = Config::new("panic", 2);
    config.watchdog = Duration::from_secs(20);
    let outcome = run_with(&config, |setup| {
        setup.task("panics", |_: &TaskCx| {
            std::panic::panic_any("planted panic");
        });
        setup.task("sleeper", |cx: &TaskCx| {
            let _ = cx.wait(Wait {
                signal: None,
                cancel: None,
                deadline: boot_in(cx, Duration::from_secs(3_600)),
            });
        });
    });
    assert_eq!(
        outcome.failure,
        Some(Failure::TaskPanicked {
            task: TaskId(0),
            message: "planted panic".to_owned(),
        })
    );
    assert_eq!(
        terminal(&outcome.trace),
        Some("end failed task-panicked:t0")
    );
    assert!(outcome.trace.contains(" t0 end panicked\n"));
}

#[test]
fn a_task_panic_takes_precedence_over_a_step_check_failure() {
    let outcome = run_with(&Config::new("panic-and-check", 1), |setup| {
        setup.task("panics", |_| std::panic::panic_any("planted panic"));
        setup.check_each_step(|| Err("failed-check"));
    });
    assert_eq!(
        outcome.failure,
        Some(Failure::TaskPanicked {
            task: TaskId(0),
            message: "planted panic".to_owned(),
        })
    );
    assert_eq!(
        terminal(&outcome.trace),
        Some("end failed task-panicked:t0")
    );
}

#[test]
fn endless_yielding_reaches_the_budget() {
    let mut config = Config::new("loop", 1);
    config.budget = 50;
    let outcome = run_with(&config, |setup| {
        setup.task("spinner", |cx: &TaskCx| {
            loop {
                step(cx);
            }
        });
    });
    assert_eq!(outcome.failure, Some(Failure::Budget));
    assert_eq!(decisions(&outcome.trace).len(), 50);
    assert_eq!(terminal(&outcome.trace), Some("end failed budget"));
}

#[test]
fn time_jumps_to_the_earliest_deadline_and_steps_cost_time() {
    let times = Arc::new(Mutex::new(Vec::new()));
    let record = Arc::clone(&times);
    let mut config = Config::new("jump", 9);
    config.step_cost = Duration::from_micros(10);
    let outcome = run_with(&config, move |setup| {
        setup.task("sleeper", move |cx: &TaskCx| {
            let start = cx.clock().sample().unwrap();
            let waited = cx.wait(Wait {
                signal: None,
                cancel: None,
                deadline: awake_in(&start, Duration::from_millis(5)),
            });
            let end = cx.clock().awake().unwrap();
            record
                .lock()
                .unwrap()
                .push((waited, end.checked_duration_since(start.awake).unwrap()));
        });
    });
    assert_eq!(outcome.failure, None);
    // The first step cost 10 us; the jump covers the rest of the 5 ms.
    assert!(
        outcome.trace.contains(" sched time +4990000\n"),
        "{}",
        outcome.trace
    );
    assert_eq!(
        *times.lock().unwrap(),
        vec![(Waited::DeadlinePassed, Duration::from_millis(5))]
    );
}

#[test]
fn an_overdue_entry_runs_without_a_draw_within_k_plus_m() {
    for fairness in [1, 3] {
        let mut config = Config::new("fair", 6);
        config.fairness = fairness;
        config.plants.segregate = true;
        let outcome = run_with(&config, segregation);
        assert_eq!(outcome.failure, None);
        let all = decisions(&outcome.trace);
        assert!(all.iter().any(|decision| decision.how == How::Overdue));
        // Every enabled entry runs within k + m counted decisions (5.6,
        // point 6): here m = 3.
        let mut waiting: std::collections::BTreeMap<Entry, u64> = std::collections::BTreeMap::new();
        for decision in &all {
            let chosen = decision.chosen().unwrap();
            for entry in &decision.enabled {
                if *entry == chosen {
                    waiting.remove(entry);
                } else {
                    let count = waiting.entry(*entry).or_default();
                    *count += 1;
                    assert!(*count < fairness + 3, "{entry} waited {count} decisions");
                }
            }
            waiting.retain(|entry, _| decision.enabled.contains(entry));
        }
    }
}

#[test]
fn more_tasks_than_the_cap_fail_the_run() {
    let mut config = Config::new("cap", 1);
    config.live_cap = 2;
    let outcome = run_with(&config, segregation);
    assert_eq!(outcome.failure, Some(Failure::TooManyTasks));
    assert_eq!(terminal(&outcome.trace), Some("end failed too-many-tasks"));
}

#[test]
fn a_call_gets_the_server_reply_through_a_world_event() {
    let replies = Arc::new(Mutex::new(Vec::new()));
    let record = Arc::clone(&replies);
    let outcome = run_with(&Config::new("call", 3), move |setup| {
        setup.server(|request: &[u8]| request.iter().rev().copied().collect());
        setup.task("caller", move |cx: &TaskCx| {
            let reply = cx.call(&[1, 2, 0xab], boot_in(cx, Duration::from_secs(1)));
            record.lock().unwrap().push(reply);
        });
    });
    assert_eq!(outcome.failure, None);
    assert_eq!(*replies.lock().unwrap(), vec![Ok(vec![0xab, 2, 1])]);
    assert!(outcome.trace.contains(" t0 call c0 0102ab\n"));
    assert!(outcome.trace.contains(" world reply c0 ab0201\n"));
    assert!(outcome.trace.contains("[delivery#0]"));
}

#[test]
fn a_call_whose_deadline_passes_first_gets_no_reply() {
    let replies = Arc::new(Mutex::new(Vec::new()));
    let record = Arc::clone(&replies);
    let mut config = Config::new("late", 3);
    config.latency = (10_000_000, 10_000_000);
    let outcome = run_with(&config, move |setup| {
        setup.server(|request: &[u8]| request.to_vec());
        setup.task("caller", move |cx: &TaskCx| {
            let reply = cx.call(&[7], boot_in(cx, Duration::from_millis(1)));
            record.lock().unwrap().push(reply);
        });
    });
    assert_eq!(outcome.failure, None);
    assert_eq!(*replies.lock().unwrap(), vec![Err(Waited::DeadlinePassed)]);
    assert!(!outcome.trace.contains(" world reply "));
}

#[test]
fn a_dropped_reply_ends_the_call_at_its_deadline() {
    let replies = Arc::new(Mutex::new(Vec::new()));
    let record = Arc::clone(&replies);
    let outcome = run_with(&Config::new("drop", 3), move |setup| {
        setup.server_may_drop(|request: &[u8]| (request != [9]).then(|| request.to_vec()));
        setup.task("caller", move |cx: &TaskCx| {
            for request in [[9], [7]] {
                let reply = cx.call(&request, boot_in(cx, Duration::from_millis(50)));
                record.lock().unwrap().push(reply);
            }
        });
    });
    assert_eq!(outcome.failure, None);
    assert_eq!(
        *replies.lock().unwrap(),
        vec![Err(Waited::DeadlinePassed), Ok(vec![7])]
    );
    assert!(outcome.trace.contains(" world drop c0\n"));
    assert!(!outcome.trace.contains(" world reply c0 "));
    assert!(outcome.trace.contains(" world reply c1 07\n"));
}

#[test]
fn a_broken_invariant_fails_the_run_at_its_step() {
    let counter = Arc::new(Mutex::new(0_u32));
    let bump = Arc::clone(&counter);
    let outcome = run_with(&Config::new("check", 1), move |setup| {
        setup.task("bumper", move |cx: &TaskCx| {
            for _ in 0..5 {
                *bump.lock().unwrap() += 1;
                step(cx);
            }
        });
        setup.check_each_step(move || {
            if *counter.lock().unwrap() < 3 {
                Ok(())
            } else {
                Err("counter-below-three")
            }
        });
    });
    assert_eq!(
        outcome.failure,
        Some(Failure::Invariant("counter-below-three"))
    );
    assert_eq!(
        terminal(&outcome.trace),
        Some("end failed invariant:counter-below-three")
    );
    assert_eq!(decisions(&outcome.trace).len(), 3);
}

#[test]
fn a_task_name_outside_the_alphabet_is_a_misuse() {
    let outcome = run_with(&Config::new("word", 1), |setup| {
        setup.task("w\nd2 t0 op close x", |_| {});
    });
    assert_eq!(outcome.failure, Some(Failure::Misuse("task-name")));
    assert!(!outcome.trace.contains(" sched spawn "));
    assert_eq!(
        terminal(&outcome.trace),
        Some("end failed misuse:task-name")
    );
}

#[test]
fn an_operation_outside_the_alphabet_is_a_misuse() {
    let outcome = run_with(&Config::new("word", 1), |setup| {
        setup.task("writer", |cx: &TaskCx| cx.op("No such file", "x", None));
    });
    assert_eq!(outcome.failure, Some(Failure::Misuse("op-word")));
    assert!(!outcome.trace.contains("No such file"));
}

#[test]
fn a_failed_spawn_at_the_first_grant_is_a_host_failure_not_a_lost_baton() {
    let mut config = Config::new("spawn", 1);
    config.watchdog = Duration::from_secs(2);
    config.plants.grant_before_spawn = true;
    config.plants.fail_spawn = true;
    let outcome = run_with(&config, segregation);
    assert_eq!(outcome.failure, Some(Failure::Host("thread-spawn")));
    assert_eq!(
        terminal(&outcome.trace),
        Some("end failed host:thread-spawn")
    );
}

/// The planted hidden block of the specification's 10.5, point 7: a real
/// sleep in a task, past a short watchdog. A named departure from coding
/// standards rule 15's "no real time or sleeps": it is the only way to
/// show the watchdog fires, and it lives in test code alone.
#[test]
fn a_real_sleep_past_the_watchdog_is_an_unconfirmed_lost_baton() {
    let mut config = Config::new("sleep", 1);
    config.watchdog = Duration::from_millis(50);
    let outcome = run_with(&config, |setup| {
        setup.task("sleeper", |cx: &TaskCx| {
            cx.op("before", "sleep", None);
            std::thread::sleep(Duration::from_millis(500));
        });
        setup.task("other", |cx: &TaskCx| cx.op("other", "work", None));
    });
    assert_eq!(
        outcome.failure,
        Some(Failure::LostBaton {
            task: TaskId(0),
            last_yield: None,
            decision: decisions(&outcome.trace)
                .iter()
                .find(|decision| decision.chosen() == Some(Entry::Task(TaskId(0))))
                .unwrap()
                .number,
        })
    );
    let report = outcome.failure.unwrap().to_string();
    assert!(report.ends_with("last yield: none"), "{report}");
    assert_eq!(terminal(&outcome.trace), Some("end failed lost-baton:t0"));
    assert!(!outcome.trace.contains(" t0 end returned"));
}

/// A world for the push tests: a call `push` starts one push to endpoint
/// 0; a call `hold` starts one and holds the call until the push
/// settles, then releases it with `late` if the push was answered, or
/// drops it; a call `push and release` starts one and releases the held
/// call with `late` in the same poll; any other call is answered `ok`. Attempts up to `lose` are
/// lost.
#[derive(Default)]
struct PushWorld {
    lose: u32,
    push: Option<Push>,
    pushes: Vec<Push>,
    held: Option<u64>,
    releases: Vec<(u64, Option<Vec<u8>>)>,
    settled: Vec<(u64, Option<Vec<u8>>)>,
}

#[derive(Clone, Default)]
struct SharedWorld(Arc<Mutex<PushWorld>>);

impl SharedWorld {
    fn new(lose: u32, push: Option<Push>) -> Self {
        Self(Arc::new(Mutex::new(PushWorld {
            lose,
            push,
            ..PushWorld::default()
        })))
    }

    fn losing(lose: u32) -> Self {
        Self::new(lose, None)
    }

    fn settled(&self) -> Vec<(u64, Option<Vec<u8>>)> {
        self.0.lock().unwrap().settled.clone()
    }
}

fn push_to_zero(token: u64) -> Push {
    Push {
        token,
        endpoint: 0,
        request: b"brk".to_vec(),
        attempts: 3,
        interval: Duration::from_secs(1),
        timeout: Duration::from_secs(10),
    }
}

impl World for SharedWorld {
    fn serve(&mut self, call: u64, request: &[u8]) -> Served {
        let mut world = self.0.lock().unwrap();
        match request {
            b"push" => {
                let push = world.push.clone().unwrap_or_else(|| push_to_zero(7));
                world.pushes.push(push);
                Served::Reply(b"ok".to_vec())
            }
            b"hold" => {
                world.pushes.push(push_to_zero(8));
                world.held = Some(call);
                Served::Hold
            }
            b"push and release" => {
                let push = world.push.clone().unwrap_or_else(|| push_to_zero(7));
                world.pushes.push(push);
                world.releases.push((call, Some(b"late".to_vec())));
                Served::Hold
            }
            _ => Served::Reply(b"ok".to_vec()),
        }
    }

    fn admit(&mut self, _token: u64, attempt: u32) -> bool {
        attempt > self.0.lock().unwrap().lose
    }

    fn settled(&mut self, token: u64, response: Option<Vec<u8>>) {
        let mut world = self.0.lock().unwrap();
        world.settled.push((token, response.clone()));
        if let Some(call) = world.held.take() {
            let release = response.map(|_| b"late".to_vec());
            world.releases.push((call, release));
        }
    }

    fn poll(&mut self) -> Polled {
        let mut world = self.0.lock().unwrap();
        Polled {
            pushes: std::mem::take(&mut world.pushes),
            releases: std::mem::take(&mut world.releases),
        }
    }
}

/// A caller sends `request`; an acceptor on endpoint 0 answers `ack` to
/// whatever it accepts, if anything arrives within 20 s, and stays 20 s
/// more, since a run ends when its tasks have.
fn caller_and_acceptor(setup: &mut Setup, world: &SharedWorld, request: &'static [u8]) {
    setup.world(world.clone());
    setup.task("caller", move |cx: &TaskCx| {
        match cx.call(request, boot_in(cx, Duration::from_secs(30))) {
            Ok(reply) => cx.op("reply", "c0", Some(u64::try_from(reply.len()).unwrap())),
            Err(waited) => cx.op("no-reply", waited_name(waited), None),
        }
    });
    setup.task("service", |cx: &TaskCx| {
        match cx.accept(0, boot_in(cx, Duration::from_secs(20))) {
            Ok(incoming) => {
                assert_eq!(incoming.request, b"brk");
                cx.respond(incoming, b"ack");
                // Stay until the answer has reached the world.
                pause(cx, Duration::from_secs(20)).unwrap();
            }
            Err(waited) => cx.op("no-call", waited_name(waited), None),
        }
    });
}

#[test]
fn a_world_push_reaches_an_accepting_task_and_its_answer_settles_it() {
    let config = Config::new("push", 3);
    let once = || run_push(&config, 0, &push_to_zero(7), None);
    let (outcome, _, world) = once();
    assert_eq!(outcome.failure, None, "{}", outcome.trace);
    for line in [
        " world push p0 e0 62726b\n",
        " world arrive p0 try 1\n",
        " t1 accept p0 62726b\n",
        " t1 respond p0 61636b\n",
        " world answer p0 61636b\n",
    ] {
        assert!(outcome.trace.contains(line), "{line}: {}", outcome.trace);
    }
    assert_eq!(world.settled(), vec![(7, Some(b"ack".to_vec()))]);
    assert_eq!(outcome.trace, once().0.trace);
}

#[test]
fn a_lost_attempt_is_retried_and_every_attempt_lost_expires_as_failed() {
    assert_retried_push_succeeds(&Config::new("lose-one", 3), &push_to_zero(7));

    let world = SharedWorld::losing(3);
    let outcome = run_with(&Config::new("lose-all", 3), |setup| {
        caller_and_acceptor(setup, &world, b"push");
    });
    assert_push_only_expired(&outcome, &world);
    for attempt in 1..=3 {
        assert!(
            outcome
                .trace
                .contains(&format!(" world lose p0 try {attempt}\n"))
        );
    }
    assert!(outcome.trace.contains(" t1 op no-call deadline-passed\n"));
}

#[test]
fn a_held_call_is_answered_when_the_world_releases_it_and_dropped_on_none() {
    let world = SharedWorld::default();
    let outcome = run_with(&Config::new("hold", 2), |setup| {
        caller_and_acceptor(setup, &world, b"hold");
    });
    assert_eq!(outcome.failure, None, "{}", outcome.trace);
    let hold = outcome.trace.find(" world hold c0\n").unwrap();
    let answer = outcome.trace.find(" world answer p0 ").unwrap();
    let reply = outcome.trace.find(" world reply c0 6c617465\n").unwrap();
    assert!(hold < answer && answer < reply, "{}", outcome.trace);
    assert!(outcome.trace.contains(" t0 op reply c0 4\n"));

    let world = SharedWorld::losing(3);
    let outcome = run_with(&Config::new("hold-lost", 2), |setup| {
        caller_and_acceptor(setup, &world, b"hold");
    });
    assert_eq!(outcome.failure, None, "{}", outcome.trace);
    let expire = outcome.trace.find(" world expire p0\n").unwrap();
    let drop = outcome.trace.find(" world drop c0\n").unwrap();
    assert!(expire < drop);
    assert!(outcome.trace.contains(" t0 op no-reply deadline-passed\n"));
}

#[test]
fn a_push_no_task_accepts_expires_and_the_run_still_ends() {
    let world = SharedWorld::default();
    let config = Config::new("no-acceptor", 4);
    let (outcome, shared) = run_shared(&config, None, None, None, |setup| {
        setup.world(world.clone());
        setup.task("caller", |cx: &TaskCx| {
            let reply = cx.call(b"push", boot_in(cx, Duration::from_secs(1)));
            assert_eq!(reply, Ok(b"ok".to_vec()));
            step(cx);
            pause(cx, Duration::from_secs(15)).unwrap();
        });
    });
    assert_eq!(outcome.failure, None, "{}", outcome.trace);
    assert!(outcome.trace.contains(" world arrive p0 try 1\n"));
    assert!(outcome.trace.contains(" world expire p0\n"));
    assert_eq!(world.settled(), vec![(7, None)]);
    assert_eq!(terminal(&outcome.trace), Some("end ok"));
    let state = shared.lock();
    let (signal, queue) = &state.inboxes[&0];
    assert!(queue.is_empty());
    assert!(!state.is_set(Some(*signal)), "{}", outcome.trace);
}

#[test]
fn expiring_one_push_keeps_the_next_push_signalled() {
    let outcome = run_with(&Config::new("staggered", 4), |setup| {
        setup.world(SharedWorld::default());
        setup.task("caller", |cx: &TaskCx| {
            // Each push lives for ten seconds. Accept between the two expiries.
            for delay in [5, 6] {
                cx.call(b"push", boot_in(cx, Duration::from_secs(1)))
                    .unwrap();
                pause(cx, Duration::from_secs(delay)).unwrap();
            }
            let incoming = cx.accept(0, boot_in(cx, Duration::from_secs(1)));
            assert_eq!(incoming.map(|call| call.push), Ok(1));
        });
    });
    assert_eq!(outcome.failure, None, "{}", outcome.trace);
}

#[test]
fn a_late_respond_after_expiry_changes_nothing() {
    let world = SharedWorld::default();
    let outcome = run_with(&Config::new("late", 1), |setup| {
        setup.world(world.clone());
        setup.task("caller", |cx: &TaskCx| {
            let _ = cx.call(b"push", boot_in(cx, Duration::from_secs(1)));
        });
        setup.task("slow", |cx: &TaskCx| {
            let incoming = cx.accept(0, boot_in(cx, Duration::from_secs(20))).unwrap();
            pause(cx, Duration::from_secs(30)).unwrap();
            cx.respond(incoming, b"ack");
        });
    });
    assert_eq!(outcome.failure, None, "{}", outcome.trace);
    assert!(outcome.trace.contains(" t1 respond p0 61636b\n"));
    assert!(!outcome.trace.contains(" world answer p0"));
    assert_eq!(world.settled(), vec![(7, None)]);
}

/// A world that releases a call it never held, at its first step.
struct BadRelease;

impl World for BadRelease {
    fn serve(&mut self, _call: u64, _request: &[u8]) -> Served {
        Served::Reply(b"ok".to_vec())
    }

    fn admit(&mut self, _token: u64, _attempt: u32) -> bool {
        true
    }

    fn settled(&mut self, _token: u64, _response: Option<Vec<u8>>) {}

    fn poll(&mut self) -> Polled {
        Polled {
            pushes: Vec::new(),
            releases: vec![(99, Some(b"x".to_vec()))],
        }
    }
}

#[test]
fn a_world_releasing_a_call_it_never_held_is_a_misuse() {
    let outcome = run_with(&Config::new("bad-release", 1), |setup| {
        setup.world(BadRelease);
        setup.task("caller", |cx: &TaskCx| {
            let _ = cx.call(b"go", boot_in(cx, Duration::from_secs(1)));
        });
    });
    assert_eq!(
        outcome.failure,
        Some(Failure::Misuse("release-unheld-call"))
    );
    assert!(!outcome.trace.contains(" world reply c99 "));
    assert_eq!(
        terminal(&outcome.trace),
        Some("end failed misuse:release-unheld-call")
    );
}

#[test]
fn teardown_skips_the_lost_baton_after_a_lower_id_task() {
    let mut config = Config::new("lost-baton", 1);
    config.watchdog = Duration::from_millis(250);
    config.fairness = 0; // The first decision parks t0 by the task-id tie-break.
    let (release, blocked) = mpsc::channel::<()>();
    let mut run = Run::new(&config, None, None, None);
    let start = run.shared.clock.sample().unwrap();
    let wait = Wait {
        signal: Some(run.shared.lock().new_signal()),
        cancel: None,
        deadline: awake_in(&start, Duration::ZERO),
    };
    run.start(vec![
        (
            "parked",
            Box::new(|cx| {
                let _ = cx.wait(Wait {
                    signal: None,
                    cancel: None,
                    deadline: boot_in(cx, Duration::from_secs(3_600)),
                });
            }),
        ),
        (
            "blocked",
            Box::new(move |cx| {
                assert_eq!(cx.wait(wait), Waited::DeadlinePassed);
                let _ = blocked.recv();
            }),
        ),
    ]);
    let shared = Arc::clone(&run.shared);
    let failure = run.drive(&mut [], &mut []);
    let outcome = run.finish(failure);
    let (grants, parked_joined, blocked_thread) = {
        let mut state = shared.lock();
        let parked_joined = state.tasks[&TaskId(0)].thread.is_none();
        let lost = state.tasks.get_mut(&TaskId(1)).unwrap();
        (lost.grants, parked_joined, lost.thread.take())
    };
    // Release the planted block only after observing teardown.
    let _ = release.send(());
    if let Some(thread) = blocked_thread {
        thread.join().unwrap();
    }
    assert_eq!(
        outcome.failure,
        Some(Failure::LostBaton {
            task: TaskId(1),
            last_yield: Some(wait),
            decision: 2,
        })
    );
    assert!(outcome.trace.contains("d2 t1 waited deadline-passed\n"));
    let report = outcome.failure.unwrap().to_string();
    let last = format!(
        "last yield: wait for signal 0 or awake deadline at {} ns",
        start.awake.as_nanos()
    );
    assert!(report.ends_with(&last), "{report}");
    assert_eq!(grants, 2, "teardown granted the lost task again");
    assert!(parked_joined, "teardown left the parked task unjoined");
    assert_eq!(terminal(&outcome.trace), Some("end failed lost-baton:t1"));
    assert_eq!(outcome.trace.matches(" sched end ").count(), 1);
}

/// A strict replay of `outcome` fails the same way and writes the same bytes.
#[track_caller]
pub(crate) fn assert_replays(outcome: &Outcome, run_once: impl Fn(Option<Replay>) -> Outcome) {
    let replay = Replay::read(outcome.trace.as_bytes()).unwrap();
    let replayed = run_once(Some(replay));
    assert_eq!(replayed.failure, outcome.failure);
    assert_eq!(replayed.trace, outcome.trace);
}

/// Runs `scenario` and returns its outcome with the state it left. The
/// latency becomes unrepresentable after the step that makes `slow` true,
/// if given.
fn run_shared(
    config: &Config,
    sink: Option<Box<dyn Write + Send>>,
    replay: Option<Replay>,
    slow: Option<fn(&State) -> bool>,
    scenario: impl FnOnce(&mut Setup),
) -> (Outcome, Arc<Shared>) {
    let (run, mut setup) = prepare(config, sink, replay, scenario);
    let shared = Arc::clone(&run.shared);
    if let Some(slow) = slow {
        let watched = Arc::clone(&shared);
        setup.check_each_step(move || {
            let mut state = watched.lock();
            if slow(&state) {
                state.latency = (u64::MAX, u64::MAX);
            }
            Ok(())
        });
    }
    (run.complete(setup), shared)
}

/// Runs [`caller_and_acceptor`] over a world that starts `push` and loses
/// its first `lose` attempts, and checks that a replay repeats the run.
/// `slow` is as for [`run_shared`].
#[track_caller]
fn run_push(
    config: &Config,
    lose: u32,
    push: &Push,
    slow: Option<fn(&State) -> bool>,
) -> (Outcome, Arc<Shared>, SharedWorld) {
    run_push_into(config, lose, push, slow, || None)
}

/// [`run_push`], each run writing its trace to a fresh `sink`.
#[track_caller]
fn run_push_into(
    config: &Config,
    lose: u32,
    push: &Push,
    slow: Option<fn(&State) -> bool>,
    sink: fn() -> Option<Box<dyn Write + Send>>,
) -> (Outcome, Arc<Shared>, SharedWorld) {
    let once = |replay| {
        let world = SharedWorld::new(lose, Some(push.clone()));
        let (outcome, shared) = run_shared(config, sink(), replay, slow, |setup| {
            caller_and_acceptor(setup, &world, b"push");
        });
        (outcome, shared, world)
    };
    let first = once(None);
    assert_replays(&first.0, |replay| once(replay).0);
    first
}

#[track_caller]
fn assert_retried_push_succeeds(config: &Config, push: &Push) -> Outcome {
    let (outcome, _, world) = run_push(config, 1, push, None);
    assert_eq!(outcome.failure, None, "{}", outcome.trace);
    assert!(outcome.trace.contains(" world lose p0 try 1\n"));
    assert!(outcome.trace.contains(" world arrive p0 try 2\n"));
    assert_eq!(outcome.trace.matches(" accept p0 ").count(), 1);
    assert_eq!(world.settled(), vec![(7, Some(b"ack".to_vec()))]);
    outcome
}

/// The run started after boot and failed on virtual time.
#[track_caller]
fn assert_time_overflowed(outcome: &Outcome) {
    assert!(decisions(&outcome.trace)[0].at > 0);
    assert_eq!(
        outcome.failure,
        Some(Failure::Host("virtual-time-overflow"))
    );
    assert_eq!(
        terminal(&outcome.trace),
        Some("end failed host:virtual-time-overflow")
    );
}

/// The push of the run left nothing in the trace, the queue or the world.
#[track_caller]
fn assert_push_not_started(outcome: &Outcome, shared: &Shared, world: &SharedWorld) {
    for forbidden in [" world push ", " world arrive ", " world expire "] {
        assert!(
            !outcome.trace.contains(forbidden),
            "{forbidden}: {}",
            outcome.trace
        );
    }
    let state = shared.lock();
    assert!(state.events.is_empty());
    assert!(state.pushes.is_empty());
    assert_eq!(state.next_push, 0);
    assert_eq!(world.settled(), vec![]);
}

/// The push of the run was recorded, never arrived and expired.
#[track_caller]
fn assert_push_only_expired(outcome: &Outcome, world: &SharedWorld) {
    assert_eq!(outcome.failure, None, "{}", outcome.trace);
    assert!(outcome.trace.contains(" world push p0 e0 62726b\n"));
    assert!(outcome.trace.contains(" world expire p0\n"));
    assert!(!outcome.trace.contains(" world arrive "));
    assert_eq!(world.settled(), vec![(7, None)]);
}

/// The run failed on the operation outside the alphabet.
#[track_caller]
fn assert_misused(outcome: &Outcome) {
    assert_eq!(outcome.failure, Some(Failure::Misuse("op-word")));
    assert_eq!(terminal(&outcome.trace), Some("end failed misuse:op-word"));
}

/// A delay past the range of an instant, and one that is past it only when
/// added to a time after boot.
const TOO_LONG: [Duration; 2] = [Duration::MAX, Duration::from_nanos(u64::MAX)];

/// Whether an event of `kind` is queued.
fn queued(state: &State, kind: EventKind) -> bool {
    state.events.keys().any(|(queued, _)| *queued == kind)
}

/// Whether a call is on its way, such as the one that starts the push.
fn called(state: &State) -> bool {
    queued(state, EventKind::Delivery)
}

#[test]
fn push_expiry_overflow_fails_without_recording_or_queueing_push() {
    let config = Config::new("push-expiry-overflow", 3);
    for (timeout, attempts) in TOO_LONG.into_iter().flat_map(|t| [(t, 3), (t, 0)]) {
        let push = Push {
            attempts,
            timeout,
            ..push_to_zero(7)
        };
        let (outcome, shared, world) = run_push(&config, 0, &push, None);
        assert_time_overflowed(&outcome);
        assert_push_not_started(&outcome, &shared, &world);
    }

    let mut zero_config = Config::new("push-zero-expiry", 3);
    zero_config.latency = (0, 0);
    let zero_expiry = Push {
        attempts: 0,
        timeout: Duration::ZERO,
        ..push_to_zero(7)
    };
    let (outcome, _, world) = run_push(&zero_config, 0, &zero_expiry, None);
    assert_push_only_expired(&outcome, &world);
}

#[test]
fn push_retry_interval_overflow_fails_without_queueing_retransmission() {
    let config = Config::new("push-retry-overflow", 3);
    for interval in TOO_LONG {
        let push = Push {
            interval,
            ..push_to_zero(7)
        };
        let (outcome, shared, world) = run_push(&config, 1, &push, None);
        assert_time_overflowed(&outcome);
        assert!(outcome.trace.contains(" world lose p0 try 1\n"));
        assert!(!outcome.trace.contains(" try 2"), "{}", outcome.trace);
        assert!(!queued(&shared.lock(), EventKind::Arrive));
        assert_eq!(world.settled(), vec![]);
    }

    // With a single attempt, no retry is scheduled, so an unrepresentable
    // interval never overflows.
    let single = Push {
        attempts: 1,
        interval: Duration::MAX,
        ..push_to_zero(7)
    };
    let (outcome, _, world) = run_push(&config, 1, &single, None);
    assert!(outcome.trace.contains(" world lose p0 try 1\n"));
    assert_push_only_expired(&outcome, &world);

    let mut zero_config = Config::new("zero-delay", 3);
    zero_config.latency = (0, 0);
    let zero_retry = Push {
        attempts: 2,
        interval: Duration::ZERO,
        ..push_to_zero(7)
    };
    assert_retried_push_succeeds(&zero_config, &zero_retry);

    let mut representable_config = Config::new("representable-delay", 3);
    representable_config.latency = (500_000, 500_000);
    let representable_retry = Push {
        attempts: 2,
        interval: Duration::from_millis(2),
        ..push_to_zero(7)
    };
    let outcome = assert_retried_push_succeeds(&representable_config, &representable_retry);
    assert!(outcome.trace.contains(" sched time +"), "{}", outcome.trace);
}

/// Runs a caller that does `before` and then calls a server that answers at
/// once, over a latency that no instant can hold: nothing is queued, and a
/// replay repeats the run.
#[track_caller]
fn run_undeliverable_call(name: &'static str, before: fn(&TaskCx)) -> Outcome {
    let mut config = Config::new(name, 3);
    config.latency = (u64::MAX, u64::MAX);
    let scenario = |setup: &mut Setup| {
        setup.server(|_: &[u8]| b"ok".to_vec());
        setup.task("caller", move |cx: &TaskCx| {
            before(cx);
            let _ = cx.call(b"req", boot_in(cx, Duration::from_secs(1)));
        });
    };
    let (outcome, shared) = run_shared(&config, None, None, None, scenario);
    assert!(shared.lock().events.is_empty());
    assert_replays(&outcome, |replay| run(&config, None, replay, scenario));
    outcome
}

#[test]
fn task_delivery_and_answer_latency_overflow_fail_without_queueing_event() {
    let outcome = run_undeliverable_call("delivery-overflow", |_| {});
    assert_time_overflowed(&outcome);
    assert!(outcome.trace.contains(" t0 call c0 726571\n"));
    assert!(!outcome.trace.contains("delivery#"), "{}", outcome.trace);
    assert!(
        !outcome.trace.contains(" world reply "),
        "{}",
        outcome.trace
    );

    // The push is in the acceptor's inbox, so its answer meets the overflow.
    let answerable: fn(&State) -> bool =
        |state| state.inboxes.values().any(|(_, queue)| !queue.is_empty());
    let config = Config::new("answer-overflow", 3);
    let (outcome, shared, world) = run_push(&config, 0, &push_to_zero(7), Some(answerable));
    assert_time_overflowed(&outcome);
    assert!(outcome.trace.contains(" respond p0 61636b\n"));
    assert!(!outcome.trace.contains("answer#"), "{}", outcome.trace);
    assert!(!outcome.trace.contains(" world answer p0"));
    assert!(!queued(&shared.lock(), EventKind::Answer));
    assert_eq!(world.settled(), vec![]);
}

#[test]
fn push_first_arrival_latency_overflow_fails_and_zero_attempts_needs_no_arrival() {
    let config = Config::new("push-arrival-overflow", 3);
    let (outcome, shared, world) = run_push(&config, 0, &push_to_zero(7), Some(called));
    assert_time_overflowed(&outcome);
    assert!(outcome.trace.contains(" world reply c0 6f6b\n"));
    assert_push_not_started(&outcome, &shared, &world);

    // Zero attempts require no arrival instant, so overflowing latency
    // still lets the push record and expire.
    let push = Push {
        attempts: 0,
        ..push_to_zero(7)
    };
    let (outcome, _, world) = run_push(&config, 0, &push, Some(called));
    assert_push_only_expired(&outcome, &world);
    assert!(!outcome.trace.contains(" world lose "));
}

#[test]
fn an_overflowing_push_does_not_stop_a_release_of_the_same_poll() {
    let config = Config::new("overflow-and-release", 3);
    let unending = Push {
        timeout: Duration::MAX,
        ..push_to_zero(7)
    };
    // The expiry overflows, or the first arrival does.
    let latency: fn(&State) -> bool = called;
    for (push, slow) in [(unending, None), (push_to_zero(7), Some(latency))] {
        let once = |replay| {
            let world = SharedWorld::new(0, Some(push.clone()));
            run_shared(&config, None, replay, slow, |setup| {
                caller_and_acceptor(setup, &world, b"push and release");
            })
        };
        let (outcome, shared) = once(None);
        assert_time_overflowed(&outcome);
        assert!(
            outcome.trace.contains(" world reply c0 6c617465\n"),
            "{}",
            outcome.trace
        );
        assert!(!outcome.trace.contains(" world push "), "{}", outcome.trace);
        assert!(shared.lock().held.is_empty());
        assert_replays(&outcome, |replay| once(replay).0);
    }
}

#[test]
fn virtual_time_overflow_preserves_an_earlier_failure() {
    let misuse: fn(&TaskCx) = |cx| cx.op("bad word", "x", None);
    assert_misused(&run_undeliverable_call("first-failure-delivery", misuse));

    let push_config = Config::new("first-failure-push", 3);
    let push = Push {
        timeout: Duration::MAX,
        ..push_to_zero(7)
    };
    let (outcome, shared, world) = run_push_into(&push_config, 0, &push, None, || {
        Some(Box::new(RefuseLine(b" world reply c0 6f6b")))
    });
    assert_eq!(outcome.failure, Some(Failure::Host("trace-output")));
    assert_eq!(
        terminal(&outcome.trace),
        Some("end failed host:trace-output")
    );
    assert_push_not_started(&outcome, &shared, &world);

    let mut step_config = Config::new("first-failure-step-cost", 3);
    step_config.step_cost = Duration::MAX;
    let misuse_alone = |setup: &mut Setup| setup.task("caller", misuse);
    let outcome = run_with(&step_config, misuse_alone);
    assert_misused(&outcome);
    assert_replays(&outcome, |replay| {
        run(&step_config, None, replay, misuse_alone)
    });
}
