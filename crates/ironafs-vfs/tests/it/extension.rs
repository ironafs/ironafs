// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The bounds and tag rules of an extension list against an independent
//! statement of them, over random lists around every cap and tag rule.

use ironafs_test_support::{Property, Source};
use ironafs_vfs::{ExtensionError, Extensions};

/// What a push must answer, stated without the crate's code or constants:
/// at most 16 extensions, 1,024 payload bytes per extension, 4,096 payload
/// bytes in all, and nonzero strictly increasing tags, in precedence order.
fn expected_push(held: &[(u32, usize)], tag: u32, length: usize) -> Result<(), ExtensionError> {
    if held.len() >= 16 {
        return Err(ExtensionError::TooMany);
    }
    if length > 1_024 {
        return Err(ExtensionError::ItemTooLarge);
    }
    let bytes: usize = held.iter().map(|&(_, size)| size).sum();
    if bytes.checked_add(length).is_none_or(|total| total > 4_096) {
        return Err(ExtensionError::TooLarge);
    }
    if tag == 0 {
        return Err(ExtensionError::ZeroTag);
    }
    if held.iter().any(|&(earlier, _)| earlier == tag) {
        return Err(ExtensionError::Duplicate);
    }
    if held.last().is_some_and(|&(last, _)| tag < last) {
        return Err(ExtensionError::DescendingTag);
    }
    Ok(())
}

/// Tags and payload lengths: small payloads reach the count cap, larger
/// ones reach the per-item and list byte caps, and zero, duplicate and
/// descending tags test tag validation and error precedence.
fn pushes(source: &mut Source) -> Vec<(u32, usize)> {
    let longest = *source.pick(&[8, 600, 1_024, 1_025, 4_097]);
    let mut last_tag: u32 = 0;
    let mut seen: Vec<u32> = Vec::new();
    source.vec_of(0..=24, |source| {
        let tag = match source.weighted(&[6, 1, 1, 1]) {
            0 => {
                let step = u32::try_from(source.u64_in(1..=4)).unwrap();
                last_tag = last_tag.saturating_add(step);
                seen.push(last_tag);
                last_tag
            }
            1 => 0,
            2 if !seen.is_empty() => *source.pick(&seen),
            2 => u32::try_from(source.u64_in(0..=63)).unwrap(),
            _ if last_tag > 1 => {
                let upper = u64::from(last_tag - 1);
                u32::try_from(source.u64_in(1..=upper)).unwrap()
            }
            _ => 0,
        };
        let length = if source.bool() {
            *source.pick(&[0, 1, 1_024, 1_025])
        } else {
            source.usize_in(0..=longest)
        };
        (tag, length)
    })
}

#[test]
fn list_holds_exactly_the_extensions_within_its_bounds() {
    Property::new("an extension list keeps its bounds").check(pushes, |pushes| {
        let mut list = Extensions::new();
        let mut held: Vec<(u32, usize)> = Vec::new();
        for &(tag, length) in pushes {
            let result = list.push(tag, false, &vec![0; length]);
            let expected = expected_push(&held, tag, length);
            assert_eq!(result, expected, "{held:?} + ({tag}, {length})");
            if result.is_ok() {
                held.push((tag, length));
            }
            // A refused extension leaves the list as it was.
            let kept: Vec<_> = list
                .iter()
                .map(|extension| (extension.tag(), extension.as_bytes().len()))
                .collect();
            assert_eq!(kept, held);
        }
    });
}
