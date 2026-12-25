// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The names of the root: the vectors of the seams and scheduling
//! specification, 10.1, its refused names (10.3), and that the reserved
//! names never meet (5.5, point 2).

use alloc::string::String;
use alloc::vec::Vec;

use super::{RootFamily, RootPage, RootRecord, RootReplace, RootTemp, is_reserved};
use crate::{MAX_NAME_BYTES, StoreDir, StoreName};

const COUNTING: [u8; 16] = [
    0x00, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0a, 0x0b, 0x0c, 0x0d, 0x0e, 0x0f,
];

// Generate the expected list and an exhaustive match from the same rows:
// a variant without a row does not compile.
macro_rules! table {
    ($rows:ident, $expected:ident: $kind:ident { $($variant:ident => $text:literal,)* }) => {
        const $rows: &[$kind] = &[$($kind::$variant),*];

        fn $expected(value: $kind) -> &'static str {
            match value {
                $($kind::$variant => $text,)*
            }
        }
    };
}

table! {
    FAMILIES, expected_prefix: RootFamily {
        Generation => "cfggen-t-",
    }
}

table! {
    RECORDS, expected_name: RootRecord {
        GenerationA => "cfggen-a",
        GenerationB => "cfggen-b",
        GenerationEvidenceA => "cfggen-e",
        GenerationEvidenceB => "cfggen-e2",
    }
}

#[test]
fn all_families_are_listed_with_their_prefixes() {
    assert_eq!(RootFamily::ALL, FAMILIES);
    for &family in RootFamily::ALL {
        assert_eq!(family.temp_prefix(), expected_prefix(family), "{family:?}");
    }
}

#[test]
fn all_records_are_listed_with_their_reserved_names() {
    assert_eq!(RootRecord::ALL, RECORDS);
    for &record in RootRecord::ALL {
        assert_eq!(record.name(), expected_name(record), "{record:?}");
    }
}

#[test]
fn every_record_belongs_to_a_listed_family() {
    for &record in RootRecord::ALL {
        assert!(RootFamily::ALL.contains(&record.family()), "{record:?}");
    }
    assert_eq!(RootRecord::GenerationA.family(), RootFamily::Generation);
}

#[test]
fn temp_name_is_prefix_instance_and_attempt_in_lower_case_hex() {
    let first = RootTemp::new(RootFamily::Generation, COUNTING, 1);
    assert_eq!(
        first.name(),
        "cfggen-t-000102030405060708090a0b0c0d0e0f-0000000000000001"
    );
    assert_eq!(first.name().len(), 58);
    let last = RootTemp::new(RootFamily::Generation, [0xff; 16], u64::MAX);
    assert_eq!(
        last.name(),
        "cfggen-t-ffffffffffffffffffffffffffffffff-ffffffffffffffff"
    );
    let zero = RootTemp::new(RootFamily::Generation, [0; 16], 0);
    assert_eq!(
        zero.name(),
        "cfggen-t-00000000000000000000000000000000-0000000000000000"
    );
}

#[test]
fn temp_parse_reads_back_each_part() {
    let temp = RootTemp::parse("cfggen-t-000102030405060708090a0b0c0d0e0f-00000000000000a1");
    let temp = temp.unwrap();
    assert_eq!(temp.family(), RootFamily::Generation);
    assert_eq!(temp.instance(), COUNTING);
    assert_eq!(temp.attempt(), 0xa1);
}

