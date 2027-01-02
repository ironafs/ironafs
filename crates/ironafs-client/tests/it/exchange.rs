// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! File call, callback and refusal exchanges.

use std::{io::ErrorKind, time::Duration};

use ironafs_client::{CallError, Close, Io, PublishError, Server};
use ironafs_rx::{NoReplyCause, NotSentCause, NullClass, RpcError, ServiceId};
use ironafs_test_support::Flag;
use ironafs_time::{Clock, ClockKind};

use super::script::{
    Draw, Sample, Script, Time, answer, call, callback, cell, completion, open, owner, packet,
    peer, policy, reply, request,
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
    owner.turn();
    owner.turn();
    assert_eq!(
        script.writes(),
        [request(1, 1), answer(1)],
        "first fileserver hand-off must already admit the identity callback"
    );
    assert_eq!(script.unread(), 2);
    for _ in 0..3 {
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
    assert_eq!(&*result.reply.bytes, b"current");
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
    for bracket in ["failed", "deadline", "doubt"] {
        let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), Script::default());
        let mut owner = owner(&time, &draw, &cell, script.clone());
        let fs = open(&mut owner, Server::File);
        owner.begin(call(fs, time.deadline(), None)).unwrap();
        let now = time.sample().unwrap();
        let post = match bracket {
            "failed" => Sample::Failed,
            "deadline" => Sample::Advance(Duration::from_secs(120)),
            _ => {
                let mut doubtful = now;
                doubtful.doubt.boot += 1;
                Sample::Exact(doubtful)
            }
        };
        time.scripted([Sample::Exact(now), Sample::Exact(now), post]);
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
    for retried in [Io::WouldBlock, Io::Accepted(())] {
        let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), Script::default());
        let mut owner = owner(&time, &draw, &cell, script.clone());
        let fs = open(&mut owner, Server::File);
        owner.begin(call(fs, time.deadline(), None)).unwrap();
        script.send_result(Io::Error(ErrorKind::ConnectionRefused));
        script.send_result(retried);
        script.read(callback(1));
        owner.turn();
        owner.turn();
        let mut writes = vec![request(1, 1), request(1, 1)];
        if retried == Io::Accepted(()) {
            writes.push(answer(1));
        }
        assert_eq!(script.writes(), writes);
        assert_eq!(owner.socket_hints(), 1);
        owner.close(Close::Shutdown);
        assert_eq!(
            owner.take().unwrap().unwrap_err(),
            CallError::Rpc(RpcError::NoReply(NoReplyCause::Closed))
        );
    }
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
fn a_blocked_crossed_read_retry_stays_queued() {
    let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), Script::default());
    let mut owner = owner(&time, &draw, &cell, script.clone());
    let fs = open(&mut owner, Server::File);
    owner.begin(call(fs, time.deadline(), None)).unwrap();
    script.read(callback(2));
    script.read(reply(1, b"crossed"));
    for _ in 0..3 {
        owner.turn();
    }
    assert!(owner.take().is_none());
    script.send_result(Io::WouldBlock);
    script.read(reply(2, b"queued"));
    assert!(owner.turn());
    assert_eq!(script.unread(), 1);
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
            // The current context loses its permit without closing admission
            // for all contexts.
            let count = owner.suspect_count();
            script.read(vec![0; 20]);
            script.read_at(peer(), super::script::LOCAL, true, vec![0; 20]);
            owner.turn();
            assert_eq!(
                owner.suspect_count() - count,
                2 * u64::from(kind == Server::File)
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
    for reason in [1, 7, 8, 9, 10] {
        for close in [false, true] {
            let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), Script::default());
            let mut owner = owner(&time, &draw, &cell, script.clone());
            let fs = open(&mut owner, Server::File);
            let cancel = std::sync::Arc::new(Flag::default());
            let mut read = call(fs, time.deadline(), None);
            read.cancel = cancel.clone();
            owner.begin(read).unwrap();
            let (incoming, expected) = super::script::feedback(reason);
            script.read(incoming);
            assert!(!owner.turn(), "read made progress for reason {reason}");
            assert_eq!(script.writes(), [request(1, 1)]);
            if close && reason != 10 {
                owner.close(Close::Connection(fs));
            } else if close {
                cancel.fire();
            }
            time.advance(Duration::from_millis(100));
            owner.turn();
            if close {
                assert_eq!(script.writes(), [request(1, 1)], "reason {reason}");
                assert_eq!(
                    owner.take().unwrap().unwrap_err(),
                    CallError::Rpc(RpcError::NoReply(if reason == 10 {
                        NoReplyCause::Cancelled
                    } else {
                        NoReplyCause::Closed
                    }))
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
        script.read(reply(1, b"done"));
        owner.turn();
        assert_eq!(script.unread(), 1);
        assert!(owner.take().is_none());
        time.advance(Duration::from_secs(if expired { 120 } else { 1 }));
        owner.turn();
        if expired {
            assert_eq!(
                owner.take().unwrap().unwrap_err(),
                CallError::Rpc(RpcError::NotSent(NotSentCause::Deadline))
            );
            assert_eq!(script.writes(), [request(1, 1)]);
        } else {
            assert_eq!(&*owner.take().unwrap().unwrap().reply.bytes, b"done");
            assert_eq!(
                script.writes(),
                [request(1, 1), request(1, 2), completion(1, 3)]
            );
        }
    }
}

#[test]
fn a_call_cancelled_before_begin_is_unsent() {
    let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), Script::default());
    let mut owner = owner(&time, &draw, &cell, script.clone());
    let fs = open(&mut owner, Server::File);
    let cancel = std::sync::Arc::new(Flag::default());
    cancel.fire();
    let mut read = call(fs, time.deadline(), None);
    read.cancel = cancel;
    owner.begin(read).unwrap();
    assert!(!owner.turn());
    assert_eq!(
        owner.take().unwrap().unwrap_err(),
        CallError::Rpc(RpcError::NotSent(NotSentCause::Cancelled))
    );
    assert_eq!(script.writes(), [] as [Vec<u8>; 0]);
}

