// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The driver: how each `Disk` call is made of file calls, and what each
//! failure means (seams and scheduling specification, 5.5).
//!
//! - **Confinement.** Every call walks its path from the held root, one
//!   component at a time, and refuses a link at each. An opened handle is
//!   used only if it is the object the look at the entry saw.
//! - **One handle per directory.** The walk opens a directory before the
//!   first call in it and keeps that handle, so a sync goes through a
//!   handle that was open when each change was made (5.5, point 3). Only
//!   the end of that very directory drops the handle: never a change to
//!   another one that has or had its name, and never a need for room.
//! - **One volume.** An entry on another volume than the root's is not
//!   used, so the free space of the root's is that of every write (5.5,
//!   point 10).
//! - **A failure is reported, never retried.** After a failed sync the
//!   caller writes a new file (5.5, point 4).

use std::collections::BTreeMap;
use std::error::Error;
use std::fmt;
use std::fs::TryLockError;
use std::io::{self, ErrorKind};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use ironafs_cache::{
    Disk, DiskError, DiskOp, Durability, EntryKind, ReadRange, Space, StoreDir, StoreName,
    StorePath,
};

use crate::host::{Host, Identity, Kind, Status};

#[cfg(test)]
mod tests;

/// The most directories held open at once below the root. A handle is kept
/// for its directory's whole life, so the table is bounded by refusal: a
/// call into one directory more fails, and removing one makes room (5.5,
/// point 3).
pub(crate) const MAX_HELD: usize = 256;

/// Why the state directory was not opened. The daemon does not start.
#[derive(Debug)]
pub(crate) enum OpenError {
    /// The directory cannot be opened or looked at.
    Root(io::Error),
    /// The path itself names a symbolic link.
    Link,
    /// The path names something that is not a directory.
    NotDirectory,
    /// Another process holds the directory.
    Locked,
    /// The lock cannot be taken, for a reason other than its holder.
    Lock(io::Error),
    /// The directory's parent cannot be opened or synced.
    Parent(io::Error),
}

impl fmt::Display for OpenError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Root(error) => write!(formatter, "opening the state directory failed: {error}"),
            Self::Link => formatter.write_str("the state directory's path is a symbolic link"),
            Self::NotDirectory => formatter.write_str("the state directory is not a directory"),
            Self::Locked => formatter.write_str("another process holds the state directory"),
            Self::Lock(error) => write!(formatter, "locking the state directory failed: {error}"),
            Self::Parent(error) => write!(
                formatter,
                "syncing the state directory's parent failed: {error}"
            ),
        }
    }
}

impl Error for OpenError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Root(error) | Self::Lock(error) | Self::Parent(error) => Some(error),
            Self::Link | Self::NotDirectory | Self::Locked => None,
        }
    }
}

/// Why a path led to nothing usable, before the call's own step.
#[derive(Clone, Copy)]
enum Miss {
    NotFound,
    Link,
    /// Not a directory where one was needed, not the object the look saw,
    /// on another volume, or a failed look.
    Unusable,
}

impl Miss {
    /// For a call that reports a missing entry.
    fn of(self, op: DiskOp) -> DiskError {
        match self {
            Self::NotFound => DiskError::NotFound,
            Self::Link => DiskError::IsLink,
            Self::Unusable => DiskError::Io { op },
        }
    }

    /// For `create` and `create_dir`, which have no `NotFound` (5.5, point
    /// 1): a missing parent is a failure of the call.
    fn of_new(self, op: DiskOp) -> DiskError {
        match self {
            Self::NotFound => DiskError::Io { op },
            Self::Link | Self::Unusable => self.of(op),
        }
    }
}

impl From<io::Error> for Miss {
    fn from(error: io::Error) -> Self {
        if error.kind() == ErrorKind::NotFound {
            Self::NotFound
        } else {
            Self::Unusable
        }
    }
}

/// A held directory and which one it is.
struct Held<D> {
    dir: D,
    identity: Identity,
}

/// A held directory of `H`, shared with the calls that use it.
type Shared<H> = Arc<Held<<H as Host>::Dir>>;

/// Each opened directory's one handle, by its components from the root.
type Handles<H> = BTreeMap<Vec<StoreName>, Shared<H>>;

