// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The fileserver model's callback calls driven through the simulator:
//! breaks, resets and probes on demand to a callback service task,
//! forged and dropped breaks, callback continuity (assumption A14, as
//! `docs/specs/callbacks.md` 5.8 states it) with every retransmission of
//! a break dropped, and the model front end applying epoch advances on
//! its own steps (ADR 0004, O45, point 3; C16, points 3 and 6).
//!
//! The tests script the client's callback service and cache.
//! Every scenario runs twice per seed and must give identical traces.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use ironafs_sim::model::callback::{
    CbAnswer, CbKind, CbProc, CbRequest, Reset, decode_cb_request, encode_cb_answer,
};
use ironafs_sim::model::cell::{Cell, NETWORK, PUSH_ATTEMPTS, serve_in};
use ironafs_sim::model::check::{
    BREAK_ORDER, Binding, BreakOrder, CONTINUITY, Continuity, PromiseId,
};
use ironafs_sim::model::front::{self, FrontEnd, Item};
use ironafs_sim::model::fs::CallbackBreak;
use ironafs_sim::model::types::{
    Addr, Answer, ClientId, Fid, Procedure, Results, Service, VolumeId,
};
use ironafs_sim::scenario::{boot_deadline, lock, pause};
use ironafs_sim::sched::{Config, Failure, Outcome, Setup, TaskCx, run};
use ironafs_sim::trace::ops;
use ironafs_time::Waited;

use crate::support::{
    self, FS1, ME, PEER, Shared, await_fs1, big, file_server, model_call, small, status_call,
};

type Seen = Arc<Mutex<Vec<CbRequest>>>;

/// A third client, beside `ME` and `PEER`.
const OTHER: ClientId = ClientId(2);

/// Polling interval used by the continuity scenarios.
const POLL: Duration = Duration::from_millis(10);

/// FS1 holding volume 100 with two small files.
#[track_caller]
fn cell() -> Cell {
    let mut cell = Cell::new();
    cell.add_file_server(file_server(20));
    cell
}

/// Sends `procedure` to `to`'s file service as `client`.
fn ask(cx: &TaskCx, to: Addr, client: ClientId, procedure: Procedure) -> Result<Answer, Waited> {
    model_call(
        cx,
        to,
        Service::Fs,
        client,
        procedure,
        Duration::from_secs(10),
    )
}

#[track_caller]
fn version_of(answer: &Answer) -> u64 {
    match answer {
        Answer::Result(Results::Status { status, .. }) => status.data_version,
        other => panic!("no status: {other:?}"),
    }
}

/// Has `PEER` write `fid` on `FS1` and returns the new data version.
#[track_caller]
fn peer_write(cx: &TaskCx, fid: Fid) -> u64 {
    let write = Procedure::PeerWrite {
        fid,
        offset: 0,
        bytes: b"new".to_vec(),
    };
    match ask(cx, FS1, PEER, write).unwrap() {
        Answer::Result(Results::Wrote { data_version }) => data_version,
        other => panic!("no write: {other:?}"),
    }
}

/// Yields until the client holds a promise on `small()`, then has the
/// peer write it, so FS1 owes the client a break.
fn owe_a_break(cx: &TaskCx, cell: &Shared) {
    await_fs1(cx, cell, Duration::from_millis(1), None, |server| {
        !server.promise_holders(small()).is_empty()
    });
    peer_write(cx, small());
}

/// A callback service on the client's endpoint: accepts every call until
/// `idle` passes with none, records it, lets `apply` act on it, and
/// answers each with an empty result.
fn service(cx: &TaskCx, seen: &Seen, idle: Duration, apply: &dyn Fn(&CbRequest)) {
    while let Ok(incoming) = cx.accept(ME.0, boot_deadline(cx, idle).unwrap()) {
        let request = decode_cb_request(&incoming.request).unwrap();
        cx.op("service", request.procedure.name(), None);
        apply(&request);
        lock(seen).push(request);
        cx.respond(incoming, &encode_cb_answer(&CbAnswer::Empty));
    }
}

fn runs(
    name: &'static str,
    seed: u64,
    cell: &Shared,
    scenario: impl FnOnce(&mut Setup),
) -> Outcome {
    run(&Config::new(name, seed), None, None, |setup| {
        serve_in(setup, cell);
        scenario(setup);
    })
}

/// Runs `scenario` with a fresh prepared cell and returns the first run's
/// cell, trace and callback calls.
#[track_caller]
fn deterministic(
    name: &'static str,
    prepare: fn(&mut Cell),
    scenario: fn(&mut Setup, &Shared, &Seen),
) -> (Cell, String, Vec<CbRequest>) {
    let (trace, (shared, seen)) = support::deterministic(
        None,
        |seed| {
            let mut fresh = cell();
            prepare(&mut fresh);
            let shared = Arc::new(Mutex::new(fresh));
            let seen = Seen::default();
            let outcome = runs(name, seed, &shared, |setup| scenario(setup, &shared, &seen));
            (outcome, (shared, seen))
        },
        |_, _, _| {},
    );
    let seen = lock(&seen).clone();
    let cell = lock(&shared).clone();
    (cell, trace, seen)
}

