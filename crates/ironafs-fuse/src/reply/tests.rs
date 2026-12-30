// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests for the replies: byte vectors written by hand from fuse-codec.md
//! 5.1, points 3 and 5, and the rules of 5.5, points 5 to 12.

use ironafs_vfs::{Name, WallTime};

use super::{
    Attr, DirEntry, EncodeError, InitAnswer, InitReply, Kind, Listing, Refused, Reply, ReplyTo,
    StatFs, shape,
};
use crate::Errno;
use crate::driver::driver_support::{getattr_frame, lookup_frame};
use crate::init::{InitConfig, InitFlags, InitRequest};
use crate::request::Request;
use crate::session::tests::ready;

fn le(fields: &[&[u8]]) -> Vec<u8> {
    fields.concat()
}

/// A reply header: `len`, `error`, `unique`.
fn head(len: u32, error: i32, unique: u64) -> Vec<u8> {
    le(&[
        &len.to_le_bytes(),
        &error.to_le_bytes(),
        &unique.to_le_bytes(),
    ])
}

fn to<S>() -> ReplyTo<S> {
    ReplyTo::new(0, 7, 0)
}

fn sample_attr() -> Attr {
    Attr {
        ino: 0x0102,
        size: 5000,
        blocks: 10,
        atime: Some(WallTime::from_unix(1_700_000_000, 1).unwrap()),
        mtime: WallTime::from_unix(1_700_000_001, 2).unwrap(),
        ctime: Some(WallTime::from_unix(1_700_000_002, 999_999_999).unwrap()),
        kind: Kind::File,
        permissions: 0o644,
        nlink: 1,
        uid: 1000,
        gid: 100,
        blksize: 4096,
    }
}

/// `fuse_attr` for [`sample_attr`] with `mode`, field by field (88 bytes).
fn sample_attr_bytes(mode: u32) -> Vec<u8> {
    le(&[
        &0x0102u64.to_le_bytes(),
        &5000u64.to_le_bytes(),
        &10u64.to_le_bytes(),
        &1_700_000_000u64.to_le_bytes(),
        &1_700_000_001u64.to_le_bytes(),
        &1_700_000_002u64.to_le_bytes(),
        &1u32.to_le_bytes(),
        &2u32.to_le_bytes(),
        &999_999_999u32.to_le_bytes(),
        &mode.to_le_bytes(),
        &1u32.to_le_bytes(),
        &1000u32.to_le_bytes(),
        &100u32.to_le_bytes(),
        &0u32.to_le_bytes(), // rdev
        &4096u32.to_le_bytes(),
        &0u32.to_le_bytes(), // flags
    ])
}

fn mode_of_attr_reply(reply: &[u8]) -> u32 {
    u32::from_le_bytes(reply[92..96].try_into().unwrap())
}

#[test]
fn error_reply_is_negative_and_bare() {
    assert_eq!(
        ReplyTo::<shape::Entry>::new(0, 0x1122, 0)
            .error(Errno::ENOENT)
            .as_bytes(),
        [
            16, 0, 0, 0, 0xfe, 0xff, 0xff, 0xff, 0x22, 0x11, 0, 0, 0, 0, 0, 0
        ]
    );
}

#[test]
fn empty_reply_is_the_header_alone() {
    assert_eq!(
        to::<shape::Empty>().ok().as_bytes(),
        [16, 0, 0, 0, 0, 0, 0, 0, 7, 0, 0, 0, 0, 0, 0, 0]
    );
}

#[test]
fn entry_reply_layout() {
    let expected = le(&[
        &head(144, 0, 7),
        &0x55u64.to_le_bytes(),
        &3u64.to_le_bytes(),
        &[0; 24], // entry_valid, attr_valid, both nsec fields
        &sample_attr_bytes(0o100_644),
    ]);
    assert_eq!(
        to::<shape::Entry>()
            .entry(0x55, 3, &sample_attr())
            .unwrap()
            .as_bytes(),
        expected
    );
}

#[test]
fn attr_reply_layout() {
    let expected = le(&[&head(120, 0, 7), &[0; 16], &sample_attr_bytes(0o100_644)]);
    assert_eq!(
        to::<shape::Attr>().attr(&sample_attr()).unwrap().as_bytes(),
        expected
    );
}

