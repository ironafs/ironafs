// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The workers' turns, one step or one turn at a time.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use ironafs_netgen::{
    Cause, Change, DUMP_DEADLINE, Loss, Move, Received, Side, Stopped, Unavailable,
};
use ironafs_os::{Ready, RouteError, Sent, Waited};
use ironafs_time::ClockKind;

use super::Rig;
use super::script::{Reply, SentRequest, ack, broken, interrupted, refusal, route};
use crate::monitor::startup::Running;
use crate::monitor::state::Pair;
use crate::monitor::worker::{Checked, Dispatched, Look, RECEIVE_BATCH, ROUTE_WAIT_HORIZON};

const SIDES: [Side; 2] = [Side::Notify, Side::Request];

/// A wait that reports the socket readable and the wake signalled.
const BOTH: Ready = Ready {
    readable: true,
    error: false,
    hangup: false,
    woken: true,
};

const ERROR: Ready = Ready {
    readable: false,
    error: true,
    hangup: false,
    woken: false,
};

const HANGUP: Ready = Ready {
    readable: false,
    error: false,
    hangup: true,
    woken: false,
};

fn overflow() -> RouteError {
    RouteError::Overflow(broken())
}

#[test]
fn the_first_snapshot_is_two_dumps_then_a_barrier_and_publishes() {
    let rig = Rig::started();
    let sent = |side, sequence| SentRequest {
        side,
        socket: 1,
        sequence,
    };
    assert_eq!(
        rig.script.sends(),
        [
            sent(Side::Request, 1),
            sent(Side::Request, 2),
            sent(Side::Notify, 1)
        ]
    );
    assert_eq!(rig.told.causes(), [Cause::Snapshot]);
    assert_eq!(rig.reader.current().unwrap().get(), 1);
}

#[test]
fn a_notification_received_in_a_turn_moves_the_generation() {
    let mut rig = Rig::started();
    rig.script.reply(Side::Notify, Reply::Datagram(route()));
    rig.notify.turn().unwrap();
    assert_eq!(rig.reader.current().unwrap().get(), 2);
}

#[test]
fn a_failed_signal_stops_the_source_and_the_unsignalled_worker_ends_at_its_next_turn() {
    let mut rig = Rig::new();
    rig.request.turn().unwrap();
    rig.script.fail(|faults| faults.signals.notify = true);
    // The address dump's end asks for the barrier: the notify worker's
    // signal fails.
    assert_eq!(rig.request.turn(), Err(Stopped));
    assert!(!rig.script.is_signalled(Side::Notify));
    assert_eq!(rig.told.stops(), 1);
    assert!(rig.reader.current().is_err());
    assert_eq!(rig.notify.turn(), Err(Stopped));
}

#[test]
fn a_failed_clear_stops_the_source_at_once_and_signals_the_other_worker() {
    for side in SIDES {
        let mut rig = Rig::started();
        rig.script.fail(|faults| *faults.clears.of_mut(side) = true);
        let before = rig.script.signals(side.peer());
        assert_eq!(rig.worker(side).turn(), Err(Stopped));
        assert_eq!(rig.told.stops(), 1);
        assert!(rig.reader.current().is_err());
        assert_eq!(rig.script.signals(side.peer()), before + 1);
    }
}

#[test]
fn a_signal_after_the_state_was_read_ends_the_wait() {
    let mut rig = Rig::started();
    rig.request.clear().unwrap();
    let look = rig.request.look().unwrap();
    assert!(look.send.is_none());
    rig.resumed();
    let waited = rig.request.wait(&look, ROUTE_WAIT_HORIZON).unwrap();
    assert!(matches!(waited, Waited::Ready(Ready { woken: true, .. })));
}

#[test]
fn a_change_signalled_just_before_the_clear_is_acted_on_in_the_same_turn() {
    let mut rig = Rig::started();
    let shared = Arc::clone(&rig.shared);
    rig.script.at_clear(Side::Request, move || {
        shared.hold(None, |state| state.monitor.resumed()).unwrap();
    });
    let before = rig.script.sends().len();
    rig.request.turn().unwrap();
    assert_eq!(rig.script.sends().len(), before + 1);
}

#[test]
fn a_stop_decided_before_the_wait_returned_ends_the_worker_without_a_receive() {
    for side in SIDES {
        let mut rig = Rig::started();
        rig.script.reply(side, Reply::Datagram(route()));
        let before = rig.script.receives(side);
        let shared = Arc::clone(&rig.shared);
        // The stop comes while the worker waits, and signals its wake.
        rig.script.at_wait(side, move || shared.stop(None));
        assert_eq!(rig.worker(side).turn(), Err(Stopped));
        assert_eq!(rig.script.receives(side), before);
    }
}

#[test]
fn a_late_attempt_ends_before_the_datagram_that_answers_it_is_read() {
    let mut rig = Rig::new();
    rig.dumps();
    rig.notify.clear().unwrap();
    let look = rig.notify.look().unwrap();
    assert!(!rig.script.is_signalled(Side::Notify));
    // The send queues the acknowledgement.
    let sent = rig.notify.dispatch(&look).unwrap();
    assert_eq!(sent, Dispatched::Made(look.due));
    assert!(look.due.is_some());
    rig.advance(10);
    let receives = rig.script.receives(Side::Notify);
    assert_eq!(rig.notify.act(&Ok(Waited::Ready(BOTH))), Ok(Some(false)));
    assert_eq!(rig.script.receives(Side::Notify), receives);
    // Its receive ends it, before what it brought is looked at.
    rig.notify.receive(&look, false).unwrap();
    assert!(!rig.is_live(Side::Notify));
    assert!(rig.reader.current().is_err());
    // A late dump's socket is not read at all: it is made again.
    let mut rig = Rig::new();
    rig.request.clear().unwrap();
    let look = rig.request.look().unwrap();
    assert_eq!(rig.script.signals(Side::Request), 0);
    assert!(!rig.script.is_signalled(Side::Request));
    rig.request.dispatch(&look).unwrap();
    rig.advance(10);
    assert_eq!(rig.request.act(&Ok(Waited::Ready(BOTH))), Ok(None));
    assert!(!rig.is_live(Side::Request));
    rig.request.turn().unwrap();
    assert_eq!(rig.script.made(Side::Request), 2);
}

#[test]
fn an_interrupted_wait_is_made_again_with_the_time_then_left() {
    let mut rig = Rig::new();
    rig.script.set_silent(true);
    let clock = Arc::clone(&rig.clock);
    rig.script.at_wait(Side::Request, move || {
        clock.advance(Duration::from_millis(3_200)).unwrap();
    });
    for _ in 0..4 {
        rig.script
            .wait_returns(Side::Request, Ok(Waited::Interrupted));
        rig.request.turn().unwrap();
    }
    let second = ROUTE_WAIT_HORIZON;
    // 10, 6.8, 3.6 and 0.4 seconds were left.
    assert_eq!(
        rig.script.timeouts(Side::Request),
        [second, second, second, Duration::from_millis(400)]
    );
    assert_eq!(rig.script.sends().len(), 1);
}

