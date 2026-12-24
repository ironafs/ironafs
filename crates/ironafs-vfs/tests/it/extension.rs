// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The bounds of an extension list against an independent statement of
//! them, over random lists around both caps.

use ironafs_test_support::{Property, Source};
use ironafs_vfs::{Extension, Extensions};

/// What a list may hold, stated without the crate's code or its constants:
/// 16 extensions, 4,096 payload bytes in all, each tag once.
fn is_within_bounds(held: &[(u32, usize)]) -> bool {
    let bytes: usize = held.iter().map(|(_, length)| length).sum();
    let repeated = held
        .iter()
        .enumerate()
        .any(|(at, (tag, _))| held[..at].iter().any(|(earlier, _)| earlier == tag));
    held.len() <= 16 && bytes <= 4_096 && !repeated
}

/// Tags and payload lengths: small payloads reach the count cap, and large
/// ones the byte cap.
fn pushes(source: &mut Source) -> Vec<(u32, usize)> {
    let longest = *source.pick(&[8, 600, 4_097]);
    (0..source.usize_in(0..=24))
        .map(|_| {
            let tag = u32::try_from(source.u64_in(0..=63)).unwrap();
            (tag, source.usize_in(0..=longest))
        })
        .collect()
}

#[test]
fn list_holds_exactly_the_extensions_within_its_bounds() {
    Property::new("an extension list keeps its bounds").check(pushes, |pushes| {
        let mut list = Extensions::new();
        let mut held: Vec<(u32, usize)> = Vec::new();
        for &(tag, length) in pushes {
            let mut wanted = held.clone();
            wanted.push((tag, length));
            let accepted = Extension::new(tag, false, &vec![0; length])
                .and_then(|extension| list.push(extension))
                .is_ok();
            assert_eq!(accepted, is_within_bounds(&wanted), "{wanted:?}");
            if accepted {
                held = wanted;
            }
            // A refused extension leaves the list as it was.
            let kept: Vec<_> = list
                .iter()
                .map(|extension| (extension.tag(), extension.bytes().len()))
                .collect();
            assert_eq!(kept, held);
        }
    });
}
