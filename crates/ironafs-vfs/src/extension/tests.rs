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

/// Four extensions of 1,024 bytes, tags 1 to 4: the list's byte cap.
#[track_caller]
fn full() -> Extensions {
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
fn extension_caps_are_16_extensions_of_1024_bytes_and_4096_in_all() {
    assert_eq!(MAX_EXTENSIONS, 16);
    assert_eq!(MAX_EXTENSION_ITEM_BYTES, 1024);
    assert_eq!(MAX_EXTENSION_BYTES, 4096);
}

#[test]
fn list_refuses_one_extension_over_its_byte_cap() {
    let mut list = Extensions::new();
    assert_eq!(
        list.push(1, false, &[0; 1025]),
        Err(ExtensionError::ItemTooLarge)
    );
    assert_eq!(list, Extensions::new());
}

#[test]
fn list_accepts_one_extension_at_its_byte_cap() {
    let mut list = Extensions::new();
    assert_eq!(list.push(1, false, &[0; 1024]), Ok(()));
}

#[test]
fn list_refuses_more_than_its_count_cap() {
    let mut list = plain(1..=16);
    let before = list.clone();
    assert_eq!(list.push(1_000, false, &[]), Err(ExtensionError::TooMany));
    assert_eq!(list, before);
}

#[test]
fn list_refuses_more_than_its_byte_cap_in_total() {
    let mut list = full();
    let before = list.clone();
    assert_eq!(list.push(5, false, &[0]), Err(ExtensionError::TooLarge));
    assert_eq!(list, before);
    assert_eq!(list.push(5, false, &[]), Ok(()));
}

#[test]
fn list_refuses_tag_zero() {
    let mut list = Extensions::new();
    assert_eq!(list.push(0, true, &[]), Err(ExtensionError::ZeroTag));
    assert_eq!(list, Extensions::new());
}

#[test]
fn list_refuses_a_tag_below_the_last() {
    let mut list = plain([2, 5]);
    let before = list.clone();
    assert_eq!(list.push(4, false, &[]), Err(ExtensionError::DescendingTag));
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
fn list_reports_the_count_then_the_sizes_then_the_tag() {
    let mut list = plain(1..=16);
    assert_eq!(
        list.push(0, false, &[0; 1025]),
        Err(ExtensionError::TooMany)
    );
    assert_eq!(list.push(2, false, &[]), Err(ExtensionError::TooMany));
    let mut list = full();
    assert_eq!(
        list.push(0, false, &[0; 1025]),
        Err(ExtensionError::ItemTooLarge)
    );
    assert_eq!(
        list.push(2, false, &[0; 1025]),
        Err(ExtensionError::ItemTooLarge)
    );
    assert_eq!(list.push(0, false, &[0]), Err(ExtensionError::TooLarge));
    assert_eq!(list.push(2, false, &[0]), Err(ExtensionError::TooLarge));
    assert_eq!(list.push(0, false, &[]), Err(ExtensionError::ZeroTag));
    // Tag 2 is both held and below the last.
    assert_eq!(list.push(2, false, &[]), Err(ExtensionError::Duplicate));
}

#[test]
fn first_unknown_critical_finds_the_first_one_not_known() {
    let mut list = plain([1]);
    for tag in [2, 3, 4, 5] {
        list.push(tag, true, &[]).unwrap();
    }
    assert_eq!(list.first_unknown_critical(&[1, 2]), Some(3));
    assert_eq!(list.first_unknown_critical(&[2, 1]), Some(3));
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
    assert_eq!(list.ignored_tags(&[7, 6]).collect::<Vec<_>>(), vec![5]);

    let mut list = Extensions::new();
    list.push(4, true, &[]).unwrap();
    for tag in [5, 6, 7] {
        list.push(tag, false, &[]).unwrap();
    }
    assert_eq!(list.ignored_tags(&[6]).collect::<Vec<_>>(), vec![5, 7]);
    assert_eq!(list.ignored_tags(&[4, 6]).collect::<Vec<_>>(), vec![5, 7]);
}

#[test]
fn extension_error_messages_are_lowercase_distinct_and_name_each_refusal() {
    let all = [
        ExtensionError::TooMany,
        ExtensionError::ItemTooLarge,
        ExtensionError::TooLarge,
        ExtensionError::ZeroTag,
        ExtensionError::Duplicate,
        ExtensionError::DescendingTag,
    ];
    for (index, error) in all.iter().copied().enumerate() {
        let expected = match error {
            ExtensionError::TooMany => "too many extensions",
            ExtensionError::ItemTooLarge => "an extension's payload is too large",
            ExtensionError::TooLarge => "the extensions' payload is too large",
            ExtensionError::ZeroTag => "an extension's tag is zero",
            ExtensionError::Duplicate => "an extension's tag appears twice",
            ExtensionError::DescendingTag => "an extension's tag is out of order",
        };
        let message = error.to_string();
        assert_eq!(message, expected, "{error:?}");
        assert!(!message.is_empty(), "{error:?}");
        assert_eq!(message, message.to_lowercase(), "{error:?}");
        assert!(!message.ends_with('.'), "{error:?}");
        for other in all.iter().copied().skip(index + 1) {
            assert_ne!(message, other.to_string(), "{error:?} {other:?}");
        }
    }
}