#[test]
fn an_interrupted_send_is_made_again_until_its_deadline_and_not_after() {
    let mut rig = Rig::new();
    let clock = Arc::clone(&rig.clock);
    rig.script.at_send(Side::Request, move || {
        clock.advance(Duration::from_secs(4)).unwrap();
    });
    for _ in 0..4 {
        rig.script
            .send_returns(Side::Request, Ok(Sent::Interrupted));
    }
    rig.request.turn().unwrap();
    let sends = rig.script.sends();
    // At 4 and 8 seconds the deadline was still ahead; at 12 it was not.
    assert_eq!(sends.len(), 3);
    assert!(sends.iter().all(|sent| *sent == sends[0]));
    assert!(!rig.is_live(Side::Request));
    // Nothing failed to be sent: the socket is made again with no wait.
    assert_eq!(rig.script.timeouts(Side::Request), []);
    assert_eq!(rig.script.made(Side::Request), 2);
}

#[test]
fn an_interrupted_send_whose_attempt_was_abandoned_is_followed_by_no_wait() {
    let mut rig = Rig::started();
    rig.resumed();
    let shared = Arc::clone(&rig.shared);
    rig.script.at_send(Side::Request, move || {
        shared.hold(None, |state| state.monitor.resumed()).unwrap();
    });
    rig.script
        .send_returns(Side::Request, Ok(Sent::Interrupted));
    let (sends, waits) = (
        rig.script.sends().len(),
        rig.script.timeouts(Side::Request).len(),
    );
    rig.request.turn().unwrap();
    assert_eq!(rig.script.sends().len(), sends + 1);
    assert_eq!(rig.script.timeouts(Side::Request).len(), waits);
    assert_eq!(rig.script.made(Side::Request), 2);
}

#[test]
fn an_interrupted_receive_starts_the_turn_again_with_the_time_then_left() {
    let mut rig = Rig::new();
    rig.script.set_silent(true);
    let clock = Arc::clone(&rig.clock);
    rig.script.at_receive(Side::Request, move || {
        clock.advance(Duration::from_millis(3_200)).unwrap();
    });
    for _ in 0..4 {
        rig.script.reply(Side::Request, Reply::Interrupted);
    }
    for turn in 1..=4 {
        rig.request.turn().unwrap();
        assert_eq!(rig.script.receives(Side::Request), turn);
    }
    let second = ROUTE_WAIT_HORIZON;
    // 10, 6.8, 3.6 and 0.4 seconds were left.
    assert_eq!(
        rig.script.timeouts(Side::Request),
        [second, second, second, Duration::from_millis(400)]
    );
    assert_eq!(rig.script.sends().len(), 1);
    // The last one came back after the deadline.
    assert!(!rig.is_live(Side::Request));
}

#[test]
fn a_stop_during_an_interrupted_send_ends_the_worker_without_another() {
    let mut rig = Rig::new();
    let shared = Arc::clone(&rig.shared);
    rig.script.at_send(Side::Request, move || shared.stop(None));
    rig.script
        .send_returns(Side::Request, Ok(Sent::Interrupted));
    assert_eq!(rig.request.turn(), Err(Stopped));
    assert_eq!(rig.script.sends().len(), 1);
}

#[test]
fn eight_dumps_never_answered_stop_the_source_after_eight_deadlines() {
    let mut rig = Rig::new();
    rig.script.set_silent(true);
    let waits = Arc::new(AtomicUsize::new(0));
    let (clock, counted) = (Arc::clone(&rig.clock), Arc::clone(&waits));
    rig.script.at_wait(Side::Request, move || {
        counted.fetch_add(1, Ordering::SeqCst);
        clock.advance(ROUTE_WAIT_HORIZON).unwrap();
    });
    rig.request.run();
    // One second a wait.
    let deadline = usize::try_from(DUMP_DEADLINE.as_secs()).unwrap();
    assert_eq!(waits.load(Ordering::SeqCst), 8 * deadline);
    let sockets: Vec<u32> = rig.script.sends().iter().map(|sent| sent.socket).collect();
    assert_eq!(sockets, [1, 2, 3, 4, 5, 6, 7, 8]);
    assert_eq!(rig.told.stops(), 1);
}

#[test]
fn the_eighth_expiry_ends_the_worker_before_its_wait_and_signals_the_other() {
    let mut rig = Rig::new();
    rig.script.set_silent(true);
    for round in 1..=8 {
        let look = rig.request.look().unwrap();
        rig.request.dispatch(&look).unwrap();
        rig.advance(10);
        let signals = rig.script.signals(Side::Notify);
        let checked = rig.request.check(look.due);
        if round < 8 {
            assert_eq!(checked, Ok(Checked::Renew), "{round}");
            assert!(rig.request.renew().unwrap());
        } else {
            assert_eq!(checked, Err(Stopped));
            assert_eq!(rig.script.signals(Side::Notify), signals + 1);
        }
    }
    assert_eq!(rig.script.timeouts(Side::Request), []);
}

#[test]
fn a_failing_clock_ends_the_attempt_once_then_leaves_one_horizon_per_turn() {
    let (mut rig, look) = outstanding(Side::Request);
    let losses = rig.told.losses().len();
    rig.clock.set_failing(ClockKind::Awake, true);
    assert_eq!(rig.request.check(look.due), Ok(Checked::Renew));
    assert!(rig.request.renew().unwrap());
    let (sends, waits) = (
        rig.script.sends().len(),
        rig.script.timeouts(Side::Request).len(),
    );
    for _ in 0..5 {
        rig.request.turn().unwrap();
        rig.script.reply(Side::Notify, Reply::Datagram(route()));
        rig.notify.turn().unwrap();
    }
    assert_eq!(rig.told.losses().len(), losses + 1);
    // Nothing is registered, and each turn waits.
    assert_eq!(rig.script.sends().len(), sends);
    let timeouts = rig.script.timeouts(Side::Request);
    assert_eq!(timeouts[waits..], [ROUTE_WAIT_HORIZON; 5]);
    // Notifications are still followed.
    let changes = rig
        .told
        .causes()
        .iter()
        .filter(|cause| matches!(cause, Cause::Changed(_)))
        .count();
    assert_eq!(changes, 5);
    rig.clock.set_failing(ClockKind::Awake, false);
    rig.recover();
}

#[test]
fn a_clock_that_failed_and_returned_ends_the_attempt_once_before_the_wait() {
    for side in SIDES {
        let (mut rig, look) = outstanding(side);
        let due = look.due;
        assert!(due.is_some());
        let losses = rig.told.losses().len();
        rig.clock.set_failing(ClockKind::Awake, true);
        assert!(ironafs_time::Clock::sample(&*rig.clock).is_err());
        rig.clock.set_failing(ClockKind::Awake, false);
        assert!(ironafs_time::Clock::sample(&*rig.clock).is_ok());
        // A late barrier leaves its socket in place.
        let expected = match side {
            Side::Notify => Checked::Wait(ROUTE_WAIT_HORIZON),
            Side::Request => Checked::Renew,
        };
        assert_eq!(rig.worker(side).check(due), Ok(expected));
        assert!(!rig.is_live(side));
        assert_eq!(rig.worker(side).check(due), Ok(expected));
        assert_eq!(rig.told.losses().len(), losses + 1);
        rig.recover();
    }
}

