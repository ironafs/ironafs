// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Reduced observations are read from the crate's fixture directory.

use std::{fs, path::Path};

use ironafs_rx::packet::Body;

use super::decode_invariants::{PEER, check_input};

#[test]
#[ignore = "requires the inspected reduced observations"]
fn reduced_packets_decode_from_crate_fixtures() {
    let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/packet");
    let files = [
        ("rx-sc04.txt", "DDAD"),
        ("rx-sc05.txt", "DDD"),
        ("rx-sc06.txt", "DAADAADADDADA"),
        ("rx-sc11.txt", "AAAAA"),
        ("rx-sc13.txt", "DADA"),
        ("rx-sc15.txt", "DD"),
        ("rx-sc17.txt", "DADAAAAA"),
    ];
    for (name, kinds) in files {
        let fixture = fs::read_to_string(directory.join(name))
            .unwrap_or_else(|error| panic!("{name}: {error}"));
        let rows: Vec<_> = fixture
            .lines()
            .enumerate()
            .filter(|(_, line)| {
                let line = line.trim();
                !line.is_empty() && !line.starts_with('#')
            })
            .collect();
        assert_eq!(rows.len(), kinds.len(), "{name}");
        for ((line_number, row), kind) in rows.into_iter().zip(kinds.bytes()) {
            let (_, hex) = row.rsplit_once('|').expect("packet column");
            let (pairs, remainder) = hex.trim().as_bytes().as_chunks::<2>();
            assert!(remainder.is_empty(), "{name}:{}", line_number + 1);
            let packet: Vec<u8> = pairs
                .iter()
                .map(|pair| u8::from_str_radix(core::str::from_utf8(pair).unwrap(), 16).unwrap())
                .collect();
            let decoded = check_input(&packet, PEER);
            assert!(
                match kind {
                    b'D' => matches!(decoded, Ok(Body::Data(_))),
                    b'A' => matches!(decoded, Ok(Body::Ack(_))),
                    _ => false,
                },
                "{name}:{} {decoded:?}",
                line_number + 1
            );
        }
    }
}
