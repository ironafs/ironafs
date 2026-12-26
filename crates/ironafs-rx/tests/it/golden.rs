// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Independent octets from rx.md, 10.1, within Q1.

use ironafs_rx::packet::{
    AckBody, Body, Frame, Header, OutgoingAck, SendHeader, encode_ack, encode_request,
};
use ironafs_rx::{NullClass, ServiceId};

use super::decode_invariants::{PEER, check_input};

// G1, including the four payload octets.
pub(super) const G1: &[u8; 32] = b"\
    \x2b\x1c\x9d\x07\x0f\x3a\x5c\x42\x00\x00\x00\x01\x00\x00\x00\x01\
    \x00\x00\x00\x01\x01\x05\x00\x00\x00\x00\x12\x34\x00\x00\x00\x07";

pub(super) const SEND: SendHeader = SendHeader {
    epoch: 0x2b1c_9d07,
    connection: 0x0f3a_5c42,
    call: 1,
    serial: 1,
    service: ServiceId(0x1234),
};

// G4's header, widened into the canonical Q1 row 6 layout with N = 0.
const ACK_HEADER: &[u8; 28] = b"\
    \x2b\x1c\x9d\x07\x0f\x3a\x5c\x42\x00\x00\x00\x01\x00\x00\x00\x00\
    \x00\x00\x00\x02\x02\x21\x00\x00\x00\x00\x12\x34";

const ADVERTISEMENTS: &[u8; 16] = b"\
    \x00\x00\x05\xa4\x00\x00\x05\xa4\x00\x00\x00\x20\x00\x00\x00\x01";

#[test]
fn request_matches_g1_and_borrows_payload() {
    let payload = b"\x00\x00\x00\x07";
    let mut out = [0xff; 33];
    assert_eq!(encode_request(SEND, payload, &mut out), Ok(32));
    assert_eq!(&out[..32], G1);
    assert_eq!(out[32], 0xff);

    let frame = Frame::decode(G1, PEER).unwrap();
    let header = frame.header();
    assert_eq!(
        header,
        Header {
            epoch: SEND.epoch,
            connection: SEND.connection,
            call: 1,
            sequence: 1,
            serial: 1,
            packet_type: 1,
            flags: 5,
            user_status: 0,
            security_index: 0,
            security_specific: 0,
            service: SEND.service,
        }
    );
    assert_eq!(frame.peer(), PEER);
    assert!(header.from_initiator());
    assert!(header.is_last());
    assert!(!header.requests_ack());
    let Body::Data(decoded) = frame.decode_body(NullClass).unwrap() else {
        panic!("expected DATA")
    };
    assert_eq!(decoded, payload);
    assert!(core::ptr::eq(decoded, &raw const G1[28..]));

    let mut noncanonical = *G1;
    noncanonical[22..26].copy_from_slice(b"\x13\x12\xa5\xa5");
    assert_eq!(check_input(&noncanonical, PEER), Ok(Body::Data(payload)));
}

#[test]
fn request_ack_delay_and_ping_response_match_q1_bytes() {
    let cases = [
        (
            OutgoingAck::Requested {
                first_packet: 2,
                previous_packet: 1,
                serial: 7,
            },
            b"\0\0\0\0\0\0\0\x02\0\0\0\x01\0\0\0\x07\x01\0\0\0\0",
            2,
            1,
            7,
            1,
        ),
        (
            OutgoingAck::Delay { first_packet: 3 },
            b"\0\0\0\0\0\0\0\x03\0\0\0\x02\0\0\0\0\x08\0\0\0\0",
            3,
            2,
            0,
            8,
        ),
        (
            OutgoingAck::PingResponse { serial: 9 },
            b"\0\0\0\0\0\0\0\x01\0\0\0\0\0\0\0\x09\x07\0\0\0\0",
            1,
            0,
            9,
            7,
        ),
    ];
    for (form, prefix, first_packet, previous_packet, serial, reason) in cases {
        let mut out = [0xff; 66];
        assert_eq!(
            encode_ack(SendHeader { serial: 2, ..SEND }, form, &mut out),
            Ok(65)
        );
        assert_eq!(&out[..28], ACK_HEADER);
        assert_eq!(&out[28..49], prefix);
        assert_eq!(&out[49..65], ADVERTISEMENTS);
        assert_eq!(out[65], 0xff);
        let frame = Frame::decode(&out[..65], PEER).unwrap();
        assert!(!frame.header().is_last());
        assert!(!frame.header().requests_ack());
        assert_eq!(
            frame.decode_body(NullClass),
            Ok(Body::Ack(AckBody {
                buffer_space: 0,
                max_skew: 0,
                first_packet,
                previous_packet,
                serial,
                reason,
                entries: &[],
                trailers: [1444, 1444, 32, 1],
            }))
        );
    }
}

