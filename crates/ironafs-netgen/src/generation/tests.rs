// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The counter's contract: unavailable until the first move, strictly
//! increasing by one, every consumer told of every move, and stopped on
//! exhaustion, on request and on drop (docs/specs/network-generation.md,
//! 5.2 and 5.3).

use alloc::string::ToString;

use alloc::boxed::Box;
use alloc::sync::Arc;
use core::sync::atomic::{AtomicBool, Ordering};

use super::{NetworkGeneration, Publisher, StopRequest, Stopped, UNAVAILABLE, Unavailable};
use crate::Consumers;
use crate::consumer::probe::probes;
use crate::consumer::{Cause, Change, Consumer, Loss, Move};

#[test]
fn reader_is_unavailable_before_the_first_move() {
    let (consumers, _) = probes();
    let (_publisher, reader) = Publisher::new(consumers);
    assert_eq!(reader.current(), Err(Unavailable));
}

#[test]
fn advance_publishes_one_then_two() {
    let (consumers, _) = probes();
    let (mut publisher, reader) = Publisher::new(consumers);
    assert_eq!(publisher.advance(Cause::Snapshot), Ok(NetworkGeneration(1)));
    assert_eq!(reader.current(), Ok(NetworkGeneration(1)));
    assert_eq!(
        publisher.advance(Cause::Changed(Change::Route)),
        Ok(NetworkGeneration(2))
    );
    assert_eq!(reader.current(), Ok(NetworkGeneration(2)));
}

#[test]
fn advance_tells_every_consumer_the_new_generation() {
    let (consumers, seen) = probes();
    let (mut publisher, _reader) = Publisher::new(consumers);
    publisher.advance(Cause::Changed(Change::Route)).unwrap();
    publisher.advance(Cause::Lost(Loss::Overflow)).unwrap();
    for each in &seen {
        assert_eq!(each.moves(), 2);
        assert_eq!(each.last(), 2);
        assert_eq!(each.losses(), 1);
    }
}

#[test]
fn every_hook_reads_the_old_generation_during_its_call() {
    let (consumers, seen) = probes();
    let (mut publisher, _reader) = Publisher::new(consumers);
    // Nothing is readable during the first move, then exactly the
    // generation before the one told.
    for old in [0, 1, 2] {
        publisher.advance(Cause::Changed(Change::Route)).unwrap();
        for each in &seen {
            assert_eq!(each.moves(), old + 1);
            assert_eq!(each.last_read(), old);
        }
    }
}

#[test]
fn advance_at_the_last_value_stops_instead_of_publishing_the_marker() {
    let (consumers, seen) = probes();
    let (mut publisher, reader) = Publisher::new(consumers);
    publisher.value = UNAVAILABLE - 2;
    assert_eq!(
        publisher.advance(Cause::Changed(Change::Route)),
        Ok(NetworkGeneration(UNAVAILABLE - 1))
    );
    assert_eq!(
        publisher.advance(Cause::Changed(Change::Route)),
        Err(Stopped)
    );
    assert_eq!(reader.current(), Err(Unavailable));
    assert_eq!(
        publisher.advance(Cause::Changed(Change::Route)),
        Err(Stopped)
    );
    for each in &seen {
        assert_eq!(each.moves(), 1);
        assert_eq!(each.stops(), 1);
    }
}

#[test]
fn stop_tells_every_consumer_once_and_reads_fail() {
    let (consumers, seen) = probes();
    let (mut publisher, reader) = Publisher::new(consumers);
    publisher.advance(Cause::Snapshot).unwrap();
    publisher.stop();
    publisher.stop();
    assert_eq!(reader.current(), Err(Unavailable));
    assert_eq!(
        publisher.advance(Cause::Changed(Change::Route)),
        Err(Stopped)
    );
    for each in &seen {
        assert_eq!(each.stops(), 1);
        assert_eq!(each.readable(), 0);
    }
}