#[test]
fn an_unexplained_error_or_hangup_drops_the_datagram_and_renews_the_socket() {
    for side in SIDES {
        for ready in [ERROR, HANGUP] {
            for reply in [
                None,
                Some(Reply::Datagram(route())),
                Some(Reply::Error(RouteError::NotKernel(7))),
                Some(Reply::Interrupted),
            ] {
                let mut rig = Rig::started();
                let receives = rig.script.receives(side);
                if let Some(reply) = reply {
                    rig.script.reply(side, reply);
                    // More of the same: the fault gets one receive only.
                    rig.script.reply(side, Reply::Interrupted);
                }
                rig.script.wait_returns(side, Ok(Waited::Ready(ready)));
                rig.worker(side).turn().unwrap();
                assert_eq!(rig.script.receives(side), receives + 1);
                assert_eq!(
                    rig.told.causes(),
                    [Cause::Snapshot, Cause::Lost(Loss::Failed)]
                );
                assert!(rig.reader.current().is_err());
                let sends = rig.script.sends().len();
                rig.worker(side).turn().unwrap();
                assert_eq!(rig.script.made(side), 2);
                rig.recover();
                // The next dump went out on the socket now in place.
                assert_eq!(
                    rig.script.sends()[sends].socket,
                    rig.script.made(Side::Request)
                );
            }
        }
    }
}

/// A rig recovering from a resume whose `side` has just sent its request,
/// which goes unanswered: what the worker read before that send.
fn outstanding(side: Side) -> (Rig, Look<super::Scripted>) {
    let mut rig = Rig::started();
    rig.resumed();
    if side == Side::Notify {
        rig.dumps();
    }
    rig.script.set_silent(true);
    let look = rig.worker(side).look().unwrap();
    rig.worker(side).dispatch(&look).unwrap();
    assert!(rig.is_live(side));
    rig.script.set_silent(false);
    (rig, look)
}

#[test]
fn an_unexplained_flag_or_a_failed_wait_ends_the_live_attempt_and_renews_the_socket() {
    for side in SIDES {
        for ready in [Some(ERROR), Some(HANGUP), None] {
            for reply in [
                None,
                Some(Reply::Interrupted),
                Some(Reply::Datagram(route())),
            ] {
                let (mut rig, look) = outstanding(side);
                let context = format!("{side:?} {ready:?} {}", reply.is_some());
                if let Some(reply) = reply {
                    rig.script.reply(side, reply);
                    rig.script.reply(side, Reply::Interrupted);
                }
                let receives = rig.script.receives(side);
                let waited = ready.map_or_else(
                    || Err(RouteError::Wait(broken())),
                    |ready| Ok(Waited::Ready(ready)),
                );
                let read = rig.worker(side).act(&waited).unwrap();
                assert_eq!(read, ready.map(|_| true), "{context}");
                if let Some(flagged) = read {
                    rig.worker(side).receive(&look, flagged).unwrap();
                }
                assert_eq!(
                    rig.script.receives(side),
                    receives + usize::from(read.is_some())
                );
                assert!(!rig.is_live(side), "{context}");
                assert_eq!(
                    rig.told.causes(),
                    [
                        Cause::Snapshot,
                        Cause::Lost(Loss::Resumed),
                        Cause::Lost(Loss::Failed)
                    ],
                    "{context}"
                );
                assert!(rig.reader.current().is_err());
                let made = rig.script.made(side);
                rig.worker(side).turn().unwrap();
                assert_eq!(rig.script.made(side), made + 1, "{context}");
                rig.recover();
            }
        }
    }
}

#[test]
fn an_idle_request_socket_s_losses_never_add_up_to_a_stop() {
    // Each abandons a snapshot whose dumps are both answered, so no dump is
    // live and none completes between them.
    let mut rig = Rig::started();
    rig.resumed();
    for _ in 0..10 {
        rig.dumps();
        let idle = rig.request.look().unwrap();
        assert!(idle.send.is_none() && !rig.is_live(Side::Request));
        rig.script.reply(Side::Request, Reply::Error(overflow()));
        assert_eq!(rig.request.act(&Ok(Waited::Ready(ERROR))), Ok(Some(true)));
        rig.request.receive(&idle, true).unwrap();
        assert!(rig.reader.current().is_err());
        assert_eq!(rig.told.losses().last(), Some(&Loss::Overflow));
        let made = rig.script.made(Side::Request);
        rig.request.turn().unwrap();
        assert_eq!(rig.script.made(Side::Request), made + 1);
    }
    assert_eq!(rig.told.losses().len(), 11);
    rig.recover();
}

#[test]
fn a_request_socket_s_overflow_abandons_the_live_barrier_uncounted() {
    for answered_first in [true, false] {
        let mut rig = Rig::started();
        rig.resumed();
        // More than the failures that stop the source, and no snapshot
        // completed between them.
        for round in 1..=10_u32 {
            rig.dumps();
            let look = rig.notify.look().unwrap();
            rig.notify.dispatch(&look).unwrap();
            assert!(rig.is_live(Side::Notify));
            let idle = rig.request.look().unwrap();
            assert!(idle.send.is_none());
            rig.script.reply(Side::Request, Reply::Error(overflow()));
            assert_eq!(rig.request.act(&Ok(Waited::Ready(ERROR))), Ok(Some(true)));
            // The barrier's answer is queued already.
            if answered_first {
                rig.notify.receive(&look, false).unwrap();
            }
            rig.request.receive(&idle, true).unwrap();
            assert!(!rig.is_live(Side::Notify));
            if !answered_first {
                rig.notify.receive(&look, false).unwrap();
            }
            assert!(rig.reader.current().is_err(), "{answered_first} {round}");
            let losses = rig.told.losses();
            assert_eq!(losses.len(), usize::try_from(round).unwrap() + 1);
            assert_eq!(losses.last(), Some(&Loss::Overflow));
            let made = rig.script.made(Side::Request);
            rig.request.turn().unwrap();
            assert_eq!(rig.script.made(Side::Request), made + 1);
            assert_eq!(rig.script.made(Side::Notify), 1);
        }
        rig.recover();
        assert_eq!(
            rig.told.causes().last(),
            Some(&Cause::Snapshot),
            "{answered_first}"
        );
    }
}

#[test]
fn an_error_with_an_overflow_is_the_overflow_and_with_a_hangup_a_failure() {
    let hangup_too = Ready {
        hangup: true,
        ..ERROR
    };
    for side in SIDES {
        for (ready, loss) in [(ERROR, Loss::Overflow), (hangup_too, Loss::Failed)] {
            let mut rig = Rig::started();
            rig.script.reply(side, Reply::Error(overflow()));
            rig.script.wait_returns(side, Ok(Waited::Ready(ready)));
            rig.worker(side).turn().unwrap();
            assert_eq!(rig.told.losses(), [loss]);
        }
    }
}

