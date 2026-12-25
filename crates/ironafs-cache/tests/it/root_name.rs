// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The grammar of the root's temporaries, over seeded inputs (seams and
//! scheduling specification, 10.2), with replay of the tracked fuzz seeds.

use std::fs;
use std::path::Path;

use ironafs_cache::{RootFamily, RootTemp};
use ironafs_test_support::{Property, Source};

use super::root_name_invariants::assert_parse;

/// Reads a root temporary's seed from the tracked corpus.
///
/// # Panics
///
/// Panics if the seed cannot be read.
#[track_caller]
fn read_seed(name: &str) -> Vec<u8> {
    let directory =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fuzz/seeds/ironafs-cache_root_temp");
    fs::read(directory.join(name)).unwrap_or_else(|error| panic!("{name}: {error}"))
}

#[test]
fn parse_seed_in_the_grammar_reads_back_each_part() {
    let expected = RootTemp::new(
        RootFamily::Generation,
        *b"\x00\x01\x02\x03\x04\x05\x06\x07\x08\x09\x0a\x0b\x0c\x0d\x0e\x0f",
        1,
    );
    assert_eq!(assert_parse(&read_seed("name-valid")), Some(expected));
}

#[test]
fn parse_seed_that_is_not_utf8_names_no_temporary() {
    let input = read_seed("name-not-utf8");
    assert!(str::from_utf8(&input).is_err());
    assert_eq!(assert_parse(&input), None);
}

#[test]
fn parse_seeds_at_and_over_the_cap_name_no_temporary() {
    for (name, size) in [("name-at-cap", 255), ("name-over-cap", 256)] {
        let input = read_seed(name);
        assert_eq!(input.len(), size, "{name}");
        assert_eq!(assert_parse(&input), None, "{name}");
    }
}

fn temp(source: &mut Source) -> RootTemp {
    let family = *source.pick(RootFamily::ALL);
    let instance: [u8; 16] = source.bytes(16..=16).try_into().unwrap();
    RootTemp::new(family, instance, source.u64())
}

#[test]
fn temp_round_trips_through_its_name() {
    Property::new("a root temporary round-trips through its name").check(temp, |temp| {
        assert_eq!(RootTemp::parse(&temp.name()), Some(*temp));
    });
}

#[test]
fn temps_of_a_family_order_as_their_names() {
    Property::new("root temporaries order as their names").check(
        |source| {
            let first = temp(source);
            // Half the pairs share an instance id, so the attempt decides.
            let instance = if source.bool() {
                first.instance()
            } else {
                temp(source).instance()
            };
            (first, RootTemp::new(first.family(), instance, source.u64()))
        },
        |(first, second)| {
            assert_eq!(first.cmp(second), first.name().cmp(&second.name()));
        },
    );
}

/// The labels of [`near_name`]'s shapes that must all occur.
const VALID: &str = "a name in the grammar";
const NEAR: &str = "a valid name with one ASCII byte changed";
const NOT_ASCII: &str = "a name with a character outside ASCII";
const NOT_UTF8: &str = "a name that is not UTF-8";

/// A name as a directory listing could give it: a valid one; a valid one
/// with one byte changed, dropped or added, or with a character outside
/// ASCII or a byte outside UTF-8 in one byte's place; or any short text.
fn near_name(source: &mut Source) -> Vec<u8> {
    let mut name = temp(source).name().into_bytes();
    let at = source.usize_in(0..=name.len() - 1);
    match source.weighted(&[2, 4, 2, 2, 2, 2, 1]) {
        0 => source.mark_label(VALID),
        1 => {
            source.mark_label(NEAR);
            name[at] = *source.pick(b"0123456789abcdefABCDEFg-+ _t/");
        }
        2 => {
            source.mark_label(NEAR);
            name.remove(at);
        }
        3 => {
            source.mark_label(NEAR);
            name.insert(at, *source.pick(b"0123456789abcdef-"));
        }
        4 => {
            source.mark_label(NOT_ASCII);
            let character = *source.pick(&["\u{e9}", "\u{ff10}", "\u{1f600}", "\u{661}"]);
            name.splice(at..=at, character.bytes());
        }
        5 => {
            source.mark_label(NOT_UTF8);
            name[at] = *source.pick(&[0x80, 0xc3, 0xff]);
        }
        _ => return source.ascii_string(64).into_bytes(),
    }
    name
}

#[test]
fn parse_accepts_exactly_the_names_of_the_grammar() {
    Property::new("a root temporary parses from exactly its grammar")
        .require_label(VALID, 8)
        .require_label(NEAR, 64)
        .require_label(NOT_ASCII, 8)
        .require_label(NOT_UTF8, 8)
        .check(near_name, |name| {
            let _ = assert_parse(name);
        });
}
