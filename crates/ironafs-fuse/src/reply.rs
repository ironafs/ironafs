// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Replies to the kernel, built from typed values (fuse-codec.md 5.1,
//! points 3 and 5, and 5.5).
//!
//! A reply is reachable only through the encoders that keep its rules
//! (5.5, point 11). A [`Session`](crate::session::Session) hands the layer
//! one [`ReplyTo`] for each request that takes a reply, typed by the reply
//! shapes that request allows ([`shape`]), and an [`InitReply`] for INIT,
//! which holds the offer it answers; a request that takes none comes with
//! none. A token cannot be built from a request id, copied or used twice,
//! and its encoders return a [`Reply`], whose bytes only that session's
//! [`finish`](crate::session::Session::finish) hands out.
//!
//! The compiler keeps those rules. A decoded OPEN's reply can be encoded
//! once, as an OPEN reply or an error, and written once:
//!
//! ```
//! use ironafs_fuse::Errno;
//! use ironafs_fuse::request::Request;
//! use ironafs_fuse::session::Session;
//! # use ironafs_fuse::init::InitConfig;
//!
//! # let mut session = Session::new();
//! # let init = [&56u32.to_le_bytes()[..], &26u32.to_le_bytes(), &[0; 32],
//! #     &7u32.to_le_bytes(), &46u32.to_le_bytes(), &[0; 8]].concat();
//! # let (_, Request::Init { reply }) = session.decode(&init)? else { panic!() };
//! # session.finish(reply.answer(&InitConfig::new(0, 4096, 1, 1, 1)?).0)?;
//! let mut bytes = Vec::new();
//! for field in [48u32, 14] {
//!     bytes.extend_from_slice(&field.to_le_bytes()); // len, opcode OPEN
//! }
//! bytes.extend_from_slice(&5u64.to_le_bytes()); // unique
//! bytes.extend_from_slice(&[0; 24]); // nodeid to padding
//! bytes.extend_from_slice(&[0; 8]); // open(2) flags, open_flags
//! let (_, request) = session.decode(&bytes)?;
//! let Request::Open { reply, .. } = request else { panic!("not open") };
//! assert_eq!(session.finish(reply.open(9))?.len(), 32);
//! # let (_, request) = session.decode(&bytes)?;
//! # let Request::Open { reply, .. } = request else { panic!("not open") };
//! # let _ = session.finish(reply.error(Errno::EACCES))?;
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! Requests are decoded only through a session:
//!
//! ```compile_fail,E0603
//! use ironafs_fuse::request::decode;
//! ```
//!
//! A reply token cannot be made from a request id:
//!
//! ```compile_fail,E0624
//! use ironafs_fuse::reply::{ReplyTo, shape};
//! let reply = ReplyTo::<shape::Open>::new(1, 7, 0);
//! ```
//!
//! nor a reply from bytes, nor bytes from a reply without the session:
//!
//! ```compile_fail,E0451
//! use ironafs_fuse::reply::Reply;
//! let reply = Reply { session: 1, unique: 7, negotiated: None, bytes: vec![16, 0, 0, 0] };
//! ```
//!
//! ```compile_fail,E0599
//! # use ironafs_fuse::request::Request;
//! # use ironafs_fuse::session::Session;
//! # let mut session = Session::new();
//! # let (_, request) = session.decode(&[0u8; 48]).unwrap();
//! let Request::Open { reply, .. } = request else { panic!("not open") };
//! let bytes = reply.open(9).as_bytes();
//! ```
//!
//! A READ's token has no OPEN encoder:
//!
//! ```compile_fail,E0599
//! # use ironafs_fuse::request::Request;
//! # use ironafs_fuse::session::Session;
//! # let mut session = Session::new();
//! # let (_, request) = session.decode(&[0u8; 80]).unwrap();
//! let Request::Read { reply, .. } = request else { panic!("not read") };
//! let wrong = reply.open(9);
//! ```
//!
//! An INIT is answered from its own offer, in the one shape its major
//! allows: there is no separate INIT encoder to hand another offer's
//! result, and no major-only reply to call by choice.
//!
//! ```compile_fail,E0599
//! # use ironafs_fuse::request::Request;
//! # use ironafs_fuse::session::Session;
//! # let mut session = Session::new();
//! # let (_, request) = session.decode(&[0u8; 56]).unwrap();
//! let Request::Init { reply } = request else { panic!("not init") };
//! let wrong = reply.offer_major();
//! ```
//!
//! A token is used once, and cannot be copied:
//!
//! ```compile_fail,E0382
//! # use ironafs_fuse::Errno;
//! # use ironafs_fuse::request::Request;
//! # use ironafs_fuse::session::Session;
//! # let mut session = Session::new();
//! # let (_, request) = session.decode(&[0u8; 48]).unwrap();
//! let Request::Open { reply, .. } = request else { panic!("not open") };
//! let first = reply.open(9);
//! let second = reply.error(Errno::EIO);
//! ```
//!
//! ```compile_fail,E0599
//! # use ironafs_fuse::request::Request;
//! # use ironafs_fuse::session::Session;
//! # let mut session = Session::new();
//! # let (_, request) = session.decode(&[0u8; 48]).unwrap();
//! let Request::Open { reply, .. } = request else { panic!("not open") };
//! let copy = reply.clone();
//! ```
//!
//! The encoders write ADR 0004's cache and privilege rules themselves, so
//! no caller can pass a value that breaks them: every entry and attribute
//! timeout is zero (L5, point 1); OPEN replies ask for direct I/O and
//! nothing else, and OPENDIR replies for no caching (L5, points 2 and 3);
//! a node is a directory, a regular file or a symbolic link, never a
//! device, and its set-uid and set-gid bits are cleared (L3, point 2).

