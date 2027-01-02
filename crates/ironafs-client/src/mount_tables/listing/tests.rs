// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Listing order, byte budget, cookie bounds and delivery.

use ironafs_proto::{DataVersion, FileId, Uniquifier, Vnode, VolumeId, directory::DirectoryEntry};
use ironafs_vfs::{Cookie, ListingBudget, VfsError};

use super::{Marks, Snapshot, Source, build_page, encode_cookie};

fn entry(name: &[u8], vnode: u32) -> DirectoryEntry<'_> {
    DirectoryEntry {
        name,
        id: FileId {
            volume: VolumeId(4),
            vnode: Vnode(vnode),
            uniquifier: Uniquifier(vnode + 7),
        },
    }
}

#[test]
fn page_is_built_right_including_non_consecutive_directory_records() {
    // An iterator over decoded entries is in physical record order and has
    // already skipped free and continuation records.
    let content = [
        entry(b"first", 71),
        entry(b".", 1),
        entry(b"tiny", 92),
        entry(b"..", 1),
        entry(b"third", 107),
    ];
    let mut marks = Marks::new();
    let mut snapshot = None;
    let budget = ListingBudget::new(60).unwrap();
    let ((page, ids), update) = marks
        .prepare(
            snapshot,
            Cookie::START,
            DataVersion(4),
            5,
            content.into_iter().map(Ok),
            budget,
        )
        .unwrap();
    assert_eq!(
        page.entries()
            .iter()
            .map(|e| (e.name.as_bytes(), e.display, e.kind, e.next))
            .collect::<Vec<_>>(),
        [
            (b"first".as_slice(), 71, None, Cookie(65_537)),
            (b"tiny".as_slice(), 92, None, Cookie(65_538)),
        ]
    );
    assert_eq!(ids, [content[0].id, content[2].id]);
    assert!(!page.ended());
    update.apply(&mut snapshot, 2);
    assert_eq!(
        snapshot.unwrap().source,
        Source::Fresh {
            version: DataVersion(4),
            count: 5
        }
    );

    let bad = [
        entry(b"first", 71),
        entry(b"does not fit", 81),
        entry(b"not/a/component", 90),
    ];
    let previous = snapshot;
    assert_eq!(
        marks
            .prepare(
                snapshot,
                Cookie::START,
                DataVersion(4),
                bad.len(),
                bad.into_iter().map(Ok),
                ListingBudget::new(32).unwrap(),
            )
            .err(),
        Some(VfsError::Protocol)
    );
    assert_eq!(snapshot, previous);
    assert_eq!(marks.last_mark, 2);
}

#[test]
fn listing_budget_counts_rounded_names_and_reports_an_empty_non_end() {
    let long = [b'a'; 255];
    let decoded = [entry(&long, 2)];
    for (bytes, expected) in [(279, 0), (280, 1)] {
        let (page, _) = build_page(
            decoded.into_iter().map(Ok),
            decoded.len(),
            0,
            1,
            ListingBudget::new(bytes).unwrap(),
        )
        .unwrap();
        assert_eq!(page.entries().len(), expected);
        assert_eq!(page.ended(), bytes == 280);
    }
    let too_long = [b'a'; 256];
    assert_eq!(
        build_page(
            [Ok(entry(&too_long, 3))].into_iter(),
            1,
            0,
            1,
            ListingBudget::new(280).unwrap()
        )
        .err(),
        Some(VfsError::Protocol)
    );
}

#[test]
fn page_stops_at_the_first_entry_that_exceeds_the_budget() {
    let decoded = [entry(b"a", 2), entry(b"large", 3), entry(b"c", 4)];
    // Two one-byte names fit, but the five-byte name costs 32 bytes.
    let budget = ListingBudget::new(56).unwrap();
    let (page, _) = build_page(decoded.into_iter().map(Ok), decoded.len(), 0, 1, budget).unwrap();
    assert_eq!(
        page.entries()
            .iter()
            .map(|item| (item.name.as_bytes(), item.next))
            .collect::<Vec<_>>(),
        [(b"a".as_slice(), Cookie(65_537))],
    );
    assert!(!page.ended());
}

#[test]
fn failed_entry_or_count_burns_a_start_mark_without_offering_a_page() {
    let first = Ok(entry(b"first", 7));
    let second = Ok(entry(b"second", 8));
    let mut marks = Marks::new();
    let budget = ListingBudget::new(32).unwrap();
    for (input, count) in [
        ([first, Err(VfsError::Protocol)], 2),
        ([first, second], 3),
        ([first, second], 1),
    ] {
        assert_eq!(
            marks
                .prepare(
                    None,
                    Cookie::START,
                    DataVersion(1),
                    count,
                    input.into_iter(),
                    budget
                )
                .err(),
            Some(VfsError::Protocol)
        );
    }
    let ((listing, _), _) = marks
        .prepare(
            None,
            Cookie::START,
            DataVersion(1),
            1,
            [first].into_iter(),
            budget,
        )
        .unwrap();
    assert_eq!(listing.entries()[0].next, Cookie(262_145));
}

#[test]
fn cookie_round_trip_at_the_maximum_mark_and_position() {
    let mark = (1 << 47) - 1;
    let cookie = encode_cookie(mark, 1_600).unwrap();
    assert_eq!(cookie, Cookie(0x7fff_ffff_ffff_0640));
    let snapshot = Some(Snapshot {
        mark,
        source: Source::Fresh {
            version: DataVersion(0),
            count: 1_600,
        },
        furthest: 1_600,
    });
    assert_eq!(Snapshot::position(snapshot, cookie), Ok(1_600));
    for (mark, position) in [(0, 1), (1 << 47, 1), (1, 0), (1, 1_601)] {
        assert_eq!(encode_cookie(mark, position), Err(VfsError::Protocol));
    }
}
