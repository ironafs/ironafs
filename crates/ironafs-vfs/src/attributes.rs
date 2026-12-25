// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the core reports about a node and about a file system (ADR 0004,
//! C7, point 1; the contract specification, 5.7, points 1 and 3).
//!
//! The core fills these values and a layer shows them. Every field comes
//! from the core's state: one the core cannot fill fails the operation, and
//! none has a default here to fall back on (5.6, point 7; C46, point 4).
//! The field list of [`Attributes`] is the contract specification's, which
//! leaves it open until the file service's specification fixes it (5.7,
//! point 1).

use core::num::NonZeroU32;

use ironafs_time::WallTime;

use crate::range::MAX_OFFSET;
use crate::{Extensions, NodeId, VfsError};

#[cfg(test)]
mod tests;

/// The permission and set-id bits of a node: the only mode bits that cross
/// the contract (the contract specification, 5.2, point 7).
///
/// [`Mode::new`] is its one constructor, so no value holds a file-type bit
/// or any other bit above `0o7777`. What a layer shows never includes a
/// set-id bit (L3, point 2): that is each layer's mapping, not this type's.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Mode(u16);

impl Mode {
    /// Every bit a mode may hold: the nine permission bits, the sticky bit
    /// and the two set-id bits.
    pub const ALL: u32 = 0o7777;

    /// The mode with these bits.
    ///
    /// # Errors
    ///
    /// [`VfsError::OutOfRange`] if `bits` holds a bit outside
    /// [`Mode::ALL`]: the value is refused whole, and no bit of it is
    /// ignored (5.2, point 7).
    pub fn new(bits: u32) -> Result<Self, VfsError> {
        if bits & !Self::ALL != 0 {
            return Err(VfsError::OutOfRange);
        }
        u16::try_from(bits)
            .map(Self)
            .map_err(|_| VfsError::OutOfRange)
    }

    /// The mode's bits, at most [`Mode::ALL`].
    #[must_use]
    pub const fn bits(self) -> u16 {
        self.0
    }
}

/// A node's size in bytes, at most `i64::MAX` (the contract specification,
/// 5.2, point 4).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FileSize(u64);

impl FileSize {
    /// The size a server gave for a node.
    ///
    /// # Errors
    ///
    /// [`VfsError::Protocol`] if `bytes` is over `i64::MAX`: a value from
    /// the server that the contract cannot carry fails the operation
    /// (5.12, point 5).
    pub const fn new(bytes: u64) -> Result<Self, VfsError> {
        if bytes > MAX_OFFSET {
            return Err(VfsError::Protocol);
        }
        Ok(Self(bytes))
    }

    /// The size, in bytes.
    #[must_use]
    pub const fn bytes(self) -> u64 {
        self.0
    }
}

/// What kind of node an entry is (the contract specification, 5.7,
/// point 1).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum NodeKind {
    /// A regular file.
    File,
    /// A directory. A mount point the core has crossed appears as one
    /// (L32, point 1).
    Directory,
    /// A symbolic link.
    SymbolicLink,
    /// A mount point the core has not resolved yet.
    UnresolvedMountPoint,
    /// Anything else a server names. No layer presents it as a device
    /// node (L3, point 2).
    Special,
}

/// The owner or the group a layer shows for a node. It is display only
/// and grants nothing (L30, points 1 and 4).
///
/// A native id comes only from an explicit per-cell rule; everything else
/// is unmapped, and the layer shows its platform's reserved unmapped id
/// for it (L31, points 2 and 3). The Windows form of a mapped id comes
/// with the SMB front end's specification.
///
/// No AFS identity is ever shown as uid or gid 0 (L30), so a mapped id
/// cannot hold it:
///
/// ```compile_fail,E0308
/// // A plain number, which could be 0, is not an id to show.
/// let _ = ironafs_vfs::Displayed::Posix(0);
/// ```
///
/// ```
/// // A rule that names 0 maps nothing.
/// use core::num::NonZeroU32;
/// use ironafs_vfs::Displayed;
/// fn show(id: u32) -> Displayed {
///     NonZeroU32::new(id).map_or(Displayed::Unmapped, Displayed::Posix)
/// }
/// assert_eq!(show(0), Displayed::Unmapped);
/// assert_ne!(show(1000), Displayed::Unmapped);
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Displayed {
    /// No rule maps the AFS identity, or L30 forbids showing its mapping.
    Unmapped,
    /// The POSIX uid or gid an explicit rule maps the AFS identity to.
    Posix(NonZeroU32),
}

/// A node's status-change token, separate from its data version (N47,
/// point 1).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum StatusChange {
    /// The protocol profile gives none, as `afs3` does. Nothing relies on
    /// a token there.
    None,
}

