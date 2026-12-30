// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Unit tests for the `/dev/fuse` driver's pure value translations.

use core::num::NonZeroU32;

use ironafs_time::WallTime;
use ironafs_vfs::{
    AccessMask, AccessMode, Attributes, ByteRange, Cookie, DirectoryEntry, Displayed, Disposition,
    EntryName, FileSize, Listing as VfsListing, MAX_LISTING_BYTES, Mode, Name, NodeId, NodeKind,
    Open as VfsOpen, OpenFlags, OpenTarget, ShareAccess,
};

use super::{
    BLOCK_UNIT, EntryValues, MIN_LISTING_BUDGET, PREFERRED_IO_SIZE, StatxValues, UNMAPPED_ID,
    access_mask, attributes_to_attr, attributes_to_entry, attributes_to_statx, check_opendir,
    displayed_id, encode_error_to_errno, listing_budget, listing_entries, node_kind, open_request,
    read_range, readdir_request, shown_permissions,
};
use crate::driver::driver_support::make_attrs;
use crate::reply::{
    Attr, DirEntry, EncodeError, Kind, Listing as FuseListing, ReplyTo, Timestamp, shape,
};
use crate::request::{Open as FuseOpen, Read as FuseRead};
use crate::{Errno, MAX_DATA};

#[track_caller]
fn wall(seconds: i64, nanos: u32) -> WallTime {
    WallTime::from_unix(seconds, nanos).unwrap()
}

#[track_caller]
fn name(bytes: &[u8]) -> Name {
    Name::new(bytes).unwrap()
}

#[track_caller]
fn sample_attributes() -> Attributes {
    let mut attrs = make_attrs(NodeId(999), NodeKind::File, 0o1755);
    attrs.size = FileSize::new(513).unwrap();
    attrs.links = 3;
    attrs.accessed = Some(wall(1_700_000_001, 11));
    attrs.modified = wall(1_700_000_002, 22);
    attrs.changed = Some(wall(1_700_000_003, 33));
    attrs.data_version = 7;
    attrs
}

fn sample_read(offset: u64, size: u32) -> FuseRead {
    FuseRead {
        fh: 1,
        offset,
        size,
        lock_owner: None,
        flags: 0,
    }
}

#[track_caller]
fn entry_named(label: &[u8], display: u64, kind: Option<NodeKind>, next: u64) -> DirectoryEntry {
    DirectoryEntry {
        name: EntryName::Name(name(label)),
        display,
        kind,
        next: Cookie(next),
    }
}

#[test]
fn attributes_to_attr_maps_all_fields_and_computes_blocks() {
    let attrs = sample_attributes();
    let converted = attributes_to_attr(42, &attrs).unwrap();
    assert_eq!(
        converted,
        Attr {
            ino: 42,
            size: 513,
            blocks: 2,
            atime: Some(Timestamp::new(1_700_000_001, 11).unwrap()),
            mtime: Timestamp::new(1_700_000_002, 22).unwrap(),
            ctime: Some(Timestamp::new(1_700_000_003, 33).unwrap()),
            kind: Kind::File,
            permissions: 0o1755,
            nlink: 3,
            uid: 1000,
            gid: 100,
            blksize: PREFERRED_IO_SIZE,
        }
    );
    // Block rounding boundaries, including i64::MAX without overflow.
    let max_size = i64::MAX.unsigned_abs();
    for (bytes, expected_blocks) in [
        (0, 0),
        (1, 1),
        (BLOCK_UNIT, 1),
        (BLOCK_UNIT + 1, 2),
        (max_size, max_size.div_ceil(BLOCK_UNIT)),
    ] {
        let mut sized = sample_attributes();
        sized.size = FileSize::new(bytes).unwrap();
        let attr = attributes_to_attr(7, &sized).unwrap();
        assert_eq!(attr.size, bytes, "{bytes}");
        assert_eq!(attr.blocks, expected_blocks, "{bytes}");
    }
    // Encodes cleanly through the codec's GETATTR encoder.
    let reply = ReplyTo::<shape::Attr>::new(0, 1, 0)
        .attr(&converted)
        .unwrap();
    assert_eq!(reply.as_bytes().len(), 120);
}

