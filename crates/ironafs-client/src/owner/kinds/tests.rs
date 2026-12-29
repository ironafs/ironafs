// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Boot-clock bounds for optional work.

use ironafs_time::Clock;

use super::*;
use crate::owner::{calls::check_time, tests::Site};

#[test]
fn f86_f89_kind_window_reserves_request_time_and_checks_both_margins() {
    let site = Site::new();
    let now = site.clock.sample().unwrap();
    let request = |ns| {
        crate::time::deadline_after(&site.clock, ClockKind::Boot, &now, Duration::from_nanos(ns))
            .unwrap()
    };
    let mut owner = site.owner();
    let window = owner
        .fit_kind_window(request(1_750_000_000), now)
        .unwrap()
        .unwrap();
    assert_eq!(
        window.deadline.boot_at().unwrap().instant().as_nanos(),
        750_000_000
    );
    assert_eq!(window.half, Duration::from_millis(375));
    assert!(kind_interval(request(1_499_999_999), now, Duration::ZERO).is_none());
    assert!(kind_interval(request(1_500_000_000), now, Duration::from_millis(501)).is_none());
    assert!(kind_interval(request(999_999_999), now, Duration::ZERO).is_none());

    let minimum = owner
        .fit_kind_window(request(1_500_000_000), now)
        .unwrap()
        .unwrap();
    site.advance(Duration::from_millis(250));
    assert_eq!(
        check_time(minimum.deadline, site.clock.sample().unwrap(), minimum.half),
        Ok(())
    );
    site.advance(Duration::from_nanos(1));
    assert_eq!(
        check_time(minimum.deadline, site.clock.sample().unwrap(), minimum.half),
        Err(ironafs_rx::NotSentCause::Deadline)
    );

    let odd = owner
        .fit_kind_window(request(1_750_000_002), site.clock.sample().unwrap())
        .unwrap()
        .unwrap();
    assert_eq!(odd.half, Duration::from_nanos(250_000_001));
}

#[test]
fn f89_overflow_building_one_second_from_the_fit_refuses_kinds() {
    let clock = ironafs_test_support::SeededClock::starting_at(
        BootInstant::from_nanos(u64::MAX - 1),
        ironafs_time::AwakeInstant::from_nanos(0),
        ironafs_time::WallTime::UNIX_EPOCH,
    );
    let now = clock.sample().unwrap();
    let request =
        crate::time::deadline_after(&clock, ClockKind::Boot, &now, Duration::from_nanos(1))
            .unwrap();
    assert!(kind_interval(request, now, Duration::ZERO).is_none());
}

use std::sync::Arc;

use ironafs_proto::{Uniquifier, Vnode, VolumeId};
use ironafs_rx::{
    ConnId, ReplyEvidence,
    machine::Input,
    packet::{HEADER_SIZE, Header, PACKET_MAX, SendHeader, encode_reply, encode_request},
};
use ironafs_test_support::{Flag, wire};
use ironafs_time::ClockKind;

use crate::{
    Close, Received,
    owner::{
        Admission,
        tests::{Socket, open},
    },
};

const FID: FileId = FileId {
    volume: VolumeId(19),
    vnode: Vnode(4),
    uniquifier: Uniquifier(12),
};

fn one_reply() -> Vec<u8> {
    let mixed = wire::fixture(include_str!(
        "../../../../ironafs-proto/tests/fixtures/fs/fs-inline-bulk-mixed.reply.hex"
    ));
    [
        1_u32.to_be_bytes().as_slice(),
        &mixed[4..88],
        &1_u32.to_be_bytes(),
        &mixed[260..272],
        &mixed[296..320],
    ]
    .concat()
}

fn setup(site: &Site) -> (Owner<'_, Socket>, ConnId) {
    let mut owner = site.owner();
    let connection = open(&mut owner, Server::File);
    assert!(owner.admission == Admission::Open);
    (owner, connection)
}

#[track_caller]
fn queue_kind(owner: &mut Owner<'_, Socket>, site: &Site, connection: ConnId, cancel: WatchRef) {
    let ids = [FID];
    let request = InlineBulkStatus::new(&ids).unwrap();
    let bytes = request.encode().unwrap();
    let mut call = site.read(connection, Server::File, SECOND);
    call.bytes = &bytes;
    call.request_cap = bytes.len();
    call.reply_cap = request.reply_cap();
    call.cancel = cancel;
    owner
        .begin_call(
            call,
            Some(KindHandOff {
                half: Duration::from_millis(500),
                fence: (owner.count, owner.period),
            }),
        )
        .unwrap();
}

