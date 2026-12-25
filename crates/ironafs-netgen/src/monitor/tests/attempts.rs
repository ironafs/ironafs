// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The monitor's attempts, their one end each, and the faults of either
//! socket (docs/specs/network-generation.md, 5.8, points 6 to 8), on
//! samples and receives the test chooses.

use alloc::format;
use alloc::vec::Vec;
use core::time::Duration;

use ironafs_time::{ClockError, ClockKind};

use super::{
    Drive, INTERRUPTED, Monitor, START, ack, current, done, dump_to_barrier, fresh, now, refusal,
    renew, sample, started, up_link, v4_address,
};
use crate::attempt::{BARRIER_DEADLINE, DUMP_DEADLINE, Dispatch, Kind, Sample, Side};
use crate::consumer::probe::{change_code, loss_code, probes};
use crate::generation::Stopped;
use crate::monitor::{Received, SNAPSHOT_ATTEMPTS};
use crate::netlink::{Dump, build};
use crate::{Change, Loss, Unavailable};

fn dump_deadline() -> u64 {
    START + u64::try_from(DUMP_DEADLINE.as_millis()).unwrap()
}

fn barrier_deadline() -> u64 {
    START + u64::try_from(BARRIER_DEADLINE.as_millis()).unwrap()
}

fn failed() -> Sample {
    Err(ClockError::new(ClockKind::Awake))
}

/// `side`'s socket receives `received` at `sample`.
fn receive_at(
    monitor: &mut Monitor,
    side: Side,
    sample: &Sample,
    received: Received<'_>,
) -> Result<(), Stopped> {
    let instance = monitor.socket(side).instance.unwrap();
    monitor.received(side, instance, sample, received)
}

/// Makes `side`'s socket again if it must be, and commits what it wants.
fn commit(monitor: &mut Monitor, side: Side) -> Option<Dispatch> {
    if monitor.must_renew(side) {
        monitor.installed(side).unwrap();
    }
    monitor.commit(side, &now()).unwrap()
}

/// A started source recovering from a resume, on a request socket whose
/// next sequence is 1.
macro_rules! recovering {
    () => {{
        let (mut monitor, reader, seen) = started();
        monitor.resumed().unwrap();
        monitor.installed(Side::Request).unwrap();
        (monitor, reader, seen)
    }};
}

#[test]
fn a_dump_never_answered_ends_at_its_deadline_and_the_eighth_in_a_row_stops_the_source() {
    let (make, seen) = probes();
    let (mut monitor, reader) = fresh(make);
    let before = sample(dump_deadline() - 1, 0);
    let deadline = sample(dump_deadline(), 0);
    let after = sample(dump_deadline() + 1, 0);
    for round in 1..=SNAPSHOT_ATTEMPTS {
        commit(&mut monitor, Side::Request).unwrap();
        let due = monitor.due(Side::Request).unwrap();
        assert_eq!(due.remaining(&now()), Duration::from_secs(10));
        assert_eq!(due.remaining(&before), Duration::from_millis(1));
        assert_eq!(due.remaining(&deadline), Duration::ZERO);
        assert_eq!(due.remaining(&after), Duration::ZERO);
        monitor.expire(Side::Request, &Ok(before)).unwrap();
        assert_eq!(monitor.failures, round - 1);
        assert!(!monitor.must_renew(Side::Request));
        let late = Ok(deadline);
        let ended = monitor.expire(Side::Request, &late);
        if round < SNAPSHOT_ATTEMPTS {
            assert_eq!(ended, Ok(()));
            // Counted once however often it is looked at.
            monitor.expire(Side::Request, &late).unwrap();
            assert_eq!(monitor.failures, round);
            assert!(monitor.must_renew(Side::Request));
        } else {
            assert_eq!(ended, Err(Stopped));
        }
    }
    assert!(monitor.is_stopped());
    assert_eq!(reader.current(), Err(Unavailable));
    assert_eq!(seen[0].stops(), 1);
}

#[test]
fn a_late_acknowledgement_never_publishes_whether_the_expiry_or_it_comes_first() {
    for expiry_first in [true, false] {
        let (mut monitor, reader, seen) = recovering!();
        let barrier = dump_to_barrier(&mut monitor);
        let late = Ok(sample(barrier_deadline(), 0));
        if expiry_first {
            monitor.expire(Side::Notify, &late).unwrap();
        }
        receive_at(
            &mut monitor,
            Side::Notify,
            &late,
            Received::Datagram(&ack(barrier)),
        )
        .unwrap();
        assert_eq!(reader.current(), Err(Unavailable), "{expiry_first}");
        assert_eq!(seen[0].snapshots(), 1);
        assert_eq!(monitor.failures, 1);
        // The notify socket stays: the late sequence matches nothing on it.
        assert!(!monitor.must_renew(Side::Notify));
    }
}