#[test]
fn attributes_clear_setuid_and_setgid_bits() {
    for (raw, shown) in [
        (0o4755, 0o0755),
        (0o2755, 0o0755),
        (0o6755, 0o0755),
        (0o7777, 0o1777),
        (0o4000, 0),
        (0o2000, 0),
    ] {
        let mode = Mode::new(raw).unwrap();
        assert_eq!(shown_permissions(mode), shown, "{raw:o}");
        let mut attrs = sample_attributes();
        attrs.mode = mode;
        let attr = attributes_to_attr(5, &attrs).unwrap();
        let entry = attributes_to_entry(5, &attrs).unwrap();
        let statx = attributes_to_statx(5, &attrs).unwrap();
        assert_eq!(attr.permissions, shown, "{raw:o}");
        assert_eq!(entry.attr.permissions, shown, "{raw:o}");
        assert_eq!(statx.attr.permissions, shown, "{raw:o}");
    }
}

#[test]
fn attributes_map_non_special_kinds_including_unresolved_mount_point() {
    let cases = [
        (NodeKind::File, Kind::File),
        (NodeKind::Directory, Kind::Directory),
        (NodeKind::SymbolicLink, Kind::Symlink),
        (NodeKind::UnresolvedMountPoint, Kind::Directory),
    ];
    for (source, expected) in cases {
        assert_eq!(node_kind(source), Ok(expected), "{source:?}");
        let mut attrs = sample_attributes();
        attrs.kind = source;
        let attr = attributes_to_attr(9, &attrs).unwrap();
        assert_eq!(attr.kind, expected, "{source:?}");
    }
}

#[test]
fn attributes_refuse_special_node_across_entry_attr_and_statx() {
    assert_eq!(node_kind(NodeKind::Special), Err(Errno::EIO));
    let mut attrs = sample_attributes();
    attrs.kind = NodeKind::Special;
    assert_eq!(attributes_to_attr(9, &attrs), Err(Errno::EIO));
    assert_eq!(attributes_to_entry(9, &attrs), Err(Errno::EIO));
    assert_eq!(attributes_to_statx(9, &attrs), Err(Errno::EIO));
}

#[test]
fn attributes_map_unmapped_owner_and_group_to_reserved_non_root_id() {
    assert_ne!(UNMAPPED_ID, 0);
    assert_eq!(displayed_id(Displayed::Unmapped), UNMAPPED_ID);
    let mapped = Displayed::Posix(NonZeroU32::new(2048).unwrap());
    assert_eq!(displayed_id(mapped), 2048);

    let mut attrs = sample_attributes();
    attrs.owner = Displayed::Unmapped;
    attrs.group = Displayed::Posix(NonZeroU32::new(500).unwrap());
    let attr = attributes_to_attr(11, &attrs).unwrap();
    assert_eq!((attr.uid, attr.gid), (UNMAPPED_ID, 500));

    attrs.owner = Displayed::Posix(NonZeroU32::new(501).unwrap());
    attrs.group = Displayed::Unmapped;
    let attr = attributes_to_attr(11, &attrs).unwrap();
    assert_eq!((attr.uid, attr.gid), (501, UNMAPPED_ID));
}

