// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The monitor's hooks that unwind or ask for a stop
//! (docs/specs/network-generation.md, 5.2, point 4, and 5.3, point 3), on
//! datagrams written here from 5.4's layout in the host's byte order.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use ironafs_netgen::{Cause, Consumer, Consumers, Move, Side, StopRequest, Stopped};

use super::decode_invariants::{Source, message};

/// A route notification: a change.
fn route() -> Vec<u8> {
    message(24, 0, &[0; 4], &[0; 12])
}

/// What the hooks saw: moves to a generation, and stops.
#[derive(Default)]
struct Counts {
    moves: AtomicU64,
    stops: AtomicU64,
}

/// A hook that counts what it is told, and on a change does `act`.
struct Hook {
    counts: Arc<Counts>,
    act: Arc<dyn Fn() + Send + Sync>,
}

impl Consumer for Hook {
    fn moved(&mut self, change: Move) {
        match change {
            Move::To(_, Cause::Changed(_)) => {
                self.counts.moves.fetch_add(1, Ordering::SeqCst);
                (self.act)();
            }
            Move::To(..) => {
                self.counts.moves.fetch_add(1, Ordering::SeqCst);
            }
            Move::Stopped => {
                self.counts.stops.fetch_add(1, Ordering::SeqCst);
            }
        }
    }
}

/// A started monitor whose seven hooks count into one `Counts` and do
/// `act` on a change.
fn started(act: &Arc<dyn Fn() + Send + Sync>) -> (Source, Arc<Counts>) {
    let counts = Arc::new(Counts::default());
    let hook = |_: usize| -> Box<dyn Consumer> {
        Box::new(Hook {
            counts: Arc::clone(&counts),
            act: Arc::clone(act),
        })
    };
    let consumers = Consumers {
        negative_cache: hook(0),
        grants: hook(1),
        server_trust: hook(2),
        dns_records: hook(3),
        dns_rankings: hook(4),
        dns_late_replies: hook(5),
        dns_flat_list: hook(6),
    };
    let source = Source::started(|_| consumers).unwrap();
    assert_eq!(source.reader.current().unwrap().get(), 1);
    (source, counts)
}

#[test]
fn a_hook_unwinding_from_a_move_halts_the_source_and_the_drop_tells_no_one() {
    let act: Arc<dyn Fn() + Send + Sync> = Arc::new(|| panic!("a planted panic in a hook"));
    let (mut source, counts) = started(&act);
    let unwound = catch_unwind(AssertUnwindSafe(|| source.receive(Side::Notify, &route())));
    assert!(unwound.is_err());
    // Nothing stays readable, and neither a later call nor the drop calls
    // a hook again.
    assert!(source.reader.current().is_err());
    drop(source);
    assert_eq!(counts.moves.load(Ordering::SeqCst), 7 + 1);
    assert_eq!(counts.stops.load(Ordering::SeqCst), 0);
}

#[test]
fn a_stop_asked_by_a_hook_happens_after_its_move_is_told_and_before_it_is_published() {
    // A lone change, whose move would be published at the datagram's end,
    // and a change followed by another, which must not be dispatched.
    for changes in [1, 2] {
        let request: Arc<Mutex<Option<StopRequest>>> = Arc::default();
        let shared = Arc::clone(&request);
        let ask = move || {
            if let Some(request) = shared
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .as_ref()
            {
                request.ask();
            }
        };
        let act: Arc<dyn Fn() + Send + Sync> = Arc::new(ask);
        let (mut source, counts) = started(&act);
        *request.lock().unwrap() = Some(source.monitor.stop_request());
        let datagram = route().repeat(changes);
        assert!(
            source.receive(Side::Notify, &datagram).is_err(),
            "{changes}"
        );
        // The first change reached all seven consumers, a second none; the
        // stop was told, and nothing more was published.
        assert_eq!(counts.moves.load(Ordering::SeqCst), 7 + 7);
        assert_eq!(counts.stops.load(Ordering::SeqCst), 7);
        assert!(source.reader.current().is_err());
        assert!(source.monitor.is_stopped());
    }
}

#[test]
fn a_stop_only_asked_for_is_not_a_stop_until_the_lock_hold_s_end_applies_it() {
    let act: Arc<dyn Fn() + Send + Sync> = Arc::new(|| {});
    let (mut source, counts) = started(&act);
    let monitor = &mut source.monitor;
    monitor.stop_request().ask();
    assert!(monitor.stop_asked());
    assert!(!monitor.is_stopped());
    assert!(source.reader.current().is_ok());
    assert_eq!(monitor.settle(), Err(Stopped));
    assert!(!monitor.stop_asked());
    assert!(monitor.is_stopped());
    assert!(source.reader.current().is_err());
    assert_eq!(counts.stops.load(Ordering::SeqCst), 7);
}
