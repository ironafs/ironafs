// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Receive boundaries and transport clock transitions.

use std::time::Duration;

use ironafs_client::{CallError, Close, Datagram, Io, MountEvents, Received, Server, WaitMount};
use ironafs_rx::{
    EndpointGeneration, NoReplyCause, NotSentCause, RpcError,
    machine::READ_BATCH,
    packet::{DropReason, NUMBER_MAX},
};
use ironafs_time::{AwakeInstant, BootInstant, Clock, ClockKind};

use super::script::{
    Draw, LOCAL, Sample, Script, Time, answer, call, callback, cell, feedback, open, owner, packet,
    peer, reply, request,
};

#[test]
fn receive_counts_identity_question_near_misses() {
    for idle in [false, true] {
        counts_identity_question_near_misses(idle);
    }
}

fn counts_identity_question_near_misses(idle: bool) {
    for (name, cut, expected) in [
        ("exact", false, 0),
        ("optional request ack", false, 0),
        ("last call number", false, 0),
        ("invalid source still exempt", false, 0),
        ("failed exact sample", false, 1),
        ("truncated with complete prefix", true, 1),
        ("truncated before type", true, 1),
        ("empty truncated prefix", true, 1),
        ("uncut before type", false, 1),
        ("no direction", false, 1),
        ("non-DATA", true, 0),
        ("acceptor direction", true, 0),
        ("cut control with no direction", true, 0),
        ("sequence", false, 1),
        ("continuation without procedure", false, 1),
        ("flags", false, 1),
        ("channel", false, 1),
        ("zero call", false, 1),
        ("call above limit", false, 1),
        ("class", false, 1),
        ("user status", false, 1),
        ("security specific high byte", false, 1),
        ("security specific low byte", false, 1),
        ("service", false, 1),
        ("length short", false, 1),
        ("length long", false, 1),
        ("wrong word", false, 1),
        ("oversized", false, 1),
    ] {
        let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), Script::default());
        let mut site = owner(&time, &draw, &cell, script.clone());
        if idle {
            site = site
                .with_idle_service(std::sync::Arc::new(ironafs_test_support::Flag::default()))
                .unwrap();
        }
        open(&mut site, Server::File);
        let mut bytes = callback(1);
        let mut source = peer();
        match name {
            "optional request ack" => bytes[21] = 7,
            "last call number" => bytes[8..12].copy_from_slice(&NUMBER_MAX.to_be_bytes()),
            "invalid source still exempt" => source.0.set_port(0),
            "failed exact sample" if idle => {
                time.samples([Some(Duration::ZERO), Some(Duration::ZERO), None]);
            }
            "failed exact sample" => time.samples([Some(Duration::ZERO), None]),
            "truncated before type" | "uncut before type" => bytes.truncate(20),
            "empty truncated prefix" => bytes.clear(),
            "no direction" => bytes.truncate(21),
            "non-DATA" => bytes[20] = 2,
            "acceptor direction" => bytes[21] = 4,
            "cut control with no direction" => {
                bytes[20] = 2;
                bytes.truncate(21);
            }
            "sequence" => bytes[15] = 2,
            "continuation without procedure" => {
                bytes[15] = 2;
                bytes.truncate(28);
            }
            "flags" => bytes[21] = 1,
            "channel" => bytes[7] |= 1,
            "zero call" => bytes[11] = 0,
            "call above limit" => bytes[8..12].copy_from_slice(&(NUMBER_MAX + 1).to_be_bytes()),
            "class" => bytes[23] = 1,
            "user status" => bytes[22] = 1,
            "security specific high byte" => bytes[24] = 1,
            "security specific low byte" => bytes[25] = 1,
            "service" => bytes[27] = 2,
            "length short" => bytes.truncate(31),
            "length long" => bytes.push(0),
            "wrong word" => bytes[31] = 3,
            "oversized" => bytes.resize(1445, 0),
            _ => {}
        }
        script.read_at(source, LOCAL, cut, bytes);
        site.turn();
        assert_eq!(
            site.suspect_count(),
            expected + u64::from(idle && name == "failed exact sample"),
            "{name}"
        );
        assert_eq!(script.writes(), [] as [Vec<u8>; 0], "{name}");
    }
}

#[test]
fn receive_exempts_only_the_listed_packet_types() {
    for idle in [false, true] {
        exempts_only_the_listed_packet_types(idle);
    }
}

