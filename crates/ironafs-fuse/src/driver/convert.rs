// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Pure translation between the FUSE codec's values and the `ironafs-vfs`
//! contract's (`docs/specs/fuse-codec.md`, `docs/specs/vfs-contract.md`,
//! ADR 0004 L1 to L5 and L30 to L32).
//!
//! No I/O, no clock, no locks and no `unsafe`. Every value from the kernel
//! or the core is treated as untrusted input: out-of-range values fail
//! explicitly and never turn into made-up attributes, clamped times or
//! shortened listings (ADR 0004, L1, point 2; C46, point 4).

use ironafs_vfs::{
    AccessMask, AccessMode, Attributes, ByteRange, Cookie, Displayed, Disposition,
    ENTRY_FIXED_BYTES, EntryName, FsStatistics, Listing as VfsListing, ListingBudget,
    MAX_NAME_BYTES, Mode, NodeId, NodeKind, Open as VfsOpen, OpenFlags, OpenTarget, ShareAccess,
    VfsError,
};

use crate::reply::{Attr, DirEntry, EncodeError, Kind, Listing as FuseListing, StatFs, Timestamp};
use crate::{Errno, errno, request};

#[cfg(test)]
mod tests;

/// The reserved Linux uid and gid shown for [`Displayed::Unmapped`]
/// (`nobody` / `nogroup`): never `0` (ADR 0004, L30, points 2 and 4; L31,
/// point 3).
pub const UNMAPPED_ID: u32 = 65_534;

/// The POSIX `st_blocks` unit in bytes (`Attr::blocks`).
pub const BLOCK_UNIT: u64 = 512;

/// The preferred I/O size reported in `Attr::blksize`.
pub const PREFERRED_IO_SIZE: u32 = 4096;

/// Permission bits a POSIX layer may show: owner, group, other and sticky,
/// with set-uid (`0o4000`) and set-gid (`0o2000`) cleared (ADR 0004, L3,
/// point 2; fuse-codec.md 5.5, point 8).
const SHOWN_PERMISSIONS: u16 = 0o1777;

const ENTRY_FIXED_U32: u32 = 24;
const MAX_NAME_U32: u32 = 255;

const _: () = assert!(ENTRY_FIXED_U32 as usize == ENTRY_FIXED_BYTES);
const _: () = assert!(MAX_NAME_U32 as usize == MAX_NAME_BYTES);

/// Counted bytes of `.` or `..` under `DirectoryEntry::counted_bytes`
/// (`24 + 4 = 28`).
const DOT_COUNTED_BYTES: u32 = ENTRY_FIXED_U32 + 4;

/// Counted bytes of a longest [`Name`](ironafs_vfs::Name) (255 bytes)
/// under `DirectoryEntry::counted_bytes` (`24 + 256 = 280`;
/// vfs-contract.md 5.5, point 3).
const MAX_ENTRY_COUNTED_BYTES: u32 = ENTRY_FIXED_U32 + MAX_NAME_U32.next_multiple_of(4);

/// Minimum [`ListingBudget`] passed to `Core::read_directory`: room for
/// `.`, `..` and one maximum-length entry (`28 + 28 + 280 = 336` bytes),
/// above the contract's 280-byte floor (vfs-contract.md 5.5, point 3).
pub const MIN_LISTING_BUDGET: u32 = 2 * DOT_COUNTED_BYTES + MAX_ENTRY_COUNTED_BYTES;

const _: () = assert!(MIN_LISTING_BUDGET == 336);

// Linux `access(2)` mask bits, identical across x86-64 and AArch64.
const LINUX_X_OK: u32 = 1;
const LINUX_W_OK: u32 = 2;
const LINUX_R_OK: u32 = 4;
const LINUX_ACCESS_ALL: u32 = LINUX_R_OK | LINUX_W_OK | LINUX_X_OK;

