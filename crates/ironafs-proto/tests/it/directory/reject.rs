// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Directory refusals in check order, with exact error positions.

use super::invariants::{
    COUNT_OFFSET, NAME_MAX, PAGE_SIZE, PAGES_MAX, TAG, TAG_OFFSET, check_directory,
};
use ironafs_proto::directory::{DecodeTrace, DirError, DirErrorKind, DirLocation, Directory};

use super::builder::{OWN, entry, head, name_at, next, pages, put, word};

#[track_caller]
fn rejects(bytes: &[u8], root: bool, kind: DirErrorKind, location: Option<DirLocation>) {
    assert_eq!(
        Directory::decode(bytes, OWN, root),
        Err(DirError { kind, location })
    );
    check_directory(bytes, OWN, root);
}

#[track_caller]
fn rejects_before_allocating(bytes: &[u8], kind: DirErrorKind, location: Option<DirLocation>) {
    let mut trace = DecodeTrace::default();
    assert_eq!(
        Directory::decode_traced(bytes, OWN, false, &mut trace),
        Err(DirError { kind, location })
    );
    assert_eq!(trace.requested_bytes, 0);
}

#[test]
fn decode_rejects_bad_length_before_allocating() {
    for size in [0, PAGE_SIZE - 1, PAGE_SIZE + 1, (PAGES_MAX + 1) * PAGE_SIZE] {
        rejects_before_allocating(&vec![0; size], DirErrorKind::BadLength, None);
    }
}

#[test]
fn decode_rejects_legacy_and_page_count_mismatch() {
    let mut bytes = pages(1);
    word(&mut bytes, COUNT_OFFSET, 0);
    rejects(
        &bytes,
        false,
        DirErrorKind::LegacyFormat,
        Some(DirLocation::Page(0)),
    );
    for (present, count) in [
        (1, 2),
        (2, 1),
        (1, PAGES_MAX + 1),
        (1, usize::from(u16::MAX)),
    ] {
        let mut bytes = pages(present);
        word(&mut bytes, COUNT_OFFSET, count);
        rejects(
            &bytes,
            false,
            DirErrorKind::PageCountMismatch,
            Some(DirLocation::Page(0)),
        );
    }
}

#[test]
fn decode_rejects_tags_in_header_order_before_allocating() {
    let mut bytes = pages(2);
    word(&mut bytes, COUNT_OFFSET, 0);
    word(&mut bytes, TAG_OFFSET, usize::from(TAG) + 1);
    word(&mut bytes, PAGE_SIZE + TAG_OFFSET, usize::from(TAG) + 1);
    word(&mut bytes, head(0), 65535);
    rejects(
        &bytes,
        false,
        DirErrorKind::BadTag,
        Some(DirLocation::Page(0)),
    );
    word(&mut bytes, TAG_OFFSET, usize::from(TAG));
    rejects(
        &bytes,
        false,
        DirErrorKind::LegacyFormat,
        Some(DirLocation::Page(0)),
    );
    word(&mut bytes, COUNT_OFFSET, 2);
    rejects_before_allocating(&bytes, DirErrorKind::BadTag, Some(DirLocation::Page(1)));
}

#[test]
fn decode_rejects_bad_tag_on_page_two() {
    let mut bytes = pages(3);
    word(&mut bytes, 2 * PAGE_SIZE + TAG_OFFSET, 1235);
    rejects(
        &bytes,
        false,
        DirErrorKind::BadTag,
        Some(DirLocation::Page(2)),
    );
}

#[test]
fn decode_rejects_indexes_and_reports_the_link_position() {
    for (present, record, kind) in [
        (1, 64, DirErrorKind::IndexOutOfRange),
        (2, 64, DirErrorKind::IndexIntoHeader),
        (1, 5, DirErrorKind::IndexIntoHeader),
        (1, 12, DirErrorKind::IndexIntoHeader),
        (1, 65535, DirErrorKind::IndexOutOfRange),
    ] {
        let mut bytes = pages(present);
        word(&mut bytes, head(97), record);
        rejects(&bytes, false, kind, Some(DirLocation::Offset(head(97))));
        word(&mut bytes, head(97), 13);
        put(&mut bytes, 13, record, b"a", 2, 3);
        rejects(&bytes, false, kind, Some(DirLocation::Offset(next(13))));
    }
}