#[test]
fn dropping_the_publisher_stops_the_source() {
    let (consumers, seen) = probes();
    let (mut publisher, reader) = Publisher::new(consumers);
    publisher.advance(Cause::Snapshot).unwrap();
    drop(publisher);
    assert_eq!(reader.current(), Err(Unavailable));
    for each in &seen {
        assert_eq!(each.stops(), 1);
    }
}

#[test]
fn unavailable_says_so_in_lowercase() {
    assert_eq!(
        Unavailable.to_string(),
        "the network generation is unavailable"
    );
}

#[test]
fn stopped_says_so_in_lowercase_and_is_an_error() {
    let error: &dyn core::error::Error = &Stopped;
    assert_eq!(
        error.to_string(),
        "the network generation's source has stopped"
    );
}

#[test]
fn a_withheld_publisher_tells_every_move_but_publishes_none_until_released() {
    let (consumers, seen) = probes();
    let (mut publisher, reader) = Publisher::new(consumers);
    publisher.advance(Cause::Snapshot).unwrap();
    publisher.withhold();
    assert_eq!(reader.current(), Err(Unavailable));
    publisher.advance(Cause::Lost(Loss::Overflow)).unwrap();
    publisher.advance(Cause::Changed(Change::Route)).unwrap();
    assert_eq!(reader.current(), Err(Unavailable));
    assert_eq!(publisher.release(Cause::Snapshot), Ok(NetworkGeneration(4)));
    assert_eq!(reader.current(), Ok(NetworkGeneration(4)));
    for each in &seen {
        assert_eq!((each.moves(), each.late()), (4, 0));
    }
}

#[test]
fn halt_makes_reads_fail_and_tells_no_consumer() {
    let (consumers, seen) = probes();
    let (mut publisher, reader) = Publisher::new(consumers);
    publisher.advance(Cause::Snapshot).unwrap();
    publisher.halt();
    assert_eq!(reader.current(), Err(Unavailable));
    assert_eq!(
        publisher.advance(Cause::Changed(Change::Route)),
        Err(Stopped)
    );
    drop(publisher);
    for each in &seen {
        assert_eq!((each.moves(), each.stops()), (1, 0));
    }
}

#[test]
fn a_stop_already_asked_for_prevents_even_the_first_hook_of_a_move() {
    let (make, seen) = probes();
    let (mut publisher, reader) = Publisher::new(make);
    publisher.stop_request().ask();
    assert_eq!(publisher.advance(Cause::Snapshot), Err(Stopped));
    assert_eq!(reader.current(), Err(Unavailable));
    for each in &seen {
        assert_eq!((each.moves(), each.stops()), (0, 1));
    }
}

/// Asks for a stop when told of a move.
struct Asker(Arc<AtomicBool>);

impl Consumer for Asker {
    fn moved(&mut self, change: Move) {
        if matches!(change, Move::To(..)) {
            self.0.store(true, Ordering::SeqCst);
        }
    }
}

#[test]
fn a_move_during_which_a_stop_is_asked_is_never_stored() {
    let (make, seen) = probes();
    let asked = Arc::new(AtomicBool::new(false));
    // The last hook asks, so every other one is told before it.
    let hook = Asker(Arc::clone(&asked));
    let (mut publisher, reader) = Publisher::new(|reader| Consumers {
        dns_flat_list: Box::new(hook),
        ..make(reader)
    });
    assert_eq!(publisher.advance(Cause::Snapshot), Ok(NetworkGeneration(1)));
    publisher.stop_request = StopRequest { asked };
    publisher.stop_request.asked.store(false, Ordering::SeqCst);
    assert_eq!(
        publisher.advance(Cause::Changed(Change::Route)),
        Err(Stopped)
    );
    assert_eq!(publisher.stored, [1]);
    assert_eq!(reader.current(), Err(Unavailable));
    assert_eq!((seen[0].moves(), seen[0].stops()), (2, 1));
}
