// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! File call, callback and refusal exchanges.

use std::{io::ErrorKind, time::Duration};

use ironafs_client::{CallError, Close, Io, PublishError, Server};
use ironafs_rx::{NoReplyCause, NotSentCause, NullClass, RpcError, ServiceId};
use ironafs_test_support::Flag;

use super::script::{
    Draw, Script, Time, ack, answer, call, callback, cell, completion, open, owner, packet, peer,
    policy, reply, request,
};

#[test]
fn crossed_first_contact_retries_once_then_publishes_current_tickets() {
    let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), Script::default());
    let mut owner = owner(&time, &draw, &cell, script.clone());
    let fs = open(&mut owner, Server::File);
    let deadline = time.deadline();
    owner.begin(call(fs, deadline, None)).unwrap();
    assert_eq!(script.writes(), [] as [Vec<u8>; 0]);
    script.read(callback(1));
    script.read(callback(2));
    script.read(reply(1, b"crossed"));
    for _ in 0..5 {
        owner.turn();
    }
    assert_eq!(owner.suspect_count(), 1);
    assert!(owner.take().is_none());
    assert_eq!(
        script.writes(),
        [request(1, 1), answer(1), answer(2), completion(1, 2)]
    );
    script.read(reply(2, b"current"));
    owner.turn();
    let result = owner.take().unwrap().unwrap();
    assert_eq!(result.reply.bytes, b"current");
    let plan = result.ticket.unwrap();
    assert_eq!(script.writes()[4..], [request(2, 3), completion(2, 4)]);

    script.read(reply(3, b"directory"));
    let result = owner
        .fetch(call(fs, deadline, Some(&plan)))
        .unwrap()
        .ticket
        .unwrap();
    assert_eq!(
        owner.publish([&plan, &result], &Flag::default(), |_| true, "names"),
        Ok("names")
    );
    assert_eq!(
        owner.publish([&plan, &result], &Flag::default(), |_| false, "names"),
        Err(PublishError::Rights)
    );
    let writes = script.writes();
    script.read(callback(2));
    assert_eq!(
        owner.publish([&plan, &result], &Flag::default(), |_| true, "names"),
        Err(PublishError::Stale)
    );
    assert_eq!(script.writes(), writes);
    assert!(owner.take().is_none());
}

#[test]
fn failed_send_stamp_has_a_fixed_late_verdict() {
    for post in [None, Some(Duration::from_secs(120))] {
        let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), Script::default());
        let mut owner = owner(&time, &draw, &cell, script.clone());
        let fs = open(&mut owner, Server::File);
        owner.begin(call(fs, time.deadline(), None)).unwrap();
        time.samples([Some(Duration::ZERO), Some(Duration::ZERO), post]);
        script.read(reply(1, b"too late"));
        owner.turn();
        let result = owner.take().unwrap().unwrap_err();
        assert_eq!(
            result,
            CallError::Rpc(RpcError::NoReply(NoReplyCause::Deadline))
        );
        assert_eq!(script.writes(), [request(1, 1)]);
        assert_eq!(owner.outgoing_counts().late, 1);
        assert_eq!(
            owner.begin(call(fs, time.deadline(), None)),
            Err(RpcError::NotSent(NotSentCause::Closed))
        );
    }
}

#[test]
fn failed_read_counts_once_and_ends_both_roles() {
    let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), Script::default());
    let mut owner = owner(&time, &draw, &cell, script.clone());
    let fs = open(&mut owner, Server::File);
    owner.begin(call(fs, time.deadline(), None)).unwrap();
    script.read(callback(1));
    owner.turn();
    owner.turn();
    assert_eq!(script.writes(), [request(1, 1), answer(1)]);
    script.read(callback(2));
    time.samples([Some(Duration::ZERO), None]);
    owner.turn();
    assert_eq!(owner.suspect_count(), 1);
    assert_eq!(
        owner.take().unwrap().unwrap_err(),
        CallError::Rpc(RpcError::NoReply(NoReplyCause::ClockFailed))
    );
    assert_eq!(script.writes(), [request(1, 1), answer(1)]);
}

#[test]
fn uncertain_send_repeats_the_bytes_but_cannot_sponsor_a_reply() {
    let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), Script::default());
    let mut owner = owner(&time, &draw, &cell, script.clone());
    let fs = open(&mut owner, Server::File);
    owner.begin(call(fs, time.deadline(), None)).unwrap();
    script.send_result(Io::Error(ErrorKind::ConnectionRefused));
    script.send_result(Io::WouldBlock);
    script.read(callback(1));
    owner.turn();
    owner.turn();
    assert_eq!(script.writes(), [request(1, 1), request(1, 1)]);
    assert_eq!(owner.socket_hints(), 1);
    owner.close(Close::Shutdown);
    assert_eq!(
        owner.take().unwrap().unwrap_err(),
        CallError::Rpc(RpcError::NoReply(NoReplyCause::Closed))
    );
}

