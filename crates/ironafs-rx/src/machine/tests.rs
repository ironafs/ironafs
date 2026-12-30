// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Transmit cursor boundaries that would take billions of public steps.
//! Allocation evidence uses the observed run in `ironafs_test_support::allocations`.

use alloc::vec::Vec;
use core::net::{Ipv4Addr, SocketAddr, SocketAddrV4};

use ironafs_time::{Deadline, Doubt, WallTime};

use super::*;
use crate::{EndpointGeneration, Peer, ServiceId};

const HANDLE: ConnId = ConnId(1);
const CALL: CallId = CallId(1);
const NOW: Stamp = Stamp {
    boot: BootInstant::from_nanos(0),
    awake: AwakeInstant::from_nanos(0),
    wall: WallTime::UNIX_EPOCH,
    doubt: Doubt { boot: 0, awake: 0 },
    episodes: 0,
};

#[test]
fn each_open_reservation_can_fail_without_spending_an_identity() {
    let (opened, _) = open_and_args();
    let open = opened.live.get(&4).unwrap().open;
    for refused in 0..3 {
        let mut machine = Machine::new();
        let mut limits = [IDENTITIES; 3];
        limits[refused] = 0;
        machine.open_limits = Some(limits);
        let mut draw = |out: &mut [u8; 8]| {
            *out = [0, 0, 0, 1, 0, 0, 0, 1];
            true
        };
        assert_eq!(machine.open(open, &mut draw), Err(OpenError::Allocation));
        assert_eq!(machine.counts().bound, 0, "reservation {refused}");
        assert!(machine.pairs.is_empty());
        assert!(machine.live.is_empty());
        assert!(machine.handles.is_empty());
        machine.open_limits = None;
        assert_eq!(machine.open(open, &mut draw), Ok(()));
    }
}

#[expect(
    clippy::disallowed_methods,
    reason = "rule 7: the test supplies its clock"
)]
fn open_and_args() -> (Machine<'static>, Start<'static>) {
    let mut machine = Machine::new();
    let open = Open {
        handle: HANDLE,
        local: (AddrFamily::V4, EndpointGeneration(1)),
        peer: Peer(SocketAddr::V4(SocketAddrV4::new(Ipv4Addr::LOCALHOST, 7000))),
        service: ServiceId(1),
        permit: 1,
    };
    let draw = &mut |out: &mut [u8; 8]| {
        *out = [0, 0, 0, 1, 0, 0, 0, 1];
        true
    };
    assert_eq!(machine.open(open, draw), Ok(()));
    let deadline = Deadline::boot_after(&NOW, &NOW, Duration::from_secs(10)).unwrap();
    (
        machine,
        Start {
            handle: HANDLE,
            call: CALL,
            request: b"x",
            request_cap: 1,
            reply_cap: 1,
            deadline,
            timeout: None,
            keepalive: false,
        },
    )
}

/// Hands off the request and returns a one-octet DATA reply to it.
fn hand_off(machine: &mut Machine<'_>) -> Vec<u8> {
    let mut bytes = [0; PACKET_MAX];
    let send = machine
        .next_send(&mut bytes, &mut |_| panic!("unexpected notice"))
        .unwrap();
    assert!(machine.sent(
        send.id,
        SendResult::Request(RequestResult::Accepted(Bracket {
            pre: Some(NOW),
            post: Some(NOW)
        })),
        &mut |_| panic!("unexpected notice")
    ));
    let mut packet = bytes[..29].to_vec();
    packet[21] = 0;
    packet
}

#[test]
fn call_number_stops_at_signed_limit_and_serial_wraps_to_one() {
    let (mut machine, args) = open_and_args();
    let conn = machine.live.get_mut(&4).unwrap();
    conn.number = NUMBER_MAX - 1;
    conn.serial = u32::MAX;
    assert_eq!(
        machine.start(Some(NOW), args, &mut |_| panic!("unexpected notice")),
        Ok(())
    );
    let mut bytes = [0; PACKET_MAX];
    let send = machine
        .next_send(&mut bytes, &mut |_| panic!("unexpected notice"))
        .unwrap();
    assert_eq!(&bytes[8..12], &NUMBER_MAX.to_be_bytes());
    assert_eq!(&bytes[16..20], &1_u32.to_be_bytes());
    let mut notices = Vec::new();
    assert!(machine.sent(
        send.id,
        SendResult::Request(RequestResult::Refused),
        &mut |n| notices.push(n)
    ));
    let next = Start {
        call: CallId(2),
        ..args
    };
    assert_eq!(
        machine.start(Some(NOW), next, &mut |_| panic!("unexpected notice")),
        Err(Failure::StartRefused)
    );
    assert!(machine.live.is_empty());
    assert!(!machine.handles.contains_key(&HANDLE));
    assert!(machine.pairs.contains_key(&(1, 4)));
}

