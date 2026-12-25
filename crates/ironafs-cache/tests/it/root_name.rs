// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The grammar of the root's temporaries, over seeded inputs (seams and
//! scheduling specification, 10.2).

use ironafs_cache::{RootFamily, RootTemp};
use ironafs_test_support::{Property, Source};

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

/// A name near the grammar: a valid one with one byte changed, dropped or
/// added, or any short text.
fn near_name(source: &mut Source) -> String {
    let mut name = temp(source).name().into_bytes();
    let at = source.usize_in(0..=name.len() - 1);
    match source.weighted(&[4, 2, 2, 1]) {
        0 => name[at] = *source.pick(b"0123456789abcdefABCDEFg-+ _t/"),
        1 => {
            name.remove(at);
        }
        2 => name.insert(at, *source.pick(b"0123456789abcdef-")),
        _ => return source.ascii_string(64),
    }
    String::from_utf8(name).unwrap()
}

#[test]
fn parse_accepts_only_a_name_it_writes_back() {
    Property::new("a parsed root temporary writes back the same name").check(near_name, |name| {
        if let Some(temp) = RootTemp::parse(name) {
            assert_eq!(&temp.name(), name);
        }
    });
}
