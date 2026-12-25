// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The bounds of an extension list against an independent statement of
//! them, over random lists around both caps.

use ironafs_test_support::{Property, Source};
use ironafs_vfs::Extensions;

/// What a list may hold, stated without the crate's code or its constants:
/// 16 extensions, 1,024 payload bytes each and 4,096 in all, and tags that
/// ascend from 1.
fn is_within_bounds(held: &[(u32, usize)]) -> bool {
    let bytes: usize = held.iter().map(|(_, length)| length).sum();
    let ascending = held.windows(2).all(|pair| pair[0].0 < pair[1].0);
    held.len() <= 16
        && held.iter().all(|&(tag, length)| tag > 0 && length <= 1_024)
        && bytes <= 4_096
        && ascending
}

/// Tags and payload lengths: small payloads reach the count cap, and large
/// ones the byte caps. Most tags ascend; the others may be zero, repeated or
/// below the last.
fn pushes(source: &mut Source) -> Vec<(u32, usize)> {
    let longest = *source.pick(&[8, 600, 2_048]);
    let mut next = 0;
    source.vec_of(0..=24, |source| {
        next += 1;
        let tag = if source.weighted(&[7, 1]) == 0 {
            next
        } else {
            u32::try_from(source.u64_in(0..=24)).unwrap()
        };
        (tag, source.usize_in(0..=longest))
    })
}

#[test]
fn list_holds_exactly_the_extensions_within_its_bounds() {
    Property::new("an extension list keeps its bounds").check(pushes, |pushes| {
        let mut list = Extensions::new();
        let mut held: Vec<(u32, usize)> = Vec::new();
        for &(tag, length) in pushes {
            let mut wanted = held.clone();
            wanted.push((tag, length));
            let accepted = list.push(tag, false, &vec![0; length]).is_ok();
            assert_eq!(accepted, is_within_bounds(&wanted), "{wanted:?}");
            if accepted {
                held = wanted;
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
