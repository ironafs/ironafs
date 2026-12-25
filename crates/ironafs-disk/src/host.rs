// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The file calls the driver makes, each on an open directory and one name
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

/// Why an open was refused.
#[derive(Debug)]
pub(crate) enum Refused {
    /// The entry is a symbolic link.
    Link,
    /// Anything else.
    Io(io::Error),
}

impl From<io::Error> for Refused {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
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
    /// The account that owns it.
    pub(crate) owner: u32,
    /// The mode's rights: of the owner, the group and all others.
    pub(crate) mode: u32,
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
            owner: metadata.uid(),
            mode: metadata.mode() & 0o777,
        }
    }
}

/// The calls. A `name` is one component, never `.` or `..`. None follows a
/// link at `name`: a production `open_above`, `open_dir` and `open_file`
/// refuse one in the open itself, and say so with [`Refused::Link`] whatever error the system
/// gives for it. The driver compares the opened handle's identity with the
/// entry's as a second barrier only: nothing holds the entry between the
/// look and the open, so its number can be used again. Every open is
/// close-on-exec.
pub(crate) trait Host: Send + Sync {
    /// An open directory, closed when dropped.
    type Dir: Send + Sync;

    /// The account the daemon runs as.
    fn account(&self) -> u32;
    /// Opens the top directory, `/`, as `open_above` does.
    fn open_top(&self) -> io::Result<Self::Dir>;
    /// Takes the exclusive lock on an open directory, without waiting.
    fn try_lock(&self, dir: &Self::Dir) -> Result<(), TryLockError>;
    /// Opens a directory above the state directory, and nothing else, only
    /// to search it: the daemon may have no right to read it.
    fn open_above(&self, dir: &Self::Dir, name: &str) -> Result<Self::Dir, Refused>;
    /// Opens a directory and nothing else for reading, without waiting on
    /// what is there.
    fn open_dir(&self, dir: &Self::Dir, name: &str) -> Result<Self::Dir, Refused>;
    fn dir_status(&self, dir: &Self::Dir) -> io::Result<Status>;
    fn entry(&self, dir: &Self::Dir, name: &str) -> io::Result<Status>;
    /// Opens for reading, without waiting on what is there.
    fn open_file(&self, dir: &Self::Dir, name: &str) -> Result<File, Refused>;
    fn file_status(&self, file: &File) -> io::Result<Status>;
    /// Fills `bytes` from `offset` on and gives how many there were, fewer
    /// only at the file's end. The bytes go nowhere else: they may be a
    /// secret, and the caller wipes them.
    fn read(&self, file: &File, offset: u64, bytes: &mut [u8]) -> io::Result<usize>;
    /// Creates exclusively, open to the owner only from its creation.
    fn create_file(&self, dir: &Self::Dir, name: &str) -> io::Result<File>;
    /// Writes all of `bytes`, or fails: a short write is continued, never
    /// reported as success.
    fn write(&self, file: &File, bytes: &[u8]) -> io::Result<()>;
    fn sync_file(&self, file: &File) -> io::Result<()>;
    fn sync_dir(&self, dir: &Self::Dir) -> io::Result<()>;
    /// Creates exclusively, open to the owner only from its creation.
    fn make_dir(&self, dir: &Self::Dir, name: &str) -> io::Result<()>;
    fn rename(&self, dir: &Self::Dir, from: &str, to: &str) -> io::Result<()>;
    fn remove_file(&self, dir: &Self::Dir, name: &str) -> io::Result<()>;
    fn remove_dir(&self, dir: &Self::Dir, name: &str) -> io::Result<()>;
    /// Every entry, in no order. `.` and `..` may be among them. Each call
    /// starts at the first entry with a position of its own: calls on one
    /// `dir` follow each other and run at the same time, so none may read
    /// through the position that the handle `dir` itself has.
    fn entries(
        &self,
        dir: &Self::Dir,
    ) -> io::Result<impl Iterator<Item = io::Result<(OsString, Kind)>>>;
    /// The bytes an unprivileged user can still write on the filesystem
    /// that holds the directory.
    fn available(&self, dir: &Self::Dir) -> io::Result<u64>;
}
