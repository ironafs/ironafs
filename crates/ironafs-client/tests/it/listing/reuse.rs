// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Sequential reads, connection retirement and the receive boundary.

use std::io::ErrorKind as IoError;

use ironafs_client::{CallError, LocationEvidence};
use ironafs_proto::{FileId, Uniquifier, Vnode, VolumeId};
use ironafs_rx::{NullClass, RpcError, ServiceId};

use super::{
    fixture::{VOLUME, queue_body, suspect},
    *,
};
use crate::script::peer;

fn queue_read(frames: &Frames, script: &Script, location: (u32, u32), file: (u32, u32)) {
    for step in 0..4 {
        let (address, service, _) = endpoint(step);
        let (connection, first) = if step < 2 { location } else { file };
        let call = first + u32::try_from(step % 2).unwrap();
        frames.queue_from(script, step, call, (address, service, connection));
    }
}

fn routes(script: &Script) -> Vec<(Peer, u32, u32)> {
    requests_on_wire(script)
        .into_iter()
        .map(|(bytes, peer)| {
            (
                peer,
                u32::from_be_bytes(bytes[4..8].try_into().unwrap()),
                u32::from_be_bytes(bytes[8..12].try_into().unwrap()),
            )
        })
        .collect()
}

#[test]
fn consecutive_reads_reuse_both_connections_and_drop_a_late_reply() {
    let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), driver());
    let mut owner = owner(&time, &draw, &cell, script.clone());
    let frames = Frames::new(0);
    let request = inputs(&time, &frames, Arc::new(Flag::default()));
    queue_read(&frames, &script, (4, 1), (8, 1));
    assert_eq!(owner.list_root(&request), Ok(names()));
    script.would_block();
    // This is the first read while the second request's entry call is live.
    queue_body(&script, 1, endpoint(0), b"not the new entry");
    queue_read(&frames, &script, (4, 3), (8, 3));
    assert_eq!(owner.list_root(&request), Ok(names()));
    assert_eq!(draw.calls(), 2);
    assert_eq!(
        routes(&script),
        [
            (endpoint(0).0, 4, 1),
            (endpoint(0).0, 4, 2),
            (peer(), 8, 1),
            (peer(), 8, 2),
            (endpoint(0).0, 4, 3),
            (endpoint(0).0, 4, 4),
            (peer(), 8, 3),
            (peer(), 8, 4),
        ]
    );
}

#[test]
fn matched_aborts_keep_the_connection_regardless_of_code() {
    for code in [-1_i32, -5, 424_242] {
        for step in 0..4 {
            let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), driver());
            let mut owner = owner(&time, &draw, &cell, script.clone());
            let frames = Frames::new(0);
            let request = inputs(&time, &frames, Arc::new(Flag::default()));
            for (before, call) in CALLS.into_iter().enumerate().take(step) {
                frames.queue(&script, before, call);
            }
            let (address, service, connection) = endpoint(step);
            script.read_at(
                address,
                LOCAL,
                false,
                packet(
                    [42, connection, CALLS[step], 0, 6],
                    4,
                    0,
                    service,
                    &code.to_be_bytes(),
                ),
            );
            assert_eq!(
                owner.list_root(&request),
                Err(protocol(step, ErrorKind::Aborted, "outcome"))
            );
            script.would_block();
            let loc_calls = [2, 3, 3, 3][step];
            let file_calls = [1, 1, 2, 3][step];
            queue_read(&frames, &script, (4, loc_calls), (8, file_calls));
            assert_eq!(
                owner.list_root(&request),
                Ok(names()),
                "{code} at step {step}"
            );
            assert_eq!(draw.calls(), 2);
            assert_eq!(
                &routes(&script)[step + 1..],
                &[
                    (endpoint(0).0, 4, loc_calls),
                    (endpoint(0).0, 4, loc_calls + 1),
                    (peer(), 8, file_calls),
                    (peer(), 8, file_calls + 1),
                ]
            );
        }
    }
}

