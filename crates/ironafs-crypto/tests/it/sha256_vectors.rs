// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Independent SHA-256 vectors and refusal cases for their reader.

use ironafs_crypto::ipc_schema_sha256::{Hasher, LEN, TooLong, digest};

use super::support::{DigestMismatch, Input, ReadError, VectorFile};

#[test]
fn sha256_one_shot_matches_seeded_vectors() {
    check_vectors(VectorFile::Seeded, digest);
}

#[test]
fn sha256_one_shot_matches_fixed_vectors() {
    check_vectors(VectorFile::Fixed, digest);
}

#[test]
fn sha256_streaming_matches_seeded_vectors() {
    check_vectors(VectorFile::Seeded, streaming_digest);
}

#[test]
fn sha256_streaming_matches_fixed_vectors() {
    check_vectors(VectorFile::Fixed, streaming_digest);
}

#[test]
fn vector_reader_refuses_empty_file() {
    assert_eq!(VectorFile::Seeded.parse(""), Err(ReadError::Empty));
}

#[test]
fn vector_reader_refuses_truncated_digest() {
    let contents = VectorFile::Seeded.read();
    let data = contents.trim_end();
    let (truncated, _) = data.split_at(data.len() - 1);
    assert_eq!(
        VectorFile::Seeded.parse(truncated),
        Err(ReadError::TruncatedDigest {
            line: contents.lines().count(),
        }),
    );
}

#[test]
fn vector_reader_refuses_missing_row() {
    let contents = VectorFile::Seeded.read();
    let (prefix, _) = contents.trim_end().rsplit_once('\n').unwrap();
    assert_eq!(
        VectorFile::Seeded.parse(prefix),
        Err(ReadError::Missing(Input::Seeded {
            seed: 1_048_577,
            length: 1_048_577,
        })),
    );
}

#[test]
fn vector_reader_refuses_extra_row() {
    let contents = VectorFile::Fixed.read();
    let line = contents.lines().count() + 1;
    let row = contents.lines().last().unwrap();
    let extra = format!("{}\n{row}", contents.trim_end());
    assert_eq!(
        VectorFile::Fixed.parse(&extra),
        Err(ReadError::Extra {
            line,
            input: Input::Repeat {
                byte: 0x5a,
                count: 1_000_003,
            },
        }),
    );
}

#[test]
fn vector_reader_refuses_unparsable_row() {
    let contents = VectorFile::Seeded.read();
    let (line, _) = contents
        .lines()
        .enumerate()
        .find(|(_, row)| row.starts_with("0\t0\t"))
        .unwrap();
    let changed = contents.replacen("\n0\t0\t", "\ninvalid\t0\t", 1);
    assert_eq!(
        VectorFile::Seeded.parse(&changed),
        Err(ReadError::Unparsable {
            line: line + 1,
            field: "seed",
        }),
    );
}

#[test]
fn vector_runner_refuses_changed_digest_digit() {
    let contents = VectorFile::Fixed.read();
    let original = empty_input_vector(&contents).expected;
    let changed = contents.replacen("\nhex\t\te3", "\nhex\t\tf3", 1);
    let mut expected = original;
    *expected.first_mut().unwrap() = 0xf3;

    assert_eq!(
        empty_input_vector(&changed).check_digest(original),
        Err(DigestMismatch {
            actual: original,
            expected,
        }),
    );
}

fn empty_input_vector(contents: &str) -> super::support::Vector {
    VectorFile::Fixed
        .parse(contents)
        .unwrap()
        .into_iter()
        .find(|vector| vector.input == Input::Hex(Vec::new()))
        .unwrap()
}

fn streaming_digest(bytes: &[u8]) -> Result<[u8; LEN], TooLong> {
    let mut hasher = Hasher::new();
    for part in bytes.chunks(37) {
        hasher.update(part)?;
    }
    Ok(hasher.finish())
}

#[track_caller]
fn check_vectors(file: VectorFile, compute: fn(&[u8]) -> Result<[u8; LEN], TooLong>) {
    let rows = file
        .parse(&file.read())
        .unwrap_or_else(|error| panic!("{}: {error:?}", file.name()));
    for vector in rows {
        let actual = compute(&vector.input.bytes()).unwrap();
        assert_eq!(
            vector.check_digest(actual),
            Ok(()),
            "{}:{}: digest mismatch",
            file.name(),
            vector.line,
        );
    }
}