/// The driver over the file calls of `H`.
pub(crate) struct Driver<H: Host> {
    host: H,
    root: Shared<H>,
    held: Mutex<Handles<H>>,
    unlisted: AtomicU64,
}

impl<H: Host> Driver<H> {
    /// Opens the state directory at `path` for this process alone.
    ///
    /// It takes the directory's lock, which lasts as long as the driver,
    /// and syncs the directory's parent, so the directory's own entry is
    /// durable before anything in it is (5.5, point 6). A link at `path`
    /// itself is refused: its own entry is in another directory, which this
    /// sync would not reach.
    ///
    /// # Errors
    ///
    /// An [`OpenError`]; nothing in the directory was changed.
    pub(crate) fn open(host: H, path: &Path) -> Result<Self, OpenError> {
        // Without a slash at its end, which would follow a link there.
        let path = path.components().as_path();
        let entry = host.root_entry(path).map_err(OpenError::Root)?;
        match entry.kind {
            Kind::Dir => {}
            Kind::Link => return Err(OpenError::Link),
            Kind::File | Kind::Special => return Err(OpenError::NotDirectory),
        }
        let dir = host.open_root(path).map_err(|error| match error.kind() {
            ErrorKind::NotADirectory => OpenError::NotDirectory,
            _ => OpenError::Root(error),
        })?;
        let status = host.dir_status(&dir).map_err(OpenError::Root)?;
        if status.kind != Kind::Dir {
            return Err(OpenError::NotDirectory);
        }
        if status.identity != entry.identity {
            let exchanged = io::Error::other("another directory took its place");
            return Err(OpenError::Root(exchanged));
        }
        host.try_lock(&dir).map_err(|error| match error {
            TryLockError::WouldBlock => OpenError::Locked,
            TryLockError::Error(error) => OpenError::Lock(error),
        })?;
        let parent = host.open_dir(&dir, "..").map_err(OpenError::Parent)?;
        host.sync_dir(&parent).map_err(OpenError::Parent)?;
        Ok(Self {
            host,
            root: Arc::new(Held {
                dir,
                identity: status.identity,
            }),
            held: Mutex::new(BTreeMap::new()),
            unlisted: AtomicU64::new(0),
        })
    }

    /// How many entries listings have left out because no [`StoreName`]
    /// holds their names. Each listing counts an entry once, on its first
    /// page.
    pub(crate) fn unlisted(&self) -> u64 {
        self.unlisted.load(Ordering::Relaxed)
    }

    /// The table of handles. A panic elsewhere leaves it whole: each use is
    /// one insertion or one removal of entries.
    fn handles(&self) -> MutexGuard<'_, Handles<H>> {
        self.held.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The directory `names` leads to, checked at every component.
    fn walk(&self, names: &[StoreName]) -> Result<Shared<H>, Miss> {
        let mut current = Arc::clone(&self.root);
        let mut walked = Vec::with_capacity(names.len());
        for name in names {
            let entry = self.directory(&current.dir, name)?;
            walked.push(name.clone());
            current = self.hold(&walked, &current, name, entry.identity)?;
        }
        Ok(current)
    }

    /// The entry `name` in `dir`, if it is on the root's volume, the one
    /// `space` measures.
    fn look(&self, dir: &H::Dir, name: &StoreName) -> Result<Status, Miss> {
        let entry = self.host.entry(dir, name.as_str())?;
        if entry.identity.device == self.root.identity.device {
            Ok(entry)
        } else {
            Err(Miss::Unusable)
        }
    }

    /// The directory `name` in `dir`.
    fn directory(&self, dir: &H::Dir, name: &StoreName) -> Result<Status, Miss> {
        let entry = self.look(dir, name)?;
        match entry.kind {
            Kind::Dir => Ok(entry),
            Kind::Link => Err(Miss::Link),
            Kind::File | Kind::Special => Err(Miss::Unusable),
        }
    }

    /// Why a call on the directory `name` in `dir` failed. An entry
    /// exchanged for a link since the look is told as one.
    fn missed(&self, dir: &H::Dir, name: &StoreName, error: io::Error) -> Miss {
        match self.host.entry(dir, name.as_str()) {
            Ok(entry) if entry.kind == Kind::Link => Miss::Link,
            _ => error.into(),
        }
    }