#[test]
fn entry_and_attr_timeouts_are_zero() {
    let reply = to::<shape::Entry>().entry(7, 1, &sample_attr()).unwrap();
    assert_eq!(reply.as_bytes()[32..56], [0; 24]);
    let reply = to::<shape::Attr>().attr(&sample_attr()).unwrap();
    assert_eq!(reply.as_bytes()[16..32], [0; 16]);
}

#[test]
fn attr_clears_set_id_bits() {
    let mut value = sample_attr();
    for permissions in [0o7777, 0xffff] {
        value.permissions = permissions;
        let reply = to::<shape::Attr>().attr(&value).unwrap();
        assert_eq!(
            mode_of_attr_reply(reply.as_bytes()),
            0o101_777,
            "{permissions:o}"
        );
    }
}

#[test]
fn kinds_have_their_type_bits() {
    for (kind, bits) in [
        (Kind::Directory, 0o040_000),
        (Kind::File, 0o100_000),
        (Kind::Symlink, 0o120_000),
    ] {
        let mut value = sample_attr();
        value.kind = kind;
        value.permissions = 0o755;
        let reply = to::<shape::Attr>().attr(&value).unwrap();
        assert_eq!(
            mode_of_attr_reply(reply.as_bytes()),
            bits | 0o755,
            "{kind:?}"
        );
    }
}

/// `struct fuse_sx_time` (16 bytes): signed seconds, nanoseconds, reserved.
fn sx_time(seconds: i64, nanos: u32) -> Vec<u8> {
    le(&[&seconds.to_le_bytes(), &nanos.to_le_bytes(), &[0; 4]])
}

/// `struct fuse_statx_out` for [`sample_attr`], field by field (288
/// bytes): the reply's own fields, then `struct fuse_statx` (256).
fn sample_statx_bytes(mask: u32, birth: &[u8]) -> Vec<u8> {
    le(&[
        &[0; 8],  // attr_valid
        &[0; 4],  // attr_valid_nsec
        &[0; 4],  // flags
        &[0; 16], // spare
        &mask.to_le_bytes(),
        &4096u32.to_le_bytes(), // blksize
        &[0; 8],                // attributes
        &1u32.to_le_bytes(),    // nlink
        &1000u32.to_le_bytes(),
        &100u32.to_le_bytes(),
        &0o100_644u16.to_le_bytes(), // mode
        &[0; 2],
        &0x0102u64.to_le_bytes(), // ino
        &5000u64.to_le_bytes(),
        &10u64.to_le_bytes(),
        &[0; 8], // attributes_mask
        &sx_time(1_700_000_000, 1),
        birth,
        &sx_time(1_700_000_002, 999_999_999),
        &sx_time(1_700_000_001, 2),
        &[0; 16],  // rdev and dev, major and minor
        &[0; 112], // spare
    ])
}

#[test]
fn statx_reply_layout_without_birth_time() {
    let expected = le(&[&head(304, 0, 7), &sample_statx_bytes(0x7ff, &[0; 16])]);
    assert_eq!(
        to::<shape::Statx>().statx(&sample_attr(), None).as_bytes(),
        expected
    );
}

#[test]
fn statx_reply_reports_a_birth_time_it_has() {
    let birth = WallTime::from_unix(1_600_000_000, 5).unwrap();
    let expected = le(&[
        &head(304, 0, 7),
        &sample_statx_bytes(0xfff, &sx_time(1_600_000_000, 5)),
    ]);
    assert_eq!(
        to::<shape::Statx>()
            .statx(&sample_attr(), Some(birth))
            .as_bytes(),
        expected
    );
}

#[test]
fn statx_clears_set_id_bits() {
    let mut value = sample_attr();
    value.permissions = 0o7777;
    let reply = to::<shape::Statx>().statx(&value, None);
    let mode = u16::from_le_bytes(reply.as_bytes()[76..78].try_into().unwrap());
    assert_eq!(mode, 0o101_777);
}

