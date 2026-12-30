// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Whole synthetic first-read exchanges and their boundary conditions.

use std::net::{Ipv6Addr, SocketAddr, SocketAddrV6};

use ironafs_rx::acceptor::{Acceptor, BadService, Procedure, Request};
use ironafs_rx::machine::{CallId, DrainRequired};
use ironafs_rx::packet::{Body, DropReason, EncodeRefused, Frame, SendHeader, encode_reply};
use ironafs_rx::{AddrFamily, ConnId, EndpointGeneration, NullClass, Peer, ServiceId};
use ironafs_time::{AwakeInstant, Stamp};

use super::acceptor_script::{
    IDENTITY, QUESTION, Site, ack, clock, machine, question, read, send, send_for, sponsor_at, wire,
};
use super::support::stamp_at;

#[test]
fn ready_overlap_then_lost_ack_and_restart_commit_only_at_attempt() {
    let site = Site::new(1, 1);
    let mut rx = machine();
    let now = clock(0);
    let old = question(0, 3, false);
    let restart = question(4, 1, false);
    read(&mut rx, site, now, &old);
    let ready = rx.ready().unwrap();
    read(&mut rx, site, now, &restart);
    read(&mut rx, site, now, &old);
    assert_eq!(rx.ready(), Some(ready));
    assert_eq!(rx.counts().source(site.peer.0.ip()).unwrap().unmatched, 2);
    let bytes = send(&mut rx, now, true);
    assert_eq!(bytes, wire(0, 3, 1, 4, 1, 1, &[]));
    read(&mut rx, site, now, &restart);
    let bytes = send(&mut rx, now, true);
    assert_eq!(bytes, wire(4, 1, 1, 4, 1, 1, &[]));
    read(&mut rx, site, now, &ack(4, 1, 8, 0));
    assert_eq!(rx.due(), (None, None));
    read(&mut rx, site, now, &restart);
    assert_eq!(rx.counts().dropped(DropReason::StaleCall), 1);
    assert_eq!(rx.ready(), None);
    read(&mut rx, site, now, &question(4, 2, false));
    assert_eq!(send(&mut rx, now, true), wire(4, 2, 1, 4, 1, 2, &[]));
}

#[test]
fn sponsor_is_exact_current_and_selected_by_acceptance_then_order() {
    let site = Site::new(1, 1);
    let mut rx = machine();
    let now = clock(3);
    let q = question(0, 1, false);
    let frame = Frame::decode_routed(&q, site.peer).unwrap();
    let early = site.sponsor(clock(1));
    let late = site.sponsor(clock(2));
    let other = Site {
        connection: ConnId(7),
        call: CallId(7),
        ..site
    };
    for wrong in [
        Site::new(1, 2).sponsor(now),
        Site {
            local: (site.local.0, EndpointGeneration(2)),
            ..site
        }
        .sponsor(now),
        Site::new(2, 1).sponsor(now),
        ironafs_rx::acceptor::Sponsor {
            accepted: None,
            ..early
        },
        site.sponsor(clock(4)),
    ] {
        rx.read(site.local, frame, now, &[wrong]).unwrap();
        assert_eq!(rx.ready(), None);
    }
    rx.read(
        site.local,
        frame,
        now,
        &[other.sponsor(clock(2)), early, late],
    )
    .unwrap();
    let id = rx.ready().unwrap().id;
    assert_eq!(rx.ready().unwrap().sponsor, early.key);
    let mut out = [0x55; 468];
    assert_eq!(rx.prepare(id, now, Some(late), &mut out), Ok(None));
    assert_eq!(out, [0x55; 468]);
    assert_eq!(rx.acceptor_reply_refused(), 1);
    let first = other.sponsor(clock(1));
    rx.read(site.local, frame, now, &[first, early]).unwrap();
    assert_eq!(rx.ready().unwrap().sponsor, first.key);
    send_for(&mut rx, now, first, true);
    let next = question(0, 2, false);
    let frame = Frame::decode_routed(&next, site.peer).unwrap();
    rx.read(site.local, frame, now, &[site.sponsor(clock(0)), first])
        .unwrap();
    rx.sponsor_ended(other.connection, CallId(9), true).unwrap();
    assert_eq!(rx.ready().unwrap().sponsor, first.key);
    rx.sponsor_ended(other.connection, other.call, true)
        .unwrap();
    assert_eq!(rx.ready(), None);
    let succeeding = Site {
        call: CallId(8),
        ..other
    }
    .sponsor(clock(2));
    rx.read(site.local, frame, now, &[early, succeeding])
        .unwrap();
    assert_eq!(rx.ready().unwrap().sponsor, succeeding.key);
    assert_eq!(
        send_for(&mut rx, now, succeeding, true),
        wire(0, 2, 1, 4, 1, 2, &[])
    );
    rx.sponsor_ended(other.connection, succeeding.key.call, false)
        .unwrap();
    read(&mut rx, site, now, &q);
    assert_eq!(send(&mut rx, now, true), wire(0, 1, 1, 4, 1, 1, &[]));
}

