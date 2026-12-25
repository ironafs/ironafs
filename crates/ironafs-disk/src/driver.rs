// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The driver: how each `Disk` and `RootWriter` call is made of file calls,
//! and what each failure means (seams and scheduling specification, 5.5).
//!
//! - **Confinement.** Every call on the clean tree walks its path from the
//!   root's handle, one component at a time, refuses a link at each, and
//!   closes what it opened before it returns. An opened handle is used only
//!   if it is the object the look at the entry saw.
//! - **One handle is kept, the root's,** open from the construction on. So
//!   every sync of the root goes through a handle that was open when each
//!   change was made (5.5, point 3). Nothing else is ever synced but the
//!   temporary of [`RootWriter::replace_root`].
//! - **One volume.** An entry on another volume than the root's is not
//!   used, so the free space of the root's is that of every write (5.5,
//!   point 10).
//! - **A failure is reported, never retried.** After a failed sync the
//!   caller writes a new file (5.5, point 4).

use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::fs::File;
use std::io::{self, ErrorKind};
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use ironafs_cache::{
    CLEAN_DIR, Disk, DiskError, DiskOp, EntryKind, ReadRange, RootPage, RootRecord, RootReplace,
    RootTemp, RootWriter, Space, StoreDir, StoreName, StorePath,
};
use ironafs_os::wipe;

use crate::host::{Host, Identity, Kind, Refused, Status};

mod construction;

use construction::{OpenError, check_own};

#[cfg(test)]
mod tests;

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

