// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Stable replay of the packet fuzz seeds.

use std::{fs, path::Path};

use ironafs_rx::packet::{Body, DropReason};

use super::decode_invariants::{PEER, check_input};

#[test]
fn packet_seeds_replay() {
    let directory =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fuzz/seeds/ironafs-rx_packet");
    for (name, length, expected) in [
        ("request", 32, Ok(1)),
        ("packet-at-cap", 1444, Ok(1)),
        ("packet-over-cap", 1445, Err(DropReason::TooLong)),
        ("ack", 65, Ok(2)),
        ("ack-short", 64, Err(DropReason::AckShort)),
        ("extended-ack", 65, Err(DropReason::AckTrailerCount)),
        ("abort", 32, Ok(4)),
    ] {
        let bytes =
            fs::read(directory.join(name)).unwrap_or_else(|error| panic!("{name}: {error}"));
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
