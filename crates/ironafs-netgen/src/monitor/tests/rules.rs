// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! What counts as a change (docs/specs/network-generation.md, 5.1 and
//! 5.4), the tables' caps (5.5, point 3), the records a snapshot takes
//! (5.7), and the monitor once it has stopped.

use alloc::vec::Vec;

use super::{
    Drive, INTERRUPTED, MULTI, ack, current, done, dump_to_barrier, now, resubscribe, started,
    up_link, v4_address, v6_address,
};
use crate::attempt::{Kind, Side};
use crate::consumer::probe::loss_code;
use crate::generation::Stopped;
use crate::monitor::{ADDRESSES_MAX, Monitor, Received, Work};
use crate::netlink::Dump;
use crate::netlink::build::{self, AF_INET6};
use crate::{Loss, Reader, Unavailable};

/// Link 2, usable, with `attributes`.
fn link(flags: u32, attributes: &[(u16, &[u8])]) -> Vec<u8> {
    build::link(16, 2, flags, |body| {
        for (kind, value) in attributes {
            build::attribute(body, *kind, value);
        }
    })
}

const UP: u32 = 0x0001_0041;

/// Each message in turn, starting from a table holding the first: whether
/// it moved the generation.
fn moves(messages: &[Vec<u8>]) -> Vec<bool> {
    let (mut monitor, reader, _) = started();
    let (first, rest) = messages.split_first().unwrap();
    monitor.notified(first).unwrap();
    rest.iter()
        .map(|message| {
            let before = current(&reader);
            monitor.notified(message).unwrap();
            let moved = current(&reader) - before;
            assert!(moved <= 1);
            moved == 1
        })
        .collect()
}

#[test]
fn an_absent_attribute_differs_from_every_value_of_it() {
    let zero = 0_u32.to_ne_bytes();
    let cases: [(u16, &[u8]); 4] = [(16, &[0]), (27, &zero), (10, &zero), (3, &[0])];
    for (kind, value) in cases {
        let (absent, present) = (link(UP, &[]), link(UP, &[(kind, value)]));
        assert_eq!(
            moves(&[
                absent.clone(),
                present.clone(),
                present,
                absent.clone(),
                absent
            ]),
            [true, false, true, false],
            "{kind}"
        );
    }
}

#[test]
fn a_name_is_its_bytes_and_its_length() {
    let names: [&[u8]; 4] = [b"eth0", b"eth0\0", b"eth0\0\0", b"eth0\0\0"];
    let messages: Vec<_> = names.iter().map(|name| link(UP, &[(3, name)])).collect();
    assert_eq!(moves(&messages), [true, true, false]);
}

#[test]
fn the_last_of_two_equal_attributes_counts() {
    let twice = |first: &[u8], last: &[u8]| link(UP, &[(16, first), (3, last), (16, last)]);
    // The first differs and the last does not; then the last does.
    assert_eq!(
        moves(&[twice(&[6], &[5]), twice(&[2], &[5]), twice(&[2], &[6])]),
        [false, true]
    );
}

#[test]
fn each_usability_flag_of_a_link_is_a_change_and_no_other_flag_is() {
    // Up, running, lower up, dormant.
    for flag in [0x0001, 0x0040, 0x0001_0000, 0x0002_0000] {
        let with = |flags| link(flags, &[]);
        assert_eq!(moves(&[with(UP), with(UP ^ flag)]), [true], "{flag:#x}");
    }
    let every = !(0x0001 | 0x0040 | 0x0001_0000 | 0x0002_0000);
    assert_eq!(moves(&[link(UP, &[]), link(UP | every, &[])]), [false]);
}

#[test]
fn an_address_s_scope_is_a_change() {
    let scoped = |scope: u8| {
        let mut message = v6_address(0, 20, 0x80);
        // The fourth byte of the body.
        message[16 + 3] = scope;
        message
    };
    assert_eq!(moves(&[scoped(0), scoped(0), scoped(253)]), [false, true]);
}

#[test]
fn an_unchanged_route_rule_or_nexthop_message_of_any_of_its_types_is_a_change() {
    for kinds in [24..=26, 32..=34, 104..=106] {
        for kind in kinds {
            let message = build::message(kind, 0, 0, &[0; 12]);
            assert_eq!(moves(&[message.clone(), message]), [true], "{kind}");
        }
    }
}