/// What kind of coherency promise the core holds for a node (N47,
/// point 2).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PromiseKind {
    /// A callback promise.
    Callback,
    /// A lease.
    Lease,
    /// No promise.
    None,
}

/// What a coherency promise covers (N47, point 2).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PromiseScope {
    /// The node's status.
    Status,
    /// The node's data.
    Data,
}

/// The coherency state of a node: the promise's kind and its scope, as
/// separate fields (N47, point 2). It has a scope unless its kind is
/// [`PromiseKind::None`] (the contract specification, 5.7, point 1).
///
/// ```
/// use ironafs_vfs::{Promise, PromiseKind, PromiseScope};
/// let promise = Promise::callback(PromiseScope::Status);
/// assert_eq!(promise.kind(), PromiseKind::Callback);
/// ```
///
/// ```compile_fail,E0451
/// // No literal, so no scope where there is no promise.
/// use ironafs_vfs::{Promise, PromiseKind, PromiseScope};
/// let _ = Promise { kind: PromiseKind::None, scope: Some(PromiseScope::Status) };
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Promise {
    kind: PromiseKind,
    scope: Option<PromiseScope>,
}

impl Promise {
    /// No promise, which covers nothing.
    #[must_use]
    pub const fn none() -> Self {
        Self {
            kind: PromiseKind::None,
            scope: None,
        }
    }

    /// A callback promise that covers `scope`.
    #[must_use]
    pub const fn callback(scope: PromiseScope) -> Self {
        Self {
            kind: PromiseKind::Callback,
            scope: Some(scope),
        }
    }

    /// A lease that covers `scope`.
    #[must_use]
    pub const fn lease(scope: PromiseScope) -> Self {
        Self {
            kind: PromiseKind::Lease,
            scope: Some(scope),
        }
    }

    /// The promise's kind.
    #[must_use]
    pub const fn kind(self) -> PromiseKind {
        self.kind
    }

    /// What it covers, or `None` where the kind is [`PromiseKind::None`].
    #[must_use]
    pub const fn scope(self) -> Option<PromiseScope> {
        self.scope
    }
}

/// The contract's status value for one node (the contract specification,
/// 5.7, point 1).
///
/// It has no `Default`: a status is the core's answer, never a
/// placeholder (5.6, point 7).
///
/// ```compile_fail,E0277
/// // No default attributes for a layer to fall back on.
/// let _ = <ironafs_vfs::Attributes as Default>::default();
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Attributes {
    /// The node these are the attributes of.
    pub node: NodeId,
    /// The node's kind.
    pub kind: NodeKind,
    /// The size.
    pub size: FileSize,
    /// The link count.
    pub links: u32,
    /// The permission bits.
    pub mode: Mode,
    /// The owner to show.
    pub owner: Displayed,
    /// The group to show.
    pub group: Displayed,
    /// The last access.
    pub accessed: WallTime,
    /// The last change of the data.
    pub modified: WallTime,
    /// The last change of the status.
    pub changed: WallTime,
    /// The creation time, if the server supplied one. Only for `None` may
    /// a layer synthesise one, from [`Attributes::modified`] (N47,
    /// point 6).
    pub created: Option<WallTime>,
    /// The version of the node's data, compared for equality only.
    pub data_version: u64,
    /// The status-change token.
    pub status_change: StatusChange,
    /// The coherency promise the core holds for the node.
    pub promise: Promise,
    /// Whether these are the client's own attributes for one of its own
    /// nodes, and not a server's: the dynamic root, a cell's entry in it,
    /// or a mount point not yet resolved. The mark keeps a layer from
    /// presenting them as a server's.
    pub synthesised: bool,
    /// Room to grow (N41, point 1).
    pub extensions: Extensions,
}

/// A file system's figures (the contract specification, 5.7, point 3).
///
/// Where the server gives no figure the operation fails; no field here is
/// ever zero for "unknown", or a guess (C46, point 4).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FsStatistics {
    /// The size of one block, in bytes.
    pub block_size: u32,
    /// All blocks.
    pub total_blocks: u64,
    /// The free blocks.
    pub free_blocks: u64,
    /// The free blocks an unprivileged caller may use.
    pub available_blocks: u64,
    /// All file nodes.
    pub total_files: u64,
    /// The free file nodes.
    pub free_files: u64,
    /// The most bytes one name holds:
    /// [`MAX_NAME_BYTES`](crate::MAX_NAME_BYTES).
    pub name_bytes: u32,
    /// Room to grow (N41, point 1).
    pub extensions: Extensions,
}
