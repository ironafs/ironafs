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
pub(super) struct Vector<T = Input> {
    pub(super) line: usize,
    pub(super) input: T,
    pub(super) expected: [u8; LEN],
}

#[derive(Debug, Eq, PartialEq)]
pub(super) struct DigestMismatch {
    pub(super) actual: [u8; LEN],
    pub(super) expected: [u8; LEN],
}

impl<T> Vector<T> {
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
pub(super) enum ReadError<T = Input> {
    Empty,
    TruncatedDigest { line: usize },
    Missing(T),
    Extra { line: usize, input: T },
    OutOfOrder { line: usize, input: T },
    FileEncoding,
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
        read_vector_file(self.name())
    }

    pub(super) fn parse(self, contents: &str) -> Result<Vec<Vector>, ReadError> {
        parse_vectors(contents, self.expected_inputs(), false, |fields| {
            self.parse_input(fields)
        })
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

#[track_caller]
fn read_vector_file(name: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/vectors")
        .join(name);
    fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

fn parse_vectors<T: Ord>(
    contents: &str,
    mut remaining: BTreeSet<T>,
    ordered: bool,
    parse_input: impl Fn(&str) -> Result<T, &'static str>,
) -> Result<Vec<Vector<T>>, ReadError<T>> {
    let mut vectors = Vec::new();
    for (index, row) in contents.lines().enumerate() {
        if row.starts_with('#') {
            continue;
        }
        let line = index + 1;
        let (fields, hex) = row
            .rsplit_once('\t')
            .ok_or(ReadError::Unparsable { line, field: "row" })?;
        let input = parse_input(fields).map_err(|field| ReadError::Unparsable { line, field })?;
        let in_order = !ordered || remaining.first() == Some(&input);
        if !remaining.remove(&input) {
            return Err(ReadError::Extra { line, input });
        }
        if !in_order {
            return Err(ReadError::OutOfOrder { line, input });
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

#[derive(Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(super) struct HmacInput {
    pub(super) message: Input,
    pub(super) key: Input,
}

fn hmac_inputs() -> BTreeSet<HmacInput> {
    (0..=257)
        .chain([1_048_576, 1_048_577])
        .flat_map(|length| {
            let n = u64::try_from(length).unwrap();
            [0, 1, 32, 63, 64, 65, 131]
                .into_iter()
                .map(move |width| HmacInput {
                    message: Input::Seeded {
                        seed: 1 + n,
                        length,
                    },
                    key: Input::Seeded {
                        seed: (1 << 40) + 256 * n + u64::try_from(width).unwrap(),
                        length: width,
                    },
                })
        })
        .collect()
}

fn parse_hmac_input(fields: &str) -> Result<HmacInput, &'static str> {
    let fields: Vec<_> = fields.splitn(6, '\t').collect();
    let [length, seed, width, key_seed, key_hex] = fields.as_slice() else {
        return Err("row");
    };
    let message = Input::Seeded {
        seed: decimal(seed).ok_or("message seed")?,
        length: decimal(length).ok_or("message length")?,
    };
    let width = decimal::<usize>(width).ok_or("key length")?;
    let key = Input::Seeded {
        seed: decimal(key_seed).ok_or("key seed")?,
        length: width,
    };
    let hex_width = width.checked_mul(2).ok_or("key hex")?;
    if width > 131 || key_hex.len() != hex_width {
        return Err("key hex");
    }
    if decode_hex(key_hex).ok_or("key hex")? != key.bytes() {
        return Err("key bytes");
    }
    Ok(HmacInput { message, key })
}

fn decimal<T: core::str::FromStr>(text: &str) -> Option<T> {
    if (text.starts_with('0') && text.len() != 1) || !text.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    text.parse().ok()
}

pub(super) const HMAC_FILE: &str = "hmac_seeded.txt";

#[track_caller]
pub(super) fn read_hmac_vectors() -> String {
    read_vector_file(HMAC_FILE)
}

pub(super) fn parse_hmac_vectors(
    contents: &str,
) -> Result<Vec<Vector<HmacInput>>, ReadError<HmacInput>> {
    if !contents.is_empty()
        && (!contents.is_ascii() || contents.contains('\r') || !contents.ends_with('\n'))
    {
        return Err(ReadError::FileEncoding);
    }
    parse_vectors(contents, hmac_inputs(), true, parse_hmac_input)
}

pub(super) fn decode_hex(hex: &str) -> Option<Vec<u8>> {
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

/// File identity and disposition lines pinned independently of the manifest.
pub(super) struct CorpusFile {
    pub(super) path: &'static str,
    pub(super) manifest: &'static str,
    pub(super) sha256: &'static str,
    pub(super) run: usize,
    pub(super) skip: usize,
    pub(super) inventory: &'static [&'static str],
}

#[derive(Debug, Eq, PartialEq)]
pub(super) enum IntegrityError {
    Manifest,
    Digest,
}

impl CorpusFile {
    #[track_caller]
    pub(super) fn read(&self) -> (String, Vec<u8>) {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let manifest = fs::read_to_string(root.join(self.manifest)).unwrap();
        let bytes = fs::read(root.join(self.path)).unwrap();
        self.verify(&manifest, &bytes).unwrap();
        (manifest, bytes)
    }

    pub(super) fn verify(&self, manifest: &str, bytes: &[u8]) -> Result<(), IntegrityError> {
        let path = format!("crates/ironafs-crypto/{}", self.path);
        let record = format!(
            "{path}  SHA-256 {}  run {}  skip {}",
            self.sha256, self.run, self.skip
        );
        let mut files = manifest.lines().filter(|line| line.contains("  SHA-256 "));
        if files.next() != Some(record.as_str())
            || files.next().is_some()
            || self.inventory.iter().any(|expected| {
                let (label, _) = expected.split_once(':').unwrap();
                let mut entries = manifest
                    .lines()
                    .filter(|line| line.split_once(':').is_some_and(|(key, _)| key == label));
                entries.next() != Some(*expected) || entries.next().is_some()
            })
        {
            return Err(IntegrityError::Manifest);
        }
        let expected = decode_hex(self.sha256).unwrap();
        let actual = ironafs_crypto::ipc_schema_sha256::digest(bytes).unwrap();
        if actual.as_slice() != expected {
            return Err(IntegrityError::Digest);
        }
        Ok(())
    }
}

#[derive(Debug, Eq, PartialEq)]
pub(super) struct MacCase {
    pub(super) id: usize,
    pub(super) key: Vec<u8>,
    pub(super) message: Vec<u8>,
    pub(super) tag: Vec<u8>,
}

impl MacCase {
    pub(super) fn matches_tag(&self, actual: &[u8; LEN]) -> bool {
        actual.get(..self.tag.len()) == Some(self.tag.as_slice())
    }
}

/// Separates the sole plain multiline string declaration from its surroundings.
pub(super) fn literal_parts<'a>(
    source: &'a str,
    start: &str,
) -> Option<(&'a str, &'a str, &'a str)> {
    const END: &str = "\n\";\n";
    let (prefix, rest) = source.split_once(start)?;
    let (data, suffix) = rest.split_once(END)?;
    if source.matches(start).count() != 1 || suffix.contains(END) {
        return None;
    }
    Some((prefix, data, suffix))
}
