// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests for the bounds of an extension list and for finding the
//! extensions a receiver does not know.

use alloc::vec;
use alloc::vec::Vec;

use super::{ExtensionError, Extensions, IgnoredExtensions, MAX_EXTENSION_BYTES, MAX_EXTENSIONS};

/// A list of non-critical extensions with these tags and a short payload.
#[track_caller]
fn plain(tags: impl IntoIterator<Item = u32>) -> Extensions {
    let mut list = Extensions::new();
    for tag in tags {
        list.push(tag, false, &[1, 2, 3]).unwrap();
    }
    list
}

#[test]
fn list_keeps_each_extensions_tag_flag_and_bytes() {
    let mut list = plain([3]);
    list.push(9, true, &[4, 5]).unwrap();
    let held: Vec<_> = list
        .iter()
        .map(|extension| (extension.tag(), extension.critical(), extension.as_bytes()))
        .collect();
    assert_eq!(held, vec![(3, false, &[1, 2, 3][..]), (9, true, &[4, 5])]);
}

#[test]
fn extension_caps_are_16_extensions_and_4096_bytes() {
    assert_eq!(MAX_EXTENSIONS, 16);
    assert_eq!(MAX_EXTENSION_BYTES, 4096);
}

#[test]
fn list_refuses_one_extension_over_the_byte_cap() {
    let mut list = Extensions::new();
    assert_eq!(
        list.push(1, false, &[0; 4097]),
        Err(ExtensionError::TooLarge)
    );
    assert_eq!(list, Extensions::new());
}

#[test]
fn list_accepts_one_extension_at_the_byte_cap() {
    let mut list = Extensions::new();
    assert_eq!(list.push(1, false, &[0; 4096]), Ok(()));
}

#[test]
fn list_refuses_more_than_its_count_cap() {
    let mut list = plain(0..16);
    let before = list.clone();
    assert_eq!(list.push(1_000, false, &[]), Err(ExtensionError::TooMany));
    assert_eq!(list, before);
}

#[test]
fn list_refuses_more_than_its_byte_cap_in_total() {
    let mut list = Extensions::new();
    list.push(1, false, &[0; 2048]).unwrap();
    list.push(2, false, &[0; 2048]).unwrap();
    let before = list.clone();
    assert_eq!(list.push(3, false, &[0]), Err(ExtensionError::TooLarge));
    assert_eq!(list, before);
}

#[test]
fn list_refuses_a_second_extension_with_the_same_tag() {
    let mut list = plain([4]);
    let before = list.clone();
    assert_eq!(list.push(4, true, &[0]), Err(ExtensionError::Duplicate));
    assert_eq!(list, before);
}

#[test]
fn list_reports_the_count_then_the_bytes_then_the_tag() {
    let mut full = plain(0..16);
    assert_eq!(
        full.push(0, false, &[0; 4097]),
        Err(ExtensionError::TooMany)
    );
    let mut list = plain([0]);
    assert_eq!(
        list.push(0, false, &[0; 4097]),
        Err(ExtensionError::TooLarge)
    );
}

#[test]
fn first_unknown_critical_finds_the_first_one_not_known() {
    let mut list = plain([1]);
    for tag in [2, 5, 3, 4] {
        list.push(tag, true, &[]).unwrap();
    }
    assert_eq!(list.first_unknown_critical(&[1, 2]), Some(5));
}

#[test]
fn first_unknown_critical_passes_known_critical_and_unknown_plain_ones() {
    let mut list = plain([1]);
    list.push(2, true, &[]).unwrap();
    assert_eq!(list.first_unknown_critical(&[2]), None);
    assert_eq!(Extensions::new().first_unknown_critical(&[]), None);
}

#[test]
fn ignored_tags_names_unknown_plain_extensions_and_no_critical_one() {
    let mut list = plain([5, 6, 7]);
    list.push(8, true, &[]).unwrap();
    assert_eq!(list.ignored_tags(&[6]).collect::<Vec<_>>(), vec![5, 7]);
    list.push(9, false, &[]).unwrap();
    assert_eq!(list.ignored_tags(&[5, 6]).collect::<Vec<_>>(), vec![7, 9]);
}

#[test]
fn ignored_extensions_keep_the_tags_a_list_gives() {
    // The request's own order, not a sorted one.
    let list = plain([7, 6, 5, 9]);
    let ignored = IgnoredExtensions::new(list.ignored_tags(&[6])).unwrap();
    assert_eq!(ignored.tags(), [7, 5, 9]);
}

#[test]
fn ignored_extensions_hold_at_most_the_count_cap() {
    let full: Vec<u32> = (0..16).collect();
    let ignored = IgnoredExtensions::new(full.iter().copied()).unwrap();
    assert_eq!(ignored.tags(), full);
    assert_eq!(IgnoredExtensions::new(0..17), Err(ExtensionError::TooMany));
    // The seventeenth is one too many, even if it is also a repeat.
    assert_eq!(
        IgnoredExtensions::new((0..16).chain([0])),
        Err(ExtensionError::TooMany)
    );
}

#[test]
fn ignored_extensions_refuse_a_repeated_tag() {
    assert_eq!(
        IgnoredExtensions::new([4, 9, 4]),
        Err(ExtensionError::Duplicate)
    );
}
