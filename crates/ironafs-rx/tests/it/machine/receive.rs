// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Whole replies, ACKs, placement, and bounded drop accounting.

use core::net::{Ipv4Addr, SocketAddr, SocketAddrV4};

use ironafs_budget::{Account, PROCESS_BYTES};
use ironafs_rx::SecurityLevel;
use ironafs_rx::machine::{DrainRequired, Failure, IDENTITIES, READ_BATCH};
use ironafs_rx::packet::{DropReason, Frame};

use super::*;

#[track_caller]
fn call(cap: usize) -> (Script<'static>, Vec<u8>) {
    let mut script = Script::opened();
    script.at(
        0,
        Input::Start(Start {
            reply_cap: cap,
            ..start(HANDLE, CALL)
        }),
    );
    let req = script.handed(0, 0);
    (script, req)
}

const READ_INPUTS: [fn(&[u8]) -> Input<'_>; 2] = [raw, routed];

#[track_caller]
fn routed(bytes: &[u8]) -> Input<'_> {
    Input::ReadFrame {
        local: LOCAL,
        frame: Frame::decode_routed(bytes, PEER).unwrap(),
    }
}

#[track_caller]
fn ack_fields(bytes: &[u8], reason: u8, first: u32, previous: u32, echo: u32) {
    assert_eq!(bytes.len(), 65);
    assert_eq!(&bytes[12..16], &[0; 4]);
    assert_eq!(&bytes[20..32], &[2, 0x21, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0]);
    let mut expected = Vec::new();
    for word in [first, previous, echo] {
        expected.extend(word.to_be_bytes());
    }
    expected.extend([reason, 0, 0, 0, 0]);
    for word in [1444_u32, 1444, 32, 1] {
        expected.extend(word.to_be_bytes());
    }
    assert_eq!(&bytes[32..], expected);
}

#[track_caller]
pub(super) fn completed(script: &mut Script<'_>, expected: &[u8], ms: u64) {
    let [Notice::Call(CALL, Outcome::Completed(reply))] = script.notices.as_slice() else {
        panic!("expected one completion, got {:?}", script.notices);
    };
    assert_eq!(&*reply.bytes, expected);
    assert_eq!(reply.first_sent, Some(stamp(0)));
    assert_eq!(reply.via.received, Some(stamp(ms)));
    assert_eq!((reply.via.family, reply.via.local_generation), LOCAL);
    assert_eq!(
        (reply.via.epoch, reply.via.conn_id, reply.via.call_number),
        (1, 4, 1)
    );
    assert_eq!(
        (reply.via.security_index, reply.via.security_level),
        (0, SecurityLevel::None)
    );
    script.notices.clear();
}

pub(super) fn peer_ack(req: &[u8], first: u32, reason: u8, entries: &[u8]) -> Vec<u8> {
    let mut ack = packet(req, 2, 2, 0, 73, &[0; 18]);
    ack[32..36].copy_from_slice(&first.to_be_bytes());
    ack[44] = reason;
    ack[45] = u8::try_from(entries.len()).unwrap();
    ack.extend_from_slice(entries);
    ack.extend([0; 19]);
    ack
}

fn stream_payload(sequence: u8) -> Vec<u8> {
    let len = if sequence == 47 { 400 } else { 1416 };
    vec![sequence; len]
}

