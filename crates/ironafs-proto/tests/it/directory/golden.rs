// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Recorded pages and synthetic golden objects.

use ironafs_proto::directory::layout::{
    HEADER_RECORDS, NAME_MAX, OBJECT_MAX, PAGE_SIZE, PAGES_MAX, RECORDS_MAX, RECORDS_PER_PAGE,
};
use ironafs_proto::directory::{
    BUDGET, DecodeTrace, DirError, DirErrorKind, DirLocation, Directory,
};

use super::builder::{OWN, bucket, entry, fid, head, next, pages, put, word};

#[test]
fn decode_accepts_empty_page_and_unlinked_records() {
    let mut bytes = pages(1);
    put(&mut bytes, 13, 65535, b"/", 1, 1);
    let directory = Directory::decode(&bytes, OWN, false).unwrap();
    assert_eq!(directory.entries().next(), None);
    assert_eq!(directory.lookup(b"a"), Ok(None));
}

#[test]
fn decode_lists_record_order_and_reads_both_identifier_words() {
    let mut bytes = pages(1);
    // The first bucket visited is for a, though ab is physically first.
    word(&mut bytes, head(111), 13);
    word(&mut bytes, head(97), 14);
    put(&mut bytes, 13, 0, b"ab", 0x89ab_cdef, 0xfedc_ba98);
    put(&mut bytes, 14, 0, b"a", 0, u32::MAX);
    let directory = Directory::decode(&bytes, OWN, false).unwrap();
    let listed: Vec<_> = directory
        .entries()
        .map(|entry| (entry.name, entry.id))
        .collect();
    assert_eq!(
        listed,
        [
            (b"ab".as_slice(), fid(17, 0x89ab_cdef, 0xfedc_ba98)),
            (b"a", fid(17, 0, u32::MAX))
        ]
    );
}

#[test]
fn decode_follows_collisions_and_links_above_one_octet() {
    let mut bytes = pages(5);
    // All three names hash to 97. The chain starts on page four and ends on page zero.
    let collision = b"\x014";
    let third = b"\x02\x07";
    assert_eq!(bucket(collision), 97);
    assert_eq!(bucket(third), 97);
    put(&mut bytes, 259, 258, b"a", 7, 9);
    put(&mut bytes, 258, 13, collision, 8, 10);
    put(&mut bytes, 13, 0, third, 9, 11);
    word(&mut bytes, head(97), 259);
    let directory = Directory::decode(&bytes, OWN, false).unwrap();
    let listed: Vec<_> = directory
        .entries()
        .map(|entry| (entry.record, entry.name))
        .collect();
    assert_eq!(
        listed,
        [(13, third.as_slice()), (258, collision), (259, b"a")]
    );
}

#[test]
fn decode_keeps_name_octets_exactly() {
    let names: [&[u8]; 8] = [
        b"\x01",
        b"\x7f",
        b"Tail ",
        b"tail.",
        b"caf\xc3\xa9",
        b"x\xff",
        b"hello",
        b"baacy",
    ];
    let mut bytes = pages(1);
    for (index, (name, expected_bucket)) in names
        .into_iter()
        .zip([1, 127, bucket(b"Tail "), bucket(b"tail."), 82, 23, 56, 0])
        .enumerate()
    {
        assert_eq!(bucket(name), expected_bucket);
        entry(&mut bytes, 13 + index, name, 2, 3);
    }
    let directory = Directory::decode(&bytes, OWN, false).unwrap();
    assert_eq!(
        directory
            .entries()
            .map(|entry| entry.name)
            .collect::<Vec<_>>(),
        names
    );
    for (listed, name) in directory.entries().zip(names) {
        assert_eq!(directory.lookup(name), Ok(Some(listed)));
    }
    assert_eq!(directory.lookup(b"tail "), Ok(None));
    assert_eq!(directory.lookup(b"Tail"), Ok(None));
    assert_eq!(directory.lookup(b"tail"), Ok(None));
}

#[test]
fn decode_reads_full_names_through_the_255_octet_cap() {
    let mut bytes = pages(2);
    let names = [
        vec![b'a'; 20],
        vec![b'b'; 21],
        vec![b'c'; 40],
        vec![b'd'; NAME_MAX],
    ];
    for (record, name) in [13, 15, 17, 65].into_iter().zip(&names) {
        entry(&mut bytes, record, name, 7, 9);
    }
    let decoded = Directory::decode(&bytes, OWN, false).unwrap();
    assert_eq!(
        decoded
            .entries()
            .map(|entry| entry.name)
            .collect::<Vec<_>>(),
        names
    );
    assert_eq!(decoded.lookup(&names[3]).unwrap().unwrap().record, 65);
}

