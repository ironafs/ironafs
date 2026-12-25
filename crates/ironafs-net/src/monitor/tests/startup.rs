// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The workers' threads: their start, the starts that fail, and their end.
//! A thread that does not end fails its test after a bounded wait, or
//! leaves it in a join, which the runner ends.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, sync_channel};
use std::sync::{Arc, Mutex, OnceLock};

use ironafs_netgen::{Cause, Move, Reader, Side, Stopped};
use ironafs_test_support::SeededClock;

use super::script::{Reply, Scripted, ThreadFault, route};
use super::{Told, claim, made};
use crate::monitor::MonitorError;
use crate::monitor::site::WakeOwner;
use crate::monitor::startup::{Decision, Running, Startup, enter};
use crate::monitor::state::{Claim, Shared};

/// The parts of a monitor about to start.
struct Start {
    script: Scripted,
    told: Told,
    reader: Reader,
    shared: Arc<Shared<Scripted>>,
    flag: &'static AtomicBool,
}

impl Start {
    /// With a last hook that does `act`. Waits block, so no worker spins.
    fn with(act: impl FnMut(Move) + Send + 'static) -> Self {
        let script = Scripted::default();
        script.set_blocking();
        let told = Told::default();
        let flag = Box::leak(Box::new(AtomicBool::new(false)));
        let clock = Arc::new(SeededClock::from_seed(3));
        let claim = Claim::take(flag).unwrap();
        let (reader, shared) = made(&script, &clock, claim, &told, act).unwrap();
        Self {
            script,
            told,
            reader,
            shared,
            flag,
        }
    }

    fn new() -> Self {
        Self::with(|_| {})
    }

    /// Runs it, and waits until the first snapshot is told and published.
    fn running() -> (Self, Running<Scripted>) {
        let (tell, told) = channel();
        let start = Self::with(move |change| {
            let _ = tell.send(change);
        });
        let running = Startup::begin(&start.shared).unwrap().start();
        assert!(matches!(told.recv(), Ok(Move::To(_, Cause::Snapshot))));
        // The hook runs before the publication; the lock is free after it.
        start.shared.hold(None, |_| Ok(())).unwrap();
        assert!(start.reader.current().is_ok());
        (start, running)
    }

    /// Nothing was sent or waited for, the source stopped once, and once
    /// the state is dropped another monitor may run.
    #[track_caller]
    fn never_ran(self) {
        assert_eq!(self.script.sends(), []);
        for side in [Side::Notify, Side::Request] {
            assert_eq!(self.script.timeouts(side), []);
        }
        assert_eq!(self.told.stops(), 1);
        assert!(self.reader.current().is_err());
        assert!(matches!(
            Claim::take(self.flag),
            Err(MonitorError::AlreadyRunning)
        ));
        // No worker holds the state any more.
        assert!(Arc::into_inner(self.shared).is_some());
        assert!(Claim::take(self.flag).is_ok());
    }
}

#[test]
fn the_workers_publish_a_snapshot_follow_a_change_and_end_when_the_handle_drops() {
    let (start, running) = Start::running();
    start.script.reply(Side::Notify, Reply::Datagram(route()));
    while start.told.causes().len() < 2 {
        std::thread::yield_now();
    }
    // Idle: both workers wait. The drop's signals end those waits.
    drop(running);
    assert_eq!(start.script.threads_ended(), 2);
    assert_eq!(start.told.stops(), 1);
    assert!(start.reader.current().is_err());
}

#[test]
fn a_handle_dropped_before_the_first_snapshot_ends_both_workers() {
    let start = Start::new();
    start.script.set_silent(true);
    let running = Startup::begin(&start.shared).unwrap().start();
    drop(running);
    assert_eq!(start.script.threads_ended(), 2);
    assert_eq!(start.told.causes(), []);
    assert_eq!(start.told.stops(), 1);
}

#[test]
fn a_source_stopped_before_the_first_snapshot_ends_both_workers_and_no_hook_takes_the_handle() {
    let slot: Arc<Mutex<Option<Running<Scripted>>>> = Arc::default();
    let seen = Arc::downgrade(&slot);
    let start = Start::with(move |change| {
        if let (Move::To(..), Some(slot)) = (change, seen.upgrade()) {
            drop(slot.lock().unwrap().take());
        }
    });
    start.script.set_silent(true);
    let running = Startup::begin(&start.shared).unwrap().start();
    *slot.lock().unwrap() = Some(running);
    start.shared.stop(None);
    assert_eq!(start.script.threads_ended(), 2);
    assert_eq!(start.told.causes(), []);
    assert_eq!(start.told.stops(), 1);
    assert!(slot.lock().unwrap().is_some());
}

