// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The `Disk` and `RootWriter` interfaces (ADR 0004, C3, point 3; seams
//! and scheduling specification, 5.5) and the plans that pure code writes
//! for the clean tree.
//!
//! This crate defines the interfaces and never calls them: operation code
//! in the core runs a [`Plan`] step by step and stops at the first error.
//! The production driver and the simulated disk implement both.
//!
//! [`Disk`] is shared. Its calls that take a [`StoreDir`] or a
//! [`StorePath`] work in the clean tree and promise nothing about a host
//! crash. The others read the root. Every change of the root is a whole
//! operation of the one [`RootWriter`], which syncs the root itself and
//! stops at the first error. So no record is replaced by a temporary that
//! was not written whole and synced, and no change of the root is reported
//! done before its own sync.
//!
//! ```
//! use ironafs_cache::{DiskError, RootReplace, RootWriter};
//!
//! fn replace(
//!     root: &mut dyn RootWriter,
//!     replace: RootReplace,
//!     image: &[u8],
//! ) -> Result<(), DiskError> {
//!     root.replace_root(replace, image)
//! }
//! ```
//!
//! The root is not changed through a [`Disk`], nor through a shared
//! [`RootWriter`], and no caller has its sync alone:
//!
//! ```compile_fail,E0599
//! use ironafs_cache::{Disk, DiskError, RootTemp};
//!
//! fn remove(disk: &dyn Disk, temp: RootTemp) -> Result<(), DiskError> {
//!     disk.remove_root(temp)
//! }
//! ```
//!
//! ```compile_fail,E0596
//! use ironafs_cache::{DiskError, RootTemp, RootWriter};
//!
//! fn remove(root: &dyn RootWriter, temp: RootTemp) -> Result<(), DiskError> {
//!     root.remove_root(temp)
//! }
//! ```
//!
//! ```compile_fail,E0599
//! use ironafs_cache::{DiskError, RootWriter};
//!
//! fn sync(root: &mut dyn RootWriter) -> Result<(), DiskError> {
//!     root.sync_root()
//! }
//! ```
//!
//! A record is neither created in place nor removed, and a temporary is
//! never read:
//!
//! ```compile_fail,E0308
//! use ironafs_cache::{DiskError, RootRecord, RootWriter};
//!
//! fn in_place(root: &mut dyn RootWriter, image: &[u8]) -> Result<(), DiskError> {
//!     root.replace_root(RootRecord::GenerationA, image)
//! }
//! ```
//!
//! ```compile_fail,E0308
//! use ironafs_cache::{DiskError, RootRecord, RootWriter};
//!
//! fn lose(root: &mut dyn RootWriter) -> Result<(), DiskError> {
//!     root.remove_root(RootRecord::GenerationA)
//! }
//! ```
//!
//! ```compile_fail,E0308
//! use ironafs_cache::{Disk, DiskError, ReadRange, RootTemp};
//!
//! fn trust(disk: &dyn Disk, temp: RootTemp) -> Result<Vec<u8>, DiskError> {
//!     disk.read_root(temp, ReadRange::Whole { max: 64 })
//! }
//! ```

use alloc::vec::Vec;
use core::error::Error;
use core::fmt;

use crate::{RootPage, RootRecord, RootReplace, RootTemp, StoreDir, StoreName, StorePath};

#[cfg(test)]
mod tests;

/// What [`Disk::read`] and [`Disk::read_root`] return of a file.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ReadRange {
    /// The whole file, or [`DiskError::TooLarge`] and nothing if it is
    /// longer than `max` bytes.
    Whole {
        /// The most bytes the caller takes.
        max: u64,
    },
    /// The bytes from `offset` to the smaller of `offset + len` and the
    /// file's end: fewer than `len` only past the end, and none if `offset`
    /// is at or past it. An `offset + len` overflow is
    /// [`DiskError::TooLarge`].
    Part {
        /// The first byte.
        offset: u64,
        /// The most bytes returned.
        len: u64,
    },
}

/// The kind of a directory entry, read without following a link.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum EntryKind {
    /// A regular file.
    File,
    /// A directory.
    Dir,
    /// A link, or any entry that is neither a file nor a directory: never
    /// followed and never removed.
    Other,
}

/// The space of the one volume that holds the state directory and
/// everything in it (5.5, point 10).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Space {
    /// Bytes an unprivileged account can still write on the filesystem. An
    /// account's quota is not in it.
    pub available: u64,
}

