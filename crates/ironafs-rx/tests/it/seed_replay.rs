// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Stable replay of the packet and machine fuzz seeds.

use std::{fs, path::Path};

use ironafs_rx::packet::{Body, DropReason};

use super::{
    acceptor_script,
    decode_invariants::{PEER, check_input},
    machine_invariants,
};

fn read_seed(target: &str, name: &str) -> Vec<u8> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fuzz/seeds")
        .join(target)
        .join(name);
    fs::read(path).unwrap_or_else(|error| panic!("{name}: {error}"))
}

#[test]
fn packet_seeds_replay() {
    for (name, length, expected) in [
        ("request", 32, Ok(1)),
        ("packet-at-cap", 1444, Ok(1)),
        ("packet-over-cap", 1445, Err(DropReason::TooLong)),
        ("ack", 65, Ok(2)),
        ("ack-short", 64, Err(DropReason::AckShort)),
        ("extended-ack", 65, Err(DropReason::AckTrailerCount)),
        ("abort", 32, Ok(4)),
    ] {
        let bytes = read_seed("ironafs-rx_packet", name);
        assert_eq!(bytes.len(), length, "{name}");
        assert_eq!(
            check_input(&bytes, PEER).map(|body| match body {
                Body::Data(_) => 1,
                Body::Ack(_) => 2,
                Body::Abort(_) => 4,
            }),
            expected,
            "{name}"
        );
    }
}

#[test]
fn machine_seeds_replay() {
    for (name, length) in [
        ("reply", 9),
        ("reply-at-cap", 6),
        ("reply-over-cap", 6),
        ("pace-gap-and-lost-ack", 22),
        ("blocked-and-abort", 20),
        ("uncertain-then-tick", 5),
        ("script-at-cap", 2048),
        ("script-over-cap", 2049),
    ] {
        let bytes = read_seed("ironafs-rx_machine", name);
        assert_eq!(bytes.len(), length, "{name}");
        machine_invariants::check_input(&bytes);
    }
}

#[test]
fn acceptor_seeds_replay() {
    for (name, length) in [
        ("exchange-and-doubt", 40),
        ("script-at-cap", 2048),
        ("script-over-cap", 2049),
    ] {
        let bytes = read_seed("ironafs-rx_acceptor", name);
        assert_eq!(bytes.len(), length, "{name}");
        acceptor_script::check_input(&bytes);
    }
}