#[test]
fn attempt_error_spends_and_commits_and_pending_result_blocks_mutation() {
    let site = Site::new(1, 1);
    let mut rx = machine();
    let now = clock(0);
    read(&mut rx, site, now, &question(0, 1, true));
    let first = rx.ready().unwrap();
    rx.refuse(first.id).unwrap();
    read(&mut rx, site, now, &question(0, 1, true));
    let second = rx.ready().unwrap();
    let mut out = [0; 468];
    assert_eq!(
        rx.prepare(
            first.id,
            now,
            Some(sponsor_at(first.sponsor, now)),
            &mut out
        ),
        Ok(None)
    );
    assert_eq!(
        rx.prepare(
            second.id,
            now,
            Some(sponsor_at(second.sponsor, now)),
            &mut out
        ),
        Ok(Some(468))
    );
    assert_eq!(rx.ready(), None);
    assert_eq!(
        rx.prepare(
            second.id,
            now,
            Some(sponsor_at(second.sponsor, now)),
            &mut out
        ),
        Err(DrainRequired)
    );
    assert!(!rx.sent(first.id, true, now.boot));
    assert_eq!(rx.refuse(second.id), Err(DrainRequired));
    assert_eq!(rx.tick(None), Err(DrainRequired));
    assert_eq!(rx.purge(None), Err(DrainRequired));
    assert_eq!(
        rx.sponsor_ended(site.connection, site.call, false),
        Err(DrainRequired)
    );
    let q = question(0, 1, true);
    assert_eq!(
        rx.read(
            site.local,
            Frame::decode_routed(&q, site.peer).unwrap(),
            now,
            &[]
        ),
        Err(DrainRequired)
    );
    assert!(rx.sent(second.id, false, now.boot));
    assert!(!rx.sent(second.id, true, now.boot));
    read(&mut rx, site, now, &question(0, 2, true));
    assert_eq!(rx.ready(), None);
    assert_eq!(rx.counts().dropped(DropReason::OverloadDropped), 1);
    read(&mut rx, site, clock(1000), &q);
    assert_eq!(rx.counts().dropped(DropReason::StaleCall), 1);
    assert_eq!(rx.ready(), None);
    read(&mut rx, site, clock(1000), &question(0, 2, true));
    assert_eq!(
        send(&mut rx, clock(1000), true),
        wire(0, 2, 1, 4, 1, 2, &IDENTITY)
    );
}

#[test]
fn ack_end_requires_full_plain_cumulative_ack_after_acceptance() {
    let site = Site::new(1, 1);
    let mut rx = machine();
    let now = clock(0);
    read(&mut rx, site, now, &question(0, 1, false));
    let good = ack(0, 1, 8, 0);
    read(&mut rx, site, now, &good);
    assert!(rx.ready().is_some());
    send(&mut rx, now, true);
    for length in [46, 64] {
        read(&mut rx, site, now, &good[..length]);
        assert!(rx.due().1.is_some());
    }
    assert_eq!(rx.counts().dropped(DropReason::AckShort), 2);
    let mut ext = good.clone();
    ext[21] |= 8;
    read(&mut rx, site, now, &ext);
    assert_eq!(rx.counts().dropped(DropReason::AckTrailerCount), 1);
    for wrong in [
        ack(4, 1, 8, 0),
        ack(0, 2, 8, 0),
        ack(0, 1, 7, 0),
        ack(0, 1, 8, 1),
    ] {
        read(&mut rx, site, now, &wrong);
        assert!(rx.due().1.is_some());
    }
    let mut wrong = good.clone();
    wrong[0] ^= 0x80;
    read(&mut rx, site, now, &wrong);
    wrong = good.clone();
    wrong[35] = 1;
    read(&mut rx, site, now, &wrong);
    assert!(rx.due().1.is_some());
    let mut extra = good;
    extra.resize(1444, 0xa5);
    assert_eq!(
        Frame::decode_routed(&[0; 1445], site.peer),
        Err(DropReason::TooLong)
    );
    read(&mut rx, site, now, &extra);
    assert_eq!(rx.due(), (None, None));
}

