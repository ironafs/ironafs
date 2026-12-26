// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Transmit cursor boundaries that would take billions of public steps.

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

#[expect(
    clippy::disallowed_methods,
    reason = "rule 7: the test supplies its clock"
)]
fn open_and_args() -> (Machine, Start<'static>) {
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
    assert!(machine.pairs.contains(&(1, 4)));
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
    let open = machine.live.get(&4).unwrap().open;
    let mut capacities = Vec::new();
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
        assert!(
            machine
                .next_send(&mut bytes, &mut |_| panic!("unexpected notice"))
                .is_none()
        );
    }
    assert_eq!(capacities, [1, 2, 4, 8, 16, 32, 64, 128, 256, cap]);
}