#[test]
fn gap_repeat_delays_and_final_gap_completes_at_once() {
    for (final_flag, closing_flag) in [(0, 2), (0, 0), (4, 0)] {
        let (mut script, req) = call(3);
        script.read(0, &data(&req, 1, 0, b"a"));
        script.read(50, &data(&req, 3, 2 | final_flag, b"c"));
        assert!(script.send().is_none());
        script.at(99, Input::Tick);
        assert!(script.send().is_none());
        script.at(100, Input::Tick);
        ack_fields(&script.ack(AckResult::Accepted), 8, 2, 1, 0);
        script.at(150, Input::Tick);
        assert!(script.send().is_none());
        script.at(160, Input::Tick);
        assert!(script.send().is_none());
        script.read(170, &data(&req, 2, closing_flag, b"b"));
        if final_flag == 0 {
            assert_eq!(script.notices, []);
        } else {
            completed(&mut script, b"abc", 170);
        }
        let ack = script.ack(AckResult::Accepted);
        if closing_flag == 2 {
            ack_fields(&ack, 1, 4, 2, 102);
        } else {
            ack_fields(&ack, 8, 4, 3, 0);
        }
        assert!(script.send().is_none());
        script.at(270, Input::Tick);
        assert!(script.send().is_none());
        if final_flag != 0 {
            script.read(271, &data(&req, 3, 4, b"c"));
            assert_eq!(
                script
                    .machine
                    .counts()
                    .source(PEER.0.ip())
                    .unwrap()
                    .unmatched,
                1
            );
            assert!(script.send().is_none());
        }
    }
}

#[test]
fn reply_and_ack_stream_match_independent_prefix_model() {
    let (mut script, req) = call(65_536);
    // A permutation with gaps at the start of each group, ending on
    // a short final DATA. Only groups of 8 can be held out of order.
    let mut received = [false; 47];
    let mut expected_reply = Vec::new();
    for seq in 1..=47 {
        expected_reply.extend(stream_payload(seq));
    }
    assert_eq!(expected_reply.len(), 65_536);
    let mut previous_prefix = 0;
    for (i, seq) in (1_u8..=47)
        .collect::<Vec<_>>()
        .chunks(8)
        .flat_map(|group| group.iter().rev().copied())
        .enumerate()
    {
        let ms = u64::try_from(i).unwrap();
        let flags = if seq == 47 { 4 } else { 2 };
        script.read(ms, &data(&req, u32::from(seq), flags, &stream_payload(seq)));
        received[usize::from(seq - 1)] = true;
        let prefix = received.iter().take_while(|&&seen| seen).count();
        if prefix > previous_prefix {
            // All permutations end the group with the lowest sequence,
            // which requests an ACK and draws exactly one.
            let first = u32::try_from(prefix + 1).unwrap();
            ack_fields(
                &script.ack(AckResult::Accepted),
                1,
                first,
                u32::from(seq),
                100 + u32::from(seq),
            );
        }
        previous_prefix = prefix;
        assert!(script.send().is_none());
    }
    completed(&mut script, &expected_reply, 46);
}

#[test]
fn cap_counts_prefix_and_gaps_and_purges_without_a_final_ack() {
    for (cap, kept) in [(2, false), (3, true)] {
        let (mut script, req) = call(cap);
        script.read(0, &data(&req, 1, 2, b"a"));
        script.read(1, &data(&req, 3, 4, b"c"));
        script.read(2, &data(&req, 2, 0, b"b"));
        if kept {
            completed(&mut script, b"abc", 2);
            ack_fields(&script.ack(AckResult::Accepted), 1, 2, 1, 101);
            ack_fields(&script.ack(AckResult::Refused), 8, 4, 3, 0);
        } else {
            script.outcome(CALL, Outcome::Failed(Failure::ReplyTooLarge, true));
        }
        assert!(script.send().is_none());
    }
    let (mut script, req) = call(1);
    script.read(0, &data(&req, 1, 0, b"a"));
    script.read(1, &data(&req, 3, 4, b"c"));
    script.outcome(CALL, Outcome::Failed(Failure::ReplyTooLarge, true));
    assert!(script.send().is_none());
    let (mut script, req) = call(0);
    script.read(0, &data(&req, 1, 4, b""));
    completed(&mut script, b"", 0);
}