use core::fmt;
use core::marker::PhantomData;

use ironafs_vfs::{LinkTarget, Name, WallTime};

use crate::Errno;
use crate::init::{
    InitConfig, InitOutcome, InitRefused, InitRequest, MAJOR, Negotiated, negotiate,
};
use crate::wire::{put_i64, put_u16, put_u32, put_u64};

#[cfg(test)]
mod tests;

/// The size of the reply header.
pub(crate) const HEADER_SIZE: usize = 16;
/// The size of the INIT reply's body at every minor from 7.23.
const INIT_OUT_SIZE: usize = 64;
/// `FOPEN_DIRECT_IO`.
const FOPEN_DIRECT_IO: u32 = 1 << 0;
/// The permission bits a mode may show: the owner, group and other bits
/// and the sticky bit, never set-uid (`0o4000`) or set-gid (`0o2000`).
pub(crate) const SHOWN_PERMISSIONS: u16 = 0o1777;
/// `STATX_BASIC_STATS`: the fields of `stat`.
const STATX_BASIC_STATS: u32 = 0x7ff;
/// `STATX_ATIME`: the access time is supplied.
pub(crate) const STATX_ATIME: u32 = 0x20;
/// `STATX_CTIME`: the change time is supplied.
pub(crate) const STATX_CTIME: u32 = 0x80;
/// `STATX_BTIME`: the birth time is filled.
const STATX_BTIME: u32 = 0x800;
/// The size of STATX's reply body: `fuse_statx_out`.
const STATX_OUT_SIZE: usize = 288;
/// The size of a directory record before its name: `ino`, `off`, `namelen`
/// and `type`.
const DIRENT_HEAD_SIZE: usize = 24;
/// Each directory record is padded to a multiple of this.
const DIRENT_ALIGN: usize = 8;
/// Linux's `NAME_MAX`, reported as `namelen`; [`ironafs_vfs::MAX_NAME_BYTES`].
const NAME_MAX: u32 = 255;

/// The largest record needs this much room in a READDIR reply.
#[cfg(any(test, feature = "direct-mount"))]
pub(crate) const MAX_DIRENT_SIZE: u32 = 280;
#[cfg(any(test, feature = "direct-mount"))]
const _: () = assert!(
    MAX_DIRENT_SIZE as usize
        == (DIRENT_HEAD_SIZE + NAME_MAX as usize).next_multiple_of(DIRENT_ALIGN)
);

const _: () = assert!(NAME_MAX as usize == ironafs_vfs::MAX_NAME_BYTES);

/// The type of a node. AFS has no other kinds, and L3, point 2, forbids
/// showing a device node.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A directory.
    Directory,
    /// A regular file.
    File,
    /// A symbolic link.
    Symlink,
}

impl Kind {
    /// The kind's file type bits in `mode`.
    const fn type_bits(self) -> u16 {
        match self {
            Self::Directory => 0o040_000,
            Self::File => 0o100_000,
            Self::Symlink => 0o120_000,
        }
    }

    /// The kind's `type` in a directory record (fuse-codec.md 5.1, point 5).
    const fn record_type(self) -> u32 {
        match self {
            Self::Directory => 4,
            Self::File => 8,
            Self::Symlink => 10,
        }
    }
}