fn on_demand(setup: &mut Setup, cell: &Shared, seen: &Seen) {
    setup.task("client", |cx: &TaskCx| {
        ask(cx, FS1, ME, status_call()).unwrap();
    });
    let operator = Arc::clone(cell);
    setup.task("operator", move |cx: &TaskCx| {
        owe_a_break(cx, &operator);
        for procedure in [
            Procedure::SimDeliverBreaks,
            Procedure::SimReset { client: ME },
            Procedure::SimProbe { client: ME },
        ] {
            assert_eq!(
                ask(cx, FS1, PEER, procedure),
                Ok(Answer::Result(Results::Started { pushes: 1 }))
            );
        }
    });
    let seen = Arc::clone(seen);
    setup.task("callbacks", move |cx: &TaskCx| {
        service(cx, &seen, Duration::from_secs(20), &|_| {});
    });
}

#[test]
fn breaks_resets_and_probes_reach_the_callback_service_on_demand() {
    let (mut cell, trace, seen) = deterministic("cb-on-demand", |_| {}, on_demand);
    let mut names: Vec<&str> = seen.iter().map(|call| call.procedure.name()).collect();
    names.sort_unstable();
    assert_eq!(names, ["cb.callback", "cb.init_state", "cb.probe"]);
    assert!(seen.iter().all(|call| call.from == FS1 && call.to == ME));
    assert!(seen.contains(&CbRequest {
        from: FS1,
        to: ME,
        procedure: CbProc::CallBack {
            fids: vec![small()]
        },
    }));
    let server = cell.file_server(FS1).unwrap();
    assert_eq!(server.delivered().len(), 3);
    assert_eq!(server.owed_breaks(), []);
    assert_eq!(server.failed_breaks(), []);
    for line in [
        " world push p0 e0 ",
        " world arrive p0 try 1\n",
        " world answer p0 ",
    ] {
        assert!(trace.contains(line), "{line}");
    }
}

fn forged(setup: &mut Setup, _cell: &Shared, seen: &Seen) {
    setup.task("attacker", |cx: &TaskCx| {
        let forge = Procedure::SimForge {
            from: FS1,
            to: ME,
            procedure: CbProc::CallBack {
                fids: vec![small()],
            },
        };
        assert_eq!(
            ask(cx, NETWORK, PEER, forge),
            Ok(Answer::Result(Results::Started { pushes: 1 }))
        );
    });
    let seen = Arc::clone(seen);
    setup.task("callbacks", move |cx: &TaskCx| {
        service(cx, &seen, Duration::from_secs(20), &|_| {});
    });
}

#[test]
fn a_forged_break_reaches_the_service_and_no_server_hears_its_answer() {
    let (mut cell, _, seen) = deterministic("cb-forged", |_| {}, forged);
    let forged = CbRequest {
        from: FS1,
        to: ME,
        procedure: CbProc::CallBack {
            fids: vec![small()],
        },
    };
    assert_eq!(seen, std::slice::from_ref(&forged));
    assert_eq!(cell.forged_answers(), [(forged, Some(CbAnswer::Empty))]);
    assert_eq!(cell.file_server(FS1).unwrap().delivered(), []);
}

#[test]
fn a_dropped_break_is_retransmitted_and_arrives_once() {
    let (mut cell, trace, seen) = deterministic(
        "cb-dropped",
        |cell| cell.drop_callbacks(ME, CbKind::Break, 1),
        |setup, cell, seen| {
            setup.task("client", |cx: &TaskCx| {
                ask(cx, FS1, ME, status_call()).unwrap();
            });
            let operator = Arc::clone(cell);
            setup.task("operator", move |cx: &TaskCx| {
                owe_a_break(cx, &operator);
                ask(cx, FS1, PEER, Procedure::SimDeliverBreaks).unwrap();
            });
            let seen = Arc::clone(seen);
            setup.task("callbacks", move |cx: &TaskCx| {
                service(cx, &seen, Duration::from_secs(20), &|_| {});
            });
        },
    );
    assert!(trace.contains(" world lose p0 try 1\n"));
    assert!(trace.contains(" world arrive p0 try 2\n"));
    assert_eq!(seen.len(), 1);
    let server = cell.file_server(FS1).unwrap();
    assert_eq!(server.failed_breaks(), []);
    assert_eq!(server.lost_clients(), []);
}

/// The toy client's cache of `small()`: the version it holds, the
/// promise recorded for it, whether that entry is still valid, and
/// whether it holds callback trust for FS1.
#[derive(Debug, Default)]
struct Toy {
    version: u64,
    promise: Option<PromiseId>,
    valid: bool,
    trusted: bool,
}