#[test]
fn ack_checks_ranges_before_backwards_and_mismatches_after_acceptance() {
    let (mut script, req) = call(1);
    script.read(1, &peer_ack(&req, 2, 8, &[]));
    for (first, entries, reason) in [
        (0, &[][..], DropReason::AckInvalid),
        (3, &[][..], DropReason::AckInvalid),
        (1, &[1, 1][..], DropReason::AckInvalid),
        (1, &[1, 0][..], DropReason::AckBackwards),
    ] {
        let mut ack = peer_ack(&req, first, 6, entries);
        ack[23] = 9;
        ack[27] = 2;
        let before = script.machine.counts().dropped(reason);
        script.read(2, &ack);
        assert_eq!(script.machine.counts().dropped(reason), before + 1);
    }
    let mut ack = peer_ack(&req, 2, 6, &[]);
    ack[23] = 9;
    ack[27] = 2;
    script.read(3, &ack[..64]);
    ack[21] |= 8;
    script.read(4, &ack[..28]);
    assert_eq!(script.machine.counts().dropped(DropReason::AckShort), 1);
    assert_eq!(
        script.machine.counts().dropped(DropReason::AckTrailerCount),
        1
    );
    assert_eq!(script.machine.counts().service_mismatch, 0);
    assert_eq!(script.machine.counts().security_index_mismatch, 0);
    assert!(script.send().is_none());
    ack[21] &= !8;
    script.read(5, &ack);
    assert_eq!(script.machine.counts().service_mismatch, 1);
    assert_eq!(script.machine.counts().security_index_mismatch, 1);
    ack_fields(&script.ack(AckResult::Refused), 7, 1, 0, 73);
    script.read(254, &ack);
    assert!(script.send().is_none());
    script.read(255, &ack);
    ack_fields(&script.ack(AckResult::Accepted), 7, 1, 0, 73);
    script.read(300, &data(&req, 2, 0, b"b"));
    script.read(505, &ack);
    assert!(script.send().is_none());
}

#[test]
fn duplicate_and_window_feedback_hear_without_overwriting_or_acking() {
    let (mut script, req) = call(3);
    script.read(0, &data(&req, 3, 4, b"c"));
    script.read(1, &data(&req, 3, 2, b"z"));
    script.read(2, &data(&req, 33, 2, b"z"));
    script.read(3, &data(&req, 2, 4, b"z"));
    script.read(4, &data(&req, 4, 0, b"z"));
    script.read(5, &data(&req, 0, 0, b"z"));
    assert_eq!(script.machine.counts().dropped(DropReason::AfterLast), 2);
    assert_eq!(script.machine.counts().dropped(DropReason::BadSequence), 1);
    let mut duplicate = data(&req, 3, 2, b"z");
    duplicate[27] = 7;
    script.read(59_000, &duplicate);
    assert_eq!(script.machine.counts().service_mismatch, 1);
    assert_eq!(script.machine.due().1, Some(stamp(119_000).awake));
    assert!(script.send().is_none());
    script.read(60_000, &data(&req, 1, 0, b"a"));
    script.read(60_001, &data(&req, 2, 0, b"b"));
    completed(&mut script, b"abc", 60_001);
    ack_fields(&script.ack(AckResult::Accepted), 8, 4, 3, 0);
}