#[test]
fn an_acknowledgement_just_before_the_deadline_publishes() {
    let (mut monitor, reader, _) = recovering!();
    let barrier = dump_to_barrier(&mut monitor);
    let due = monitor.due(Side::Notify).unwrap();
    assert_eq!(due.remaining(&now()), Duration::from_secs(10));
    receive_at(
        &mut monitor,
        Side::Notify,
        &Ok(sample(barrier_deadline() - 1, 0)),
        Received::Datagram(&ack(barrier)),
    )
    .unwrap();
    assert_eq!(current(&reader), 3);
}

#[test]
fn a_send_failure_and_an_expiry_of_one_attempt_count_once_and_spare_the_next() {
    for send_first in [true, false] {
        let (mut monitor, _reader, _) = recovering!();
        let first = commit(&mut monitor, Side::Request).unwrap();
        let late = Ok(sample(dump_deadline(), 0));
        if send_first {
            assert_eq!(monitor.send_failed(first.id()), Ok(true));
            monitor.expire(Side::Request, &late).unwrap();
        } else {
            monitor.expire(Side::Request, &late).unwrap();
            assert_eq!(monitor.send_failed(first.id()), Ok(false));
        }
        assert_eq!(monitor.failures, 1, "{send_first}");
        let second = commit(&mut monitor, Side::Request).unwrap();
        assert_ne!(second.id(), first.id());
        // The same sequence, on another instance: only the id tells them
        // apart.
        assert_eq!(second.bytes(), first.bytes());
        assert_ne!(second.instance(), first.instance());
        assert_eq!(monitor.send_failed(first.id()), Ok(false));
        assert_eq!(monitor.failures, 1);
        assert_eq!(monitor.live_attempt(second.id()).unwrap().id, second.id());
    }
}

#[test]
fn a_clock_failure_since_the_registration_ends_the_attempt_even_at_a_good_sample() {
    let mut awake = now();
    awake.doubt.awake = 1;
    let mut boot = now();
    boot.doubt.boot = 1;
    for (reading, failures) in [
        (Ok(awake), 1),
        (Ok(boot), 0),
        (Ok(sample(START, 1)), 1),
        (failed(), 1),
    ] {
        let (mut monitor, _reader, _) = recovering!();
        commit(&mut monitor, Side::Request).unwrap();
        monitor.expire(Side::Request, &reading).unwrap();
        monitor.expire(Side::Request, &reading).unwrap();
        assert_eq!(monitor.failures, failures, "{reading:?}");
        assert_eq!(monitor.request.attempt.is_none(), failures == 1);
    }
    // An attempt registered after the failure latches the moved count.
    let (mut monitor, _reader, _) = recovering!();
    commit(&mut monitor, Side::Request).unwrap();
    monitor.expire(Side::Request, &Ok(awake)).unwrap();
    monitor.installed(Side::Request).unwrap();
    monitor.commit(Side::Request, &awake).unwrap().unwrap();
    monitor.expire(Side::Request, &Ok(awake)).unwrap();
    assert_eq!(monitor.failures, 1);
    assert!(monitor.request.attempt.is_some());
}

#[test]
fn a_deadline_past_the_clock_s_last_value_registers_nothing() {
    let (mut monitor, _reader, _) = recovering!();
    monitor.installed(Side::Request).unwrap();
    let mut last = now();
    last.awake = ironafs_time::AwakeInstant::from_nanos(u64::MAX);
    assert_eq!(monitor.commit(Side::Request, &last), Ok(None));
    assert!(monitor.request.attempt.is_none());
    assert!(!monitor.must_renew(Side::Request));
    // Nothing was used up: the first attempt is the socket's first.
    let sent = monitor.commit(Side::Request, &now()).unwrap().unwrap();
    assert_eq!(sent.bytes()[8..12], 1_u32.to_ne_bytes());
}

#[test]
fn a_dump_s_record_is_applied_before_its_deadline_and_not_at_it() {
    for (at, applied) in [(dump_deadline() - 1, 1), (dump_deadline(), 0)] {
        let (mut monitor, _reader, _) = recovering!();
        commit(&mut monitor, Side::Request).unwrap();
        let record = up_link(1, 7);
        receive_at(
            &mut monitor,
            Side::Request,
            &Ok(sample(at, 0)),
            Received::Datagram(&record),
        )
        .unwrap();
        let snapshot = monitor.snapshot.as_ref().unwrap();
        assert_eq!(snapshot.links.entries.len(), applied, "{at}");
        assert_eq!(monitor.request.attempt.is_some(), applied == 1);
        assert_eq!(monitor.failures, u32::from(applied == 0));
    }
}

