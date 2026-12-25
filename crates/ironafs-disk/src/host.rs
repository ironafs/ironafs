// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The file calls the driver makes, each on a held directory and one name
//! in it.
//!
//! The trait is what the driver needs of a system. A production
//! implementation makes each call relative to the directory's handle,
//! through `ironafs-os` (seams and scheduling specification, 5.5, point 2,
//! and section 13, Q17). None is there yet.

use std::ffi::OsString;
use std::fs::{File, FileType, Metadata, TryLockError};
use std::io;
use std::os::unix::fs::MetadataExt;
use std::path::Path;

/// What an entry is, itself: a link is never followed to say it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    File,
    Dir,
    Link,
    /// A device, a pipe or a socket.
    Special,
}

impl From<FileType> for Kind {
    fn from(kind: FileType) -> Self {
        if kind.is_file() {
            Self::File
        } else if kind.is_dir() {
            Self::Dir
        } else if kind.is_symlink() {
            Self::Link
        } else {
            Self::Special
        }
    }
}

/// Which object an entry or a handle is: its filesystem and its number
/// there. No other object has it while a handle on this one is open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Identity {
    pub(crate) device: u64,
    pub(crate) inode: u64,
}

/// What a look at an entry or a handle tells.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Status {
    pub(crate) kind: Kind,
    pub(crate) identity: Identity,
    pub(crate) size: u64,
}

impl From<Metadata> for Status {
    fn from(metadata: Metadata) -> Self {
        Self {
            kind: metadata.file_type().into(),
            identity: Identity {
                device: metadata.dev(),
                inode: metadata.ino(),
            },
            size: metadata.len(),
        }
    }
}

/// The calls. A `name` is one component, or `..` where the driver's
/// construction says so. None follows a link at `name`: a production
/// `open_dir` and `open_file` refuse one in the open itself. The driver
/// compares the opened handle's identity with the entry's as a second
/// barrier only: nothing holds the entry between the look and the open, so
/// its number can be used again.
pub(crate) trait Host: Send + Sync {
    /// A held directory.
    type Dir: Send + Sync;

    /// What `path` names itself, a link included.
    fn root_entry(&self, path: &Path) -> io::Result<Status>;
    /// Opens a directory and nothing else, without waiting on what is
    /// there; refuses a link as the last component of `path`.
    fn open_root(&self, path: &Path) -> io::Result<Self::Dir>;
    /// Takes the exclusive lock on a held directory, without waiting.
    fn try_lock(&self, dir: &Self::Dir) -> Result<(), TryLockError>;
    /// Opens a directory and nothing else.
    fn open_dir(&self, dir: &Self::Dir, name: &str) -> io::Result<Self::Dir>;
    fn dir_status(&self, dir: &Self::Dir) -> io::Result<Status>;
    fn entry(&self, dir: &Self::Dir, name: &str) -> io::Result<Status>;
    /// Opens for reading, without waiting on what is there.
    fn open_file(&self, dir: &Self::Dir, name: &str) -> io::Result<File>;
    fn file_status(&self, file: &File) -> io::Result<Status>;
    /// The bytes from `offset`, at most `limit` of them, fewer only at the
    /// file's end.
    fn read(&self, file: &File, offset: u64, limit: u64) -> io::Result<Vec<u8>>;
    /// Creates exclusively, for the owner only.
    fn create_file(&self, dir: &Self::Dir, name: &str) -> io::Result<File>;
    /// Writes all of `bytes`, or fails: a short write is continued, never
    /// reported as success.
    fn write(&self, file: &File, bytes: &[u8]) -> io::Result<()>;
    fn sync_file(&self, file: &File) -> io::Result<()>;
    fn sync_dir(&self, dir: &Self::Dir) -> io::Result<()>;
    /// Creates exclusively, for the owner only.
    fn make_dir(&self, dir: &Self::Dir, name: &str) -> io::Result<()>;
    fn rename(&self, dir: &Self::Dir, from: &str, to: &str) -> io::Result<()>;
    fn remove_file(&self, dir: &Self::Dir, name: &str) -> io::Result<()>;
    fn remove_dir(&self, dir: &Self::Dir, name: &str) -> io::Result<()>;
    /// Every entry, in no order. `.` and `..` may be among them.
    fn entries(
        &self,
        dir: &Self::Dir,
    ) -> io::Result<impl Iterator<Item = io::Result<(OsString, Kind)>>>;
    /// The bytes an unprivileged user can still write on the filesystem
    /// that holds the directory.
    fn available(&self, dir: &Self::Dir) -> io::Result<u64>;
}