#[test]
fn invalid_and_unanswered_calls_replace_only_their_connection() {
    for step in 0..4 {
        let good = Frames::new(0);
        for cause in [
            None,
            Some(NoReplyCause::PeerLost),
            Some(NoReplyCause::Deadline),
            Some(NoReplyCause::ClockFailed),
            Some(NoReplyCause::ReplyTooLarge),
        ] {
            let (time, draw, cell, script) = (Rc::new(Time::new()), Draw::new(), cell(), driver());
            let mut owner = owner(&time, &draw, &cell, script.clone());
            let request = inputs(&time, &good, Arc::new(Flag::default()));
            queue_read(&good, &script, (4, 1), (8, 1));
            assert_eq!(owner.list_root(&request), Ok(names()));
            script.would_block();
            for (before, call) in CALLS.into_iter().enumerate().take(step) {
                good.queue(&script, before, call + 2);
            }
            let failed_call = CALLS[step] + 2;
            match cause {
                None => queue_body(&script, failed_call, endpoint(step), &[0]),
                Some(NoReplyCause::PeerLost) => (),
                Some(NoReplyCause::Deadline | NoReplyCause::ClockFailed) => {
                    let clock = time.clone();
                    script.after_queued_reads(move || {
                        if cause == Some(NoReplyCause::Deadline) {
                            clock.advance(Duration::from_secs(120));
                        } else {
                            clock.samples([None]);
                        }
                    });
                    good.queue(&script, step, failed_call);
                }
                Some(NoReplyCause::ReplyTooLarge) => {
                    let cap = [4096, 2048, 1024, 4096][step];
                    queue_body(&script, failed_call, endpoint(step), &vec![0; cap + 1]);
                }
                other => panic!("unexpected test case {other:?}"),
            }
            let error = owner.list_root(&request).unwrap_err();
            assert_eq!(
                error,
                cause.map_or_else(
                    || protocol(step, ErrorKind::ReplyInvalid, "reply"),
                    |cause| ListingError::NoReply(PROCEDURES[step], cause)
                ),
            );
            script.would_block();
            if step < 2 {
                queue_read(&good, &script, (12, 1), (8, 3));
            } else {
                queue_read(&good, &script, (4, 5), (12, 1));
            }
            let after = inputs(&time, &good, Arc::new(Flag::default()));
            assert_eq!(
                owner.list_root(&after),
                Ok(names()),
                "step {step}, cause={cause:?}"
            );
            assert_eq!(draw.calls(), 3);
            assert_eq!(routes(&script)[step + 5].1, if step < 2 { 12 } else { 4 });
            assert_eq!(routes(&script)[step + 7].1, if step < 2 { 8 } else { 12 });
        }
    }
}

#[test]
fn foreign_destinations_never_reach_the_transport_for_any_call() {
    let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), Script::default());
    let foreign = Peer((Ipv4Addr::new(192, 0, 2, 99), 7003).into());
    script.allow_peer(foreign);
    let allowed = [peer()];
    let mut owner = owner(&time, &draw, &cell, script.clone()).with_allowed_endpoints(&allowed);
    let frames = Frames::new(0);
    for (step, server, service) in [
        (0, Server::Location, 52),
        (1, Server::Location, 52),
        (2, Server::File, 1),
    ] {
        let connection = owner
            .open(server, foreign, ServiceId(service), &NullClass)
            .unwrap();
        let mut read = call(connection, time.deadline(), None);
        read.server = server;
        read.bytes = &frames.requests[step];
        read.request_cap = frames.requests[step].len();
        let refusal = owner.fetch(read).unwrap_err();
        assert_eq!(script.writes(), [] as [Vec<u8>; 0]);
        assert_eq!(
            refusal,
            CallError::Rpc(RpcError::NotSent(NotSentCause::Admission))
        );
    }
    let permitted = open(&mut owner, Server::File);
    let payload = packet([42, 16, 1, 1, 1], 1, 4, 1, b"ok");
    script.read(payload);
    assert_eq!(
        owner
            .fetch(call(permitted, time.deadline(), None))
            .unwrap()
            .reply
            .bytes,
        b"ok"
    );
}