fn exempts_only_the_listed_packet_types(idle: bool) {
    let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), Script::default());
    let mut site = owner(&time, &draw, &cell, script.clone());
    if idle {
        site = site
            .with_idle_service(std::sync::Arc::new(ironafs_test_support::Flag::default()))
            .unwrap();
    }
    open(&mut site, Server::File);
    for kind in 0..=u8::MAX {
        for cut in [false, true] {
            let mut bytes = callback(1);
            bytes[20] = kind;
            bytes.truncate(21);
            script.read_at(peer(), LOCAL, cut, bytes);
            let before = site.suspect_count();
            site.turn();
            let delta = u64::from(!matches!(kind, 2 | 4));
            assert_eq!(
                site.suspect_count(),
                before + delta,
                "type {kind}, cut {cut}"
            );
        }
    }
    // The type alone exempts the complete PING and ABORT as well.
    for bytes in [feedback(7).0, super::script::abort()] {
        let before = site.suspect_count();
        script.read(bytes);
        site.turn();
        assert_eq!(site.suspect_count(), before);
    }
}

#[test]
fn receive_counts_data_with_initiator_or_high_flags() {
    for idle in [false, true] {
        counts_data_with_initiator_or_high_flags(idle);
    }
}

fn counts_data_with_initiator_or_high_flags(idle: bool) {
    let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), Script::default());
    let mut site = owner(&time, &draw, &cell, script.clone());
    if idle {
        site = site
            .with_idle_service(std::sync::Arc::new(ironafs_test_support::Flag::default()))
            .unwrap();
    }
    open(&mut site, Server::File);
    for (flags, delta) in [
        (0, 0),
        (0x04, 0),
        (0x0e, 0),
        (0x05, 1),
        (0x14, 1),
        (0x24, 1),
        (0x25, 1),
        (0x44, 1),
        (0x84, 1),
    ] {
        for cut in [false, true] {
            let mut bytes = reply(1, b"late");
            bytes[21] = flags;
            let before = site.suspect_count();
            script.read_at(peer(), LOCAL, cut, bytes);
            site.turn();
            assert_eq!(
                site.suspect_count(),
                before + delta,
                "flags {flags:#04x}, cut {cut}"
            );
        }
    }
}

#[test]
fn short_data_prefix_uses_direction_for_both_counts() {
    for len in 22..28 {
        for cut in [false, true] {
            for (flags, suspect, outgoing, incoming) in
                [(0x04, 0, 1, 0), (0x05, 1, 0, 1), (0x24, 1, 1, 0)]
            {
                let (time, draw, cell, script) =
                    (Time::new(), Draw::new(), cell(), Script::default());
                let mut site = owner(&time, &draw, &cell, script.clone());
                open(&mut site, Server::File);
                let mut bytes = reply(1, b"late");
                bytes[21] = flags;
                bytes.truncate(len);
                script.read_at(peer(), LOCAL, cut, bytes);
                site.turn();
                let reason = if cut {
                    DropReason::TooLong
                } else {
                    DropReason::TooShort
                };
                assert_eq!(
                    (
                        site.suspect_count(),
                        site.outgoing_counts().dropped(reason),
                        site.incoming_counts().dropped(reason),
                    ),
                    (suspect, outgoing, incoming),
                    "length {len}, flags {flags:#04x}, cut {cut}",
                );
            }
        }
    }
}