// Linux `open(2)` access-mode and mutation bits from `asm-generic/fcntl.h`,
// identical across x86-64 and AArch64. Flags whose bit positions differ
// between x86-64 and AArch64 (`O_DIRECTORY`, `O_NOFOLLOW`, `O_DIRECT`,
// `O_LARGEFILE`) are not inspected here.
const LINUX_O_ACCMODE: u32 = 0o3;
const LINUX_O_RDONLY: u32 = 0o0;
const LINUX_O_WRONLY: u32 = 0o1;
const LINUX_O_RDWR: u32 = 0o2;
const LINUX_O_CREAT: u32 = 0o100;
const LINUX_O_EXCL: u32 = 0o200;
const LINUX_O_TRUNC: u32 = 0o1000;
const LINUX_O_APPEND: u32 = 0o2000;
const LINUX_O_TMPFILE: u32 = 0o20_000_000;

/// Values for a FUSE LOOKUP reply (`ReplyTo<shape::Entry>::entry`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EntryValues {
    /// The node id assigned by the layer's node table.
    pub node: u64,
    /// The generation number: `0`, since node ids are never reused.
    pub generation: u64,
    /// The node's attributes.
    pub attr: Attr,
}

/// Values for a FUSE STATX reply (`ReplyTo<shape::Statx>::statx`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StatxValues {
    /// The basic attributes.
    pub attr: Attr,
    /// The birth time, present only when the server supplied one (ADR 0004,
    /// N47, point 6; fuse-codec.md 5.4, point 10; 5.5, point 8).
    pub birth: Option<Timestamp>,
}

/// Maps a contract error to its Linux error number through the crate's one
/// error table (vfs-contract.md 5.12, point 2; fuse-codec.md 5.7).
#[must_use]
pub const fn vfs_error_to_errno(error: VfsError) -> Errno {
    errno::for_error(error)
}

/// Maps a codec encoder refusal to the Linux error number the layer
/// answers with (fuse-codec.md 7, point 4; 5.5, point 12).
#[must_use]
pub const fn encode_error_to_errno(error: EncodeError) -> Errno {
    match error {
        EncodeError::DirectoryTooSmall => Errno::EINVAL,
        EncodeError::DataTooLong | EncodeError::LinkTarget => errno::for_error(VfsError::Protocol),
    }
}

/// Maps a contract [`NodeKind`] to the codec's [`Kind`].
///
/// An [`NodeKind::UnresolvedMountPoint`] appears as a directory (ADR 0004,
/// L32, point 1). A [`NodeKind::Special`] node is never presented (ADR 0004,
/// L3, point 2; L1, point 2; fuse-codec.md 5.5, point 8).
///
/// # Errors
///
/// [`Errno::EIO`] (`VfsError::Protocol`) for [`NodeKind::Special`].
pub const fn node_kind(kind: NodeKind) -> Result<Kind, Errno> {
    match kind {
        NodeKind::File => Ok(Kind::File),
        NodeKind::Directory | NodeKind::UnresolvedMountPoint => Ok(Kind::Directory),
        NodeKind::SymbolicLink => Ok(Kind::Symlink),
        NodeKind::Special => Err(errno::for_error(VfsError::Protocol)),
    }
}

/// Maps a contract [`Displayed`] owner or group to its Linux uid or gid:
/// never `0` (ADR 0004, L30, points 2 and 4; L31, point 3).
#[must_use]
pub const fn displayed_id(id: Displayed) -> u32 {
    match id {
        Displayed::Posix(value) => value.get(),
        Displayed::Unmapped => UNMAPPED_ID,
    }
}

/// The permission bits shown for `mode`, with set-uid and set-gid cleared
/// (ADR 0004, L3, point 2; fuse-codec.md 5.5, point 8).
#[must_use]
pub const fn shown_permissions(mode: Mode) -> u16 {
    mode.bits() & SHOWN_PERMISSIONS
}

