// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Packet checks shared by seed replay, properties and the fuzz target.

use core::net::{Ipv4Addr, SocketAddr, SocketAddrV4};

use ironafs_rx::packet::{
    AckBody, Body, DropReason, Frame, OutgoingAck, SendHeader, encode_ack, encode_request,
};
use ironafs_rx::{NullClass, Peer};

pub(super) const PEER: Peer = Peer(SocketAddr::V4(SocketAddrV4::new(
    Ipv4Addr::new(192, 0, 2, 1),
    7000,
)));

fn word(input: &[u8], offset: usize) -> Option<u32> {
    Some(u32::from_be_bytes(*input.get(offset..)?.first_chunk()?))
}

// rx.md 5.4 and Q1 rows 1 and 7, up to lookup eligibility from the header.
fn expected_header(input: &[u8], source: Peer, routed: bool) -> Result<[u8; 2], DropReason> {
    if input.len() > 1444 {
        return Err(DropReason::TooLong);
    }
    let [.., kind, flags, _, _, _, _, _, _] =
        *input.first_chunk::<28>().ok_or(DropReason::TooShort)?;
    if let SocketAddr::V6(address) = source.0
        && address
            .ip()
            .octets()
            .starts_with(b"\0\0\0\0\0\0\0\0\0\0\xff\xff")
    {
        return Err(DropReason::MappedSource);
    }
    if source.0.port() == 0 {
        return Err(DropReason::BadSource);
    }
    let zero_call = word(input, 8) == Some(0);
    match kind {
        0 | 14..=255 => Err(DropReason::UnknownType),
        3 | 5..=13 => Err(DropReason::UnusedType),
        1 | 2 if zero_call => Err(DropReason::BadContext),
        1 if flags & 0x20 != 0 => Err(DropReason::Jumbo),
        4 if zero_call || (flags & 1 != 0 && !routed) => Err(DropReason::Unmatched),
        _ => Ok([kind, flags]),
    }
}

// The body oracle assumes a live match and the null class (rx.md 5.4 and Q1).
fn expected_body(input: &[u8], kind: u8, flags: u8) -> Result<u8, DropReason> {
    match kind {
        2 if flags & 8 != 0 => Err(DropReason::AckTrailerCount),
        2 if input
            .get(45)
            .is_none_or(|&count| input.len() < 65 + usize::from(count)) =>
        {
            Err(DropReason::AckShort)
        }
        4 if input.len() != 32 => Err(DropReason::AbortLength),
        1 if word(input, 12) == Some(0) => Err(DropReason::BadSequence),
        1 if input.len() == 28 && flags & 4 == 0 => Err(DropReason::EmptyData),
        _ => Ok(kind),
    }
}

#[track_caller]
pub(super) fn check_input(input: &[u8], source: Peer) -> Result<Body<'_>, DropReason> {
    let expected = expected_header(input, source, false);
    assert_eq!(
        Frame::decode_routed(input, source).map(|_| ()),
        expected_header(input, source, true).map(|_| ()),
        "routed header stage, source {source:?}, datagram {input:02x?}"
    );
    let frame = Frame::decode(input, source);
    assert_eq!(frame, Frame::decode(input, source));
    assert_eq!(
        frame.map(|_| ()),
        expected.map(|_| ()),
        "header stage, source {source:?}, datagram {input:02x?}"
    );
    let [kind, flags] = expected?;
    let frame = frame?;
    assert_eq!(frame.peer(), source);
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
    assert_eq!(head.from_initiator(), flags & 0x01 != 0, "from_initiator");
    assert_eq!(
        head.requests_ack(),
        matches!(kind, 1 | 2) && flags & 0x02 != 0,
        "requests_ack"
    );
    assert_eq!(head.is_last(), kind == 1 && flags & 0x04 != 0, "is_last");

    let parsed = frame.decode_body(NullClass);
    assert_eq!(parsed, frame.decode_body(NullClass));
    assert_eq!(
        parsed.map(|body| match body {
            Body::Data(_) => 1,
            Body::Ack(_) => 2,
            Body::Abort(_) => 4,
        }),
        expected_body(input, kind, flags),
        "body stage, source {source:?}, datagram {input:02x?}"
    );
    let body = parsed?;
    let send = SendHeader {
        epoch: head.epoch,
        connection: head.connection,
        call: head.call,
        serial: head.serial,
        service: head.service,
    };
    let send_epoch = head.epoch & 0x8000_0000 == 0;
    let canonical_header = send_epoch && input.get(22..26) == Some(&[0; 4]);
    let mut out = [0; 1444];
    match body {
        Body::Data(bytes) => {
            assert_eq!(head.packet_type, 1);
            assert!(input.get(28..).is_some_and(|raw| core::ptr::eq(raw, bytes)));
            // P3: re-encode request DATA. Canonical sends clear octets 22–25.
            if send_epoch && head.flags == 5 && head.sequence == 1 && !bytes.is_empty() {
                assert_eq!(encode_request(send, bytes, &mut out), Ok(input.len()));
                if canonical_header {
                    assert_eq!(out.get(..input.len()), Some(input));
                } else {
                    assert_eq!(out.get(..22), input.get(..22));
                    assert_eq!(out.get(22..26), Some([0; 4].as_slice()));
                    assert_eq!(out.get(26..input.len()), input.get(26..));
                }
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
    assert!(
        input
            .get(46..end)
            .is_some_and(|raw| core::ptr::eq(raw, ack.entries))
    );
    assert!(
        ack.reports()
            .eq(ack.entries.iter().map(|entry| entry & 1 != 0))
    );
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
        1 if ack.previous_packet != 0 && ack.previous_packet < ack.first_packet => {
            Some(OutgoingAck::Requested {
                first_packet: ack.first_packet,
                previous_packet: ack.previous_packet,
                serial: ack.serial,
            })
        }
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
    // P3: only the three outgoing Q1 ACK forms can be emitted byte for byte.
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