#[test]
fn closed_admission_counts_only_valid_starts_as_no_service() {
    for admission in ["initial", "location", "failed file open", "after closing"] {
        for (name, expected) in [
            ("valid", DropReason::NoService),
            ("ack requested", DropReason::NoService),
            ("last call number", DropReason::NoService),
            ("channel", DropReason::Unmatched),
            ("sequence", DropReason::Unmatched),
            ("flags", DropReason::Unmatched),
            ("above number range", DropReason::Unmatched),
            ("zero call", DropReason::BadContext),
            ("truncated", DropReason::TooLong),
        ] {
            let draw = if admission == "failed file open" {
                Draw::failing()
            } else {
                Draw::new()
            };
            let (time, cell, script) = (Time::new(), cell(), Script::default());
            let mut site = owner(&time, &draw, &cell, script.clone());
            match admission {
                "after closing" => {
                    open(&mut site, Server::File);
                    site.close(Close::ServiceLost);
                }
                "location" => {
                    open(&mut site, Server::Location);
                }
                "failed file open" => {
                    assert_eq!(
                        site.open(
                            Server::File,
                            peer(),
                            ironafs_rx::ServiceId(1),
                            &ironafs_rx::NullClass
                        ),
                        Err(RpcError::NotSent(NotSentCause::Admission))
                    );
                }
                _ => {}
            }
            let mut bytes = callback(1);
            match name {
                "ack requested" => bytes[21] = 7,
                "last call number" => bytes[8..12].copy_from_slice(&NUMBER_MAX.to_be_bytes()),
                "channel" => bytes[7] |= 1,
                "sequence" => bytes[15] = 2,
                "flags" => bytes[21] = 1,
                "above number range" => {
                    bytes[8..12].copy_from_slice(&(NUMBER_MAX + 1).to_be_bytes());
                }
                "zero call" => bytes[11] = 0,
                _ => {}
            }
            script.read_at(peer(), LOCAL, name == "truncated", bytes);
            site.turn();
            let counts = site.incoming_counts();
            if expected == DropReason::Unmatched {
                assert_eq!(counts.source(peer().0.ip()).unwrap().unmatched, 1, "{name}");
                assert_eq!(counts.dropped(DropReason::NoService), 0, "{name}");
            } else {
                assert_eq!(counts.dropped(expected), 1, "{name}");
                assert_eq!(counts.source(peer().0.ip()), None, "{name}");
            }
            assert_eq!(site.suspect_count(), 0, "{name}");
            assert_eq!(script.writes(), [] as [Vec<u8>; 0], "{name}");
        }
    }
}

#[test]
fn send_samples_are_visible_to_acceptor_even_when_the_action_is_refused() {
    for action in [
        "request pre",
        "request post",
        "blocked post",
        "ACK pre",
        "ACK post",
        "refused pre",
    ] {
        for rise in [false, true] {
            let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), Script::default());
            let mut site = owner(&time, &draw, &cell, script.clone());
            let fs = open(&mut site, Server::File);
            let kind = if action == "refused pre" {
                ClockKind::Boot
            } else {
                ClockKind::Awake
            };
            let deadline = time.deadline_on(kind, Duration::from_secs(120));
            site.begin(call(fs, deadline, None)).unwrap();
            if action.starts_with("ACK") {
                script.read(feedback(1).0);
                site.turn();
            } else if action == "blocked post" {
                script.send_result(Io::WouldBlock);
            }
            let now = time.sample().unwrap();
            let mut changed = now;
            if rise {
                changed.doubt.boot += 1;
            }
            if action == "refused pre" && !rise {
                // Refuse by the hand-off margin with a usable sample.
                changed.boot = BootInstant::from_nanos(119_999_000_000);
            }
            let (pre, post) = if action.ends_with("pre") {
                (changed, now)
            } else {
                (now, changed)
            };
            if action == "refused pre" {
                time.scripted([Sample::Exact(now), Sample::Exact(pre)]);
            } else {
                time.scripted([Sample::Exact(now), Sample::Exact(pre), Sample::Exact(post)]);
            }
            site.turn();
            if action == "refused pre" {
                let cause = if rise {
                    NotSentCause::ClockFailed
                } else {
                    NotSentCause::Deadline
                };
                assert_eq!(
                    site.take().unwrap().unwrap_err(),
                    CallError::Rpc(RpcError::NotSent(cause))
                );
                assert_eq!(script.writes(), [] as [Vec<u8>; 0]);
                // The next normal stamp is later than both samples in
                // the control case, where no doubt wait should start.
                if !rise {
                    time.advance(Duration::from_secs(120));
                    site.turn();
                    time.advance(Duration::from_secs(1));
                }
                site.begin(call(fs, time.deadline(), None)).unwrap();
            } else if action == "blocked post" {
                assert!(site.take().is_none());
                time.advance(Duration::from_secs(1));
            }
            let count = script.accepted();
            script.read(callback(1));
            site.turn();
            site.turn();
            let requests = usize::from(matches!(action, "blocked post" | "refused pre"));
            assert_eq!(
                script.accepted(),
                count + requests + usize::from(!rise),
                "{action} rise={rise}"
            );
            assert_eq!(
                site.incoming_counts().dropped(DropReason::OverloadDropped),
                u64::from(rise),
                "{action}"
            );
        }
    }
}