#[test]
fn each_policy_and_shutdown_cut_settles_once() {
    for shutdown in [false, true] {
        for cut in 0..=5 {
            let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), Script::default());
            let mut owner = owner(&time, &draw, &cell, script.clone());
            let fs = open(&mut owner, Server::File);
            let deadline = time.deadline();
            owner.begin(call(fs, deadline, None)).unwrap();
            script.read(callback(1));
            script.read(callback(2));
            script.read(reply(1, b"crossed"));
            for _ in 0..cut {
                owner.turn();
            }
            owner.close(if shutdown {
                Close::Shutdown
            } else {
                Close::Policy(None)
            });
            let writes = script.writes();
            let result = owner.take().unwrap().unwrap_err();
            let expected = if cut == 0 {
                RpcError::NotSent(NotSentCause::Closed)
            } else {
                RpcError::NoReply(NoReplyCause::Closed)
            };
            assert_eq!(result, CallError::Rpc(expected), "cut {cut}");
            for _ in 0..3 {
                owner.turn();
            }
            assert_eq!(script.writes(), writes, "cut {cut}");
            assert!(owner.take().is_none());
            assert_eq!(
                owner.open(Server::File, peer(), ServiceId(1), &NullClass),
                Err(RpcError::NotSent(NotSentCause::Closed))
            );
        }
    }
}

#[test]
fn late_closing_vetoes_location_even_after_policy_recovers() {
    let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), Script::default());
    let mut owner = owner(&time, &draw, &cell, script.clone());
    open(&mut owner, Server::File);
    owner.close(Close::Policy(None));
    owner.close(Close::Policy(Some(policy(&cell, false, false))));
    time.advance(Duration::from_millis(51));
    owner.finish_close();
    assert_eq!(
        owner.open(Server::Location, peer(), ServiceId(1), &NullClass),
        Err(RpcError::NotSent(NotSentCause::Closed))
    );
    assert_eq!(script.writes(), [] as [Vec<u8>; 0]);
}

#[test]
fn completion_ack_may_leave_at_deadline_but_result_cannot() {
    let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), Script::default());
    let mut owner = owner(&time, &draw, &cell, script.clone());
    let fs = open(&mut owner, Server::File);
    owner.begin(call(fs, time.deadline(), None)).unwrap();
    script.read(reply(1, b"done"));
    owner.turn();
    time.advance(Duration::from_secs(120));
    assert_eq!(
        owner.take().unwrap().unwrap_err(),
        CallError::Rpc(RpcError::NoReply(NoReplyCause::Deadline))
    );
    assert_eq!(script.writes(), [request(1, 1), completion(1, 2)]);
}

#[test]
fn failed_pre_sample_refuses_request_and_retains_no_ticket() {
    let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), Script::default());
    let mut owner = owner(&time, &draw, &cell, script.clone());
    let fs = open(&mut owner, Server::File);
    owner.begin(call(fs, time.deadline(), None)).unwrap();
    time.samples([Some(Duration::ZERO), None]);
    owner.turn();
    assert_eq!(
        owner.take().unwrap().unwrap_err(),
        CallError::Rpc(RpcError::NotSent(NotSentCause::ClockFailed))
    );
    assert_eq!(script.writes(), [] as [Vec<u8>; 0]);
}

#[test]
fn malformed_and_wrong_generation_data_cross_planning_proof() {
    for shape in 0..4 {
        let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), Script::default());
        let mut owner = owner(&time, &draw, &cell, script.clone());
        let fs = open(&mut owner, Server::File);
        let deadline = time.deadline();
        script.read(reply(1, b"plan"));
        let plan = owner
            .fetch(call(fs, deadline, None))
            .unwrap()
            .ticket
            .unwrap();
        let mut bytes = callback(1);
        let mut local = super::script::LOCAL;
        let mut cut = false;
        match shape {
            0 => bytes.truncate(21),
            1 => cut = true,
            2 => {
                local.1.0 += 1;
                bytes[31] = 42;
            }
            _ => bytes[23] = 1,
        }
        script.read_at(peer(), local, cut, bytes);
        owner.turn();
        assert_eq!(owner.suspect_count(), 1, "shape {shape}");
        let writes = script.writes();
        assert_eq!(
            owner.fetch(call(fs, deadline, Some(&plan))).unwrap_err(),
            CallError::Stale
        );
        assert_eq!(script.writes(), writes);
    }
}