/// A node's attributes.
///
/// Every reply shows the modification time for an absent access or change
/// time, and STATX's mask says that it is absent (fuse-codec.md 5.5, point 8).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Attr {
    /// The inode number shown.
    pub ino: u64,
    /// The size in bytes.
    pub size: u64,
    /// The size in 512-byte blocks.
    pub blocks: u64,
    /// The last access, if supplied.
    pub atime: Option<WallTime>,
    /// The last change of data.
    pub mtime: WallTime,
    /// The last change of status, if supplied.
    pub ctime: Option<WallTime>,
    /// The node's type.
    pub kind: Kind,
    /// The permission bits. Only the low nine and the sticky bit are
    /// shown.
    pub permissions: u16,
    /// The link count.
    pub nlink: u32,
    /// The owner's user id.
    pub uid: u32,
    /// The owner's group id.
    pub gid: u32,
    /// The preferred I/O size.
    pub blksize: u32,
}

/// A volume's usage, for STATFS.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StatFs {
    /// Total blocks.
    pub blocks: u64,
    /// Free blocks.
    pub bfree: u64,
    /// Blocks free to an unprivileged user.
    pub bavail: u64,
    /// Total file nodes.
    pub files: u64,
    /// Free file nodes.
    pub ffree: u64,
    /// The block size.
    pub bsize: u32,
    /// The fragment size.
    pub frsize: u32,
}

/// One entry of a directory listing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DirEntry<'a> {
    /// The inode number shown.
    pub ino: u64,
    /// The layer's cookie for the position after this entry, sent as the
    /// record's `off`. A later READDIR can carry any entry's cookie as its
    /// offset, not only the last one's of a reply (fuse-codec.md 5.5,
    /// point 12).
    pub next: u64,
    /// The node's type, or `None` when the directory does not give it
    /// (encoded as `0`, unknown; fuse-codec.md 5.5, point 12). A program
    /// may skip a LOOKUP on the strength of a known kind.
    pub kind: Option<Kind>,
    /// The name.
    pub name: &'a Name,
}

/// Whether a directory listing is over after the entries at hand, as the
/// core's `read_directory` reports it (vfs-contract 5.5, point 3).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Listing {
    /// Nothing follows the entries.
    Ended,
    /// More follows. With no entry at all, the next one did not fit the
    /// core's budget.
    Continues,
}

/// Why an encoder refused a value (fuse-codec.md 7, point 4).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EncodeError {
    /// Data over the size the request asks for.
    DataTooLong,
    /// A link target empty, over 4,095 bytes, or holding a NUL.
    LinkTarget,
    /// A listing that has not ended, with no entry that fits the size asked
    /// for.
    DirectoryTooSmall,
    /// A pre-1970 timestamp that `fuse_attr` cannot carry without measurement.
    NegativeTimestamp,
}

impl core::fmt::Display for EncodeError {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        formatter.write_str(match self {
            Self::DataTooLong => "reply data over the read size",
            Self::LinkTarget => "link target empty, over 4,095 bytes or holding a nul",
            Self::DirectoryTooSmall => "the next directory entry does not fit the size asked for",
            Self::NegativeTimestamp => "negative timestamp cannot be encoded in fuse_attr",
        })
    }
}

impl core::error::Error for EncodeError {}

/// One encoded reply. Its bytes reach the device only through
/// [`Session::finish`](crate::session::Session::finish), which checks that
/// the reply belongs to that session and to a request still owed one.
#[derive(PartialEq, Eq)]
pub struct Reply {
    session: u64,
    unique: u64,
    /// For a successful INIT reply, what it settled.
    negotiated: Option<Negotiated>,
    bytes: ReplyBytes,
    directory_entries: usize,
}

#[derive(PartialEq, Eq)]
enum ReplyBytes {
    Terminal([u8; HEADER_SIZE]),
    Payload(Vec<u8>),
}

impl ReplyBytes {
    fn as_slice(&self) -> &[u8] {
        match self {
            Self::Terminal(header) => header,
            Self::Payload(frame) => frame,
        }
    }
}

/// Shows the reply's id and length, never its bytes: they reach the
/// device only through [`Session::finish`](crate::session::Session::finish).
impl fmt::Debug for Reply {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Reply")
            .field("session", &self.session)
            .field("unique", &self.unique)
            .field("negotiated", &self.negotiated)
            .field("len", &self.bytes.as_slice().len())
            .finish_non_exhaustive()
    }
}

impl Reply {
    /// Replaces this unfinished reply with an error for the same request.
    /// Finishing the replacement cannot settle INIT or deliver directory records.
    #[must_use]
    pub fn into_error(self, errno: Errno) -> Self {
        encode_error(self.session, self.unique, errno)
    }