    /// The one handle on the directory `seen`, which is `name` in `parent`
    /// and `walked` from the root: the held one, or a new one from now on.
    fn hold(
        &self,
        walked: &[StoreName],
        parent: &Held<H::Dir>,
        name: &StoreName,
        seen: Identity,
    ) -> Result<Shared<H>, Miss> {
        // Locked until the handle is in the table, so two calls never open
        // two, and `settle` sees every handle opened before a removal.
        let mut handles = self.handles();
        if let Some(held) = handles.get(walked) {
            // Another directory under the name is not one this driver made.
            return (held.identity == seen)
                .then(|| Arc::clone(held))
                .ok_or(Miss::Unusable);
        }
        if handles.len() >= MAX_HELD {
            return Err(Miss::Unusable);
        }
        let dir = self
            .host
            .open_dir(&parent.dir, name.as_str())
            .map_err(|error| self.missed(&parent.dir, name, error))?;
        let status = self.host.dir_status(&dir)?;
        // The number alone is not enough: one freed since the look can be
        // given to an object of another kind.
        if status.kind != Kind::Dir || status.identity != seen {
            return Err(Miss::Unusable);
        }
        let held = Arc::new(Held {
            dir,
            identity: seen,
        });
        handles.insert(walked.to_vec(), Arc::clone(&held));
        Ok(held)
    }

    /// After a change that may have ended the directory held under `dir`,
    /// whose parent the change was made in: drops its handle, and those
    /// below it, if it is no longer there.
    ///
    /// By now another call may have made a directory of that name, changed
    /// it and hold it. So what is compared is the object, never the name:
    /// the handle of the directory that is there is kept. A held handle
    /// keeps its object's number from being used again. If the look fails,
    /// the handle is kept, and calls through it are refused until a later
    /// change settles it.
    fn settle(&self, dir: &StoreDir, parent: &Shared<H>) {
        let Some((name, above)) = dir.names().split_last() else {
            return;
        };
        let mut handles = self.handles();
        // If the parent itself was made again since, what is held below
        // that name is not from this change's parent.
        let same_parent = above.is_empty()
            || handles
                .get(above)
                .is_some_and(|now| Arc::ptr_eq(now, parent));
        let Some(held) = handles.get(dir.names()).filter(|_| same_parent) else {
            return;
        };
        let ended = match self.host.entry(&parent.dir, name.as_str()) {
            Ok(entry) => entry.identity != held.identity,
            Err(error) => error.kind() == ErrorKind::NotFound,
        };
        if ended {
            handles.retain(|walked, _| !walked.starts_with(dir.names()));
        }
    }

    /// The directory that holds `dir`, and `dir`'s name in it.
    fn parent<'a>(&self, dir: &'a StoreDir) -> Result<(Shared<H>, &'a StoreName), Miss> {
        // A `StoreDir` has at least one component.
        let (name, parent) = dir.names().split_last().ok_or(Miss::Unusable)?;
        Ok((self.walk(parent)?, name))
    }

    /// The regular file `name` in `dir`, for a call named `op`.
    fn file(&self, dir: &H::Dir, name: &StoreName, op: DiskOp) -> Result<Status, DiskError> {
        let entry = self.look(dir, name).map_err(|miss| miss.of(op))?;
        match entry.kind {
            Kind::File => Ok(entry),
            Kind::Dir => Err(DiskError::IsDir),
            Kind::Link => Err(DiskError::IsLink),
            Kind::Special => Err(DiskError::Io { op }),
        }
    }

    /// Why `op` failed on the entry `name` in `dir`, a file at the look
    /// before it. An entry exchanged since is told as what it is now.
    fn refused(&self, dir: &H::Dir, name: &StoreName, op: DiskOp, error: &io::Error) -> DiskError {
        match error.kind() {
            ErrorKind::NotFound => return DiskError::NotFound,
            ErrorKind::IsADirectory => return DiskError::IsDir,
            _ => {}
        }
        match self.host.entry(dir, name.as_str()).map(|entry| entry.kind) {
            Ok(Kind::Link) => DiskError::IsLink,
            Ok(Kind::Dir) => DiskError::IsDir,
            Ok(Kind::File | Kind::Special) | Err(_) => DiskError::Io { op },
        }
    }

    /// Why an exclusive creation of `name` in `dir` failed.
    fn not_created(
        &self,
        dir: &H::Dir,
        name: &StoreName,
        op: DiskOp,
        error: &io::Error,
    ) -> DiskError {
        if error.kind() != ErrorKind::AlreadyExists {
            return full_or(error, op);
        }
        match self.host.entry(dir, name.as_str()) {
            Ok(entry) if entry.kind == Kind::Link => DiskError::IsLink,
            Ok(_) => DiskError::Exists,
            // It was there when the creation was refused.
            Err(error) if error.kind() == ErrorKind::NotFound => DiskError::Exists,
            Err(_) => DiskError::Io { op },
        }
    }
}