#[test]
fn abort_matches_the_whole_live_tuple_and_purges_ack_only_for_its_call() {
    let (mut script, req) = call(3);
    script.read(0, &data(&req, 1, 2, b"a"));
    let matching = abort(&req, -1);
    for (offset, mask) in [(0, 128), (3, 1), (7, 4), (7, 1), (11, 2), (21, 1)] {
        let mut spoof = matching.clone();
        spoof[offset] ^= mask;
        script.read(1, &spoof[..28]);
    }
    let mut other_local = LOCAL;
    other_local.1.0 += 1;
    let mut other_port = PEER;
    other_port.0.set_port(7001);
    let other_address = Peer(SocketAddr::V4(SocketAddrV4::new(
        Ipv4Addr::new(192, 0, 2, 2),
        7000,
    )));
    for (local, peer) in [
        (other_local, PEER),
        (LOCAL, other_port),
        (LOCAL, other_address),
        ((AddrFamily::V6, LOCAL.1), PEER),
    ] {
        script.at(
            1,
            Input::Read {
                local,
                peer,
                bytes: &matching[..28],
            },
        );
    }
    assert_eq!(
        script
            .machine
            .counts()
            .source(PEER.0.ip())
            .unwrap()
            .unmatched,
        9
    );
    assert_eq!(script.machine.counts().dropped(DropReason::AbortLength), 0);
    assert_eq!(script.machine.matched_aborts(HANDLE), Some(0));
    script.read(2, &matching[..28]);
    assert_eq!(script.machine.counts().dropped(DropReason::AbortLength), 1);
    script.read(3, &matching);
    let [Notice::Call(CALL, Outcome::Aborted(-1, via))] = script.notices.as_slice() else {
        panic!("unexpected verdicts: {:?}", script.notices);
    };
    assert_eq!(via.received, Some(stamp(3)));
    assert_eq!(script.machine.matched_aborts(HANDLE), Some(1));
    assert!(script.send().is_none());
}

#[test]
fn time_wins_over_abort_and_cancelled_or_closed_calls_do_not_match() {
    for read_input in READ_INPUTS {
        for control in [Input::Tick, Input::Cancel(CALL), Input::Close(HANDLE)] {
            let mut script = Script::opened();
            script.at(
                0,
                Input::Start(Start {
                    deadline: deadline(10_000),
                    timeout: Some(Duration::from_secs(10)),
                    ..start(HANDLE, CALL)
                }),
            );
            let req = script.handed(0, 0);
            script.at(0, read_input(&data(&req, 1, 2, b"a")));
            let (cause, count) = match control {
                Input::Cancel(_) => (Failure::Cancelled, Some(0)),
                Input::Close(_) => (Failure::Fenced, None),
                _ => (
                    Failure::DeadlineExceeded {
                        clock_failed: false,
                    },
                    Some(1),
                ),
            };
            if !matches!(control, Input::Tick) {
                script.at(10_000, control);
            }
            script.at(10_000, read_input(&abort(&req, -7)));
            script.outcome(CALL, Outcome::Failed(cause, true));
            assert_eq!(script.machine.matched_aborts(HANDLE), count);
            assert!(script.send().is_none());
        }
    }
}

#[test]
fn full_read_batch_leaves_time_and_acks_bounded_until_drain_ends() {
    for read_input in READ_INPUTS {
        let (mut script, req) = call(256);
        for seq in 1..=64 {
            // Repeated ordinary ticks with an undrained ACK can only use a
            // new timer that a separate read armed.
            let ms = u64::from(seq) * 100;
            script.at(ms, read_input(&data(&req, seq, 0, b"x")));
            script.at(ms + 100, Input::Tick);
            script.at(ms + 100, Input::Tick);
        }
        let bytes = data(&req, 65, 4, b"x");
        let read = || read_input(&bytes);
        assert_eq!(
            script
                .machine
                .step(Some(stamp(6500)), read(), &mut |_| panic!("full batch")),
            Err(DrainRequired)
        );
        script.at(6500, Input::Tick);
        for first in 2..=65 {
            ack_fields(&script.ack(AckResult::Accepted), 8, first, first - 1, 0);
        }
        assert_eq!(
            script
                .machine
                .step(Some(stamp(6500)), read(), &mut |_| panic!("partial drain")),
            Err(DrainRequired)
        );
        assert!(script.send().is_none());
        script.at(6500, read());
        completed(&mut script, &[b'x'; 65], 6500);
    }
}