/// The state directory as the core sees it (5.5, point 1): the clean tree,
/// and reading the root. Every call of this trait and of [`RootWriter`] may
/// block, so under the simulator every call is a yield point; no call takes
/// a deadline or a cancel token (5.5, point 5), and no core lock is held
/// across one.
///
/// After a failure the effect can be uncertain (5.5, point 4): an
/// operation that took effect can be reported as failed. No change made
/// through this trait is ever durable.
pub trait Disk: Send + Sync {
    /// Reads `range` of the file at `path`.
    ///
    /// # Errors
    ///
    /// `NotFound`, `TooLarge`, `IsLink`, `IsDir`, or `Io { op: Read }`.
    fn read(&self, path: &StorePath, range: ReadRange) -> Result<Vec<u8>, DiskError>;

    /// Creates exclusively, readable only by the daemon's account, and
    /// writes all of `bytes`. Never synced, never replaces a file.
    ///
    /// # Errors
    ///
    /// `Exists`, `NoSpace`, `IsLink`, or `Io` with `Create` or `Write`.
    /// Where it failed decides what is left, and the error does not say
    /// where.
    fn create(&self, path: &StorePath, bytes: &[u8]) -> Result<(), DiskError>;

    /// Creates a directory exclusively, open only to the daemon's account
    /// from its creation, whatever its parent's rights.
    ///
    /// # Errors
    ///
    /// `Exists`, `NoSpace`, `IsLink`, or `Io { op: CreateDir }`.
    fn create_dir(&self, dir: &StoreDir) -> Result<(), DiskError>;

    /// Replaces `to` with `from`, both in `dir`.
    ///
    /// # Errors
    ///
    /// `NotFound` (the source), `IsLink`, `IsDir`, or `Io { op: Rename }`,
    /// after which whether it was applied is uncertain.
    fn rename(&self, dir: &StoreDir, from: &StoreName, to: &StoreName) -> Result<(), DiskError>;

    /// Removes a file.
    ///
    /// # Errors
    ///
    /// `NotFound`, `IsLink`, `IsDir`, or `Io { op: Remove }`.
    fn remove(&self, path: &StorePath) -> Result<(), DiskError>;

    /// Removes an empty directory.
    ///
    /// # Errors
    ///
    /// `NotFound`, `IsLink`, `NotEmpty`, or `Io { op: RemoveDir }`.
    fn remove_dir(&self, dir: &StoreDir) -> Result<(), DiskError>;

    /// At most `max` entries after `after` of `dir`, or of the clean tree's
    /// top if that is `None`, in byte order of their names, each with its
    /// kind, read without following a link. An entry whose name no
    /// [`StoreName`] can hold is left out.
    ///
    /// # Errors
    ///
    /// `NotFound`, `IsLink`, or `Io { op: List }`.
    fn list(
        &self,
        dir: Option<&StoreDir>,
        after: Option<&StoreName>,
        max: u32,
    ) -> Result<Vec<(StoreName, EntryKind)>, DiskError>;

    /// Reads `range` of a record of the root. No call reads a temporary,
    /// so none is ever evidence.
    ///
    /// # Errors
    ///
    /// `NotFound`, `TooLarge`, `IsLink`, `IsDir`, or `Io { op: Read }`.
    fn read_root(&self, record: RootRecord, range: ReadRange) -> Result<Vec<u8>, DiskError>;

    /// At most `max` temporaries of the page's family from where the page
    /// starts, in byte order of their names, each with its kind, read
    /// without following a link. It leaves out every other entry of the
    /// root: records, directories, other families' temporaries, and names
    /// no family reserved, whatever their bytes. Such a name never fails
    /// the call.
    ///
    /// # Errors
    ///
    /// `Io { op: List }`.
    fn list_root(&self, page: RootPage, max: u32) -> Result<Vec<(RootTemp, EntryKind)>, DiskError>;

    /// The space of the state directory's volume (5.5, point 10).
    ///
    /// # Errors
    ///
    /// `Io { op: Space }`.
    fn space(&self) -> Result<Space, DiskError>;
}

/// Every change of the root (5.5, points 1 and 3), each a whole operation
/// that ends in a sync of the root and stops at its first error. The
/// driver's construction gives one, and an implementation is not `Clone`
/// and offers no other way to a second, so nobody but its holder can take
/// the error of a failed sync, and no other change comes between a change
/// and its sync.
///
/// After `Ok` the change is durable. A failed sync, `Io` with `Sync` or
/// `SyncDir`, means the data is not durable, never to be trusted as durable
/// later (5.5, point 4). Under the simulator each step inside an operation
/// is a yield point.
pub trait RootWriter: Send {
    /// Replaces a record, or makes it: creates the temporary exclusively,
    /// readable only by the daemon's account, writes all of `bytes`, syncs
    /// them on the same handle, renames the temporary onto the record and
    /// syncs the root.
    ///
    /// # Errors
    ///
    /// The record is as it was, and the temporary may be left, after
    /// `Exists`, `NoSpace`, `NotFound` (the temporary was gone before the
    /// rename), `IsLink`, `IsDir`, or `Io` with `Create`, `Write` or `Sync`.
    /// After `Io` with `Rename` or `SyncDir` it is uncertain which image the
    /// record has, and whether that is durable.
    fn replace_root(&mut self, replace: RootReplace, bytes: &[u8]) -> Result<(), DiskError>;