#[track_caller]
fn stage_reply(owner: &mut Owner<'_, Socket>, body: &[u8]) {
    let raw = owner.io.0.last().unwrap();
    let header = Header::decode(raw.first_chunk::<HEADER_SIZE>().unwrap()).unwrap();
    let call = owner.active.as_ref().unwrap();
    let wire = call.link.wire;
    let mut packet = [0; PACKET_MAX];
    let len = encode_reply(
        SendHeader {
            epoch: header.epoch,
            connection: header.connection,
            call: header.call,
            serial: 9,
            service: header.service,
        },
        body,
        &mut packet,
    )
    .unwrap();
    let now = owner.clock.sample().unwrap();
    owner.step(
        Input::Read {
            local: wire.local,
            peer: wire.peer,
            bytes: &packet[..len],
        },
        Some(now),
    );
}

#[track_caller]
fn take(owner: &mut Owner<'_, Socket>) -> Batch {
    owner
        .take_kind_batch(&InlineBulkStatus::new(&[FID]).unwrap())
        .unwrap()
}

#[test]
fn f74_completed_bad_frames_send_ack_before_deferred_retirement() {
    for fault in [
        "status-count",
        "callback-count",
        "short",
        "trailing",
        "rx-cap",
        "rx-protocol",
    ] {
        let site = Site::new();
        let (mut owner, connection) = setup(&site);
        queue_kind(&mut owner, &site, connection, Arc::new(Flag::default()));
        owner.turn();
        let mut body = one_reply();
        match fault {
            "status-count" => body[3] = 2,
            "callback-count" => body[91] = 2,
            "short" => {
                body.pop();
            }
            "rx-cap" => body.push(0),
            _ => {}
        }
        if fault == "rx-protocol" {
            let id = owner.active.as_ref().unwrap().id;
            let now = site.clock.sample().unwrap();
            owner.stage(
                Some((id, Outcome::Failed(Failure::ProtocolViolation, true))),
                Some(now),
            );
        } else {
            stage_reply(&mut owner, &body);
        }
        if fault == "rx-cap" {
            assert!(matches!(
                owner.active.as_ref().unwrap().outcome,
                Some(Outcome::Failed(Failure::ReplyTooLarge, true))
            ));
        }
        if fault == "trailing" {
            let Some(Outcome::Completed(reply)) = &mut owner.active.as_mut().unwrap().outcome
            else {
                panic!("expected staged completion");
            };
            reply.bytes.push(0);
        }
        assert!(matches!(take(&mut owner), Batch::Stop), "{fault}");
        assert_eq!(
            owner.io.0.len(),
            if fault.starts_with("rx-") { 1 } else { 2 },
            "{fault}"
        );
        assert_eq!(owner.deferred_file_retirement, Some(connection), "{fault}");
        let key = owner.links[&connection].into();
        assert!(
            owner
                .kind_records
                .skips(key, site.clock.sample().unwrap().boot),
            "{fault}"
        );
        assert!(owner.machine.is_open(connection));
        owner.settle_crossing();
        assert!(!owner.machine.is_open(connection));
    }
}

#[test]
fn f77_silence_records_expire_are_keyed_and_use_lru() {
    let site = Site::new();
    let (owner, connection) = setup(&site);
    let key = RecordKey::from(owner.links[&connection]);
    let mut other = key;
    other.peer.0.set_port(7001);
    let mut records = KindRecords::default();
    let zero = BootInstant::from_nanos(0);
    let tick = BootInstant::from_nanos(1);
    let expiry = zero.checked_add(RECORD_TTL).unwrap();
    records.record(key, KindFailure::Silence, zero);
    assert!(!records.skips(key, zero));
    records.record(key, KindFailure::Silence, expiry);
    assert!(!records.skips(key, expiry));
    records.record(key, KindFailure::Silence, expiry);
    assert!(records.skips(key, expiry));
    assert!(!records.skips(other, expiry));
    assert!(!records.skips(key, expiry.checked_add(RECORD_TTL).unwrap()));
    records.record(key, KindFailure::Skip, tick);
    assert!(records.skips(key, tick));
    for port in 1..=64 {
        other.peer.0.set_port(port);
        records.record(other, KindFailure::Skip, tick);
    }
    assert_eq!(records.0.len(), 64);
    assert!(!records.skips(key, tick));
}