#[test]
fn g4_decodes_to_its_listed_fields() {
    let mut packet = ACK_HEADER.to_vec();
    packet.extend_from_slice(b"\0\0\0\0\0\0\0\x02\0\0\0\x03\0\0\0\x07\x01\x02\x01\x01\0\0\0");
    packet.extend_from_slice(ADVERTISEMENTS);
    assert_eq!(packet.len(), 67);
    assert_eq!(
        check_input(&packet, PEER),
        Ok(Body::Ack(AckBody {
            buffer_space: 0,
            max_skew: 0,
            first_packet: 2,
            previous_packet: 3,
            serial: 7,
            reason: 1,
            entries: &[1, 1],
            trailers: [1444, 1444, 32, 1],
        }))
    );
}

#[test]
fn plain_ack_preserves_unaligned_words_and_ignores_extras() {
    let mut packet = ACK_HEADER.to_vec();
    // G4's layout with noncanonical fields, two reports and excess octets.
    packet.extend_from_slice(
        b"\x81\x02\x83\x04\0\0\0\x02\0\0\0\x03\0\0\0\x07\
                               \xff\x02\x81\xfe\xaa\xbb\xcc",
    );
    packet.extend_from_slice(b"\0\0\x04\xb0\0\0\x05\x14\0\0\0\x40\0\0\0\x02");
    packet.extend_from_slice(b"\x33\x44\x55\x66\x77");
    packet[12..16].copy_from_slice(&u32::MAX.to_be_bytes());
    packet[16..20].copy_from_slice(&0u32.to_be_bytes());
    packet[21..26].copy_from_slice(b"\xf6\x13\x12\xa5\xa5");

    let frame = Frame::decode(&packet, PEER).unwrap();
    assert!(!frame.header().from_initiator());
    assert!(frame.header().requests_ack());
    assert!(!frame.header().is_last());
    let body = frame.decode_body(NullClass);
    assert!(matches!(body, Ok(Body::Ack(_))), "{body:?}");
    let Ok(Body::Ack(ack)) = body else {
        panic!("expected ACK")
    };
    assert_eq!(
        ack,
        AckBody {
            buffer_space: 0x8102,
            max_skew: 0x8304,
            first_packet: 2,
            previous_packet: 3,
            serial: 7,
            reason: 0xff,
            entries: &[0x81, 0xfe],
            trailers: [1200, 1300, 64, 2],
        }
    );
    assert!(core::ptr::eq(ack.entries, &raw const packet[46..48]));
    assert!(ack.reports().eq([true, false]));
}

#[test]
fn plain_ack_reads_all_255_base_entries() {
    // G5's full count, with the plain flag and four full trailer words.
    let mut packet = ACK_HEADER.to_vec();
    packet.extend_from_slice(b"\0\0\0\0\0\0\0\x0a\0\0\x01\x35\0\0\0\x07\x01\xff");
    packet.push(0x81);
    packet.extend([0; 253]);
    packet.extend_from_slice(b"\x01\0\0\0");
    packet.extend_from_slice(ADVERTISEMENTS);
    let Body::Ack(ack) = Frame::decode(&packet, PEER)
        .unwrap()
        .decode_body(NullClass)
        .unwrap()
    else {
        panic!("expected ACK")
    };
    assert_eq!(ack.entries.len(), 255);
    assert_eq!(ack.entries.first(), Some(&0x81));
    assert_eq!(ack.entries.last(), Some(&1));
    assert_eq!(ack.trailers, [1444, 1444, 32, 1]);
}

