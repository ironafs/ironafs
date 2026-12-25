// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The tests' host: real file calls by the directory's path. Its opens
//! follow a link, which a production host's do not, so here the driver's
//! own comparison is what refuses an exchanged entry. An open for reading
//! waits on a pipe. These tests cannot show that the open returns without
//! waiting if a pipe takes the entry's place after the look.
//!
//! No test here can tell a driver that resolves by path from one that
//! resolves by handle. With the production host, move the root after
//! opening it, check that calls still reach it and record the system
//! calls as the kernel sees them.

use std::ffi::OsString;
use std::fmt;
use std::fs::{self, DirBuilder, File, OpenOptions, TryLockError};
use std::io::{self, Write};
use std::os::unix::fs::{DirBuilderExt, FileExt, MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use crate::host::{Host, Kind, Refused, Status};

/// A held directory of [`StdHost`].
pub(crate) struct HeldDir {
    file: File,
    /// The path the directory was opened by.
    path: PathBuf,
    /// Whether it was opened as one above the state directory.
    above: bool,
}

impl HeldDir {
    fn open(path: &Path) -> io::Result<Self> {
        Ok(Self {
            file: File::open(path)?,
            path: path.to_owned(),
            above: false,
        })
    }

    fn open_above(path: &Path) -> io::Result<Self> {
        let mut dir = Self::open(path)?;
        dir.above = true;
        Ok(dir)
    }

    /// The path of this directory. Once another directory, or none, is at
    /// the path this one was opened by, nothing is found in it, as in a
    /// removed directory through its handle.
    fn live_path(&self) -> io::Result<&Path> {
        let identity = |metadata: fs::Metadata| Status::from(metadata).identity;
        let there = identity(fs::symlink_metadata(&self.path)?);
        if there != identity(self.file.metadata()?) {
            return Err(io::ErrorKind::NotFound.into());
        }
        Ok(&self.path)
    }

    /// The path of `name` in this directory, while it is [live](Self::live_path).
    fn at(&self, name: &str) -> io::Result<PathBuf> {
        Ok(self.live_path()?.join(name))
    }
}

/// Gives the lock up at once. A close alone does not while another process
/// still has the descriptor: a child that another test starts has it until
/// its own program runs. For a directory never locked this does nothing.
impl Drop for HeldDir {
    fn drop(&mut self) {
        let _ = self.file.unlock();
    }
}

/// [`Host`] over the standard library.
pub(crate) struct StdHost;

impl fmt::Debug for HeldDir {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_tuple("HeldDir").field(&self.file).finish()
    }
}

#[test]
fn a_dropped_directory_gives_its_lock_up_while_a_child_still_has_it() {
    let scratch = super::Scratch::new();
    let dir = HeldDir::open(&scratch.root()).unwrap();
    // The descriptor as a child has it until its own program runs.
    let child = dir.file.try_clone().unwrap();
    StdHost.try_lock(&dir).unwrap();
    drop(dir);
    let again = HeldDir::open(&scratch.root()).unwrap();
    StdHost.try_lock(&again).unwrap();
    drop(child);
}

impl Host for StdHost {
    type Dir = HeldDir;

    /// The owner of a file this process makes.
    fn account(&self) -> u32 {
        static ACCOUNT: OnceLock<u32> = OnceLock::new();
        *ACCOUNT.get_or_init(|| {
            let name = format!("ironafs-disk-{}-account", std::process::id());
            let path = std::env::temp_dir().join(name);
            let owner = File::create_new(&path).unwrap().metadata().unwrap().uid();
            fs::remove_file(&path).unwrap();
            owner
        })
    }

    fn open_top(&self) -> io::Result<HeldDir> {
        HeldDir::open_above(Path::new("/"))
    }

    fn try_lock(&self, dir: &HeldDir) -> Result<(), TryLockError> {
        dir.file.try_lock()
    }

    fn open_above(&self, dir: &HeldDir, name: &str) -> Result<HeldDir, Refused> {
        Ok(HeldDir::open_above(&dir.at(name)?)?)
    }

    fn open_dir(&self, dir: &HeldDir, name: &str) -> Result<HeldDir, Refused> {
        Ok(HeldDir::open(&dir.at(name)?)?)
    }

    /// The system's directory for temporary files is open to every account.
    /// The driver rightly refuses to work below it, so it is shown here as
    /// closed: it is the one with the sticky bit. A directory above the
    /// state directory that belongs to the tests' account is shown as the
    /// administrator's, because only the administrator could make it so.
    fn dir_status(&self, dir: &HeldDir) -> io::Result<Status> {
        const STICKY: u32 = 0o1000;
        let metadata = dir.file.metadata()?;
        let open_to_all = metadata.mode() & STICKY != 0;
        let mut status = Status::from(metadata);
        if open_to_all {
            status.mode &= !0o022;
        }
        if dir.above && status.owner == self.account() {
            status.owner = 0;
        }
        Ok(status)
    }

    fn entry(&self, dir: &HeldDir, name: &str) -> io::Result<Status> {
        fs::symlink_metadata(dir.at(name)?).map(Status::from)
    }

    fn open_file(&self, dir: &HeldDir, name: &str) -> Result<File, Refused> {
        Ok(File::open(dir.at(name)?)?)
    }

    fn file_status(&self, file: &File) -> io::Result<Status> {
        file.metadata().map(Status::from)
    }

    fn read(&self, file: &File, offset: u64, bytes: &mut [u8]) -> io::Result<usize> {
        let mut len = 0;
        while len < bytes.len() {
            match file.read_at(&mut bytes[len..], offset + len as u64)? {
                0 => break,
                more => len += more,
            }
        }
        Ok(len)
    }

    fn create_file(&self, dir: &HeldDir, name: &str) -> io::Result<File> {
        OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(dir.at(name)?)
    }

    fn write(&self, mut file: &File, bytes: &[u8]) -> io::Result<()> {
        file.write_all(bytes)
    }

    fn sync_file(&self, file: &File) -> io::Result<()> {
        file.sync_all()
    }

    fn sync_dir(&self, dir: &HeldDir) -> io::Result<()> {
        dir.file.sync_all()
    }

    fn make_dir(&self, dir: &HeldDir, name: &str) -> io::Result<()> {
        DirBuilder::new().mode(0o700).create(dir.at(name)?)
    }

    fn rename(&self, dir: &HeldDir, from: &str, to: &str) -> io::Result<()> {
        fs::rename(dir.at(from)?, dir.at(to)?)
    }

    fn remove_file(&self, dir: &HeldDir, name: &str) -> io::Result<()> {
        fs::remove_file(dir.at(name)?)
    }

    fn remove_dir(&self, dir: &HeldDir, name: &str) -> io::Result<()> {
        fs::remove_dir(dir.at(name)?)
    }

    fn entries(
        &self,
        dir: &HeldDir,
    ) -> io::Result<impl Iterator<Item = io::Result<(OsString, Kind)>>> {
        // The standard library leaves out the two that a system lists.
        let own = [".", ".."].map(|name| Ok((name.into(), Kind::Dir)));
        let entries = fs::read_dir(dir.live_path()?)?;
        Ok(own.into_iter().chain(entries.map(|entry| {
            let entry = entry?;
            Ok((entry.file_name(), entry.file_type()?.into()))
        })))
    }

    fn available(&self, _dir: &HeldDir) -> io::Result<u64> {
        Err(io::ErrorKind::Unsupported.into())
    }
}
