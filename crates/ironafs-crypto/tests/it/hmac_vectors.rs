// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Independent keyed reference vectors and reader controls.

use std::fmt::Write;
use std::fs;
use std::path::Path;

use ironafs_crypto::opaque_reference_hmac::{
    Computation, KEY_LEN, Key, LEN, Reference, TooLong, Wipe, WrongKeyLength, compute,
};
use ironafs_test_support::Source;

use super::support::{
    DigestMismatch, HMAC_FILE, HmacInput, Input, ReadError, Vector, parse_hmac_vectors,
    read_hmac_vectors,
};

pub(super) fn erase(bytes: &mut [u8]) {
    bytes.fill(0);
}

#[test]
fn public_one_shot_matches_seeded_tags() {
    check_public_vectors(compute);
}

#[test]
fn public_streaming_matches_seeded_tags() {
    check_public_vectors(streaming);
}

pub(super) fn streaming(key: &Key, bytes: &[u8]) -> Result<Reference, TooLong> {
    let mut computation = Computation::new(key)?;
    computation.update(&[])?;
    for part in bytes.chunks(37) {
        computation.update(part)?;
    }
    computation.update(&[])?;
    computation.finish()
}

#[track_caller]
fn check_public_vectors(run: fn(&Key, &[u8]) -> Result<Reference, TooLong>) {
    let mut checked = 0;
    let mut wrong = 0;
    let mut first = None;
    for row in vectors() {
        let mut input = row.input.key.bytes();
        if input.len() != KEY_LEN {
            continue;
        }
        let key = Key::new(&mut input, Wipe::new(erase)).unwrap();
        assert_eq!(input, [0; KEY_LEN], "{HMAC_FILE}:{}: handover", row.line);
        let actual = run(&key, &row.input.message.bytes()).unwrap();
        if let Err(mismatch) = row.check_digest(*actual.as_bytes()) {
            wrong += 1;
            first.get_or_insert((row.line, mismatch));
        }
        checked += 1;
    }
    assert_eq!(checked, 260);
    assert_eq!(
        wrong, 0,
        "{HMAC_FILE}: public tag mismatch, first {first:?}"
    );
}

#[test]
fn rejects_and_erases_every_other_fixture_width() {
    let mut count = 0;
    for row in vectors() {
        let mut input = row.input.key.bytes();
        if input.len() != KEY_LEN {
            assert_eq!(
                Key::new(&mut input, Wipe::new(erase)).unwrap_err(),
                WrongKeyLength,
                "{HMAC_FILE}:{}: key length",
                row.line
            );
            assert_eq!(
                input,
                vec![0; input.len()],
                "{HMAC_FILE}:{}: erasure",
                row.line
            );
            count += 1;
        }
    }
    assert_eq!(count, 1_560);
}

#[test]
fn source_and_seeded_input_agree_and_each_nonempty_width_has_a_nonzero_last_byte() {
    let mut witnessed = [false; 6];
    let nonempty_widths = [1, 32, 63, 64, 65, 131];
    let mut previous = None;
    for row in vectors() {
        if previous.as_ref() != Some(&row.input.message) {
            check_seeded_input(&row.input.message);
            previous = Some(row.input.message);
        }
        let key = check_seeded_input(&row.input.key);
        if key.last().is_some_and(|byte| *byte != 0) {
            let slot = nonempty_widths
                .iter()
                .position(|length| *length == key.len())
                .unwrap();
            witnessed[slot] = true;
        }
    }
    assert_eq!(witnessed, [true; 6]);
}

#[track_caller]
fn check_seeded_input(input: &Input) -> Vec<u8> {
    let Input::Seeded { seed, length } = *input else {
        panic!("expected a seeded input");
    };
    let bytes = input.bytes();
    let regenerated = Source::from_choices(vec![0, seed]).bulk_bytes(length..=length);
    assert!(bytes == regenerated, "seed {seed}, length {length}");
    bytes
}

const TAGS_START: &str = "const EXPECTED_TAGS: &str = \"\n";
const TAGS_END: &str = "\n\";\n";

fn projection(source: &str) -> Option<&str> {
    super::support::literal_parts(source, TAGS_START).map(|(_, data, _)| data)
}

