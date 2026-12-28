// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests for the caps on listing budgets and pages, and for an entry's
//! name and what it counts.

use alloc::vec::Vec;

use super::{Cookie, DirectoryEntry, EntryName, Listing, ListingBudget, MAX_LISTING_BYTES};
use crate::{Name, NodeKind, VfsError};

#[test]
fn listing_budget_keeps_its_bytes_up_to_the_cap() {
    assert_eq!(MAX_LISTING_BYTES, 1_048_576);
    for bytes in [0, 1, 4096, 1_048_576] {
        assert_eq!(
            ListingBudget::new(bytes).map(|budget| u64::from(budget.bytes())),
            Ok(bytes)
        );
    }
}

#[test]
fn listing_budget_refuses_more_than_the_cap() {
    // The last two would pass if only their low 32 bits were read.
    for bytes in [1_048_577, u64::from(u32::MAX), 1 << 32, (1 << 32) | 4096] {
        assert_eq!(
            ListingBudget::new(bytes),
            Err(VfsError::OutOfRange),
            "{bytes}"
        );
    }
}

#[test]
fn listing_starts_at_cookie_zero() {
    assert_eq!(Cookie::START, Cookie(0));
}

fn entries_at_cap() -> Vec<DirectoryEntry> {
    // Each entry counts 24 bytes plus 229 rounded up to 232, or 256 bytes.
    let name = EntryName::Name(Name::new(&[b'a'; 229]).unwrap());
    (1..=4096)
        .map(|number| DirectoryEntry {
            name: name.clone(),
            display: number,
            kind: None,
            next: Cookie(number),
        })
        .collect()
}

#[test]
fn listing_keeps_the_whole_page_at_the_cap() {
    let entries = entries_at_cap();
    for ended in [false, true] {
        let page = Listing::new(entries.clone(), ended).unwrap();
        assert_eq!(page.entries(), entries);
        assert_eq!(page.ended(), ended);
    }
}

#[test]
fn listing_refuses_a_page_over_the_cap() {
    let mut entries = entries_at_cap();
    // One more four-byte unit puts the page over the cap only with padding.
    entries[0].name = EntryName::Name(Name::new(&[b'a'; 233]).unwrap());
    assert_eq!(Listing::new(entries, false).err(), Some(VfsError::Protocol));
}

#[test]
fn entry_name_shows_dot_dot_dot_or_the_names_own_bytes() {
    assert_eq!(EntryName::Dot.as_bytes(), b".");
    assert_eq!(EntryName::DotDot.as_bytes(), b"..");
    let name = Name::new(b"...").unwrap();
    assert_eq!(EntryName::Name(name).as_bytes(), b"...");
}

#[test]
fn entry_counts_24_bytes_and_its_name_padded_to_four() {
    let named = |length| EntryName::Name(Name::new(&[b'a'; 255][..length]).unwrap());
    for (name, counted) in [
        (EntryName::Dot, 28),
        (EntryName::DotDot, 28),
        (named(1), 28),
        (named(4), 28),
        (named(5), 32),
        (named(255), 280),
    ] {
        for kind in [None, Some(NodeKind::File)] {
            let entry = DirectoryEntry {
                name: name.clone(),
                display: 7,
                kind,
                next: Cookie(1),
            };
            assert_eq!(entry.counted_bytes(), counted, "{entry:?}");
        }
    }
}