#[test]
fn temp_parse_refuses_each_name_outside_the_grammar() {
    for refused in [
        "",
        "cfggen-a",
        "cfggen-t-",
        // Upper case, in each part.
        "cfggen-t-000102030405060708090A0B0C0D0E0F-0000000000000001",
        "cfggen-t-000102030405060708090a0b0c0d0e0f-00000000000000A1",
        "CFGGEN-T-000102030405060708090a0b0c0d0e0f-0000000000000001",
        // One digit short and one over, in each part.
        "cfggen-t-000102030405060708090a0b0c0d0e0-0000000000000001",
        "cfggen-t-000102030405060708090a0b0c0d0e0f0-0000000000000001",
        "cfggen-t-000102030405060708090a0b0c0d0e0f-000000000000001",
        "cfggen-t-000102030405060708090a0b0c0d0e0f-00000000000000001",
        // No hyphen, a second one, and one in a digit's place.
        "cfggen-t-000102030405060708090a0b0c0d0e0f00000000000000001",
        "cfggen-t-000102030405060708090a0b0c0d0e0f--000000000000001",
        "cfggen-t-000102030405060708090a0b0c0d0e0f-0000000000000001-",
        "cfggen-t-00010203040506070-090a0b0c0d0e0f-0000000000000001",
        // What an integer parser would take: a sign, a space, a prefix.
        "cfggen-t-+00102030405060708090a0b0c0d0e0f-0000000000000001",
        "cfggen-t-000102030405060708090a0b0c0d0e0f-+000000000000001",
        "cfggen-t- 00102030405060708090a0b0c0d0e0f-0000000000000001",
        "cfggen-t-0x0102030405060708090a0b0c0d0e0f-0000000000000001",
        // Not a hex digit, and not ASCII.
        "cfggen-t-g00102030405060708090a0b0c0d0e0f-0000000000000001",
        "cfggen-t-\u{e9}0102030405060708090a0b0c0d0e0f-0000000000000001",
        // Another prefix, and text around the name.
        "cfggen-u-000102030405060708090a0b0c0d0e0f-0000000000000001",
        "xcfggen-t-000102030405060708090a0b0c0d0e0f-0000000000000001",
        "cfggen-t-000102030405060708090a0b0c0d0e0f-0000000000000001\n",
    ] {
        assert_eq!(RootTemp::parse(refused), None, "{refused:?}");
    }
}

#[test]
fn every_root_name_is_a_store_name() {
    for &record in RootRecord::ALL {
        assert!(StoreName::new(record.name()).is_some(), "{record:?}");
    }
    for &family in RootFamily::ALL {
        let name = RootTemp::new(family, [0xff; 16], u64::MAX).name();
        assert!(StoreName::new(&name).is_some(), "{name}");
        assert!(name.len() <= MAX_NAME_BYTES);
    }
}

#[test]
fn no_record_is_named_like_another_or_like_a_temporary() {
    for (index, record) in RootRecord::ALL.iter().enumerate() {
        for other in RootRecord::ALL.iter().skip(index + 1) {
            assert_ne!(record.name(), other.name(), "{record:?} {other:?}");
        }
        for family in RootFamily::ALL {
            assert!(
                !record.name().starts_with(family.temp_prefix()),
                "{record:?} {family:?}"
            );
        }
    }
}

#[test]
fn no_family_prefix_starts_another() {
    for (index, family) in RootFamily::ALL.iter().enumerate() {
        for other in RootFamily::ALL.iter().skip(index + 1) {
            assert!(!family.temp_prefix().starts_with(other.temp_prefix()));
            assert!(!other.temp_prefix().starts_with(family.temp_prefix()));
        }
    }
}

#[test]
fn replace_renames_a_temporary_of_the_records_own_family() {
    for &record in RootRecord::ALL {
        let replace = RootReplace::new(record, COUNTING, 7);
        assert_eq!(replace.record(), record);
        assert_eq!(
            replace.temp(),
            RootTemp::new(record.family(), COUNTING, 7),
            "{record:?}"
        );
    }
}

#[test]
fn page_lists_the_family_of_its_start() {
    for &family in RootFamily::ALL {
        let temp = RootTemp::new(family, COUNTING, 7);
        assert_eq!(RootPage::First(family).family(), family);
        assert_eq!(RootPage::After(temp).family(), family);
    }
}

#[test]
fn reserved_names_are_the_records_and_every_temporary_prefix() {
    for reserved in [
        "cfggen-a",
        "cfggen-b",
        "cfggen-e",
        "cfggen-e2",
        "cfggen-t-",
        "cfggen-t-x",
        "cfggen-t-000102030405060708090a0b0c0d0e0f-0000000000000001",
    ] {
        assert!(is_reserved(reserved), "{reserved}");
    }
    for free in ["cfggen", "cfggen-c", "cfggen-e3", "cfggen-t", "clean", "a"] {
        assert!(!is_reserved(free), "{free}");
    }
}

#[test]
fn store_dir_refuses_a_reserved_name_at_the_root_only() {
    let temp = RootTemp::new(RootFamily::Generation, COUNTING, 1).name();
    let mut reserved: Vec<String> = RootRecord::ALL
        .iter()
        .map(|record| String::from(record.name()))
        .collect();
    reserved.push(temp);
    reserved.push(String::from("cfggen-t-stray"));
    for name in &reserved {
        assert_eq!(StoreDir::parse(name), None, "{name}");
        assert_eq!(StoreDir::parse(&[name, "x"].join("/")), None, "{name}");
        // Below the root the name is no root entry.
        assert!(StoreDir::parse(&["clean", name].join("/")).is_some());
    }
}