/// Converts a signed wall time's components into the codec's [`Timestamp`],
/// refusing pre-1970 or out-of-range values rather than clamping them to
/// zero (ADR 0004, L1, point 2; vfs-contract.md 5.12, point 5;
/// fuse-codec.md 5.5, point 8).
fn wall_time_to_timestamp(seconds: i64, nanos: u32) -> Result<Timestamp, Errno> {
    let seconds = u64::try_from(seconds).map_err(|_| errno::for_error(VfsError::Protocol))?;
    Timestamp::new(seconds, nanos).ok_or_else(|| errno::for_error(VfsError::Protocol))
}

/// Translates contract [`Attributes`] into the codec's [`Attr`] for
/// GETATTR or LOOKUP, under the layer's assigned `ino`.
///
/// # Errors
///
/// [`Errno::EIO`] if [`Attributes::kind`] is [`NodeKind::Special`] (ADR
/// 0004, L3, point 2), or if `accessed`, `modified` or `changed` is before
/// the Unix epoch or outside the codec's timestamp range (ADR 0004, L1,
/// point 2; fuse-codec.md 5.5, point 8).
pub fn attributes_to_attr(ino: u64, attributes: &Attributes) -> Result<Attr, Errno> {
    let kind = node_kind(attributes.kind)?;
    let atime = wall_time_to_timestamp(
        attributes.accessed.seconds(),
        attributes.accessed.subsec_nanos(),
    )?;
    let mtime = wall_time_to_timestamp(
        attributes.modified.seconds(),
        attributes.modified.subsec_nanos(),
    )?;
    let ctime = wall_time_to_timestamp(
        attributes.changed.seconds(),
        attributes.changed.subsec_nanos(),
    )?;
    let size = attributes.size.bytes();
    Ok(Attr {
        ino,
        size,
        blocks: size.div_ceil(BLOCK_UNIT),
        atime,
        mtime,
        ctime,
        kind,
        permissions: shown_permissions(attributes.mode),
        nlink: attributes.links,
        uid: displayed_id(attributes.owner),
        gid: displayed_id(attributes.group),
        blksize: PREFERRED_IO_SIZE,
    })
}

/// Translates contract [`Attributes`] into LOOKUP reply values with
/// `generation = 0` and `node = ino`.
///
/// # Errors
///
/// As [`attributes_to_attr`].
pub fn attributes_to_entry(ino: u64, attributes: &Attributes) -> Result<EntryValues, Errno> {
    Ok(EntryValues {
        node: ino,
        generation: 0,
        attr: attributes_to_attr(ino, attributes)?,
    })
}

/// Translates contract [`Attributes`] into STATX reply values.
///
/// `birth` is `Some` only when [`Attributes::created`] is `Some`: the
/// Linux layer clears `STATX_BTIME` when the server supplied no creation
/// time rather than synthesising one from `modified` (ADR 0004, N47,
/// point 6; fuse-codec.md 5.4, point 10; 5.5, point 8).
///
/// # Errors
///
/// As [`attributes_to_attr`], and [`Errno::EIO`] if [`Attributes::created`]
/// is `Some` with a timestamp outside the codec's range.
pub fn attributes_to_statx(ino: u64, attributes: &Attributes) -> Result<StatxValues, Errno> {
    let attr = attributes_to_attr(ino, attributes)?;
    let birth = match attributes.created {
        Some(time) => Some(wall_time_to_timestamp(time.seconds(), time.subsec_nanos())?),
        None => None,
    };
    Ok(StatxValues { attr, birth })
}