/// Runs the callback service for the toy client: a break on `small()`
/// invalidates it, and a reset clears validity and callback trust.
fn toy_service(cx: &TaskCx, seen: &Seen, toy: &Mutex<Toy>, idle: Duration) {
    service(cx, seen, idle, &|request| {
        let mut toy = lock(toy);
        match &request.procedure {
            CbProc::CallBack { fids } if fids.contains(&small()) => toy.valid = false,
            CbProc::InitState(_) => {
                toy.valid = false;
                toy.trusted = false;
            }
            CbProc::CallBack { .. } | CbProc::Probe => {}
        }
    });
}

/// The current data version of `fid` on `FS1`.
fn version_now(cell: &Shared, fid: Fid) -> u64 {
    let mut cell = lock(cell);
    cell.file_server(FS1).unwrap().data_version(fid).unwrap()
}

/// Calls `FsGetVolumeStatus` on volume 100 as `ME` and records the
/// completed call in `check`.
fn complete_volume_status(cx: &TaskCx, check: &Mutex<Continuity>) {
    let vol = Procedure::FsGetVolumeStatus {
        volume: VolumeId(100),
    };
    ask(cx, FS1, ME, vol).unwrap();
    lock(check).call_completed(FS1, ME);
}

/// Waits for `FS1` to record its first failed break, then completes
/// `ME`'s volume-status call and notifies `check`.
fn complete_after_first_failure(cx: &TaskCx, cell: &Shared, check: &Mutex<Continuity>) {
    await_fs1(cx, cell, POLL, None, |server| {
        server.failed_breaks().len() == 1
    });
    complete_volume_status(cx, check);
}

/// Completes `ME`'s volume-status call after the first failed break and
/// signals `handoff` for the operator task.
fn handoff_after_first_failure(
    cx: &TaskCx,
    cell: &Shared,
    check: &Mutex<Continuity>,
    handoff: &Mutex<bool>,
) {
    complete_after_first_failure(cx, cell, check);
    *lock(handoff) = true;
}

/// Yields every `POLL` interval until `handoff` is set.
fn await_handoff(cx: &TaskCx, handoff: &Mutex<bool>) {
    while !*lock(handoff) {
        pause(cx, POLL).unwrap();
    }
}

/// Runs a continuity scenario on a cell that drops every break attempt
/// to `ME` with A14 planted off on `FS1`.
fn no_a14_run(
    name: &'static str,
    seed: u64,
    scenario: impl FnOnce(&mut Setup, &Shared, &Arc<Mutex<Continuity>>),
) -> (Outcome, Cell) {
    let mut fresh = cell();
    fresh.drop_callbacks(ME, CbKind::Break, PUSH_ATTEMPTS);
    fresh.file_server(FS1).unwrap().plant_no_a14();
    let cell: Shared = Arc::new(Mutex::new(fresh));
    let check = Arc::new(Mutex::new(Continuity::default()));
    let outcome = runs(name, seed, &cell, |setup| {
        scenario(setup, &cell, &check);
        watch_continuity(setup, &cell, &check);
    });
    let cell = lock(&cell).clone();
    (outcome, cell)
}

/// Fetches `fid`'s status as `client` and records the completed call
/// and granted promise in `check`.
fn fetch_status(
    cx: &TaskCx,
    client: ClientId,
    fid: Fid,
    check: &Mutex<Continuity>,
) -> (u64, PromiseId) {
    let answer = ask(cx, FS1, client, Procedure::FsFetchStatus { fid }).unwrap();
    let version = version_of(&answer);
    let mut check = lock(check);
    check.call_completed(FS1, client);
    let promise = check.promise_granted(FS1, client, fid, version);
    (version, promise)
}

/// Installs the step check that feeds every newly failed break on `FS1`
/// into `check` and evaluates `Continuity::check`.
fn watch_continuity(setup: &mut Setup, cell: &Shared, check: &Arc<Mutex<Continuity>>) {
    let (step_cell, step_check) = (Arc::clone(cell), Arc::clone(check));
    let mut failures_seen = 0;
    setup.check_each_step(move || {
        let newly_failed: Vec<CallbackBreak> = {
            let mut cell = lock(&step_cell);
            let failed = cell.file_server(FS1).unwrap().failed_breaks();
            let fresh = failed.get(failures_seen..).unwrap_or(&[]).to_vec();
            failures_seen = failed.len();
            fresh
        };
        let mut check = lock(&step_check);
        for item in newly_failed {
            check.break_failed(FS1, item.client, item.fid, item.version);
        }
        check.check()
    });
}