#[test]
fn a_fault_the_request_worker_recorded_holds_off_the_notify_worker_s_publication() {
    let mut rig = Rig::new();
    rig.dumps();
    let look = rig.request.look().unwrap();
    assert_eq!(rig.request.act(&Ok(Waited::Ready(HANGUP))), Ok(Some(true)));
    // The barrier goes out and its acknowledgement is read meanwhile.
    rig.notify.turn().unwrap();
    assert_eq!(rig.script.receives(Side::Notify), 2);
    assert!(rig.reader.current().is_err());
    rig.request.receive(&look, true).unwrap();
    assert!(!rig.is_live(Side::Notify));
    rig.recover();
    assert_eq!(rig.told.causes(), [Cause::Snapshot]);
}

#[test]
fn a_batch_of_foreign_datagrams_without_a_flag_takes_no_clock_sample() {
    for side in SIDES {
        let (mut rig, _) = outstanding(side);
        let clock = Arc::clone(&rig.clock);
        rig.script.at_receive(side, move || {
            clock.set_failing(ClockKind::Awake, true);
        });
        for _ in 0..RECEIVE_BATCH {
            rig.script
                .reply(side, Reply::Error(RouteError::NotKernel(7)));
        }
        let before = rig.script.receives(side);
        rig.worker(side).turn().unwrap();
        rig.clock.set_failing(ClockKind::Awake, false);
        assert_eq!(
            ironafs_time::Clock::sample(&*rig.clock)
                .unwrap()
                .doubt
                .awake,
            0
        );
        assert_eq!(rig.script.receives(side), before + RECEIVE_BATCH);
        assert!(rig.is_live(side));
    }
}

#[test]
fn each_receive_failure_is_told_as_its_own_loss() {
    for (error, loss) in [
        (overflow(), Some(Loss::Overflow)),
        (RouteError::Truncated, Some(Loss::Truncated)),
        (RouteError::Empty, Some(Loss::Failed)),
        (RouteError::Receive(broken()), Some(Loss::Failed)),
        (RouteError::BadSender, None),
        (RouteError::NotKernel(7), None),
    ] {
        let mut rig = Rig::started();
        let context = format!("{error:?}");
        rig.script.reply(Side::Notify, Reply::Error(error));
        rig.notify.turn().unwrap();
        assert_eq!(rig.told.losses().first().copied(), loss, "{context}");
        assert_eq!(rig.reader.current().is_err(), loss.is_some(), "{context}");
    }
}

#[test]
fn a_failed_wait_renews_the_socket_keeps_the_wake_and_the_eighth_stops_the_source() {
    for side in SIDES {
        let mut rig = Rig::started();
        rig.script.set_silent(true);
        for round in 1..=8_usize {
            let error = if round % 2 == 0 {
                RouteError::Wait(broken())
            } else {
                RouteError::Readiness {
                    count: 1,
                    socket: 0x20,
                    wake: 0,
                }
            };
            rig.script.wait_returns(side, Err(error));
            let made = rig.script.made(side);
            let receives = rig.script.receives(side);
            let ended = rig.worker(side).turn();
            assert_eq!(rig.script.receives(side), receives);
            if round < 8 {
                assert_eq!(ended, Ok(()));
                assert_eq!(rig.told.losses(), vec![Loss::Failed; round]);
                rig.worker(side).turn().unwrap();
                assert_eq!(rig.script.made(side), made + 1);
            } else {
                assert_eq!(ended, Err(Stopped));
            }
        }
        assert_eq!(rig.told.stops(), 1);
    }
}

#[test]
fn a_notify_socket_that_never_empties_holds_off_neither_a_barrier_nor_an_expiry() {
    let mut rig = Rig::started();
    let script = rig.script.clone();
    rig.script.at_receive(Side::Notify, move || {
        script.reply(Side::Notify, Reply::Datagram(route()));
    });
    rig.script.reply(Side::Notify, Reply::Datagram(route()));
    rig.script.set_silent(true);
    rig.resumed();
    let before = rig.script.receives(Side::Notify);
    rig.notify.turn().unwrap();
    assert_eq!(rig.script.receives(Side::Notify), before + RECEIVE_BATCH);
    // The barrier is wanted, and goes out in the next turn.
    rig.script.set_silent(false);
    rig.dumps();
    rig.script.set_silent(true);
    let sends = rig.script.sends().len();
    rig.notify.turn().unwrap();
    assert_eq!(rig.script.sends()[sends].side, Side::Notify);
    assert!(rig.is_live(Side::Notify));
    // Late in the middle of a batch: ended before that turn is over.
    let (script, clock) = (rig.script.clone(), Arc::clone(&rig.clock));
    let mut calls = 0;
    rig.script.at_receive(Side::Notify, move || {
        script.reply(Side::Notify, Reply::Datagram(route()));
        calls += 1;
        if calls == 5 {
            clock.advance(Duration::from_secs(10)).unwrap();
        }
    });
    rig.notify.turn().unwrap();
    assert!(!rig.is_live(Side::Notify));
}

#[test]
fn a_refused_dump_is_tried_again_on_a_fresh_socket_only() {
    let mut rig = Rig::started();
    rig.script.set_silent(true);
    rig.resumed();
    let sequence = 3;
    rig.script
        .reply(Side::Request, Reply::Datagram(refusal(sequence)));
    let sends = rig.script.sends().len();
    rig.request.turn().unwrap();
    assert_eq!(rig.script.sends()[sends].sequence, sequence);
    assert_eq!(rig.told.losses(), [Loss::Resumed, Loss::Refused]);
    // The socket, and only then the dump.
    rig.request.turn().unwrap();
    assert_eq!(rig.script.sends().len(), sends + 1);
    rig.request.turn().unwrap();
    assert_eq!(
        rig.script.sends()[sends + 1],
        SentRequest {
            side: Side::Request,
            socket: 2,
            sequence: 1
        }
    );
}

#[test]
fn a_send_abandoned_or_stopped_after_its_commit_is_made_and_its_failure_discarded() {
    let mut rig = Rig::started();
    rig.resumed();
    let look = rig.request.look().unwrap();
    rig.resumed();
    rig.script
        .send_returns(Side::Request, Err(RouteError::WouldBlock));
    let sends = rig.script.sends().len();
    rig.request.dispatch(&look).unwrap();
    assert_eq!(rig.script.sends().len(), sends + 1);
    assert_eq!(rig.told.losses(), [Loss::Resumed; 2]);
    // The same with a stop in the gap: the worker ends at its next hold.
    assert!(rig.request.renew().unwrap());
    let look = rig.request.look().unwrap();
    rig.shared.stop(None);
    rig.request.dispatch(&look).unwrap();
    assert_eq!(rig.script.sends().len(), sends + 2);
    assert!(rig.request.look().is_err());
}

