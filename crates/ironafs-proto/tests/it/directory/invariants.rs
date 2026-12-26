// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Directory invariants shared by fuzzing and stable tests.

use std::collections::{BTreeMap, BTreeSet};

use ironafs_proto::directory::layout::{
    BUCKETS, HEADER_RECORDS, HEADS_OFFSET, NAME_MAX, NAME_OFFSET, NEXT_OFFSET, OBJECT_MAX,
    PAGE_SIZE, RECORD_SIZE, RECORDS_MAX, RECORDS_PER_PAGE, UNIQUE_OFFSET, VNODE_OFFSET,
};
use ironafs_proto::directory::{BUDGET, DecodeTrace, Directory};
use ironafs_proto::{FileId, Uniquifier, Vnode, VolumeId};

pub(crate) fn check_input(input: &[u8]) {
    let (prefix, bytes) = input.split_first_chunk::<12>().unwrap_or((&[0; 12], input));
    let mut id = prefix
        .as_chunks::<4>()
        .0
        .iter()
        .copied()
        .map(u32::from_be_bytes);
    let own = FileId {
        volume: VolumeId(id.next().unwrap_or_default()),
        vnode: Vnode(id.next().unwrap_or_default()),
        uniquifier: Uniquifier(id.next().unwrap_or_default()),
    };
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
    let Ok(directory) = result else {
        return;
    };
    assert!((PAGE_SIZE..=OBJECT_MAX).contains(&bytes.len()));
    assert!(bytes.len().is_multiple_of(PAGE_SIZE));
    let mut names = BTreeSet::new();
    let entries: BTreeMap<_, _> = directory
        .entries()
        .map(|entry| (entry.record, entry))
        .collect();
    let mut previous_end = 0;
    for entry in directory.entries() {
        let record = entry.record;
        assert!(record > previous_end);
        assert_ne!(record % RECORDS_PER_PAGE, 0);
        assert!(record > HEADER_RECORDS);
        let offset = record * RECORD_SIZE;
        let start = offset + NAME_OFFSET;
        let end = start + entry.name.len();
        assert_eq!(bytes.get(start..end), Some(entry.name));
        assert_eq!(bytes.get(end), Some(&0));
        // The admitted name and its terminator leave no room for a shared record.
        assert_eq!(offset / PAGE_SIZE, end / PAGE_SIZE);
        assert_ne!((end + 1) % PAGE_SIZE, 0);
        previous_end = end / RECORD_SIZE;
        assert!((1..=NAME_MAX).contains(&entry.name.len()));
        assert!(!entry.name.contains(&b'/') && !entry.name.contains(&0));
        assert!(names.insert(entry.name));
        assert_eq!(directory.lookup(entry.name), Ok(Some(entry)));
        assert_eq!(entry.id.volume, own.volume);
        assert_eq!(
            Some(entry.id.vnode.0),
            read_word::<4>(bytes, offset + VNODE_OFFSET).map(u32::from_be_bytes)
        );
        assert_eq!(
            Some(entry.id.uniquifier.0),
            read_word::<4>(bytes, offset + UNIQUE_OFFSET).map(u32::from_be_bytes)
        );
        if entry.name == b"." {
            assert_eq!(entry.id, own);
        } else if entry.id == own {
            assert!(root && entry.name == b"..");
        }
        assert_eq!(entry.bucket, bucket(entry.name, i64::from));
        assert_eq!(
            entry.bucket,
            bucket(entry.name, |octet| i64::from(i8::from_ne_bytes([octet])))
        );
    }
    assert_eq!(trace.record_steps, entries.len());

    // Check the claimed bucket membership against each raw head and next link.
    let mut remaining = entries;
    for bucket in 0..BUCKETS {
        let mut link = HEADS_OFFSET + 2 * bucket;
        while let Some(raw) = read_word::<2>(bytes, link) {
            let record = usize::from(u16::from_be_bytes(raw));
            if record == 0 {
                break;
            }
            let entry = remaining.remove(&record);
            assert_eq!(entry.map(|entry| entry.bucket), Some(bucket));
            link = record * RECORD_SIZE + NEXT_OFFSET;
        }
    }
    assert!(remaining.is_empty());
}

fn read_word<const N: usize>(bytes: &[u8], offset: usize) -> Option<[u8; N]> {
    bytes.get(offset..)?.first_chunk().copied()
}

pub(crate) fn bucket(name: &[u8], octet_value: impl Fn(u8) -> i64) -> usize {
    let hash = name.iter().fold(0_i64, |hash, &octet| {
        (hash * 173 + octet_value(octet) + (1_i64 << 31)).rem_euclid(1_i64 << 32) - (1_i64 << 31)
    });
    usize::try_from(hash.abs()).unwrap_or_default() % BUCKETS
}