#[test]
fn two_crossed_successes_return_one_stale() {
    let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), Script::default());
    let mut owner = owner(&time, &draw, &cell, script.clone());
    let fs = open(&mut owner, Server::File);
    let deadline = time.deadline();
    for number in 1..=2 {
        script.read(packet([81, 12, 0, 1, number], 1, 1, 1, &[]));
        script.read(reply(number, b"crossed"));
    }
    assert_eq!(
        owner.fetch(call(fs, deadline, None)).unwrap_err(),
        CallError::Stale
    );
    assert_eq!(
        script.writes(),
        [
            request(1, 1),
            completion(1, 2),
            request(2, 3),
            completion(2, 4)
        ]
    );
    assert!(owner.take().is_none());
}

#[test]
fn clean_service_loss_leaves_location_permitted() {
    let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), Script::default());
    let mut owner = owner(&time, &draw, &cell, script.clone());
    open(&mut owner, Server::File);
    owner.close(Close::ServiceLost);
    owner.finish_close();
    assert_eq!(
        owner.open(Server::File, peer(), ServiceId(1), &NullClass),
        Err(RpcError::NotSent(NotSentCause::Closed))
    );
    assert!(
        owner
            .open(Server::Location, peer(), ServiceId(52), &NullClass)
            .is_ok()
    );
}

#[test]
fn null_permission_changes_apply_to_both_kinds() {
    for kind in [Server::File, Server::Location] {
        for (token, intent) in [(true, false), (false, true)] {
            let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), Script::default());
            let mut owner = owner(&time, &draw, &cell, script.clone());
            let conn = open(&mut owner, kind);
            let mut read = call(conn, time.deadline(), None);
            read.server = kind;
            owner.begin(read).unwrap();
            owner.close(Close::Policy(Some(policy(&cell, token, intent))));
            owner.turn();
            assert_eq!(
                owner.take().unwrap().unwrap_err(),
                CallError::Rpc(RpcError::NotSent(NotSentCause::Closed))
            );
            assert_eq!(script.writes(), [] as [Vec<u8>; 0]);
            assert_eq!(
                owner.open(kind, peer(), ServiceId(1), &NullClass),
                Err(RpcError::NotSent(NotSentCause::Closed))
            );
        }
    }
}

#[test]
fn each_ack_form_obeys_its_send_fence() {
    for reason in [1, 7, 8, 9] {
        for close in [false, true] {
            let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), Script::default());
            let mut owner = owner(&time, &draw, &cell, script.clone());
            let fs = open(&mut owner, Server::File);
            owner.begin(call(fs, time.deadline(), None)).unwrap();
            let (incoming, expected) = match reason {
                1 => (
                    packet([42, 4, 1, 1, 5], 1, 2, 1, b"more"),
                    ack(1, 2, 1, 2, 1, 5),
                ),
                7 => {
                    let mut body = [0; 37];
                    body[7] = 1;
                    body[16] = 6;
                    (
                        packet([42, 4, 1, 0, 5], 2, 2, 1, &body),
                        ack(1, 2, 7, 1, 0, 5),
                    )
                }
                8 => (packet([42, 4, 1, 1, 5], 1, 0, 1, b"more"), completion(1, 2)),
                _ => (reply(1, b"final"), completion(1, 2)),
            };
            script.read(incoming);
            owner.turn();
            if close {
                owner.close(Close::Connection(fs));
            }
            time.advance(Duration::from_millis(100));
            owner.turn();
            if close {
                assert_eq!(script.writes(), [request(1, 1)], "reason {reason}");
                assert_eq!(
                    owner.take().unwrap().unwrap_err(),
                    CallError::Rpc(RpcError::NoReply(NoReplyCause::Closed))
                );
            } else {
                assert_eq!(
                    script.writes(),
                    [request(1, 1), expected],
                    "reason {reason}"
                );
            }
        }
    }
}