#[test]
fn decode_keeps_dots_at_any_record_and_accepts_absence() {
    let mut bytes = pages(2);
    entry(&mut bytes, 63, b"..", 3, 7);
    entry(&mut bytes, 127, b".", 1, 1);
    let directory = Directory::decode(&bytes, OWN, false).unwrap();
    assert_eq!(directory.lookup(b"..").unwrap().unwrap().id, fid(17, 3, 7));
    assert_eq!(directory.lookup(b".").unwrap().unwrap().record, 127);

    entry(&mut bytes, 13, b".", 1, 1);
    word(&mut bytes, next(13), 0);
    put(&mut bytes, 63, 0, b"..", 1, 1);
    let directory = Directory::decode(&bytes, OWN, true).unwrap();
    assert_eq!(
        directory
            .entries()
            .map(|entry| entry.name)
            .collect::<Vec<_>>(),
        [b".".as_slice(), b".."]
    );
    assert_eq!(directory.lookup(b"..").unwrap().unwrap().id, OWN);
}

#[test]
fn decode_bounds_work_at_maximum_entries_then_refuses_a_cycle() {
    let mut bytes = pages(PAGES_MAX);
    let records = (HEADER_RECORDS + 1..RECORDS_MAX).filter(|record| record % RECORDS_PER_PAGE != 0);
    let count = RECORDS_MAX - PAGES_MAX - HEADER_RECORDS;
    let names = (0_u32..)
        .map(|value| format!("{value:018x}"))
        .filter(|name| bucket(name.as_bytes()) == 0);
    for (record, name) in records.zip(names) {
        entry(&mut bytes, record, name.as_bytes(), 7, 9);
    }

    let mut trace = DecodeTrace::default();
    let directory = Directory::decode_traced(&bytes, OWN, false, &mut trace).unwrap();
    assert_eq!(bytes.len(), OBJECT_MAX);
    assert_eq!(directory.entries().count(), count);
    assert_eq!(trace.requested_bytes, BUDGET);
    assert_eq!(trace.record_steps, count);
    assert_eq!(trace.name_octets, 19 * count);
    for listed in directory.entries() {
        assert_eq!(directory.lookup(listed.name), Ok(Some(listed)));
    }

    let last_link = next(HEADER_RECORDS + 1);
    word(&mut bytes, last_link, RECORDS_MAX - 1);
    assert_eq!(
        Directory::decode_traced(&bytes, OWN, false, &mut trace),
        Err(DirError {
            kind: DirErrorKind::RecordReused,
            location: Some(DirLocation::Offset(last_link)),
        })
    );
    assert_eq!(trace.requested_bytes, BUDGET);
    assert_eq!(trace.record_steps, count + 1);
    assert_eq!(trace.name_octets, 19 * count);
    assert!(trace.record_steps <= RECORDS_MAX && trace.name_octets < PAGE_SIZE * PAGES_MAX);
}

#[test]
fn decode_matches_recorded_pages() {
    let fixtures = [
        (
            "directory-3-files.page.hex",
            &[
                (b"small.txt".as_slice(), 2, 2),
                (b"mid.bin", 4, 3),
                (b"big.bin", 6, 4),
            ][..],
        ),
        (
            "directory-17-octet-name.page.hex",
            &[
                (b"burst-b4.bin".as_slice(), 2, 2),
                (b"burst-b5.bin", 4, 3),
                (b"burst-b6.bin", 6, 4),
                (b"live-idle-64k.bin", 8, 5),
            ][..],
        ),
    ];
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/directory");
    for (file, files) in fixtures {
        let text = std::fs::read_to_string(path.join(file)).unwrap();
        let bytes: Vec<_> = text
            .lines()
            .filter(|line| !line.starts_with('#'))
            .flat_map(|line| {
                let (pairs, rest) = line.as_bytes().as_chunks::<2>();
                assert_eq!(rest, []);
                pairs.iter().map(|pair| {
                    u8::from_str_radix(core::str::from_utf8(pair).unwrap(), 16).unwrap()
                })
            })
            .collect();
        assert_eq!(bytes.len(), PAGE_SIZE);
        let directory = Directory::decode(&bytes, OWN, true).unwrap();
        let expected = [(b".".as_slice(), 1, 1), (b"..", 1, 1)]
            .into_iter()
            .chain(files.iter().copied());
        let listed = directory
            .entries()
            .map(|entry| (entry.name, entry.id.vnode.0, entry.id.uniquifier.0));
        assert!(listed.eq(expected));
        for entry in directory.entries() {
            assert_eq!(directory.lookup(entry.name), Ok(Some(entry)));
        }
    }
}