/// Answers the outstanding snapshot with no link and `count` addresses.
fn snapshot_of_addresses(monitor: &mut Monitor, count: usize) {
    let links = monitor.dump().unwrap();
    monitor.replied(&done(links.sequence, MULTI)).unwrap();
    let addresses = monitor.dump().unwrap();
    let mut datagram = Vec::new();
    for number in 0..count {
        datagram.extend(numbered(addresses.sequence, number));
    }
    datagram.extend(done(addresses.sequence, MULTI));
    monitor.replied(&datagram).unwrap();
    let barrier = monitor.barrier().unwrap();
    monitor.notified(&ack(barrier)).unwrap();
}

/// The IPv6 address of `number`, on link 2.
fn numbered(sequence: u32, number: usize) -> Vec<u8> {
    let mut address = [0; 16];
    address[..2].copy_from_slice(&[0x20, 1]);
    address[8..].copy_from_slice(&u64::try_from(number).unwrap().to_be_bytes());
    build::address_with(20, sequence, AF_INET6, 2, 128, 0x80, |body| {
        build::attribute(body, 1, &address);
    })
}

/// Whether the address of `number`, told again unchanged, moves.
fn refresh_moves(monitor: &mut Monitor, reader: &Reader, number: usize) -> bool {
    let before = current(reader);
    monitor.notified(&numbered(0, number)).unwrap();
    current(reader) != before
}

#[test]
fn the_address_table_tells_a_refresh_up_to_its_cap_and_again_after_a_snapshot_that_fits() {
    let (mut monitor, reader, _) = started();
    monitor.fault(Loss::Resumed).unwrap();
    snapshot_of_addresses(&mut monitor, ADDRESSES_MAX);
    assert_eq!(monitor.addresses.entries.len(), ADDRESSES_MAX);
    assert!(!refresh_moves(&mut monitor, &reader, 0));
    // One more, by a notification: every message is then a change, and
    // nothing is kept.
    assert!(refresh_moves(&mut monitor, &reader, ADDRESSES_MAX));
    assert!(monitor.addresses.entries.is_empty());
    assert!(refresh_moves(&mut monitor, &reader, 0));
    assert!(refresh_moves(&mut monitor, &reader, 0));
    assert!(monitor.addresses.entries.is_empty());
    // The same by a dump.
    monitor.fault(Loss::Resumed).unwrap();
    snapshot_of_addresses(&mut monitor, ADDRESSES_MAX + 1);
    assert!(monitor.addresses.entries.is_empty());
    assert!(refresh_moves(&mut monitor, &reader, 0));
    monitor.fault(Loss::Resumed).unwrap();
    snapshot_of_addresses(&mut monitor, 3);
    assert!(!refresh_moves(&mut monitor, &reader, 0));
}

#[test]
fn a_dump_s_tables_take_only_the_records_it_asked_for() {
    let (mut monitor, _reader, _) = started();
    monitor.fault(Loss::Resumed).unwrap();
    let links = monitor.dump().unwrap();
    let mut datagram = v4_address(links.sequence, 20, 0x80);
    datagram.extend(up_link(links.sequence, 3));
    datagram.extend(done(links.sequence, MULTI));
    monitor.replied(&datagram).unwrap();
    let addresses = monitor.dump().unwrap();
    let mut datagram = up_link(addresses.sequence, 4);
    datagram.extend(v6_address(addresses.sequence, 20, 0x80));
    datagram.extend(done(addresses.sequence, MULTI));
    monitor.replied(&datagram).unwrap();
    let snapshot = monitor.snapshot.as_ref().unwrap();
    assert_eq!(snapshot.needs, Kind::Barrier);
    assert!(snapshot.links.entries.keys().eq([&3]));
    let families: Vec<_> = snapshot
        .addresses
        .entries
        .keys()
        .map(|key| key.family)
        .collect();
    assert_eq!(families, [AF_INET6]);
}

#[test]
fn a_link_or_address_record_before_the_acknowledgement_in_its_datagram_has_the_snapshot_retaken() {
    for record in [
        up_link(0, 2),
        build::link(17, 2, 0, |_| {}),
        v4_address(0, 20, 0x80),
        v4_address(0, 21, 0x80),
    ] {
        let (mut monitor, reader, seen) = started();
        monitor.fault(Loss::Resumed).unwrap();
        let barrier = dump_to_barrier(&mut monitor);
        let mut datagram = record;
        datagram.extend(ack(barrier));
        monitor.notified(&datagram).unwrap();
        assert_eq!(reader.current(), Err(Unavailable));
        assert_eq!((seen[0].snapshots(), seen[0].losses()), (1, 1));
        assert_eq!(monitor.failures, 0);
        assert_eq!(monitor.dump().unwrap().dump, Dump::Links);
    }
}