#[test]
fn statx_marks_an_absent_time_and_shows_the_modification_time() {
    let sample = sample_attr();
    let birth = WallTime::from_unix(1_600_000_000, 5);
    for (atime, ctime, birth, mask) in [
        (None, sample.ctime, None, 0x7df_u32),
        (sample.atime, None, None, 0x77f),
        (None, None, None, 0x75f),
        (None, None, birth, 0xf5f),
    ] {
        let given = Attr {
            atime,
            ctime,
            ..sample
        };
        let shown = Attr {
            atime: atime.or(Some(sample.mtime)),
            ctime: ctime.or(Some(sample.mtime)),
            ..sample
        };
        let reply = to::<shape::Statx>().statx(&given, birth);
        let mut expected = to::<shape::Statx>()
            .statx(&shown, birth)
            .as_bytes()
            .to_vec();
        expected[48..52].copy_from_slice(&mask.to_le_bytes());
        assert_eq!(reply.as_bytes(), expected);
        // Modification time: 1,700,000,001 s and 2 ns, in both layouts' order.
        let modified = [&1_700_000_001_u64.to_le_bytes()[..], &2_u32.to_le_bytes()].concat();
        assert_eq!(reply.as_bytes()[112..124] == modified, atime.is_none());
        assert_eq!(reply.as_bytes()[144..156] == modified, ctime.is_none());
    }
}

#[test]
fn statx_encodes_negative_timestamps() {
    let minus_one = WallTime::from_unix(-1, 0).unwrap();
    let half_before = WallTime::from_unix(-1, 500_000_000).unwrap();
    let year_1901 = WallTime::from_unix(-2_147_483_648, 999_999_999).unwrap();
    let min_i64 = WallTime::from_unix(i64::MIN, 0).unwrap();

    let mut value = sample_attr();
    value.atime = Some(minus_one);
    value.mtime = year_1901;
    value.ctime = Some(half_before);
    let reply = to::<shape::Statx>().statx(&value, Some(min_i64));
    let bytes = reply.as_bytes();
    assert_eq!(bytes.len(), 304);
    assert_eq!(bytes[48..52], 0xfff_u32.to_le_bytes());
    // atime: (-1, 0)
    assert_eq!(
        bytes[112..128],
        [
            0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0, 0, 0, 0, 0, 0, 0, 0
        ]
    );
    // btime: (i64::MIN, 0)
    assert_eq!(
        bytes[128..144],
        [0, 0, 0, 0, 0, 0, 0, 0x80, 0, 0, 0, 0, 0, 0, 0, 0]
    );
    // ctime: (-1, 500_000_000)
    assert_eq!(
        bytes[144..160],
        [
            0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0x00, 0x65, 0xcd, 0x1d, 0, 0, 0, 0
        ]
    );
    // mtime: (-2_147_483_648, 999_999_999)
    assert_eq!(
        bytes[160..176],
        [
            0x00, 0x00, 0x00, 0x80, 0xff, 0xff, 0xff, 0xff, 0xff, 0xc9, 0x9a, 0x3b, 0, 0, 0, 0
        ]
    );

    // Absent atime and ctime carry a negative mtime with their mask bits clear,
    // and absent btime writes zero with STATX_BTIME clear.
    let mut absent = sample_attr();
    absent.atime = None;
    absent.mtime = WallTime::from_unix(-2_147_483_648, 0).unwrap();
    absent.ctime = None;
    let reply = to::<shape::Statx>().statx(&absent, None);
    let bytes = reply.as_bytes();
    let expected_1901_zero = [
        0x00, 0x00, 0x00, 0x80, 0xff, 0xff, 0xff, 0xff, 0, 0, 0, 0, 0, 0, 0, 0,
    ];
    assert_eq!(bytes[48..52], 0x75f_u32.to_le_bytes());
    assert_eq!(bytes[112..128], expected_1901_zero);
    assert_eq!(bytes[128..144], [0; 16]);
    assert_eq!(bytes[144..160], expected_1901_zero);
    assert_eq!(bytes[160..176], expected_1901_zero);

    // Each of atime, mtime and ctime alone negative, with the other two positive and no birth time.
    let sample = sample_attr();
    let baseline = to::<shape::Statx>().statx(&sample, None);
    let base_bytes = baseline.as_bytes();
    assert_eq!(base_bytes[48..52], 0x7ff_u32.to_le_bytes());
    assert_eq!(base_bytes[128..144], [0; 16]);
    for (bad, expected) in [
        (
            half_before,
            [
                0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0x00, 0x65, 0xcd, 0x1d, 0, 0, 0, 0,
            ],
        ),
        (
            WallTime::from_unix(-2_147_483_648, 0).unwrap(),
            expected_1901_zero,
        ),
        (min_i64, [0, 0, 0, 0, 0, 0, 0, 0x80, 0, 0, 0, 0, 0, 0, 0, 0]),
    ] {
        for (attr, slot) in [
            (
                Attr {
                    atime: Some(bad),
                    ..sample
                },
                112..128,
            ),
            (
                Attr {
                    ctime: Some(bad),
                    ..sample
                },
                144..160,
            ),
            (
                Attr {
                    mtime: bad,
                    ..sample
                },
                160..176,
            ),
        ] {
            let reply = to::<shape::Statx>().statx(&attr, None);
            let mut want = base_bytes.to_vec();
            want[slot.clone()].copy_from_slice(&expected);
            assert_eq!(reply.as_bytes(), want);
            assert_eq!(reply.as_bytes()[slot], expected);
        }
    }
}

