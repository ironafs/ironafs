// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Packet table and server changes, including loss before Rx.

use std::{
    net::{Ipv4Addr, Ipv6Addr, SocketAddr},
    time::Duration,
};

use ironafs_test_support::{Exhaustive, Source};

use super::*;
use crate::idle::{
    Site,
    owner::Inject,
    wire::{Datagram, PACKET_MAX, Receive, SERVER, STRANGER, control, question},
};

pub(super) fn break_packet(procedure: u32) -> Datagram {
    // One FID (volume, vnode, unique) naming the fixture's file.
    let body: Vec<_> = [procedure, 1, 4, 5, 6, 1, 7, 0, 1]
        .into_iter()
        .flat_map(u32::to_be_bytes)
        .collect();
    Datagram::new(SERVER, wire::packet([42, 4, 7, 1, 1], 1, 5, &body))
}

#[test]
fn two_resets_second_crosses_fresh_validation() {
    case();
    for second in [213, 205] {
        let mut owner = eligible();
        let first = owner.wire.change(question(4, 2, 213));
        owner.wire.push(first);
        owner.turn();
        assert_eq!(owner.count, 1);
        handed(&mut owner);
        let silent = second == 205;
        let from = owner.events.len();
        let second = owner.wire.change(question(4, 3, second));
        owner.wire.push(second);
        owner.turn();
        stage(&mut owner);
        expect_claim(&mut owner, ResultCode::Stale);
        assert_eq!(owner.count, 2);
        if silent {
            assert_eq!(replies(&owner.events[from..]), []);
        }
    }
}

#[test]
fn f92_clean_opening_repeat_discards_only_the_crossed_ticket() {
    case();
    let mut owner = start(SEED);
    handed(&mut owner);
    let deadline = owner.boot_deadline();
    let changed = owner.wire.change(break_packet(204));
    owner.wire.push(changed);
    stage(&mut owner);
    assert_eq!(owner.staged(), Some(ResultCode::Stale));
    owner.wire.advance(Duration::from_secs(19));
    owner.repeat_opening();
    assert_eq!(owner.boot_deadline(), deadline);
    stage(&mut owner);
    expect_claim(&mut owner, ResultCode::Value(1));
    assert_eq!(owner.wire.verdict(), Ok(vec![]));
}

#[test]
fn in_flight_original_ticket_crosses_on_break_or_clock_change() {
    case();
    for clock in [false, true] {
        // A crossed startup validation may be repeated once. The repeat
        // keeps its own hand-off ticket even when traffic or time moves.
        let mut owner = start(SEED);
        handed(&mut owner);
        for repeat in [false, true] {
            if clock {
                owner.wire.inject(Inject::WallJump);
            } else {
                let changed = owner.wire.change(break_packet(204));
                owner.wire.push(changed);
            }
            stage(&mut owner);
            assert_eq!(owner.staged(), Some(ResultCode::Stale));
            if repeat {
                expect_claim(&mut owner, ResultCode::Stale);
            } else {
                owner.repeat_opening();
            }
        }
    }
}

fn refused_packets() -> Vec<Datagram> {
    let base = question(4, 7, 65538);
    let mut cases: Vec<_> = [
        (15, 2), // sequence
        (7, 5),  // channel
        (11, 0),
        (8, 128), // call number bounds
        (21, 1),
        (21, 9), // non-final and unproved flag
        (22, 1),
        (23, 1),
        (24, 1),
        (25, 1),
        (26, 1),
        (27, 2),
        (31, 3),
    ]
    .into_iter()
    .map(|(offset, value)| {
        let mut changed = base.clone();
        changed.bytes[offset] = value;
        if offset == 11 {
            changed.bytes[8..12].fill(0);
        }
        changed
    })
    .collect();
    cases.extend([0x15, 0x25, 0x45, 0x85].map(|flags| {
        let mut packet = base.clone();
        packet.bytes[21] = flags;
        packet
    }));
    for len in [20, 21, 31, 33, PACKET_MAX + 1] {
        let mut changed = base.clone();
        changed.bytes.resize(len, 0);
        cases.push(changed);
    }
    for len in [20, 32] {
        let mut truncated = base.clone();
        truncated.bytes.truncate(len);
        truncated.cut = true;
        cases.push(truncated);
    }
    cases.extend([0x10, 0x20, 0x40, 0x80, 0x21].map(|flags| control(1, flags)));
    cases.extend(
        (0..=255)
            .filter(|kind| !matches!(kind, 1 | 2 | 4))
            .map(|kind| control(kind, 0)),
    );
    cases.push(Datagram::new(
        SERVER,
        wire::packet([42, 4, 4, 2, 1], 1, 5, &[]),
    ));
    for (offset, value) in [(23, 1), (27, 2)] {
        let mut packet = break_packet(204);
        packet.bytes[offset] = value;
        cases.push(packet);
    }
    cases
}