/// The A14 run: the client caches `small()` under a promise; a peer
/// writes it; every attempt of FS1's break is lost while a forged probe
/// from FS1's address gets through. The client reads every 2 s, serving
/// its cached copy while it is valid and trusted, and calls FS1 after
/// each read (its keepalive here: the keepalive procedure is the
/// keepalive specification's, not yet written). Its callback service
/// suspends the files a break names, and a reset ends its trust and
/// every entry; nothing it receives raises trust. The continuity check
/// runs after every step.
fn a14_run(name: &'static str, seed: u64, a14: bool) -> (Outcome, Cell, Vec<CbRequest>) {
    let mut fresh = cell();
    fresh.drop_callbacks(ME, CbKind::Break, PUSH_ATTEMPTS);
    if !a14 {
        fresh.file_server(FS1).unwrap().plant_no_a14();
    }
    let cell: Shared = Arc::new(Mutex::new(fresh));
    let calls = Seen::default();
    let toy = Arc::new(Mutex::new(Toy::default()));
    let check = Arc::new(Mutex::new(Continuity::default()));
    let outcome = runs(name, seed, &cell, |setup| {
        let (client_cell, client_toy, client_check) =
            (Arc::clone(&cell), Arc::clone(&toy), Arc::clone(&check));
        setup.task("client", move |cx: &TaskCx| {
            for round in 0..7_u64 {
                let (valid, trusted, cached, promise) = {
                    let toy = lock(&client_toy);
                    (toy.valid, toy.trusted, toy.version, toy.promise)
                };
                let hit = promise.filter(|_| valid && trusted);
                let (served, promise) = if let Some(promise) = hit {
                    (cached, promise)
                } else {
                    let (version, promise) = fetch_status(cx, ME, small(), &client_check);
                    let mut toy = lock(&client_toy);
                    toy.version = version;
                    toy.promise = Some(promise);
                    toy.valid = true;
                    (version, promise)
                };
                let now = version_now(&client_cell, small());
                cx.op("read", "small", Some(served));
                lock(&client_check).read(promise, now, valid && trusted);
                if ask(cx, FS1, ME, Procedure::FsFetchStatus { fid: big() }).is_ok() {
                    lock(&client_check).call_completed(FS1, ME);
                    lock(&client_toy).trusted = true;
                }
                if round < 6 {
                    pause(cx, Duration::from_secs(2)).unwrap();
                }
            }
        });
        let operator = Arc::clone(&cell);
        setup.task("operator", move |cx: &TaskCx| {
            owe_a_break(cx, &operator);
            ask(cx, FS1, PEER, Procedure::SimDeliverBreaks).unwrap();
            let probe = Procedure::SimForge {
                from: FS1,
                to: ME,
                procedure: CbProc::Probe,
            };
            ask(cx, NETWORK, PEER, probe).unwrap();
        });
        let (service_seen, service_toy) = (Arc::clone(&calls), Arc::clone(&toy));
        setup.task("callbacks", move |cx: &TaskCx| {
            toy_service(cx, &service_seen, &service_toy, Duration::from_secs(30));
        });
        watch_continuity(setup, &cell, &check);
    });
    let cell = lock(&cell).clone();
    let calls = lock(&calls).clone();
    (outcome, cell, calls)
}

#[test]
fn a14_every_retransmission_of_a_break_dropped_while_calls_succeed() {
    for seed in 1..=3 {
        let (outcome, mut cell, seen) = a14_run("cb-a14", seed, true);
        let (again, _, _) = a14_run("cb-a14", seed, true);
        assert_eq!(outcome.trace, again.trace, "seed {seed}");
        let trace = &outcome.trace;
        assert_eq!(outcome.failure, None, "seed {seed}: {trace}");
        for attempt in 1..=PUSH_ATTEMPTS {
            assert!(trace.contains(&format!(" world lose p0 try {attempt}\n")));
        }
        assert!(trace.contains(" world expire p0\n"));
        let server = cell.file_server(FS1).unwrap();
        assert_eq!(
            server.failed_breaks(),
            &[CallbackBreak::new(ME, small(), 1)]
        );
        assert_eq!(server.lost_clients(), []);
        let names: Vec<&str> = seen.iter().map(|call| call.procedure.name()).collect();
        assert!(!names.contains(&"cb.callback"), "{names:?}");
        assert!(names.contains(&"cb.probe"), "the forged probe arrived");
        assert!(names.contains(&CbProc::InitState(Reset::One).name()));
        // The client's next call was held until the reset was answered.
        let held_at = trace.find(" world hold c").unwrap();
        let number: String = trace
            .get(held_at + 13..)
            .unwrap()
            .chars()
            .take_while(char::is_ascii_digit)
            .collect();
        let accept = trace.find(" t2 op service cb.init_state\n").unwrap();
        let reply = trace.find(&format!(" world reply c{number} ")).unwrap();
        assert!(held_at < accept && accept < reply, "seed {seed}");
        // Every read after the reset is of the current version.
        let reads: Vec<u64> = ops(trace)
            .iter()
            .filter(|op| op.label == "read")
            .filter_map(|op| op.value)
            .collect();
        assert_eq!(reads.last(), Some(&2), "seed {seed}");
    }
}