#[test]
fn a_failed_request_send_or_socket_waits_on_the_wake_alone_before_the_next_try() {
    // Eight failures in one instant must not stop the source.
    let mut rig = Rig::new();
    rig.script
        .send_returns(Side::Request, Err(RouteError::WouldBlock));
    rig.request.turn().unwrap();
    assert_eq!(rig.script.pauses(Side::Request), [ROUTE_WAIT_HORIZON]);
    rig.script.fail(|faults| faults.sockets.request = true);
    rig.request.turn().unwrap();
    assert_eq!(rig.script.pauses(Side::Request), [ROUTE_WAIT_HORIZON; 2]);
    assert_eq!(rig.script.timeouts(Side::Request), []);
    rig.script.fail(|faults| faults.sockets.request = false);
    rig.recover();
    assert_eq!(rig.script.pauses(Side::Request).len(), 2);
}

#[test]
fn a_failed_barrier_send_waits_on_the_notify_socket_too_and_still_reads_it() {
    let mut rig = Rig::started();
    rig.resumed();
    rig.dumps();
    let waits = rig.script.timeouts(Side::Notify).len();
    rig.script
        .send_returns(Side::Notify, Err(RouteError::WouldBlock));
    rig.script.reply(Side::Notify, Reply::Datagram(route()));
    rig.notify.turn().unwrap();
    assert_eq!(
        rig.script.timeouts(Side::Notify)[waits..],
        [ROUTE_WAIT_HORIZON]
    );
    assert_eq!(rig.script.pauses(Side::Notify), []);
    assert_eq!(
        rig.told.causes().last(),
        Some(&Cause::Changed(Change::Route))
    );
    assert_eq!(rig.script.made(Side::Notify), 1);
    rig.advance(1);
    rig.recover();
}

#[test]
fn barriers_that_cannot_be_sent_are_a_horizon_apart_however_fast_the_dumps_are() {
    let mut rig = Rig::started();
    rig.resumed();
    let start = rig.now();
    let mut failed_at = Vec::new();
    // The request worker answers the restarted snapshot, and asks for its
    // barrier, before each turn of the notify worker.
    for _ in 0..1_000 {
        rig.dumps();
        rig.script
            .send_returns(Side::Notify, Err(RouteError::WouldBlock));
        let (sends, waits) = (rig.sent(Side::Notify), rig.script.timeouts(Side::Notify));
        let ended = rig.notify.turn();
        if rig.sent(Side::Notify) > sends {
            failed_at.push(rig.now().checked_duration_since(start).unwrap());
        } else {
            rig.script.unqueue_send(Side::Notify);
        }
        if ended.is_err() {
            break;
        }
        // Signalled by the request worker or not, no time passes but this.
        let waited = rig.script.timeouts(Side::Notify);
        assert_eq!(waited.len(), waits.len() + 1);
        assert!(!waited[waits.len()].is_zero());
        rig.clock.advance(Duration::from_millis(100)).unwrap();
    }
    let horizons: Vec<Duration> = (0..8).map(|n| ROUTE_WAIT_HORIZON * n).collect();
    assert_eq!(failed_at, horizons);
    assert_eq!(rig.told.stops(), 1);
}

#[test]
fn notifications_are_received_while_a_barrier_is_held_off() {
    let mut rig = Rig::started();
    rig.resumed();
    rig.dumps();
    rig.script
        .send_returns(Side::Notify, Err(RouteError::WouldBlock));
    rig.notify.turn().unwrap();
    let sends = rig.sent(Side::Notify);
    rig.dumps();
    rig.clock.advance(Duration::from_millis(400)).unwrap();
    rig.script.reply(Side::Notify, Reply::Datagram(route()));
    rig.notify.turn().unwrap();
    assert_eq!(rig.sent(Side::Notify), sends);
    assert_eq!(
        rig.told.causes().last(),
        Some(&Cause::Changed(Change::Route))
    );
    // No longer than until the barrier may go out.
    assert_eq!(
        rig.script.timeouts(Side::Notify).last(),
        Some(&Duration::from_millis(600))
    );
    rig.clock.advance(Duration::from_millis(600)).unwrap();
    rig.notify.turn().unwrap();
    assert_eq!(rig.sent(Side::Notify), sends + 1);
    assert!(rig.reader.current().is_ok());
    // A hold that is over shortens no later wait.
    rig.notify.turn().unwrap();
    assert_eq!(
        rig.script.timeouts(Side::Notify).last(),
        Some(&ROUTE_WAIT_HORIZON)
    );
}

#[test]
fn an_awake_clock_regression_ends_the_barrier_hold() {
    let mut rig = Rig::new();
    rig.dumps();
    rig.script
        .send_returns(Side::Notify, Err(RouteError::WouldBlock));
    rig.notify.turn().unwrap();
    rig.dumps();
    rig.clock
        .regress(ClockKind::Awake, ROUTE_WAIT_HORIZON)
        .unwrap();
    rig.notify.turn().unwrap();
    assert_eq!(rig.sent(Side::Notify), 2);
    assert!(rig.reader.current().is_ok());
}

#[test]
fn a_hold_that_ends_between_the_look_and_the_wait_delays_the_barrier_no_further() {
    let mut rig = Rig::started();
    rig.resumed();
    rig.dumps();
    rig.script
        .send_returns(Side::Notify, Err(RouteError::WouldBlock));
    rig.notify.turn().unwrap();
    let sends = rig.sent(Side::Notify);
    // The barrier is wanted again, and its signal is cleared by this turn.
    rig.dumps();
    rig.clock.advance(Duration::from_millis(999)).unwrap();
    rig.notify.clear().unwrap();
    let look = rig.notify.look().unwrap();
    assert!(look.send.is_none());
    rig.clock.advance(Duration::from_millis(1)).unwrap();
    assert_eq!(
        rig.notify.check(look.due),
        Ok(Checked::Wait(Duration::ZERO))
    );
    rig.notify.turn().unwrap();
    assert_eq!(rig.sent(Side::Notify), sends + 1);
}

#[test]
fn a_barrier_late_when_its_socket_fails_is_counted_once() {
    for ready in [BOTH, ERROR, HANGUP] {
        let (mut rig, look) = outstanding(Side::Notify);
        rig.script
            .reply(Side::Notify, Reply::Error(RouteError::Receive(broken())));
        rig.advance(10);
        assert_eq!(
            rig.notify.act(&Ok(Waited::Ready(ready))),
            Ok(Some(ready != BOTH))
        );
        rig.notify.receive(&look, ready != BOTH).unwrap();
        assert_eq!(
            rig.told.losses(),
            [Loss::Resumed, Loss::Failed],
            "{ready:?}"
        );
    }
}

#[test]
fn a_flag_reported_with_a_late_dump_is_resolved_by_one_receive_and_counted_once() {
    // Late before the wait's report is handled, or only at the receive.
    for (ready, late_first) in [(ERROR, true), (HANGUP, true), (ERROR, false)] {
        let (mut rig, look) = outstanding(Side::Request);
        if late_first {
            rig.advance(10);
        }
        let receives = rig.script.receives(Side::Request);
        assert_eq!(rig.request.act(&Ok(Waited::Ready(ready))), Ok(Some(true)));
        // The receive that resolves the flag ends the dump, once.
        assert!(rig.is_live(Side::Request));
        if !late_first {
            rig.advance(10);
        }
        // It was counted, so no wait on the wake alone follows.
        assert_eq!(rig.request.receive(&look, true), Ok(false));
        assert!(!rig.is_live(Side::Request));
        assert_eq!(
            rig.told.losses(),
            [Loss::Resumed, Loss::Failed],
            "{ready:?} {late_first}"
        );
        assert_eq!(rig.script.receives(Side::Request), receives + 1);
        let flagged = rig.shared.hold(Some(Side::Request), |state| {
            Ok(state.monitor.is_flagged(Side::Request))
        });
        assert_eq!(flagged, Ok(false));
        rig.recover();
    }
    // A resume during the wait abandons the dump. The old socket still
    // needs one receive to resolve the flag, then a pause before renewal.
    let (mut rig, look) = outstanding(Side::Request);
    rig.resumed();
    assert_eq!(rig.request.act(&Ok(Waited::Ready(HANGUP))), Ok(Some(true)));
    assert_eq!(rig.request.receive(&look, true), Ok(true));
}