#[test]
fn last_identity_opens_and_the_next_open_reports_exhaustion() {
    let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), driver());
    let mut owner = owner(&time, &draw, &cell, script.clone());
    for _ in 1..4_096 {
        let connection = open(&mut owner, Server::Location);
        owner.close(Close::Connection(connection));
    }
    let frames = Frames::new(0);
    for (step, call) in CALLS.into_iter().enumerate().take(2) {
        let (peer, service, _) = endpoint(step);
        frames.queue_from(&script, step, call, (peer, service, 16_384));
    }
    assert_eq!(
        owner.list_root(&inputs(&time, &frames, Arc::new(Flag::default()))),
        Err(ListingError::IdentityExhausted(Procedure::FetchStatus))
    );
    assert_eq!(
        routes(&script),
        [(endpoint(0).0, 16_384, 1), (endpoint(0).0, 16_384, 2)]
    );
    assert_eq!(draw.calls(), 4_096);
    assert_eq!(owner.outgoing_counts().bound, 1);
}

#[test]
fn waiting_break_is_counted_before_the_first_send_and_cannot_cross_new_tickets() {
    let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), driver());
    let mut owner = owner(&time, &draw, &cell, script.clone());
    let frames = Frames::new(0);
    let request = inputs(&time, &frames, Arc::new(Flag::default()));
    queue_read(&frames, &script, (4, 1), (8, 1));
    assert_eq!(owner.list_root(&request), Ok(names()));
    script.read(suspect());
    script.would_block();
    queue_read(&frames, &script, (4, 3), (8, 3));
    let sent = script.writes().len();
    let wire = script.clone();
    script.during_next_send(move || {
        assert_eq!(wire.writes().len(), sent);
        assert_eq!(
            wire.unread(),
            5,
            "the break and the first drain belong before hand-off"
        );
    });
    assert_eq!(owner.list_root(&request), Ok(names()));
    assert_eq!(owner.suspect_count(), 1);
    assert!(!script.writes().iter().any(|packet| packet[21] == 4));
}

fn fill_drain(script: &Script, count: usize, pattern: usize) {
    for index in 0..count {
        if pattern == 1 || (pattern == 2 && index % 2 == 0) {
            script.receive_error(IoError::ConnectionRefused);
        } else {
            script.read(callback(1));
        }
    }
}

#[test]
fn both_drains_stop_at_the_budget_and_deadline_wins_in_the_same_batch() {
    for first in [true, false] {
        for (n, expire, pattern) in [
            (1_023, false, 0),
            (1_024, false, 0),
            (1_025, false, 0),
            (1_024, false, 1),
            (1_025, false, 2),
            (1_025, true, 2),
        ] {
            let (time, draw, cell, script) =
                (Rc::new(Time::new()), Draw::new(), cell(), Script::default());
            script.allow_peer(endpoint(0).0);
            let mut owner = owner(&time, &draw, &cell, script.clone());
            let frames = Frames::new(0);
            let request = inputs(&time, &frames, Arc::new(Flag::default()));
            if !first {
                script.would_block();
                queue_read(&frames, &script, (4, 1), (8, 1));
            }
            if expire {
                let clock = time.clone();
                script.before_read(script.unread() + 1_024, move || {
                    clock.advance(Duration::from_secs(120));
                });
            }
            fill_drain(&script, n, pattern);
            if first && n < 1_024 {
                script.would_block();
                queue_read(&frames, &script, (4, 1), (8, 1));
            }
            let expected = if expire && first {
                Err(ListingError::NotSent(
                    Procedure::GetEntryByName,
                    NotSentCause::Deadline,
                ))
            } else if expire {
                Err(ListingError::Publish(PublishError::Refused(
                    NotSentCause::Deadline,
                )))
            } else if n >= 1_024 {
                Err(ListingError::Publish(PublishError::Stale))
            } else {
                Ok(names())
            };
            assert_eq!(
                owner.list_root(&request),
                expected,
                "{first} {n} {expire} {pattern}"
            );
            assert_eq!(script.unread(), n.saturating_sub(1_024));
            assert_eq!(
                routes(&script).len(),
                if first && n >= 1_024 { 0 } else { 4 }
            );
        }
    }
}