#[test]
fn without_a14_a_stale_read_after_the_next_call_fails_the_continuity_check() {
    for seed in 1..=3 {
        let (outcome, _, seen) = a14_run("cb-a14-off", seed, false);
        assert_eq!(
            outcome.failure,
            Some(Failure::Invariant(CONTINUITY)),
            "seed {seed}: {}",
            outcome.trace
        );
        assert!(
            seen.iter()
                .all(|call| call.procedure.kind() != CbKind::Reset)
        );
    }
}

fn valid_reset_run(seed: u64) -> (Outcome, Cell) {
    let mut fresh = cell();
    fresh.drop_callbacks(ME, CbKind::Break, PUSH_ATTEMPTS);
    let cell: Shared = Arc::new(Mutex::new(fresh));
    let calls = Seen::default();
    let toy = Arc::new(Mutex::new(Toy::default()));
    let check = Arc::new(Mutex::new(Continuity::default()));
    let outcome = runs("cb-a14-recover", seed, &cell, |setup| {
        let (client_cell, client_toy, client_check) =
            (Arc::clone(&cell), Arc::clone(&toy), Arc::clone(&check));
        setup.task("client", move |cx: &TaskCx| {
            let (first_ver, first_promise) = fetch_status(cx, ME, small(), &client_check);
            assert_eq!(first_ver, 1);
            {
                let mut toy = lock(&client_toy);
                toy.version = first_ver;
                toy.promise = Some(first_promise);
                toy.valid = true;
                toy.trusted = true;
            }
            complete_after_first_failure(cx, &client_cell, &client_check);
            {
                let toy = lock(&client_toy);
                assert!(!toy.valid && !toy.trusted, "reset cleared cache and trust");
            }
            let (second_ver, second_promise) = fetch_status(cx, ME, small(), &client_check);
            assert_eq!(second_ver, 2);
            {
                let mut toy = lock(&client_toy);
                toy.version = second_ver;
                toy.promise = Some(second_promise);
                toy.valid = true;
                toy.trusted = true;
            }
            await_fs1(cx, &client_cell, POLL, None, |server| {
                server.data_version(small()) == Some(3) && server.owed_breaks().is_empty()
            });
            let (valid, trusted, cached, promise) = {
                let toy = lock(&client_toy);
                (toy.valid, toy.trusted, toy.version, toy.promise.unwrap())
            };
            assert!(valid && trusted);
            assert_eq!(cached, 2);
            cx.op("read", "small", Some(cached));
            lock(&client_check).read(promise, 3, true);
        });
        let operator = Arc::clone(&cell);
        setup.task("operator", move |cx: &TaskCx| {
            await_fs1(cx, &operator, POLL, None, |server| {
                server.promise_holders(small()) == [ME]
            });
            assert_eq!(peer_write(cx, small()), 2);
            ask(cx, FS1, PEER, Procedure::SimDeliverBreaks).unwrap();
            await_fs1(cx, &operator, POLL, None, |server| {
                server.lost_clients().is_empty()
                    && server.failed_breaks().len() == 1
                    && server.promise_holders(small()) == [ME]
            });
            lock(&operator).drop_callbacks(ME, CbKind::Break, 1);
            assert_eq!(peer_write(cx, small()), 3);
            ask(cx, FS1, PEER, Procedure::SimDeliverBreaks).unwrap();
        });
        let (service_seen, service_toy) = (Arc::clone(&calls), Arc::clone(&toy));
        setup.task("callbacks", move |cx: &TaskCx| {
            toy_service(cx, &service_seen, &service_toy, Duration::from_secs(15));
        });
        watch_continuity(setup, &cell, &check);
    });
    let cell = lock(&cell).clone();
    (outcome, cell)
}

#[test]
fn a14_valid_reset_and_refetch_allows_new_in_flight_break() {
    support::deterministic(None, valid_reset_run, |_, _, cell| {
        let server = cell.file_server(FS1).unwrap();
        assert_eq!(
            server.failed_breaks(),
            &[CallbackBreak::new(ME, small(), 1)]
        );
        assert_eq!(server.lost_clients(), []);
    });
}