#[test]
fn initiator_abort_matches_before_body_and_preserves_only_used_numbers() {
    let site = Site::new(1, 1);
    let mut rx = machine();
    let now = clock(0);
    let q = question(0, 1, false);
    let short = wire(0, 1, 4, 1, 0, 0, &[0; 3]);
    let abort = wire(0, 1, 4, 1, 0, 0, &[0xff; 4]);
    assert_eq!(Frame::decode(&abort, site.peer), Err(DropReason::Unmatched));
    let routed = Frame::decode_routed(&abort, site.peer);
    assert!(routed.is_ok(), "{routed:?}");
    let frame = routed.unwrap();
    assert_eq!(frame.decode_body(NullClass), Ok(Body::Abort(-1)));
    assert_eq!(
        Frame::decode_routed(&wire(0, 0, 4, 1, 0, 0, &[]), site.peer),
        Err(DropReason::Unmatched)
    );
    read(&mut rx, site, now, &short);
    assert_eq!(rx.counts().dropped(DropReason::AbortLength), 0);
    read(&mut rx, site, now, &q);
    read(&mut rx, site, now, &short);
    assert_eq!(rx.counts().dropped(DropReason::AbortLength), 1);
    read(&mut rx, site, now, &abort);
    assert_eq!(rx.ready(), None);
    assert_eq!(rx.matched_aborts(), 1);
    read(&mut rx, site, now, &q);
    send(&mut rx, now, true);
    read(&mut rx, site, now, &abort);
    assert_eq!(rx.due(), (None, None));
    assert_eq!(rx.matched_aborts(), 2);
    read(&mut rx, site, now, &q);
    assert_eq!(rx.counts().dropped(DropReason::StaleCall), 1);
}

#[test]
fn invalid_start_at_signed_edge_changes_only_counts() {
    let site = Site::new(1, 1);
    let mut rx = machine();
    let now = clock(0);
    let start = question(0, 0x7fff_ffff, false);
    for (offset, value) in [
        (7, 1),
        (15, 2),
        (21, 1),
        (21, 0x0d),
        (23, 1),
        (27, 2),
        (31, 9),
    ] {
        let mut bad = start.clone();
        bad[offset] = value;
        read(&mut rx, site, now, &bad);
        assert_eq!(rx.ready(), None);
    }
    assert_eq!(rx.counts().dropped(DropReason::BadSecurityIndex), 1);
    assert_eq!(rx.counts().dropped(DropReason::NoService), 2);
    read(&mut rx, site, now, &start[..31]);
    read(&mut rx, site, now, &question(0, 0x8000_0000, false));
    assert_eq!(rx.counts().dropped(DropReason::StaleCall), 1);
    assert_eq!(
        Frame::decode_routed(&wire(0, 0, 1, 5, 1, 0, &QUESTION), site.peer),
        Err(DropReason::BadContext)
    );
    assert_eq!(
        Frame::decode_routed(&wire(0, 0, 3, 1, 0, 0, &[]), site.peer),
        Err(DropReason::UnusedType)
    );
    assert_eq!(
        Frame::decode_routed(&wire(0, 1, 1, 0x25, 1, 0, &QUESTION), site.peer),
        Err(DropReason::Jumbo)
    );
    read(&mut rx, site, now, &start);
    assert_eq!(
        send(&mut rx, now, true),
        wire(0, 0x7fff_ffff, 1, 4, 1, 1, &[])
    );
}

#[test]
fn reply_encoder_preserves_identity_and_refuses_before_writing() {
    let mut out = [0x55; 1445];
    let header = SendHeader {
        epoch: 0x8000_0007,
        connection: 4,
        call: 1,
        serial: 1,
        service: ServiceId(1),
    };
    let site = Site::new(1, 1);
    for (payload, len) in [(&[][..], 28), (&[0x77; 1416][..], 1444)] {
        assert_eq!(encode_reply(header, payload, &mut out), Ok(len));
        let expected = wire(4, 1, 1, 4, 1, 1, payload);
        assert_eq!(&out[..len], expected);
        let frame = Frame::decode(&out[..len], site.peer).unwrap();
        assert_eq!(frame.decode_body(NullClass), Ok(Body::Data(payload)));
    }
    let saved = out;
    for bad in [
        SendHeader { call: 0, ..header },
        SendHeader {
            call: 0x8000_0000,
            ..header
        },
        SendHeader {
            connection: 5,
            ..header
        },
    ] {
        assert_eq!(encode_reply(bad, &[], &mut out), Err(EncodeRefused));
    }
    assert_eq!(
        encode_reply(header, &[0; 1417], &mut out),
        Err(EncodeRefused)
    );
    assert_eq!(
        encode_reply(header, &[], &mut out[..27]),
        Err(EncodeRefused)
    );
    assert_eq!(out, saved);
}

