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
    Body, Config, Failure, Outcome, Polled, Push, Run, SchedPlants, Served, Setup, TaskCx, Wait,
    World, run, task,
};
use crate::replay::Replay;
use crate::scenario::{boot_deadline, pause, segregation};
use crate::trace::{Entry, How, TaskId, chosen_identities, decisions, terminal, waited_name};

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

struct RefuseTerminal;

impl Write for RefuseTerminal {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        if bytes.ends_with(b" sched end ok") {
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
        Some(Box::new(RefuseTerminal)),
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
        Box::new(RefuseTerminal),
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
        Some(Box::new(RefuseTerminal)),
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
/// drops it; any other call is answered `ok`. Attempts up to `lose` are
/// lost.
#[derive(Default)]
struct PushWorld {
    lose: u32,
    pushes: Vec<Push>,
    held: Option<u64>,
    releases: Vec<(u64, Option<Vec<u8>>)>,
    settled: Vec<(u64, Option<Vec<u8>>)>,
}

#[derive(Clone, Default)]
struct SharedWorld(Arc<Mutex<PushWorld>>);

impl SharedWorld {
    fn losing(lose: u32) -> Self {
        Self(Arc::new(Mutex::new(PushWorld {
            lose,
            ..PushWorld::default()
        })))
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
                world.pushes.push(push_to_zero(7));
                Served::Reply(b"ok".to_vec())
            }
            b"hold" => {
                world.pushes.push(push_to_zero(8));
                world.held = Some(call);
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
    let world = SharedWorld::default();
    let config = Config::new("push", 3);
    let outcome = run_with(&config, |setup| {
        caller_and_acceptor(setup, &world, b"push");
    });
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
    let scenario = |setup: &mut Setup| caller_and_acceptor(setup, &SharedWorld::default(), b"push");
    let again = run_with(&config, scenario);
    assert_eq!(outcome.trace, again.trace);
    let replay = Replay::read(outcome.trace.as_bytes()).unwrap();
    let replayed = run(&config, None, Some(replay), scenario);
    assert_eq!(replayed.failure, None);
    assert_eq!(outcome.trace, replayed.trace);
}

#[test]
fn a_lost_attempt_is_retried_and_every_attempt_lost_expires_as_failed() {
    let world = SharedWorld::losing(1);
    let outcome = run_with(&Config::new("lose-one", 3), |setup| {
        caller_and_acceptor(setup, &world, b"push");
    });
    assert_eq!(outcome.failure, None, "{}", outcome.trace);
    assert!(outcome.trace.contains(" world lose p0 try 1\n"));
    assert!(outcome.trace.contains(" world arrive p0 try 2\n"));
    assert_eq!(outcome.trace.matches(" accept p0 ").count(), 1);
    assert_eq!(world.settled(), vec![(7, Some(b"ack".to_vec()))]);

    let world = SharedWorld::losing(3);
    let outcome = run_with(&Config::new("lose-all", 3), |setup| {
        caller_and_acceptor(setup, &world, b"push");
    });
    assert_eq!(outcome.failure, None, "{}", outcome.trace);
    for attempt in 1..=3 {
        assert!(
            outcome
                .trace
                .contains(&format!(" world lose p0 try {attempt}\n"))
        );
    }
    assert!(!outcome.trace.contains(" world arrive p0"));
    assert!(outcome.trace.contains(" world expire p0\n"));
    assert!(outcome.trace.contains(" t1 op no-call deadline-passed\n"));
    assert_eq!(world.settled(), vec![(7, None)]);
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
    let mut config = Config::new("no-acceptor", 4);
    config.budget = 200;
    let outcome = run_with(&config, |setup| {
        setup.world(world.clone());
        setup.task("caller", |cx: &TaskCx| {
            let reply = cx.call(b"push", boot_in(cx, Duration::from_secs(1)));
            assert_eq!(reply, Ok(b"ok".to_vec()));
            step(cx);
            pause(cx, Duration::from_secs(15)).unwrap();
            assert_eq!(
                cx.accept(0, boot_in(cx, Duration::from_secs(1))),
                Err(Waited::DeadlinePassed)
            );
        });
    });
    assert_eq!(outcome.failure, None, "{}", outcome.trace);
    assert!(outcome.trace.contains(" world arrive p0 try 1\n"));
    assert!(outcome.trace.contains(" world expire p0\n"));
    assert_eq!(world.settled(), vec![(7, None)]);
    assert_eq!(terminal(&outcome.trace), Some("end ok"));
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