#[test]
fn attributes_preserve_negative_times_for_statx_and_refuse_fuse_attr() {
    let before_epoch = [
        (
            wall(-1, 500_000_000),
            Timestamp::new(-1, 500_000_000).unwrap(),
        ),
        (
            wall(-2_147_483_648, 0),
            Timestamp::new(-2_147_483_648, 0).unwrap(),
        ),
        (wall(i64::MIN, 0), Timestamp::new(i64::MIN, 0).unwrap()),
    ];
    for (bad, expected_ts) in before_epoch {
        let sample = sample_attributes();
        let accessed = Attributes {
            accessed: Some(bad),
            ..sample.clone()
        };
        let modified = Attributes {
            modified: bad,
            ..sample.clone()
        };
        let changed = Attributes {
            changed: Some(bad),
            ..sample
        };

        let conv_accessed = attributes_to_attr(1, &accessed).unwrap();
        assert_eq!(conv_accessed.atime, Some(expected_ts));
        let conv_modified = attributes_to_attr(1, &modified).unwrap();
        assert_eq!(conv_modified.mtime, expected_ts);
        let conv_changed = attributes_to_attr(1, &changed).unwrap();
        assert_eq!(conv_changed.ctime, Some(expected_ts));

        for attrs in [&accessed, &modified, &changed] {
            let attr = attributes_to_attr(1, attrs).unwrap();
            let entry = attributes_to_entry(1, attrs).unwrap();
            let statx = attributes_to_statx(1, attrs).unwrap();

            let refused_attr = ReplyTo::<shape::Attr>::new(0, 1, 0)
                .attr(&attr)
                .unwrap_err();
            assert_eq!(refused_attr.error, EncodeError::NegativeTimestamp);
            assert_eq!(encode_error_to_errno(refused_attr.error), Errno::EIO);

            let refused_entry = ReplyTo::<shape::Entry>::new(0, 2, 0)
                .entry(entry.node, entry.generation, &entry.attr)
                .unwrap_err();
            assert_eq!(refused_entry.error, EncodeError::NegativeTimestamp);

            let reply = ReplyTo::<shape::Statx>::new(0, 3, 0).statx(&statx.attr, statx.birth);
            assert_eq!(reply.as_bytes().len(), 304);
        }
    }

    // Boundary timestamps at the epoch, 2038, 2106 and i64::MAX succeed.
    let mut bounds = sample_attributes();
    bounds.accessed = Some(WallTime::UNIX_EPOCH);
    bounds.modified = wall(i64::MAX, 999_999_999);
    bounds.changed = Some(wall(4_294_967_295, 0));
    let attr = attributes_to_attr(1, &bounds).unwrap();
    let max_ts = Timestamp::new(i64::MAX, 999_999_999).unwrap();
    assert_eq!(attr.atime, Timestamp::new(0, 0));
    assert_eq!(attr.mtime, max_ts);
    assert_eq!(attr.ctime, Timestamp::new(4_294_967_295, 0));
    assert!(ReplyTo::<shape::Attr>::new(0, 1, 0).attr(&attr).is_ok());
    assert!(
        ReplyTo::<shape::Entry>::new(0, 2, 0)
            .entry(1, 0, &attr)
            .is_ok()
    );
}

#[test]
fn attributes_to_entry_sets_zero_generation_and_assigned_ino() {
    let attrs = sample_attributes();
    let entry = attributes_to_entry(77, &attrs).unwrap();
    assert_eq!(
        entry,
        EntryValues {
            node: 77,
            generation: 0,
            attr: attributes_to_attr(77, &attrs).unwrap(),
        }
    );
    let to = ReplyTo::<shape::Entry>::new(0, 2, 0);
    let reply = to.entry(entry.node, entry.generation, &entry.attr).unwrap();
    assert_eq!(reply.as_bytes().len(), 144);
}