fn second_failure_run(seed: u64) -> (Outcome, Cell) {
    no_a14_run("cb-a14-two-fail", seed, |setup, cell, check| {
        let called_after_first = Arc::new(Mutex::new(false));
        let (client_cell, client_called, client_check) = (
            Arc::clone(cell),
            Arc::clone(&called_after_first),
            Arc::clone(check),
        );
        setup.task("client", move |cx: &TaskCx| {
            let (_, first_promise) = fetch_status(cx, ME, small(), &client_check);
            let _ = fetch_status(cx, ME, big(), &client_check);
            handoff_after_first_failure(cx, &client_cell, &client_check, &client_called);
            await_fs1(cx, &client_cell, POLL, None, |server| {
                server.failed_breaks().len() == 2
            });
            let now = version_now(&client_cell, small());
            assert_eq!(now, 2);
            cx.op("read", "small", Some(1));
            lock(&client_check).read(first_promise, now, true);
        });
        let (op_cell, op_called) = (Arc::clone(cell), Arc::clone(&called_after_first));
        setup.task("operator", move |cx: &TaskCx| {
            await_fs1(cx, &op_cell, POLL, None, |server| {
                server.promise_holders(small()) == [ME] && server.promise_holders(big()) == [ME]
            });
            assert_eq!(peer_write(cx, small()), 2);
            ask(cx, FS1, PEER, Procedure::SimDeliverBreaks).unwrap();
            await_handoff(cx, &op_called);
            assert_eq!(peer_write(cx, big()), 2);
            ask(cx, FS1, PEER, Procedure::SimDeliverBreaks).unwrap();
        });
    })
}

#[test]
fn a14_second_failure_does_not_mask_stale_read_from_earlier_failure() {
    let expected = Failure::Invariant(CONTINUITY);
    support::deterministic(Some(&expected), second_failure_run, |_, _, cell| {
        let breaks = [
            CallbackBreak::new(ME, small(), 1),
            CallbackBreak::new(ME, big(), 1),
        ];
        assert_eq!(cell.file_server(FS1).unwrap().failed_breaks(), &breaks);
    });
}

fn ignored_reset_run(seed: u64, stale_other_file: bool) -> (Outcome, Vec<CbRequest>) {
    let mut fresh = cell();
    fresh.drop_callbacks(ME, CbKind::Break, PUSH_ATTEMPTS);
    let cell: Shared = Arc::new(Mutex::new(fresh));
    let calls = Seen::default();
    let check = Arc::new(Mutex::new(Continuity::default()));
    let outcome = runs("cb-a14-ignored-reset", seed, &cell, |setup| {
        let (client_cell, client_check) = (Arc::clone(&cell), Arc::clone(&check));
        setup.task("client", move |cx: &TaskCx| {
            let (_, small_promise) = fetch_status(cx, ME, small(), &client_check);
            let (_, big_promise) = fetch_status(cx, ME, big(), &client_check);
            await_fs1(cx, &client_cell, POLL, None, |server| {
                server.failed_breaks().len() == 1
            });
            if stale_other_file {
                let (ver, fresh_small) = fetch_status(cx, ME, small(), &client_check);
                assert_eq!(ver, 2);
                await_fs1(cx, &client_cell, POLL, None, |server| {
                    server.data_version(big()) == Some(2)
                });
                lock(&client_check).read(fresh_small, 2, true);
                cx.op("read", "big", Some(1));
                lock(&client_check).read(big_promise, 2, true);
            } else {
                complete_volume_status(cx, &client_check);
                cx.op("read", "small", Some(1));
                lock(&client_check).read(small_promise, 2, true);
            }
        });
        let op_cell = Arc::clone(&cell);
        setup.task("operator", move |cx: &TaskCx| {
            await_fs1(cx, &op_cell, POLL, None, |server| {
                server.promise_holders(small()) == [ME] && server.promise_holders(big()) == [ME]
            });
            assert_eq!(peer_write(cx, small()), 2);
            ask(cx, FS1, PEER, Procedure::SimDeliverBreaks).unwrap();
            if stale_other_file {
                await_fs1(cx, &op_cell, POLL, None, |server| {
                    let delivered = server.delivered();
                    let reset_done = delivered.iter().any(|(_, p)| p.kind() == CbKind::Reset);
                    server.lost_clients().is_empty() && reset_done
                });
                let big_holders = {
                    let mut cell = lock(&op_cell);
                    cell.file_server(FS1).unwrap().promise_holders(big())
                };
                assert_eq!(big_holders, [], "server reset cleared pre-reset promises");
                assert_eq!(peer_write(cx, big()), 2);
                let owed_empty = {
                    let mut cell = lock(&op_cell);
                    cell.file_server(FS1).unwrap().owed_breaks().is_empty()
                };
                assert!(owed_empty);
            }
        });
        let service_seen = Arc::clone(&calls);
        setup.task("callbacks", move |cx: &TaskCx| {
            // Answers InitState without invalidating cached state.
            service(cx, &service_seen, Duration::from_secs(15), &|_| {});
        });
        watch_continuity(setup, &cell, &check);
    });
    let calls = lock(&calls).clone();
    (outcome, calls)
}

#[test]
fn a14_ignored_reset_remains_detectable_on_broken_and_other_files() {
    let expected = Failure::Invariant(CONTINUITY);
    for stale_other_file in [false, true] {
        support::deterministic(
            Some(&expected),
            |seed| ignored_reset_run(seed, stale_other_file),
            |seed, _, seen| {
                let reset_seen = seen.iter().any(|cb| cb.procedure.kind() == CbKind::Reset);
                assert!(
                    reset_seen,
                    "seed {seed}, other {stale_other_file}: reset reached the callback service"
                );
            },
        );
    }
}

