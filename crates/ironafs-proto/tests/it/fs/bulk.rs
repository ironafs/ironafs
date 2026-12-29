// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Inline status framing and the listing-only success profile.

use ironafs_proto::fs::InlineBulkStatus;

use super::{ErrorKind, FileId, ObjectKind, Uniquifier, Vnode, VolumeId, capture, put_word};

const IDS: [FileId; 3] = [
    FileId {
        volume: VolumeId(19),
        vnode: Vnode(4),
        uniquifier: Uniquifier(12),
    },
    FileId {
        volume: VolumeId(19),
        vnode: Vnode(5),
        uniquifier: Uniquifier(13),
    },
    FileId {
        volume: VolumeId(19),
        vnode: Vnode(4),
        uniquifier: Uniquifier(91),
    },
];

fn reply() -> Vec<u8> {
    capture("fs/fs-inline-bulk-mixed.reply.hex")
}

#[test]
fn inline_bulk_refuses_invalid_fid_counts_and_volumes() {
    let zero = FileId {
        volume: VolumeId(0),
        ..IDS[0]
    };
    let high = FileId {
        volume: VolumeId(1 << 31),
        ..IDS[0]
    };
    let other = FileId {
        volume: VolumeId(20),
        ..IDS[1]
    };
    for (case, ids, kind, field) in [
        ("empty", &[][..], ErrorKind::RequestInvalid, "fid count"),
        (
            "33 ids",
            &[IDS[0]; 33][..],
            ErrorKind::RequestInvalid,
            "fid count",
        ),
        (
            "volume zero",
            &[zero][..],
            ErrorKind::RequestInvalid,
            "fid.volume",
        ),
        (
            "volume at 2^31",
            &[high][..],
            ErrorKind::RangeNotSupported,
            "fid.volume",
        ),
        (
            "mixed volumes",
            &[IDS[0], other][..],
            ErrorKind::RequestInvalid,
            "fid.volume",
        ),
    ] {
        let error = InlineBulkStatus::new(ids)
            .err()
            .unwrap_or_else(|| panic!("accepted {case}"));
        assert_eq!((error.kind, error.field), (kind, field), "{case}");
    }
}

#[test]
fn f75_f76_f81_inline_bulk_uses_only_qualified_positional_kinds() {
    let call = InlineBulkStatus::new(&IDS).unwrap();
    assert_eq!(
        call.encode().unwrap(),
        capture("fs/fs-inline-bulk-mixed.request.hex")
    );
    assert_eq!(call.reply_cap(), 320);
    for mode in [0o644, 0o755] {
        let mut bytes = reply();
        put_word(&mut bytes, 1 + 2 * 21 + 9, mode);
        assert_eq!(
            call.decode(&bytes).unwrap().unwrap(),
            [Some(ObjectKind::File), Some(ObjectKind::Directory), None]
        );
    }
}

#[test]
fn f74_inline_bulk_checks_exact_length_and_both_counts() {
    let call = InlineBulkStatus::new(&IDS).unwrap();
    let bytes = reply();
    for resized in [&bytes[..319], &[bytes.as_slice(), &[0]].concat()] {
        assert_eq!(
            call.decode(resized).unwrap_err().kind,
            ErrorKind::ReplyInvalid
        );
    }
    for offset in [0, 64] {
        let mut changed = bytes.clone();
        put_word(&mut changed, 2, 4);
        put_word(&mut changed, offset, 2);
        assert_eq!(
            call.decode(&changed).unwrap_err().kind,
            ErrorKind::BulkCountMismatch
        );
    }
}

#[test]
fn f82_inline_bulk_refuses_each_doubtful_complete_record() {
    let call = InlineBulkStatus::new(&IDS).unwrap();
    let bytes = reply();
    for item in 0..3 {
        for (word, value) in [
            (0, 0),
            (0, 2),
            (1, 0),
            (1, 4),
            (2, 0),
            (16, 1),
            (17, 1),
            (18, 1),
            (19, 1),
            (20, 1),
        ] {
            let mut changed = bytes.clone();
            put_word(&mut changed, 1 + item * 21 + word, value);
            let expected = if word == 1 {
                ErrorKind::UnknownFileType
            } else {
                ErrorKind::ReplyInvalid
            };
            assert_eq!(
                call.decode(&changed).unwrap().unwrap_err().kind,
                expected,
                "status item {item} word {word} value {value}"
            );
        }
        for (word, value) in [(0, 0), (0, 2), (2, 0), (2, 1)] {
            let mut changed = bytes.clone();
            put_word(&mut changed, 65 + item * 3 + word, value);
            assert_eq!(
                call.decode(&changed).unwrap().unwrap_err().kind,
                ErrorKind::ReplyInvalid,
                "callback item {item} word {word} value {value}"
            );
        }
    }
    for word in 75..80 {
        let mut changed = bytes.clone();
        put_word(&mut changed, word, 1);
        assert_eq!(
            call.decode(&changed).unwrap().unwrap_err().kind,
            ErrorKind::ReplyInvalid,
            "sync word {word}"
        );
    }
}

#[test]
fn f83_inline_bulk_size_and_time_refusals_are_item_local() {
    let call = InlineBulkStatus::new(&IDS).unwrap();
    let mut bytes = reply();
    put_word(&mut bytes, 1 + 2 * 21 + 1, 1);
    for item in 0..3 {
        for word in [3, 13] {
            let mut changed = bytes.clone();
            put_word(&mut changed, 1 + item * 21 + word, 1 << 31);
            let mut expected = [
                Some(ObjectKind::File),
                Some(ObjectKind::Directory),
                Some(ObjectKind::File),
            ];
            expected[item] = None;
            assert_eq!(
                call.decode(&changed).unwrap().unwrap(),
                expected,
                "item {item} word {word}"
            );
        }
    }
}