#[test]
fn lookup_and_getattr_substitute_modified_for_each_missing_time() {
    let sample = sample_attributes();
    for (accessed, changed, seconds, nanos) in [
        (
            sample.accessed,
            sample.changed,
            [1_700_000_001u64, 1_700_000_002, 1_700_000_003],
            [11u32, 22, 33],
        ),
        (
            None,
            sample.changed,
            [1_700_000_002, 1_700_000_002, 1_700_000_003],
            [22, 22, 33],
        ),
        (
            sample.accessed,
            None,
            [1_700_000_001, 1_700_000_002, 1_700_000_002],
            [11, 22, 22],
        ),
        (
            None,
            None,
            [1_700_000_002, 1_700_000_002, 1_700_000_002],
            [22, 22, 22],
        ),
    ] {
        let attrs = Attributes {
            accessed,
            changed,
            ..sample.clone()
        };
        let attr = attributes_to_attr(1, &attrs).unwrap();
        let entry = attributes_to_entry(1, &attrs).unwrap();
        let getattr = ReplyTo::<shape::Attr>::new(0, 1, 0).attr(&attr).unwrap();
        let lookup = ReplyTo::<shape::Entry>::new(0, 2, 0)
            .entry(entry.node, entry.generation, &entry.attr)
            .unwrap();
        let expected_seconds = seconds.map(u64::to_le_bytes).concat();
        let expected_nanos = nanos.map(u32::to_le_bytes).concat();
        // The seconds and nanoseconds follow ino, size and blocks in fuse_attr.
        assert_eq!(getattr.as_bytes()[56..80], expected_seconds);
        assert_eq!(getattr.as_bytes()[80..92], expected_nanos);
        assert_eq!(lookup.as_bytes()[80..104], expected_seconds);
        assert_eq!(lookup.as_bytes()[104..116], expected_nanos);
    }
}

#[test]
fn lookup_and_getattr_refuse_pre_epoch_modified_with_each_presence_combination() {
    let sample = sample_attributes();
    for accessed in [sample.accessed, None] {
        for changed in [sample.changed, None] {
            let attrs = Attributes {
                accessed,
                modified: wall(-1, 500_000_000),
                changed,
                ..sample.clone()
            };
            let attr = attributes_to_attr(1, &attrs).unwrap();
            let entry = attributes_to_entry(1, &attrs).unwrap();
            let refused_attr = ReplyTo::<shape::Attr>::new(0, 1, 0)
                .attr(&attr)
                .unwrap_err();
            assert_eq!(refused_attr.error, EncodeError::NegativeTimestamp);
            assert_eq!(refused_attr.reply.error(Errno::EIO).as_bytes().len(), 16);
            let refused_entry = ReplyTo::<shape::Entry>::new(0, 2, 0)
                .entry(entry.node, entry.generation, &entry.attr)
                .unwrap_err();
            assert_eq!(refused_entry.error, EncodeError::NegativeTimestamp);
            assert_eq!(refused_entry.reply.error(Errno::EIO).as_bytes().len(), 16);
        }
    }
}

#[test]
fn attributes_to_statx_preserves_birth_time_absence_and_presence() {
    // Absent creation time stays None and clears STATX_BTIME (never synthesised from modified).
    let absent = sample_attributes();
    let base_attr = attributes_to_attr(12, &absent).unwrap();
    let statx = attributes_to_statx(12, &absent).unwrap();
    assert_eq!(
        statx,
        StatxValues {
            attr: base_attr,
            birth: None,
        }
    );
    let reply = ReplyTo::<shape::Statx>::new(0, 3, 0).statx(&statx.attr, statx.birth);
    let mask = u32::from_le_bytes(reply.as_bytes()[48..52].try_into().unwrap());
    assert_eq!(mask, 0x7ff);

    // Supplied creation time sets birth and STATX_BTIME.
    let mut present = sample_attributes();
    present.created = Some(wall(1_600_000_000, 44));
    let statx = attributes_to_statx(12, &present).unwrap();
    let expected_birth = Timestamp::new(1_600_000_000, 44).unwrap();
    assert_eq!(statx.birth, Some(expected_birth));
    let reply = ReplyTo::<shape::Statx>::new(0, 4, 0).statx(&statx.attr, statx.birth);
    let mask = u32::from_le_bytes(reply.as_bytes()[48..52].try_into().unwrap());
    assert_eq!(mask, 0xfff);

    // Pre-1970 creation time succeeds in STATX directly, while LOOKUP and GETATTR ignore created.
    let mut negative_birth = sample_attributes();
    negative_birth.created = Some(wall(-1, 0));
    let statx = attributes_to_statx(12, &negative_birth).unwrap();
    assert_eq!(statx.birth, Timestamp::new(-1, 0));
    let reply = ReplyTo::<shape::Statx>::new(0, 5, 0).statx(&statx.attr, statx.birth);
    assert_eq!(reply.as_bytes()[48..52], 0xfff_u32.to_le_bytes());
    assert_eq!(
        reply.as_bytes()[128..144],
        [
            0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0, 0, 0, 0, 0, 0, 0, 0
        ]
    );
    let getattr = attributes_to_attr(12, &negative_birth).unwrap();
    assert_eq!(getattr, base_attr);
    assert!(ReplyTo::<shape::Attr>::new(0, 6, 0).attr(&getattr).is_ok());
    let entry = attributes_to_entry(12, &negative_birth).unwrap();
    assert_eq!(entry.attr, base_attr);
    assert!(
        ReplyTo::<shape::Entry>::new(0, 7, 0)
            .entry(entry.node, entry.generation, &entry.attr)
            .is_ok()
    );
}

