// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Directory invariants shared by fuzzing and stable tests.

use std::collections::{BTreeMap, BTreeSet};

use ironafs_proto::directory::{
    BUDGET, DecodeTrace, DirError, DirErrorKind, DirLocation, Directory,
};
use ironafs_proto::{FileId, Uniquifier, Vnode, VolumeId};

// Wire values from directory-format.md, sections 5.1 and 5.2.
pub(super) const PAGE_SIZE: usize = 2048;
pub(super) const RECORD_SIZE: usize = 32;
pub(super) const RECORDS_PER_PAGE: usize = PAGE_SIZE / RECORD_SIZE;
pub(super) const HEADER_RECORDS: usize = 12;
const BUCKETS: usize = 128;
pub(super) const HEADS_OFFSET: usize = 160;
pub(super) const COUNT_OFFSET: usize = 0;
pub(super) const TAG_OFFSET: usize = 2;
pub(super) const TAG: u16 = 1234;
pub(super) const NEXT_OFFSET: usize = 2;
pub(super) const VNODE_OFFSET: usize = 4;
pub(super) const UNIQUE_OFFSET: usize = 8;
pub(super) const NAME_OFFSET: usize = 12;
pub(super) const PAGES_MAX: usize = 25;
pub(super) const OBJECT_MAX: usize = PAGES_MAX * PAGE_SIZE;
pub(super) const RECORDS_MAX: usize = PAGES_MAX * RECORDS_PER_PAGE;
pub(super) const NAME_MAX: usize = 255;

type Listed<'a> = (&'a [u8], FileId);

pub(super) const fn fid(volume: u32, vnode: u32, unique: u32) -> FileId {
    FileId {
        volume: VolumeId(volume),
        vnode: Vnode(vnode),
        uniquifier: Uniquifier(unique),
    }
}

pub(crate) fn check_input(input: &[u8]) {
    let (prefix, bytes) = input.split_first_chunk::<12>().unwrap_or((&[0; 12], input));
    let mut id = prefix
        .as_chunks::<4>()
        .0
        .iter()
        .copied()
        .map(u32::from_be_bytes);
    let own = fid(
        id.next().unwrap_or_default(),
        id.next().unwrap_or_default(),
        id.next().unwrap_or_default(),
    );
    for root in [false, true] {
        check_directory(bytes, own, root);
    }
}

pub(crate) fn check_directory(bytes: &[u8], own: FileId, root: bool) {
    let mut trace = DecodeTrace::default();
    let result = Directory::decode_traced(bytes, own, root, &mut trace);
    assert!(trace.requested_bytes <= BUDGET);
    assert!(trace.record_steps <= RECORDS_MAX);
    assert!(trace.name_octets <= bytes.len());
    assert_eq!(Directory::decode(bytes, own, root), result);
    let expected = reference_directory(bytes, own, root);
    assert_eq!(
        result
            .as_ref()
            .map(|directory| directory
                .entries()
                .map(|entry| (entry.name, entry.id))
                .collect())
            .map_err(|&error| error),
        expected
    );
    if let (Ok(directory), Ok(entries)) = (result, expected) {
        assert_eq!(trace.record_steps, entries.len());
        for &(name, id) in &entries {
            assert_eq!(lookup_listed(&directory, name), Ok(Some((name, id))));
        }
        for name in [
            b"missing".as_slice(),
            b"",
            b"/",
            b"/\0",
            bytes.get(..16).unwrap_or(bytes),
        ] {
            let expected = name_error(name).map_or_else(
                || Ok(entries.iter().copied().find(|&(listed, _)| listed == name)),
                |kind| {
                    Err(DirError {
                        kind,
                        location: None,
                    })
                },
            );
            assert_eq!(lookup_listed(&directory, name), expected);
        }
    }
}

fn lookup_listed<'a>(
    directory: &'a Directory,
    name: &[u8],
) -> Result<Option<Listed<'a>>, DirError> {
    directory
        .lookup(name)
        .map(|entry| entry.map(|entry| (entry.name, entry.id)))
}

