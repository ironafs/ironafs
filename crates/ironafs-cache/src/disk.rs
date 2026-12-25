// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The `Disk` and `RootWriter` interfaces (ADR 0004, C3, point 3; seams
//! and scheduling specification, 5.5) and the plans that pure code writes
//! for them.
//!
//! This crate defines the interfaces and never calls them: operation code
//! in the core runs a [`Plan`] or a [`RootPlan`] step by step and stops at
//! the first error. The production driver and the simulated disk implement
//! both.
//!
//! [`Disk`] is shared. Its calls that take a [`StoreDir`] or a
//! [`StorePath`] work in the clean tree and promise nothing about a host
//! crash. The others read the root. Every call that changes or syncs the
//! root is on the one [`RootWriter`], through `&mut self`: a record is
//! replaced by a temporary of its own family and never created in place or
//! removed. That the temporary was written whole and synced is not held by
//! a type: whoever runs the steps stops at the first error, so no rename
//! follows a failed [`RootWriter::create_root`].
//!
//! ```
//! use ironafs_cache::{DiskError, RootReplace, RootWriter};
//!
//! /// The durable replace of 5.5, point 6.
//! fn replace(
//!     root: &mut dyn RootWriter,
//!     replace: RootReplace,
//!     image: &[u8],
//! ) -> Result<(), DiskError> {
//!     root.create_root(replace.temp(), image)?;
//!     root.rename_root(replace)?;
//!     root.sync_root()
//! }
//! ```
//!
//! The root is not changed or synced through a [`Disk`], nor through a
//! shared [`RootWriter`]:
//!
//! ```compile_fail,E0599
//! use ironafs_cache::{Disk, DiskError};
//!
//! fn sync(disk: &dyn Disk) -> Result<(), DiskError> {
//!     disk.sync_root()
//! }
//! ```
//!
//! ```compile_fail,E0596
//! use ironafs_cache::{DiskError, RootWriter};
//!
//! fn sync(root: &dyn RootWriter) -> Result<(), DiskError> {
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
//!     root.create_root(RootRecord::GenerationA, image)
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
//!
//! A [`RootPlan`] is not built from steps, so none leaves out its sync:
//!
//! ```compile_fail,E0451
//! use ironafs_cache::{RootPlan, RootReplace, RootStep};
//!
//! fn unsynced(replace: RootReplace) -> RootPlan {
//!     RootPlan { steps: vec![RootStep::Rename(replace)] }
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

/// Every call that changes or syncs the root (5.5, point 3). The driver's
/// construction gives one, and an implementation is not `Clone` and offers
/// no other way to a second, so nobody but its holder can take the error
/// of a failed sync. The holder runs one [`RootPlan`] at a time (5.5,
/// point 6).
///
/// A failed sync means the data is not durable, never to be trusted as
/// durable later (5.5, point 4).
pub trait RootWriter: Send {
    /// Creates a temporary of the root exclusively, readable only by the
    /// daemon's account, writes all of `bytes` and syncs them on the same
    /// handle before closing. Never replaces a file.
    ///
    /// # Errors
    ///
    /// `Exists`, `NoSpace`, `IsLink`, or `Io` with `Create`, `Write` or
    /// `Sync`. Where it failed decides what is left, and the error does not
    /// say where.
    fn create_root(&mut self, temp: RootTemp, bytes: &[u8]) -> Result<(), DiskError>;

    /// Replaces a record of the root with a temporary of its family.
    /// Durable only after `sync_root`.
    ///
    /// # Errors
    ///
    /// `NotFound` (the temporary), `IsLink`, `IsDir`, or
    /// `Io { op: Rename }`, after which whether it was applied is
    /// uncertain.
    fn rename_root(&mut self, replace: RootReplace) -> Result<(), DiskError>;

    /// Syncs the root through the handle held on it since the driver was
    /// constructed.
    ///
    /// # Errors
    ///
    /// `Io { op: SyncDir }`, after which every change in the root that no
    /// earlier successful sync covered is of uncertain durability,
    /// whichever family made it.
    fn sync_root(&mut self) -> Result<(), DiskError>;

    /// Removes a temporary of the root. Durable only after `sync_root`.
    ///
    /// # Errors
    ///
    /// `NotFound`, `IsLink`, `IsDir`, or `Io { op: Remove }`.
    fn remove_root(&mut self, temp: RootTemp) -> Result<(), DiskError>;
}

/// Why a [`Disk`] or [`RootWriter`] call failed: the seams' only error
/// (5.5, point 1).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DiskError {
    /// A named entry does not exist.
    NotFound,
    /// The entry to create exists.
    Exists,
    /// No space, from `create`, `create_dir` and `create_root` only.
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

/// One step of a [`RootPlan`]: a [`RootWriter`] call.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum RootStep {
    /// [`RootWriter::create_root`].
    Create {
        /// The temporary to create.
        temp: RootTemp,
        /// What to write and sync.
        bytes: Vec<u8>,
    },
    /// [`RootWriter::rename_root`].
    Rename(RootReplace),
    /// [`RootWriter::sync_root`].
    Sync,
    /// [`RootWriter::remove_root`].
    Remove(RootTemp),
}

/// A durable change of the root (5.5, point 6), run as a [`Plan`] is. Its
/// last step is the [`RootStep::Sync`] that covers it, because only the
/// constructors here build one: a later plan's sync may not cover it.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct RootPlan {
    steps: Vec<RootStep>,
}

impl RootPlan {
    /// The durable replace of a record: the temporary created with `bytes`
    /// and synced, renamed onto the record, and the root synced.
    #[must_use]
    pub fn durable_replace(replace: RootReplace, bytes: Vec<u8>) -> Self {
        let temp = replace.temp();
        Self {
            steps: alloc::vec![
                RootStep::Create { temp, bytes },
                RootStep::Rename(replace),
                RootStep::Sync,
            ],
        }
    }

    /// The durable removal of a stale temporary: the temporary removed, and
    /// the root synced.
    #[must_use]
    pub fn durable_remove(temp: RootTemp) -> Self {
        Self {
            steps: alloc::vec![RootStep::Remove(temp), RootStep::Sync],
        }
    }

    /// The steps, in the order they run.
    #[must_use]
    pub fn steps(&self) -> &[RootStep] {
        &self.steps
    }
}
