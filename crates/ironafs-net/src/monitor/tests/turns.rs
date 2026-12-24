// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The workers' turns, one step or one turn at a time.

use std::io;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use ironafs_netgen::{Cause, DUMP_DEADLINE, Loss, Move, Side, Stopped};
use ironafs_os::{Ready, RouteError, Sent, Waited};
use ironafs_time::ClockKind;

use super::Rig;
use super::script::{Reply, SentRequest, ack, refusal, route};
use crate::monitor::startup::Running;
use crate::monitor::state::Pair;
use crate::monitor::worker::{Checked, RECEIVE_BATCH, ROUTE_WAIT_HORIZON};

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
    RouteError::Overflow(io::Error::other("scripted"))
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
    let rig = Rig::started();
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
    // The send queues the acknowledgement.
    let due = rig.notify.dispatch(&look).unwrap();
    assert!(due.is_some());
    rig.advance(10);
    let receives = rig.script.receives(Side::Notify);
    assert_eq!(rig.notify.act(&Ok(Waited::Ready(BOTH))), Ok(true));
    assert!(!rig.is_live(Side::Notify));
    assert_eq!(rig.script.receives(Side::Notify), receives);
    rig.notify.receive(&look).unwrap();
    assert!(rig.reader.current().is_err());
    // A late dump's socket is not read at all: it is made again.
    let mut rig = Rig::new();
    rig.request.clear().unwrap();
    let look = rig.request.look().unwrap();
    rig.request.dispatch(&look).unwrap();
    rig.advance(10);
    assert_eq!(rig.request.act(&Ok(Waited::Ready(BOTH))), Ok(false));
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
    while rig.request.turn().is_ok() {}
    // One second a wait.
    let deadline = usize::try_from(DUMP_DEADLINE.as_secs()).unwrap();
    assert_eq!(waits.load(Ordering::SeqCst), 8 * deadline);
    let sockets: Vec<u32> = rig.script.sends().iter().map(|sent| sent.socket).collect();
    assert_eq!(sockets, [1, 2, 3, 4, 5, 6, 7, 8]);
    assert_eq!(rig.told.stops(), 1);
}

#[test]
fn the_eighth_expiry_ends_the_worker_before_its_wait_and_signals_the_other() {
    let rig = Rig::new();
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
    let mut rig = Rig::started();
    rig.resumed();
    let look = rig.request.look().unwrap();
    rig.request.dispatch(&look).unwrap();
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
fn an_unexplained_error_or_hangup_drops_the_datagram_and_renews_the_socket() {
    for side in SIDES {
        for ready in [ERROR, HANGUP] {
            for reply in [
                None,
                Some(Reply::Datagram(route())),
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
    assert_eq!(rig.request.act(&Ok(Waited::Ready(HANGUP))), Ok(true));
    // The barrier goes out and its acknowledgement is read meanwhile.
    rig.notify.turn().unwrap();
    assert_eq!(rig.script.receives(Side::Notify), 2);
    assert!(rig.reader.current().is_err());
    rig.request.receive(&look).unwrap();
    assert!(!rig.is_live(Side::Notify));
    rig.recover();
    assert_eq!(rig.told.causes(), [Cause::Snapshot]);
}

#[test]
fn each_receive_failure_is_told_as_its_own_loss() {
    for (error, loss) in [
        (overflow(), Some(Loss::Overflow)),
        (RouteError::Truncated, Some(Loss::Truncated)),
        (RouteError::Empty, Some(Loss::Failed)),
        (
            RouteError::Receive(io::Error::other("scripted")),
            Some(Loss::Failed),
        ),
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
                RouteError::Wait(io::Error::other("scripted"))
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
    let rig = Rig::started();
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
fn a_failed_send_or_socket_waits_before_the_next_try() {
    // Eight failures in one instant must not stop the source.
    let mut rig = Rig::new();
    rig.script
        .send_returns(Side::Request, Err(RouteError::WouldBlock));
    rig.request.turn().unwrap();
    assert_eq!(rig.script.timeouts(Side::Request), [ROUTE_WAIT_HORIZON]);
    rig.script.fail(|faults| faults.sockets.request = true);
    rig.request.turn().unwrap();
    assert_eq!(rig.script.timeouts(Side::Request), [ROUTE_WAIT_HORIZON; 2]);
    rig.script.fail(|faults| faults.sockets.request = false);
    rig.recover();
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

/// A rig whose last hook, told of `cause`, drops the handle put in the
/// returned slot: the slot is the test's, and the hook only looks into it.
fn dropping_at(cause: Cause) -> (Rig, Arc<Mutex<Option<Running<super::Scripted>>>>) {
    let slot: Arc<Mutex<Option<Running<_>>>> = Arc::default();
    let seen = Arc::downgrade(&slot);
    let rig = Rig::with(move |change| {
        if let Move::To(_, told) = change
            && told == cause
            && let Some(slot) = seen.upgrade()
        {
            let handle = slot.lock().unwrap().take();
            drop(handle);
        }
    });
    let running = Running {
        shared: Arc::clone(&rig.shared),
        workers: Pair::default(),
    };
    *slot.lock().unwrap() = Some(running);
    (rig, slot)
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
    // Off the site's calls: only the marks are compared here.
    outer
        .shared
        .hold(None, |_| {
            assert!(outer.shared.is_held_here());
            assert!(!inner.shared.is_held_here());
            Ok(())
        })
        .unwrap();
    assert!(!outer.shared.is_held_here());
    drop(running);
    assert_eq!(inner.told.stops(), 1);
    assert!(inner.reader.current().is_err());
    assert!(outer.reader.current().is_ok());
}