#[test]
fn notifications_are_applied_whatever_became_of_the_barrier() {
    let (mut monitor, _reader, seen) = recovering!();
    let barrier = dump_to_barrier(&mut monitor);
    let mut datagram = build::message(24, 0, 0, &[0; 12]);
    datagram.extend(ack(barrier));
    receive_at(
        &mut monitor,
        Side::Notify,
        &failed(),
        Received::Datagram(&datagram),
    )
    .unwrap();
    // The resume, the expiry, and the route.
    assert_eq!((seen[0].losses(), seen[0].moves()), (2, 4));
    assert_eq!(seen[0].last_change(), change_code(Change::Route));
    assert_eq!(seen[0].snapshots(), 1);
}

#[test]
fn any_other_control_reply_of_the_barrier_s_sequence_refuses_it_before_or_after_its_acknowledgement()
 {
    let others: [fn(u32) -> Vec<u8>; 4] = [
        |sequence| done(sequence, 0),
        // The acknowledgement of a request that is no barrier.
        |sequence| refusal(sequence, 0),
        ack,
        |sequence| refusal(sequence, -105),
    ];
    for (index, other) in others.into_iter().enumerate() {
        for ack_first in [true, false] {
            let (mut monitor, reader, seen) = recovering!();
            let barrier = dump_to_barrier(&mut monitor);
            let (mut datagram, second) = if ack_first {
                (ack(barrier), other(barrier))
            } else {
                (other(barrier), ack(barrier))
            };
            datagram.extend(second);
            monitor.notified(&datagram).unwrap();
            assert_eq!(
                reader.current(),
                Err(Unavailable),
                "{index}, acknowledgement first: {ack_first}"
            );
            assert_eq!(seen[0].snapshots(), 1);
            assert_eq!(seen[0].last_loss(), loss_code(Loss::Refused));
            assert_eq!(monitor.failures, 1);
            assert!(monitor.dump().unwrap().is_links());
        }
    }
}

/// Changes another process made, whose notifications carry `sequence`: of
/// a route, a rule, a nexthop and a type not read, then of a link and an
/// address, which make the snapshot dirty.
fn changes(sequence: u32) -> [(Vec<u8>, bool); 6] {
    [
        (build::message(24, 0, sequence, &[0; 12]), false),
        (build::message(32, 0, sequence, &[0; 12]), false),
        (build::message(104, 0, sequence, &[0; 8]), false),
        (build::message(68, 0, sequence, &[0; 4]), false),
        (up_link(sequence, 9), true),
        (v4_address(sequence, 21, 0x80), true),
    ]
}

#[test]
fn a_change_whose_notification_carries_the_barrier_s_sequence_answers_nothing() {
    for index in 0..changes(0).len() {
        for ack_first in [true, false] {
            let (mut monitor, reader, seen) = recovering!();
            let barrier = dump_to_barrier(&mut monitor);
            let (change, dirty) = changes(barrier)[index].clone();
            let mut datagram = Vec::new();
            for part in if ack_first {
                [ack(barrier), change]
            } else {
                [change, ack(barrier)]
            } {
                datagram.extend(part);
            }
            monitor.notified(&datagram).unwrap();
            let context = format!("{index}, acknowledgement first: {ack_first}");
            assert_eq!(monitor.barrier(), None, "{context}");
            assert_eq!((monitor.failures, seen[0].losses()), (0, 1), "{context}");
            // A change read before the acknowledgement dirties the snapshot,
            // which is then taken again.
            let published = ack_first || !dirty;
            assert_eq!(reader.current().is_ok(), published, "{context}");
            assert_eq!(seen[0].snapshots(), 1 + u64::from(published), "{context}");
        }
    }
}

#[test]
fn changes_carrying_the_live_barrier_s_sequence_never_add_up_to_a_stop() {
    let (mut monitor, reader, seen) = recovering!();
    let barrier = dump_to_barrier(&mut monitor);
    for _ in 0..=SNAPSHOT_ATTEMPTS {
        for (change, _) in &changes(barrier)[..4] {
            monitor.notified(change).unwrap();
            assert_eq!(monitor.barrier(), Some(barrier));
        }
    }
    assert_eq!((monitor.failures, seen[0].losses()), (0, 1));
    monitor.notified(&ack(barrier)).unwrap();
    assert!(reader.current().is_ok());
}