fn second_client_run(seed: u64) -> (Outcome, Cell) {
    let mut fresh = cell();
    fresh.drop_callbacks(OTHER, CbKind::Break, PUSH_ATTEMPTS);
    fresh.drop_callbacks(ME, CbKind::Break, 1);
    let cell: Shared = Arc::new(Mutex::new(fresh));
    let calls = Seen::default();
    let me_called = Arc::new(Mutex::new(false));
    let check = Arc::new(Mutex::new(Continuity::default()));
    let outcome = runs("cb-a14-second-client", seed, &cell, |setup| {
        let (client_cell, client_called, client_check) = (
            Arc::clone(&cell),
            Arc::clone(&me_called),
            Arc::clone(&check),
        );
        setup.task("client", move |cx: &TaskCx| {
            let (_, my_promise) = fetch_status(cx, ME, small(), &client_check);
            handoff_after_first_failure(cx, &client_cell, &client_check, &client_called);
            await_fs1(cx, &client_cell, POLL, None, |server| {
                server.data_version(small()) == Some(2) && server.owed_breaks().is_empty()
            });
            cx.op("read", "small", Some(1));
            lock(&client_check).read(my_promise, 2, true);
        });
        let (op_cell, op_called, op_check) = (
            Arc::clone(&cell),
            Arc::clone(&me_called),
            Arc::clone(&check),
        );
        setup.task("operator", move |cx: &TaskCx| {
            let _ = fetch_status(cx, OTHER, big(), &op_check);
            await_fs1(cx, &op_cell, POLL, None, |server| {
                server.promise_holders(small()) == [ME]
            });
            assert_eq!(peer_write(cx, big()), 2);
            ask(cx, FS1, PEER, Procedure::SimDeliverBreaks).unwrap();
            await_handoff(cx, &op_called);
            assert_eq!(peer_write(cx, small()), 2);
            ask(cx, FS1, PEER, Procedure::SimDeliverBreaks).unwrap();
        });
        let service_seen = Arc::clone(&calls);
        setup.task("callbacks", move |cx: &TaskCx| {
            service(cx, &service_seen, Duration::from_secs(15), &|_| {});
        });
        watch_continuity(setup, &cell, &check);
    });
    let cell = lock(&cell).clone();
    (outcome, cell)
}

#[test]
fn a14_second_client_failure_does_not_taint_first_client() {
    support::deterministic(None, second_client_run, |_, _, cell| {
        let server = cell.file_server(FS1).unwrap();
        assert_eq!(
            server.failed_breaks(),
            &[CallbackBreak::new(OTHER, big(), 1)]
        );
        assert_eq!(server.lost_clients(), [OTHER]);
    });
}

fn repeated_writes_run(seed: u64) -> (Outcome, Cell) {
    no_a14_run("cb-a14-writes", seed, |setup, cell, check| {
        let (client_cell, client_check) = (Arc::clone(cell), Arc::clone(check));
        setup.task("client", move |cx: &TaskCx| {
            let (_, promise) = fetch_status(cx, ME, small(), &client_check);
            complete_after_first_failure(cx, &client_cell, &client_check);
            let now = version_now(&client_cell, small());
            assert_eq!(now, 3);
            cx.op("read", "small", Some(1));
            lock(&client_check).read(promise, now, true);
        });
        let op_cell = Arc::clone(cell);
        setup.task("operator", move |cx: &TaskCx| {
            await_fs1(cx, &op_cell, POLL, None, |server| {
                server.promise_holders(small()) == [ME]
            });
            assert_eq!(peer_write(cx, small()), 2);
            ask(cx, FS1, PEER, Procedure::SimDeliverBreaks).unwrap();
            assert_eq!(peer_write(cx, small()), 3);
        });
    })
}

#[test]
fn a14_repeated_writes_before_failure_record_the_broken_version() {
    let expected = Failure::Invariant(CONTINUITY);
    support::deterministic(Some(&expected), repeated_writes_run, |_, _, cell| {
        let server = cell.file_server(FS1).unwrap();
        assert_eq!(
            server.failed_breaks(),
            &[CallbackBreak::new(ME, small(), 1)]
        );
        assert_eq!(server.data_version(small()), Some(3));
    });
}