#[test]
fn regressed_or_missing_send_clock_faults_both_roles() {
    for action in ["request", "blocked", "ACK"] {
        for clock in [Some(ClockKind::Boot), Some(ClockKind::Awake), None] {
            let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), Script::default());
            let mut site = owner(&time, &draw, &cell, script.clone());
            let fs = open(&mut site, Server::File);
            site.begin(call(fs, time.deadline(), None)).unwrap();
            if action == "ACK" {
                script.read(feedback(1).0);
                site.turn();
            } else if action == "blocked" {
                script.send_result(Io::WouldBlock);
            }
            let now = time.sample().unwrap();
            let mut pre = now;
            match clock {
                Some(ClockKind::Boot) => pre.boot = BootInstant::from_nanos(1_000_000),
                Some(ClockKind::Awake) => pre.awake = AwakeInstant::from_nanos(1_000_000),
                _ => {}
            }
            time.scripted([
                Sample::Exact(now),
                Sample::Exact(pre),
                if clock.is_some() {
                    Sample::Exact(now)
                } else {
                    Sample::Failed
                },
            ]);
            site.turn();
            let error = match action {
                "request" => RpcError::NoReply(NoReplyCause::Deadline),
                "blocked" => RpcError::NotSent(NotSentCause::ClockFailed),
                _ => RpcError::NoReply(NoReplyCause::ClockFailed),
            };
            assert_eq!(
                site.take().unwrap().unwrap_err(),
                CallError::Rpc(error),
                "{action} {clock:?}"
            );

            // Taking a handed failure can retire its connection and
            // provide the first good sample of the wait.
            time.advance(Duration::from_millis(500));
            let next = open(&mut site, Server::File);
            site.begin(call(next, time.deadline(), None)).unwrap();
            let writes = script.writes().len();
            script.read(callback(1));
            site.turn();
            site.turn();
            assert_eq!(script.writes().len(), writes + 1, "{action} {clock:?}");
            assert_eq!(
                site.incoming_counts().dropped(DropReason::OverloadDropped),
                1
            );
            time.advance(Duration::from_secs(1));
            script.read(callback(1));
            site.turn();
            site.turn();
            assert_eq!(script.writes().last(), Some(&answer(1)));
        }
    }
}

#[test]
fn a_missing_start_or_pre_send_sample_faults_the_acceptor() {
    for at_start in [true, false] {
        let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), Script::default());
        let mut site = owner(&time, &draw, &cell, script.clone());
        let fs = open(&mut site, Server::File);
        let deadline = time.deadline();
        if at_start {
            time.samples([None]);
        }
        site.begin(call(fs, deadline, None)).unwrap();
        if !at_start {
            time.samples([Some(Duration::ZERO), None]);
            assert!(!site.turn());
        }
        assert_eq!(
            site.take().unwrap().unwrap_err(),
            CallError::Rpc(RpcError::NotSent(NotSentCause::ClockFailed))
        );
        assert_eq!(script.writes(), [] as [Vec<u8>; 0]);

        site.begin(call(fs, deadline, None)).unwrap();
        script.read(callback(1));
        site.turn();
        site.turn();
        assert_eq!(script.writes().len(), 1, "at_start={at_start}");
        assert_eq!(
            site.incoming_counts().dropped(DropReason::OverloadDropped),
            1
        );
    }
}

#[test]
fn an_unreadable_turn_sample_ends_the_turn_before_reading() {
    let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), Script::default());
    let mut site = owner(&time, &draw, &cell, script.clone());
    let fs = open(&mut site, Server::File);
    site.begin(call(fs, time.deadline(), None)).unwrap();
    script.read(reply(1, b"unread"));
    time.samples([None]);
    assert!(!site.turn());
    assert_eq!(script.unread(), 1);
    assert_eq!(script.writes(), [] as [Vec<u8>; 0]);
    assert_eq!(
        site.take().unwrap().unwrap_err(),
        CallError::Rpc(RpcError::NotSent(NotSentCause::ClockFailed))
    );
}