#[test]
fn encoder_refusal_ends_queued_call_without_a_send() {
    let (mut machine, args) = open_and_args();
    assert_eq!(
        machine.start(Some(NOW), args, &mut |_| panic!("unexpected notice")),
        Ok(())
    );
    machine.live.get_mut(&4).unwrap().epoch = 0x8000_0000;
    let mut notices = Vec::new();
    assert!(
        machine
            .next_send(&mut [0; PACKET_MAX], &mut |n| notices.push(n))
            .is_none()
    );
    assert_eq!(
        notices,
        [Notice::Call(
            CALL,
            Outcome::Failed(Failure::ProtocolViolation, false)
        )]
    );
    assert!(
        machine
            .next_send(&mut [0; PACKET_MAX], &mut |_| panic!("second verdict"))
            .is_none()
    );
}

#[test]
fn one_octet_data_grows_reply_geometrically_up_to_cap() {
    let (mut machine, args) = open_and_args();
    let cap = 257;
    machine
        .start(
            Some(NOW),
            Start {
                reply_cap: cap,
                ..args
            },
            &mut |_| panic!("unexpected notice"),
        )
        .unwrap();
    let mut packet = hand_off(&mut machine);
    let mut bytes = [0; PACKET_MAX];
    let open = machine.live.get(&4).unwrap().open;
    let mut capacities = Vec::new();
    let mut acks = 0;
    for sequence in 1..=257_u32 {
        packet[12..16].copy_from_slice(&sequence.to_be_bytes());
        machine
            .step(
                Some(NOW),
                Input::Read {
                    local: open.local,
                    peer: open.peer,
                    bytes: &packet,
                },
                &mut |_| panic!("unexpected notice"),
            )
            .unwrap();
        let call = machine.live.get(&4).unwrap().call.as_ref().unwrap();
        let capacity = call.reply.prefix.capacity();
        if capacities.last() != Some(&capacity) {
            capacities.push(capacity);
        }
        if let Some(ack) = machine.next_send(&mut bytes, &mut |_| panic!("unexpected notice")) {
            assert_eq!(ack.kind, SendKind::Ack);
            assert!(
                machine.sent(ack.id, SendResult::Ack(AckResult::Accepted), &mut |_| {
                    panic!("unexpected notice")
                })
            );
            acks += 1;
        }
    }
    assert_eq!(acks, 128);
    assert_eq!(capacities, [1, 2, 4, 8, 16, 32, 64, 128, 256, cap]);
}

#[test]
fn full_ack_queue_ends_the_call_instead_of_growing() {
    let (mut machine, args) = open_and_args();
    assert_eq!(
        machine.start(
            Some(NOW),
            Start {
                reply_cap: 2,
                ..args
            },
            &mut |_| panic!("unexpected notice")
        ),
        Ok(())
    );
    let mut packet = hand_off(&mut machine);
    packet[21] = 2; // Each packet asks for an ACK at once.
    let open = machine.live.get(&4).unwrap().open;
    let limit = 4_160;
    // One place is left, for the first packet's ACK.
    machine.acks.extend((1..limit).map(|_| QueuedAck {
        open,
        call: CallId(2),
        bytes: [0; PLAIN_ACK_SIZE],
        completion: false,
    }));
    let mut notices = Vec::new();
    for (sequence, ended, queued) in [(1, 0, limit), (2, 1, limit - 1)] {
        packet[15] = sequence;
        packet[19] = 100 + sequence;
        let nanos = u64::from(sequence - 1) * 1_000_000;
        machine
            .step(
                Some(Stamp {
                    awake: AwakeInstant::from_nanos(nanos),
                    boot: BootInstant::from_nanos(nanos),
                    ..NOW
                }),
                Input::Read {
                    local: open.local,
                    peer: open.peer,
                    bytes: &packet,
                },
                &mut |notice| notices.push(notice),
            )
            .unwrap();
        assert_eq!((notices.len(), machine.acks.len()), (ended, queued));
        if sequence == 1 {
            let ack = machine.acks.back().unwrap();
            assert_eq!(ack.call, CALL);
            assert_eq!(
                &ack.bytes[32..46],
                &[0, 0, 0, 2, 0, 0, 0, 1, 0, 0, 0, 101, 1, 0]
            );
        }
    }
    assert_eq!(
        notices,
        [Notice::Call(
            CALL,
            Outcome::Failed(Failure::ProtocolViolation, true)
        )]
    );
    assert!(machine.acks.iter().all(|ack| ack.call == CallId(2)));
    let mut bytes = [0; PACKET_MAX];
    for _ in 1..limit {
        let send = machine
            .next_send(&mut bytes, &mut |_| panic!("unexpected notice"))
            .unwrap();
        assert_eq!(send.call, CallId(2));
        assert!(machine.sent(
            send.id,
            SendResult::Ack(AckResult::Accepted),
            &mut |_| panic!("unexpected notice")
        ));
    }
    assert!(
        machine
            .next_send(&mut bytes, &mut |_| panic!("unexpected notice"))
            .is_none()
    );
}

