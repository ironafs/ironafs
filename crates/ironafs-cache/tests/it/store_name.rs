// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The rules of a name in a store's directory (seams and scheduling
//! specification, 5.5, point 2): every short name exhaustively, and random
//! names around the length cap, with replay of the tracked fuzz seeds.

use ironafs_test_support::{Exhaustive, Property, Source, read_fuzz_seed};

use super::store_name_invariants::assert_name;

const TARGET: &str = "ironafs-cache_store_name";

#[test]
fn store_name_seed_at_cap_is_accepted() {
    let input = read_fuzz_seed(TARGET, "name-at-cap");
    assert_eq!(input.len(), 255);
    assert!(assert_name(&input).is_some());
}

#[test]
fn store_name_seed_over_cap_is_refused() {
    let input = read_fuzz_seed(TARGET, "name-over-cap");
    assert_eq!(input.len(), 256);
    assert_eq!(assert_name(&input), None);
}

#[test]
fn store_name_seed_that_is_not_utf8_is_refused() {
    let input = read_fuzz_seed(TARGET, "name-not-utf8");
    assert!(str::from_utf8(&input).is_err());
    assert_eq!(assert_name(&input), None);
}

#[test]
fn store_name_accepts_exactly_the_valid_names_of_up_to_two_bytes() {
    Exhaustive::new("every name of up to two bytes", 1 + 256 + 256 * 256).check(
        |source: &mut Source| source.bytes(0..=2),
        |name| {
            let _ = assert_name(name);
        },
    );
}

/// The labels of [`name_around_the_cap`]'s shapes that must all occur.
const VALID: &str = "a valid name";
const TOO_LONG: &str = "a name of allowed bytes over the cap";
const ONE_BYTE_ANY: &str = "a name with any one byte in an allowed one's place";

/// A name of allowed bytes, its length at or next to the cap or any up to
/// past it, half the time with any one byte in place of one of them.
fn name_around_the_cap(source: &mut Source) -> Vec<u8> {
    let length = if source.bool() {
        *source.pick(&[1, 254, 255, 256])
    } else {
        source.usize_in(3..=264)
    };
    let mut name: Vec<u8> = (0..length)
        .map(|_| *source.pick(b"abcdefghijklmnopqrstuvwxyz0123456789_-"))
        .collect();
    if source.bool() {
        source.mark_label(ONE_BYTE_ANY);
        let at = source.usize_in(0..=name.len() - 1);
        name[at] = source.u8();
    } else {
        source.mark_label(if length <= 255 { VALID } else { TOO_LONG });
    }
    name
}

#[test]
fn store_name_accepts_exactly_the_valid_names_around_the_cap() {
    Property::new("store names around the length cap")
        .require_label(VALID, 32)
        .require_label(TOO_LONG, 8)
        .require_label(ONE_BYTE_ANY, 32)
        .check(name_around_the_cap, |name| {
            let _ = assert_name(name);
        });
}
