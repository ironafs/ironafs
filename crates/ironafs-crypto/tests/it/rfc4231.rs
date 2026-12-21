// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Integrity and inventory of the test-only RFC transcription.

use super::support::{CorpusFile, IntegrityError, MacCase, decode_hex, literal_parts};

const FILE: CorpusFile = CorpusFile {
    path: "src/hmac256/rfc4231.rs",
    manifest: "tests/conformance/ietf-rfc4231/SOURCE.md",
    sha256: "d3c4cc6762a3d614541b0b2fcc6b87fa4e346eb51c23742379b2f56cc6a0887e",
    run: 7,
    skip: 0,
    inventory: &["run ids: 1-7"],
};

const START: &str = "pub(super) const CASES: &str = \"\n";
const SIZES: [(usize, usize, usize); 7] = [
    (20, 8, 256),
    (4, 28, 256),
    (20, 50, 256),
    (25, 50, 256),
    (20, 20, 128),
    (131, 54, 256),
    (131, 152, 256),
];

#[derive(Debug, Eq, PartialEq)]
enum BadRow {
    Literal,
    Count,
    Field(usize),
    Id(usize),
    Length(usize),
}

fn parse(bytes: &[u8]) -> Result<Vec<MacCase>, BadRow> {
    let source = core::str::from_utf8(bytes).map_err(|_| BadRow::Literal)?;
    let (header, rows, suffix) = literal_parts(source, START).ok_or(BadRow::Literal)?;
    if !source.is_ascii()
        || source.contains('\r')
        || !header
            .lines()
            .all(|line| line.is_empty() || line.starts_with("// "))
        || !suffix.is_empty()
    {
        return Err(BadRow::Literal);
    }
    if rows.lines().count() != SIZES.len() {
        return Err(BadRow::Count);
    }
    rows.lines()
        .zip(SIZES)
        .enumerate()
        .map(|(index, (row, (key_len, msg_len, bits)))| {
            let id = index + 1;
            let fields: Vec<_> = row.splitn(6, '\t').collect();
            let [number, key, message, width, tag] = fields.as_slice() else {
                return Err(BadRow::Field(id));
            };
            if *number != id.to_string() {
                return Err(BadRow::Id(id));
            }
            let key = decode_hex(key).ok_or(BadRow::Field(id))?;
            let message = decode_hex(message).ok_or(BadRow::Field(id))?;
            let tag = decode_hex(tag).ok_or(BadRow::Field(id))?;
            if *width != bits.to_string()
                || key.len() != key_len
                || message.len() != msg_len
                || tag.len() * 8 != bits
            {
                return Err(BadRow::Length(id));
            }
            Ok(MacCase {
                id,
                key,
                message,
                tag,
            })
        })
        .collect()
}

#[test]
fn rfc4231_integrity_and_inventory() {
    let (_, bytes) = FILE.read();
    let cases = parse(&bytes).unwrap();
    assert_eq!(cases.len(), 7);
}

#[test]
fn rfc4231_changed_file_and_manifest_fail_integrity() {
    let (manifest, mut bytes) = FILE.read();
    bytes[0] ^= 1;
    assert_eq!(FILE.verify(&manifest, &bytes), Err(IntegrityError::Digest));
    bytes[0] ^= 1;
    let wrong = manifest.replace("run 7  skip 0", "run 6  skip 1");
    assert_eq!(FILE.verify(&wrong, &bytes), Err(IntegrityError::Manifest));
    let wrong = manifest.replace(FILE.sha256, &"0".repeat(64));
    assert_eq!(FILE.verify(&wrong, &bytes), Err(IntegrityError::Manifest));
    let wrong = manifest.replace("run ids: 1-7", "run ids: 2-8");
    assert_eq!(FILE.verify(&wrong, &bytes), Err(IntegrityError::Manifest));
}

#[test]
fn rfc4231_parser_rejects_bad_declaration_and_rows() {
    let (_, bytes) = FILE.read();
    let data = core::str::from_utf8(&bytes).unwrap();
    let (_, rows, _) = literal_parts(data, START).unwrap();
    let (first, remaining) = rows.split_once('\n').unwrap();
    let (second, tail) = remaining.split_once('\n').unwrap();
    let (_, fields) = first.split_once('\t').unwrap();
    let (key, remainder) = fields.split_once('\t').unwrap();
    let malformed = format!("1\tG{}\t{remainder}\n{remaining}", key.get(1..).unwrap());
    let short = format!("1\t{}\t{remainder}\n{remaining}", key.get(2..).unwrap());
    let module = |rows: &str| format!("{START}{rows}\n\";\n");
    for (changed, expected) in [
        (format!("{data}{data}"), BadRow::Literal),
        (format!("{data}fn extra() {{}}\n"), BadRow::Literal),
        (module(remaining), BadRow::Count),
        (module(&format!("{first}\n{first}\n{tail}")), BadRow::Id(2)),
        (module(&format!("{second}\n{first}\n{tail}")), BadRow::Id(1)),
        (module(&malformed), BadRow::Field(1)),
        (module(&short), BadRow::Length(1)),
        (data.replacen("\t128\t", "\t256\t", 1), BadRow::Length(5)),
        (
            data.replacen("\t128\t", "\t128\textra\t", 1),
            BadRow::Field(5),
        ),
    ] {
        assert_eq!(parse(changed.as_bytes()), Err(expected));
    }
}

#[test]
fn rfc4231_changed_expected_byte_and_prefix_boundaries_are_distinguished() {
    let (_, bytes) = FILE.read();
    let mut cases = parse(&bytes).unwrap();
    let mut actual = [0; 32];
    let full = &mut cases[0];
    actual.copy_from_slice(&full.tag);
    assert!(full.matches_tag(&actual));
    full.tag[0] ^= 1;
    assert!(!full.matches_tag(&actual));

    let prefix = &mut cases[4];
    actual[..16].copy_from_slice(&prefix.tag);
    assert!(prefix.matches_tag(&actual));
    prefix.tag[0] ^= 0x80;
    assert!(!prefix.matches_tag(&actual));
    prefix.tag[0] ^= 0x80;
    prefix.tag[15] ^= 1;
    assert!(!prefix.matches_tag(&actual));
    prefix.tag[15] ^= 1;
    actual[16] ^= 0x80;
    assert!(prefix.matches_tag(&actual));
}