// The reference reads borrowed names and keeps admitted spans as intervals
// ordered by start. The nearest neighbouring spans suffice to bound a scan.
fn reference_directory(bytes: &[u8], own: FileId, root: bool) -> Result<Vec<Listed<'_>>, DirError> {
    reference_headers(bytes)?;
    let mut spans: BTreeMap<usize, (usize, Listed<'_>)> = BTreeMap::new();
    let mut names = BTreeSet::new();
    for chain in 0..BUCKETS {
        let mut link = HEADS_OFFSET + 2 * chain;
        loop {
            let offset = Some(DirLocation::Offset(link));
            let out_of_range = DirError {
                kind: DirErrorKind::IndexOutOfRange,
                location: offset,
            };
            let record = usize::from(u16::from_be_bytes(
                read_word(bytes, link).ok_or(out_of_range)?,
            ));
            if record == 0 {
                break;
            }
            let start = record * RECORD_SIZE;
            if start >= bytes.len() {
                return Err(out_of_range);
            }
            if record <= HEADER_RECORDS || record.is_multiple_of(RECORDS_PER_PAGE) {
                return Err(DirError {
                    kind: DirErrorKind::IndexIntoHeader,
                    location: offset,
                });
            }
            if spans.contains_key(&record) {
                return Err(DirError {
                    kind: DirErrorKind::RecordReused,
                    location: offset,
                });
            }
            let at_record = |kind| DirError {
                kind,
                location: Some(DirLocation::Record(record)),
            };
            let overlaps = at_record(DirErrorKind::SpanOverlap);
            if spans
                .range(..record)
                .next_back()
                .is_some_and(|(_, &(last, _))| last >= record)
            {
                return Err(overlaps);
            }

            let from = start + NAME_OFFSET;
            let page_end = (start / PAGE_SIZE + 1) * PAGE_SIZE;
            let limit = page_end.min(from + NAME_MAX + 1);
            let next_span = spans
                .range(record + 1..)
                .next()
                .map(|(&first, _)| first * RECORD_SIZE);
            let until = next_span.unwrap_or(limit).min(limit);
            let unterminated = at_record(DirErrorKind::NameUnterminated);
            let window = bytes.get(from..until).ok_or(unterminated)?;
            let length = window
                .iter()
                .position(|&octet| octet == 0)
                .ok_or(if until < limit {
                    overlaps
                } else {
                    unterminated
                })?;
            if from + length + 1 == page_end {
                return Err(unterminated);
            }
            let name = window.get(..length).ok_or(unterminated)?;
            if let Some(kind) = name_error(name) {
                return Err(at_record(kind));
            }
            if [bucket(name, i64::from), bucket(name, signed_octet)] != [chain; 2] {
                return Err(at_record(DirErrorKind::WrongBucket));
            }
            if !names.insert(name) {
                return Err(at_record(DirErrorKind::DuplicateName));
            }
            let id = FileId {
                volume: own.volume,
                vnode: Vnode(u32::from_be_bytes(
                    read_word(bytes, start + VNODE_OFFSET).ok_or(out_of_range)?,
                )),
                uniquifier: Uniquifier(u32::from_be_bytes(
                    read_word(bytes, start + UNIQUE_OFFSET).ok_or(out_of_range)?,
                )),
            };
            match name {
                b"." if id != own => return Err(at_record(DirErrorKind::DotWrong)),
                b"." => {}
                b".." if root => {}
                _ if id == own => return Err(at_record(DirErrorKind::SelfEntry)),
                _ => {}
            }
            spans.insert(record, ((from + length) / RECORD_SIZE, (name, id)));
            link = start + NEXT_OFFSET;
        }
    }
    Ok(spans.into_values().map(|(_, entry)| entry).collect())
}

fn reference_headers(bytes: &[u8]) -> Result<(), DirError> {
    let (pages, remainder) = bytes.as_chunks::<PAGE_SIZE>();
    if pages.is_empty() || bytes.len() > OBJECT_MAX || !remainder.is_empty() {
        return Err(DirError {
            kind: DirErrorKind::BadLength,
            location: None,
        });
    }
    for (number, page) in pages.iter().enumerate() {
        let location = Some(DirLocation::Page(number));
        if read_word(page, TAG_OFFSET) != Some(TAG.to_be_bytes()) {
            return Err(DirError {
                kind: DirErrorKind::BadTag,
                location,
            });
        }
        if number == 0 {
            let count = read_word(page, COUNT_OFFSET).map(u16::from_be_bytes);
            if count == Some(0) {
                return Err(DirError {
                    kind: DirErrorKind::LegacyFormat,
                    location,
                });
            }
            if count.map(usize::from) != Some(pages.len()) {
                return Err(DirError {
                    kind: DirErrorKind::PageCountMismatch,
                    location,
                });
            }
        }
    }
    Ok(())
}

fn name_error(name: &[u8]) -> Option<DirErrorKind> {
    if name.is_empty() {
        Some(DirErrorKind::NameEmpty)
    } else if name.contains(&0) {
        Some(DirErrorKind::NameHasZero)
    } else if name.contains(&b'/') {
        Some(DirErrorKind::NameHasSlash)
    } else {
        None
    }
}

fn read_word<const N: usize>(bytes: &[u8], offset: usize) -> Option<[u8; N]> {
    bytes.get(offset..)?.first_chunk().copied()
}

pub(super) fn signed_octet(octet: u8) -> i64 {
    i64::from(i8::from_ne_bytes([octet]))
}

pub(super) fn bucket(name: &[u8], octet_value: impl Fn(u8) -> i64) -> usize {
    let hash = name.iter().fold(0_i64, |hash, &octet| {
        (hash * 173 + octet_value(octet) + (1_i64 << 31)).rem_euclid(1_i64 << 32) - (1_i64 << 31)
    });
    usize::try_from(hash.abs()).unwrap_or_default() % BUCKETS
}