#[test]
fn a_datagram_with_no_record_of_the_barrier_s_sequence_leaves_it_live() {
    let (mut monitor, reader, seen) = recovering!();
    let barrier = dump_to_barrier(&mut monitor);
    let mut datagram = build::message(24, 0, barrier + 1, &[0; 12]);
    datagram.extend(ack(barrier + 1));
    datagram.extend(refusal(barrier + 2, -105));
    monitor.notified(&datagram).unwrap();
    assert_eq!(seen[0].last_change(), change_code(Change::Route));
    assert_eq!(monitor.barrier(), Some(barrier));
    assert_eq!(monitor.failures, 0);
    assert_eq!(reader.current(), Err(Unavailable));
    monitor.notified(&ack(barrier)).unwrap();
    assert_eq!(current(&reader), 4);
}

#[test]
fn an_earlier_control_reply_of_another_sequence_cannot_install_the_tables() {
    let (mut monitor, reader, seen) = recovering!();
    let barrier = dump_to_barrier(&mut monitor);
    let mut datagram = ack(barrier + 1);
    // The link precedes the real acknowledgement, so the snapshot is dirty.
    datagram.extend(up_link(0, 9));
    datagram.extend(ack(barrier));
    monitor.notified(&datagram).unwrap();
    assert_eq!(reader.current(), Err(Unavailable));
    assert_eq!(seen[0].snapshots(), 1);
    assert!(monitor.links.entries.contains_key(&2));
    assert!(monitor.dump().unwrap().is_links());
}

#[test]
fn a_bad_tail_keeps_the_acknowledgement_from_installing_even_empty_tables() {
    for tail in [build::message(4, 0, 0, &[]), alloc::vec![0; 15]] {
        let (mut monitor, reader, _) = recovering!();
        let barrier = dump_to_barrier(&mut monitor);
        let mut datagram = ack(barrier);
        datagram.extend(tail);
        monitor.notified(&datagram).unwrap();
        assert_eq!(reader.current(), Err(Unavailable));
        assert!(monitor.links.entries.contains_key(&2));
        assert!(monitor.must_renew(Side::Notify));
    }
}

/// The request socket, idle and with a dump live, and the notify socket,
/// after a wait reported `error` and `hangup` and a receive returned
/// `received`: a loss of the cause `loss` in each, the datagram unread and
/// the socket to be made again; counted where it ended a dump, or was a
/// failure of the notify socket.
#[track_caller]
fn flags_resolve_as(error: bool, hangup: bool, received: Received<'_>, loss: Loss) {
    let context = (error, hangup, received);
    for side in [Side::Notify, Side::Request] {
        let (mut monitor, reader, seen) = started();
        monitor.flagged(side, error, hangup);
        assert!(monitor.is_flagged(side));
        monitor.receive(side, received).unwrap();
        assert!(!monitor.is_flagged(side));
        assert_eq!(reader.current(), Err(Unavailable), "{side:?} {context:?}");
        assert_eq!((seen[0].losses(), seen[0].moves()), (1, 2));
        assert_eq!(seen[0].last_loss(), loss_code(loss));
        assert!(monitor.must_renew(side));
        assert!(!monitor.must_renew(side.peer()));
        let counted = side == Side::Notify && loss == Loss::Failed;
        assert_eq!(monitor.failures, u32::from(counted), "{context:?}");
    }
    let (mut monitor, _reader, seen) = recovering!();
    commit(&mut monitor, Side::Request).unwrap();
    monitor.flagged(Side::Request, error, hangup);
    monitor.receive(Side::Request, received).unwrap();
    assert_eq!(seen[0].last_loss(), loss_code(loss));
    assert_eq!(monitor.failures, 1, "{context:?}");
    assert!(monitor.must_renew(Side::Request));
}

#[test]
fn an_error_is_explained_only_by_an_overflow_and_a_hangup_by_nothing() {
    let route = build::message(24, 0, 0, &[0; 12]);
    let every = [
        Received::Datagram(&route),
        Received::Nothing,
        Received::Interrupted,
        Received::Foreign,
        Received::Overflow,
        Received::Truncated,
        Received::Failed,
    ];
    for received in every {
        let explained = if received == Received::Overflow {
            Loss::Overflow
        } else {
            Loss::Failed
        };
        flags_resolve_as(true, false, received, explained);
        flags_resolve_as(false, true, received, Loss::Failed);
        flags_resolve_as(true, true, received, Loss::Failed);
    }
}

#[test]
fn no_flag_is_held_when_the_wait_reported_neither() {
    let (mut monitor, _reader, _) = started();
    monitor.flagged(Side::Notify, false, false);
    assert!(!monitor.is_flagged(Side::Notify));
}