impl From<Refused> for Miss {
    fn from(refused: Refused) -> Self {
        match refused {
            Refused::Link => Self::Link,
            Refused::Io(error) => error.into(),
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

/// The state directory: its root's one handle, and the file calls that
/// start from it.
struct State<H: Host> {
    host: H,
    root: H::Dir,
    /// The root's volume, the one `space` measures.
    device: u64,
}

/// The shared half of the driver over the file calls of `H`: the clean
/// tree, and reading the root.
pub(crate) struct Driver<H: Host> {
    state: Arc<State<H>>,
    unlisted: AtomicU64,
}

/// The half that changes and syncs the root. [`Driver::open`] makes the
/// only one, so it must stay without `Clone` and without another
/// constructor.
pub(crate) struct RootHandle<H: Host> {
    state: Arc<State<H>>,
}

impl<H: Host> Driver<H> {
    /// Opens the state directory at `path` for this process alone, checks
    /// that no other account can reach or exchange it ([`construction`]).
    /// The lock lasts as long as either half. It makes
    /// nothing, neither the state directory nor anything in it.
    ///
    /// # Errors
    ///
    /// An [`OpenError`]; nothing was changed.
    pub(crate) fn open(host: H, path: &Path) -> Result<(Self, RootHandle<H>), OpenError> {
        let state = Arc::new(construction::construct(host, path)?);
        let driver = Self {
            state: Arc::clone(&state),
            unlisted: AtomicU64::new(0),
        };
        Ok((driver, RootHandle { state }))
    }

    /// How many entries listings have left out because no [`StoreName`]
    /// holds their names. Each listing counts an entry once, on its first
    /// page.
    pub(crate) fn unlisted(&self) -> u64 {
        self.unlisted.load(Ordering::Relaxed)
    }
}

impl<H: Host> State<H> {
    /// The directory `names` leads to from the clean tree's top, checked at
    /// every component.
    fn walk(&self, names: &[StoreName]) -> Result<H::Dir, Miss> {
        let (mut current, _) = self.enter(&self.root, CLEAN_DIR)?;
        for name in names {
            (current, _) = self.enter(&current, name.as_str())?;
        }
        Ok(current)
    }

    /// Opens the directory `name` in `dir`, and says what the handle is.
    fn enter(&self, dir: &H::Dir, name: &str) -> Result<(H::Dir, Status), Miss> {
        let entry = self.directory(dir, name)?;
        let opened = self.host.open_dir(dir, name)?;
        match identify(&self.host, opened, entry.identity).map_err(|_| Miss::Unusable)? {
            Opened::Same(opened, status) => Ok((opened, status)),
            Opened::NoDirectory | Opened::Another => Err(Miss::Unusable),
        }
    }

    /// The directory that holds `dir`, and `dir`'s name in it.
    fn parent<'a>(&self, dir: &'a StoreDir) -> Result<(H::Dir, &'a str), Miss> {
        // A `StoreDir` has at least one component.
        let (name, parent) = dir.names().split_last().ok_or(Miss::Unusable)?;
        Ok((self.walk(parent)?, name.as_str()))
    }

    /// The entry `name` in `dir`, if it is on the root's volume.
    fn look(&self, dir: &H::Dir, name: &str) -> Result<Status, Miss> {
        let entry = self.host.entry(dir, name)?;
        if entry.identity.device == self.device {
            Ok(entry)
        } else {
            Err(Miss::Unusable)
        }
    }

    /// The directory `name` in `dir`.
    fn directory(&self, dir: &H::Dir, name: &str) -> Result<Status, Miss> {
        let entry = self.look(dir, name)?;
        match entry.kind {
            Kind::Dir => Ok(entry),
            Kind::Link => Err(Miss::Link),
            Kind::File | Kind::Special => Err(Miss::Unusable),
        }
    }

    /// The regular file `name` in `dir`, for a call named `op`.
    fn file(&self, dir: &H::Dir, name: &str, op: DiskOp) -> Result<Status, DiskError> {
        let entry = self.look(dir, name).map_err(|miss| miss.of(op))?;
        regular(entry.kind, op).map(|()| entry)
    }

    /// Why an exclusive creation of `name` in `dir` failed.
    fn not_created(&self, dir: &H::Dir, name: &str, op: DiskOp, error: &io::Error) -> DiskError {
        if error.kind() != ErrorKind::AlreadyExists {
            return full_or(error, op);
        }
        match self.look(dir, name) {
            Ok(entry) if entry.kind == Kind::Link => DiskError::IsLink,
            // It was there when the creation was refused.
            Ok(_) | Err(Miss::NotFound) => DiskError::Exists,
            Err(miss) => miss.of_new(op),
        }
    }

    /// Reads `range` of the file `name` in `dir`.
    fn read(&self, dir: &H::Dir, name: &str, range: ReadRange) -> Result<Vec<u8>, DiskError> {
        const OP: DiskOp = DiskOp::Read;
        let entry = self.file(dir, name, OP)?;
        let file = self
            .host
            .open_file(dir, name)
            .map_err(|refused| Miss::from(refused).of(OP))?;
        let status = self.host.file_status(&file).map_err(failed(OP))?;
        regular(status.kind, OP)?;
        if status.identity != entry.identity {
            return Err(DiskError::Io { op: OP });
        }
        let (offset, wanted, probe) = match range {
            ReadRange::Whole { max } if status.size > max => return Err(DiskError::TooLarge),
            // One byte more than the file has shows one that grew.
            ReadRange::Whole { .. } => (0, status.size, 1),
            ReadRange::Part { offset, len } => {
                (offset, status.size.saturating_sub(offset).min(len), 0)
            }
        };
        let failure = DiskError::Io { op: OP };
        let wanted = usize::try_from(wanted).map_err(|_| failure)?;
        let capacity = wanted.checked_add(probe).ok_or(failure)?;
        if capacity == 0 {
            return Ok(Vec::new());
        }
        let mut bytes = Vec::new();
        bytes.try_reserve_exact(capacity).map_err(|_| failure)?;
        bytes.resize(capacity, 0);
        self.fill(&file, offset, &mut bytes, wanted)?;
        bytes.truncate(wanted);
        Ok(bytes)
    }

    /// Reads `file` from `offset` into `bytes`. If that does not give
    /// exactly `wanted` bytes, the file changed or the read failed: what was
    /// read may be a part of a secret, and is wiped.
    fn fill(
        &self,
        file: &File,
        offset: u64,
        bytes: &mut [u8],
        wanted: usize,
    ) -> Result<(), DiskError> {
        match self.host.read(file, offset, bytes) {
            Ok(len) if len == wanted => Ok(()),
            _ => {
                wipe(bytes);
                Err(DiskError::Io { op: DiskOp::Read })
            }
        }
    }

    /// Creates the file `name` in `dir` with `bytes`, and gives the handle
    /// that wrote them.
    fn create(&self, dir: &H::Dir, name: &str, bytes: &[u8]) -> Result<File, DiskError> {
        let file = self
            .host
            .create_file(dir, name)
            .map_err(|error| self.not_created(dir, name, DiskOp::Create, &error))?;
        self.host
            .write(&file, bytes)
            .map_err(|error| full_or(&error, DiskOp::Write))?;
        Ok(file)
    }

    /// Replaces the file `to`, or nothing, with the file `from`.
    fn rename(&self, dir: &H::Dir, from: &str, to: &str) -> Result<(), DiskError> {
        const OP: DiskOp = DiskOp::Rename;
        self.file(dir, from, OP)?;
        match self.file(dir, to, OP) {
            Ok(_) | Err(DiskError::NotFound) => {}
            Err(error) => return Err(error),
        }
        self.host
            .rename(dir, from, to)
            .map_err(|error| refused(OP, &error))
    }

    /// Removes the file `name` in `dir`.
    fn remove(&self, dir: &H::Dir, name: &str) -> Result<(), DiskError> {
        const OP: DiskOp = DiskOp::Remove;
        self.file(dir, name, OP)?;
        self.host
            .remove_file(dir, name)
            .map_err(|error| refused(OP, &error))
    }

    /// The first `max` entries of `dir`, in the order of what `pick` makes
    /// of their names. It is given every name but `.` and `..`, and leaves
    /// one out with `None`.
    fn page<T: Ord>(
        &self,
        dir: &H::Dir,
        max: u32,
        mut pick: impl FnMut(&OsStr) -> Option<T>,
    ) -> Result<Vec<(T, EntryKind)>, DiskError> {
        const OP: DiskOp = DiskOp::List;
        // The system gives no order, so every call reads all the names.
        let mut page = BTreeMap::new();
        for entry in self.host.entries(dir).map_err(failed(OP))? {
            let (name, kind) = entry.map_err(failed(OP))?;
            if name == "." || name == ".." {
                continue;
            }
            let Some(picked) = pick(&name) else {
                continue;
            };
            let kind = match kind {
                Kind::File => EntryKind::File,
                Kind::Dir => EntryKind::Dir,
                Kind::Link | Kind::Special => EntryKind::Other,
            };
            page.insert(picked, kind);
            if u32::try_from(page.len()).map_or(true, |len| len > max) {
                page.pop_last();
            }
        }
        Ok(page.into_iter().collect())
    }
}

/// What a handle just opened is, against the directory the look saw.
enum Opened<D> {
    Same(D, Status),
    NoDirectory,
    Another,
}

/// Compares `opened` with the directory that a look saw as `seen`.
fn identify<H: Host>(host: &H, opened: H::Dir, seen: Identity) -> io::Result<Opened<H::Dir>> {
    let status = host.dir_status(&opened)?;
    // The number alone is not enough: one freed since the look can be given
    // to an object of another kind.
    Ok(if status.kind != Kind::Dir {
        Opened::NoDirectory
    } else if status.identity == seen {
        Opened::Same(opened, status)
    } else {
        Opened::Another
    })
}

/// Refuses what is not a regular file, for a call named `op`.
fn regular(kind: Kind, op: DiskOp) -> Result<(), DiskError> {
    match kind {
        Kind::File => Ok(()),
        Kind::Dir => Err(DiskError::IsDir),
        Kind::Link => Err(DiskError::IsLink),
        Kind::Special => Err(DiskError::Io { op }),
    }
}

/// Why `op`, a rename or a removal, failed on what were files at the look
/// before it. Only an error that says the call was refused is told as more
/// than `Io`: after any other the effect is uncertain, and a look at the
/// entry now could not say what the call met.
fn refused(op: DiskOp, error: &io::Error) -> DiskError {
    match error.kind() {
        ErrorKind::NotFound => DiskError::NotFound,
        // A directory in place of the target, or of the source.
        ErrorKind::IsADirectory | ErrorKind::NotADirectory => DiskError::IsDir,
        _ => DiskError::Io { op },
    }
}

/// Refuses a range whose end is past the largest offset.
fn bounded(range: ReadRange) -> Result<ReadRange, DiskError> {
    if let ReadRange::Part { offset, len } = range {
        offset.checked_add(len).ok_or(DiskError::TooLarge)?;
    }
    Ok(range)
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
        let range = bounded(range)?;
        let dir = self
            .state
            .walk(path.dir().names())
            .map_err(|miss| miss.of(DiskOp::Read))?;
        self.state.read(&dir, path.name().as_str(), range)
    }

    fn create(&self, path: &StorePath, bytes: &[u8]) -> Result<(), DiskError> {
        let dir = self
            .state
            .walk(path.dir().names())
            .map_err(|miss| miss.of_new(DiskOp::Create))?;
        self.state
            .create(&dir, path.name().as_str(), bytes)
            .map(|_| ())
    }

    fn create_dir(&self, dir: &StoreDir) -> Result<(), DiskError> {
        const OP: DiskOp = DiskOp::CreateDir;
        let (parent, name) = self.state.parent(dir).map_err(|miss| miss.of_new(OP))?;
        self.state
            .host
            .make_dir(&parent, name)
            .map_err(|error| self.state.not_created(&parent, name, OP, &error))
    }

    fn rename(&self, dir: &StoreDir, from: &StoreName, to: &StoreName) -> Result<(), DiskError> {
        let dir = self
            .state
            .walk(dir.names())
            .map_err(|miss| miss.of(DiskOp::Rename))?;
        self.state.rename(&dir, from.as_str(), to.as_str())
    }

    fn remove(&self, path: &StorePath) -> Result<(), DiskError> {
        let dir = self
            .state
            .walk(path.dir().names())
            .map_err(|miss| miss.of(DiskOp::Remove))?;
        self.state.remove(&dir, path.name().as_str())
    }

    fn remove_dir(&self, dir: &StoreDir) -> Result<(), DiskError> {
        const OP: DiskOp = DiskOp::RemoveDir;
        let state = &self.state;
        let (parent, name) = state.parent(dir).map_err(|miss| miss.of(OP))?;
        state.directory(&parent, name).map_err(|miss| miss.of(OP))?;
        state
            .host
            .remove_dir(&parent, name)
            .map_err(|error| match error.kind() {
                // rmdir(2): POSIX allows either.
                ErrorKind::DirectoryNotEmpty | ErrorKind::AlreadyExists => DiskError::NotEmpty,
                _ => Miss::from(error).of(OP),
            })
    }

    fn list(
        &self,
        dir: Option<&StoreDir>,
        after: Option<&StoreName>,
        max: u32,
    ) -> Result<Vec<(StoreName, EntryKind)>, DiskError> {
        let dir = self
            .state
            .walk(dir.map_or(&[], StoreDir::names))
            .map_err(|miss| miss.of(DiskOp::List))?;
        let mut unlisted = 0;
        let page = self.state.page(&dir, max, |name| {
            // The driver writes no name a `StoreName` cannot hold. One that
            // is there is counted: failing would keep the caller from every
            // other entry for as long as it stays.
            let name = name.to_str().and_then(StoreName::new);
            if name.is_none() {
                unlisted += 1;
            }
            name.filter(|name| after.is_none_or(|after| name > after))
        })?;
        if after.is_none() {
            self.unlisted.fetch_add(unlisted, Ordering::Relaxed);
        }
        Ok(page)
    }

    fn read_root(&self, record: RootRecord, range: ReadRange) -> Result<Vec<u8>, DiskError> {
        self.state
            .read(&self.state.root, record.name(), bounded(range)?)
    }

    fn list_root(&self, page: RootPage, max: u32) -> Result<Vec<(RootTemp, EntryKind)>, DiskError> {
        self.state.page(&self.state.root, max, |name| {
            let temp = name.to_str().and_then(RootTemp::parse)?;
            let wanted = match page {
                RootPage::First(family) => temp.family() == family,
                RootPage::After(last) => temp.family() == last.family() && temp > last,
            };
            wanted.then_some(temp)
        })
    }

    fn space(&self) -> Result<Space, DiskError> {
        self.state
            .host
            .available(&self.state.root)
            .map(|available| Space { available })
            .map_err(failed(DiskOp::Space))
    }
}

impl<H: Host> RootHandle<H> {
    /// Syncs the root, as the last step of each change.
    fn sync(&self) -> Result<(), DiskError> {
        self.state
            .host
            .sync_dir(&self.state.root)
            .map_err(failed(DiskOp::SyncDir))
    }
}

impl<H: Host> RootWriter for RootHandle<H> {
    fn replace_root(&mut self, replace: RootReplace, bytes: &[u8]) -> Result<(), DiskError> {
        let State { host, root, .. } = &*self.state;
        let temp = replace.temp().name();
        let file = self.state.create(root, &temp, bytes)?;
        // A full volume found here is a failed sync all the same: the bytes
        // are not durable.
        host.sync_file(&file).map_err(failed(DiskOp::Sync))?;
        drop(file);
        self.state.rename(root, &temp, replace.record().name())?;
        self.sync()
    }

    fn remove_root(&mut self, temp: RootTemp) -> Result<(), DiskError> {
        self.state.remove(&self.state.root, &temp.name())?;
        self.sync()
    }

    fn make_clean(&mut self) -> Result<(), DiskError> {
        const OP: DiskOp = DiskOp::CreateDir;
        let State { host, root, .. } = &*self.state;
        match host.make_dir(root, CLEAN_DIR) {
            Ok(()) => self.sync(),
            Err(error) if error.kind() == ErrorKind::AlreadyExists => {
                let entered = self.state.enter(root, CLEAN_DIR);
                let (_, status) = entered.map_err(|miss| miss.of_new(OP))?;
                check_own(status, host.account()).map_err(|_| DiskError::Io { op: OP })
            }
            Err(error) => {
                let failure = full_or(&error, OP);
                if matches!(failure, DiskError::Io { .. }) {
                    // It may have been made. Its write error, if there is
                    // one, must not be left for a record's sync to report.
                    let _ = self.sync();
                }
                Err(failure)
            }
        }
    }
}