#[test]
fn silence_at_the_read_sample_ends_the_callback_sponsor() {
    let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), Script::default());
    let mut site = owner(&time, &draw, &cell, script.clone());
    let fs = open(&mut site, Server::File);
    site.begin(call(fs, time.deadline(), None)).unwrap();
    site.turn();
    script.read(callback(1));
    time.samples([Some(Duration::ZERO), Some(Duration::from_secs(60))]);
    site.turn();
    assert_eq!(
        site.take().unwrap().unwrap_err(),
        CallError::Rpc(RpcError::NoReply(NoReplyCause::PeerLost))
    );
    assert_eq!(
        site.incoming_counts()
            .source(peer().0.ip())
            .unwrap()
            .unmatched,
        1
    );
    assert_eq!(script.writes(), [request(1, 1)]);
}

#[test]
fn incoming_candidate_refused_before_attempt_does_not_commit() {
    for name in [
        "fenced",
        "answer clock failed",
        "doubt",
        "wrong generation",
        "wrong port",
        "retire sample failed",
        "answer error",
        "answer blocked",
    ] {
        let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), Script::default());
        let mut site = owner(&time, &draw, &cell, script.clone());
        let fs = open(&mut site, Server::File);
        site.begin(call(fs, time.deadline(), None)).unwrap();
        let mut source = peer();
        let mut local = LOCAL;
        if name == "wrong generation" {
            local.1 = EndpointGeneration(8);
        }
        if name == "wrong port" {
            source.0.set_port(7001);
        }
        script.read_at(source, local, false, callback(1));
        site.turn();
        match name {
            "fenced" => site.close(Close::Connection(fs)),
            "retire sample failed" => {
                let other = open(&mut site, Server::Location);
                time.samples([None]);
                site.close(Close::Connection(other));
            }
            "answer error" => script.send_result(Io::Error(std::io::ErrorKind::ConnectionRefused)),
            "answer blocked" => script.send_result(Io::WouldBlock),
            "answer clock failed" => time.samples([Some(Duration::ZERO), None]),
            "doubt" => {
                let now = time.sample().unwrap();
                let mut doubt = now;
                doubt.doubt.boot += 1;
                time.scripted([Sample::Exact(now), Sample::Exact(doubt)]);
            }
            _ => {}
        }
        site.turn();
        if matches!(name, "answer error" | "answer blocked") {
            assert_eq!(script.writes(), [request(1, 1), answer(1)]);
            assert_eq!(script.accepted(), 1);
            assert_eq!(site.socket_hints(), u64::from(name == "answer error"));
            time.advance(Duration::from_secs(1));
            script.read(callback(1));
            site.turn();
            site.turn();
            assert_eq!(script.writes(), [request(1, 1), answer(1)]);
            assert_eq!(site.incoming_counts().dropped(DropReason::StaleCall), 1);
            continue;
        }
        assert_eq!(script.writes(), [request(1, 1)], "{name}");
        assert_eq!(
            site.acceptor_reply_refused(),
            u64::from(name == "fenced"),
            "{name}"
        );
        if matches!(
            name,
            "fenced" | "answer clock failed" | "doubt" | "retire sample failed"
        ) {
            let result = site.take().unwrap().unwrap_err();
            let cause = if name == "fenced" {
                NoReplyCause::Closed
            } else {
                NoReplyCause::ClockFailed
            };
            assert_eq!(result, CallError::Rpc(RpcError::NoReply(cause)), "{name}");
            // Start a fresh sponsor while the clock wait is pending.
            let next = open(&mut site, Server::File);
            site.begin(call(next, time.deadline(), None)).unwrap();
            if name == "retire sample failed" {
                script.read(callback(1));
                site.turn();
                site.turn();
                assert_eq!(
                    site.incoming_counts().dropped(DropReason::OverloadDropped),
                    1
                );
                assert_eq!(script.writes().len(), 2);
            }
            time.advance(Duration::from_secs(1));
        }
        script.read(callback(1));
        site.turn();
        site.turn();
        assert_eq!(script.writes().last(), Some(&answer(1)), "{name}");
    }
}

