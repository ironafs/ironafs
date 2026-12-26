// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Reduced observations are read from the crate's fixture directory.

use std::{
    fs,
    path::{Path, PathBuf},
};

use ironafs_rx::packet::{Body, DropReason, Frame};

use super::decode_invariants::{PEER, check_input};

#[derive(Debug)]
enum Outcome {
    Data,
    Ack,
    Abort,
    Refused(DropReason),
}

struct Fixture {
    name: &'static str,
    checksum: u64,
    packets: &'static [(usize, Outcome)],
}

use Outcome::{Abort, Ack, Data, Refused};

// Physical line numbers and codec outcomes under rx.md 5.4 and Q1 rows 1, 5 and 7.
const FIXTURES: [Fixture; 10] = [
    Fixture {
        name: "rx-sa08.txt",
        checksum: 0x54e8_71e8_4b89_c33f,
        packets: &[(17, Refused(DropReason::UnusedType))],
    },
    Fixture {
        name: "rx-sc04.txt",
        checksum: 0x36bc_0a56_cfd6_32e7,
        packets: &[(20, Data), (21, Data), (22, Ack), (23, Data)],
    },
    Fixture {
        name: "rx-sc05.txt",
        checksum: 0x207d_2ad8_43db_7c07,
        packets: &[(19, Data), (20, Data), (21, Data)],
    },
    Fixture {
        name: "rx-sc06.txt",
        checksum: 0x281e_4f56_ddcf_dca2,
        packets: &[
            (20, Data),
            (21, Ack),
            (22, Ack),
            (23, Data),
            (24, Ack),
            (25, Ack),
            (26, Data),
            (27, Ack),
            (28, Data),
            (29, Data),
            (30, Ack),
            (31, Data),
            (32, Ack),
        ],
    },
    Fixture {
        name: "rx-sc11.txt",
        checksum: 0x9cb1_1e38_0fdc_6b86,
        packets: &[(20, Ack), (21, Ack), (22, Ack), (23, Ack), (24, Ack)],
    },
    Fixture {
        name: "rx-sc13.txt",
        checksum: 0xbea8_7ee5_af40_30c3,
        packets: &[(19, Data), (20, Ack), (21, Data), (22, Ack)],
    },
    Fixture {
        name: "rx-sc15.txt",
        checksum: 0xa1e4_7182_3a11_fda8,
        packets: &[(19, Data), (20, Data)],
    },
    Fixture {
        name: "rx-sc17.txt",
        checksum: 0x5742_f02a_9537_eb60,
        packets: &[
            (20, Data),
            (21, Ack),
            (22, Data),
            (23, Ack),
            (24, Ack),
            (25, Ack),
            (26, Ack),
            (27, Ack),
        ],
    },
    Fixture {
        name: "rx-sr01.txt",
        checksum: 0xa841_2769_b72a_cc9d,
        packets: &[(20, Abort), (21, Abort), (22, Abort), (23, Abort)],
    },
    Fixture {
        name: "rx-sr03.txt",
        checksum: 0xc0ec_b682_6aa8_5d67,
        packets: &[
            (20, Data),
            (21, Ack),
            (22, Ack),
            (23, Data),
            (24, Ack),
            (25, Data),
            (26, Data),
            (27, Ack),
            (28, Data),
            (29, Ack),
        ],
    },
];

fn fixture_directory() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/packet")
}

#[track_caller]
pub(super) fn read_fixture(name: &str) -> String {
    fs::read_to_string(fixture_directory().join(name))
        .unwrap_or_else(|error| panic!("{name}: {error}"))
}

#[test]
fn reduced_packets_decode_from_crate_fixtures() {
    let mut names: Vec<_> = fs::read_dir(fixture_directory())
        .unwrap()
        .map(|entry| {
            let entry = entry.unwrap();
            assert!(entry.file_type().unwrap().is_file(), "{:?}", entry.path());
            entry.file_name().into_string().unwrap()
        })
        .collect();
    names.sort();
    assert_eq!(names, FIXTURES.map(|fixture| fixture.name));

    for Fixture {
        name,
        checksum,
        packets,
    } in FIXTURES
    {
        let fixture = read_fixture(name);
        // FNV-1a over the complete file also detects edits to notes and comments.
        let actual = fixture
            .bytes()
            .fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| {
                (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3)
            });
        assert_eq!(actual, checksum, "{name}: fixture bytes changed");

        let rows: Vec<_> = fixture
            .lines()
            .enumerate()
            .filter(|(_, line)| {
                let line = line.trim();
                !line.is_empty() && !line.starts_with('#')
            })
            .collect();
        assert_eq!(rows.len(), packets.len(), "{name}");
        for ((index, row), (line, expected)) in rows.into_iter().zip(packets) {
            assert_eq!(index + 1, *line, "{name}");
            check_packet(&format!("{name}:{line}"), row, expected);
        }
    }
}

#[track_caller]
pub(super) fn packet_bytes(hex: &str, location: &str) -> Vec<u8> {
    let (pairs, remainder) = hex.trim().as_bytes().as_chunks::<2>();
    assert!(remainder.is_empty(), "{location}");
    pairs
        .iter()
        .map(|pair| u8::from_str_radix(core::str::from_utf8(pair).unwrap(), 16).unwrap())
        .collect()
}

fn check_packet(location: &str, row: &str, expected: &Outcome) {
    let (description, hex) = row.rsplit_once('|').expect("packet column");
    let (_, note) = description.split_once('|').expect("note column");
    let fields: Vec<_> = note.split_whitespace().collect();
    let packet = packet_bytes(hex, location);

    let decoded = check_input(&packet, PEER);
    match (expected, decoded, fields.as_slice()) {
        (Data, Ok(Body::Data(_)), ["DATA", "seq", sequence, ..]) => {
            let frame = Frame::decode(&packet, PEER).unwrap();
            assert_eq!(
                sequence.trim_end_matches(',').parse(),
                Ok(frame.header().sequence),
                "{location}: sequence"
            );
        }
        (
            Ack,
            Ok(Body::Ack(ack)),
            [
                "ACK",
                "reason",
                reason,
                "first",
                first,
                "w36",
                _,
                "echo",
                _,
                "N",
                count,
                ..,
            ],
        ) => {
            assert_eq!(reason.parse(), Ok(ack.reason), "{location}: ACK reason");
            assert_eq!(first.parse(), Ok(ack.first_packet), "{location}: ACK first");
            assert_eq!(
                count.trim_end_matches(',').parse(),
                Ok(ack.entries.len()),
                "{location}: ACK count"
            );
        }
        (Abort, Ok(Body::Abort(code)), ["ABORT", "body", body]) => {
            assert_eq!(
                u32::from_str_radix(body, 16),
                Ok(u32::from_be_bytes(code.to_be_bytes())),
                "{location}: ABORT code"
            );
        }
        (Refused(reason), Err(actual), _) => assert_eq!(*reason, actual, "{location}"),
        _ => panic!("{location}: expected {expected:?}, decoded {decoded:?}, note {note:?}"),
    }
}