#[test]
fn open_request_accepts_read_only_flags_including_o_creat_on_existing_node() {
    let expected = VfsOpen {
        target: OpenTarget::Node(NodeId(55)),
        disposition: Disposition::Open,
        access: AccessMode::Read,
        share: ShareAccess::from_bits(ShareAccess::ALL).unwrap(),
        flags: OpenFlags::from_bits(0).unwrap(),
        mode: None,
        stream: None,
    };
    assert_eq!(expected.refusal(), None);

    // O_RDONLY, benign Linux open(2) flags, and O_RDONLY | O_CREAT (fuse-codec.md FM16, Q8).
    for flags in [0o0, 0o4000, 0o1_000_000, 0o2_000_000, 0o100, 0o2_004_100] {
        let req = FuseOpen { flags };
        let got = open_request(NodeId(55), req);
        assert_eq!(got, Ok(expected.clone()), "{flags:o}");
        assert_eq!(check_opendir(req), Ok(()), "{flags:o}");
    }
}

#[test]
fn open_and_opendir_refuse_write_invalid_and_exclusive_create_flags() {
    // Write, truncate, append and tmpfile flags fail with EROFS.
    for flags in [
        0o1,          // O_WRONLY
        0o2,          // O_RDWR
        0o1000,       // O_TRUNC
        0o2000,       // O_APPEND
        0o20_000_000, // __O_TMPFILE
        0o101,        // O_WRONLY | O_CREAT
        0o302,        // O_RDWR | O_CREAT | O_EXCL
        0o1001,       // O_WRONLY | O_TRUNC
    ] {
        let req = FuseOpen { flags };
        let got = open_request(NodeId(1), req);
        assert_eq!(got, Err(Errno::EROFS), "{flags:o}");
        assert_eq!(check_opendir(req), Err(Errno::EROFS), "{flags:o}");
    }

    // Access mode 3 (both O_WRONLY and O_RDWR bits set) is invalid.
    let invalid_acc = FuseOpen { flags: 0o3 };
    assert_eq!(open_request(NodeId(1), invalid_acc), Err(Errno::EINVAL));
    assert_eq!(check_opendir(invalid_acc), Err(Errno::EINVAL));

    // O_RDONLY | O_CREAT | O_EXCL on an existing node fails with EEXIST.
    let excl = FuseOpen { flags: 0o300 };
    assert_eq!(open_request(NodeId(1), excl), Err(Errno::EEXIST));
    assert_eq!(check_opendir(excl), Err(Errno::EEXIST));
}

#[test]
fn access_mask_translates_all_eight_valid_combinations() {
    // Linux: R_OK=4, W_OK=2, X_OK=1. Contract: READ=1, WRITE=2, EXECUTE=4.
    let expected = [
        (0, 0),
        (1, AccessMask::EXECUTE),
        (2, AccessMask::WRITE),
        (3, AccessMask::WRITE | AccessMask::EXECUTE),
        (4, AccessMask::READ),
        (5, AccessMask::READ | AccessMask::EXECUTE),
        (6, AccessMask::READ | AccessMask::WRITE),
        (7, AccessMask::ALL),
    ];
    for (linux_mask, contract_bits) in expected {
        let translated = access_mask(linux_mask).unwrap();
        assert_eq!(translated.bits(), contract_bits, "mask {linux_mask}");
    }
}