#[test]
fn entry_and_attr_refuse_negative_timestamps_and_keep_token() {
    let eio_reply = [16, 0, 0, 0, 0xfb, 0xff, 0xff, 0xff, 7, 0, 0, 0, 0, 0, 0, 0];
    let sample = sample_attr();
    let negatives = [
        WallTime::from_unix(-1, 0).unwrap(),
        WallTime::from_unix(-1, 500_000_000).unwrap(),
        WallTime::from_unix(-2_147_483_648, 0).unwrap(),
        WallTime::from_unix(i64::MIN, 0).unwrap(),
    ];

    for bad in negatives {
        let cases = [
            Attr {
                atime: Some(bad),
                ..sample
            },
            Attr {
                ctime: Some(bad),
                ..sample
            },
            Attr {
                mtime: bad,
                ..sample
            },
            Attr {
                atime: None,
                mtime: bad,
                ..sample
            },
            Attr {
                ctime: None,
                mtime: bad,
                ..sample
            },
            Attr {
                atime: None,
                mtime: bad,
                ctime: None,
                ..sample
            },
        ];
        for attr in cases {
            let refused_entry = to::<shape::Entry>().entry(0x55, 3, &attr).unwrap_err();
            assert_eq!(refused_entry.error, EncodeError::NegativeTimestamp);
            assert_eq!(refused_entry.reply.error(Errno::EIO).as_bytes(), eio_reply);

            let refused_attr = to::<shape::Attr>().attr(&attr).unwrap_err();
            assert_eq!(refused_attr.error, EncodeError::NegativeTimestamp);
            assert_eq!(refused_attr.reply.error(Errno::EIO).as_bytes(), eio_reply);
        }
    }

    // Session-backed token reuse: finishing the replacement error reply retires the id.
    let mut session = ready(46);

    let bad_attr = Attr {
        mtime: WallTime::from_unix(-1, 0).unwrap(),
        ..sample
    };
    let lookup = lookup_frame(7, 1, 0, b"a");
    let (_, Request::Lookup { reply, .. }) = session.decode(&lookup).unwrap() else {
        panic!("expected lookup");
    };
    let refused = reply.entry(2, 0, &bad_attr).unwrap_err();
    assert_eq!(refused.error, EncodeError::NegativeTimestamp);
    let written = session.finish(refused.reply.error(Errno::EIO)).unwrap();
    assert_eq!(written, eio_reply);
    assert_eq!(session.pending(), 0);

    let getattr = getattr_frame(7, 1, 0, None);
    let (_, Request::Getattr { reply, .. }) = session.decode(&getattr).unwrap() else {
        panic!("expected getattr");
    };
    let refused = reply.attr(&bad_attr).unwrap_err();
    assert_eq!(refused.error, EncodeError::NegativeTimestamp);
    let written = session.finish(refused.reply.error(Errno::EIO)).unwrap();
    assert_eq!(written, eio_reply);
    assert_eq!(session.pending(), 0);
}

