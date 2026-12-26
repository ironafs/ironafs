// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

#![no_main]

//! Checks arbitrary datagrams against rx.md, 10.4, within Q1.

use core::net::{Ipv6Addr, SocketAddr, SocketAddrV6};

use ironafs_rx::Peer;
use libfuzzer_sys::fuzz_target;

#[path = "../../crates/ironafs-rx/tests/it/decode_invariants.rs"]
mod decode_invariants;

fuzz_target!(|input: &[u8]| {
    let ipv4 = decode_invariants::PEER;
    let mut zero_port = ipv4;
    zero_port.0.set_port(0);
    let link_local = Ipv6Addr::new(0xfe80, 0, 0, 0, 0, 0, 0, 1);
    let mapped = Ipv6Addr::new(0, 0, 0, 0, 0, 0xffff, 0xc000, 0x0201);
    for peer in [
        ipv4,
        zero_port,
        Peer(SocketAddr::V6(SocketAddrV6::new(
            Ipv6Addr::LOCALHOST,
            7000,
            0,
            0,
        ))),
        Peer(SocketAddr::V6(SocketAddrV6::new(link_local, 7000, 0, 3))),
        Peer(SocketAddr::V6(SocketAddrV6::new(mapped, 7000, 0, 0))),
        Peer(SocketAddr::V6(SocketAddrV6::new(mapped, 0, 0, 0))),
    ] {
        let _ = decode_invariants::check_input(input, peer);
    }
});