#[test]
fn f78_late_completion_checks_framing_without_taking_hints() {
    for fault in [None, Some(3), Some(91), Some(127)] {
        let site = Site::new();
        let (mut owner, connection) = setup(&site);
        let key = owner.links[&connection].into();
        queue_kind(&mut owner, &site, connection, Arc::new(Flag::default()));
        owner.turn();
        site.advance(Duration::from_millis(999));
        let mut body = one_reply();
        match fault {
            Some(127) => {
                body.pop();
            }
            Some(offset) => body[offset] = 2,
            None => {}
        }
        stage_reply(&mut owner, &body);
        site.advance(Duration::from_millis(1));
        let batch = take(&mut owner);
        assert_eq!(owner.io.0.len(), 2);
        assert_eq!(matches!(batch, Batch::Late), fault.is_none());
        assert_eq!(owner.deferred_file_retirement, fault.map(|_| connection));
        assert_eq!(
            owner
                .kind_records
                .skips(key, site.clock.sample().unwrap().boot),
            fault.is_some()
        );
    }
}

#[test]
fn f77_f78_settled_unknown_procedure_skips_but_discarded_abort_does_not() {
    for (code, late) in [(-455, false), (-455, true), (101, false)] {
        let site = Site::new();
        let (mut owner, connection) = setup(&site);
        let key = owner.links[&connection].into();
        let now = site.clock.sample().unwrap();
        owner
            .kind_records
            .record(key, KindFailure::Silence, now.boot);
        queue_kind(&mut owner, &site, connection, Arc::new(Flag::default()));
        owner.turn();
        stage_reply(&mut owner, &one_reply());
        let call = owner.active.as_mut().unwrap();
        let Some(Outcome::Completed(reply)) = call.outcome.take() else {
            panic!("expected reply evidence")
        };
        let evidence: ReplyEvidence = reply.via;
        call.outcome = Some(Outcome::Aborted(code, evidence));
        if late {
            site.advance(SECOND);
        }
        assert!(matches!(take(&mut owner), Batch::Stop));
        assert_eq!(owner.deferred_file_retirement, None);
        let record = owner
            .kind_records
            .take_live(key, site.clock.sample().unwrap().boot)
            .unwrap();
        assert_eq!(
            record.failure,
            if code == -455 && !late {
                KindFailure::Skip
            } else {
                KindFailure::Silence
            }
        );
    }
}

#[test]
fn f88_local_ends_do_not_record_a_kind_failure() {
    for cause in ["cancel", "clock", "doubt", "close", "policy", "admission"] {
        let site = Site::new();
        let (mut owner, connection) = setup(&site);
        let cancel = Arc::new(Flag::default());
        queue_kind(&mut owner, &site, connection, cancel.clone());
        owner.turn();
        assert!(owner.active.as_ref().unwrap().handed);
        match cause {
            "cancel" => cancel.fire(),
            "clock" => site.clock.set_failing(ClockKind::Boot, true),
            "doubt" => {
                site.advance(Duration::from_millis(1));
                let _ = site.clock.sample().unwrap();
                site.clock
                    .regress(ClockKind::Boot, Duration::from_millis(1))
                    .unwrap();
            }
            "close" => owner.close(Close::Connection(connection)),
            "policy" => owner.close(Close::Policy(None)),
            "admission" => {
                owner.admission = Admission::Closed;
                site.advance(SECOND);
            }
            _ => panic!("unexpected fixture cause: {cause}"),
        }
        owner.turn();
        assert!(
            owner
                .active
                .as_ref()
                .is_some_and(|call| call.outcome.is_some()),
            "{cause}: no staged end"
        );
        assert!(matches!(take(&mut owner), Batch::Local(_)), "{cause}");
        assert!(owner.kind_records.0.is_empty(), "{cause}");
        assert_eq!(owner.deferred_file_retirement, None, "{cause}");
    }
}

#[test]
fn f88_lost_permit_does_not_record_silence() {
    let site = Site::new();
    let (mut owner, connection) = setup(&site);
    queue_kind(&mut owner, &site, connection, Arc::new(Flag::default()));
    owner.turn();
    assert!(owner.active.as_ref().unwrap().handed);

    // Invalidate the handed call's permit without changing policy or admission.
    let link = owner.links.get_mut(&connection).unwrap();
    link.wire.permit += 1;
    assert!(owner.admission == Admission::Open);
    assert!(owner.machine.is_open(connection));
    site.advance(SECOND);
    owner.turn();

    assert!(
        owner.kind_records.0.is_empty(),
        "permit loss recorded a kind failure"
    );
    assert_eq!(owner.deferred_file_retirement, None);
    assert!(matches!(
        take(&mut owner),
        Batch::Local(NotSentCause::Closed)
    ));
}

