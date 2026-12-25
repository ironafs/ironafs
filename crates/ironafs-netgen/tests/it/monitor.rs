// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The monitor's hooks that unwind or ask for a stop
//! (docs/specs/network-generation.md, 5.2, point 4, and 5.3, point 3), on
//! datagrams written here from 5.4's layout in the host's byte order.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use ironafs_netgen::{Cause, Consumer, Consumers, Move, Side, StopRequest, Stopped, Unavailable};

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

/// A hook that does what it was given.
struct Told<F>(F);

impl<F: FnMut(Move) + Send> Consumer for Told<F> {
    fn moved(&mut self, change: Move) {
        (self.0)(change);
    }
}

/// Seven hooks, each made by `hook` from its place in the order.
fn consumers(hook: impl Fn(usize) -> Box<dyn Consumer>) -> Consumers {
    Consumers {
        negative_cache: hook(0),
        grants: hook(1),
        server_trust: hook(2),
        dns_records: hook(3),
        dns_rankings: hook(4),
        dns_late_replies: hook(5),
        dns_flat_list: hook(6),
    }
}

/// A started monitor whose seven hooks count into one `Counts` and do
/// `act` on a change.
fn started(act: &Arc<dyn Fn() + Send + Sync>) -> (Source, Arc<Counts>) {
    let counts = Arc::new(Counts::default());
    let source = Source::started(|_| {
        consumers(|_| {
            Box::new(Hook {
                counts: Arc::clone(&counts),
                act: Arc::clone(act),
            })
        })
    })
    .unwrap();
    assert_eq!(source.reader.current().unwrap().get(), 1);
    (source, counts)
}

/// Nothing is readable, every later call fails, and neither one of them nor
/// the drop calls a hook.
#[track_caller]
fn assert_halted(mut source: Source, counts: &Counts, moves: u64, stops: u64) {
    assert_eq!(source.reader.current(), Err(Unavailable));
    assert!(source.monitor.is_stopped());
    assert!(!source.monitor.stop_asked());
    assert_eq!(source.receive(Side::Notify, &route()), Err(Stopped));
    assert_eq!(source.monitor.settle(), Err(Stopped));
    assert_eq!(source.monitor.resumed(), Err(Stopped));
    for side in [Side::Notify, Side::Request] {
        assert!(!source.monitor.must_renew(side));
        assert!(!source.monitor.is_wanted(side));
        assert!(source.monitor.due(side).is_none());
        assert_eq!(source.monitor.installed(side), Err(Stopped));
    }
    drop(source);
    assert_eq!(counts.moves.load(Ordering::SeqCst), moves);
    assert_eq!(counts.stops.load(Ordering::SeqCst), stops);
}

#[test]
fn a_hook_unwinding_from_a_move_halts_the_source_and_the_drop_tells_no_one() {
    let act: Arc<dyn Fn() + Send + Sync> = Arc::new(|| panic!("a planted panic in a hook"));
    let (mut source, counts) = started(&act);
    let unwound = catch_unwind(AssertUnwindSafe(|| source.receive(Side::Notify, &route())));
    assert!(unwound.is_err());
    assert_halted(source, &counts, 7 + 1, 0);
}

#[test]
fn a_hook_unwinding_from_a_loss_or_a_snapshot_s_move_halts_the_source_too() {
    // The loss's move is the second told, the snapshot's after it the third.
    for (unwinds_at, at_loss) in [(7 + 1, true), (2 * 7 + 1, false)] {
        let counts = Arc::new(Counts::default());
        let mut source = Source::started(|_| {
            consumers(|_| {
                let counts = Arc::clone(&counts);
                Box::new(Told(move |change| {
                    if let Move::To(..) = change {
                        let told = counts.moves.fetch_add(1, Ordering::SeqCst) + 1;
                        assert_ne!(told, unwinds_at, "a planted panic in a hook");
                    } else {
                        counts.stops.fetch_add(1, Ordering::SeqCst);
                    }
                }))
            })
        })
        .unwrap();
        let unwound = catch_unwind(AssertUnwindSafe(|| {
            source.monitor.resumed()?;
            assert!(!at_loss, "the loss's hook returned");
            source.snapshot()
        }));
        assert!(unwound.is_err());
        assert_halted(source, &counts, unwinds_at, 0);
    }
}

#[test]
fn a_hook_unwinding_from_a_stop_halts_the_source_and_the_drop_tells_no_one() {
    let counts = Arc::new(Counts::default());
    let mut source = Source::started(|_| {
        consumers(|_| {
            let counts = Arc::clone(&counts);
            Box::new(Told(move |change| match change {
                Move::To(..) => {
                    counts.moves.fetch_add(1, Ordering::SeqCst);
                }
                Move::Stopped => {
                    // Panic only once, even if the drop calls the hook again.
                    let previous = counts.stops.fetch_add(1, Ordering::SeqCst);
                    assert_ne!(previous, 0, "a planted panic in a hook");
                }
            }))
        })
    })
    .unwrap();
    let unwound = catch_unwind(AssertUnwindSafe(|| source.monitor.stop()));
    assert!(unwound.is_err());
    assert_halted(source, &counts, 7, 1);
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

#[test]
fn a_stop_asked_by_a_hook_told_of_a_snapshot_publishes_nothing_of_it() {
    let request: Arc<Mutex<Option<StopRequest>>> = Arc::default();
    let counts = Arc::new(Counts::default());
    let make = || {
        consumers(|_| {
            let (request, counts) = (Arc::clone(&request), Arc::clone(&counts));
            Box::new(Told(move |change| match change {
                Move::To(_, Cause::Snapshot) => {
                    counts.moves.fetch_add(1, Ordering::SeqCst);
                    if let Some(request) = request
                        .lock()
                        .unwrap_or_else(PoisonError::into_inner)
                        .as_ref()
                    {
                        request.ask();
                    }
                }
                Move::To(..) => {}
                Move::Stopped => {
                    counts.stops.fetch_add(1, Ordering::SeqCst);
                }
            }))
        })
    };
    let mut source = Source::started(|_| make()).unwrap();
    *request.lock().unwrap() = Some(source.monitor.stop_request());
    source.monitor.resumed().unwrap();
    assert_eq!(source.snapshot(), Err(Stopped));
    assert_eq!(counts.moves.load(Ordering::SeqCst), 7 + 7);
    assert_eq!(counts.stops.load(Ordering::SeqCst), 7);
    assert!(source.reader.current().is_err());
    assert!(source.monitor.is_stopped());
}

#[test]
fn the_hooks_are_called_in_the_order_of_their_fields() {
    let places: Arc<Mutex<Vec<usize>>> = Arc::default();
    let mut source = Source::started(|_| {
        consumers(|place| {
            let places = Arc::clone(&places);
            Box::new(Told(move |_| {
                places
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .push(place);
            }))
        })
    })
    .unwrap();
    source.receive(Side::Notify, &route()).unwrap();
    source.monitor.stop();
    let in_order: Vec<usize> = (0..3).flat_map(|_| 0..7).collect();
    assert_eq!(*places.lock().unwrap(), in_order);
}