    /// Removes a temporary and syncs the root.
    ///
    /// # Errors
    ///
    /// `NotFound`, `IsLink`, `IsDir`, or `Io` with `Remove` or `SyncDir`,
    /// after which the removal is uncertain.
    fn remove_root(&mut self, temp: RootTemp) -> Result<(), DiskError>;

    /// Makes the clean tree's top, open only to the daemon's account, and
    /// syncs the root. If it is there already, nothing is changed. When a
    /// start calls it is fixed in 5.5, point 6.
    ///
    /// # Errors
    ///
    /// `NoSpace`, `IsLink`, or `Io` with `CreateDir`, also if something that
    /// is no directory has the name, or with `SyncDir`. After a failed
    /// creation that may have been applied the root is synced too, and the
    /// creation's error returned. The clean cache then stays off for this
    /// start.
    fn make_clean(&mut self) -> Result<(), DiskError>;
}

/// Why a [`Disk`] or [`RootWriter`] call failed: the seams' only error
/// (5.5, point 1).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DiskError {
    /// A named entry does not exist.
    NotFound,
    /// The entry to create exists.
    Exists,
    /// No space, from `create`, `create_dir`, `replace_root` and
    /// `make_clean` only, and never from a sync.
    NoSpace,
    /// A whole read over its maximum, or a range that overflows.
    TooLarge,
    /// A component of the path, or the entry named in the root, is a link
    /// or other redirection.
    IsLink,
    /// A named entry is a directory where a file was needed.
    IsDir,
    /// The directory to remove is not empty.
    NotEmpty,
    /// Any other failure, of the step named.
    Io {
        /// The step that failed.
        op: DiskOp,
    },
}

/// The step of a call that failed with [`DiskError::Io`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DiskOp {
    /// Reading a file.
    Read,
    /// Opening a file exclusively.
    Create,
    /// Writing a file's bytes.
    Write,
    /// Syncing a file on the handle that wrote it.
    Sync,
    /// Creating a directory.
    CreateDir,
    /// Renaming within a directory.
    Rename,
    /// Syncing the root.
    SyncDir,
    /// Removing a file.
    Remove,
    /// Removing a directory.
    RemoveDir,
    /// Listing a directory.
    List,
    /// Reading the volume's space.
    Space,
}

impl DiskOp {
    /// The step's stable name, as traces record it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Read => "read",
            Self::Create => "create",
            Self::Write => "write",
            Self::Sync => "sync",
            Self::CreateDir => "create-dir",
            Self::Rename => "rename",
            Self::SyncDir => "sync-dir",
            Self::Remove => "remove",
            Self::RemoveDir => "remove-dir",
            Self::List => "list",
            Self::Space => "space",
        }
    }
}

impl fmt::Display for DiskError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotFound => formatter.write_str("not found"),
            Self::Exists => formatter.write_str("already exists"),
            Self::NoSpace => formatter.write_str("no space left"),
            Self::TooLarge => formatter.write_str("too large"),
            Self::IsLink => formatter.write_str("a path component is a link"),
            Self::IsDir => formatter.write_str("is a directory"),
            Self::NotEmpty => formatter.write_str("directory not empty"),
            Self::Io { op } => write!(formatter, "{} failed", op.name()),
        }
    }
}

impl Error for DiskError {}

/// One step of a [`Plan`]: a [`Disk`] call that changes the clean tree.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum PlanStep {
    /// [`Disk::create`].
    Create {
        /// The file to create.
        path: StorePath,
        /// What to write.
        bytes: Vec<u8>,
    },
    /// [`Disk::create_dir`].
    CreateDir(StoreDir),
    /// [`Disk::rename`].
    Rename {
        /// The directory of both names.
        dir: StoreDir,
        /// The name renamed.
        from: StoreName,
        /// The name replaced.
        to: StoreName,
    },
    /// [`Disk::remove`].
    Remove(StorePath),
    /// [`Disk::remove_dir`].
    RemoveDir(StoreDir),
}

/// A multi-step change of the clean tree as pure code expresses it (5.5,
/// point 6): steps in order, which operation code runs one at a time and
/// stops at the first error. A plan is data, so its crash points can be
/// enumerated.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Plan {
    /// The steps, in the order they run.
    pub steps: Vec<PlanStep>,
}
