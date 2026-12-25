// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests for the bounds of an extension list and for finding the
//! extensions a receiver does not know.

use alloc::string::ToString;
use alloc::vec;
use alloc::vec::Vec;

use super::{
    ExtensionError, Extensions, MAX_EXTENSION_BYTES, MAX_EXTENSION_ITEM_BYTES, MAX_EXTENSIONS,
};

/// A list of non-critical extensions with these tags and a short payload.
#[track_caller]
fn plain(tags: impl IntoIterator<Item = u32>) -> Extensions {
    let mut list = Extensions::new();
    for tag in tags {
        list.push(tag, false, &[1, 2, 3]).unwrap();
    }
    list
}

/// Four full 1,024-byte extensions reaching the 4,096-byte list cap.
#[track_caller]
fn full_bytes() -> Extensions {
    let mut list = Extensions::new();
    for tag in 1..=4 {
        list.push(tag, false, &[0; 1024]).unwrap();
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
fn extension_caps_are_16_extensions_1024_per_item_and_4096_bytes() {
    assert_eq!(MAX_EXTENSIONS, 16);
    assert_eq!(MAX_EXTENSION_ITEM_BYTES, 1024);
    assert_eq!(MAX_EXTENSION_BYTES, 4096);
}

#[test]
fn list_accepts_one_extension_at_the_item_byte_cap() {
    let mut list = Extensions::new();
    let result = list.push(1, false, &[0; 1024]);
    assert_eq!(result, Ok(()));
    assert_eq!(list.iter().count(), 1);
}

#[test]
fn list_refuses_one_extension_over_the_item_byte_cap() {
    let mut list = Extensions::new();
    let result = list.push(1, false, &[0; 1025]);
    assert_eq!(result, Err(ExtensionError::ItemTooLarge));
    assert_eq!(list, Extensions::new());

    let mut held = plain([1]);
    let before = held.clone();
    let result = held.push(2, false, &[0; 1025]);
    assert_eq!(result, Err(ExtensionError::ItemTooLarge));
    assert_eq!(held, before);
}

#[test]
fn list_accepts_16_entries_and_refuses_a_17th() {
    let mut list = plain(1..=16);
    assert_eq!(list.iter().count(), 16);
    let before = list.clone();
    let result = list.push(17, false, &[]);
    assert_eq!(result, Err(ExtensionError::TooMany));
    assert_eq!(list, before);
}

#[test]
fn list_accepts_4096_bytes_across_four_and_refuses_4097_across_five() {
    let mut list = full_bytes();
    let before = list.clone();
    let result = list.push(5, false, &[0]);
    assert_eq!(result, Err(ExtensionError::TooLarge));
    assert_eq!(list, before);

    // An empty fifth extension stays at 4,096 bytes; a sixth byte still fails.
    assert_eq!(list.push(5, false, &[]), Ok(()));
    let after_empty = list.clone();
    let result = list.push(6, false, &[0]);
    assert_eq!(result, Err(ExtensionError::TooLarge));
    assert_eq!(list, after_empty);
}

#[test]
fn list_refuses_a_zero_tag() {
    let mut empty = Extensions::new();
    let result = empty.push(0, false, &[]);
    assert_eq!(result, Err(ExtensionError::ZeroTag));
    assert_eq!(empty, Extensions::new());

    let mut list = plain([2]);
    let before = list.clone();
    let result = list.push(0, true, &[1]);
    assert_eq!(result, Err(ExtensionError::ZeroTag));
    assert_eq!(list, before);
}

#[test]
fn list_refuses_a_descending_tag() {
    let mut list = plain([2, 5]);
    let before = list.clone();
    let result = list.push(4, false, &[1]);
    assert_eq!(result, Err(ExtensionError::DescendingTag));
    assert_eq!(list, before);

    let result = list.push(1, true, &[]);
    assert_eq!(result, Err(ExtensionError::DescendingTag));
    assert_eq!(list, before);
}

#[test]
fn list_refuses_a_second_extension_with_the_same_tag() {
    let mut list = plain([4]);
    let before = list.clone();
    let result = list.push(4, true, &[0]);
    assert_eq!(result, Err(ExtensionError::Duplicate));
    assert_eq!(list, before);

    // Repeating an earlier tag reports Duplicate ahead of DescendingTag.
    let mut ordered = plain([2, 5]);
    let before = ordered.clone();
    let result = ordered.push(2, false, &[0]);
    assert_eq!(result, Err(ExtensionError::Duplicate));
    assert_eq!(ordered, before);
}

#[test]
fn list_reports_errors_in_precedence_order() {
    let mut full = plain(1..=16);
    let before = full.clone();
    let result = full.push(0, false, &[0; 1025]);
    assert_eq!(result, Err(ExtensionError::TooMany));
    assert_eq!(full, before);

    let mut capped = full_bytes();
    let before = capped.clone();
    let result = capped.push(0, false, &[0; 1025]);
    assert_eq!(result, Err(ExtensionError::ItemTooLarge));
    assert_eq!(capped, before);

    let result = capped.push(0, false, &[0]);
    assert_eq!(result, Err(ExtensionError::TooLarge));
    assert_eq!(capped, before);

    let result = capped.push(2, false, &[0]);
    assert_eq!(result, Err(ExtensionError::TooLarge));
    assert_eq!(capped, before);

    let mut ordered = plain([2, 5]);
    let before = ordered.clone();
    let result = ordered.push(0, false, &[]);
    assert_eq!(result, Err(ExtensionError::ZeroTag));
    assert_eq!(ordered, before);

    let result = ordered.push(2, false, &[]);
    assert_eq!(result, Err(ExtensionError::Duplicate));
    assert_eq!(ordered, before);

    let result = ordered.push(3, false, &[]);
    assert_eq!(result, Err(ExtensionError::DescendingTag));
    assert_eq!(ordered, before);
}

#[test]
fn extension_error_messages_are_lowercase_distinct_and_without_period() {
    let all = [
        ExtensionError::TooMany,
        ExtensionError::ItemTooLarge,
        ExtensionError::TooLarge,
        ExtensionError::ZeroTag,
        ExtensionError::Duplicate,
        ExtensionError::DescendingTag,
    ];
    for (index, error) in all.iter().enumerate() {
        let message = error.to_string();
        assert!(!message.is_empty(), "{error:?}");
        assert_eq!(message, message.to_lowercase(), "{error:?}");
        assert!(!message.ends_with('.'), "{error:?}");
        for other in all.iter().skip(index + 1) {
            assert_ne!(message, other.to_string(), "{error:?} {other:?}");
        }
    }
}

#[test]
fn first_unknown_critical_finds_the_first_one_not_known() {
    let mut list = plain([1]);
    for tag in [2, 3, 5, 6] {
        list.push(tag, true, &[]).unwrap();
    }
    assert_eq!(list.first_unknown_critical(&[1, 2]), Some(3));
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
}
