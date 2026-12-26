// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Rejection boundaries and precedence from rx.md, 5.4, 5.5 and Q1.

use ironafs_rx::Peer;
use ironafs_rx::packet::{
    Body, DropReason, EncodeRefused, Frame, OutgoingAck, SendHeader, encode_ack, encode_request,
    normalize_peer,
};

use super::{
    decode_invariants::PEER,
    golden::{G1, SEND},
};

#[test]
fn size_precedes_source_and_cap_is_inclusive() {
    let bad = Peer("192.0.2.1:0".parse().unwrap());
    assert_eq!(Frame::decode(&G1[..27], bad), Err(DropReason::TooShort));
    let mut bytes = [0; 1445];
    bytes[..32].copy_from_slice(G1);
    assert_eq!(Frame::decode(&bytes, bad), Err(DropReason::TooLong));
    assert_eq!(Frame::decode(&bytes, PEER), Err(DropReason::TooLong));
    assert_eq!(
        Frame::decode(&bytes[..1444], PEER).unwrap().decode_body(),
        Ok(Body::Data(&bytes[28..1444]))
    );
}

#[test]
fn source_is_unchanged_or_refused_before_type() {
    for address in [
        "192.0.2.1:7000",
        "[64:ff9b::c000:0201]:7000",
        "[fe80::1234%3]:7000",
    ] {
        let peer = Peer(address.parse().unwrap());
        assert_eq!(normalize_peer(peer), Ok(peer));
        assert_eq!(Frame::decode(G1, peer).unwrap().peer(), peer);
    }
    let mut bytes = *G1;
    bytes[20] = 0;
    for (address, error) in [
        ("[::ffff:192.0.2.1]:7000", DropReason::MappedSource),
        ("[::ffff:192.0.2.1]:0", DropReason::MappedSource),
        ("192.0.2.1:0", DropReason::BadSource),
        ("[2001:db8::1]:0", DropReason::BadSource),
    ] {
        let peer = Peer(address.parse().unwrap());
        assert_eq!(normalize_peer(peer), Err(error));
        assert_eq!(Frame::decode(&bytes, peer), Err(error));
    }
}

#[test]
fn types_are_classified_before_context_or_body() {
    let mut bytes = *G1;
    bytes[8..12].fill(0);
    for number in 0..=u8::MAX {
        bytes[20] = number;
        let expected = match number {
            1 | 2 => DropReason::BadContext,
            4 => DropReason::Unmatched,
            3 | 5..=13 => DropReason::UnusedType,
            _ => DropReason::UnknownType,
        };
        assert_eq!(Frame::decode(&bytes, PEER), Err(expected), "type {number}");
    }
    bytes[4..8].fill(0);
    bytes[20..22].copy_from_slice(b"\x0d\x04");
    assert_eq!(
        Frame::decode(&bytes[..29], PEER),
        Err(DropReason::UnusedType)
    );
}

#[test]
fn context_precedes_jumbo_and_data_requires_valid_sequence_and_shape() {
    let mut bytes = *G1;
    bytes[21] = 0x20;
    assert_eq!(Frame::decode(&bytes, PEER), Err(DropReason::Jumbo));
    bytes[8..12].fill(0);
    assert_eq!(Frame::decode(&bytes, PEER), Err(DropReason::BadContext));
    bytes[11] = 1;
    bytes[21] = 0;
    bytes[15] = 0;
    assert_eq!(
        Frame::decode(&bytes[..28], PEER).unwrap().decode_body(),
        Err(DropReason::BadSequence)
    );
    bytes[15] = 1;
    assert_eq!(
        Frame::decode(&bytes[..28], PEER).unwrap().decode_body(),
        Err(DropReason::EmptyData)
    );
}

#[test]
fn ack_requires_full_plain_body_and_extended_flag_always_refuses() {
    let mut bytes = [0; 68];
    bytes[..28].copy_from_slice(&G1[..28]);
    bytes[20..22].copy_from_slice(b"\x02\x00");
    bytes[45] = 2;
    for len in [28, 45, 47, 48, 50, 59, 64, 65, 66] {
        let frame = Frame::decode(&bytes[..len], PEER).unwrap();
        assert_eq!(
            frame.decode_body(),
            Err(DropReason::AckShort),
            "length {len}"
        );
    }
    assert!(matches!(
        Frame::decode(&bytes[..67], PEER).unwrap().decode_body(),
        Ok(Body::Ack(_))
    ));
    bytes[21] = 0x08;
    for len in [28, 45, 66, 67, 68] {
        assert_eq!(
            Frame::decode(&bytes[..len], PEER).unwrap().decode_body(),
            Err(DropReason::AckTrailerCount)
        );
    }
}

#[test]
fn abort_needs_acceptor_direction_nonzero_call_and_four_octets() {
    let mut bytes = [0; 36];
    bytes[..32].copy_from_slice(G1);
    bytes[20..22].copy_from_slice(b"\x04\x00");
    for len in [28, 31, 33, 36] {
        assert_eq!(
            Frame::decode(&bytes[..len], PEER).unwrap().decode_body(),
            Err(DropReason::AbortLength)
        );
    }
    bytes[21] = 1;
    assert_eq!(Frame::decode(&bytes, PEER), Err(DropReason::Unmatched));
    bytes[21] = 0;
    bytes[11] = 0;
    assert_eq!(Frame::decode(&bytes, PEER), Err(DropReason::Unmatched));
}

#[test]
fn encoding_refuses_invalid_arguments_without_touching_output() {
    let mut out = [0xff; 1444];
    let payload = [0; 1417];
    let delay = OutgoingAck::Delay { first_packet: 1 };
    for bytes in [&payload[..0], &payload[..]] {
        assert_eq!(encode_request(SEND, bytes, &mut out), Err(EncodeRefused));
    }
    for header in [
        SendHeader { call: 0, ..SEND },
        SendHeader {
            epoch: u32::MAX,
            ..SEND
        },
    ] {
        assert_eq!(
            encode_request(header, &payload[..1], &mut out),
            Err(EncodeRefused)
        );
        assert_eq!(encode_ack(header, delay, &mut out), Err(EncodeRefused));
    }
    assert_eq!(
        encode_request(SEND, &payload[..1], &mut out[..28]),
        Err(EncodeRefused)
    );
    assert_eq!(encode_ack(SEND, delay, &mut out[..64]), Err(EncodeRefused));
    for ack in [
        OutgoingAck::Delay { first_packet: 0 },
        OutgoingAck::Requested {
            first_packet: 0,
            previous_packet: 1,
            serial: 0,
        },
        OutgoingAck::Requested {
            first_packet: 1,
            previous_packet: 0,
            serial: 0,
        },
    ] {
        assert_eq!(encode_ack(SEND, ack, &mut out), Err(EncodeRefused));
    }
    assert_eq!(out, [0xff; 1444]);
    assert_eq!(encode_request(SEND, &payload[..1416], &mut out), Ok(1444));
    assert_eq!(
        Frame::decode(&out, PEER).unwrap().decode_body(),
        Ok(Body::Data(&payload[..1416]))
    );
}