#[test]
fn drain_checks_after_receive_64_and_before_receive_65() {
    for first in [true, false] {
        for expire_at in [64, 65] {
            let (time, draw, cell, script) =
                (Rc::new(Time::new()), Draw::new(), cell(), Script::default());
            script.allow_peer(endpoint(0).0);
            let mut owner = owner(&time, &draw, &cell, script.clone());
            let frames = Frames::new(0);
            let request = inputs(&time, &frames, Arc::new(Flag::default()));
            if !first {
                script.would_block();
                queue_read(&frames, &script, (4, 1), (8, 1));
            }
            let clock = time.clone();
            script.before_read(script.unread() + expire_at, move || {
                clock.advance(Duration::from_secs(120));
            });
            fill_drain(&script, 129, 0);
            let expected = if first {
                ListingError::NotSent(Procedure::GetEntryByName, NotSentCause::Deadline)
            } else {
                ListingError::Publish(PublishError::Refused(NotSentCause::Deadline))
            };
            assert_eq!(owner.list_root(&request), Err(expected));
            assert_eq!(script.unread(), if expire_at == 64 { 65 } else { 1 });
        }
    }
}

#[test]
fn decoded_entry_evidence_survives_an_unusable_site_or_address() {
    const RO: u32 = 0x2000_0010;
    for (qualified, no_id, bad_address) in [
        (true, true, false),
        (false, false, false),
        (true, false, true),
    ] {
        let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), driver());
        let mut owner = owner(&time, &draw, &cell, script.clone());
        let mut frames = Frames::new(0);
        patch(&mut frames.replies[0], 996, RO);
        if no_id {
            patch(&mut frames.replies[0], 992, 0);
        }
        if !qualified {
            patch(&mut frames.replies[0], 1008, 0x5000);
        }
        frames.queue(&script, 0, 1);
        if bad_address {
            frames.replies[1][0] ^= 1;
            frames.queue(&script, 1, 2);
        }
        let fid = FileId {
            volume: VolumeId(VOLUME),
            vnode: Vnode(1),
            uniquifier: Uniquifier(1),
        };
        let failure = owner
            .status_by_id(&inputs(&time, &frames, Arc::new(Flag::default())), fid)
            .unwrap_err();
        let evidence = failure.evidence.unwrap();
        assert_eq!(
            evidence,
            LocationEvidence {
                read_write_id: (!no_id).then_some(VolumeId(VOLUME)),
                read_only_id: Some(VolumeId(RO)),
                server: qualified.then_some(super::fixture::SERVER),
            }
        );
        assert_eq!(routes(&script).len(), if bad_address { 2 } else { 1 });
    }
}

#[test]
fn cancelled_handed_call_retires_and_the_late_status_cannot_supply_the_next_read() {
    let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), driver());
    let mut owner = owner(&time, &draw, &cell, script.clone());
    let frames = Frames::new(0);
    let cancel = Arc::new(Flag::default());
    let request = inputs(&time, &frames, cancel.clone());
    frames.queue(&script, 0, 1);
    frames.queue(&script, 1, 2);
    // The fileserver request has already left when this read fires the cancel.
    script.before_read(4, move || cancel.fire());
    assert_eq!(
        owner.list_root(&request),
        Err(ListingError::NoReply(
            Procedure::FetchStatus,
            NoReplyCause::Cancelled
        ))
    );
    script.would_block();
    frames.queue(&script, 0, 3);
    frames.queue(&script, 1, 4);
    queue_body(&script, 1, endpoint(2), b"cancelled reply");
    frames.queue_from(&script, 2, 1, (peer(), 1, 12));
    frames.queue_from(&script, 3, 2, (peer(), 1, 12));
    let after = inputs(&time, &frames, Arc::new(Flag::default()));
    assert_eq!(owner.list_root(&after), Ok(names()));
    assert_eq!(
        &routes(&script)[3..],
        &[
            (endpoint(0).0, 4, 3),
            (endpoint(0).0, 4, 4),
            (peer(), 12, 1),
            (peer(), 12, 2)
        ]
    );
}