#[test]
fn access_mask_refuses_every_unknown_bit() {
    for shift in 3..32 {
        let bit = 1_u32 << shift;
        assert_eq!(access_mask(bit), Err(Errno::EINVAL), "bit {shift}");
        assert_eq!(access_mask(bit | 0x7), Err(Errno::EINVAL), "bit {shift}");
    }
    assert_eq!(access_mask(u32::MAX), Err(Errno::EINVAL));
}

#[test]
fn read_range_enforces_size_and_offset_caps() {
    let max_offset = i64::MAX.unsigned_abs();
    for (offset, size) in [
        (0, 0),
        (0, MAX_DATA),
        (max_offset - 10, 10),
        (max_offset, 0),
    ] {
        let got = read_range(&sample_read(offset, size));
        let expected = ByteRange::new(offset, u64::from(size)).unwrap();
        assert_eq!(got, Ok(expected), "({offset}, {size})");
    }
    for (offset, size) in [
        (0, MAX_DATA + 1),
        (max_offset + 1, 0),
        (max_offset, 1),
        (u64::MAX, 1),
    ] {
        let got = read_range(&sample_read(offset, size));
        assert_eq!(got, Err(Errno::EINVAL), "({offset}, {size})");
    }
}

#[test]
fn listing_budget_applies_floor_and_enforces_cap() {
    for small in [0, 1, 279, 280, MIN_LISTING_BUDGET - 1] {
        let got = listing_budget(small).unwrap().bytes();
        assert_eq!(got, MIN_LISTING_BUDGET, "{small}");
    }
    for exact in [MIN_LISTING_BUDGET, 4096, MAX_LISTING_BYTES] {
        let got = listing_budget(exact).unwrap().bytes();
        assert_eq!(got, exact, "{exact}");
    }
    assert_eq!(listing_budget(MAX_LISTING_BYTES + 1), Err(Errno::EINVAL));
    assert_eq!(listing_budget(u32::MAX), Err(Errno::EINVAL));

    // Cookies use all 64 bits (including values above i64::MAX; fuse-codec.md FM2).
    let high_cookie = (1_u64 << 63) + 17;
    let (cookie, budget) = readdir_request(&sample_read(high_cookie, 100)).unwrap();
    assert_eq!(cookie, Cookie(high_cookie));
    assert_eq!(budget.bytes(), MIN_LISTING_BUDGET);
}