#[test]
fn a_drop_whose_signals_both_fail_still_returns_once_the_waits_time_out() {
    let (start, running) = Start::running();
    start.script.fail(|faults| {
        faults.signals.notify = true;
        faults.signals.request = true;
    });
    drop(running);
    assert_eq!(start.script.threads_ended(), 2);
    assert_eq!(start.told.stops(), 1);
}

#[test]
fn a_hook_that_drops_the_handle_joins_nothing_and_both_workers_end() {
    let slot: Arc<Mutex<Option<Running<Scripted>>>> = Arc::default();
    let seen = Arc::downgrade(&slot);
    let start = Start::with(move |change| {
        if let (Move::To(..), Some(slot)) = (change, seen.upgrade()) {
            // The test may still be putting it there.
            loop {
                let handle = slot.lock().unwrap().take();
                if handle.is_some() {
                    break;
                }
                std::thread::yield_now();
            }
        }
    });
    let running = Startup::begin(&start.shared).unwrap().start();
    *slot.lock().unwrap() = Some(running);
    assert_eq!(start.script.threads_ended(), 2);
    assert!(slot.lock().unwrap().is_none());
    assert_eq!(start.told.causes(), [Cause::Snapshot]);
    assert_eq!(start.told.stops(), 1);
    assert!(start.reader.current().is_err());
}

#[test]
fn a_hook_that_panics_on_the_drop_s_stop_leaves_no_thread_behind_the_drop() {
    let start = Start::with(|change| {
        assert_ne!(change, Move::Stopped, "a planted panic");
    });
    let running = Startup::begin(&start.shared).unwrap().start();
    while start.reader.current().is_err() {
        std::thread::yield_now();
    }
    // Each worker takes its time to its next hold, where it finds the stop.
    for side in [Side::Notify, Side::Request] {
        start.script.at_clear(side, || {
            for _ in 0..10_000 {
                std::thread::yield_now();
            }
        });
    }
    let dropped = catch_unwind(AssertUnwindSafe(|| drop(running)));
    assert!(dropped.is_err());
    // Both threads were joined before the unwind left the drop: nothing
    // else holds the state, and another monitor may run once it is gone.
    assert!(Arc::into_inner(start.shared).is_some());
    assert!(Claim::take(start.flag).is_ok());
    assert_eq!(start.script.threads_ended(), 2);
}

#[test]
fn a_hook_that_panics_on_a_worker_halts_the_source_and_both_workers_end() {
    let start = Start::with(|change| {
        assert!(!matches!(change, Move::To(..)), "a planted panic");
    });
    let running = Startup::begin(&start.shared).unwrap().start();
    assert_eq!(start.script.threads_ended(), 2);
    assert!(start.reader.current().is_err());
    assert!(running.resumed().is_err());
    // No hook is called again, not even for the stop.
    assert_eq!(start.told.stops(), 0);
}

#[test]
fn a_hook_that_panics_in_a_resume_halts_the_source_and_wakes_both_workers() {
    let panics = Arc::new(AtomicBool::new(false));
    let armed = Arc::clone(&panics);
    let start = Start::with(move |_| {
        assert!(!armed.load(Ordering::SeqCst), "a planted panic");
    });
    let running = Startup::begin(&start.shared).unwrap().start();
    while start.reader.current().is_err() {
        std::thread::yield_now();
    }
    panics.store(true, Ordering::SeqCst);
    assert!(catch_unwind(AssertUnwindSafe(|| running.resumed())).is_err());
    assert_eq!(start.script.threads_ended(), 2);
    assert!(start.reader.current().is_err());
    assert_eq!(start.told.stops(), 0);
}

#[test]
fn a_worker_that_unwinds_outside_the_lock_halts_the_source_and_wakes_the_other() {
    let (start, _running) = Start::running();
    start.script.at_receive(Side::Notify, || {
        panic!("a planted panic");
    });
    start.script.reply(Side::Notify, Reply::Datagram(route()));
    assert_eq!(start.script.threads_ended(), 2);
    assert!(start.reader.current().is_err());
}

#[test]
fn a_thread_that_does_not_start_aborts_the_one_that_did() {
    for (side, started) in [(Side::Notify, 0), (Side::Request, 1)] {
        let start = Start::new();
        start
            .script
            .fail(|faults| *faults.threads.of_mut(side) = Some(ThreadFault::Refused));
        assert!(matches!(
            Startup::begin(&start.shared),
            Err(MonitorError::Thread(_))
        ));
        assert_eq!(start.script.threads_ended(), started);
        start.never_ran();
    }
}