#[test]
fn refused_input_counts_before_route_or_drop() {
    case();
    for (index, packet) in refused_packets().into_iter().enumerate() {
        let mut owner = eligible();
        // Establish the peer wire identity, then vary a single field on
        // that connection as well as exercising malformed strangers.
        owner.wire.push(question(4, 1, 213));
        owner.turn();
        handed(&mut owner);
        stage(&mut owner);
        let count = owner.count;
        let from = owner.events.len();
        owner.wire.push(packet.clone());
        owner.claim();
        let events = &owner.events[from..];
        assert_eq!(
            owner.count,
            count + 1,
            "seed {SEED}, packet {index}: {packet:?}"
        );
        assert!(position(events, Event::Counted) < position(events, Event::Routed));
        assert_eq!(
            events.last(),
            Some(&Event::Write(2, ResultCode::Stale)),
            "seed {SEED}, packet {index}: {packet:?}"
        );
    }
}

#[test]
fn break_coverage_counts_silent_and_alternate_sources() {
    case();
    let translated = SocketAddr::from(("64:ff9b::c000:201".parse::<Ipv6Addr>().unwrap(), 7000));
    for peer in [SERVER, STRANGER, translated] {
        for packet in [break_packet(204), question(4, 2, 213), break_packet(65540)] {
            let mut owner = start(SEED);
            handed(&mut owner);
            let change = owner.wire.change(Datagram { peer, ..packet });
            owner.wire.push(change);
            owner.turn();
            stage(&mut owner);
            expect_claim(&mut owner, ResultCode::Stale);
        }
    }
}

#[test]
fn harmless_control_stays_exempt_in_last_drain_f92() {
    case();
    let mut optional_ack = question(4, 2, 65538);
    optional_ack.bytes[21] = 7;
    for packet in [
        question(4, 1, 65538),
        optional_ack,
        control(2, 0),
        control(4, 0),
        control(1, 4),
    ] {
        let mut owner = start(SEED);
        handed(&mut owner);
        let duplicate = owner.wire.answer.as_ref().unwrap().reply();
        stage(&mut owner);
        owner.wire.push(packet);
        owner.wire.push(duplicate);
        owner.wire.enqueue(Receive::Interrupted);
        expect_claim(&mut owner, ResultCode::Value(0));
        assert_eq!(owner.count, 0);
    }
}

#[test]
fn f92_last_drain_crosses_break_and_report() {
    case();
    for reported in [false, true] {
        let mut owner = staged();
        let change = owner.wire.change(break_packet(204));
        if reported {
            owner.wire.report(change.change.unwrap(), true);
        } else {
            owner.wire.push(change);
        }
        expect_claim(&mut owner, ResultCode::Stale);
    }
}

#[test]
fn loss_q28_report_or_mark_lost_and_fetch_afresh() {
    case();
    Exhaustive::new("Q28 report, phase, and suspend", 27).check(
        |source: &mut Source| {
            (
                source.usize_in(0..=2),
                source.usize_in(0..=2),
                source.u64_in(0..=2),
            )
        },
        |&(report, phase, suspend)| {
            let mut owner = start(SEED);
            if phase != 0 {
                handed(&mut owner);
            }
            if phase == 2 {
                stage(&mut owner);
            }
            let version = owner.wire.change(break_packet(204)).change.unwrap();
            for _ in 0..64 {
                owner.wire.push(control(2, 0));
            }
            owner.wire.lose(version);
            if report != 0 {
                owner.wire.report(version, report == 2);
            }
            owner
                .wire
                .inject(Inject::Suspend(Duration::from_millis(suspend * 20)));
            if phase != 2 {
                owner.turn();
                if owner.wire.queued() != 0 {
                    owner.turn();
                }
            }
            if phase == 0 {
                assert_eq!(owner.count, u64::from(report != 0));
                handed(&mut owner);
            }
            if phase != 2 {
                stage(&mut owner);
            }
            match (phase, report) {
                (0, _) => expect_claim(&mut owner, ResultCode::Value(1)),
                (_, 0) => {
                    owner.wire.expect_loss(1, &[1]);
                    owner.claim();
                    expect_write(&owner, 1, ResultCode::Value(0));
                }
                _ => expect_claim(&mut owner, ResultCode::Stale),
            }
        },
    );
}

#[test]
fn f92_flood_at_limit_refuses_and_one_less_succeeds() {
    case();
    for size in [1023, 1024] {
        let mut owner = staged();
        for _ in 0..size {
            owner.wire.push(control(2, 0));
        }
        expect_claim(
            &mut owner,
            if size == 1023 {
                ResultCode::Value(0)
            } else {
                ResultCode::Stale
            },
        );
        assert_eq!(owner.count, 0);
    }
}

#[test]
fn f92_full_batch_checks_deadline_before_tickets_and_limit() {
    case();
    let outcomes = [512, 1024].map(|batch_end| {
        let mut owner = start(SEED);
        owner.begin(Work::Read, false);
        owner.wire.advance(MS * 19_999);
        owner.turn();
        stage(&mut owner);
        for read in 1..=1024 {
            owner.wire.push(if read == batch_end {
                break_packet(204)
            } else {
                control(2, 0)
            });
        }
        owner.wire.action = Some((Site::ClaimBatch(batch_end), Inject::Advance(MS)));
        owner.claim();
        (owner.events.last().copied(), owner.wire.queued())
    });
    let timed_out = Some(Event::Write(1, ResultCode::TimedOut));
    assert_eq!(outcomes, [(timed_out, 512), (timed_out, 0)]);
}