#[test]
fn an_idle_server_call_and_a_last_drain_break_are_never_answered() {
    let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), driver());
    let mut owner = owner(&time, &draw, &cell, script.clone());
    let frames = Frames::new(0);
    let request = inputs(&time, &frames, Arc::new(Flag::default()));
    queue_read(&frames, &script, (4, 1), (8, 1));
    assert_eq!(owner.list_root(&request), Ok(names()));
    let writes = script.writes();
    script.read(callback(1));
    owner.turn();
    assert_eq!(script.writes(), writes);
    assert_eq!(script.unread(), 0);

    script.would_block();
    queue_read(&frames, &script, (4, 3), (8, 3));
    script.read(suspect());
    assert_eq!(
        owner.list_root(&request),
        Err(ListingError::Publish(PublishError::Stale))
    );
    assert_eq!(owner.suspect_count(), 1);
    assert!(!script.writes().iter().any(|bytes| bytes[21] == 4));

    script.would_block();
    queue_read(&frames, &script, (4, 5), (8, 5));
    assert_eq!(owner.list_root(&request), Ok(names()));
    assert_eq!(draw.calls(), 2);
}

#[test]
fn a_changed_location_replaces_the_fileserver_connection() {
    for changed_identity in [true, false] {
        let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), driver());
        let mut owner = owner(&time, &draw, &cell, script.clone());
        let mut frames = Frames::new(0);
        let new_address = Ipv4Addr::new(192, 0, 2, 18);
        let allowed = [FILE, new_address];
        let request = ListingRequest {
            file_addresses: &allowed,
            ..inputs(&time, &frames, Arc::new(Flag::default()))
        };
        queue_read(&frames, &script, (4, 1), (8, 1));
        assert_eq!(owner.list_root(&request), Ok(names()));
        let destination = if changed_identity {
            // The first UUID field occupies the first word of the first row.
            patch(&mut frames.replies[0], 264, 0x1234_5678);
            patch(&mut frames.replies[1], 0, 0x1234_5678);
            peer()
        } else {
            frames.replies[1][56..60].copy_from_slice(&new_address.octets());
            let other = Peer((new_address, 7000).into());
            script.allow_peer(other);
            other
        };
        script.would_block();
        frames.queue(&script, 0, 3);
        frames.queue(&script, 1, 4);
        frames.queue_from(&script, 2, 1, (destination, 1, 12));
        frames.queue_from(&script, 3, 2, (destination, 1, 12));
        let request = ListingRequest {
            file_addresses: &allowed,
            ..inputs(&time, &frames, Arc::new(Flag::default()))
        };
        assert_eq!(
            owner.list_root(&request),
            Ok(names()),
            "identity changed: {changed_identity}"
        );
        assert_eq!(
            &routes(&script)[4..],
            &[
                (endpoint(0).0, 4, 3),
                (endpoint(0).0, 4, 4),
                (destination, 12, 1),
                (destination, 12, 2)
            ]
        );
    }
}

#[test]
fn address_identity_mismatch_retires_location_but_unusable_address_keeps_it() {
    for mismatch in [true, false] {
        let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), driver());
        let mut owner = owner(&time, &draw, &cell, script.clone());
        let good = Frames::new(0);
        let mut bad = Frames::new(0);
        if mismatch {
            bad.replies[1][0] ^= 1;
        } else {
            bad.replies[1][56..60].fill(0);
        }
        bad.queue(&script, 0, 1);
        bad.queue(&script, 1, 2);
        let expected = if mismatch {
            protocol(1, ErrorKind::ReplyInvalid, "identity")
        } else {
            protocol(1, ErrorKind::Offline, "unusable site address")
        };
        assert_eq!(
            owner.list_root(&inputs(&time, &bad, Arc::new(Flag::default()))),
            Err(expected)
        );
        script.would_block();
        let (loc, file) = if mismatch {
            ((8, 1), (12, 1))
        } else {
            ((4, 3), (8, 1))
        };
        queue_read(&good, &script, loc, file);
        assert_eq!(
            owner.list_root(&inputs(&time, &good, Arc::new(Flag::default()))),
            Ok(names())
        );
        assert_eq!(
            &routes(&script)[2..],
            &[
                (endpoint(0).0, loc.0, loc.1),
                (endpoint(0).0, loc.0, loc.1 + 1),
                (peer(), file.0, 1),
                (peer(), file.0, 2)
            ]
        );
    }
}