#[test]
fn abort_reads_g2_g7_and_sr4_as_signed() {
    // G2's header, followed by the independent G2/G7/SR4 codes.
    let header = b"\x2b\x1c\x9d\x07\x0f\x3a\x5c\x42\0\0\0\x05\0\0\0\0\
                   \0\0\0\x09\x04\0\0\0\0\0\x12\x34";
    for (body, code) in [
        (b"\0\0\x04\x25", 1061),
        (b"\0\0\0\x6a", 106),
        (b"\0\x05\x8c\x04", 363_524),
        (b"\x02\xf6\xdf\x0c", 49_733_388),
        (b"\xff\xff\xff\xff", -1),
    ] {
        let mut packet = header.to_vec();
        packet.extend_from_slice(body);
        assert_eq!(
            Frame::decode(&packet, PEER).unwrap().decode_body(NullClass),
            Ok(Body::Abort(code))
        );
    }
}

#[test]
fn abort_ignores_non_direction_flags_and_advisory_fields() {
    // G2 with bit 31 set in the epoch, a nonzero sequence, flags 0xfe,
    // and nonzero status, index and class-specific field.
    let packet = b"\xab\x1c\x9d\x07\x0f\x3a\x5c\x42\0\0\0\x05\x01\x02\x03\x04\
                   \0\0\0\x09\x04\xfe\x13\x12\xa5\xa5\x12\x34\0\0\x04\x25";
    let frame = Frame::decode(packet, PEER).unwrap();
    assert!(!frame.header().requests_ack());
    assert_eq!(check_input(packet, PEER), Ok(Body::Abort(1061)));
}

#[test]
fn nonfinal_data_keeps_full_nonzero_sequence_and_payload() {
    // G1 with acceptor direction, LAST clear and later sequence numbers.
    for sequence in [b"\0\0\0\x02", b"\x01\x02\x03\x04"] {
        let mut packet = *G1;
        packet[12..16].copy_from_slice(sequence);
        packet[21] = 0;
        assert_eq!(check_input(&packet, PEER), Ok(Body::Data(&G1[28..])));
    }
}

#[test]
fn reply_data_is_opaque_even_when_empty() {
    // G1 with the reply DATA flags of 5.7 point 14. The 440-byte
    // result stays opaque at this layer.
    let mut packet = G1[..28].to_vec();
    packet[21..26].copy_from_slice(b"\x04\x87\x00\xa5\xa5");
    for length in [0, 440] {
        packet.resize(28 + length, 0);
        let frame = Frame::decode(&packet, PEER).unwrap();
        assert!(!frame.header().from_initiator());
        assert!(frame.header().is_last());
        assert_eq!(frame.header().security_specific, 0xa5a5);
        assert_eq!(frame.decode_body(NullClass), Ok(Body::Data(&packet[28..])));
    }
}

#[test]
fn data_advisory_and_reserved_bits_do_not_reject() {
    let mut packet = *G1;
    packet[0] |= 0x80;
    packet[21] = 0xdf;
    packet[22..26].copy_from_slice(b"\xff\xff\xff\xff");
    let decoded = Frame::decode(&packet, PEER);
    assert!(decoded.is_ok(), "{decoded:?}");
    let frame = decoded.unwrap();
    assert_eq!(frame.header().epoch, 0xab1c_9d07);
    assert_eq!(frame.header().user_status, 255);
    assert_eq!(frame.header().security_index, 255);
    assert!(frame.header().from_initiator());
    assert!(frame.header().requests_ack());
    assert!(frame.header().is_last());
    assert_eq!(frame.decode_body(NullClass), Ok(Body::Data(&packet[28..])));
}