    /// The number of directory records encoded, zero for other replies.
    #[must_use]
    pub const fn directory_entries(&self) -> usize {
        self.directory_entries
    }

    pub(crate) const fn session(&self) -> u64 {
        self.session
    }

    pub(crate) const fn unique(&self) -> u64 {
        self.unique
    }

    pub(crate) const fn negotiated(&self) -> Option<Negotiated> {
        self.negotiated
    }

    pub(crate) fn into_bytes(self) -> Vec<u8> {
        match self.bytes {
            ReplyBytes::Terminal(header) => header.to_vec(),
            ReplyBytes::Payload(frame) => frame,
        }
    }

    /// Uses the serial driver's workspace to submit terminal replies.
    #[cfg(any(test, feature = "direct-mount"))]
    pub(crate) fn with_bytes<T>(
        &self,
        workspace: Option<&mut [u8; HEADER_SIZE]>,
        use_bytes: impl FnOnce(&[u8]) -> T,
    ) -> T {
        if let (ReplyBytes::Terminal(header), Some(workspace)) = (&self.bytes, workspace) {
            *workspace = *header;
            use_bytes(workspace)
        } else {
            use_bytes(self.bytes.as_slice())
        }
    }

    /// The reply's bytes, for the codec's own tests.
    #[cfg(test)]
    pub(crate) fn as_bytes(&self) -> &[u8] {
        self.bytes.as_slice()
    }
}

/// The reply shapes, one marker per kind of request (fuse-codec.md 5.5,
/// point 11). Each is uninhabited: it exists only as [`ReplyTo`]'s type
/// parameter.
pub mod shape {
    /// LOOKUP: an entry.
    #[derive(Debug)]
    pub enum Entry {}
    /// GETATTR: attributes.
    #[derive(Debug)]
    pub enum Attr {}
    /// STATX: extended attributes.
    #[derive(Debug)]
    pub enum Statx {}
    /// OPEN: a file handle with direct I/O.
    #[derive(Debug)]
    pub enum Open {}
    /// OPENDIR: a directory handle with no caching.
    #[derive(Debug)]
    pub enum Opendir {}
    /// READ: data, at most the size asked for.
    #[derive(Debug)]
    pub enum Data {}
    /// READDIR: whole directory records, at most the size asked for.
    #[derive(Debug)]
    pub enum Readdir {}
    /// READLINK: a link target.
    #[derive(Debug)]
    pub enum Readlink {}
    /// STATFS: a volume's usage.
    #[derive(Debug)]
    pub enum Statfs {}
    /// FLUSH, RELEASE, RELEASEDIR, ACCESS and DESTROY: success with no
    /// payload.
    #[derive(Debug)]
    pub enum Empty {}
    /// A request the codec refused, or one the layer does not serve: an
    /// error only.
    #[derive(Debug)]
    pub enum ErrorOnly {}
}

/// The one reply a decoded request takes, in the shapes `S` allows. Only
/// the decoder makes one, it is neither `Clone` nor `Copy`, and every
/// encoder consumes it.
pub struct ReplyTo<S> {
    /// The session that issued it.
    session: u64,
    unique: u64,
    /// For [`shape::Data`] and [`shape::Readdir`], the most bytes the
    /// request asked for.
    limit: u32,
    shape: PhantomData<S>,
}

impl<S> ReplyTo<S> {
    pub(crate) const fn new(session: u64, unique: u64, limit: u32) -> Self {
        Self {
            session,
            unique,
            limit,
            shape: PhantomData,
        }
    }

    /// The request's id, which the reply repeats.
    #[must_use]
    pub const fn unique(&self) -> u64 {
        self.unique
    }

    /// An error reply: the header alone, with the negative error number.
    #[must_use]
    pub fn error(self, errno: Errno) -> Reply {
        encode_error(self.session, self.unique, errno)
    }
}

impl<S> fmt::Debug for ReplyTo<S> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ReplyTo")
            .field("shape", &core::any::type_name::<S>())
            .field("session", &self.session)
            .field("unique", &self.unique)
            .field("limit", &self.limit)
            .finish()
    }
}

impl<S> PartialEq for ReplyTo<S> {
    fn eq(&self, other: &Self) -> bool {
        self.session == other.session && self.unique == other.unique && self.limit == other.limit
    }
}

impl<S> Eq for ReplyTo<S> {}