#[test]
fn a_fault_flagged_on_the_notify_socket_holds_off_the_acknowledgement_it_came_with() {
    for (error, hangup) in [(true, false), (false, true)] {
        let (mut monitor, reader, seen) = started();
        monitor.fault(Loss::Resumed).unwrap();
        let barrier = dump_to_barrier(&mut monitor);
        monitor.flagged(Side::Notify, error, hangup);
        monitor.notified(&ack(barrier)).unwrap();
        assert_eq!(reader.current(), Err(Unavailable));
        assert_eq!((seen[0].snapshots(), seen[0].losses()), (1, 2));
        assert_eq!(seen[0].last_loss(), loss_code(Loss::Failed));
        assert!(monitor.due(Side::Notify).is_none());
        assert!(monitor.must_renew(Side::Notify));
        // The failed receive counts, and the barrier it ended does not.
        assert_eq!(monitor.failures, 1);
        resubscribe(&mut monitor);
        super::answer_snapshot(&mut monitor);
        assert!(reader.current().is_ok());
    }
}

#[test]
fn a_hangup_once_reported_stays_until_a_receive() {
    let (mut monitor, _reader, seen) = started();
    monitor.flagged(Side::Notify, true, true);
    monitor.flagged(Side::Notify, true, false);
    // An overflow would explain an error alone.
    monitor.receive(Side::Notify, Received::Overflow).unwrap();
    assert_eq!(seen[0].last_loss(), loss_code(Loss::Failed));
}

/// What either worker finds to do once the source has stopped.
const STOPPED: Work = Work {
    stopped: true,
    renew: false,
    wanted: None,
    live: None,
};

#[test]
fn a_stopped_source_has_no_socket_to_make_and_no_wait_before_it() {
    let ends: [fn(&mut Monitor); 2] = [Monitor::stop, Monitor::halt];
    for end in ends {
        // An interrupted dump, whose socket is made again after a wait.
        let (mut monitor, _reader, _) = started();
        monitor.fault(Loss::Resumed).unwrap();
        let links = monitor.dump().unwrap();
        monitor.replied(&done(links.sequence, INTERRUPTED)).unwrap();
        assert!(monitor.must_renew(Side::Request) && monitor.must_pause(Side::Request));
        end(&mut monitor);
        assert!(!monitor.must_renew(Side::Request) && !monitor.must_pause(Side::Request));
        assert_eq!(monitor.work(Side::Request), STOPPED);
        let (mut monitor, _reader, _) = started();
        monitor.receive(Side::Notify, Received::Overflow).unwrap();
        assert!(monitor.must_renew(Side::Notify));
        end(&mut monitor);
        assert!(!monitor.must_renew(Side::Notify));
        assert_eq!(monitor.work(Side::Notify), STOPPED);
    }
}

#[test]
fn a_stopped_source_has_no_attempt_no_flag_and_no_work() {
    let ends: [fn(&mut Monitor); 2] = [Monitor::stop, Monitor::halt];
    for end in ends {
        for side in [Side::Notify, Side::Request] {
            let (mut monitor, _reader, _) = started();
            monitor.fault(Loss::Resumed).unwrap();
            if side == Side::Notify {
                dump_to_barrier(&mut monitor);
            } else {
                monitor.dump().unwrap();
            }
            assert!(monitor.due(side).is_some());
            assert_ne!(monitor.work(side), STOPPED);
            monitor.flagged(side, true, false);
            end(&mut monitor);
            assert!(monitor.due(side).is_none(), "{side:?}");
            assert!(!monitor.is_flagged(side));
            assert!(!monitor.is_wanted(side));
            assert_eq!(monitor.work(side), STOPPED, "{side:?}");
            monitor.flagged(side, true, true);
            assert!(!monitor.is_flagged(side));
        }
    }
}

#[test]
fn the_last_socket_instance_and_the_last_attempt_stop_the_source() {
    let (mut monitor, reader, seen) = started();
    monitor.last_instance = u64::MAX - 1;
    monitor.installed(Side::Request).unwrap();
    assert!(reader.current().is_ok());
    assert_eq!(monitor.installed(Side::Request), Err(Stopped));
    assert_eq!(reader.current(), Err(Unavailable));
    assert_eq!(seen[0].stops(), 1);

    let (mut monitor, _reader, seen) = started();
    monitor.fault(Loss::Resumed).unwrap();
    monitor.last_attempt = u64::MAX - 1;
    let links = monitor.dump().unwrap();
    monitor.replied(&done(links.sequence, MULTI)).unwrap();
    assert_eq!(monitor.commit(Side::Request, &now()), Err(Stopped));
    assert!(monitor.is_stopped());
    assert_eq!(seen[0].stops(), 1);
}