#[test]
fn change_counts_only_qualified_difference_route_closing_and_stop() {
    case();
    let mut owner = start(SEED);
    for (old, new) in [(None, Some(1)), (Some(1), None), (Some(1), Some(1))] {
        note_location(&mut owner, old, new);
        assert_eq!(owner.count, 0);
    }
    for location in [true, false] {
        handed(&mut owner);
        stage(&mut owner);
        if location {
            note_location(&mut owner, Some(1), Some(2));
        } else {
            owner.wire.record(wire::Observation::Route);
            owner.route_changed();
        }
        expect_claim(&mut owner, ResultCode::Stale);
    }
    handed(&mut owner);
    stage(&mut owner);
    owner.wire.inject(Inject::Stop(crate::idle::End::Signal));
    owner.claim();
    assert_eq!(owner.count, 4);
    assert!(
        owner
            .events
            .contains(&Event::Write(3, ResultCode::Interrupted))
    );
    assert_eq!(owner.period, 2);
    assert_eq!(owner.exit, Some(false));
}

#[test]
fn loss_q28_report_clears_only_the_loss_it_names() {
    case();
    let mut owner = staged();
    for _ in 0..64 {
        owner.wire.push(control(2, 0));
    }
    for _ in 0..2 {
        let version = owner.wire.change(break_packet(204)).change.unwrap();
        owner.wire.lose(version);
    }
    owner.wire.expect_loss(1, &[1, 2]);
    owner.claim();
    owner.wire.report(1, true);
    owner.turn();
    handed(&mut owner);
    stage(&mut owner);
    owner.claim();
    expect_write(&owner, 2, ResultCode::Value(2));
    // The report for version 1 cannot erase version 2 from the first verdict.
}

#[test]
fn initial_drain_counts_before_ticket_and_object_error_still_needs_final_drain() {
    case();
    let mut owner = start(SEED);
    owner.wire.absent = true;
    owner.begin(Work::Read, false);
    let change = owner.wire.change(break_packet(204));
    owner.wire.push(change);
    owner.turn();
    assert!(position(&owner.events, Event::Counted) < position(&owner.events, Event::Handed(1)));
    stage(&mut owner);
    assert_eq!(owner.staged(), Some(ResultCode::Absent(1)));
    let change = owner.wire.change(question(4, 1, 205));
    owner.wire.push(change);
    expect_claim(&mut owner, ResultCode::Stale);
}

#[test]
fn claim_rechecks_permission_right_and_live_binding() {
    case();
    for (right, binding, expected) in [
        (false, true, ResultCode::Access),
        (true, false, ResultCode::Stale),
    ] {
        let mut owner = staged();
        if !right {
            owner.revoke_right();
        }
        owner.binding_live = binding;
        expect_claim(&mut owner, expected);
    }
}

#[test]
fn plain_receive_error_crosses_a_ticket_and_counts_between_requests() {
    case();
    let mut owner = start(SEED);
    owner.wire.enqueue(Receive::Error(None));
    owner.turn();
    assert_eq!(owner.count, 1);
    handed(&mut owner);
    stage(&mut owner);
    owner.wire.enqueue(Receive::Error(None));
    expect_claim(&mut owner, ResultCode::Stale);
    assert_eq!(owner.count, 2);
}

#[test]
fn mapped_source_cannot_complete_a_call_or_draw_a_reply() {
    case();
    let mut owner = eligible();
    handed(&mut owner);
    let mapped = SocketAddr::from((Ipv4Addr::new(192, 0, 2, 1).to_ipv6_mapped(), 7000));
    let response = owner.wire.answer.as_ref().unwrap().reply();
    owner.wire.push(Datagram {
        peer: mapped,
        ..response
    });
    owner.wire.push(Datagram {
        peer: mapped,
        ..question(4, 1, 65538)
    });
    let from = owner.events.len();
    owner.turn();
    assert_eq!(
        owner.events[from..]
            .iter()
            .filter(|event| **event == Event::Dropped)
            .count(),
        2
    );
    assert_eq!(owner.staged(), None);
    assert_eq!(replies(&owner.events), []);
    stage(&mut owner);
    expect_claim(&mut owner, ResultCode::Value(0));
}

fn note_location(owner: &mut Owner, before: Option<u64>, after: Option<u64>) {
    owner
        .wire
        .record(wire::Observation::Location(before, after));
    owner.location(before, after);
}

#[test]
fn checked_location_difference_precedes_planned_use_or_refusal() {
    case();
    let mut owner = eligible();
    owner.begin(Work::Read, true);
    note_location(&mut owner, Some(1), Some(2));
    assert_eq!(owner.count, 1);
    owner.turn();
    assert!(!owner.events.contains(&Event::Handed(2)));
    expect_claim(&mut owner, ResultCode::Stale);
}