/// An encoder's refusal, with the reply still owed, so that the layer can
/// answer with an error instead (fuse-codec.md 7, point 4).
#[derive(Debug, PartialEq, Eq)]
pub struct Refused<S> {
    /// Why the value was refused.
    pub error: EncodeError,
    /// The reply, unused.
    pub reply: ReplyTo<S>,
}

fn encode_error(session: u64, unique: u64, errno: Errno) -> Reply {
    // An Errno is positive and small, so the fallback is unreachable.
    let negative = errno.get().checked_neg().unwrap_or(-Errno::EIO.get());
    terminal(session, unique, negative)
}

fn header(len: u32, error: i32, unique: u64) -> [u8; HEADER_SIZE] {
    let mut header = [0; HEADER_SIZE];
    if let Some((length, rest)) = header.split_first_chunk_mut::<4>()
        && let Some((code, id)) = rest.split_first_chunk_mut::<4>()
    {
        *length = len.to_le_bytes();
        *code = error.to_le_bytes();
        id.copy_from_slice(&unique.to_le_bytes());
    }
    header
}

fn terminal(session: u64, unique: u64, error: i32) -> Reply {
    Reply {
        session,
        unique,
        negotiated: None,
        bytes: ReplyBytes::Terminal(header(16, error, unique)),
        directory_entries: 0,
    }
}

/// A reply with this error and the payload `write` appends. `len` is
/// filled in after the payload. Every payload is a fixed size or at most
/// [`MAX_DATA`](crate::MAX_DATA), so the length fits a `u32`; were it not to, the reply
/// would carry `len` zero, which the kernel refuses rather than misreads.
fn encode(
    session: u64,
    unique: u64,
    error: i32,
    payload_size: usize,
    write: impl FnOnce(&mut Vec<u8>),
) -> Reply {
    let mut out = Vec::with_capacity(HEADER_SIZE.saturating_add(payload_size));
    out.extend_from_slice(&header(0, error, unique));
    write(&mut out);
    let len = u32::try_from(out.len()).unwrap_or(0);
    if let Some(field) = out.first_chunk_mut::<4>() {
        *field = len.to_le_bytes();
    }
    Reply {
        session,
        unique,
        negotiated: None,
        bytes: ReplyBytes::Payload(out),
        directory_entries: 0,
    }
}

/// Checked `(seconds, nanoseconds)` pairs for `atime`, `mtime` and `ctime`
/// written into `fuse_attr`, substituting `mtime` for an absent `atime` or
/// `ctime` (fuse-codec.md 5.5, point 8).
fn attr_times(attr: &Attr) -> Result<[(u64, u32); 3], EncodeError> {
    let (atime, ctime) = attr.shown_times();
    let check = |time: WallTime| -> Result<(u64, u32), EncodeError> {
        let seconds = u64::try_from(time.seconds()).map_err(|_| EncodeError::NegativeTimestamp)?;
        Ok((seconds, time.subsec_nanos()))
    };
    Ok([check(atime)?, check(attr.mtime)?, check(ctime)?])
}

/// Appends `fuse_attr` (88 bytes) with already-checked non-negative times.
fn put_attr(out: &mut Vec<u8>, attr: &Attr, times: [(u64, u32); 3]) {
    let [accessed, modified, changed] = times;
    put_u64(out, attr.ino);
    put_u64(out, attr.size);
    put_u64(out, attr.blocks);
    put_u64(out, accessed.0);
    put_u64(out, modified.0);
    put_u64(out, changed.0);
    put_u32(out, accessed.1);
    put_u32(out, modified.1);
    put_u32(out, changed.1);
    put_u32(out, u32::from(attr.mode()));
    put_u32(out, attr.nlink);
    put_u32(out, attr.uid);
    put_u32(out, attr.gid);
    put_u32(out, 0); // rdev: never a device
    put_u32(out, attr.blksize);
    put_u32(out, 0); // flags
}

/// Checks `attr`'s shown times and encodes an ordinary attribute reply,
/// returning the unused token on refusal (fuse-codec.md 5.5, points 8
/// and 11; 7, point 4).
fn attr_reply<S>(
    reply: ReplyTo<S>,
    attr: &Attr,
    payload_size: usize,
    write_prefix: impl FnOnce(&mut Vec<u8>),
) -> Result<Reply, Refused<S>> {
    let times = match attr_times(attr) {
        Ok(times) => times,
        Err(error) => return Err(Refused { error, reply }),
    };
    Ok(encode(
        reply.session,
        reply.unique,
        0,
        payload_size,
        |out| {
            write_prefix(out);
            put_attr(out, attr, times);
        },
    ))
}

