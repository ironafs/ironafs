// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Reader for the independent digest fixtures.

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use ironafs_crypto::ipc_schema_sha256::LEN;
use ironafs_test_support::SeededRng;
use ironafs_time::Rng;

#[derive(Clone, Copy, Debug)]
pub(super) enum VectorFile {
    Seeded,
    Fixed,
}

#[derive(Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(super) enum Input {
    Seeded { seed: u64, length: usize },
    Hex(Vec<u8>),
    Repeat { byte: u8, count: usize },
}

impl Input {
    pub(super) fn bytes(&self) -> Vec<u8> {
        match self {
            Self::Seeded { seed, length } => {
                let mut bytes = vec![0; *length];
                SeededRng::new(*seed).fill(&mut bytes).unwrap();
                bytes
            }
            Self::Hex(bytes) => bytes.clone(),
            Self::Repeat { byte, count } => vec![*byte; *count],
        }
    }
}

#[derive(Debug, Eq, PartialEq)]
pub(super) struct Vector {
    pub(super) line: usize,
    pub(super) input: Input,
    pub(super) expected: [u8; LEN],
}

#[derive(Debug, Eq, PartialEq)]
pub(super) struct DigestMismatch {
    pub(super) actual: [u8; LEN],
    pub(super) expected: [u8; LEN],
}

impl Vector {
    pub(super) fn check_digest(&self, actual: [u8; LEN]) -> Result<(), DigestMismatch> {
        if actual == self.expected {
            Ok(())
        } else {
            Err(DigestMismatch {
                actual,
                expected: self.expected,
            })
        }
    }
}

#[derive(Debug, Eq, PartialEq)]
pub(super) enum ReadError {
    Empty,
    TruncatedDigest { line: usize },
    Missing(Input),
    Extra { line: usize, input: Input },
    Unparsable { line: usize, field: &'static str },
}

impl VectorFile {
    pub(super) fn name(self) -> &'static str {
        match self {
            Self::Seeded => "sha256_seeded.txt",
            Self::Fixed => "sha256_fixed.txt",
        }
    }

    #[track_caller]
    pub(super) fn read(self) -> String {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/vectors")
            .join(self.name());
        fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
    }

    pub(super) fn parse(self, contents: &str) -> Result<Vec<Vector>, ReadError> {
        let mut remaining = self.expected_inputs();
        let mut vectors = Vec::new();
        for (index, row) in contents.lines().enumerate() {
            if row.starts_with('#') {
                continue;
            }
            let line = index + 1;
            let (fields, hex) = row
                .rsplit_once('\t')
                .ok_or(ReadError::Unparsable { line, field: "row" })?;
            let input = self
                .parse_input(fields)
                .map_err(|field| ReadError::Unparsable { line, field })?;
            if !remaining.remove(&input) {
                return Err(ReadError::Extra { line, input });
            }
            if hex.len() < 2 * LEN {
                return Err(ReadError::TruncatedDigest { line });
            }
            let expected = decode_hex(hex)
                .and_then(|bytes| bytes.try_into().ok())
                .ok_or(ReadError::Unparsable {
                    line,
                    field: "digest",
                })?;
            vectors.push(Vector {
                line,
                input,
                expected,
            });
        }
        if vectors.is_empty() {
            return Err(ReadError::Empty);
        }
        if let Some(input) = remaining.pop_first() {
            return Err(ReadError::Missing(input));
        }
        Ok(vectors)
    }

    fn expected_inputs(self) -> BTreeSet<Input> {
        match self {
            Self::Seeded => (0_u32..=257)
                .chain([1_048_576, 1_048_577])
                .map(|length| Input::Seeded {
                    seed: u64::from(length),
                    length: usize::try_from(length).unwrap(),
                })
                .collect(),
            Self::Fixed => BTreeSet::from([
                Input::Hex(Vec::new()),
                Input::Hex(b"IronAFS".to_vec()),
                Input::Hex((0..119).collect()),
                Input::Repeat { byte: 0, count: 64 },
                Input::Repeat {
                    byte: 0xff,
                    count: 128,
                },
                Input::Repeat {
                    byte: 0x5a,
                    count: 1_000_003,
                },
            ]),
        }
    }

    fn parse_input(self, fields: &str) -> Result<Input, &'static str> {
        let (first, rest) = fields.split_once('\t').ok_or("row")?;
        match (self, first) {
            (Self::Seeded, seed) => Ok(Input::Seeded {
                seed: seed.parse().map_err(|_| "seed")?,
                length: rest.parse().map_err(|_| "length")?,
            }),
            (Self::Fixed, "hex") => Ok(Input::Hex(decode_hex(rest).ok_or("input hex")?)),
            (Self::Fixed, "repeat") => {
                let (hex, count) = rest.split_once('\t').ok_or("row")?;
                let [byte] = decode_hex(hex)
                    .and_then(|bytes| <[u8; 1]>::try_from(bytes).ok())
                    .ok_or("repeat byte")?;
                Ok(Input::Repeat {
                    byte,
                    count: count.parse().map_err(|_| "repeat count")?,
                })
            }
            (Self::Fixed, _) => Err("row kind"),
        }
    }
}

fn decode_hex(hex: &str) -> Option<Vec<u8>> {
    let (pairs, tail) = hex.as_bytes().as_chunks::<2>();
    if !tail.is_empty() {
        return None;
    }
    pairs
        .iter()
        .map(|&[high, low]| Some((hex_digit(high)? << 4) | hex_digit(low)?))
        .collect()
}

fn hex_digit(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        _ => None,
    }
}