#[test]
fn decode_rejects_cycles_and_chains_that_join() {
    for (name, root, vnode, unique) in [(b"a".as_slice(), false, 2, 3), (b"..", true, 1, 1)] {
        let mut bytes = pages(1);
        entry(&mut bytes, 13, name, vnode, unique);
        word(&mut bytes, next(13), 13);
        rejects(
            &bytes,
            root,
            DirErrorKind::RecordReused,
            Some(DirLocation::Offset(next(13))),
        );
    }

    let mut bytes = pages(1);
    // Three distinct names share bucket 97.
    for (record, name) in [(13, b"a".as_slice()), (14, b"\x014"), (15, b"\x02\x07")] {
        entry(&mut bytes, record, name, 2, 3);
    }
    word(&mut bytes, next(13), 15);
    rejects(
        &bytes,
        false,
        DirErrorKind::RecordReused,
        Some(DirLocation::Offset(next(13))),
    );
    word(&mut bytes, next(13), 0);
    word(&mut bytes, head(98), 15);
    rejects(
        &bytes,
        false,
        DirErrorKind::RecordReused,
        Some(DirLocation::Offset(head(98))),
    );
}

#[test]
fn decode_rejects_missing_long_and_page_edge_terminators() {
    let mut bytes = pages(2);
    word(&mut bytes, head(1), 13);
    put(&mut bytes, 13, 0, &[b'a'; NAME_MAX + 1], 2, 3);
    rejects(
        &bytes,
        false,
        DirErrorKind::NameUnterminated,
        Some(DirLocation::Record(13)),
    );
    word(&mut bytes, head(1), 63);
    bytes[name_at(63)..PAGE_SIZE].fill(b'a');
    rejects(
        &bytes,
        false,
        DirErrorKind::NameUnterminated,
        Some(DirLocation::Record(63)),
    );

    word(&mut bytes, head(1), 62);
    put(&mut bytes, 62, 0, &[b'a'; 51], 2, 3);
    bytes[name_at(62)] = b'/';
    rejects(
        &bytes,
        false,
        DirErrorKind::NameUnterminated,
        Some(DirLocation::Record(62)),
    );
}

#[test]
fn decode_rejects_overlap_at_the_third_record_in_both_walk_orders() {
    // The zero after 52 octets is at record 15's start. A and x put
    // that start on either side of the outer name's bucket (100).
    for (inner, second) in [(b"A", 13), (b"x", 15)] {
        let mut bytes = pages(1);
        entry(&mut bytes, 13, &[b'a'; 52], 2, 3);
        entry(&mut bytes, 15, inner, 2, 4);
        rejects(
            &bytes,
            false,
            DirErrorKind::SpanOverlap,
            Some(DirLocation::Record(second)),
        );
    }
}

#[test]
fn decode_rejects_overlapping_spans_in_both_walk_orders() {
    // The twentieth name octet is followed by the zero at record 14's start.
    for (inner, second) in [(b"A", 13), (b"x", 14)] {
        let mut bytes = pages(1);
        entry(&mut bytes, 13, &[b'a'; 20], 2, 3);
        entry(&mut bytes, 14, inner, 2, 4);
        rejects(
            &bytes,
            false,
            DirErrorKind::SpanOverlap,
            Some(DirLocation::Record(second)),
        );
    }
}

#[test]
fn decode_rejects_empty_slash_and_wrong_bucket_in_order() {
    let mut bytes = pages(1);
    word(&mut bytes, head(98), 13);
    for (name, kind) in [
        (b"".as_slice(), DirErrorKind::NameEmpty),
        (b"a/b", DirErrorKind::NameHasSlash),
        (b"a", DirErrorKind::WrongBucket),
    ] {
        put(&mut bytes, 13, 65535, name, 1, 1);
        rejects(&bytes, false, kind, Some(DirLocation::Record(13)));
    }
}

#[test]
fn decode_rejects_disagreeing_hash_readings_on_either_chain() {
    for (name, unsigned, signed) in [
        (b"\xc3\xa9".as_slice(), 112, 16),
        (b"\xc3\xa9abcdefghij", 29, 99),
    ] {
        for chain in [unsigned, signed] {
            let mut bytes = pages(1);
            word(&mut bytes, head(chain), 13);
            put(&mut bytes, 13, 0, name, 2, 3);
            rejects(
                &bytes,
                false,
                DirErrorKind::WrongBucket,
                Some(DirLocation::Record(13)),
            );
        }
    }
}