#[test]
fn entry_attr_and_statx_encode_non_negative_boundaries() {
    let epoch = WallTime::UNIX_EPOCH;
    let y2038 = WallTime::from_unix(2_147_483_647, 999_999_999).unwrap();
    let y2106 = WallTime::from_unix(4_294_967_295, 0).unwrap();
    let max_i64 = WallTime::from_unix(i64::MAX, 999_999_999).unwrap();

    // Zero, 2038 and 2106 boundaries across entry, attr and statx.
    let mut bounds = sample_attr();
    bounds.atime = Some(epoch);
    bounds.mtime = y2038;
    bounds.ctime = Some(y2106);

    let expected_attr_secs = [
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, // 0
        0xff, 0xff, 0xff, 0x7f, 0x00, 0x00, 0x00, 0x00, // 2_147_483_647
        0xff, 0xff, 0xff, 0xff, 0x00, 0x00, 0x00, 0x00, // 4_294_967_295
    ];
    let expected_attr_nanos = [
        0x00, 0x00, 0x00, 0x00, // 0
        0xff, 0xc9, 0x9a, 0x3b, // 999_999_999
        0x00, 0x00, 0x00, 0x00, // 0
    ];

    let entry = to::<shape::Entry>().entry(2, 0, &bounds).unwrap();
    assert_eq!(entry.as_bytes()[80..104], expected_attr_secs);
    assert_eq!(entry.as_bytes()[104..116], expected_attr_nanos);

    let attr = to::<shape::Attr>().attr(&bounds).unwrap();
    assert_eq!(attr.as_bytes()[56..80], expected_attr_secs);
    assert_eq!(attr.as_bytes()[80..92], expected_attr_nanos);

    let statx = to::<shape::Statx>().statx(&bounds, Some(max_i64));
    assert_eq!(statx.as_bytes()[112..128], [0; 16]);
    assert_eq!(
        statx.as_bytes()[128..144],
        [
            0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0x7f, 0xff, 0xc9, 0x9a, 0x3b, 0, 0, 0, 0
        ]
    );
    assert_eq!(
        statx.as_bytes()[144..160],
        [
            0xff, 0xff, 0xff, 0xff, 0x00, 0x00, 0x00, 0x00, 0, 0, 0, 0, 0, 0, 0, 0
        ]
    );
    assert_eq!(
        statx.as_bytes()[160..176],
        [
            0xff, 0xff, 0xff, 0x7f, 0x00, 0x00, 0x00, 0x00, 0xff, 0xc9, 0x9a, 0x3b, 0, 0, 0, 0
        ]
    );

    // i64::MAX with absent ctime (substituted with mtime) in entry and attr.
    let mut max_attr = sample_attr();
    max_attr.atime = Some(epoch);
    max_attr.mtime = max_i64;
    max_attr.ctime = None;
    let max_secs = [
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, // 0
        0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0x7f, // i64::MAX
        0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0x7f, // i64::MAX (substituted ctime)
    ];
    let entry = to::<shape::Entry>().entry(2, 0, &max_attr).unwrap();
    assert_eq!(entry.as_bytes()[80..104], max_secs);
    let attr = to::<shape::Attr>().attr(&max_attr).unwrap();
    assert_eq!(attr.as_bytes()[56..80], max_secs);
}

#[test]
fn open_reply_is_direct_io_only() {
    let expected = le(&[
        &head(32, 0, 7),
        &9u64.to_le_bytes(),
        &1u32.to_le_bytes(),
        &[0; 4],
    ]);
    assert_eq!(to::<shape::Open>().open(9).as_bytes(), expected);
}

#[test]
fn opendir_reply_sets_no_cache_flag() {
    let expected = le(&[&head(32, 0, 7), &9u64.to_le_bytes(), &[0; 8]]);
    assert_eq!(to::<shape::Opendir>().opendir(9).as_bytes(), expected);
}