#[test]
fn service_shape_and_wire_send_budget_are_bounded() {
    let site = Site::new(1, 1);
    let now = clock(0);
    for (reply, fits) in [(&[0; 36][..], true), (&[0; 37][..], false)] {
        let procedure = [Procedure {
            request: Request::Exact(&QUESTION),
            reply,
            identity: false,
        }];
        let mut rx = Acceptor::new(ServiceId(1), &procedure).unwrap();
        let mut bad = question(0, 1, false);
        bad[31] ^= 1;
        read(&mut rx, site, now, &bad);
        assert_eq!(rx.ready(), None);
        read(&mut rx, site, now, &question(0, 1, false));
        if fits {
            assert_eq!(send(&mut rx, now, true).len(), 64);
        } else {
            assert_eq!(rx.ready(), None);
            assert_eq!(rx.counts().dropped(DropReason::ReplyRefused), 1);
        }
    }
    for (length, reply, expected) in [
        (48, &IDENTITY[..], Ok(())),
        (49, &IDENTITY[..], Err(BadService)),
        (48, &[0; 441][..], Err(BadService)),
        (3, &[][..], Err(BadService)),
    ] {
        let descriptors = [Procedure {
            request: Request::Word { word: 1, length },
            reply,
            identity: true,
        }];
        assert_eq!(
            Acceptor::new(ServiceId(1), &descriptors).map(|_| ()),
            expected
        );
    }
}

#[test]
fn expiry_and_boot_doubt_have_exact_boundaries() {
    let mut rx = machine();
    let site = Site::new(1, 1);
    let question = question(0, 1, true);
    let mut now = clock(0);
    read(&mut rx, site, now, &question);
    let expiry = clock(60_000);
    let before = Stamp {
        awake: AwakeInstant::from_nanos(59_999_999_999),
        ..expiry
    };
    rx.tick(Some(before)).unwrap();
    assert!(rx.ready().is_some());
    rx.tick(Some(expiry)).unwrap();
    assert_eq!(rx.ready(), None);
    assert_eq!(rx.counts().dropped(DropReason::ReplyExpired), 1);
    let reopened = Site {
        connection: ConnId(site.connection.0 + 1),
        ..site
    };
    read(&mut rx, reopened, clock(60_000), &question);
    assert_eq!(rx.ready().unwrap().sponsor, reopened.sponsor(clock(0)).key);
    rx.tick(None).unwrap();
    assert_eq!(rx.ready(), None);
    read(&mut rx, site, clock(60_100), &question);
    read(&mut rx, site, clock(61_099), &question);
    assert_eq!(rx.ready(), None);
    now = clock(61_100);
    now.doubt.boot = 1;
    read(&mut rx, site, now, &question);
    assert_eq!(rx.ready(), None);
    now = clock(62_099);
    now.doubt.boot = 1;
    read(&mut rx, site, now, &question);
    assert_eq!(rx.ready(), None);
    now = clock(62_100);
    now.doubt.boot = 1;
    read(&mut rx, site, now, &question);
    assert_eq!(send(&mut rx, now, true).len(), 468);
}

#[test]
fn rolling_count_and_identity_limits_survive_port_generation_and_period() {
    let mut rx = machine();
    let first = Site::new(1, 1);
    let q = question(0, 1, true);
    read(&mut rx, first, clock(200), &q);
    send(&mut rx, clock(200), true);
    rx.purge(None).unwrap();
    let rebind = Site {
        local: (first.local.0, EndpointGeneration(9)),
        ..Site::new(1, 2)
    };
    read(&mut rx, rebind, clock(1199), &q);
    assert_eq!(rx.ready(), None);
    read(&mut rx, rebind, clock(1200), &q);
    assert_eq!(send(&mut rx, clock(1200), true).len(), 468);
    for number in 2..=4 {
        read(&mut rx, rebind, clock(1200), &question(0, number, false));
        assert_eq!(send(&mut rx, clock(1200), true).len(), 28);
    }
    read(&mut rx, rebind, clock(2199), &question(0, 5, false));
    assert_eq!(rx.ready(), None);
    read(&mut rx, rebind, clock(2200), &question(0, 5, false));
    assert_eq!(send(&mut rx, clock(2200), true).len(), 28);
}

#[test]
fn global_rate_can_fill_between_start_and_prepare() {
    let mut rx = machine();
    let now = clock(0);
    let q = question(0, 1, true);
    for address in 1..32 {
        read(&mut rx, Site::new(address, 1), now, &q);
        send(&mut rx, now, true);
    }
    read(&mut rx, Site::new(32, 1), now, &q);
    let waiting = Site::new(33, 1);
    read(&mut rx, waiting, now, &q);
    send(&mut rx, now, true);
    let candidate = rx.ready().unwrap();
    let mut bytes = [0; 468];
    assert_eq!(
        rx.prepare(
            candidate.id,
            now,
            Some(sponsor_at(candidate.sponsor, now)),
            &mut bytes
        ),
        Ok(None)
    );
    assert_eq!(rx.ready(), None);
    assert_eq!(rx.counts().dropped(DropReason::OverloadDropped), 1);
    read(&mut rx, waiting, clock(1000), &q);
    assert_eq!(send(&mut rx, clock(1000), true).len(), 468);
}