#[test]
fn peer_flood_yields_at_read_batch_and_runs_due_work_first() {
    let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), Script::default());
    let mut site = owner(&time, &draw, &cell, script.clone());
    let fs = open(&mut site, Server::File);
    site.begin(call(fs, time.deadline_in(Duration::from_millis(110)), None))
        .unwrap();
    script.read(feedback(8).0);
    for _ in 0..READ_BATCH * 3 {
        script.read(vec![]);
    }
    site.turn();
    assert_eq!(script.unread(), READ_BATCH * 2 + 1);
    assert_eq!(script.writes(), [request(1, 1)]);
    time.advance(Duration::from_millis(100));
    site.turn();
    assert_eq!(script.writes(), [request(1, 1), feedback(8).1]);
    assert_eq!(script.unread(), READ_BATCH + 1);
    time.advance(Duration::from_millis(10));
    site.turn();
    assert_eq!(script.unread(), READ_BATCH + 1);
    assert_eq!(
        site.take().unwrap().unwrap_err(),
        CallError::Rpc(RpcError::NoReply(NoReplyCause::Deadline))
    );
}

#[test]
fn a_delay_ack_due_during_a_read_ends_the_batch() {
    let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), Script::default());
    let mut site = owner(&time, &draw, &cell, script.clone());
    let fs = open(&mut site, Server::File);
    site.begin(call(fs, time.deadline(), None)).unwrap();
    script.read(feedback(8).0);
    site.turn();
    script.read(reply(2, b"another call"));
    script.read(reply(1, b"last"));
    time.samples([Some(Duration::ZERO), Some(Duration::from_millis(100))]);
    assert!(!site.turn());
    assert_eq!(script.unread(), 1);
    assert_eq!(script.writes(), [request(1, 1)]);
    site.turn();
    assert_eq!(script.writes(), [request(1, 1), feedback(8).1]);
}

#[test]
fn received_debug_omits_peer() {
    let read = Received {
        len: 28,
        cut: true,
        local: LOCAL,
        peer: peer(),
    };
    assert_eq!(
        format!("{read:?}"),
        format!("Received {{ len: 28, cut: true, local: {:?}, .. }}", LOCAL)
    );
}

#[test]
fn wrong_generation_reply_and_abort_do_not_settle_the_call() {
    for bytes in [
        reply(1, b"final"),
        super::script::abort(),
        packet([42, 4, 1, 1, 5], 2, 2, 1, &[]),
    ] {
        let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), Script::default());
        let mut site = owner(&time, &draw, &cell, script.clone());
        let fs = open(&mut site, Server::File);
        site.begin(call(fs, time.deadline(), None)).unwrap();
        script.read_at(peer(), (LOCAL.0, EndpointGeneration(8)), false, bytes);
        site.turn();
        assert!(site.take().is_none());
        assert_eq!(script.writes(), [request(1, 1)]);
        assert_eq!(
            site.outgoing_counts()
                .source(peer().0.ip())
                .unwrap()
                .unmatched,
            1
        );
    }
}

#[test]
fn open_and_start_share_the_first_clock_era_with_the_acceptor() {
    for rise_at_start in [false, true] {
        let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), Script::default());
        let mut site = owner(&time, &draw, &cell, script.clone());
        let fs = open(&mut site, Server::File);
        let deadline = time.deadline_on(ClockKind::Awake, Duration::from_secs(120));
        let mut now = time.sample().unwrap();
        if rise_at_start {
            now.doubt.boot += 1;
            time.scripted([Sample::Exact(now)]);
        }
        if !rise_at_start {
            now.doubt.boot += 1;
            time.scripted([Sample::Exact(now)]);
            site.turn();
            time.advance(Duration::from_millis(500));
            now.boot = BootInstant::from_nanos(500_000_000);
            now.awake = AwakeInstant::from_nanos(500_000_000);
            time.scripted([Sample::Exact(now)]);
        }
        site.begin(call(fs, deadline, None)).unwrap();
        if rise_at_start {
            // A later equal stamp must not start the wait again.
            time.advance(Duration::from_secs(1));
            now.boot = BootInstant::from_nanos(1_000_000_000);
            now.awake = AwakeInstant::from_nanos(1_000_000_000);
        }
        time.scripted((0..4).map(|_| Sample::Exact(now)));
        script.read(callback(1));
        site.turn();
        assert_eq!(script.writes(), [request(1, 1)]);
        assert_eq!(
            site.incoming_counts().dropped(DropReason::OverloadDropped),
            u64::from(!rise_at_start)
        );
    }
}