#[test]
fn decode_checks_bucket_then_duplicate_then_identity() {
    let mut bytes = pages(1);
    entry(&mut bytes, 13, b"a", 2, 3);
    put(&mut bytes, 14, 0, b"a", 2, 3);
    word(&mut bytes, head(98), 14);
    rejects(
        &bytes,
        false,
        DirErrorKind::WrongBucket,
        Some(DirLocation::Record(14)),
    );

    for (name, first_vnode, second_vnode) in [(b".".as_slice(), 1, 2), (b"child", 2, 1)] {
        let mut bytes = pages(1);
        entry(&mut bytes, 14, name, second_vnode, 1);
        entry(&mut bytes, 13, name, first_vnode, 1);
        rejects(
            &bytes,
            true,
            DirErrorKind::DuplicateName,
            Some(DirLocation::Record(14)),
        );
    }
}

#[test]
fn decode_rejects_duplicate_names_and_dots() {
    for (name, root, vnode, unique) in [
        (b"x".as_slice(), false, 2, 3),
        (b".", false, 1, 1),
        (b"..", false, 2, 3),
        (b"..", true, 1, 1),
    ] {
        let mut bytes = pages(1);
        entry(&mut bytes, 14, name, vnode, unique);
        entry(&mut bytes, 13, name, vnode, unique);
        rejects(
            &bytes,
            root,
            DirErrorKind::DuplicateName,
            Some(DirLocation::Record(14)),
        );
    }
}

#[test]
fn decode_rejects_wrong_dot_and_self_entries() {
    for (name, root, vnode, unique, kind) in [
        (b".".as_slice(), false, 1, 2, DirErrorKind::DotWrong),
        (b".", true, 2, 1, DirErrorKind::DotWrong),
        (b"..", false, 1, 1, DirErrorKind::SelfEntry),
        (b"sub", false, 1, 1, DirErrorKind::SelfEntry),
        (b"sub", true, 1, 1, DirErrorKind::SelfEntry),
        (b"ab", true, 1, 1, DirErrorKind::SelfEntry),
        (b"..a", true, 1, 1, DirErrorKind::SelfEntry),
    ] {
        let mut bytes = pages(1);
        entry(&mut bytes, 13, name, vnode, unique);
        rejects(&bytes, root, kind, Some(DirLocation::Record(13)));
    }
}

#[test]
fn decode_rejects_whole_object_on_one_bad_entry() {
    let mut bytes = pages(1);
    entry(&mut bytes, 13, b"a", 7, 9);
    put(&mut bytes, 14, 65535, b"a/b", 7, 9);
    word(&mut bytes, head(110), 14);
    word(&mut bytes, head(111), 65535);
    rejects(
        &bytes,
        false,
        DirErrorKind::NameHasSlash,
        Some(DirLocation::Record(14)),
    );
}

#[test]
fn lookup_rejects_invalid_names_in_order_without_a_location() {
    let directory = Directory::decode(&pages(1), OWN, false).unwrap();
    for (name, kind) in [
        (b"".as_slice(), DirErrorKind::NameEmpty),
        (b"a\0b", DirErrorKind::NameHasZero),
        (b"a/\0b", DirErrorKind::NameHasZero),
        (b"a/b", DirErrorKind::NameHasSlash),
    ] {
        assert_eq!(
            directory.lookup(name),
            Err(DirError {
                kind,
                location: None
            })
        );
    }
}

#[test]
fn error_displays_the_link_position_without_the_value() {
    let mut bytes = pages(1);
    word(&mut bytes, head(0), 65535);
    let error = Directory::decode(&bytes, OWN, false).unwrap_err();
    assert_eq!(
        error.to_string(),
        "directory index out of range at offset 160"
    );
}

#[test]
fn debug_output_leaves_out_every_name() {
    let mut bytes = pages(1);
    entry(&mut bytes, 13, b"private", 7, 9);
    let directory = Directory::decode(&bytes, OWN, false).unwrap();
    assert_eq!(format!("{directory:?}"), "Directory { entries: 1, .. }");
    let listed = directory.entries().next().unwrap();
    assert_eq!(listed.name, b"private");
    assert_eq!(
        format!("{listed:?}"),
        format!("DirectoryEntry {{ id: {:?}, .. }}", listed.id)
    );
}