#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "rule 7: the test supplies its stamps"
)]
fn guard_expiry_ends_the_due_call_without_waking_the_blocked_request() {
    let (mut machine, args) = open_and_args();
    let other = Open {
        handle: ConnId(2),
        ..machine.live.get(&4).unwrap().open
    };
    assert_eq!(
        machine.open(other, &mut |out| {
            *out = [0, 0, 0, 2, 0, 0, 0, 2];
            true
        }),
        Ok(())
    );
    let later = Deadline::boot_after(&NOW, &NOW, Duration::from_secs(20)).unwrap();
    let blocked = Start {
        handle: other.handle,
        call: CallId(2),
        deadline: later,
        ..args
    };
    machine
        .start(Some(NOW), blocked, &mut |_| panic!("unexpected notice"))
        .unwrap();
    let action = machine
        .next_send(&mut [0; PACKET_MAX], &mut |_| panic!("unexpected notice"))
        .unwrap();
    assert!(machine.sent(
        action.id,
        SendResult::Request(RequestResult::Blocked(Some(AwakeInstant::from_nanos(
            9_000_000_000
        )))),
        &mut |_| panic!("unexpected notice"),
    ));
    machine
        .start(Some(NOW), args, &mut |_| panic!("unexpected notice"))
        .unwrap();

    let pre = Stamp {
        boot: BootInstant::from_nanos(10_000_000_000),
        awake: AwakeInstant::from_nanos(10_000_000_000),
        ..NOW
    };
    let mut notices = Vec::new();
    machine
        .expire_calls(pre, &mut |notice| notices.push(notice))
        .unwrap();
    assert_eq!(
        notices,
        [Notice::Call(
            CALL,
            Outcome::Failed(
                Failure::DeadlineExceeded {
                    clock_failed: false
                },
                false
            )
        )]
    );
    assert!(
        machine
            .next_send(&mut [0; PACKET_MAX], &mut |_| panic!("unexpected notice"))
            .is_none()
    );
    assert_eq!(
        machine.due().1,
        Some(AwakeInstant::from_nanos(10_000_000_000))
    );
}

#[test]
fn creating_and_draining_ack_at_queue_limit_allocates_nothing() {
    use ironafs_test_support::allocations::AllocationProbe;

    AllocationProbe::verify();
    let account = Account::new(ironafs_budget::PROCESS_BYTES);
    let (machine, args) = open_and_args();
    let mut machine = machine.with_safety(&account).unwrap();
    machine
        .start(Some(NOW), args, &mut |_| panic!("unexpected notice"))
        .unwrap();
    let _request = hand_off(&mut machine);
    let conn = machine.live.get(&4).unwrap();
    let open = conn.open;
    let header = SendHeader {
        epoch: conn.epoch,
        connection: conn.id,
        call: conn.number,
        serial: 22,
        service: open.service,
    };
    let mut ping = [0; PLAIN_ACK_SIZE];
    packet::encode_ack(header, OutgoingAck::PingResponse { serial: 2 }, &mut ping).unwrap();
    ping[21] = 2;
    ping[44] = 6;
    let limit = READ_BATCH + IDENTITIES;
    machine.acks.extend((1..limit).map(|_| QueuedAck {
        open,
        call: CallId(2),
        bytes: [0; PLAIN_ACK_SIZE],
        completion: false,
    }));
    let _ordinary = account
        .reserve(account.ceiling() - account.reserved())
        .unwrap();
    let before = AllocationProbe::count();
    machine
        .step(
            Some(NOW),
            Input::Read {
                local: open.local,
                peer: open.peer,
                bytes: &ping,
            },
            &mut |_| panic!("unexpected notice"),
        )
        .unwrap();
    assert_eq!(machine.acks.len(), limit);
    let mut bytes = [0; PACKET_MAX];
    for _ in 0..limit {
        let send = machine
            .next_send(&mut bytes, &mut |_| panic!("unexpected notice"))
            .unwrap();
        assert_eq!(send.kind, SendKind::Ack);
        assert!(machine.sent(
            send.id,
            SendResult::Ack(AckResult::Accepted),
            &mut |_| panic!("unexpected notice"),
        ));
    }
    AllocationProbe::unchanged(before);
    assert_eq!(bytes[44], 7);
    assert!(machine.acks.is_empty());
}

#[test]
fn moved_machine_keeps_its_safety_charge() {
    let account = Account::new(ironafs_budget::PROCESS_BYTES);
    let mut machine = Machine::new().with_safety(&account).unwrap();
    let bytes = account.reserved();
    assert!(bytes > 0);
    let moved = mem::take(&mut machine);
    drop(machine);
    assert_eq!(account.reserved(), bytes);
    drop(moved);
    assert_eq!(account.reserved(), 0);
}

#[test]
fn machine_refuses_second_safety_installation() {
    let account = Account::new(ironafs_budget::PROCESS_BYTES);
    let machine = Machine::new().with_safety(&account).unwrap();
    assert_eq!(
        machine.with_safety(&account).unwrap_err(),
        ReserveError::Busy
    );
    assert_eq!(account.reserved(), 0);
}