#[test]
fn deadline_seen_after_an_ack_ends_the_call_before_the_next_read() {
    let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), Script::default());
    let mut site = owner(&time, &draw, &cell, script.clone());
    let fs = open(&mut site, Server::File);
    site.begin(call(fs, time.deadline(), None)).unwrap();
    let (incoming, expected) = feedback(1);
    script.read(incoming);
    site.turn();
    script.read(callback(1));
    // The turn and the check before the ACK are good. The ACK leaves, and the
    // sample after it is at the deadline.
    time.samples([Duration::ZERO, Duration::ZERO, Duration::from_secs(120)].map(Some));
    site.turn();
    assert_eq!(script.writes(), [request(1, 1), expected]);
    assert_eq!(script.unread(), 1);
    assert_eq!(
        site.take().unwrap().unwrap_err(),
        CallError::Rpc(RpcError::NoReply(NoReplyCause::Deadline))
    );
}

#[test]
fn script_wait_mount_reports_unsupported_by_default_and_scripts_checked_outcomes() {
    use std::io::ErrorKind;

    let mut unconfigured = Script::default();
    assert_eq!(unconfigured.wait_mount(1), Ok(WaitMount::Unsupported));
    assert_eq!(unconfigured.mount_wait_timeouts(), [] as [i64; 0]);

    let mut scripted = Script::default();
    scripted.enable_mount_wait();
    for bad in [0, -1, 251, i64::MAX] {
        assert_eq!(
            scripted.wait_mount(bad),
            Err(ErrorKind::InvalidInput),
            "timeout {bad}"
        );
    }
    assert_eq!(scripted.mount_wait_timeouts(), [] as [i64; 0]);

    let ready = WaitMount::Ready {
        device: MountEvents {
            readable: true,
            ..MountEvents::default()
        },
        udp: MountEvents {
            error: true,
            ..MountEvents::default()
        },
        stop_byte: true,
    };
    scripted.push_mount_wait(Ok(WaitMount::Interrupted));
    scripted.push_mount_wait(Ok(ready));
    scripted.push_mount_wait(Err(ErrorKind::UnexpectedEof));

    assert_eq!(scripted.wait_mount(1), Ok(WaitMount::Interrupted));
    assert_eq!(scripted.wait_mount(250), Ok(ready));
    assert_eq!(scripted.wait_mount(125), Err(ErrorKind::UnexpectedEof));
    assert_eq!(scripted.wait_mount(50), Ok(WaitMount::TimedOut));
    assert_eq!(scripted.mount_wait_timeouts(), [1, 250, 125, 50]);
}

#[test]
fn sponsored_reply_quota_uses_its_post_attempt_sample() {
    use std::sync::Arc;

    let (time, draw, cell, script) = (
        Arc::new(Time::new()),
        Draw::new(),
        cell(),
        Script::default(),
    );
    let mut site = owner(&time, &draw, &cell, script.clone());
    let fs = open(&mut site, Server::File);
    site.begin(call(fs, time.deadline(), None)).unwrap();
    site.turn();
    script.read(callback(1));
    site.turn();
    let clock = time.clone();
    script.after_next_send(move || clock.advance(Duration::from_millis(900)));
    site.turn();
    assert_eq!(script.writes(), [request(1, 1), answer(1)]);

    let mut question = callback(1);
    question[11] = 2;
    let mut next = answer(1);
    next[11] = 2;
    next[19] = 2;
    time.advance(Duration::from_millis(999));
    script.read(question.clone());
    site.turn();
    site.turn();
    assert!(!script.writes().contains(&next));
    time.advance(Duration::from_millis(1));
    script.read(question);
    site.turn();
    site.turn();
    assert_eq!(script.writes().last(), Some(&next));
}

#[test]
fn pre_open_deadline_claim_starts_the_acceptors_clock_era() {
    let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), Script::default());
    time.advance(Duration::from_secs(10));
    let mut site = owner(&time, &draw, &cell, script.clone());
    assert_eq!(site.claim_deadline(time.deadline()), Ok(()));

    time.regress(Duration::from_secs(1));
    let fs = open(&mut site, Server::File);
    site.begin(call(fs, time.deadline(), None)).unwrap();
    site.turn();
    time.advance(Duration::from_nanos(999_999_999));
    script.read(callback(1));
    site.turn();
    site.turn();
    assert_eq!(
        site.incoming_counts().dropped(DropReason::OverloadDropped),
        1
    );
    assert!(!script.writes().contains(&answer(1)));

    time.advance(Duration::from_nanos(1));
    script.read(callback(1));
    site.turn();
    site.turn();
    assert_eq!(script.writes().last(), Some(&answer(1)));
}