#[test]
fn an_unresolved_flag_on_the_other_socket_holds_the_publication_off() {
    for received in [Received::Nothing, Received::Overflow] {
        let (mut monitor, reader, seen) = recovering!();
        let barrier = dump_to_barrier(&mut monitor);
        monitor.flagged(Side::Request, true, received != Received::Overflow);
        let mut datagram = build::message(24, 0, 0, &[0; 12]);
        datagram.extend(ack(barrier));
        monitor.notified(&datagram).unwrap();
        // The route is applied, the acknowledgement is not.
        assert_eq!(seen[0].last_change(), change_code(Change::Route));
        assert_eq!(reader.current(), Err(Unavailable));
        assert_eq!(monitor.barrier(), Some(barrier));
        monitor.receive(Side::Request, received).unwrap();
        // The barrier went with its snapshot, uncounted, and its
        // acknowledgement read now matches nothing.
        assert!(monitor.notify.attempt.is_none());
        assert_eq!(monitor.failures, 0);
        monitor.notified(&ack(barrier)).unwrap();
        assert_eq!(seen[0].snapshots(), 1);
        super::answer_snapshot(&mut monitor);
        assert_eq!(seen[0].snapshots(), 2);
        assert!(reader.current().is_ok());
    }
}

#[test]
fn a_fault_of_the_idle_request_socket_withholds_the_generation_uncounted() {
    for (received, loss) in [
        (Received::Overflow, Loss::Overflow),
        (Received::Truncated, Loss::Truncated),
        (Received::Failed, Loss::Failed),
    ] {
        let (mut monitor, reader, seen) = started();
        monitor.receive(Side::Request, received).unwrap();
        assert_eq!(reader.current(), Err(Unavailable));
        assert_eq!(seen[0].last_loss(), loss_code(loss));
        assert_eq!(monitor.failures, 0);
        // Nothing is asked for on the old socket.
        assert_eq!(monitor.commit(Side::Request, &now()), Ok(None));
        monitor.installed(Side::Request).unwrap();
        assert!(monitor.commit(Side::Request, &now()).unwrap().is_some());
    }
}

#[test]
fn a_late_barrier_and_a_fault_of_its_socket_count_once() {
    // A failed receive ends the barrier itself. Overflow and truncation
    // are separate losses after expiry. The first loss is the resume.
    let faults = [
        (None, Loss::Failed, 2),
        (Some((true, false)), Loss::Failed, 2),
        (Some((false, true)), Loss::Failed, 2),
        (None, Loss::Overflow, 3),
        (Some((true, false)), Loss::Overflow, 3),
        (None, Loss::Truncated, 3),
    ];
    for late in [Ok(sample(barrier_deadline(), 0)), failed()] {
        for (flag, loss, losses) in faults {
            let (mut monitor, _reader, seen) = recovering!();
            dump_to_barrier(&mut monitor);
            if let Some((error, hangup)) = flag {
                monitor.flagged(Side::Notify, error, hangup);
            }
            receive_at(&mut monitor, Side::Notify, &late, super::failure(loss)).unwrap();
            assert!(monitor.notify.attempt.is_none());
            assert!(monitor.must_renew(Side::Notify));
            assert_eq!(monitor.failures, 1, "{flag:?} {loss:?}");
            assert_eq!(seen[0].losses(), losses, "{flag:?} {loss:?}");
            assert_eq!(seen[0].last_loss(), loss_code(loss), "{flag:?}");
        }
    }
}

#[test]
fn a_late_dump_and_a_fault_of_its_socket_are_one_loss_and_one_count() {
    let faults = [
        (None, Received::Failed, Loss::Failed),
        (None, Received::Overflow, Loss::Overflow),
        (None, Received::Truncated, Loss::Truncated),
        (Some((true, false)), Received::Overflow, Loss::Overflow),
        (Some((true, false)), Received::Nothing, Loss::Failed),
        (Some((false, true)), Received::Interrupted, Loss::Failed),
    ];
    for late in [Ok(sample(dump_deadline(), 0)), failed()] {
        for (flag, received, loss) in faults {
            let (mut monitor, _reader, seen) = recovering!();
            commit(&mut monitor, Side::Request).unwrap();
            if let Some((error, hangup)) = flag {
                monitor.flagged(Side::Request, error, hangup);
            }
            receive_at(&mut monitor, Side::Request, &late, received).unwrap();
            let context = format!("{flag:?} {received:?}");
            assert!(monitor.request.attempt.is_none());
            assert!(monitor.must_renew(Side::Request));
            assert_eq!(monitor.failures, 1, "{context}");
            // The resume's, and this one, of the fault's own cause.
            assert_eq!(seen[0].losses(), 2, "{context}");
            assert_eq!(seen[0].last_loss(), loss_code(loss), "{context}");
            // It was counted: no wait bounds the next try.
            assert!(!monitor.must_pause(Side::Request), "{context}");
        }
    }
}