#[test]
fn location_permit_never_returns_to_a_fenced_connection() {
    let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), Script::default());
    let mut owner = owner(&time, &draw, &cell, script.clone());
    let vl = open(&mut owner, Server::Location);
    open(&mut owner, Server::File);
    let mut read = call(vl, time.deadline(), None);
    read.server = Server::Location;
    owner.begin(read).unwrap();
    owner.close(Close::ServiceLost);
    owner.close(Close::Policy(None));
    owner.close(Close::Policy(Some(policy(&cell, false, false))));
    assert_eq!(
        owner.open(Server::Location, peer(), ServiceId(52), &NullClass),
        Err(RpcError::NotSent(NotSentCause::Closed))
    );
    owner.turn();
    assert_eq!(
        owner.take().unwrap().unwrap_err(),
        CallError::Rpc(RpcError::NotSent(NotSentCause::Closed))
    );
    assert_eq!(script.writes(), [] as [Vec<u8>; 0]);
    open(&mut owner, Server::Location);
}

#[test]
fn effective_policy_controls_each_server_kind() {
    for (anonymous, fips, allowed) in [
        ("allow", "auto", true),
        ("allow", "permit-nonapproved", true),
        ("allow", "require", false),
        ("deny", "auto", false),
        ("other", "auto", false),
        ("allow", "other", false),
    ] {
        let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), Script::default());
        let mut owner = owner(&time, &draw, &cell, script.clone());
        let effective = effective_policy(&cell, anonymous, fips);
        owner.close(Close::Policy(Some(effective)));
        for kind in [Server::File, Server::Location] {
            let result = owner.open(kind, peer(), ServiceId(1), &NullClass);
            if allowed {
                assert!(result.is_ok(), "{anonymous} {fips} {kind:?}");
            } else {
                assert_eq!(result, Err(RpcError::NotSent(NotSentCause::Closed)));
            }
        }
        assert_eq!(script.writes(), [] as [Vec<u8>; 0]);
    }
}