#[test]
fn fills_and_drains_ack_queue_at_account_ceiling() {
    let account = Account::new(PROCESS_BYTES);
    let mut script = Script {
        machine: Machine::new().with_safety(&account).unwrap(),
        ..Script::default()
    };
    let mut first_request = Vec::new();
    let mut last_wire = [0; 12];
    for index in 1..=IDENTITIES {
        let identity = u32::try_from(index).unwrap();
        let handle = ConnId(u64::from(identity));
        // Make the last call's delayed ACK due one millisecond later.
        let ms = u64::from(index == IDENTITIES);
        script.at(ms, Input::Open(open(handle), &mut draw_pair(1, identity)));
        assert_eq!(script.notices.pop(), Some(Notice::Opened(handle, Ok(()))));
        script.at(ms, Input::Start(start(handle, CallId(handle.0))));
        let request = script.handed(ms, ms);
        script.read(ms, &data(&request, 1, 0, b"x"));
        // There is no ready ACK yet. Ending this drain resets the read batch.
        assert!(script.send().is_none());
        if index == IDENTITIES {
            last_wire.copy_from_slice(&request[..12]);
        }
        if handle == HANDLE {
            first_request = request;
        }
    }
    assert!(script.machine.identities_spent());
    script.at(100, Input::Tick);
    let last_sequence = u32::try_from(READ_BATCH).unwrap() + 1;
    for sequence in 2..=last_sequence {
        script.read(100, &data(&first_request, sequence, 2, b"x"));
    }

    let ordinary = account
        .reserve(account.ceiling() - account.reserved())
        .unwrap();
    let mut bytes = [0; PACKET_MAX];
    let mut no_notice = |notice| panic!("unexpected notice: {notice:?}");
    script.at(101, Input::Tick);
    for _ in 0..READ_BATCH + IDENTITIES {
        let send = script
            .machine
            .next_send(&mut bytes, &mut no_notice)
            .unwrap();
        assert_eq!(send.kind, SendKind::Ack);
        script.sent(send, SendResult::Ack(AckResult::Accepted));
    }
    assert_eq!(&bytes[..12], &last_wire);
    assert_eq!(bytes[44], 8);
    assert!(
        script
            .machine
            .next_send(&mut bytes, &mut no_notice)
            .is_none()
    );
    assert_eq!(script.notices, []);
    assert_eq!(account.reserved(), account.ceiling());
    drop(script);
    assert_eq!(account.reserved(), ordinary.bytes());
    drop(ordinary);
    assert_eq!(account.reserved(), 0);
}

#[test]
fn routed_initiator_abort_is_unmatched_and_leaves_the_call_live() {
    let (mut script, req) = call(1);
    let mut incoming = abort(&req, -7);
    incoming[21] = 1;
    script.at(1, routed(&incoming));
    assert_eq!(script.notices, []);
    assert_eq!(script.machine.matched_aborts(HANDLE), Some(0));
    let drops = script.machine.counts().source(PEER.0.ip()).unwrap();
    assert_eq!((drops.unmatched, drops.over_rate), (1, 0));
    script.at(2, routed(&data(&req, 1, 4, b"x")));
    completed(&mut script, b"x", 2);
}

#[test]
fn unmatched_rate_is_per_address_and_table_never_replaces_rows() {
    let (mut script, req) = call(1);
    let mut bad = abort(&req, -1);
    bad[11] = 2;
    for i in 0..101 {
        let mut peer = PEER;
        peer.0.set_port(7000 + i);
        script.at(
            999,
            Input::Read {
                local: LOCAL,
                peer,
                bytes: &bad,
            },
        );
        if i == 63 {
            assert!(script.send().is_none());
        }
    }
    script.read(1000, &bad);
    let row = script.machine.counts().source(PEER.0.ip()).unwrap();
    assert_eq!((row.unmatched, row.over_rate), (101, 1));
    assert!(script.send().is_none());
    for i in 0..=255 {
        let peer = Peer(SocketAddr::V4(SocketAddrV4::new(
            Ipv4Addr::new(198, 51, 100, i),
            7000,
        )));
        script.at(
            1000,
            Input::Read {
                local: LOCAL,
                peer,
                bytes: &bad,
            },
        );
        if i % 64 == 63 {
            assert!(script.send().is_none());
        }
    }
    assert_eq!(script.machine.counts().dropped(DropReason::Unmatched), 1);
    assert_eq!(script.machine.counts().source(PEER.0.ip()), Some(row));
    script.read(1001, &data(&req, 1, 4, b"x"));
    completed(&mut script, b"x", 1001);
}