/// The failure of `op`, whatever the cause.
fn failed(op: DiskOp) -> impl Fn(io::Error) -> DiskError {
    move |_| DiskError::Io { op }
}

/// `NoSpace` for a full volume or a used-up quota, or the failure of `op`.
fn full_or(error: &io::Error, op: DiskOp) -> DiskError {
    match error.kind() {
        ErrorKind::StorageFull | ErrorKind::QuotaExceeded => DiskError::NoSpace,
        _ => DiskError::Io { op },
    }
}

impl<H: Host> Disk for Driver<H> {
    fn read(&self, path: &StorePath, range: ReadRange) -> Result<Vec<u8>, DiskError> {
        const OP: DiskOp = DiskOp::Read;
        if let ReadRange::Part { offset, len } = range {
            offset.checked_add(len).ok_or(DiskError::TooLarge)?;
        }
        let dir = self.walk(path.dir().names()).map_err(|miss| miss.of(OP))?;
        let entry = self.file(&dir.dir, path.name(), OP)?;
        let file = self
            .host
            .open_file(&dir.dir, path.name().as_str())
            .map_err(|error| self.refused(&dir.dir, path.name(), OP, &error))?;
        let status = self.host.file_status(&file).map_err(failed(OP))?;
        if status.kind != Kind::File || status.identity != entry.identity {
            return Err(DiskError::Io { op: OP });
        }
        match range {
            ReadRange::Whole { max } => {
                if status.size > max {
                    return Err(DiskError::TooLarge);
                }
                // One byte more than `max` shows a file that grew. No file
                // is longer than the largest `max`, so there the sum may
                // saturate.
                let limit = max.saturating_add(1);
                let bytes = self.host.read(&file, 0, limit).map_err(failed(OP))?;
                match u64::try_from(bytes.len()) {
                    Ok(len) if len == status.size => Ok(bytes),
                    // Short, or grown: a failure, never a result.
                    Ok(len) if len <= max => Err(DiskError::Io { op: OP }),
                    _ => Err(DiskError::TooLarge),
                }
            }
            ReadRange::Part { offset, len } => {
                let wanted = status.size.saturating_sub(offset).min(len);
                if wanted == 0 {
                    return Ok(Vec::new());
                }
                let bytes = self.host.read(&file, offset, wanted).map_err(failed(OP))?;
                // Short inside the file is a failure, never a result.
                if u64::try_from(bytes.len()) == Ok(wanted) {
                    Ok(bytes)
                } else {
                    Err(DiskError::Io { op: OP })
                }
            }
        }
    }

    fn create(&self, path: &StorePath, bytes: &[u8], d: Durability) -> Result<(), DiskError> {
        const OP: DiskOp = DiskOp::Create;
        let dir = self
            .walk(path.dir().names())
            .map_err(|miss| miss.of_new(OP))?;
        let file = self
            .host
            .create_file(&dir.dir, path.name().as_str())
            .map_err(|error| self.not_created(&dir.dir, path.name(), OP, &error))?;
        self.host
            .write(&file, bytes)
            .map_err(|error| full_or(&error, DiskOp::Write))?;
        match d {
            Durability::Unsynced => Ok(()),
            // A full volume found here is a failed sync all the same: the
            // bytes are not durable.
            Durability::Synced => self.host.sync_file(&file).map_err(failed(DiskOp::Sync)),
        }
    }

    fn create_dir(&self, dir: &StoreDir) -> Result<(), DiskError> {
        const OP: DiskOp = DiskOp::CreateDir;
        let (parent, name) = self.parent(dir).map_err(|miss| miss.of_new(OP))?;
        let made = self.host.make_dir(&parent.dir, name.as_str());
        // A handle still held under the name can be on a directory whose
        // removal was reported as failed. A name that was taken ended none.
        if !matches!(&made, Err(error) if error.kind() == ErrorKind::AlreadyExists) {
            self.settle(dir, &parent);
        }
        made.map_err(|error| self.not_created(&parent.dir, name, OP, &error))
    }

