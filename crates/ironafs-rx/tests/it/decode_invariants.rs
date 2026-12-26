// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Packet checks shared by seed replay, properties and the fuzz target.

use core::net::{Ipv4Addr, SocketAddr, SocketAddrV4};

use ironafs_rx::packet::{
    AckBody, Body, DropReason, Frame, OutgoingAck, SendHeader, encode_ack, encode_request,
};
use ironafs_rx::{Peer, ServiceId};

pub(super) const PEER: Peer = Peer(SocketAddr::V4(SocketAddrV4::new(
    Ipv4Addr::new(192, 0, 2, 1),
    7000,
)));

fn word(input: &[u8], offset: usize) -> Option<u32> {
    Some(u32::from_be_bytes(*input.get(offset..)?.first_chunk()?))
}

pub(super) fn check_input(input: &[u8]) -> Result<Body<'_>, DropReason> {
    let parsed = Frame::decode(input, PEER);
    assert_eq!(parsed, Frame::decode(input, PEER));
    let frame = parsed?;
    let parsed = frame.decode_body();
    assert_eq!(parsed, frame.decode_body());
    let body = parsed?;
    let head = frame.header();
    assert_eq!(Some(head.epoch), word(input, 0));
    assert_eq!(Some(head.connection), word(input, 4));
    assert_eq!(Some(head.call), word(input, 8));
    assert_eq!(Some(head.sequence), word(input, 12));
    assert_eq!(Some(head.serial), word(input, 16));
    let [s0, s1] = head.security_specific.to_be_bytes();
    let [id0, id1] = head.service.0.to_be_bytes();
    assert_eq!(
        input.get(20..28),
        Some(
            [
                head.packet_type,
                head.flags,
                head.user_status,
                head.security_index,
                s0,
                s1,
                id0,
                id1
            ]
            .as_slice()
        )
    );
    let send = SendHeader {
        epoch: head.epoch,
        connection: head.connection,
        call: head.call,
        serial: head.serial,
        service: ServiceId(head.service.0),
    };
    let canonical_header = head.epoch & 0x8000_0000 == 0
        && head.user_status == 0
        && head.security_index == 0
        && head.security_specific == 0;
    let mut out = [0; 1444];
    match body {
        Body::Data(bytes) => {
            assert_eq!(head.packet_type, 1);
            assert_eq!(input.get(28..), Some(bytes));
            assert!(head.sequence != 0 && (head.is_last() || !bytes.is_empty()));
            if canonical_header && head.flags == 5 && head.sequence == 1 && !bytes.is_empty() {
                assert_eq!(encode_request(send, bytes, &mut out), Ok(input.len()));
                assert_eq!(out.get(..input.len()), Some(input));
            }
        }
        Body::Ack(ack) => {
            assert_eq!(head.packet_type, 2);
            assert_eq!(head.flags & 8, 0);
            let canonical = canonical_header && head.sequence == 0 && head.flags == 0x21;
            check_ack(input, ack, canonical.then_some(send));
        }
        Body::Abort(code) => {
            assert_eq!(head.packet_type, 4);
            assert_eq!(input.get(28..), Some(code.to_be_bytes().as_slice()));
        }
    }
    Ok(body)
}

#[track_caller]
fn check_ack(input: &[u8], ack: AckBody<'_>, canonical_send: Option<SendHeader>) {
    let count = ack.entries.len();
    let end = 46_usize.checked_add(count);
    assert!(end.is_some());
    let Some(end) = end else { return };
    assert_eq!(input.get(45).copied().map(usize::from), Some(count));
    assert_eq!(input.get(46..end), Some(ack.entries));
    assert_eq!(
        word(input, 28),
        Some((u32::from(ack.buffer_space) << 16) | u32::from(ack.max_skew))
    );
    assert_eq!(word(input, 32), Some(ack.first_packet));
    assert_eq!(word(input, 36), Some(ack.previous_packet));
    assert_eq!(word(input, 40), Some(ack.serial));
    assert_eq!(input.get(44), Some(&ack.reason));
    assert_eq!(
        ack.trailers.map(Some),
        [3, 7, 11, 15].map(|offset| end.checked_add(offset).and_then(|start| word(input, start)))
    );
    let form = match ack.reason {
        1 if ack.first_packet != 0 && ack.previous_packet != 0 => Some(OutgoingAck::Requested {
            first_packet: ack.first_packet,
            previous_packet: ack.previous_packet,
            serial: ack.serial,
        }),
        8 if ack.first_packet.checked_sub(1) == Some(ack.previous_packet) && ack.serial == 0 => {
            Some(OutgoingAck::Delay {
                first_packet: ack.first_packet,
            })
        }
        7 if ack.first_packet == 1 && ack.previous_packet == 0 => {
            Some(OutgoingAck::PingResponse { serial: ack.serial })
        }
        _ => None,
    };
    if let (Some(form), Some(send)) = (form, canonical_send)
        && input.len() == 65
        && count == 0
        && word(input, 28) == Some(0)
        && input.get(46..49) == Some(&[0; 3])
        && ack.trailers == [1444, 1444, 32, 1]
    {
        let mut out = [0; 65];
        assert_eq!(encode_ack(send, form, &mut out), Ok(input.len()));
        assert_eq!(out.get(..input.len()), Some(input));
    }
}