#[test]
fn a_foreign_address_in_a_good_location_reply_is_not_sent() {
    let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), driver());
    let endpoints = [endpoint(0).0];
    let mut owner = owner(&time, &draw, &cell, script.clone()).with_allowed_endpoints(&endpoints);
    let frames = Frames::new(0);
    frames.queue(&script, 0, 1);
    frames.queue(&script, 1, 2);
    assert_eq!(
        owner.list_root(&inputs(&time, &frames, Arc::new(Flag::default()))),
        Err(ListingError::NotSent(
            Procedure::FetchStatus,
            NotSentCause::Admission
        ))
    );
    assert_eq!(
        routes(&script),
        [(endpoint(0).0, 4, 1), (endpoint(0).0, 4, 2)]
    );
    assert_eq!(draw.calls(), 1);
}

#[test]
fn a_break_during_location_calls_does_not_cross_the_location_tickets() {
    let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), driver());
    let mut owner = owner(&time, &draw, &cell, script.clone());
    let frames = Frames::new(0);
    let request = inputs(&time, &frames, Arc::new(Flag::default()));
    queue_read(&frames, &script, (4, 1), (8, 1));
    assert_eq!(owner.list_root(&request), Ok(names()));
    script.would_block();
    frames.queue(&script, 0, 3);
    script.read(suspect());
    frames.queue(&script, 1, 4);
    frames.queue(&script, 2, 3);
    frames.queue(&script, 3, 4);
    assert_eq!(owner.list_root(&request), Ok(names()));
    assert_eq!(owner.suspect_count(), 1);
    assert_eq!(draw.calls(), 2);
}

#[test]
fn a_known_server_change_retires_the_old_link_even_without_an_address() {
    let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), driver());
    let mut owner = owner(&time, &draw, &cell, script.clone());
    let good = Frames::new(0);
    let request = inputs(&time, &good, Arc::new(Flag::default()));
    queue_read(&good, &script, (4, 1), (8, 1));
    assert_eq!(owner.list_root(&request), Ok(names()));
    let mut other = Frames::new(0);
    patch(&mut other.replies[0], 264, 0x1234_5678);
    patch(&mut other.replies[1], 0, 0x1234_5678);
    other.replies[1][56..60].fill(0);
    script.would_block();
    other.queue(&script, 0, 3);
    other.queue(&script, 1, 4);
    assert_eq!(
        owner.list_root(&request),
        Err(protocol(1, ErrorKind::Offline, "unusable site address"))
    );
    script.would_block();
    queue_read(&good, &script, (4, 5), (12, 1));
    assert_eq!(owner.list_root(&request), Ok(names()));
    assert_eq!(routes(&script)[8], (peer(), 12, 1));
}

#[test]
fn a_changed_address_retires_the_old_link_even_when_disallowed() {
    let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), driver());
    let mut owner = owner(&time, &draw, &cell, script.clone());
    let good = Frames::new(0);
    let request = inputs(&time, &good, Arc::new(Flag::default()));
    queue_read(&good, &script, (4, 1), (8, 1));
    assert_eq!(owner.list_root(&request), Ok(names()));
    let mut other = Frames::new(0);
    other.replies[1][56..60].copy_from_slice(&[192, 0, 2, 18]);
    script.would_block();
    other.queue(&script, 0, 3);
    other.queue(&script, 1, 4);
    assert_eq!(
        owner.list_root(&request),
        Err(protocol(
            1,
            ErrorKind::Offline,
            "site address outside allowed set"
        ))
    );
    assert_eq!(routes(&script).len(), 6);
    script.would_block();
    queue_read(&good, &script, (4, 5), (12, 1));
    assert_eq!(owner.list_root(&request), Ok(names()));
    assert_eq!(routes(&script)[8], (peer(), 12, 1));
}

