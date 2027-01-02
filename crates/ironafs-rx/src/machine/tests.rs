// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Transmit cursor boundaries that would take billions of public steps.

use alloc::{rc::Rc, vec::Vec};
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

fn open_and_args() -> (Machine<'static>, Start<'static>) {
    open_for_args(Machine::new())
}

#[expect(
    clippy::disallowed_methods,
    reason = "rule 7: the test supplies its clock"
)]
fn open_for_args(machine: Machine<'_>) -> (Machine<'_>, Start<'static>) {
    let mut machine = machine;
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
        machine.start(Some(NOW), args, false, &mut |_| panic!("unexpected notice")),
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
        machine.start(Some(NOW), next, false, &mut |_| panic!("unexpected notice")),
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
        machine.start(Some(NOW), args, false, &mut |_| panic!("unexpected notice")),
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
            false,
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
    let account = Account::new(ironafs_budget::PROCESS_BYTES);
    let (mut machine, args) = open_for_args(Machine::new().with_safety(&account).unwrap());
    assert_eq!(
        machine.start(
            Some(NOW),
            Start {
                reply_cap: 2,
                ..args
            },
            false,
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
    let capacity = machine.acks.capacity();
    let address = machine.acks.as_slices().0.as_ptr();
    let ordinary = account
        .reserve(account.ceiling() - account.reserved())
        .unwrap();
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
        assert_eq!(machine.acks.capacity(), capacity);
        assert_eq!(machine.acks.as_slices().0.as_ptr(), address);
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
    for index in 0..limit - 1 {
        assert_eq!(
            core::ptr::from_ref(machine.acks.front().unwrap()),
            address.wrapping_add(index)
        );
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
    assert_eq!(machine.acks.capacity(), capacity);
    assert_eq!(account.reserved(), account.ceiling());
    drop(machine);
    assert_eq!(account.reserved(), ordinary.bytes());
    drop(ordinary);
    assert_eq!(account.reserved(), 0);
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
        .start(Some(NOW), blocked, false, &mut |_| {
            panic!("unexpected notice")
        })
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
        .start(Some(NOW), args, false, &mut |_| panic!("unexpected notice"))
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

#[test]
fn downgraded_request_drops_its_vector_at_first_hand_off() {
    let account = Account::new(ironafs_budget::PROCESS_BYTES);
    let (mut machine, args) = open_for_args(Machine::new().with_safety(&account).unwrap());
    let _occupied = account
        .reserve(account.ceiling() - account.reserved())
        .unwrap();
    machine
        .start(Some(NOW), args, true, &mut |_| panic!("unexpected notice"))
        .unwrap();
    let _ = hand_off(&mut machine);
    let call = machine.live.get(&4).unwrap().call.as_ref().unwrap();
    assert_eq!(call.first_sent, Some(NOW));
    assert!(call.request.is_none());
}

#[test]
fn accepted_reply_releases_retained_request_for_prefix_or_gap() {
    let charges = [1_u32, 2].map(|sequence| {
        let account = Rc::new(Account::new(ironafs_budget::PROCESS_BYTES));
        let (mut machine, args) = open_for_args(Machine::new().with_safety(&account).unwrap());
        let base = account.reserved();
        machine
            .start(Some(NOW), args, true, &mut |_| panic!("unexpected notice"))
            .unwrap();
        let mut packet = hand_off(&mut machine);
        let conn = machine.live.get_mut(&4).unwrap();
        let call = conn.call.as_mut().unwrap();
        let real_capacity = call.request.as_ref().unwrap().bytes.capacity();
        assert!(real_capacity >= args.request.len());
        assert_eq!(account.reserved(), base + real_capacity);
        packet[12..16].copy_from_slice(&sequence.to_be_bytes());
        let (local, peer) = (conn.open.local, conn.open.peer);
        call.reply.storage_probe = Some((account.clone(), None));
        machine
            .step(
                Some(NOW),
                Input::Read {
                    local,
                    peer,
                    bytes: &packet,
                },
                &mut |_| panic!("unexpected notice"),
            )
            .unwrap();
        let call = machine.live.get_mut(&4).unwrap().call.as_mut().unwrap();
        let (_, observed) = call.reply.storage_probe.take().unwrap();
        assert!(call.request.is_none());
        observed.and_then(|charge| charge.checked_sub(base))
    });
    assert_eq!(
        charges,
        [Some(0), Some(0)],
        "request charge at prefix and gap storage"
    );
}

#[test]
fn resend_attempt_counter_saturates() {
    let (mut machine, args) = open_and_args();
    machine
        .start(Some(NOW), args, true, &mut |_| panic!("unexpected notice"))
        .unwrap();
    let _ = hand_off(&mut machine);
    machine.counts.request_retransmits = u64::MAX;
    let now = Stamp {
        boot: BootInstant::from_nanos(1_000_000_000),
        awake: AwakeInstant::from_nanos(1_000_000_000),
        ..NOW
    };
    machine
        .step(Some(now), Input::Tick, &mut |_| panic!("unexpected notice"))
        .unwrap();
    let send = machine
        .next_send(&mut [0; PACKET_MAX], &mut |_| panic!("unexpected notice"))
        .unwrap();
    assert!(machine.sent(
        send.id,
        SendResult::RequestResend(ResendResult::Attempted(Some(now.awake))),
        &mut |_| panic!("unexpected notice")
    ));
    assert_eq!(machine.counts.request_retransmits, u64::MAX);
}

#[test]
fn used_machine_refuses_account_attachment() {
    let account = Account::new(ironafs_budget::PROCESS_BYTES);
    let (mut machine, start) = open_and_args();
    machine
        .start(Some(NOW), start, true, &mut |_| panic!("start refused"))
        .unwrap();
    assert!(matches!(
        machine.with_safety(&account),
        Err(ReserveError::Busy)
    ));
    assert_eq!(account.reserved(), 0);
}

#[test]
fn live_table_funds_old_and_replacement_capacity_before_opening() {
    let account = Account::new(ironafs_budget::PROCESS_BYTES);
    let (opened, _) = open_and_args();
    let open = opened.live.get(&4).unwrap().open;
    let mut machine = Machine::new().with_safety(&account).unwrap();
    let safety = account.reserved();
    let slot = size_of::<(u32, Connection<'_>)>();
    assert_eq!(machine.live.capacity(), 0);
    let mut draw = |bytes: &mut [u8; 8]| {
        *bytes = [0, 0, 0, 1, 0, 0, 0, 1];
        true
    };
    machine.open(open, &mut draw).unwrap();
    assert_eq!(account.reserved(), safety + slot);
    let second = Open {
        handle: ConnId(2),
        ..open
    };
    let mut draw_second = |bytes: &mut [u8; 8]| {
        *bytes = [0, 0, 0, 1, 0, 0, 0, 2];
        true
    };
    let pressure = account
        .reserve(account.ceiling() - account.reserved() - (2 * slot - 1))
        .unwrap();
    assert_eq!(
        machine.open(second, &mut draw_second),
        Err(OpenError::Allocation)
    );
    assert_eq!(machine.live.capacity(), 1);
    assert_eq!(machine.pairs.len(), 1);
    drop(pressure);

    // Live capacity grows before the last identity table can refuse.
    machine.open_limits = Some([IDENTITIES, IDENTITIES, 1]);
    assert_eq!(
        machine.open(second, &mut draw_second),
        Err(OpenError::Allocation)
    );
    assert_eq!(machine.live.capacity(), 2);
    assert_eq!(machine.live.len(), 1);
    assert_eq!(machine.handles.len(), 1);
    assert_eq!(machine.pairs.len(), 1);
    assert_eq!(account.reserved(), safety + 2 * slot);
    machine.open_limits = None;
    machine.open(second, &mut draw_second).unwrap();
    assert_eq!(account.reserved(), safety + 2 * slot);
    machine.close(HANDLE, &mut |_| {});
    assert_eq!(account.reserved(), safety + 2 * slot);
    drop(machine);
    assert_eq!(account.reserved(), 0);
}

#[test]
fn terminal_resend_cutoff_preserves_call_and_queued_ack() {
    let account = Account::new(ironafs_budget::PROCESS_BYTES);
    let (mut machine, args) = open_for_args(Machine::new().with_safety(&account).unwrap());
    machine
        .start(Some(NOW), args, true, &mut |_| panic!("unexpected notice"))
        .unwrap();
    let _ = hand_off(&mut machine);
    let now = Stamp {
        boot: BootInstant::from_nanos(1_000_000_000),
        awake: AwakeInstant::from_nanos(1_000_000_000),
        ..NOW
    };
    machine
        .step(Some(now), Input::Tick, &mut |_| panic!("unexpected notice"))
        .unwrap();
    let mut output = [0; PACKET_MAX];
    let resend = machine
        .next_send(&mut output, &mut |_| panic!("unexpected notice"))
        .unwrap();
    assert!(resend.retransmission);
    let conn = machine.live.get_mut(&4).unwrap();
    conn.queue_ack(
        OutgoingAck::PingResponse { serial: 2 },
        false,
        &mut machine.acks,
    )
    .unwrap();
    let queued_ack = machine.acks.front().unwrap().bytes;
    let held = account.reserved();

    let mut notices = Vec::new();
    assert!(machine.sent(
        resend.id,
        SendResult::RequestResend(ResendResult::Cutoff),
        &mut |notice| notices.push(notice)
    ));
    assert_eq!(notices, []);
    assert!(machine.action.is_none());
    assert_eq!(machine.counts.request_retransmits, 1);
    assert_eq!(machine.resend_state(HANDLE), Some(ResendState::Ready));
    assert_eq!(
        &*machine
            .live
            .get(&4)
            .unwrap()
            .call
            .as_ref()
            .unwrap()
            .request
            .as_ref()
            .unwrap()
            .bytes,
        b"x"
    );
    assert_eq!(machine.acks.len(), 1);
    assert_eq!(machine.acks.front().unwrap().bytes, queued_ack);
    assert_eq!(account.reserved(), held);
}