#[test]
fn f84_f90_child_packet_in_last_drain_crosses_the_page_ticket() {
    for control in [false, true] {
        let site = Site::new();
        let (mut owner, connection) = setup(&site);
        let cancel = Arc::new(Flag::default());
        let wire = owner.links[&connection].wire;
        let mut incoming = [0; PACKET_MAX];
        let len = encode_request(
            SendHeader {
                epoch: 2,
                connection: 4,
                call: 1,
                serial: 1,
                service: wire.service,
            },
            &204_u32.to_be_bytes(),
            &mut incoming,
        )
        .unwrap();
        let queue = |owner: &mut Owner<'_, Socket>| {
            owner.io.1 = Some(Received {
                local: wire.local,
                peer: wire.peer,
                len,
                cut: false,
            });
            owner.io.2 = incoming[..len].to_vec();
        };
        if control {
            queue(&mut owner);
            owner.drain(&[], cancel.as_ref(), None).unwrap();
        }
        queue_kind(&mut owner, &site, connection, cancel.clone());
        owner.turn();
        let ticket = owner.active.as_ref().unwrap().ticket.clone().unwrap();
        stage_reply(&mut owner, &one_reply());
        assert!(matches!(take(&mut owner), Batch::Accepted(_)));
        if !control {
            queue(&mut owner);
        }
        let expected = if control {
            Ok(())
        } else {
            Err(PublishError::Stale)
        };
        assert_eq!(
            owner.drain(core::slice::from_ref(&ticket), cancel.as_ref(), None),
            expected
        );
        if !control {
            let sends = owner.io.0.len();
            let request = site
                .read(connection, Server::File, Duration::from_secs(20))
                .deadline;
            let cancel: WatchRef = cancel;
            assert_eq!(
                owner.page_kinds(&[FID], &[ticket], request, &cancel).0,
                [None]
            );
            assert_eq!(owner.io.0.len(), sends);
        }
    }
}

#[test]
fn f86_f90_first_handoff_refuses_crossed_or_out_of_window_requests() {
    for (cross, advance, sends) in [
        (false, 500_000_000, 1),
        (false, 500_000_001, 0),
        (true, 0, 0),
    ] {
        let site = Site::new();
        let (mut owner, connection) = setup(&site);
        queue_kind(&mut owner, &site, connection, Arc::new(Flag::default()));
        site.advance(Duration::from_nanos(advance));
        if cross {
            owner.count += 1;
        }
        owner.turn();
        assert_eq!(owner.io.0.len(), sends, "cross {cross}, time {advance}");
        if sends == 0 {
            assert!(matches!(take(&mut owner), Batch::Stop));
            assert_eq!(owner.deferred_file_retirement, None);
            assert!(owner.kind_records.0.is_empty());
        }
    }
}

#[test]
fn f74_f78_deferred_retirement_refuses_ready_completion_ack() {
    let site = Site::new();
    let (mut owner, connection) = setup(&site);
    queue_kind(&mut owner, &site, connection, Arc::new(Flag::default()));
    owner.turn();
    stage_reply(&mut owner, &one_reply());
    assert!(matches!(
        owner.active.as_ref().unwrap().outcome,
        Some(Outcome::Completed(_))
    ));
    let now = site.clock.sample().unwrap();
    let link = owner.links[&connection];
    owner.defer_kind_failure(link, KindFailure::Silence, Some(now));
    owner.drain_sends();
    assert_eq!(owner.io.0.len(), 1);
    assert!(owner.machine.is_open(connection));
}

#[test]
fn f86_would_block_retry_rechecks_half_interval_without_handoff() {
    use ironafs_rx::machine::{RequestResult, SendResult};
    let site = Site::new();
    let (mut owner, connection) = setup(&site);
    queue_kind(&mut owner, &site, connection, Arc::new(Flag::default()));
    site.advance(Duration::from_millis(499));
    let now = site.clock.sample().unwrap();
    let mut packet = [0; PACKET_MAX];
    let send = owner.machine.next_send(&mut packet, &mut |_| {}).unwrap();
    assert!(owner.machine.sent(
        send.id,
        SendResult::Request(RequestResult::Blocked(Some(now.awake))),
        &mut |_| {}
    ));
    assert!(!owner.active.as_ref().unwrap().handed);
    site.advance(Duration::from_millis(1) + Duration::from_nanos(1));
    let now = site.clock.sample().unwrap();
    owner.step(Input::Writable, Some(now));
    owner.turn();
    assert!(matches!(take(&mut owner), Batch::Stop));
    assert_eq!(owner.io.0, [] as [Vec<u8>; 0]);
    assert_eq!(owner.deferred_file_retirement, None);
    assert_eq!(owner.kind_records.0.len(), 0);
}