#[test]
fn a_signal_made_before_a_wait_on_the_wake_alone_does_not_shorten_it() {
    let mut rig = Rig::new();
    rig.script
        .send_returns(Side::Request, Err(RouteError::WouldBlock));
    // After the turn's clear, and before the wait.
    let shared = Arc::clone(&rig.shared);
    rig.script.at_send(Side::Request, move || {
        let signal = shared.signals.request.get().unwrap();
        signal.signal(&shared.site).unwrap();
    });
    let signalled = rig.script.clone();
    let seen = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&seen);
    rig.script.at_pause(Side::Request, move || {
        assert!(!signalled.is_signalled(Side::Request));
        counted.fetch_add(1, Ordering::SeqCst);
    });
    rig.request.turn().unwrap();
    assert_eq!(seen.load(Ordering::SeqCst), 1);
}

#[test]
fn a_stop_before_a_wait_on_the_wake_alone_ends_the_worker_without_it() {
    let mut rig = Rig::new();
    let shared = Arc::clone(&rig.shared);
    rig.script.at_send(Side::Request, move || shared.stop(None));
    rig.script
        .send_returns(Side::Request, Err(RouteError::WouldBlock));
    assert_eq!(rig.request.turn(), Err(Stopped));
    let rig = Rig::new();
    let shared = Arc::clone(&rig.shared);
    rig.script
        .at_clear(Side::Request, move || shared.stop(None));
    assert_eq!(rig.request.pause(), Err(Stopped));
    assert_eq!(rig.script.pauses(Side::Request), []);
}

#[test]
fn a_stop_whose_signal_failed_ends_an_interrupted_wait_on_the_wake_alone() {
    let rig = Rig::new();
    let (script, shared) = (rig.script.clone(), Arc::clone(&rig.shared));
    rig.script.at_pause(Side::Request, move || {
        script.fail(|faults| faults.signals.request = true);
        shared.stop(None);
    });
    rig.script
        .pause_returns(Side::Request, Ok(Waited::Interrupted));
    assert_eq!(rig.request.pause(), Err(Stopped));
    assert_eq!(rig.script.pauses(Side::Request), [ROUTE_WAIT_HORIZON]);
}

#[test]
fn an_awake_clock_regression_ends_an_interrupted_pause() {
    let rig = Rig::new();
    let clock = Arc::clone(&rig.clock);
    rig.script.at_pause(Side::Request, move || {
        clock.regress(ClockKind::Awake, ROUTE_WAIT_HORIZON).unwrap();
    });
    rig.script
        .pause_returns(Side::Request, Ok(Waited::Interrupted));
    rig.request.pause().unwrap();
    assert_eq!(rig.script.pauses(Side::Request), [ROUTE_WAIT_HORIZON]);
}

#[test]
fn an_interrupted_wait_on_the_wake_alone_is_made_again_for_the_time_then_left() {
    for clock_fails in [false, true] {
        let rig = Rig::new();
        let clock = Arc::clone(&rig.clock);
        rig.script.at_pause(Side::Request, move || {
            clock.advance(Duration::from_millis(400)).unwrap();
        });
        for _ in 0..3 {
            rig.script
                .pause_returns(Side::Request, Ok(Waited::Interrupted));
        }
        rig.clock.set_failing(ClockKind::Awake, clock_fails);
        rig.request.pause().unwrap();
        let expected = if clock_fails {
            vec![1_000]
        } else {
            vec![1_000, 600, 200]
        };
        let expected: Vec<Duration> = expected.into_iter().map(Duration::from_millis).collect();
        assert_eq!(rig.script.pauses(Side::Request), expected, "{clock_fails}");
    }
}

#[test]
fn a_move_told_by_neither_worker_signals_only_the_side_whose_work_changed() {
    let rig = Rig::started();
    let before = SIDES.map(|side| rig.script.signals(side));
    rig.resumed();
    // A dump is wanted; the notify worker has nothing new to do.
    assert_eq!(rig.script.signals(Side::Notify), before[0]);
    assert_eq!(rig.script.signals(Side::Request), before[1] + 1);
    // Neither has, while the same dump is still to be asked for.
    rig.resumed();
    assert_eq!(rig.script.signals(Side::Notify), before[0]);
    assert_eq!(rig.script.signals(Side::Request), before[1] + 1);
}

#[test]
fn a_failed_send_of_an_attempt_already_ended_is_followed_by_no_wait() {
    let mut rig = Rig::started();
    rig.resumed();
    let shared = Arc::clone(&rig.shared);
    rig.script.at_send(Side::Request, move || {
        shared.hold(None, |state| state.monitor.resumed()).unwrap();
    });
    rig.script
        .send_returns(Side::Request, Err(RouteError::WouldBlock));
    rig.request.turn().unwrap();
    assert_eq!(rig.script.pauses(Side::Request), []);
    assert_eq!(rig.script.made(Side::Request), 2);
}

#[test]
fn faults_of_an_idle_request_socket_are_a_wait_apart_while_the_clock_fails() {
    let mut rig = Rig::started();
    rig.clock.set_failing(ClockKind::Awake, true);
    for round in 1..=10 {
        rig.script.reply(Side::Request, Reply::Error(overflow()));
        rig.request.turn().unwrap();
        assert_eq!(
            rig.script.pauses(Side::Request),
            vec![ROUTE_WAIT_HORIZON; round]
        );
        rig.request.turn().unwrap();
    }
    assert_eq!(rig.told.stops(), 0);
    rig.clock.set_failing(ClockKind::Awake, false);
    rig.recover();
}

/// What a request socket that is to be made again, and cannot be, still
/// reports.
#[derive(Clone, Copy, Debug)]
enum Stale {
    /// Datagrams, an overflow and a bad sender among them.
    Queued,
    Flag(Ready),
    /// Every wait on it fails.
    Broken,
}