#[test]
fn a_fault_of_the_request_socket_with_no_dump_live_is_followed_by_a_wait() {
    for received in [Received::Overflow, Received::Truncated, Received::Failed] {
        let (mut monitor, _reader, _) = started();
        assert!(!monitor.must_pause(Side::Request));
        monitor.receive(Side::Request, received).unwrap();
        assert!(monitor.must_pause(Side::Request));
        monitor.installed(Side::Request).unwrap();
        assert!(!monitor.must_pause(Side::Request));
        // One that ends a dump is counted instead.
        commit(&mut monitor, Side::Request).unwrap();
        monitor.receive(Side::Request, received).unwrap();
        assert!(!monitor.must_pause(Side::Request));
        assert_eq!(monitor.failures, 1);
    }
}

#[test]
fn every_step_of_a_stopped_source_says_so() {
    let (mut monitor, _reader, _) = recovering!();
    let sent = commit(&mut monitor, Side::Request).unwrap();
    monitor.stop();
    let sample = Ok(now());
    for side in [Side::Notify, Side::Request] {
        assert_eq!(monitor.installed(side), Err(Stopped));
        assert_eq!(monitor.not_installed(side), Err(Stopped));
        assert_eq!(monitor.expire(side, &sample), Err(Stopped));
        assert_eq!(monitor.commit(side, &now()), Err(Stopped));
        assert_eq!(monitor.wait_failed(side), Err(Stopped));
        assert_eq!(monitor.receive(side, Received::Nothing), Err(Stopped));
    }
    assert_eq!(monitor.recommit(sent.id(), &sample), Err(Stopped));
    assert_eq!(monitor.send_failed(sent.id()), Err(Stopped));
}

#[test]
fn a_datagram_from_another_sender_changes_nothing() {
    for side in [Side::Notify, Side::Request] {
        let (mut monitor, reader, _) = started();
        monitor.receive(side, Received::Foreign).unwrap();
        assert_eq!(current(&reader), 1);
        assert!(!monitor.must_renew(side));
    }
}

#[test]
fn a_failed_wait_is_one_loss_and_one_count_whether_or_not_it_ends_an_attempt() {
    // An idle source; a live dump; a live barrier.
    for (side, live) in [
        (Side::Notify, false),
        (Side::Request, false),
        (Side::Request, true),
        (Side::Notify, true),
    ] {
        let (mut monitor, reader, seen) = started();
        let mut told = 0;
        if live {
            monitor.resumed().unwrap();
            told = 1;
            if side == Side::Request {
                commit(&mut monitor, side).unwrap();
            } else {
                dump_to_barrier(&mut monitor);
            }
        }
        monitor.wait_failed(side).unwrap();
        assert_eq!(reader.current(), Err(Unavailable));
        assert_eq!(seen[0].losses(), told + 1);
        assert_eq!(monitor.failures, 1, "{side:?} {live}");
        assert!(monitor.must_renew(side));
        assert!(!monitor.must_pause(side), "{side:?} {live}");
        assert!(monitor.socket(side).attempt.is_none());
    }
}

#[test]
fn a_failed_receive_on_the_notify_socket_counts_and_its_other_losses_do_not() {
    let malformed = build::message(20, 0, 0, &[0; 3]);
    for (received, loss) in [
        (Received::Overflow, Loss::Overflow),
        (Received::Truncated, Loss::Truncated),
        (Received::Datagram(&malformed), Loss::Malformed),
    ] {
        let (mut monitor, _reader, seen) = started();
        for _ in 0..=SNAPSHOT_ATTEMPTS {
            monitor.receive(Side::Notify, received).unwrap();
            assert_eq!(seen[0].last_loss(), loss_code(loss));
            renew(&mut monitor);
        }
        assert_eq!(monitor.failures, 0, "{loss:?}");
    }
    // With a barrier live, whose end adds nothing, and with none.
    let (mut monitor, _reader, seen) = recovering!();
    dump_to_barrier(&mut monitor);
    for failures in 1..SNAPSHOT_ATTEMPTS {
        monitor.receive(Side::Notify, Received::Failed).unwrap();
        assert!(monitor.notify.attempt.is_none());
        assert_eq!(monitor.failures, failures);
        renew(&mut monitor);
    }
    let last = monitor.receive(Side::Notify, Received::Failed);
    assert_eq!(last, Err(Stopped));
    assert_eq!(seen[0].stops(), 1);
}

#[test]
fn the_eighth_failed_wait_with_no_snapshot_completed_stops_the_source() {
    for side in [Side::Notify, Side::Request] {
        let (mut monitor, _reader, _) = started();
        for _ in 1..SNAPSHOT_ATTEMPTS {
            monitor.wait_failed(side).unwrap();
            monitor.installed(side).unwrap();
        }
        assert_eq!(monitor.wait_failed(side), Err(Stopped));
    }
}

