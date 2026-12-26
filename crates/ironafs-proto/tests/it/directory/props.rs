// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Seeded names, ignored-field invariance and single-octet mutations.

use ironafs_proto::directory::Directory;
use ironafs_proto::directory::layout::{PAGE_SIZE, RECORD_SIZE};
use ironafs_test_support::{Property, Source};

use super::builder::{OWN, entry, fid, name_at, pages};
use super::invariants::{check_directory, check_input};

#[test]
fn decode_returns_exact_seeded_entries_and_lookup() {
    Property::new("directory entries and lookup").check(
        |source| {
            let count = source.usize_in(1..=15);
            (0..count)
                .map(|_| (source.u32(), source.u32()))
                .collect::<Vec<_>>()
        },
        |ids| {
            let mut bytes = pages(2);
            let expected: Vec<_> = ids
                .iter()
                .enumerate()
                .map(|(i, &(vnode, unique))| (format!("name-{i}"), fid(17, vnode, unique)))
                .collect();
            for (i, (name, id)) in expected.iter().enumerate() {
                entry(
                    &mut bytes,
                    65 + i,
                    name.as_bytes(),
                    id.vnode.0,
                    id.uniquifier.0,
                );
            }
            for root in [false, true] {
                let directory = Directory::decode(&bytes, OWN, root).unwrap();
                assert_eq!(directory.entries().count(), expected.len());
                for (listed, (name, id)) in directory.entries().zip(&expected) {
                    assert_eq!((listed.name, listed.id), (name.as_bytes(), *id));
                    assert_eq!(directory.lookup(name.as_bytes()), Ok(Some(listed)));
                }
                assert_eq!(directory.lookup(b"missing"), Ok(None));
                check_directory(&bytes, OWN, root);
            }
        },
    );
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