/// The daemon side of the front-end run: reads `small()` (version 1)
/// and sends the reply at epoch 0; records a break of version 1, in
/// process and as an advance to epoch 1; yields; sends a reply of
/// version 1 produced before the break, still at epoch 0; then, after a
/// peer's write, reads version 2 and sends it at epoch 1. `late_in_process`
/// plants an in-process submission of version 1 after its break.
#[track_caller]
fn daemon(
    cx: &TaskCx,
    link: &Mutex<Option<Arc<front::Shared>>>,
    order: &Mutex<BreakOrder>,
    late_in_process: bool,
) {
    let shared = loop {
        if let Some(shared) = lock(link).clone() {
            break shared;
        }
        pause(cx, Duration::from_millis(1)).unwrap();
    };
    let read = |cx: &TaskCx| version_of(&ask(cx, FS1, ME, status_call()).unwrap());
    let first = read(cx);
    lock(order).submitted(Binding::InProcess, small(), first);
    assert!(shared.send(
        cx,
        Item::Reply {
            epoch: 0,
            fid: small(),
            version: first
        }
    ));
    lock(order).effective(Binding::InProcess, small(), first);
    cx.op("daemon-advance", "small", Some(1));
    assert!(shared.send(
        cx,
        Item::Advance {
            epoch: 1,
            fid: small(),
            version: first
        }
    ));
    pause(cx, Duration::from_millis(1)).unwrap();
    if late_in_process {
        lock(order).submitted(Binding::InProcess, small(), first);
    }
    assert!(shared.send(
        cx,
        Item::Reply {
            epoch: 0,
            fid: small(),
            version: first
        }
    ));
    peer_write(cx, small());
    let second = read(cx);
    lock(order).submitted(Binding::InProcess, small(), second);
    assert!(shared.send(
        cx,
        Item::Reply {
            epoch: 1,
            fid: small(),
            version: second
        }
    ));
    shared.close(cx);
}

fn front_run(seed: u64, compare: bool, late_in_process: bool) -> Outcome {
    let cell: Shared = Arc::new(Mutex::new(cell()));
    let order = Arc::new(Mutex::new(BreakOrder::default()));
    let link: Arc<Mutex<Option<Arc<front::Shared>>>> = Arc::default();
    runs("cb-front", seed, &cell, |setup| {
        let (daemon_link, daemon_order) = (Arc::clone(&link), Arc::clone(&order));
        setup.task("daemon", move |cx: &TaskCx| {
            daemon(cx, &daemon_link, &daemon_order, late_in_process);
        });
        let (front_link, front_order) = (Arc::clone(&link), Arc::clone(&order));
        setup.task("front-end", move |cx: &TaskCx| {
            let shared = front::Shared::new(cx.signal());
            *lock(&front_link) = Some(Arc::clone(&shared));
            let mut front = FrontEnd::new();
            if !compare {
                front.plant_no_compare();
            }
            front::run_front_end(
                cx,
                &shared,
                &mut front,
                &front_order,
                Duration::from_secs(30),
            );
        });
        let check = Arc::clone(&order);
        setup.check_each_step(move || lock(&check).check());
    })
}

#[test]
fn the_front_end_applies_an_advance_on_its_own_step() {
    for seed in 1..=3 {
        let outcome = front_run(seed, true, false);
        assert_eq!(outcome.failure, None, "seed {seed}: {}", outcome.trace);
        assert_eq!(outcome.trace, front_run(seed, true, false).trace);
        let steps: Vec<(String, String, u64, u64)> = ops(&outcome.trace)
            .into_iter()
            .filter(|op| op.label.starts_with("front-") || op.label == "daemon-advance")
            .map(|op| (op.label, op.object, op.value.unwrap(), op.decision))
            .collect();
        let shape: Vec<(&str, &str, u64)> = steps
            .iter()
            .map(|(label, object, epoch, _)| (label.as_str(), object.as_str(), *epoch))
            .filter(|(label, _, _)| *label != "daemon-advance")
            .collect();
        assert_eq!(
            shape,
            [
                ("front-write", "f100.2.1:v1", 0),
                ("front-apply", "f100.2.1:v1", 1),
                ("front-discard", "f100.2.1:v1", 0),
                ("front-write", "f100.2.1:v2", 1),
            ],
            "seed {seed}"
        );
        let sent = steps
            .iter()
            .find(|step| step.0 == "daemon-advance")
            .unwrap()
            .3;
        let applied = steps.iter().find(|step| step.0 == "front-apply").unwrap().3;
        assert!(sent < applied, "seed {seed}: applied on a later step");
        // Each item on its own step.
        let decisions: Vec<u64> = steps
            .iter()
            .filter(|step| step.0.starts_with("front-"))
            .map(|step| step.3)
            .collect();
        assert!(
            decisions.windows(2).all(|pair| pair[0] < pair[1]),
            "seed {seed}"
        );
    }
}

#[test]
fn a_front_end_that_skips_the_comparison_or_a_late_in_process_reply_breaks_the_order() {
    for seed in 1..=3 {
        for (compare, late) in [(false, false), (true, true)] {
            let outcome = front_run(seed, compare, late);
            assert_eq!(
                outcome.failure,
                Some(Failure::Invariant(BREAK_ORDER)),
                "seed {seed}, compare {compare}, late {late}: {}",
                outcome.trace
            );
        }
    }
}