#[test]
fn slot_caps_release_and_unmatched_source_counts_stay_bounded() {
    let mut rx = machine();
    let now = clock(0);
    let q = question(0, 1, false);
    for address in 1..=256 {
        for port in 1..=16 {
            read(&mut rx, Site::new(address, port), now, &q);
        }
        read(&mut rx, Site::new(address, 17), now, &q);
        assert_eq!(
            rx.counts().dropped(DropReason::OverloadDropped),
            u64::from(address)
        );
    }
    read(&mut rx, Site::new(257, 1), now, &q);
    assert_eq!(rx.counts().dropped(DropReason::OverloadDropped), 257);
    let first = rx.ready().unwrap();
    rx.refuse(first.id).unwrap();
    read(&mut rx, Site::new(257, 1), now, &q);
    assert_eq!(rx.counts().dropped(DropReason::OverloadDropped), 257);
    rx.purge(None).unwrap();
    for address in 1..=257 {
        let site = Site::new(address, 1);
        let frame = Frame::decode_routed(&q, site.peer).unwrap();
        for _ in 0..101 {
            rx.read(site.local, frame, now, &[]).unwrap();
        }
    }
    let row = rx.counts().source(Site::new(256, 1).peer.0.ip()).unwrap();
    assert_eq!((row.unmatched, row.over_rate), (100, 1));
    assert_eq!(rx.counts().dropped(DropReason::Unmatched), 101);
    assert_eq!(rx.ready(), None);
}

#[test]
fn peer_byte_budget_refuses_before_packet_count_is_full() {
    for (regular_length, fits) in [(56, true), (57, false)] {
        let payload = [0x27; 29];
        let descriptors = [
            Procedure {
                request: Request::Exact(&QUESTION),
                reply: &payload[..regular_length - 28],
                identity: false,
            },
            Procedure {
                request: Request::Word {
                    word: 18,
                    length: 4,
                },
                reply: &[],
                identity: false,
            },
            Procedure {
                request: Request::Word {
                    word: 19,
                    length: 4,
                },
                reply: &IDENTITY,
                identity: true,
            },
        ];
        let mut rx = Acceptor::new(ServiceId(1), &descriptors).unwrap();
        let site = Site::new(1, 1);
        let now = clock(1);
        read(&mut rx, site, now, &question(0, 1, true));
        assert_eq!(send(&mut rx, now, true).len(), 468);
        read(&mut rx, site, now, &wire(0, 2, 1, 7, 1, 0, &[0, 0, 0, 18]));
        assert!(rx.ready().is_some());
        assert_eq!(send(&mut rx, now, true).len(), 28);
        read(&mut rx, site, now, &question(0, 3, false));
        if fits {
            assert_eq!(send(&mut rx, now, true).len(), 56);
        } else {
            assert_eq!(rx.ready(), None);
            assert_eq!(rx.counts().dropped(DropReason::OverloadDropped), 1);
            read(&mut rx, site, clock(1001), &question(0, 3, false));
            assert_eq!(send(&mut rx, clock(1001), true).len(), 57);
        }
    }
}

#[test]
fn output_refusal_releases_new_slot_and_preserves_serial_and_spend() {
    let mut rx = machine();
    let site = Site::new(1, 1);
    let now = clock(0);
    for number in 1..=2 {
        let q = question(0, number, false);
        read(&mut rx, site, now, &q);
        let candidate = rx.ready().unwrap();
        let mut short = [0xa5; 27];
        assert_eq!(
            rx.prepare(
                candidate.id,
                now,
                Some(sponsor_at(candidate.sponsor, now)),
                &mut short
            ),
            Ok(None)
        );
        assert_eq!(short, [0xa5; 27]);
        assert_eq!(rx.ready(), None);
        assert_eq!(
            rx.counts().dropped(DropReason::EncodeRefused),
            u64::from(number)
        );
        read(&mut rx, site, now, &q);
        assert_eq!(
            send(&mut rx, now, true),
            wire(0, number, 1, 4, 1, number, &[])
        );
    }
}