impl Attr {
    /// The mode shown: the type bits and the shown permission bits. It
    /// fits 16 bits, as `struct fuse_statx` carries it.
    const fn mode(&self) -> u16 {
        self.kind.type_bits() | (self.permissions & SHOWN_PERMISSIONS)
    }

    /// The access and change times written, the modification time in place
    /// of an absent one.
    fn shown_times(&self) -> (WallTime, WallTime) {
        (
            self.atime.unwrap_or(self.mtime),
            self.ctime.unwrap_or(self.mtime),
        )
    }
}

impl ReplyTo<shape::Entry> {
    /// LOOKUP's reply: the node, its generation and attributes, with both
    /// timeouts zero.
    ///
    /// # Errors
    ///
    /// [`EncodeError::NegativeTimestamp`] if any written time (`atime`,
    /// `mtime` or `ctime`, after substituting `mtime` for an absent `atime`
    /// or `ctime`) is before 1970; the reply token is returned unused.
    pub fn entry(
        self,
        node: u64,
        generation: u64,
        attr: &Attr,
    ) -> Result<Reply, Refused<shape::Entry>> {
        attr_reply(self, attr, 128, |out| {
            put_u64(out, node);
            put_u64(out, generation);
            put_u64(out, 0); // entry_valid
            put_u64(out, 0); // attr_valid
            put_u32(out, 0); // entry_valid_nsec
            put_u32(out, 0); // attr_valid_nsec
        })
    }
}

impl ReplyTo<shape::Attr> {
    /// GETATTR's reply, with the timeout zero.
    ///
    /// # Errors
    ///
    /// [`EncodeError::NegativeTimestamp`] if any written time (`atime`,
    /// `mtime` or `ctime`, after substituting `mtime` for an absent `atime`
    /// or `ctime`) is before 1970; the reply token is returned unused.
    pub fn attr(self, attr: &Attr) -> Result<Reply, Refused<shape::Attr>> {
        attr_reply(self, attr, 104, |out| {
            put_u64(out, 0); // attr_valid
            put_u32(out, 0); // attr_valid_nsec
            put_u32(out, 0); // dummy
        })
    }
}

impl ReplyTo<shape::Statx> {
    /// STATX's reply (fuse-codec.md 5.1, point 5): the basic fields, and
    /// the birth time when there is one (ADR 0004, N47, point 6), with the
    /// timeout zero.
    /// The mask lacks the bit of an absent access or change time. A kernel
    /// passes that field on all the same (12.1, FM21).
    #[must_use]
    pub fn statx(self, attr: &Attr, birth: Option<WallTime>) -> Reply {
        let mut mask = STATX_BASIC_STATS;
        if attr.atime.is_none() {
            mask &= !STATX_ATIME;
        }
        if attr.ctime.is_none() {
            mask &= !STATX_CTIME;
        }
        if birth.is_some() {
            mask |= STATX_BTIME;
        }
        let (atime, ctime) = attr.shown_times();
        encode(self.session, self.unique, 0, STATX_OUT_SIZE, |out| {
            put_u64(out, 0); // attr_valid
            put_u32(out, 0); // attr_valid_nsec
            put_u32(out, 0); // flags
            out.extend_from_slice(&[0; 16]); // spare
            put_u32(out, mask);
            put_u32(out, attr.blksize);
            put_u64(out, 0); // attributes
            put_u32(out, attr.nlink);
            put_u32(out, attr.uid);
            put_u32(out, attr.gid);
            put_u16(out, attr.mode());
            put_u16(out, 0); // spare
            put_u64(out, attr.ino);
            put_u64(out, attr.size);
            put_u64(out, attr.blocks);
            put_u64(out, 0); // attributes_mask
            put_sx_time(out, atime);
            put_sx_time(out, birth.unwrap_or(WallTime::UNIX_EPOCH));
            put_sx_time(out, ctime);
            put_sx_time(out, attr.mtime);
            out.extend_from_slice(&[0; 16]); // rdev and dev: never a device
            out.extend_from_slice(&[0; 112]); // spare
        })
    }
}

/// Appends `struct fuse_sx_time` (16 bytes): signed 64-bit seconds,
/// nanoseconds and a reserved word.
fn put_sx_time(out: &mut Vec<u8>, time: WallTime) {
    put_i64(out, time.seconds());
    put_u32(out, time.subsec_nanos());
    put_u32(out, 0);
}

fn open_reply(session: u64, unique: u64, fh: u64, open_flags: u32) -> Reply {
    encode(session, unique, 0, 16, |out| {
        put_u64(out, fh);
        put_u32(out, open_flags);
        put_u32(out, 0); // padding, or backing_id from 7.40
    })
}