#[test]
fn listing_entries_skips_dot_and_dotdot_and_preserves_order_and_kinds() {
    let vfs_listing = VfsListing::new(
        vec![
            DirectoryEntry {
                name: EntryName::Dot,
                display: 1,
                kind: None,
                next: Cookie(10),
            },
            DirectoryEntry {
                name: EntryName::DotDot,
                display: 1,
                kind: Some(NodeKind::Directory),
                next: Cookie(20),
            },
            entry_named(b"file", 2, Some(NodeKind::File), 30),
            entry_named(b"mnt", 3, Some(NodeKind::UnresolvedMountPoint), 40),
            entry_named(b"link", 4, Some(NodeKind::SymbolicLink), 50),
            entry_named(b"dir", 5, Some(NodeKind::Directory), 60),
        ],
        true,
    )
    .unwrap();

    let (entries, state) = listing_entries(&vfs_listing);
    assert_eq!(state, FuseListing::Ended);
    let expected_names = [name(b"file"), name(b"mnt"), name(b"link"), name(b"dir")];
    let expected = [
        DirEntry {
            ino: 2,
            next: 30,
            kind: Some(Kind::File),
            name: &expected_names[0],
        },
        DirEntry {
            ino: 3,
            next: 40,
            kind: Some(Kind::Directory),
            name: &expected_names[1],
        },
        DirEntry {
            ino: 4,
            next: 50,
            kind: Some(Kind::Symlink),
            name: &expected_names[2],
        },
        DirEntry {
            ino: 5,
            next: 60,
            kind: Some(Kind::Directory),
            name: &expected_names[3],
        },
    ];
    assert_eq!(entries, expected);

    // Encodes cleanly through the codec's READDIR encoder (16 header + 4 * 32 records).
    let to = ReplyTo::<shape::Readdir>::new(0, 5, 4096);
    let reply = to.directory(entries, state).unwrap();
    assert_eq!(reply.as_bytes().len(), 144);

    // A finished listing with only `.` and `..` yields an empty Ended page.
    let dot_only = dot_only_listing(true);
    let (entries, state) = listing_entries(&dot_only);
    assert_eq!(entries, [] as [crate::reply::DirEntry<'_>; 0]);
    assert_eq!(state, FuseListing::Ended);
    let to = ReplyTo::<shape::Readdir>::new(0, 6, 4096);
    let empty_reply = to.directory(entries, state).unwrap();
    assert_eq!(empty_reply.as_bytes().len(), 16);
}

fn dot_only_listing(ended: bool) -> VfsListing {
    VfsListing::new(
        vec![
            DirectoryEntry {
                name: EntryName::Dot,
                display: 1,
                kind: Some(NodeKind::Directory),
                next: Cookie(1),
            },
            DirectoryEntry {
                name: EntryName::DotDot,
                display: 1,
                kind: Some(NodeKind::Directory),
                next: Cookie(2),
            },
        ],
        ended,
    )
    .unwrap()
}

#[test]
fn listing_entries_preserves_state_of_empty_pages() {
    let dot_only_continues = dot_only_listing(false);
    assert_eq!(
        listing_entries(&dot_only_continues),
        (Vec::new(), FuseListing::Continues)
    );

    let empty_continues = VfsListing::new(Vec::new(), false).unwrap();
    assert_eq!(
        listing_entries(&empty_continues),
        (Vec::new(), FuseListing::Continues)
    );

    let empty_ended = VfsListing::new(Vec::new(), true).unwrap();
    assert_eq!(
        listing_entries(&empty_ended),
        (Vec::new(), FuseListing::Ended)
    );
}

#[test]
fn listing_entries_maps_special_and_unknown_kind_to_none() {
    for ended in [false, true] {
        let listing = VfsListing::new(
            vec![
                entry_named(b"ok", 2, Some(NodeKind::File), 10),
                entry_named(b"dev", 3, Some(NodeKind::Special), 20),
                entry_named(b"mystery", 4, None, 30),
            ],
            ended,
        )
        .unwrap();
        let (entries, state) = listing_entries(&listing);
        let expected_state = if ended {
            FuseListing::Ended
        } else {
            FuseListing::Continues
        };
        assert_eq!(state, expected_state, "{ended}");
        let expected_names = [name(b"ok"), name(b"dev"), name(b"mystery")];
        assert_eq!(
            entries,
            [
                DirEntry {
                    ino: 2,
                    next: 10,
                    kind: Some(Kind::File),
                    name: &expected_names[0],
                },
                DirEntry {
                    ino: 3,
                    next: 20,
                    kind: None,
                    name: &expected_names[1],
                },
                DirEntry {
                    ino: 4,
                    next: 30,
                    kind: None,
                    name: &expected_names[2],
                },
            ],
            "{ended}"
        );
    }
}

#[test]
fn encode_errors_map_to_errno() {
    let too_small = encode_error_to_errno(EncodeError::DirectoryTooSmall);
    assert_eq!(too_small, Errno::EINVAL);
    for error in [
        EncodeError::DataTooLong,
        EncodeError::LinkTarget,
        EncodeError::NegativeTimestamp,
    ] {
        let got = encode_error_to_errno(error);
        assert_eq!(got, Errno::EIO, "{error:?}");
    }
}