/// Checks Linux `open(2)` flags for a read-only mount's OPEN or OPENDIR on
/// an existing node.
///
/// `O_RDONLY | O_CREAT` (without `O_EXCL`) is accepted because the kernel
/// sends OPEN, not CREATE, when `open(path, O_RDONLY | O_CREAT)` finds an
/// existing file (fuse-codec.md 12.1, FM16; section 13, Q8).
fn check_read_only_open_flags(flags: u32) -> Result<(), Errno> {
    match flags & LINUX_O_ACCMODE {
        LINUX_O_RDONLY => {}
        LINUX_O_WRONLY | LINUX_O_RDWR => return Err(errno::for_error(VfsError::ReadOnly)),
        _ => return Err(errno::for_error(VfsError::OutOfRange)),
    }
    if flags & (LINUX_O_TRUNC | LINUX_O_APPEND | LINUX_O_TMPFILE) != 0 {
        return Err(errno::for_error(VfsError::ReadOnly));
    }
    if flags & LINUX_O_CREAT != 0 && flags & LINUX_O_EXCL != 0 {
        return Err(errno::for_error(VfsError::Exists));
    }
    Ok(())
}

/// Translates a FUSE OPEN request on a read-only mount into a contract
/// [`Open`](VfsOpen) by node (vfs-contract.md 5.4, point 6; ADR 0004,
/// L32, point 6; fuse-codec.md 12.1, FM16; section 13, Q8).
///
/// # Errors
///
/// - [`Errno::EROFS`] if `open.flags` requests writing, truncation,
///   appending or an unnamed temporary file (`O_WRONLY`, `O_RDWR`,
///   `O_TRUNC`, `O_APPEND`, `__O_TMPFILE`);
/// - [`Errno::EINVAL`] if the two-bit access mode is `3` (neither
///   `O_RDONLY`, `O_WRONLY` nor `O_RDWR`);
/// - [`Errno::EEXIST`] if both `O_CREAT` and `O_EXCL` are set on an
///   existing node.
pub fn open_request(node: NodeId, open: request::Open) -> Result<VfsOpen, Errno> {
    check_read_only_open_flags(open.flags)?;
    let share = ShareAccess::from_bits(ShareAccess::ALL).map_err(errno::for_error)?;
    let flags = OpenFlags::from_bits(0).map_err(errno::for_error)?;
    Ok(VfsOpen {
        target: OpenTarget::Node(node),
        disposition: Disposition::Open,
        access: AccessMode::Read,
        share,
        flags,
        mode: None,
        stream: None,
    })
}

/// Checks a FUSE OPENDIR request's `open(2)` flags on a read-only mount.
///
/// # Errors
///
/// As [`open_request`].
pub fn check_opendir(open: request::Open) -> Result<(), Errno> {
    check_read_only_open_flags(open.flags)
}

/// Translates a Linux `access(2)` mask (`R_OK = 4`, `W_OK = 2`,
/// `X_OK = 1`, `F_OK = 0`) into a contract [`AccessMask`] (`READ = 1`,
/// `WRITE = 2`, `EXECUTE = 4`) (vfs-contract.md 5.2, point 8; 5.4;
/// ADR 0004, L1, point 1).
///
/// # Errors
///
/// [`Errno::EINVAL`] if `mask` carries any bit outside `R_OK | W_OK | X_OK`.
pub fn access_mask(mask: u32) -> Result<AccessMask, Errno> {
    if mask & !LINUX_ACCESS_ALL != 0 {
        return Err(errno::for_error(VfsError::OutOfRange));
    }
    let mut bits = 0_u32;
    if mask & LINUX_R_OK != 0 {
        bits |= AccessMask::READ;
    }
    if mask & LINUX_W_OK != 0 {
        bits |= AccessMask::WRITE;
    }
    if mask & LINUX_X_OK != 0 {
        bits |= AccessMask::EXECUTE;
    }
    AccessMask::from_bits(bits).map_err(errno::for_error)
}

/// Translates a FUSE READ request's offset and size into a contract
/// [`ByteRange`] (vfs-contract.md 5.2, points 3 and 4; fuse-codec.md 5.2).
///
/// # Errors
///
/// [`Errno::EINVAL`] if `read.size` exceeds the 1 MiB cap or if
/// `read.offset + read.size` overflows or exceeds `i64::MAX`.
pub fn read_range(read: &request::Read) -> Result<ByteRange, Errno> {
    ByteRange::new(read.offset, u64::from(read.size)).map_err(errno::for_error)
}