#[test]
fn observed_abort_reaches_only_the_patched_live_call() {
    let (mut script, req) = call(3);
    let fixture = super::super::fixtures::read_fixture("rx-sr01.txt");
    let row = fixture
        .lines()
        .find(|line| line.contains("| ABORT body ffffffff |"))
        .unwrap();
    let (_, hex) = row.rsplit_once('|').unwrap();
    let mut packet = super::super::fixtures::packet_bytes(hex, "SR1 negative ABORT");
    script.read(1, &packet);
    assert_eq!(script.notices, []);
    packet[..12].copy_from_slice(&req[..12]);
    script.read(2, &packet);
    let [Notice::Call(CALL, Outcome::Aborted(-1, via))] = script.notices.as_slice() else {
        panic!("unexpected verdict: {:?}", script.notices);
    };
    assert_eq!(via.received, Some(stamp(2)));
    assert_eq!(script.machine.matched_aborts(HANDLE), Some(1));
}

#[test]
fn requested_ack_disarms_delay_and_ping_after_progress_is_silent() {
    let (mut script, req) = call(4);
    script.read(0, &data(&req, 1, 0, b"a"));
    script.read(60, &data(&req, 2, 2, b"b"));
    ack_fields(&script.ack(AckResult::Accepted), 1, 3, 2, 102);
    assert!(script.send().is_none());
    script.at(100, Input::Tick);
    assert!(script.send().is_none());
    script.read(200, &peer_ack(&req, 2, 6, &[]));
    assert!(script.send().is_none());
    script.read(201, &data(&req, 4, 0, b"d"));
    script.read(202, &data(&req, 3, 4, b"c"));
    assert_eq!(script.machine.counts().dropped(DropReason::AfterLast), 1);
    assert_eq!(script.notices, []);
}

#[test]
fn purged_ping_still_limits_responses_on_the_next_call() {
    let (mut script, req) = call(4);
    script.read(5, &peer_ack(&req, 1, 6, &[]));
    script.read(6, &abort(&req, -1));
    assert!(script.send().is_none());
    script.notices.clear();
    script.at(7, Input::Start(start(HANDLE, CallId(2))));
    let req = script.handed(7, 8);
    script.read(254, &peer_ack(&req, 1, 6, &[]));
    assert!(script.send().is_none());
    script.read(255, &peer_ack(&req, 1, 6, &[]));
    ack_fields(&script.ack(AckResult::Accepted), 7, 1, 0, 73);
}

#[test]
fn initiator_data_is_unmatched_and_close_purges_completion_ack() {
    let (mut script, req) = call(1);
    script.read(0, &data(&req, 1, 5, b"x"));
    assert_eq!(script.notices, []);
    assert_eq!(
        script
            .machine
            .counts()
            .source(PEER.0.ip())
            .unwrap()
            .unmatched,
        1
    );
    assert!(script.send().is_none());
    script.read(1, &data(&req, 1, 4, b"x"));
    completed(&mut script, b"x", 1);
    script.at(1, Input::Close(HANDLE));
    assert!(script.send().is_none());
}

#[test]
fn implicit_data_ack_moves_the_cumulative_position() {
    let (mut script, req) = call(2);
    script.read(1, &data(&req, 33, 0, b"b"));
    script.read(2, &peer_ack(&req, 1, 8, &[]));
    assert_eq!(script.machine.counts().dropped(DropReason::AckBackwards), 0);
    script.read(3, &data(&req, 2, 0, b"b"));
    script.read(4, &peer_ack(&req, 2, 8, &[]));
    assert_eq!(script.machine.counts().dropped(DropReason::AckBackwards), 0);
    script.read(5, &peer_ack(&req, 1, 8, &[]));
    assert_eq!(script.machine.counts().dropped(DropReason::AckBackwards), 1);
}

