// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Source checks before lookup.

use super::{DropReason, Frame, HEADER_SIZE, Packet, Peer, normalize_peer};

#[test]
fn cut_packet_retains_type_and_direction_but_refuses_routing() {
    let peer = Peer("192.0.2.1:7000".parse().unwrap());
    let mut bytes = [0; HEADER_SIZE + 4];
    bytes[11] = 1;
    bytes[15] = 1;
    bytes[20] = 1;
    bytes[21] = 5;
    let uncut = Packet::new(&bytes, false);
    let cut = Packet::new(&bytes, true);
    assert_eq!(uncut.header_and_body().unwrap().1, &[0; 4]);
    assert_eq!(uncut.route(peer).unwrap().peer(), peer);
    assert_eq!(cut.type_and_flags(), Some((1, Some(5))));
    assert!(cut.from_initiator());
    assert_eq!(cut.header_and_body(), None);
    assert_eq!(cut.route(peer), Err(DropReason::TooLong));
}

#[test]
fn each_short_packet_prefix_reports_only_fields_present() {
    let peer = Peer("192.0.2.1:7000".parse().unwrap());
    for flags in [4, 5] {
        let mut bytes = [0; HEADER_SIZE];
        bytes[20] = 1;
        bytes[21] = flags;
        for len in 0..HEADER_SIZE {
            for cut in [false, true] {
                let packet = Packet::new(&bytes[..len], cut);
                let expected = match len {
                    0..=20 => None,
                    21 => Some((1, None)),
                    _ => Some((1, Some(flags))),
                };
                assert_eq!(packet.type_and_flags(), expected, "length {len}");
                assert_eq!(packet.from_initiator(), len >= 22 && flags == 5);
                assert_eq!(packet.header_and_body(), None);
                let drop = if cut {
                    DropReason::TooLong
                } else {
                    DropReason::TooShort
                };
                assert_eq!(packet.route(peer), Err(drop));
            }
        }
    }
}

#[test]
fn source_is_unchanged_or_refused_before_type() {
    // G1 of rx.md 10.1.
    let g1 = b"\
        \x2b\x1c\x9d\x07\x0f\x3a\x5c\x42\x00\x00\x00\x01\x00\x00\x00\x01\
        \x00\x00\x00\x01\x01\x05\x00\x00\x00\x00\x12\x34\x00\x00\x00\x07";
    for address in [
        "192.0.2.1:7000",
        "[::1]:7000",
        "[64:ff9b::c000:0201]:7000",
        "[fe80::1234%3]:7000",
    ] {
        let peer = Peer(address.parse().unwrap());
        assert_eq!(normalize_peer(peer), Ok(peer));
        assert_eq!(Frame::decode(g1, peer).unwrap().peer(), peer);
    }
    let scope_3 = Peer("[fe80::1234%3]:7000".parse().unwrap());
    let scope_4 = Peer("[fe80::1234%4]:7000".parse().unwrap());
    assert_ne!(
        Frame::decode(g1, scope_3).unwrap().peer(),
        Frame::decode(g1, scope_4).unwrap().peer()
    );
    let mut bytes = *g1;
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