impl ReplyTo<shape::Open> {
    /// OPEN's reply: the handle, with direct I/O and no other open flag.
    #[must_use]
    pub fn open(self, fh: u64) -> Reply {
        open_reply(self.session, self.unique, fh, FOPEN_DIRECT_IO)
    }
}

impl ReplyTo<shape::Opendir> {
    /// OPENDIR's reply: the handle, with no open flag, so the directory is
    /// not cached.
    #[must_use]
    pub fn opendir(self, fh: u64) -> Reply {
        open_reply(self.session, self.unique, fh, 0)
    }
}

impl ReplyTo<shape::Data> {
    /// READ's reply: the data.
    ///
    /// # Errors
    ///
    /// [`EncodeError::DataTooLong`] over the size the request asked for,
    /// which the decoder capped at [`MAX_DATA`](crate::MAX_DATA).
    pub fn data(self, bytes: &[u8]) -> Result<Reply, Refused<shape::Data>> {
        if u32::try_from(bytes.len()).map_or(true, |len| len > self.limit) {
            return Err(Refused {
                error: EncodeError::DataTooLong,
                reply: self,
            });
        }
        Ok(encode(self.session, self.unique, 0, bytes.len(), |out| {
            out.extend_from_slice(bytes);
        }))
    }
}

impl ReplyTo<shape::Readdir> {
    /// Finds the prefix the encoder can carry, leaving the reply token usable.
    ///
    /// # Errors
    ///
    /// Returns `DirectoryTooSmall` if the reply cannot carry its first record
    /// or would be empty with more entries to come.
    pub fn directory_fit(
        &self,
        entries: &[DirEntry<'_>],
        listing: Listing,
    ) -> Result<usize, EncodeError> {
        let mut end = 0;
        let mut count = 0;
        for entry in entries {
            let Some(next) = dirent_end(end, entry.name.as_bytes().len(), self.limit) else {
                break;
            };
            end = next;
            count += 1;
        }
        if count == 0 && (!entries.is_empty() || listing == Listing::Continues) {
            Err(EncodeError::DirectoryTooSmall)
        } else {
            Ok(count)
        }
    }

    /// READDIR's reply: a record for each entry, in order, up to the first
    /// that does not fit the size asked for (fuse-codec.md 5.5, point 12).
    /// `listing` is the core's word on whether more follows. Only a listing
    /// that has ended, with no entries, makes an empty reply, which a program
    /// reads as the end.
    ///
    /// # Errors
    ///
    /// [`EncodeError::DirectoryTooSmall`] if the reply would be empty though
    /// the listing goes on: the first entry does not fit, or there is none
    /// and `listing` is [`Listing::Continues`]. The layer answers
    /// [`Errno::EINVAL`].
    pub fn directory<'a>(
        self,
        entries: impl IntoIterator<Item = DirEntry<'a>>,
        listing: Listing,
    ) -> Result<Reply, Refused<shape::Readdir>> {
        let mut records = Vec::new();
        let mut rest = listing;
        let mut count = 0;
        for entry in entries {
            if !put_dirent(&mut records, &entry, self.limit) {
                rest = Listing::Continues;
                break;
            }
            // Each counted entry occupies at least a record header in the bounded buffer.
            count += 1;
        }
        if records.is_empty() && rest == Listing::Continues {
            return Err(Refused {
                error: EncodeError::DirectoryTooSmall,
                reply: self,
            });
        }
        let mut reply = encode(self.session, self.unique, 0, records.len(), |out| {
            out.extend_from_slice(&records);
        });
        reply.directory_entries = count;
        Ok(reply)
    }
}

/// Appends an entry's record, zero-padded, if `out` then holds at most
/// `limit` bytes. Otherwise it leaves `out` alone and returns `false`.
fn put_dirent(out: &mut Vec<u8>, entry: &DirEntry<'_>, limit: u32) -> bool {
    let name = entry.name.as_bytes();
    let end = dirent_end(out.len(), name.len(), limit);
    let (Some(end), Ok(namelen)) = (end, u32::try_from(name.len())) else {
        return false;
    };
    put_u64(out, entry.ino);
    put_u64(out, entry.next);
    put_u32(out, namelen);
    put_u32(out, entry.kind.map_or(0, Kind::record_type));
    out.extend_from_slice(name);
    out.resize(end, 0);
    true
}