#[test]
fn data_reply_carries_the_bytes() {
    let reply = ReplyTo::<shape::Data>::new(0, 7, 3).data(b"abc").unwrap();
    assert_eq!(reply.as_bytes(), le(&[&head(19, 0, 7), b"abc"]));
    let reply = ReplyTo::<shape::Data>::new(0, 7, 3).data(b"").unwrap();
    assert_eq!(reply.as_bytes(), head(16, 0, 7));
}

#[test]
fn data_over_the_request_size_refused() {
    let refused = ReplyTo::<shape::Data>::new(0, 7, 3)
        .data(b"abcd")
        .unwrap_err();
    assert_eq!(refused.error, EncodeError::DataTooLong);
    // The reply is still owed, and can be an error.
    assert_eq!(refused.reply.error(Errno::EIO).as_bytes().len(), 16);
    let full = ReplyTo::<shape::Data>::new(0, 7, 1_048_576).data(&vec![0; 1_048_576]);
    assert_eq!(full.unwrap().as_bytes().len(), 16 + 1_048_576);
}

/// Two directory records written by hand from fuse-codec.md 5.1, point 5:
/// 24 + 3 bytes padded to 32, and 24 + 8 bytes, which need no padding.
const TWO_RECORDS: [u8; 64] = [
    0x02, 0x01, 0, 0, 0, 0, 0, 0, // ino 0x0102
    0x11, 0, 0, 0, 0, 0, 0, 0x80, // off 0x8000_0000_0000_0011
    3, 0, 0, 0, // namelen
    4, 0, 0, 0, // type: a directory
    b'a', 0xff, b'c', 0, 0, 0, 0, 0, // name and padding
    0x03, 0, 0, 0, 0, 0, 0, 0, // ino 3
    0x12, 0, 0, 0, 0, 0, 0, 0, // off 0x12
    8, 0, 0, 0, // namelen
    10, 0, 0, 0, // type: a symbolic link
    b'e', b'i', b'g', b'h', b't', b'.', b'.', b'.', // name
];

/// The reply to a READDIR of `size` bytes with the entries of
/// [`TWO_RECORDS`].
fn two_entries(size: u32) -> Result<Reply, Refused<shape::Readdir>> {
    let names = [
        Name::new(b"a\xffc").unwrap(),
        Name::new(b"eight...").unwrap(),
    ];
    let [first, second] = &names;
    let entries = [
        DirEntry {
            ino: 0x0102,
            next: 0x8000_0000_0000_0011,
            kind: Some(Kind::Directory),
            name: first,
        },
        DirEntry {
            ino: 3,
            next: 0x12,
            kind: Some(Kind::Symlink),
            name: second,
        },
    ];
    ReplyTo::new(0, 7, size).directory(entries, Listing::Ended)
}

#[test]
fn directory_reply_layout() {
    for size in [64, 4096] {
        assert_eq!(
            two_entries(size).unwrap().as_bytes(),
            le(&[&head(80, 0, 7), &TWO_RECORDS]),
            "{size}"
        );
    }
}

#[test]
fn directory_reply_writes_unknown_kind_as_zero() {
    let name = Name::new(b"unknown").unwrap();
    let entry = DirEntry {
        ino: 9,
        next: 10,
        kind: None,
        name: &name,
    };
    let reply = ReplyTo::new(0, 7, 64)
        .directory([entry], Listing::Ended)
        .unwrap();
    let expected = le(&[
        &head(48, 0, 7),
        &9u64.to_le_bytes(),
        &10u64.to_le_bytes(),
        &7u32.to_le_bytes(),
        &0u32.to_le_bytes(),
        b"unknown\0",
    ]);
    assert_eq!(reply.as_bytes(), expected);
}

#[test]
fn directory_reply_holds_whole_records_only() {
    for size in [32, 63] {
        assert_eq!(
            two_entries(size).unwrap().as_bytes(),
            le(&[&head(48, 0, 7), &TWO_RECORDS[..32]]),
            "{size}"
        );
    }
}

#[test]
fn a_first_entry_that_does_not_fit_is_not_an_end() {
    // 27 bytes hold the first record without its padding.
    for size in [0, 27, 31] {
        let refused = two_entries(size).unwrap_err();
        assert_eq!(refused.error, EncodeError::DirectoryTooSmall, "{size}");
        assert_eq!(
            refused.reply.error(Errno::EINVAL).as_bytes(),
            head(16, -22, 7)
        );
    }
}