#[test]
fn a_wake_that_cannot_be_made_aborts_both_workers() {
    for side in [Side::Notify, Side::Request] {
        let start = Start::new();
        start
            .script
            .fail(|faults| *faults.wakes.of_mut(side) = true);
        assert!(matches!(
            Startup::begin(&start.shared),
            Err(MonitorError::Socket(_))
        ));
        assert_eq!(start.script.threads_ended(), 2);
        start.never_ran();
    }
}

#[test]
fn a_worker_that_ends_before_its_handoff_aborts_the_other() {
    for side in [Side::Notify, Side::Request] {
        let start = Start::new();
        start
            .script
            .fail(|faults| *faults.threads.of_mut(side) = Some(ThreadFault::EndsAtOnce));
        assert!(matches!(
            Startup::begin(&start.shared),
            Err(MonitorError::Thread(_))
        ));
        assert_eq!(start.script.threads_ended(), 2);
        start.never_ran();
    }
}

#[test]
fn an_unwind_before_the_start_decision_aborts_and_joins_what_started() {
    // While the second thread starts: one worker, its handoff unread.
    let start = Start::new();
    start
        .script
        .fail(|faults| faults.threads.request = Some(ThreadFault::Unwinds));
    let begun = catch_unwind(AssertUnwindSafe(|| Startup::begin(&start.shared).is_ok()));
    assert!(begun.is_err());
    assert_eq!(start.script.threads_ended(), 1);
    start.never_ran();
    // After both handoffs, immediately before "start".
    let start = Start::new();
    let begun = catch_unwind(AssertUnwindSafe(|| {
        let _startup = Startup::begin(&start.shared).unwrap();
        panic!("a planted unwind");
    }));
    assert!(begun.is_err());
    assert_eq!(start.script.threads_ended(), 2);
    start.never_ran();
}

#[test]
fn an_unwind_before_any_worker_started_halts_the_source_and_tells_no_hook() {
    let start = Start::new();
    start
        .script
        .fail(|faults| faults.threads.notify = Some(ThreadFault::Unwinds));
    let begun = catch_unwind(AssertUnwindSafe(|| Startup::begin(&start.shared).is_ok()));
    assert!(begun.is_err());
    assert_eq!(start.script.threads_ended(), 0);
    // No worker's exit stopped it: the startup's own end did.
    assert_eq!(start.shared.hold(None, |_| Ok(())), Err(Stopped));
    assert!(start.reader.current().is_err());
    assert!(Arc::into_inner(start.shared).is_some());
    assert_eq!(start.told.stops(), 0);
    assert!(Claim::take(start.flag).is_ok());
}

#[test]
fn a_handoff_never_waits_whether_or_not_its_receiver_is_still_held() {
    // On this thread: a send that waited would leave the test waiting.
    for held in [true, false] {
        let start = Start::new();
        let (handoff, arrival) = sync_channel(1);
        let decision = OnceLock::new();
        let arrival = held.then_some(arrival);
        if held {
            // The worker reads the decision, which is to abort.
            decision.set(Decision::Abort).unwrap();
        }
        // Refused, it ends without one.
        enter(Side::Notify, Arc::clone(&start.shared), &handoff, &decision);
        assert_eq!(
            arrival.is_some_and(|arrival| matches!(arrival.try_recv(), Ok(Ok(_)))),
            held
        );
        start.never_ran();
    }
}

#[test]
fn a_socket_that_cannot_be_made_starts_nothing_and_tells_the_stop() {
    for side in [Side::Notify, Side::Request] {
        let script = Scripted::default();
        script.fail(|faults| *faults.sockets.of_mut(side) = true);
        let told = Told::default();
        let clock = Arc::new(SeededClock::from_seed(3));
        let refused = made(&script, &clock, claim(), &told, |_| {});
        assert!(matches!(refused, Err(MonitorError::Socket(_))));
        assert_eq!(told.stops(), 1);
        assert_eq!(script.threads_ended(), 0);
    }
}

#[test]
fn a_wake_s_owner_side_does_not_leave_its_thread() {
    /// Resolves for a type only if it is not `Send`: a `Send` type has two
    /// candidates, and the call below does not compile.
    trait NotSend<Ambiguous> {
        fn holds() {}
    }
    struct IfSend;
    impl<T> NotSend<()> for T {}
    impl<T: Send> NotSend<IfSend> for T {}
    <WakeOwner<()> as NotSend<_>>::holds();
}