#[test]
fn clock_fault_retires_ready_candidate_without_erasing_prior_watermark() {
    let mut rx = machine();
    let site = Site::new(1, 1);
    let now = clock(0);
    read(&mut rx, site, now, &question(0, 1, true));
    send(&mut rx, now, false);
    read(&mut rx, site, now, &question(0, 2, false));
    let queued = rx.ready().unwrap();
    rx.tick(None).unwrap();
    let mut out = [0; 468];
    assert_eq!(
        rx.prepare(
            queued.id,
            clock(10),
            Some(sponsor_at(queued.sponsor, now)),
            &mut out
        ),
        Ok(None)
    );
    assert_eq!(rx.due().0, Some(clock(1010).boot));
    read(&mut rx, site, clock(1010), &question(0, 1, true));
    assert_eq!(rx.counts().dropped(DropReason::StaleCall), 1);
    read(&mut rx, site, clock(1010), &question(0, 2, false));
    assert_eq!(
        send(&mut rx, clock(1010), true),
        wire(0, 2, 1, 4, 1, 2, &[])
    );
}

#[test]
fn exact_request_checks_arguments_and_live_zero_sequence_is_refused() {
    let payload = [0, 0, 0, 17, 0x0a];
    let descriptors = [Procedure {
        request: Request::Exact(&payload),
        reply: &[],
        identity: false,
    }];
    let mut rx = Acceptor::new(ServiceId(1), &descriptors).unwrap();
    let site = Site::new(1, 1);
    let now = clock(0);
    let mut bad = payload;
    bad[4] ^= 1;
    read(&mut rx, site, now, &wire(0, 1, 1, 5, 1, 0, &bad));
    assert_eq!(rx.counts().dropped(DropReason::NoService), 1);
    assert_eq!(rx.ready(), None);
    read(&mut rx, site, now, &wire(0, 1, 1, 5, 1, 0, &payload));
    let ready = rx.ready().unwrap();
    read(&mut rx, site, now, &wire(0, 1, 1, 5, 0, 0, &payload));
    assert_eq!(rx.counts().dropped(DropReason::BadSequence), 1);
    read(&mut rx, site, now, &wire(0, 2, 1, 5, 0, 0, &payload));
    assert_eq!(rx.counts().dropped(DropReason::BadSequence), 1);
    assert_eq!(rx.counts().source(site.peer.0.ip()).unwrap().unmatched, 1);
    assert_eq!(rx.ready(), Some(ready));
}

#[test]
fn wrong_control_endpoint_or_direction_does_not_end_the_reply() {
    let first = Site::new(1, 1);
    let mut rx = machine();
    let now = clock(0);
    read(&mut rx, first, now, &question(0, 1, false));
    send(&mut rx, now, true);
    let mut ack = ack(0, 1, 8, 0);
    read(&mut rx, Site::new(1, 2), now, &ack);
    let second = Site {
        local: (first.local.0, EndpointGeneration(2)),
        ..first
    };
    read(&mut rx, second, now, &ack);
    ack[21] &= !1;
    read(&mut rx, first, now, &ack);
    assert!(rx.due().1.is_some());
    ack[21] |= 1;
    ack[23] = 23;
    ack[27] = 7;
    read(&mut rx, first, now, &ack);
    assert_eq!(rx.counts().security_index_mismatch, 1);
    assert_eq!(rx.counts().service_mismatch, 1);
    assert_eq!(rx.due(), (None, None));
}

#[test]
fn purge_only_drops_slots_on_the_named_local_generation() {
    let mut rx = machine();
    let first = Site::new(1, 1);
    let second = Site {
        local: (first.local.0, EndpointGeneration(2)),
        ..first
    };
    let now = clock(0);
    let q = question(0, 1, false);
    read(&mut rx, first, now, &q);
    read(&mut rx, second, now, &q);
    rx.purge(Some(first.local)).unwrap();
    assert_eq!(rx.ready().unwrap().sponsor.local, second.local);
    send(&mut rx, now, true);
    assert_eq!(rx.ready(), None);
    read(&mut rx, first, now, &q);
    assert_eq!(rx.ready().unwrap().sponsor.local, first.local);
}

#[test]
fn per_address_packet_quota_is_independent_of_byte_quota() {
    let mut rx = machine();
    let site = Site::new(1, 1);
    let now = clock(0);
    for number in 1..=4 {
        read(&mut rx, site, now, &question(0, number, false));
        assert_eq!(send(&mut rx, now, true).len(), 28);
    }
    let fifth = question(0, 5, false);
    read(&mut rx, site, now, &fifth);
    assert_eq!(rx.ready(), None);
    assert_eq!(rx.counts().dropped(DropReason::OverloadDropped), 1);
    read(&mut rx, site, clock(1000), &fifth);
    assert_eq!(send(&mut rx, clock(1000), true).len(), 28);
}