fn effective_policy<'a>(
    cell: &'a ironafs_config::CellName,
    anonymous: &str,
    fips: &str,
) -> ironafs_client::Policy<'a> {
    use ironafs_config::{KnownValue, Protocol, Read, SourceName, validate_policy_source};
    let settings = format!(
        "[security]\nanonymous = \"{}\"\nfips = \"{}\"\n",
        if anonymous == "other" {
            "allow"
        } else {
            anonymous
        },
        if fips == "other" { "auto" } else { fips },
    );
    let other = KnownValue::Protocol(Protocol::Afs3);
    let parsed = validate_policy_source(Read {
        name: SourceName::new(b"test.toml".as_slice().into()),
        bytes: settings.as_bytes(),
    });
    let values = parsed.values().unwrap().settings();
    let value = |path| {
        values
            .iter()
            .find(|setting| setting.path() == path)
            .map(|setting| &setting.value)
    };
    ironafs_client::Policy::new(
        ironafs_client::Context {
            cell,
            protocol: ironafs_config::Protocol::Afs3,
            configuration: 1_u128.to_be_bytes(),
            credential: (1, 1),
        },
        if anonymous == "other" {
            Some(&other)
        } else {
            value("security.anonymous")
        },
        if fips == "other" {
            Some(&other)
        } else {
            value("security.fips")
        },
        false,
        false,
    )
}

#[test]
fn denying_anonymous_access_closes_open_admission() {
    check_restrictive_policy_closes_admission("deny", "auto");
}

#[test]
fn requiring_fips_closes_open_admission() {
    check_restrictive_policy_closes_admission("allow", "require");
}

fn check_restrictive_policy_closes_admission(anonymous: &str, fips: &str) {
    let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), Script::default());
    let mut owner = owner(&time, &draw, &cell, script.clone());
    let fs = open(&mut owner, Server::File);
    owner.close(Close::Policy(Some(effective_policy(
        &cell, anonymous, fips,
    ))));
    owner.close(Close::Policy(Some(policy(&cell, false, false))));
    // Restoration cannot admit a server before the closing finishes.
    assert_eq!(
        owner.open(Server::File, peer(), ServiceId(1), &NullClass),
        Err(RpcError::NotSent(NotSentCause::Closed))
    );
    owner.finish_close();
    open(&mut owner, Server::File);
    assert_eq!(
        owner.begin(call(fs, time.deadline(), None)),
        Err(RpcError::NotSent(NotSentCause::Closed))
    );
    assert_eq!(script.writes(), [] as [Vec<u8>; 0]);
}

#[test]
fn begin_refuses_incompatible_plans_and_oversized_reservations() {
    use ironafs_rx::packet::PAYLOAD_MAX;

    let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), Script::default());
    let mut owner = owner(&time, &draw, &cell, script.clone());
    let fs = open(&mut owner, Server::File);
    let vl = open(&mut owner, Server::Location);
    let deadline = time.deadline();
    let plan = super::script::ticket(&mut owner, &script, fs, 1, deadline, None);
    let written = script.writes();
    let mut location = call(vl, deadline, Some(&plan));
    location.server = Server::Location;
    assert_eq!(
        owner.begin(location),
        Err(RpcError::NotSent(NotSentCause::ProtocolViolation))
    );
    for (bytes, request_cap, reply_cap) in [
        (b"".as_slice(), 4, 4),
        (b"read", PAYLOAD_MAX + 1, 4),
        (b"read", 3, 4),
        (b"read", 4, 65_533),
    ] {
        let mut read = call(fs, deadline, None);
        read.bytes = bytes;
        read.request_cap = request_cap;
        read.reply_cap = reply_cap;
        assert_eq!(
            owner.begin(read),
            Err(RpcError::NotSent(NotSentCause::Admission)),
            "bytes={} request_cap={request_cap} reply_cap={reply_cap}",
            bytes.len()
        );
    }
    let mut boundary = call(fs, deadline, None);
    boundary.request_cap = PAYLOAD_MAX;
    boundary.reply_cap = 65_532;
    owner.begin(boundary).unwrap();
    let mut concurrent = call(vl, deadline, None);
    concurrent.server = Server::Location;
    assert_eq!(
        owner.begin(concurrent),
        Err(RpcError::NotSent(NotSentCause::Admission))
    );
    assert_eq!(script.writes(), written);
}