#[test]
fn cancelling_a_retry_before_handoff_keeps_the_connection() {
    let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), Script::default());
    let mut owner = owner(&time, &draw, &cell, script.clone());
    let connection = open(&mut owner, Server::File);
    let cancel = Arc::new(Flag::default());
    let mut read = call(connection, time.deadline(), None);
    read.cancel = cancel.clone();
    owner.begin(read).unwrap();
    script.read(suspect());
    script.read(reply(1, b"crossed"));
    owner.turn();
    assert!(
        owner.take().is_none(),
        "the crossed read queues its permitted retry"
    );
    cancel.fire();
    owner.turn();
    assert_eq!(
        owner.take().unwrap().unwrap_err(),
        CallError::Rpc(RpcError::NoReply(NoReplyCause::Cancelled))
    );
    assert_eq!(routes(&script), [(peer(), 4, 1)]);
    assert_eq!(owner.begin(call(connection, time.deadline(), None)), Ok(()));
    owner.turn();
    assert_eq!(routes(&script)[1].1, 4);
}

#[test]
fn an_on_time_abort_or_reply_keeps_its_connection_after_a_late_verdict() {
    for abort in [false, true] {
        let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), Script::default());
        let mut owner = owner(&time, &draw, &cell, script.clone());
        let fs = open(&mut owner, Server::File);
        let limit = Duration::from_secs(1);
        owner
            .begin(call(fs, time.deadline_in(limit), None))
            .unwrap();
        script.read(if abort {
            crate::script::abort()
        } else {
            reply(1, b"good")
        });
        owner.turn();
        assert_eq!(script.unread(), 0);
        time.advance(limit);
        assert_eq!(
            owner.take().unwrap().unwrap_err(),
            CallError::Rpc(RpcError::NoReply(NoReplyCause::Deadline))
        );
        script.read(reply(2, b"new"));
        assert_eq!(
            owner
                .fetch(call(fs, time.deadline(), None))
                .unwrap()
                .reply
                .bytes,
            b"new"
        );
        assert_eq!(routes(&script), [(peer(), 4, 1), (peer(), 4, 2)]);
    }
}

#[test]
fn discarded_data_is_judged_by_the_wire_reply_and_the_granted_directory_body() {
    for (valid_frame, valid_body, granted, keep) in [
        (false, true, true, false),
        (true, false, true, false),
        (true, true, true, true),
        (true, false, false, true),
    ] {
        for cause in [
            None,
            Some(NoReplyCause::Deadline),
            Some(NoReplyCause::Cancelled),
            Some(NoReplyCause::ClockFailed),
        ] {
            let (time, draw, cell, script) = (Rc::new(Time::new()), Draw::new(), cell(), driver());
            let mut owner = owner(&time, &draw, &cell, script.clone());
            let mut frames = Frames::new(0);
            // The reduced reply's version differs from the planning status.
            if !valid_frame {
                patch(&mut frames.replies[3], 0, 1);
            }
            if !valid_body {
                frames.replies[3][8..16].fill(0);
            }
            if !granted {
                for offset in [28, 32] {
                    patch(&mut frames.replies[3], STATUS_START + offset, 0);
                }
            }
            let cancel = Arc::new(Flag::default());
            let request = inputs(&time, &frames, cancel.clone());
            for (step, call) in CALLS.into_iter().enumerate().take(3) {
                frames.queue(&script, step, call);
            }
            if let Some(cause) = cause {
                let (clock, recorder) = (time.clone(), script.clone());
                // The next send after receiving a fetch fragment is its completion ACK.
                script.after_queued_reads(move || {
                    recorder.during_next_send(move || match cause {
                        NoReplyCause::Deadline => clock.advance(Duration::from_secs(120)),
                        NoReplyCause::Cancelled => cancel.fire(),
                        NoReplyCause::ClockFailed => clock.samples([None]),
                        _ => panic!("unexpected test cause"),
                    });
                });
            } else {
                script.read(suspect());
            }
            frames.queue(&script, 3, 2);
            let failure = cause.map_or(ListingError::Stale(Procedure::FetchData64), |cause| {
                ListingError::NoReply(Procedure::FetchData64, cause)
            });
            assert_eq!(owner.list_directory(&request, &[]), Err(failure));
            script.would_block();
            let good = Frames::new(0);
            queue_read(&good, &script, (4, 3), if keep { (8, 3) } else { (12, 1) });
            assert_eq!(
                owner.list_root(&inputs(&time, &good, Arc::new(Flag::default()))),
                Ok(names()),
                "{valid_frame}, {valid_body}, {granted}, {cause:?}"
            );
            assert_eq!(
                routes(&script)[6],
                if keep {
                    (peer(), 8, 3)
                } else {
                    (peer(), 12, 1)
                }
            );
        }
    }
}