#[test]
fn identity_quota_applies_even_when_two_replies_fit_the_byte_budget() {
    let descriptors = [Procedure {
        request: Request::Exact(&QUESTION),
        reply: &[7],
        identity: true,
    }];
    let mut rx = Acceptor::new(ServiceId(1), &descriptors).unwrap();
    let site = Site::new(1, 1);
    let now = clock(0);
    read(&mut rx, site, now, &question(0, 1, false));
    assert_eq!(send(&mut rx, now, true).len(), 29);
    let second = question(0, 2, false);
    read(&mut rx, site, clock(999), &second);
    assert_eq!(rx.ready(), None);
    assert_eq!(rx.counts().dropped(DropReason::OverloadDropped), 1);
    read(&mut rx, site, clock(1000), &second);
    assert!(rx.ready().is_some());
    assert_eq!(send(&mut rx, clock(1000), true).len(), 29);
}

#[test]
fn a_clock_that_goes_back_ends_calls_and_waits_one_second() {
    for back in [stamp_at(4999, 5000), stamp_at(5000, 4999)] {
        let mut rx = machine();
        let site = Site::new(1, 1);
        let now = stamp_at(5000, 5000);
        read(&mut rx, site, now, &question(0, 1, true));
        send(&mut rx, now, true);
        read(&mut rx, site, now, &question(0, 2, false));
        assert!(rx.ready().is_some());
        rx.tick(Some(back)).unwrap();
        assert_eq!(rx.ready(), None);
        let wait = back.boot.as_nanos() / 1_000_000 + 1000;
        assert_eq!(rx.due(), (Some(clock(wait).boot), None));
        read(
            &mut rx,
            site,
            stamp_at(wait - 1, 5000),
            &question(0, 2, true),
        );
        assert_eq!(rx.ready(), None);
        let after = stamp_at(wait, 5000);
        read(&mut rx, site, after, &question(0, 2, true));
        assert_eq!(send(&mut rx, after, true).len(), 468);
    }
}

#[test]
fn quotas_and_waits_use_boot_time_and_expiry_uses_awake_time() {
    let mut rx = machine();
    let site = Site::new(1, 1);
    read(&mut rx, site, stamp_at(0, 0), &question(0, 1, true));
    send(&mut rx, stamp_at(0, 0), true);
    let asleep = stamp_at(1000, 1);
    read(&mut rx, site, asleep, &question(0, 2, true));
    assert_eq!(send(&mut rx, asleep, true).len(), 468);
    rx.tick(Some(stamp_at(90_000, 60_000))).unwrap();
    assert_eq!(rx.due().1, Some(clock(60_001).awake));
    rx.tick(Some(stamp_at(90_001, 60_001))).unwrap();
    assert_eq!(rx.due().1, None);
    rx.tick(None).unwrap();
    rx.tick(Some(stamp_at(90_002, 60_002))).unwrap();
    read(
        &mut rx,
        site,
        stamp_at(91_002, 60_003),
        &question(0, 3, false),
    );
    assert!(rx.ready().is_some());
}

#[test]
fn ipv6_peers_are_answered_only_on_an_ipv6_socket() {
    let peer = Peer(SocketAddr::V6(SocketAddrV6::new(
        Ipv6Addr::new(0x2001, 0xdb8, 0, 0, 0, 0, 0, 1),
        7000,
        0,
        0,
    )));
    let now = clock(0);
    let first = question(0, 1, false);
    let mut rx = machine();
    let site = Site {
        peer,
        ..Site::new(1, 1)
    };
    read(&mut rx, site, now, &first);
    assert_eq!(rx.ready(), None);
    let site = Site {
        local: (AddrFamily::V6, EndpointGeneration(1)),
        ..site
    };
    read(&mut rx, site, now, &first);
    assert_eq!(send(&mut rx, now, true).len(), 28);
    let mixed = Site {
        local: site.local,
        ..Site::new(1, 1)
    };
    read(&mut rx, mixed, now, &first);
    assert_eq!(rx.ready(), None);
}

fn listed(word: u32, reply: &[u8], identity: bool) -> Procedure<'_> {
    Procedure {
        request: Request::Word { word, length: 4 },
        reply,
        identity,
    }
}

