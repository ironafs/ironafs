// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Seeded names, ignored-field invariance and single-octet mutations.

use ironafs_proto::FileId;
use ironafs_proto::directory::Directory;
use ironafs_test_support::{Property, Source};

use super::builder::{OWN, bucket, entry, fid, name_at, pages};
use super::invariants::{
    HEADER_RECORDS, NAME_MAX, PAGE_SIZE, RECORD_SIZE, RECORDS_PER_PAGE, bucket as bucket_with,
    check_directory, check_input, signed_octet,
};

type PlacedEntry = (usize, Vec<u8>, FileId);

const NAME_ATTEMPTS: usize = 16;

fn seeded_directory(source: &mut Source) -> (Vec<u8>, Vec<PlacedEntry>) {
    const PAGES: usize = 4;
    let count = source.usize_in(3..=10);
    let mut names = vec![(b".".to_vec(), OWN), (b"..".to_vec(), fid(17, 2, 1))];
    for index in 0..count {
        let length = source.usize_in(1..=NAME_MAX);
        let random_names = (0..NAME_ATTEMPTS).map(|_| {
            (0..length)
                .map(|_| {
                    let octet = u8::try_from(source.u64_in(1..=254)).unwrap();
                    octet + u8::from(octet >= b'/')
                })
                .collect::<Vec<_>>()
        });
        // Even an exhausted replay can use the drawn length. These ASCII candidates
        // agree in both hashes and outnumber the earlier ordinary names by one.
        let fallback_names = (b'A'..=b'A' + u8::try_from(index).unwrap()).map(|first| {
            let mut name = vec![b'a'; length];
            name[0] = first;
            name
        });
        let name = random_names
            .chain(fallback_names)
            .find(|name| {
                bucket(name) == bucket_with(name, signed_octet)
                    && !names.iter().any(|(used, _)| used == name)
            })
            .unwrap();
        let id = fid(17, source.u32(), source.u32());
        names.push((name, if id == OWN { fid(17, 1, 2) } else { id }));
    }

    let mut occupied = [false; PAGES * RECORDS_PER_PAGE];
    let mut bytes = pages(PAGES);
    let mut placed = Vec::new();
    for (name, id) in names {
        let mut free = Vec::new();
        for record in HEADER_RECORDS + 1..occupied.len() {
            let end = name_at(record) + name.len();
            let last = end / RECORD_SIZE;
            if !record.is_multiple_of(RECORDS_PER_PAGE)
                && last / RECORDS_PER_PAGE == record / RECORDS_PER_PAGE
                && !(end + 1).is_multiple_of(PAGE_SIZE)
                && occupied
                    .get(record..=last)
                    .is_some_and(|span| !span.contains(&true))
            {
                free.push((record, last));
            }
        }
        let (record, last) = free[source.usize_in(0..=free.len() - 1)];
        occupied[record..=last].fill(true);
        entry(&mut bytes, record, &name, id.vnode.0, id.uniquifier.0);
        placed.push((record, name, id));
    }
    placed.sort_unstable_by_key(|&(record, _, _)| record);
    (bytes, placed)
}

#[test]
fn seeded_directory_finishes_on_exhausted_and_truncated_replays() {
    // The three-choice prefix requests ten entries and starts a 255-octet name.
    for (choices, count, longest_name) in [(vec![], 3, 2), (vec![7, 254, 127], 10, NAME_MAX)] {
        let mut source = Source::from_choices(choices);
        let (bytes, _) = seeded_directory(&mut source);
        let directory = Directory::decode(&bytes, OWN, false).unwrap();
        assert_eq!(directory.entries().count(), count + 2);
        assert_eq!(
            directory.entries().map(|entry| entry.name.len()).max(),
            Some(longest_name)
        );
        assert!(source.choices().len() <= 3 + count * (NAME_ATTEMPTS * NAME_MAX + 4));
    }
}

#[test]
fn decode_returns_exact_seeded_entries_and_lookup() {
    Property::new("directory entries and lookup").check(seeded_directory, |(bytes, expected)| {
        for root in [false, true] {
            let directory = Directory::decode(bytes, OWN, root).unwrap();
            assert_eq!(directory.entries().count(), expected.len());
            for (listed, (_, name, id)) in directory.entries().zip(expected) {
                assert_eq!((listed.name, listed.id), (name.as_slice(), *id));
                assert_eq!(directory.lookup(name), Ok(Some(listed)));
            }
            assert_eq!(directory.lookup(b"missing"), Ok(None));
            check_directory(bytes, OWN, root);
        }
    });
}

#[test]
fn decode_ignores_writer_fields_and_octets_after_terminator() {
    let mut original = pages(2);
    entry(&mut original, 13, b"x", 2, 3);
    entry(&mut original, 127, b"y", 2, 4);
    let expected = Directory::decode(&original, OWN, false).unwrap();
    Property::new("directory writer fields").check(Source::u32, |&fill| {
        let [a, b, c, d] = fill.to_be_bytes();
        let mut bytes = original.clone();
        bytes[4..32].fill(a);
        bytes[32..160].fill(b);
        bytes[PAGE_SIZE..PAGE_SIZE + 2].fill(c);
        bytes[PAGE_SIZE + 4..PAGE_SIZE + 32].fill(d);
        for record in [13, 127] {
            let start = record * RECORD_SIZE;
            bytes[start..start + 2].copy_from_slice(&[c, d]);
            bytes[name_at(record) + 2..start + RECORD_SIZE].fill(b);
        }
        assert_eq!(
            Directory::decode(&bytes, OWN, false).as_ref(),
            Ok(&expected)
        );
        check_directory(&bytes, OWN, false);
    });
}

#[test]
fn decode_is_deterministic_on_single_octet_changes() {
    let mut bytes = pages(1);
    entry(&mut bytes, 13, b"a", 7, 9);
    entry(&mut bytes, 14, b"hello", 2, 3);
    for offset in 0..bytes.len() {
        let old = bytes[offset];
        bytes[offset] ^= 0xff;
        check_directory(&bytes, OWN, false);
        bytes[offset] = old;
    }
}

#[test]
fn replay_directory_fuzz_seeds() {
    let directory = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fuzz/seeds/ironafs-proto_directory");
    let mut count = 0;
    for entry in std::fs::read_dir(directory).unwrap() {
        let path = entry.unwrap().path();
        if path.is_file() {
            check_input(&std::fs::read(path).unwrap());
            count += 1;
        }
    }
    assert_eq!(count, 44);
}