#[test]
fn a_failed_wake_wait_adds_nothing_to_a_failure_already_counted() {
    type Fail = fn(&mut Monitor);
    let failures: [Fail; 3] = [
        |monitor| {
            let sent = commit(monitor, Side::Request).unwrap();
            assert_eq!(monitor.send_failed(sent.id()), Ok(true));
        },
        |monitor| monitor.not_installed(Side::Request).unwrap(),
        |monitor| monitor.wait_failed(Side::Request).unwrap(),
    ];
    for fail in failures {
        let (mut monitor, _reader, seen) = started();
        monitor.resumed().unwrap();
        // Each turn is one failure, so the eighth stops the source.
        for turn in 1..SNAPSHOT_ATTEMPTS {
            fail(&mut monitor);
            let losses = seen[0].losses();
            monitor.wait_failed(Side::Request).unwrap();
            assert_eq!(monitor.failures, turn);
            assert_eq!(seen[0].losses(), losses);
            assert!(monitor.must_renew(Side::Request));
            monitor.installed(Side::Request).unwrap();
        }
        // A fault that is not counted leaves the wait to count.
        monitor.receive(Side::Request, Received::Failed).unwrap();
        assert_eq!(monitor.wait_failed(Side::Request), Err(Stopped));
    }
}

#[test]
fn a_failed_wait_counts_after_a_loss_that_ended_the_dump_uncounted() {
    let interrupted = done(1, INTERRUPTED);
    for (side, received) in [
        (Side::Notify, Received::Overflow),
        (Side::Request, Received::Datagram(&interrupted)),
    ] {
        let (mut monitor, _reader, _) = recovering!();
        commit(&mut monitor, Side::Request).unwrap();
        monitor.receive(side, received).unwrap();
        assert!(monitor.request.attempt.is_none() && monitor.must_renew(Side::Request));
        assert_eq!(monitor.failures, 0, "{side:?}");
        monitor.wait_failed(Side::Request).unwrap();
        assert_eq!(monitor.failures, 1, "{side:?}");
        assert!(!monitor.must_pause(Side::Request), "{side:?}");
    }
}

#[test]
fn only_the_failed_wake_wait_counts_after_a_request_fault_with_no_dump_live() {
    let (mut monitor, _reader, _) = started();
    for failures in 0..SNAPSHOT_ATTEMPTS {
        receive_at(&mut monitor, Side::Request, &failed(), Received::Failed).unwrap();
        assert!(monitor.must_pause(Side::Request));
        assert_eq!(monitor.failures, failures);
        let wait = monitor.wait_failed(Side::Request);
        if failures + 1 == SNAPSHOT_ATTEMPTS {
            assert_eq!(wait, Err(Stopped));
        } else {
            assert_eq!(wait, Ok(()));
            assert_eq!(monitor.failures, failures + 1);
            assert!(monitor.must_renew(Side::Request));
            assert!(!monitor.must_pause(Side::Request));
            monitor.installed(Side::Request).unwrap();
        }
    }
    assert!(monitor.is_stopped());
}

#[test]
fn a_failed_dump_is_retried_only_on_a_fresh_socket_and_its_late_reply_is_ignored() {
    let (mut monitor, _reader, seen) = recovering!();
    let first = commit(&mut monitor, Side::Request).unwrap();
    monitor.replied(&refusal(1, -16)).unwrap();
    assert_eq!(monitor.failures, 1);
    assert_eq!(seen[0].losses(), 2);
    assert_eq!(monitor.commit(Side::Request, &now()), Ok(None));
    let second = commit(&mut monitor, Side::Request).unwrap();
    assert_ne!(second.instance(), first.instance());
    // The old socket's answer carries the same sequence.
    let mut late = up_link(1, 9);
    late.extend(done(1, 0));
    monitor
        .received(
            Side::Request,
            first.instance(),
            &Ok(now()),
            Received::Datagram(&late),
        )
        .unwrap();
    assert!(monitor.live_attempt(second.id()).is_some());
    let snapshot = monitor.snapshot.as_ref().unwrap();
    assert_eq!(snapshot.links.entries.len(), 0);
}

#[test]
fn an_attempt_abandoned_before_its_send_counts_nothing_and_its_outcome_is_discarded() {
    let (mut monitor, _reader, seen) = recovering!();
    let sent = commit(&mut monitor, Side::Request).unwrap();
    monitor.resumed().unwrap();
    assert!(monitor.live_attempt(sent.id()).is_none());
    assert!(monitor.must_renew(Side::Request));
    monitor.send_failed(sent.id()).unwrap();
    assert_eq!(monitor.recommit(sent.id(), &Ok(now())), Ok(None));
    monitor.replied(&done(1, 0)).unwrap();
    assert_eq!(monitor.failures, 0);
    assert_eq!(seen[0].losses(), 2);
}