#[test]
fn service_needs_ascending_words_one_exception_and_bounded_storage() {
    let accepts = |list: &[Procedure<'_>]| Acceptor::new(ServiceId(1), list).is_ok();
    assert!(accepts(&[listed(1, &[], true), listed(2, &[], false)]));
    assert!(!accepts(&[listed(2, &[], true), listed(1, &[], false)]));
    assert!(!accepts(&[listed(1, &[], true), listed(1, &[], false)]));
    assert!(!accepts(&[listed(1, &[], true), listed(2, &[], true)]));
    let many: Vec<_> = (0..4000)
        .map(|word| listed(word, &IDENTITY, false))
        .collect();
    assert!(accepts(&many[..1000]));
    assert!(!accepts(&many));
}

#[test]
fn more_sponsors_than_connections_are_refused() {
    let mut rx = machine();
    let site = Site::new(1, 1);
    let now = clock(0);
    let bytes = question(0, 1, false);
    let frame = Frame::decode_routed(&bytes, site.peer).unwrap();
    let sponsors = vec![site.sponsor(now); 4097];
    rx.read(site.local, frame, now, &sponsors).unwrap();
    assert_eq!(rx.ready(), None);
    assert_eq!(rx.counts().dropped(DropReason::OverloadDropped), 1);
    rx.read(site.local, frame, now, &sponsors[..4096]).unwrap();
    assert!(rx.ready().is_some());
}

#[test]
fn a_high_number_is_stale_only_as_a_start_or_on_a_known_identity() {
    let site = Site::new(1, 1);
    let mut rx = machine();
    let now = clock(0);
    let high = |connection, sequence| wire(connection, 0x8000_0000, 1, 5, sequence, 0, &QUESTION);
    let counted = |rx: &Acceptor<'_>| {
        (
            rx.counts().dropped(DropReason::StaleCall),
            rx.counts()
                .source(site.peer.0.ip())
                .map_or(0, |row| row.unmatched),
        )
    };
    read(&mut rx, site, now, &high(0, 2));
    assert_eq!(counted(&rx), (0, 1));
    read(&mut rx, site, now, &high(0, 1));
    assert_eq!(counted(&rx), (1, 1));
    read(&mut rx, site, now, &question(0, 1, false));
    read(&mut rx, site, now, &high(0, 2));
    assert_eq!(counted(&rx), (2, 1));
    send(&mut rx, now, false);
    read(&mut rx, site, now, &high(0, 2));
    assert_eq!(counted(&rx), (3, 1));
    read(&mut rx, site, now, &high(4, 2));
    assert_eq!(counted(&rx), (3, 2));
}

#[test]
fn refused_preparation_leaves_identity_watermark_serial_and_quota_uncommitted() {
    let site = Site::new(1, 1);
    let now = clock(0);
    let mut rx = machine();
    let request = question(0, 1, true);
    for _ in 0..5 {
        read(&mut rx, site, now, &request);
        let ready = rx.ready().unwrap();
        let mut out = [0; 468];
        assert_eq!(
            rx.prepare(
                ready.id,
                now,
                Some(sponsor_at(ready.sponsor, now)),
                &mut out
            ),
            Ok(Some(468))
        );
        assert!(rx.refuse_prepared(ready.id));
        assert_eq!(rx.ready(), None);
    }
    assert_eq!(rx.acceptor_reply_refused(), 5);
    read(&mut rx, site, now, &request);
    assert_eq!(send(&mut rx, now, true), wire(0, 1, 1, 4, 1, 1, &IDENTITY));
}

#[test]
fn global_reply_quota_starts_at_the_attempt() {
    let mut rx = machine();
    let prepared = clock(0);
    let attempted = clock(900);
    let mut out = [0; 468];
    for address in 1..=32 {
        let site = Site::new(address, 1);
        read(&mut rx, site, prepared, &question(0, 1, false));
        let ready = rx.ready().unwrap();
        assert_eq!(
            rx.prepare(ready.id, prepared, Some(site.sponsor(prepared)), &mut out),
            Ok(Some(28))
        );
        assert!(rx.sent(ready.id, false, attempted.boot));
    }
    let site = Site::new(33, 1);
    let q = question(0, 1, false);
    read(&mut rx, site, clock(1899), &q);
    assert_eq!(rx.ready(), None);
    read(&mut rx, site, clock(1900), &q);
    assert_eq!(send(&mut rx, clock(1900), true).len(), 28);
}

#[test]
fn moved_acceptor_keeps_its_safety_charge() {
    let account = ironafs_budget::Account::new(ironafs_budget::PROCESS_BYTES);
    let mut acceptor = Acceptor::new(ServiceId(1), &[])
        .unwrap()
        .with_safety(&account)
        .unwrap();
    let bytes = account.reserved();
    assert!(bytes > 0);
    let moved = core::mem::replace(&mut acceptor, Acceptor::new(ServiceId(1), &[]).unwrap());
    drop(acceptor);
    assert_eq!(account.reserved(), bytes);
    drop(moved);
    assert_eq!(account.reserved(), 0);
}

#[test]
fn acceptor_refuses_second_safety_installation() {
    let account = ironafs_budget::Account::new(ironafs_budget::PROCESS_BYTES);
    let acceptor = Acceptor::new(ServiceId(1), &[])
        .unwrap()
        .with_safety(&account)
        .unwrap();
    assert_eq!(
        acceptor.with_safety(&account).unwrap_err(),
        ironafs_budget::ReserveError::Busy
    );
    assert_eq!(account.reserved(), 0);
}