#[test]
fn nothing_the_old_request_socket_reports_shortens_the_wait_or_counts_again() {
    for stale in [
        Stale::Queued,
        Stale::Flag(ERROR),
        Stale::Flag(HANGUP),
        Stale::Broken,
    ] {
        // After a failed renewal, and after a failed send.
        for sockets in [true, false] {
            let mut rig = Rig::started();
            rig.resumed();
            rig.script.set_silent(true);
            for _ in 0..RECEIVE_BATCH {
                rig.script.reply(Side::Request, Reply::Datagram(route()));
                rig.script
                    .reply(Side::Request, Reply::Error(RouteError::BadSender));
                rig.script.reply(Side::Request, Reply::Error(overflow()));
            }
            for _ in 0..3 {
                match stale {
                    Stale::Queued => {}
                    Stale::Flag(ready) => rig
                        .script
                        .wait_returns(Side::Request, Ok(Waited::Ready(ready))),
                    Stale::Broken => rig
                        .script
                        .wait_returns(Side::Request, Err(RouteError::Wait(broken()))),
                }
            }
            let failures = if sockets {
                // Abandons the dump: its socket is to be made again.
                rig.request.look().unwrap();
                rig.resumed();
                rig.script.fail(|faults| faults.sockets.request = true);
                3
            } else {
                rig.script
                    .send_returns(Side::Request, Err(RouteError::WouldBlock));
                1
            };
            let losses = rig.told.losses().len();
            let (waits, receives) = (
                rig.script.timeouts(Side::Request).len(),
                rig.script.receives(Side::Request),
            );
            for _ in 0..failures {
                rig.request.turn().unwrap();
            }
            // One failure and one whole horizon a turn, and nothing else.
            let context = format!("{stale:?} {sockets}");
            assert_eq!(rig.told.losses().len(), losses + failures, "{context}");
            assert_eq!(
                rig.script.pauses(Side::Request),
                vec![ROUTE_WAIT_HORIZON; failures],
                "{context}"
            );
            assert_eq!(rig.script.timeouts(Side::Request).len(), waits);
            assert_eq!(rig.script.receives(Side::Request), receives);
        }
    }
}

#[test]
fn a_wait_on_the_wake_alone_that_fails_adds_nothing_to_the_failure_before_it() {
    let mut rig = Rig::started();
    rig.resumed();
    rig.script.fail(|faults| faults.sockets.request = true);
    // The second resume ends a dump, so the socket must be made again.
    rig.request.look().unwrap();
    rig.resumed();
    let failed_wait = || Err(RouteError::Wait(broken()));
    for round in 1..=8 {
        rig.script.pause_returns(Side::Request, failed_wait());
        let ended = rig.request.turn();
        // The eighth failure, not the fourth.
        assert_eq!(ended.is_ok(), round < 8, "{round}");
    }
    assert_eq!(rig.told.stops(), 1);
    // The same after sends that fail.
    let mut rig = Rig::new();
    for round in 1..=8 {
        rig.script
            .send_returns(Side::Request, Err(RouteError::WouldBlock));
        rig.script.pause_returns(Side::Request, failed_wait());
        let ended = rig.request.turn();
        assert_eq!(ended.is_ok(), round < 8, "{round}");
        if round < 8 {
            rig.request.turn().unwrap();
        }
    }
    assert_eq!(rig.told.stops(), 1);
}

#[test]
fn an_interrupted_dump_waits_a_horizon_uncounted_then_is_asked_for_on_a_fresh_socket() {
    let mut rig = Rig::started();
    rig.resumed();
    rig.script.set_silent(true);
    let sent = rig.script.sends().len();
    let made = rig.script.made(Side::Request);
    // More than the failures that stop the source.
    for round in 0..10_u32 {
        // The first dump after the resume is the socket's third request.
        let sequence = if round == 0 { 3 } else { 1 };
        rig.script
            .reply(Side::Request, Reply::Datagram(interrupted(sequence)));
        rig.request.turn().unwrap();
        let rounds = usize::try_from(round).unwrap() + 1;
        assert_eq!(rig.script.sends().len(), sent + rounds);
        assert_eq!(
            rig.script.pauses(Side::Request),
            vec![ROUTE_WAIT_HORIZON; rounds]
        );
        assert_eq!(rig.told.losses().len(), rounds + 1);
        assert_eq!(rig.told.losses().last(), Some(&Loss::Interrupted));
        // The socket, and only then the dump.
        rig.request.turn().unwrap();
        assert_eq!(rig.script.made(Side::Request), made + round + 1);
        assert_eq!(rig.script.sends().len(), sent + rounds);
    }
    rig.script.set_silent(false);
    rig.recover();
}

#[test]
fn an_interrupted_dump_whose_wait_fails_is_counted_and_the_eighth_stops_the_source() {
    let mut rig = Rig::started();
    rig.resumed();
    rig.script.set_silent(true);
    for round in 1..=8 {
        let sequence = if round == 1 { 3 } else { 1 };
        rig.script
            .reply(Side::Request, Reply::Datagram(interrupted(sequence)));
        rig.script
            .pause_returns(Side::Request, Err(RouteError::Wait(broken())));
        let ended = rig.request.turn();
        assert_eq!(ended.is_ok(), round < 8, "{round}");
        if round < 8 {
            rig.request.turn().unwrap();
        }
    }
    assert_eq!(rig.told.stops(), 1);
}

#[test]
fn a_hook_panic_on_a_route_change_halts_the_source_before_unlock() {
    let mut rig = Rig::with(|change| {
        if let Move::To(_, Cause::Changed(Change::Route)) = change {
            panic!("a planted panic");
        }
    });
    rig.recover();
    let look = rig.notify.look().unwrap();
    let result = rig.shared.hold(Some(Side::Notify), |state| {
        assert!(rig.reader.current().is_ok());
        let unwound = catch_unwind(AssertUnwindSafe(|| {
            state.monitor.received(
                Side::Notify,
                look.instance,
                &ironafs_time::Clock::sample(&*rig.clock),
                Received::Datagram(&route()),
            )
        }));
        assert!(unwound.is_err());
        // The driver's unwind guard and poison handling have not run.
        assert_eq!(rig.reader.current(), Err(Unavailable));
        Ok(())
    });
    assert_eq!(result, Err(Stopped));
    assert_eq!(
        rig.told.causes(),
        [Cause::Snapshot, Cause::Changed(Change::Route)]
    );
}

#[test]
fn a_hook_that_panics_in_a_hold_halts_the_source_and_signals_both_workers() {
    let panics = Arc::new(AtomicBool::new(false));
    let armed = Arc::clone(&panics);
    let mut rig = Rig::with(move |_| {
        assert!(!armed.load(Ordering::SeqCst), "a planted panic");
    });
    rig.recover();
    rig.notify.clear().unwrap();
    rig.request.clear().unwrap();
    panics.store(true, Ordering::SeqCst);
    let unwound = catch_unwind(AssertUnwindSafe(|| {
        rig.shared.hold(None, |state| state.monitor.resumed())
    }));
    assert!(unwound.is_err());
    for side in SIDES {
        assert!(rig.script.is_signalled(side), "{side:?}");
    }
    assert!(rig.reader.current().is_err());
    assert_eq!(rig.told.stops(), 0);
}