#[test]
fn an_interrupted_send_is_committed_again_only_while_its_attempt_is_in_time() {
    let (mut monitor, _reader, _) = recovering!();
    let sent = commit(&mut monitor, Side::Request).unwrap();
    let before = Ok(sample(dump_deadline() - 1, 0));
    assert_eq!(monitor.recommit(sent.id(), &before), Ok(Some(sent)));
    let late = Ok(sample(dump_deadline(), 0));
    assert_eq!(monitor.recommit(sent.id(), &late), Ok(None));
    assert_eq!(monitor.failures, 1);
}

#[test]
fn a_socket_instance_issues_each_sequence_once_and_none_after_the_last() {
    let (mut monitor, _reader, seen) = recovering!();
    // The abandoned snapshots take the first sequences of one instance,
    // and barriers others on the notify socket's.
    let first = dump_to_barrier(&mut monitor);
    monitor.resumed().unwrap();
    let second = dump_to_barrier(&mut monitor);
    // The first snapshot's barrier took 1.
    assert_eq!((first, second), (2, 3));
    monitor.notify.next_sequence = Some(u32::MAX);
    monitor.resumed().unwrap();
    assert_eq!(dump_to_barrier(&mut monitor), u32::MAX);
    let old = monitor.notify.instance;
    monitor.resumed().unwrap();
    while let Some(dump) = monitor.dump() {
        monitor.replied(&done(dump.sequence, 0)).unwrap();
    }
    // Exhausted: a loss, uncounted, and a fresh socket before any attempt.
    assert_eq!(monitor.commit(Side::Notify, &now()), Ok(None));
    assert_eq!(seen[0].last_loss(), loss_code(Loss::Failed));
    assert!(monitor.must_renew(Side::Notify));
    assert_eq!(monitor.failures, 0);
    renew(&mut monitor);
    assert_ne!(monitor.notify.instance, old);
    assert!(monitor.dump().unwrap().is_links());
    assert_eq!(dump_to_barrier(&mut monitor), 1);
    // The request socket, at no cost: no loss, and only it made again.
    monitor.resumed().unwrap();
    monitor.installed(Side::Request).unwrap();
    monitor.request.next_sequence = None;
    assert_eq!(monitor.commit(Side::Request, &now()), Ok(None));
    assert!(monitor.must_renew(Side::Request));
    assert!(!monitor.must_renew(Side::Notify));
    assert_eq!(monitor.failures, 0);
}

#[test]
fn a_request_socket_that_cannot_be_made_is_a_failed_snapshot_and_a_notify_socket_a_stop() {
    let (mut monitor, reader, seen) = started();
    monitor.not_installed(Side::Request).unwrap();
    assert_eq!(reader.current(), Err(Unavailable));
    assert_eq!(seen[0].last_loss(), loss_code(Loss::Failed));
    assert_eq!(monitor.failures, 1);
    // Still to be made, and nothing is sent on the old one.
    assert!(monitor.must_renew(Side::Request));
    assert_eq!(monitor.commit(Side::Request, &now()), Ok(None));
    monitor.installed(Side::Request).unwrap();
    assert_eq!(monitor.wanted(Side::Request), Some(Kind::Dump(Dump::Links)));
    // A failed replacement after an uncounted pause is counted too.
    monitor.receive(Side::Request, Received::Failed).unwrap();
    assert!(monitor.must_pause(Side::Request));
    monitor.not_installed(Side::Request).unwrap();
    assert_eq!(monitor.failures, 2);
    assert!(!monitor.must_pause(Side::Request));
    assert_eq!(monitor.not_installed(Side::Notify), Err(Stopped));
    assert!(monitor.is_stopped());
    assert_eq!(seen[0].stops(), 1);
}

#[test]
fn a_change_the_other_worker_must_act_on_changes_its_work() {
    let (mut monitor, _reader, _) = started();
    let idle = monitor.work(Side::Request);
    monitor.notified(&v4_address(0, 21, 0x80)).unwrap();
    assert_eq!(monitor.work(Side::Request), idle);
    // A loss on the notify socket: no dump may start yet.
    monitor.receive(Side::Notify, Received::Overflow).unwrap();
    assert_eq!(monitor.work(Side::Request), idle);
    // The fresh subscription asks for the first dump.
    renew(&mut monitor);
    let asked = monitor.work(Side::Request);
    assert_ne!(asked, idle);
    let barrier = monitor.work(Side::Notify);
    dump_to_barrier(&mut monitor);
    assert_ne!(monitor.work(Side::Notify), barrier);
    monitor.stop();
    assert_ne!(monitor.work(Side::Request), asked);
}