#[test]
fn a_crossing_stops_the_last_drain_after_one_batch() {
    let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), driver());
    let mut owner = owner(&time, &draw, &cell, script.clone());
    let frames = Frames::new(0);
    queue_read(&frames, &script, (4, 1), (8, 1));
    script.read(suspect());
    fill_drain(&script, 64, 0);
    assert_eq!(
        owner.list_root(&inputs(&time, &frames, Arc::new(Flag::default()))),
        Err(ListingError::Publish(PublishError::Stale))
    );
    assert_eq!(owner.suspect_count(), 1);
    assert_eq!(script.unread(), 1);
}

#[test]
fn a_break_past_the_drain_budget_is_counted_by_the_next_request() {
    let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), driver());
    let mut owner = owner(&time, &draw, &cell, script.clone());
    let frames = Frames::new(0);
    let request = inputs(&time, &frames, Arc::new(Flag::default()));
    queue_read(&frames, &script, (4, 1), (8, 1));
    fill_drain(&script, 1024, 0);
    script.read(suspect());
    assert_eq!(
        owner.list_root(&request),
        Err(ListingError::Publish(PublishError::Stale))
    );
    assert_eq!(script.unread(), 1);
    assert_eq!(owner.suspect_count(), 0);
    script.would_block();
    queue_read(&frames, &script, (4, 3), (8, 3));
    assert_eq!(owner.list_root(&request), Ok(names()));
    assert_eq!(owner.suspect_count(), 1);
}

#[test]
fn a_disallowed_location_and_an_empty_endpoint_list_refuse_without_sends() {
    for allowed in [&[][..], &[peer()][..]] {
        let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), driver());
        let mut owner = owner(&time, &draw, &cell, script.clone()).with_allowed_endpoints(allowed);
        let frames = Frames::new(0);
        assert_eq!(
            owner.list_root(&inputs(&time, &frames, Arc::new(Flag::default()))),
            Err(ListingError::NotSent(
                Procedure::GetEntryByName,
                NotSentCause::Admission
            ))
        );
        let fs = open(&mut owner, Server::File);
        if allowed.is_empty() {
            assert_eq!(
                owner.fetch(call(fs, time.deadline(), None)).unwrap_err(),
                CallError::Rpc(RpcError::NotSent(NotSentCause::Admission))
            );
        }
        assert_eq!(script.writes(), [] as [Vec<u8>; 0]);
        assert_eq!(draw.calls(), 1);
    }
}

#[test]
fn a_bad_granted_directory_body_retires_even_when_the_version_check_refuses() {
    let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), driver());
    let mut owner = owner(&time, &draw, &cell, script.clone());
    let mut bad = Frames::new(0);
    bad.replies[3][8..16].fill(0);
    queue_read(&bad, &script, (4, 1), (8, 1));
    assert_eq!(
        owner.list_directory(&inputs(&time, &bad, Arc::new(Flag::default())), &[]),
        Err(protocol(
            3,
            ErrorKind::FetchObjectMismatch,
            "planning extent"
        ))
    );
    script.would_block();
    let good = Frames::new(0);
    queue_read(&good, &script, (4, 3), (12, 1));
    assert_eq!(
        owner.list_root(&inputs(&time, &good, Arc::new(Flag::default()))),
        Ok(names())
    );
    assert_eq!(routes(&script)[6], (peer(), 12, 1));
}