#[test]
fn handed_failure_retires_the_connection() {
    for cause in [
        NoReplyCause::PeerLost,
        NoReplyCause::Cancelled,
        NoReplyCause::ReplyTooLarge,
    ] {
        let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), Script::default());
        let mut owner = owner(&time, &draw, &cell, script.clone());
        let fs = open(&mut owner, Server::File);
        let deadline = time.deadline();
        let cancel = std::sync::Arc::new(Flag::default());
        let mut read = call(fs, deadline, None);
        read.reply_cap = 4;
        read.cancel = cancel.clone();
        owner.begin(read).unwrap();
        owner.turn();
        match cause {
            NoReplyCause::PeerLost => time.advance(Duration::from_secs(60)),
            NoReplyCause::Cancelled => cancel.fire(),
            NoReplyCause::ReplyTooLarge => script.read(reply(1, b"large")),
            _ => panic!("unexpected handed failure"),
        }
        owner.turn();
        assert_eq!(
            owner.take().unwrap().unwrap_err(),
            CallError::Rpc(RpcError::NoReply(cause))
        );
        assert_eq!(
            owner.begin(call(fs, deadline, None)),
            Err(RpcError::NotSent(NotSentCause::Closed))
        );
        assert_eq!(script.writes(), [request(1, 1)]);
    }
}

#[test]
fn fetch_polls_an_error_only_batch_and_stops_at_the_deadline() {
    let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), Script::default());
    let mut owner = owner(&time, &draw, &cell, script.clone());
    let fs = open(&mut owner, Server::File);
    let deadline = time.deadline_on(ClockKind::Awake, Duration::from_micros(50_500));
    // Move to 500 us before the deadline at the accepted hand-off.
    time.samples(
        [Some(Duration::ZERO); 3]
            .into_iter()
            .chain([Some(Duration::from_millis(50))]),
    );
    for _ in 0..128 {
        script.receive_error(ErrorKind::ConnectionRefused);
    }
    assert_eq!(
        owner.fetch(call(fs, deadline, None)).unwrap_err(),
        CallError::Rpc(RpcError::NoReply(NoReplyCause::Deadline))
    );
    assert_eq!(
        time.awake().unwrap(),
        ironafs_time::AwakeInstant::from_nanos(50_500_000)
    );
    assert_eq!(owner.socket_hints(), 64);
    assert_eq!(script.unread(), 64);
    assert_eq!(script.writes(), [request(1, 1)]);
}

#[test]
fn doubt_at_a_poll_ends_the_call_without_a_wait() {
    let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), Script::default());
    let mut owner = owner(&time, &draw, &cell, script.clone());
    let fs = open(&mut owner, Server::File);
    let deadline = time.deadline();
    let good = time.sample().unwrap();
    let mut doubtful = good;
    doubtful.doubt.boot += 1;
    // Start, turn and both sides of the hand-off come before the poll.
    time.scripted([good, good, good, good, doubtful, doubtful].map(Sample::Exact));
    assert_eq!(
        owner.fetch(call(fs, deadline, None)).unwrap_err(),
        CallError::Rpc(RpcError::NoReply(NoReplyCause::ClockFailed))
    );
    assert_eq!(time.awake().unwrap(), good.awake);
    assert_eq!(script.writes(), [request(1, 1)]);
}

#[test]
fn failed_wait_ends_the_call_though_every_sample_is_good() {
    let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), Script::default());
    let mut owner = owner(&time, &draw, &cell, script.clone());
    let fs = open(&mut owner, Server::File);
    time.fail_next_wait();
    // The first turn's one read finds nothing. The reply is there after the
    // failed wait and must not count.
    let late = script.clone();
    script.before_read(2, move || late.read(reply(1, b"late")));
    assert_eq!(
        owner.fetch(call(fs, time.deadline(), None)).unwrap_err(),
        CallError::Rpc(RpcError::NoReply(NoReplyCause::ClockFailed))
    );
    assert_eq!(script.writes(), [request(1, 1)]);
}

#[test]
fn an_idle_poll_waits_at_most_one_millisecond() {
    let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), Script::default());
    let mut owner = owner(&time, &draw, &cell, script.clone());
    let fs = open(&mut owner, Server::File);
    let start = time.awake().unwrap();
    let late = script.clone();
    script.during_next_read(move || late.read(reply(1, b"done")));
    assert_eq!(
        &*owner
            .fetch(call(fs, time.deadline(), None))
            .unwrap()
            .reply
            .bytes,
        b"done"
    );
    assert_eq!(
        time.awake().unwrap().checked_duration_since(start),
        Some(Duration::from_millis(1))
    );
}
