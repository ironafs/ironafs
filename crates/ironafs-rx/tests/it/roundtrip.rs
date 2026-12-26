// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Header, DATA and ACK round trips with independently generated values.

use ironafs_rx::ServiceId;
use ironafs_rx::packet::{Body, Frame, OutgoingAck, SendHeader, encode_ack, encode_request};
use ironafs_test_support::Source;

use super::decode_invariants::{PEER, check_input};

#[test]
fn encoded_fields_round_trip() {
    let seed = 0x7278_7061_636b_6574;
    let mut source = Source::from_seed(seed);
    for case in 0..256 {
        let context = format!("seed {seed:#x} case {case}");
        let header = SendHeader {
            epoch: source.u32() & 0x7fff_ffff,
            connection: source.u32(),
            call: source.u32().max(1),
            serial: source.u32(),
            service: ServiceId(source.u16()),
        };
        let first = source.u32().max(2);
        let previous = 1 + source.u32() % (first - 1);
        let serial = source.u32();
        let payload = source.bytes(1..=1416);
        let mut out = [0; 1444];
        let used = encode_request(header, &payload, &mut out).expect(&context);
        let packet = &out[..used];
        assert_eq!(
            check_input(packet, PEER),
            Ok(Body::Data(&payload)),
            "{context}"
        );
        let decoded = Frame::decode(packet, PEER).expect(&context).header();
        assert_eq!(
            (
                decoded.epoch,
                decoded.connection,
                decoded.call,
                decoded.serial,
                decoded.service
            ),
            (
                header.epoch,
                header.connection,
                header.call,
                header.serial,
                header.service
            ),
            "{context}",
        );
        for (form, expected) in [
            (
                OutgoingAck::Requested {
                    first_packet: first,
                    previous_packet: previous,
                    serial,
                },
                (first, previous, serial, 1),
            ),
            (
                OutgoingAck::Delay {
                    first_packet: first,
                },
                (first, first - 1, 0, 8),
            ),
            (OutgoingAck::PingResponse { serial }, (1, 0, serial, 7)),
        ] {
            let used = encode_ack(header, form, &mut out).expect(&context);
            let Ok(Body::Ack(ack)) = check_input(&out[..used], PEER) else {
                panic!("expected ACK, {context}");
            };
            assert_eq!(
                (
                    ack.first_packet,
                    ack.previous_packet,
                    ack.serial,
                    ack.reason
                ),
                expected,
                "{context}"
            );
            assert_eq!(ack.trailers, [1444, 1444, 32, 1], "{context}");
            assert_eq!(ack.entries, [], "{context}");
        }
    }
}