fn dirent_end(start: usize, name_len: usize, limit: u32) -> Option<usize> {
    DIRENT_HEAD_SIZE
        .checked_add(name_len)?
        .checked_next_multiple_of(DIRENT_ALIGN)?
        .checked_add(start)
        .filter(|end| u32::try_from(*end).is_ok_and(|end| end <= limit))
}

impl ReplyTo<shape::Readlink> {
    /// READLINK's reply: the target's bytes, with no NUL.
    ///
    /// # Errors
    ///
    /// [`EncodeError::LinkTarget`] for an empty target, one over 4,095
    /// bytes, or one holding a NUL.
    pub fn readlink(self, target: &[u8]) -> Result<Reply, Refused<shape::Readlink>> {
        if LinkTarget::check(target).is_err() {
            return Err(Refused {
                error: EncodeError::LinkTarget,
                reply: self,
            });
        }
        Ok(encode(self.session, self.unique, 0, target.len(), |out| {
            out.extend_from_slice(target);
        }))
    }
}

impl ReplyTo<shape::Statfs> {
    /// STATFS's reply, with `namelen` 255.
    #[must_use]
    pub fn statfs(self, value: &StatFs) -> Reply {
        encode(self.session, self.unique, 0, 80, |out| {
            put_u64(out, value.blocks);
            put_u64(out, value.bfree);
            put_u64(out, value.bavail);
            put_u64(out, value.files);
            put_u64(out, value.ffree);
            put_u32(out, value.bsize);
            put_u32(out, NAME_MAX);
            put_u32(out, value.frsize);
            put_u32(out, 0); // padding
            out.extend_from_slice(&[0; 24]); // spare
        })
    }
}

impl ReplyTo<shape::Empty> {
    /// A success reply with no payload.
    #[must_use]
    pub fn ok(self) -> Reply {
        terminal(self.session, self.unique, 0)
    }
}

/// The reply to INIT: it holds the offer its request carried, and answers
/// it in the one shape the received major allows (fuse-codec.md 5.3,
/// point 1; 5.5, point 11).
#[derive(Debug, PartialEq, Eq)]
pub struct InitReply {
    session: u64,
    unique: u64,
    request: InitRequest,
}

/// What an INIT reply did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InitAnswer {
    /// The protocol is settled; once the reply is finished, the session
    /// decodes at this minor.
    Ready(Negotiated),
    /// The kernel offered a newer major: the reply carried major 7 alone,
    /// and the kernel sends a new INIT.
    NewInitAwaited,
    /// The offer was refused with `EPROTO`; the layer ends the connection.
    Refused(InitRefused),
}

impl InitReply {
    pub(crate) const fn new(session: u64, unique: u64, request: InitRequest) -> Self {
        Self {
            session,
            unique,
            request,
        }
    }

    /// The kernel's checked offer.
    #[must_use]
    pub const fn request(&self) -> &InitRequest {
        &self.request
    }

    /// Negotiates with this request's offer and the layer's choices, and
    /// encodes the one reply that result allows: the INIT reply, the
    /// major-only reply, or `EPROTO`.
    #[must_use]
    pub fn answer(self, config: &InitConfig) -> (Reply, InitAnswer) {
        match negotiate(&self.request, config) {
            Ok(InitOutcome::Ready(negotiated)) => {
                let mut reply = encode(self.session, self.unique, 0, INIT_OUT_SIZE, |out| {
                    let start = out.len();
                    put_u32(out, MAJOR);
                    put_u32(out, negotiated.minor());
                    put_u32(out, negotiated.max_readahead);
                    put_u32(out, negotiated.flags().low());
                    put_u16(out, negotiated.max_background);
                    put_u16(out, negotiated.congestion_threshold);
                    put_u32(out, negotiated.max_write);
                    put_u32(out, negotiated.time_gran);
                    put_u16(out, 0); // max_pages: FUSE_MAX_PAGES is not selected
                    put_u16(out, 0); // map_alignment
                    put_u32(out, negotiated.flags().high());
                    // max_stack_depth, request_timeout and the unused words.
                    out.resize(start.saturating_add(INIT_OUT_SIZE), 0);
                });
                reply.negotiated = Some(negotiated);
                (reply, InitAnswer::Ready(negotiated))
            }
            Ok(InitOutcome::OfferMajor) => (
                encode(self.session, self.unique, 0, 4, |out| put_u32(out, MAJOR)),
                InitAnswer::NewInitAwaited,
            ),
            Err(refused) => (
                ReplyTo::<shape::ErrorOnly>::new(self.session, self.unique, 0).error(Errno::EPROTO),
                InitAnswer::Refused(refused),
            ),
        }
    }
}