/// Translates a FUSE READDIR request's byte size into a contract
/// [`ListingBudget`], raising values below [`MIN_LISTING_BUDGET`] (`336`)
/// so a page can hold `.`, `..` and one longest entry (vfs-contract.md
/// 5.5, point 3; fuse-codec.md 5.2).
///
/// # Errors
///
/// [`Errno::EINVAL`] if `size` exceeds `MAX_LISTING_BYTES` (1 MiB).
pub fn listing_budget(size: u32) -> Result<ListingBudget, Errno> {
    ListingBudget::new(u64::from(size.max(MIN_LISTING_BUDGET))).map_err(errno::for_error)
}

/// Translates a FUSE READDIR request into its continuation [`Cookie`] and
/// [`ListingBudget`].
///
/// # Errors
///
/// As [`listing_budget`].
pub fn readdir_request(read: &request::Read) -> Result<(Cookie, ListingBudget), Errno> {
    Ok((Cookie(read.offset), listing_budget(read.size)?))
}

/// Translates a contract [`Listing`](VfsListing) page into codec
/// [`DirEntry`] records and the codec's end-of-listing state
/// (vfs-contract.md 5.5, points 3 and 9; 5.12, point 5; fuse-codec.md 5.5,
/// point 12; ADR 0004, L1, point 2; L3, point 2; L32, point 1).
///
/// `.` and `..` are left out before inspecting entry kinds (fuse-codec.md
/// 5.5, point 12; 12.1, FM7). Every remaining entry must carry a
/// non-special kind, because the codec never writes type `0` and the layer
/// never invents a kind or omits a real entry.
///
/// # Errors
///
/// - [`Errno::EIO`] if any non-dot entry has `kind: None` or
///   `kind: Some(NodeKind::Special)`;
/// - [`Errno::EINVAL`] if filtering `.` and `..` leaves no entries on a
///   page whose listing has not ended, which would otherwise look like the
///   end of the directory.
pub fn listing_entries(listing: &VfsListing) -> Result<(Vec<DirEntry<'_>>, FuseListing), Errno> {
    let mut entries = Vec::new();
    for entry in listing.entries() {
        let EntryName::Name(name) = &entry.name else {
            continue;
        };
        let kind = entry
            .kind
            .ok_or_else(|| errno::for_error(VfsError::Protocol))
            .and_then(node_kind)?;
        entries.push(DirEntry {
            ino: entry.display,
            next: entry.next.0,
            kind,
            name,
        });
    }
    if entries.is_empty() && !listing.ended() {
        return Err(errno::for_error(VfsError::OutOfRange));
    }
    let state = if listing.ended() {
        FuseListing::Ended
    } else {
        FuseListing::Continues
    };
    Ok((entries, state))
}

/// Translates contract [`FsStatistics`] into the codec's [`StatFs`]
/// (vfs-contract.md 5.7, point 3; fuse-codec.md 5.5, point 8; ADR 0004,
/// L1, point 2).
///
/// # Errors
///
/// [`Errno::EIO`] (`VfsError::Protocol`) if `stats.block_size` is `0` or
/// `stats.name_bytes` does not match `MAX_NAME_BYTES` (255), which the
/// codec writes as `namelen`.
pub fn statistics_to_statfs(stats: &FsStatistics) -> Result<StatFs, Errno> {
    if stats.block_size == 0 || usize::try_from(stats.name_bytes).ok() != Some(MAX_NAME_BYTES) {
        return Err(errno::for_error(VfsError::Protocol));
    }
    Ok(StatFs {
        blocks: stats.total_blocks,
        bfree: stats.free_blocks,
        bavail: stats.available_blocks,
        files: stats.total_files,
        ffree: stats.free_files,
        bsize: stats.block_size,
        frsize: stats.block_size,
    })
}
