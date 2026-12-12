// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Properties of the cell name: a name the rule allows is accepted in its
//! canonical form, whatever its case and final dot; every accepted name
//! has the rule's shape and constructs itself again.

use ironafs_test_support::{Property, Source};

use super::cell_name_invariants::check_input;

const LETTERS: &[u8] = b"abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789";

/// A label the rule allows: letters and digits at both ends, hyphens
/// allowed inside.
fn label(source: &mut Source) -> Vec<u8> {
    let length = source.usize_in(1..=63);
    (0..length)
        .map(|index| {
            if index == 0 || index == length - 1 || source.weighted(&[4, 1]) == 0 {
                *source.pick(LETTERS)
            } else {
                b'-'
            }
        })
        .collect()
}

/// A name the rule allows, as typed: any case, perhaps a final dot.
fn valid_input(source: &mut Source) -> Vec<u8> {
    let mut name = label(source);
    for _ in 0..source.usize_in(0..=4) {
        let next = label(source);
        if name.len() + 1 + next.len() > 253 {
            break;
        }
        name.push(b'.');
        name.extend(next);
    }
    if source.bool() {
        name.push(b'.');
    }
    name
}

#[test]
fn new_accepts_every_valid_name_in_canonical_form() {
    Property::new("cell name: valid input").check(valid_input, |input| {
        check_input(input)?
            .map(|_| ())
            .map_err(|error| error.to_string())
    });
}

#[test]
fn new_accepted_names_have_rule_shape_and_are_fixed_points() {
    const PIECES: &[&[u8]] = &[
        b"a",
        b"Z",
        b"0",
        b"-",
        b".",
        b"..",
        b"_",
        b"\xC3\xA9",
        b" ",
        b"\xFF",
        b"xn--",
    ];
    Property::new("cell name: any input").cases(4_096).check(
        |source| {
            let mut bytes = Vec::new();
            for _ in 0..source.usize_in(0..=80) {
                bytes.extend_from_slice(source.pick(PIECES));
            }
            bytes
        },
        |input| check_input(input).map(|_| ()),
    );
}