fn tag_lines(rows: &[Vector<HmacInput>]) -> String {
    let mut output = String::new();
    for (i, row) in rows.iter().enumerate() {
        if i > 0 {
            output.push('\n');
        }
        for byte in row.expected {
            write!(output, "{byte:02x}").unwrap();
        }
    }
    output
}

#[test]
fn unit_tag_projection_matches_the_validated_file_byte_for_byte() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/hmac256/tests.rs");
    let source = fs::read_to_string(path).unwrap();
    let expected = tag_lines(&vectors());
    let actual = projection(&source).unwrap();
    assert_eq!(actual.lines().count(), 1_820);
    assert!(
        actual == expected,
        "compiled tags differ from the fixture projection"
    );
}

#[test]
fn projection_rejects_wrong_delimiters_and_changed_missing_or_duplicate_tags() {
    let expected = tag_lines(&vectors());
    let (first, tail) = expected.split_once('\n').unwrap();
    let new_digit = if first.starts_with('0') { "1" } else { "0" };
    let changed = format!("{new_digit}{}", expected.get(1..).unwrap());
    for data in [changed, tail.to_owned(), format!("{first}\n{expected}")] {
        let file = format!("{TAGS_START}{data}{TAGS_END}");
        assert_ne!(projection(&file), Some(expected.as_str()));
    }
    let complete = format!("{TAGS_START}{expected}{TAGS_END}");
    for invalid in [
        expected.clone(),
        format!("{TAGS_START}{expected}"),
        format!("{complete}{complete}"),
        format!("{complete}{TAGS_END}"),
    ] {
        assert_eq!(projection(&invalid), None);
    }
}

#[test]
fn reader_refuses_empty_missing_duplicate_extra_and_reordered_rows() {
    let data = read_hmac_vectors();
    let last = data.lines().last().unwrap();
    let (prefix, _) = data.trim_end().rsplit_once('\n').unwrap();
    let rows = vectors();
    let final_input = || parse_hmac_vectors(&data).unwrap().pop().unwrap().input;
    assert_eq!(parse_hmac_vectors(""), Err(ReadError::Empty));
    assert_eq!(
        parse_hmac_vectors(&format!("{prefix}\n")),
        Err(ReadError::Missing(final_input()))
    );
    let appended = format!("{data}{last}\n");
    assert_eq!(
        parse_hmac_vectors(&appended),
        Err(ReadError::Extra {
            line: data.lines().count() + 1,
            input: final_input()
        })
    );
    let first = rows.first().unwrap();
    let second = rows.get(1).unwrap();
    let first_row = data.lines().nth(first.line - 1).unwrap();
    let second_row = data.lines().nth(second.line - 1).unwrap();
    let swapped = data.replacen(
        &format!("{first_row}\n{second_row}\n"),
        &format!("{second_row}\n{first_row}\n"),
        1,
    );
    assert_eq!(
        parse_hmac_vectors(&swapped),
        Err(ReadError::OutOfOrder {
            line: first.line,
            input: HmacInput {
                message: Input::Seeded { seed: 1, length: 0 },
                key: Input::Seeded {
                    seed: 1_099_511_627_777,
                    length: 1
                },
            },
        })
    );
    let extra = data.replacen("\n0\t1\t0\t", "\n258\t259\t0\t", 1);
    assert_eq!(
        parse_hmac_vectors(&extra),
        Err(ReadError::Extra {
            line: first.line,
            input: HmacInput {
                message: Input::Seeded {
                    seed: 259,
                    length: 258
                },
                key: Input::Seeded {
                    seed: 1_099_511_627_776,
                    length: 0
                },
            },
        })
    );
}