#[test]
fn pace_ack_at_60_ms_disarms_delay() {
    let (mut script, req) = call(3);
    script.read(0, &data(&req, 1, 0, b"a"));
    assert!(script.send().is_none());
    script.read(60, &data(&req, 2, 0, b"b"));
    ack_fields(&script.ack(AckResult::Accepted), 8, 3, 2, 0);
    assert!(script.send().is_none());
    script.at(100, Input::Tick);
    assert!(script.send().is_none());
    assert_eq!(script.notices, []);
}

#[test]
fn pace_ack_at_100_ms_wins_over_due_timer() {
    let (mut script, req) = call(3);
    script.read(0, &data(&req, 1, 0, b"a"));
    script.read(100, &data(&req, 2, 0, b"b"));
    assert_ne!(script.machine.due().1, Some(stamp(100).awake));
    script.at(100, Input::Tick);
    ack_fields(&script.ack(AckResult::Accepted), 8, 3, 2, 0);
    assert!(script.send().is_none());
    assert_eq!(script.notices, []);
}

#[test]
fn requested_ack_on_data_1_resets_pace_before_send() {
    let (mut script, req) = call(3);
    script.read(0, &data(&req, 1, 2, b"a"));
    script.read(60, &data(&req, 2, 0, b"b"));
    ack_fields(&script.ack(AckResult::Accepted), 1, 2, 1, 101);
    assert!(script.send().is_none());
    script.at(100, Input::Tick);
    assert!(script.send().is_none());
    script.at(160, Input::Tick);
    ack_fields(&script.ack(AckResult::Accepted), 8, 3, 2, 0);
    assert!(script.send().is_none());
    assert_eq!(script.notices, []);
}

#[test]
fn pace_ack_waits_until_the_last_gap_closes() {
    let (mut script, req) = call(6);
    for sequence in [1, 3, 4, 6, 2, 5] {
        script.read(0, &data(&req, sequence, 0, b"x"));
    }
    ack_fields(&script.ack(AckResult::Accepted), 8, 7, 6, 0);
    assert!(script.send().is_none());
    script.at(100, Input::Tick);
    assert!(script.send().is_none());
    assert_eq!(script.notices, []);
}

#[test]
fn queued_pace_acks_precede_completion_ack() {
    for final_flag in [4, 6] {
        let (mut script, req) = call(5);
        for seq in 1..=5 {
            script.read(
                0,
                &data(&req, seq, if seq == 5 { final_flag } else { 0 }, b"x"),
            );
        }
        completed(&mut script, b"xxxxx", 0);
        for first in [3, 5] {
            let (action, bytes) = script.send().unwrap();
            assert_eq!(action.kind, SendKind::Ack);
            assert!(!action.completion);
            ack_fields(&bytes, 8, first, first - 1, 0);
            script.sent(action, SendResult::Ack(AckResult::Accepted));
        }
        let (action, bytes) = script.send().unwrap();
        assert_eq!(action.kind, SendKind::Ack);
        assert_eq!(action.completion, final_flag == 4);
        let (reason, echo) = if final_flag == 4 { (8, 0) } else { (1, 105) };
        ack_fields(&bytes, reason, 6, 5, echo);
        script.sent(action, SendResult::Ack(AckResult::Accepted));
        assert!(script.send().is_none());
        script.at(100, Input::Tick);
        assert!(script.send().is_none());
        script.read(101, &data(&req, 5, final_flag, b"x"));
        assert!(script.send().is_none());
        assert_eq!(script.notices, []);
    }
}