#[test]
fn a_hook_that_panics_on_the_stop_of_a_failed_signal_leaves_no_worker_unsignalled() {
    for from_clear in [true, false] {
        let mut rig = Rig::with(|change| {
            assert_ne!(change, Move::Stopped, "a planted panic");
        });
        // A resume then changes the work of both workers.
        rig.dumps();
        rig.notify.clear().unwrap();
        let before = rig.script.signals(Side::Notify);
        rig.script.fail(|faults| {
            faults.signals.request = !from_clear;
            faults.clears.request = from_clear;
        });
        let unwound = catch_unwind(AssertUnwindSafe(|| {
            if from_clear {
                rig.request.clear()
            } else {
                // The healthy worker's signal for the resume goes out first.
                rig.shared.hold(None, |state| state.monitor.resumed())
            }
        }));
        assert!(unwound.is_err());
        // One more after the stop was decided.
        assert_eq!(
            rig.script.signals(Side::Notify),
            before + 1 + usize::from(!from_clear)
        );
        assert!(rig.reader.current().is_err());
        assert!(rig.notify.look().is_err());
    }
}

#[test]
fn a_notify_socket_that_cannot_be_made_again_stops_the_source() {
    let mut rig = Rig::started();
    rig.script.reply(Side::Notify, Reply::Error(overflow()));
    rig.notify.turn().unwrap();
    rig.script.fail(|faults| faults.sockets.notify = true);
    assert_eq!(rig.notify.turn(), Err(Stopped));
    assert_eq!(rig.told.stops(), 1);
}

#[test]
fn an_acknowledgement_on_a_replaced_socket_is_not_read_as_the_barrier_s() {
    let mut rig = Rig::new();
    rig.script.set_silent(true);
    let look = rig.notify.look().unwrap();
    rig.script.set_silent(false);
    rig.dumps();
    rig.script.set_silent(true);
    assert!(rig.notify.renew().unwrap());
    rig.notify.turn().unwrap();
    assert!(rig.is_live(Side::Notify));
    // `look` names the socket before: the same sequence arrives there.
    rig.shared
        .hold(Some(Side::Notify), |state| {
            let now = ironafs_time::Clock::sample(&*rig.clock);
            let late = ack(1);
            state.monitor.received(
                Side::Notify,
                look.instance,
                &now,
                ironafs_netgen::Received::Datagram(&late),
            )
        })
        .unwrap();
    assert!(rig.reader.current().is_err());
}

#[test]
fn a_replaced_socket_is_closed_once_the_lock_is_released() {
    // The scripted socket refuses to be closed under the lock.
    let rig = Rig::started();
    for side in SIDES {
        let worker = match side {
            Side::Notify => &rig.notify,
            Side::Request => &rig.request,
        };
        assert_eq!(worker.renew(), Ok(true));
        assert_eq!(rig.script.closed(side), 1);
    }
}

#[test]
fn a_request_to_stop_made_in_a_hold_is_applied_before_the_lock_is_released() {
    let rig = Rig::started();
    let held = rig.shared.hold(Some(Side::Notify), |_| {
        rig.shared.ask_to_stop();
        Ok(())
    });
    assert_eq!(held, Err(Stopped));
    assert_eq!(rig.told.stops(), 1);
    assert!(rig.script.is_signalled(Side::Request));
}

type Slot = Arc<Mutex<Option<Running<super::Scripted>>>>;

/// The test owns the handle's slot. Only the hook told of `cause` uses it.
fn with_handle_at(cause: Cause, act: fn(&Slot)) -> (Rig, Slot) {
    let slot = Slot::default();
    let seen = Arc::downgrade(&slot);
    let rig = Rig::with(move |change| {
        if let Move::To(_, told) = change
            && told == cause
            && let Some(slot) = seen.upgrade()
        {
            act(&slot);
        }
    });
    let running = Running {
        shared: Arc::clone(&rig.shared),
        workers: Pair::default(),
    };
    *slot.lock().unwrap() = Some(running);
    (rig, slot)
}

fn dropping_at(cause: Cause) -> (Rig, Slot) {
    with_handle_at(cause, |slot| {
        let handle = slot.lock().unwrap().take();
        drop(handle);
    })
}

#[test]
fn a_resume_from_a_hook_is_refused_and_the_snapshot_still_publishes() {
    let (mut rig, _slot) = with_handle_at(Cause::Snapshot, |slot| {
        let handle = slot.lock().unwrap();
        assert_eq!(handle.as_ref().unwrap().resumed(), Err(Stopped));
    });
    rig.recover();
    assert_eq!(rig.told.causes(), [Cause::Snapshot]);
}

#[test]
fn a_handle_dropped_by_a_hook_stops_the_source_before_that_move_is_published() {
    let (mut rig, slot) = dropping_at(Cause::Snapshot);
    rig.dumps();
    let signals = rig.script.signals(Side::Request);
    assert_eq!(rig.notify.turn(), Err(Stopped));
    assert!(slot.lock().unwrap().is_none());
    assert!(rig.reader.current().is_err());
    assert_eq!(rig.told.causes(), [Cause::Snapshot]);
    assert_eq!(rig.told.stops(), 1);
    // The worker whose hold stopped the source signals the other.
    assert_eq!(rig.script.signals(Side::Request), signals + 1);
}

#[test]
fn a_handle_dropped_by_a_hook_of_a_resume_only_asks_and_that_hold_applies_it() {
    let (mut rig, slot) = dropping_at(Cause::Lost(Loss::Resumed));
    rig.recover();
    let resumed = rig.shared.hold(None, |state| {
        let resumed = state.monitor.resumed();
        assert!(resumed.is_err());
        resumed
    });
    assert_eq!(resumed, Err(Stopped));
    assert!(slot.lock().unwrap().is_none());
    assert_eq!(rig.told.stops(), 1);
    assert_eq!(rig.request.turn(), Err(Stopped));
    assert_eq!(rig.notify.turn(), Err(Stopped));
}

#[test]
fn an_expiry_whose_hook_drops_the_handle_ends_the_worker_before_its_wait() {
    let (mut rig, _slot) = dropping_at(Cause::Lost(Loss::Failed));
    rig.recover();
    rig.resumed();
    let look = rig.request.look().unwrap();
    rig.request.dispatch(&look).unwrap();
    rig.advance(10);
    let signals = rig.script.signals(Side::Notify);
    assert_eq!(rig.request.check(look.due), Err(Stopped));
    assert_eq!(rig.script.signals(Side::Notify), signals + 1);
}

#[test]
fn a_handle_dropped_under_another_state_s_lock_takes_its_own_and_stops_at_once() {
    let (outer, inner) = (Rig::started(), Rig::started());
    let running = Running {
        shared: Arc::clone(&inner.shared),
        workers: Pair::default(),
    };
    let signals = inner.script.signals(Side::Notify);
    outer
        .shared
        .hold(None, |_| {
            assert!(outer.shared.is_held_here());
            assert!(!inner.shared.is_held_here());
            drop(running);
            // Stopped and signalled by the drop itself, not left to a hold
            // of the other state.
            assert_eq!(inner.told.stops(), 1);
            assert!(inner.reader.current().is_err());
            assert_eq!(inner.script.signals(Side::Notify), signals + 1);
            assert!(outer.shared.is_held_here());
            Ok(())
        })
        .unwrap();
    assert!(!outer.shared.is_held_here());
    assert!(outer.reader.current().is_ok());
}