#[test]
fn no_entries_are_an_end_only_when_the_listing_ended() {
    for size in [0, 4096] {
        let to = || ReplyTo::<shape::Readdir>::new(0, 7, size);
        let end = to().directory([], Listing::Ended).unwrap();
        assert_eq!(end.as_bytes(), head(16, 0, 7), "{size}");
        // The core's budget kept the next entry out.
        let refused = to().directory([], Listing::Continues).unwrap_err();
        assert_eq!(refused.error, EncodeError::DirectoryTooSmall, "{size}");
        assert_eq!(refused.reply, to());
    }
}

/// A name of `len` bytes that differ from their neighbours.
fn name_of(len: usize) -> Name {
    let bytes: Vec<u8> = (b'a'..=b'z').cycle().take(len).collect();
    Name::new(&bytes).unwrap()
}

/// The reply to a READDIR of `size` bytes with names of these lengths, the
/// entry at index n being a file with inode number n + 1 and cookie n + 101.
fn named_entries(size: u32, lengths: &[usize]) -> Result<Reply, Refused<shape::Readdir>> {
    let names: Vec<Name> = lengths.iter().map(|&len| name_of(len)).collect();
    let entries = (1..).zip(&names).map(|(ino, name)| DirEntry {
        ino,
        next: ino + 100,
        kind: Some(Kind::File),
        name,
    });
    ReplyTo::new(0, 7, size).directory(entries, Listing::Continues)
}

/// The record of [`named_entries`]' entry `ino` with a name of `len` bytes
/// and `padding` zero bytes after it.
fn named_record(ino: u64, len: usize, padding: usize) -> Vec<u8> {
    le(&[
        &ino.to_le_bytes(),
        &(ino + 100).to_le_bytes(),
        &u32::try_from(len).unwrap().to_le_bytes(),
        &8u32.to_le_bytes(), // type: a regular file
        name_of(len).as_bytes(),
        &vec![0; padding],
    ])
}

#[test]
fn a_later_entry_never_takes_the_place_of_one_that_does_not_fit() {
    // Records of 32, 48 and 32 bytes: the first and third would fill 64.
    let reply = named_entries(64, &[8, 24, 8]).unwrap();
    assert_eq!(
        reply.as_bytes(),
        le(&[&head(48, 0, 7), &named_record(1, 8, 0)])
    );
}

#[test]
fn a_record_is_padded_to_a_multiple_of_8() {
    // By hand: 24 bytes and the name, then the padding to 32 or 40.
    let cases = [
        (1, 7),
        (2, 6),
        (3, 5),
        (4, 4),
        (5, 3),
        (6, 2),
        (7, 1),
        (8, 0),
        (9, 7),
        (10, 6),
        (11, 5),
        (12, 4),
        (13, 3),
        (14, 2),
        (15, 1),
        (16, 0),
    ];
    for (len, padding) in cases {
        let size = if len <= 8 { 32 } else { 40 };
        let reply = named_entries(size, &[len]).unwrap();
        assert_eq!(
            reply.as_bytes(),
            le(&[&head(16 + size, 0, 7), &named_record(1, len, padding)]),
            "{len}"
        );
        let refused = named_entries(size - 1, &[len]).unwrap_err();
        assert_eq!(refused.error, EncodeError::DirectoryTooSmall, "{len}");
    }
}

#[test]
fn a_longest_name_is_one_record_of_280_bytes() {
    let reply = named_entries(280, &[255]).unwrap();
    assert_eq!(
        reply.as_bytes(),
        le(&[&head(296, 0, 7), &named_record(1, 255, 1)])
    );
    let refused = named_entries(279, &[255]).unwrap_err();
    assert_eq!(refused.error, EncodeError::DirectoryTooSmall);
}

#[test]
fn a_directory_reply_fills_the_largest_size() {
    // 3,744 records of 280 bytes and one of 256 are 1,048,576 bytes.
    let mut lengths = vec![255; 3744];
    lengths.extend([232, 1]);
    let reply = named_entries(1_048_576, &lengths).unwrap();
    assert_eq!(reply.as_bytes().len(), 16 + 1_048_576);
    assert_eq!(reply.as_bytes()[..16], head(1_048_592, 0, 7));
    assert!(reply.as_bytes().ends_with(&named_record(3745, 232, 0)));
}