#[test]
fn reader_refuses_bad_rows_seeds_key_hex_and_truncated_tags() {
    let data = read_hmac_vectors();
    let mut rows = vectors().into_iter();
    let first = rows.next().unwrap();
    let second = rows.next().unwrap();
    for (from, to, line, field) in [
        ("\n0\t1\t0\t", "\nmalformed\t", first.line, "row"),
        ("\n0\t1\t0\t", "\n0\tx\t0\t", first.line, "message seed"),
        (
            "\n0\t1\t0\t1099511627776",
            "\n0\t1\t0\tx",
            first.line,
            "key seed",
        ),
        (
            "\t1099511627777\tc5\t",
            "\t1099511627777\tC5\t",
            second.line,
            "key hex",
        ),
        (
            "\t1099511627777\tc5\t",
            "\t1099511627777\tc4\t",
            second.line,
            "key bytes",
        ),
        (
            "\t1099511627777\tc5\t",
            "\t1099511627778\tc5\t",
            second.line,
            "key bytes",
        ),
    ] {
        assert!(data.contains(from));
        assert_eq!(
            parse_hmac_vectors(&data.replacen(from, to, 1)),
            Err(ReadError::Unparsable { line, field })
        );
    }
    let wrong_seed = data.replacen("\n0\t1\t0\t", "\n0\t2\t0\t", 1);
    assert_eq!(
        parse_hmac_vectors(&wrong_seed),
        Err(ReadError::Extra {
            line: first.line,
            input: HmacInput {
                message: Input::Seeded { seed: 2, length: 0 },
                key: Input::Seeded {
                    seed: 1_099_511_627_776,
                    length: 0
                },
            },
        })
    );
    let last = data.trim_end();
    let truncated = format!("{}\n", last.get(..last.len() - 1).unwrap());
    assert_eq!(
        parse_hmac_vectors(&truncated),
        Err(ReadError::TruncatedDigest {
            line: data.lines().count()
        })
    );
    assert_eq!(parse_hmac_vectors(last), Err(ReadError::FileEncoding));
    assert_eq!(
        parse_hmac_vectors(&data.replacen('\n', "\r\n", 1)),
        Err(ReadError::FileEncoding)
    );
}

#[test]
fn runner_refuses_one_changed_expected_byte() {
    let data = read_hmac_vectors();
    let original = vectors().remove(0).expected;
    let altered = data.replacen("\t\tb613", "\t\ta613", 1);
    let row = parse_hmac_vectors(&altered).unwrap().remove(0);
    let mut expected = original;
    expected[0] = 0xa6;
    assert_eq!(
        row.check_digest(original),
        Err(DigestMismatch {
            actual: original,
            expected
        })
    );
}

fn erase_alt(bytes: &mut [u8]) {
    erase(bytes);
}

#[test]
fn debug_redacts_secrets_and_hides_non_secret_fields() {
    let wipe_a = Wipe::new(erase);
    let wipe_b = Wipe::new(erase_alt);
    let key_a = Key::new(&mut [0x6b; KEY_LEN], wipe_a).unwrap();
    let key_b = Key::new(&mut [0x14; KEY_LEN], wipe_b).unwrap();

    let mut comp_a = Computation::new(&key_a).unwrap();
    comp_a.update(b"first message").unwrap();
    let mut comp_b = Computation::new(&key_b).unwrap();
    comp_b.update(b"different payload").unwrap();
    let fresh = Computation::new(&key_a).unwrap();

    let secrets: [&dyn core::fmt::Debug; 5] = [&key_a, &key_b, &fresh, &comp_a, &comp_b];
    for value in secrets {
        assert_eq!(format!("{value:?}"), "[redacted]");
        assert_eq!(format!("{value:#?}"), "[redacted]");
    }
    assert_eq!(format!("{key_a:?}"), format!("{key_b:?}"));
    assert_eq!(format!("{key_a:#?}"), format!("{key_b:#?}"));
    assert_eq!(format!("{comp_a:?}"), format!("{comp_b:?}"));
    assert_eq!(format!("{comp_a:#?}"), format!("{comp_b:#?}"));

    let reference_a = comp_a.finish().unwrap();
    let reference_b = comp_b.finish().unwrap();
    assert_eq!(reference_a.as_bytes().len(), LEN);
    assert_ne!(reference_a.as_bytes(), reference_b.as_bytes());
    let non_secrets: [(&dyn core::fmt::Debug, &str); 4] = [
        (&wipe_a, "Wipe { .. }"),
        (&wipe_b, "Wipe { .. }"),
        (&reference_a, "Reference { .. }"),
        (&reference_b, "Reference { .. }"),
    ];
    for (value, expected) in non_secrets {
        assert_eq!(format!("{value:?}"), expected);
        assert_eq!(format!("{value:#?}"), expected);
    }
}

pub(super) fn vectors() -> Vec<Vector<HmacInput>> {
    parse_hmac_vectors(&read_hmac_vectors()).unwrap()
}