    fn rename(&self, dir: &StoreDir, from: &StoreName, to: &StoreName) -> Result<(), DiskError> {
        const OP: DiskOp = DiskOp::Rename;
        let dir = self.walk(dir.names()).map_err(|miss| miss.of(OP))?;
        self.file(&dir.dir, from, OP)?;
        match self.file(&dir.dir, to, OP) {
            Ok(_) | Err(DiskError::NotFound) => {}
            Err(error) => return Err(error),
        }
        self.host
            .rename(&dir.dir, from.as_str(), to.as_str())
            .map_err(|error| self.refused(&dir.dir, from, OP, &error))
    }

    fn sync_dir(&self, dir: &StoreDir) -> Result<(), DiskError> {
        const OP: DiskOp = DiskOp::SyncDir;
        let dir = self.walk(dir.names()).map_err(|miss| miss.of(OP))?;
        self.host.sync_dir(&dir.dir).map_err(failed(OP))
    }

    fn remove(&self, path: &StorePath) -> Result<(), DiskError> {
        const OP: DiskOp = DiskOp::Remove;
        let dir = self.walk(path.dir().names()).map_err(|miss| miss.of(OP))?;
        self.file(&dir.dir, path.name(), OP)?;
        self.host
            .remove_file(&dir.dir, path.name().as_str())
            .map_err(|error| self.refused(&dir.dir, path.name(), OP, &error))
    }

    fn remove_dir(&self, dir: &StoreDir) -> Result<(), DiskError> {
        const OP: DiskOp = DiskOp::RemoveDir;
        let (parent, name) = self.parent(dir).map_err(|miss| miss.of(OP))?;
        self.directory(&parent.dir, name)
            .map_err(|miss| miss.of(OP))?;
        let removed = self.host.remove_dir(&parent.dir, name.as_str());
        // rmdir(2): POSIX allows either.
        if matches!(&removed, Err(error) if matches!(
            error.kind(),
            ErrorKind::DirectoryNotEmpty | ErrorKind::AlreadyExists
        )) {
            return Err(DiskError::NotEmpty);
        }
        // Another failure can hide a removal that took effect.
        self.settle(dir, &parent);
        removed.map_err(|error| self.missed(&parent.dir, name, error).of(OP))
    }

    fn list(
        &self,
        dir: &StoreDir,
        after: Option<&StoreName>,
        max: u32,
    ) -> Result<Vec<(StoreName, EntryKind)>, DiskError> {
        const OP: DiskOp = DiskOp::List;
        let dir = self.walk(dir.names()).map_err(|miss| miss.of(OP))?;
        // The system gives no order, so every call reads all the names and
        // keeps the first `max` after `after`.
        let mut page = BTreeMap::new();
        let mut unlisted = 0;
        for entry in self.host.entries(&dir.dir).map_err(failed(OP))? {
            let (name, kind) = entry.map_err(failed(OP))?;
            if name == "." || name == ".." {
                continue;
            }
            // The driver writes no name a `StoreName` cannot hold. One that
            // is there is counted: failing would keep the caller from every
            // other entry for as long as it stays.
            let Some(name) = name.to_str().and_then(StoreName::new) else {
                unlisted += 1;
                continue;
            };
            if after.is_some_and(|after| name <= *after) {
                continue;
            }
            let kind = match kind {
                Kind::File => EntryKind::File,
                Kind::Dir => EntryKind::Dir,
                Kind::Link | Kind::Special => EntryKind::Other,
            };
            page.insert(name, kind);
            if u32::try_from(page.len()).map_or(true, |len| len > max) {
                page.pop_last();
            }
        }
        if after.is_none() {
            self.unlisted.fetch_add(unlisted, Ordering::Relaxed);
        }
        Ok(page.into_iter().collect())
    }

    fn space(&self) -> Result<Space, DiskError> {
        self.host
            .available(&self.root.dir)
            .map(|available| Space { available })
            .map_err(failed(DiskOp::Space))
    }
}