#[test]
fn failed_sample_after_publication_drain_refuses_use() {
    let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), Script::default());
    let mut owner = owner(&time, &draw, &cell, script.clone());
    let fs = open(&mut owner, Server::File);
    let deadline = time.deadline();
    script.read(reply(1, b"plan"));
    let plan = owner
        .fetch(call(fs, deadline, None))
        .unwrap()
        .ticket
        .unwrap();
    script.read(reply(2, b"directory"));
    let result = owner
        .fetch(call(fs, deadline, Some(&plan)))
        .unwrap()
        .ticket
        .unwrap();
    time.samples([Some(Duration::ZERO), None]);
    let writes = script.writes();
    assert_eq!(
        owner.publish([&plan, &result], &Flag::default(), |_| true, "names"),
        Err(PublishError::Refused(NotSentCause::ClockFailed))
    );
    assert_eq!(script.writes(), writes);
}

#[test]
fn wrong_kind_and_deadline_margin_never_send_data() {
    let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), Script::default());
    let mut owner = owner(&time, &draw, &cell, script.clone());
    let fs = open(&mut owner, Server::File);
    let deadline = time.deadline();
    let mut wrong_kind = call(fs, deadline, None);
    wrong_kind.server = Server::Location;
    assert_eq!(
        owner.fetch(wrong_kind).unwrap_err(),
        CallError::Rpc(RpcError::NotSent(NotSentCause::ProtocolViolation))
    );
    time.advance(Duration::from_millis(119_951));
    assert_eq!(
        owner.fetch(call(fs, deadline, None)).unwrap_err(),
        CallError::Rpc(RpcError::NotSent(NotSentCause::Deadline))
    );
    assert_eq!(script.writes(), [] as [Vec<u8>; 0]);
}

#[test]
fn would_block_rechecks_before_redrawing_a_serial() {
    for expired in [false, true] {
        let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), Script::default());
        let mut owner = owner(&time, &draw, &cell, script.clone());
        let fs = open(&mut owner, Server::File);
        owner.begin(call(fs, time.deadline(), None)).unwrap();
        script.send_result(Io::WouldBlock);
        owner.turn();
        assert!(owner.take().is_none());
        time.advance(Duration::from_secs(if expired { 120 } else { 1 }));
        script.read(reply(1, b"done"));
        owner.turn();
        if expired {
            assert_eq!(
                owner.take().unwrap().unwrap_err(),
                CallError::Rpc(RpcError::NotSent(NotSentCause::Deadline))
            );
            assert_eq!(script.writes(), [request(1, 1)]);
        } else {
            assert_eq!(owner.take().unwrap().unwrap().reply.bytes, b"done");
            assert_eq!(
                script.writes(),
                [request(1, 1), request(1, 2), completion(1, 3)]
            );
        }
    }
}

#[test]
fn location_permit_never_returns_to_a_fenced_connection() {
    let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), Script::default());
    let mut owner = owner(&time, &draw, &cell, script.clone());
    let vl = open(&mut owner, Server::Location);
    let mut read = call(vl, time.deadline(), None);
    read.server = Server::Location;
    owner.begin(read).unwrap();
    owner.close(Close::Policy(None));
    owner.close(Close::Policy(Some(policy(&cell, false, false))));
    owner.turn();
    assert_eq!(
        owner.take().unwrap().unwrap_err(),
        CallError::Rpc(RpcError::NotSent(NotSentCause::Closed))
    );
    assert_eq!(script.writes(), [] as [Vec<u8>; 0]);
    open(&mut owner, Server::Location);
}

#[test]
fn require_fips_and_anonymous_deny_refuse_each_server_kind() {
    use ironafs_config::{Read, SourceName, validate_policy_source};
    for settings in [
        b"[security]\nfips = \"require\"\nanonymous = \"allow\"\n".as_slice(),
        b"[security]\nanonymous = \"deny\"\n".as_slice(),
    ] {
        let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), Script::default());
        let mut owner = owner(&time, &draw, &cell, script.clone());
        let parsed = validate_policy_source(Read {
            name: SourceName::new(b"test.toml".as_slice().into()),
            bytes: settings,
        });
        let values = parsed.values().unwrap().settings();
        let value = |path| {
            values
                .iter()
                .find(|setting| setting.path() == path)
                .map(|setting| &setting.value)
        };
        let effective = ironafs_client::Policy::new(
            ironafs_client::Context {
                cell: &cell,
                protocol: ironafs_config::Protocol::Afs3,
                configuration: 1,
                credential: (1, 1),
            },
            value("security.anonymous"),
            value("security.fips"),
            false,
            false,
        );
        owner.close(Close::Policy(Some(effective)));
        for kind in [Server::File, Server::Location] {
            assert_eq!(
                owner.open(kind, peer(), ServiceId(1), &NullClass),
                Err(RpcError::NotSent(NotSentCause::Closed))
            );
        }
        assert_eq!(script.writes(), [] as [Vec<u8>; 0]);
    }
}