#[test]
fn link_target_caps() {
    assert_eq!(
        to::<shape::Readlink>()
            .readlink(b"../x")
            .unwrap()
            .as_bytes(),
        le(&[&head(20, 0, 7), b"../x"])
    );
    assert_eq!(
        to::<shape::Readlink>()
            .readlink(&[b'a'; 4095])
            .unwrap()
            .as_bytes()
            .len(),
        16 + 4095
    );
    for target in [&[b'a'; 4096][..], b"", b"a\0b"] {
        assert_eq!(
            to::<shape::Readlink>().readlink(target).unwrap_err().error,
            EncodeError::LinkTarget
        );
    }
}

#[test]
fn statfs_reply_layout() {
    let value = StatFs {
        blocks: 1,
        bfree: 2,
        bavail: 3,
        files: 4,
        ffree: 5,
        bsize: 4096,
        frsize: 1024,
    };
    let expected = le(&[
        &head(96, 0, 7),
        &1u64.to_le_bytes(),
        &2u64.to_le_bytes(),
        &3u64.to_le_bytes(),
        &4u64.to_le_bytes(),
        &5u64.to_le_bytes(),
        &4096u32.to_le_bytes(),
        &255u32.to_le_bytes(),
        &1024u32.to_le_bytes(),
        &[0; 28],
    ]);
    assert_eq!(to::<shape::Statfs>().statfs(&value).as_bytes(), expected);
}

#[test]
fn init_reply_splits_flags() {
    let request = InitRequest::seven(46, 131_072, InitFlags::from_bits(u64::MAX));
    let config = InitConfig::new(65_536, 1_048_576, 12, 9, 1_000_000_000).unwrap();
    let (reply, answer) = InitReply::new(0, 7, request).answer(&config);
    assert!(matches!(answer, InitAnswer::Ready(_)));
    let mut expected = le(&[
        &head(80, 0, 7),
        &7u32.to_le_bytes(),
        &46u32.to_le_bytes(),
        &65_536u32.to_le_bytes(),
        &(1u32 << 30).to_le_bytes(), // INIT_EXT
        &12u16.to_le_bytes(),
        &9u16.to_le_bytes(),
        &1_048_576u32.to_le_bytes(),
        &1_000_000_000u32.to_le_bytes(),
        &[0; 4],                    // max_pages, map_alignment
        &(1u32 << 6).to_le_bytes(), // flags2: NO_EXPORT_SUPPORT
    ]);
    expected.resize(80, 0);
    assert_eq!(reply.as_bytes(), expected);
}

#[test]
fn init_major_only_reply_for_a_newer_major() {
    let request = crate::init::decode_init(&8u32.to_le_bytes()).unwrap();
    let config = InitConfig::new(0, 4096, 1, 1, 1).unwrap();
    let (reply, answer) = InitReply::new(0, 7, request).answer(&config);
    assert_eq!(answer, InitAnswer::NewInitAwaited);
    assert_eq!(
        reply.as_bytes(),
        le(&[&head(20, 0, 7), &7u32.to_le_bytes()])
    );
}

#[test]
fn init_refusal_is_eproto() {
    let request = InitRequest::seven(22, 0, InitFlags::from_bits(0));
    let config = InitConfig::new(0, 4096, 1, 1, 1).unwrap();
    let (reply, answer) = InitReply::new(0, 7, request).answer(&config);
    assert!(matches!(answer, InitAnswer::Refused(_)));
    assert_eq!(reply.as_bytes(), head(16, -71, 7));
}

#[test]
fn reply_debug_shows_no_bytes() {
    let reply = ReplyTo::<shape::Readlink>::new(0, 7, 0)
        .readlink(b"secret-target")
        .unwrap();
    let shown = format!("{reply:?}");
    assert!(!shown.contains("115"), "{shown}"); // b's' as a decimal byte
    assert!(!shown.contains("secret"), "{shown}");
    assert!(shown.contains("len: 29"), "{shown}");
}