#[test]
fn lost_pace_ack_keeps_queued_baseline() {
    let (mut script, req) = call(4);
    script.read(0, &data(&req, 1, 0, b"a"));
    script.read(60, &data(&req, 2, 0, b"b"));
    ack_fields(&script.ack(AckResult::Lost), 8, 3, 2, 0);
    script.read(80, &data(&req, 2, 0, b"b"));
    assert!(script.send().is_none());
    script.read(90, &data(&req, 3, 0, b"c"));
    assert!(script.send().is_none());
    for ms in [100, 189] {
        script.at(ms, Input::Tick);
        assert!(script.send().is_none());
    }
    script.at(190, Input::Tick);
    script.read(191, &data(&req, 4, 0, b"d"));
    ack_fields(&script.ack(AckResult::Accepted), 8, 4, 3, 0);
    assert!(script.send().is_none());
    script.at(291, Input::Tick);
    ack_fields(&script.ack(AckResult::Accepted), 8, 5, 4, 0);
    assert!(script.send().is_none());
    assert_eq!(script.notices, []);
}

#[track_caller]
fn growing_window(packets: u32, counts: [u32; 3]) {
    for (pattern, count) in counts.into_iter().enumerate() {
        let reply: Vec<_> = (1..=packets)
            .map(|seq| u8::try_from(seq).unwrap())
            .collect();
        let (mut script, req) = call(reply.len());
        let mut first = 1;
        let mut next = 1;
        let mut window = 2;
        let mut full_burst_end = window;
        let mut acked = 0;
        let mut ms = 0;
        while next <= packets {
            let end = (first + window - 1).min(packets);
            for seq in next..=end {
                let requested = pattern == 2 || pattern == 1 && seq == 1;
                let flags = u8::from(requested) * 2 + u8::from(seq == packets) * 4;
                script.read(
                    ms,
                    &data(&req, seq, flags, &reply[(seq - 1) as usize..seq as usize]),
                );
            }
            next = end + 1;
            script.at(ms, Input::Tick);
            let mut reported = first;
            while let Some((action, bytes)) = script.send() {
                assert_eq!(action.kind, SendKind::Ack);
                acked += 1;
                let previous = match pattern {
                    0 => acked * 2,
                    1 => acked * 2 - 1,
                    _ => acked,
                }
                .min(packets);
                let requested = pattern == 2 || pattern == 1 && previous == 1;
                let (reason, echo) = if requested {
                    (1, 100 + previous)
                } else {
                    (8, 0)
                };
                ack_fields(&bytes, reason, previous + 1, previous, echo);
                reported = u32::from_be_bytes(bytes[32..36].try_into().unwrap());
                script.sent(action, SendResult::Ack(AckResult::Accepted));
            }
            // Only an ACK accepted by the socket opens the next burst.
            assert!(
                reported > first && reported <= next,
                "{packets} packets, flag pattern {pattern}, window ending at {end}, ACK first {reported}"
            );
            first = reported;
            if reported > full_burst_end {
                window = (window * 2).min(32);
                full_burst_end = reported + window - 1;
            }
            ms += 1;
        }
        assert!(ms < 100, "sender must never wait for an ACK timer");
        assert_eq!(acked, count, "{packets} packets, flag pattern {pattern}");
        completed(&mut script, &reply, ms - 1);
        script.at(ms + 100, Input::Tick);
        assert!(script.send().is_none());
        assert_eq!(script.notices, []);
    }
}

#[test]
fn growing_window_1_packet_completes_without_ack_timer() {
    growing_window(1, [1, 1, 1]);
}

#[test]
fn growing_window_2_packets_complete_without_ack_timer() {
    growing_window(2, [1, 2, 2]);
}

#[test]
fn growing_window_3_packets_complete_without_ack_timer() {
    growing_window(3, [2, 2, 3]);
}

#[test]
fn growing_window_8_packets_complete_without_ack_timer() {
    growing_window(8, [4, 5, 8]);
}

#[test]
fn growing_window_47_packets_complete_without_ack_timer() {
    growing_window(47, [24, 24, 47]);
}

#[test]
fn growing_window_187_packets_complete_without_ack_timer() {
    growing_window(187, [94, 94, 187]);
}
