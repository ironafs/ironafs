// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Source checks before lookup.

use super::{DropReason, Frame, Peer, normalize_peer};

#[test]
fn source_is_unchanged_or_refused_before_type() {
    let g1 = include_bytes!("../../../../fuzz/seeds/ironafs-rx_packet/request");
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
