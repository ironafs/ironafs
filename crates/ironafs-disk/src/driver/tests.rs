// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The driver against a real directory of the system the tests run on, by
//! plain paths. [`Recorder`] passes each file call on, writes it down and
//! can make one fail.

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::fs::{self, DirBuilder, File, TryLockError};
use std::io::{self, ErrorKind};
use std::os::fd::{AsRawFd, RawFd};
use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

use ironafs_cache::{Disk, ReadRange, RootWriter, StoreDir, StoreName, StorePath};

use super::{Driver, RootHandle};
use crate::host::{Host, Kind, Refused, Status};

mod calls;
mod conformance;
mod failures;
mod links;
mod opening;
mod root;
mod std_host;
mod volume;

use std_host::{HeldDir, StdHost};

/// The whole of a file: none of these tests writes a longer one.
const WHOLE: ReadRange = ReadRange::Whole { max: 1 << 20 };

/// A directory can inherit this bit without granting its group any rights.
const SET_GROUP_ID: u32 = 0o2000;

/// A state directory for one test, removed with everything in it.
struct Scratch {
    base: PathBuf,
}

impl Scratch {
    fn new() -> Self {
        Self::under(&std::env::temp_dir())
    }

    fn under(parent: &Path) -> Self {
        static COUNT: AtomicU32 = AtomicU32::new(0);
        let count = COUNT.fetch_add(1, Ordering::Relaxed);
        // The driver follows no link on the way to its directory.
        let parent = parent.canonicalize().unwrap();
        let base = parent.join(format!("ironafs-disk-{}-{count}", std::process::id()));
        for dir in [base.clone(), base.join("state")] {
            DirBuilder::new().mode(0o700).create(dir).unwrap();
        }
        Self { base }
    }

    fn root(&self) -> PathBuf {
        self.base.join("state")
    }

    /// The path of `below` in the clean tree.
    fn at(&self, below: &str) -> PathBuf {
        self.root().join("clean").join(below)
    }

    /// A driver whose clean tree is made.
    fn driver(&self) -> Driver<StdHost> {
        let (driver, mut root) = Driver::open(StdHost, &self.root()).unwrap();
        root.make_clean().unwrap();
        driver
    }

    /// The same with its calls recorded from then on.
    fn recorded(&self) -> (Driver<Recorder>, Recorder) {
        let (driver, _, recorder) = self.recorded_root();
        (driver, recorder)
    }

    /// The same with the root's handle.
    fn recorded_root(&self) -> (Driver<Recorder>, RootHandle<Recorder>, Recorder) {
        let recorder = Recorder::default();
        let (driver, mut root) = Driver::open(recorder.clone(), &self.root()).unwrap();
        root.make_clean().unwrap();
        recorder.take();
        (driver, root, recorder)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        // A leftover directory fails no later test: no name is used twice.
        let _ = fs::remove_dir_all(&self.base);
    }
}

fn dir(path: &str) -> StoreDir {
    StoreDir::parse(path).unwrap()
}

fn name(name: &str) -> StoreName {
    StoreName::new(name).unwrap()
}

fn file(parent: &str, file: &str) -> StorePath {
    StorePath::new(dir(parent), name(file))
}

/// A driver over a state directory that holds the directory `d`.
fn with_dir(scratch: &Scratch) -> Driver<StdHost> {
    let driver = scratch.driver();
    driver.create_dir(&dir("d")).unwrap();
    driver
}

fn put(driver: &impl Disk, path: &StorePath, bytes: &[u8]) {
    driver.create(path, bytes).unwrap();
}

/// Makes a pipe at `path`: an open of it that waits never returns here.
#[expect(
    clippy::disallowed_types,
    reason = "rule 7: the standard library makes no pipe with a name; the child's clock and \
              randomness are not inputs to any assertion"
)]
fn make_pipe(path: &Path) {
    let made = std::process::Command::new("mkfifo")
        .arg(path)
        .status()
        .unwrap();
    assert!(made.success());
}

/// Something to do just before or just after a call.
type Action = Box<dyn FnOnce() + Send>;

/// What to do at calls. A key is a call's name, for the next such call, or
/// the name and the last operand, for the next one on that entry.
type At<T> = BTreeMap<&'static str, T>;

#[derive(Default)]
struct Script {
    log: Vec<String>,
    fail: At<ErrorKind>,
    before: At<Action>,
    /// The opens that refuse a link.
    link: BTreeSet<&'static str>,
    /// What the handle a call looks at is shown to be.
    shown: At<Kind>,
    /// The permissions the next look at a handle reports.
    mode: At<u32>,
    /// The size the next look at an open file reports.
    size: Option<u64>,
    /// An extra file name for the next listing.
    extra_name: Option<OsString>,
    /// The directory shown as belonging to this account.
    owner: Option<(&'static str, u32)>,
    /// Each open file's number, by its descriptor.
    files: BTreeMap<RawFd, u32>,
    /// The entries and directories shown as on another volume.
    elsewhere: Vec<String>,
    /// The account the daemon is shown to run as.
    account: Option<u32>,
}

/// The key of `keys` that means the call `call` with `operands`.
fn key<'a>(
    mut keys: impl Iterator<Item = &'a &'static str>,
    call: &str,
    operands: &str,
) -> Option<&'static str> {
    let last = operands.rsplit(' ').next().unwrap();
    keys.find(|key| match key.split_once(' ') {
        Some((name, entry)) => name == call && entry == last,
        None => **key == call,
    })
    .copied()
}

fn take_at<T>(map: &mut At<T>, call: &str, operands: &str) -> Option<T> {
    let key = key(map.keys(), call, operands)?;
    map.remove(key)
}

/// [`StdHost`] with its calls written down. A handle on a directory is
/// logged by the name it was opened by, the state directory's being
/// `state`. Files are numbered, from 0. No lock is held while an action
/// runs, so an action can use the driver.
#[derive(Clone, Default)]
struct Recorder {
    script: Arc<Mutex<Script>>,
    /// The directories open now.
    open: Arc<AtomicU32>,
    opened_files: Arc<AtomicU32>,
}

struct Named {
    dir: HeldDir,
    name: String,
    open: Arc<AtomicU32>,
}

impl Drop for Named {
    fn drop(&mut self) {
        self.open.fetch_sub(1, Ordering::Relaxed);
    }
}

impl Recorder {
    /// The calls since the last time.
    fn take(&self) -> Vec<String> {
        std::mem::take(&mut self.script.lock().unwrap().log)
    }

    /// Makes the next `call` fail with `kind`.
    fn fail(&self, call: &'static str, kind: ErrorKind) {
        self.script.lock().unwrap().fail.insert(call, kind);
    }

    /// Shows what is named one of `names`, and nothing else, as on another
    /// volume from now on.
    fn elsewhere(&self, names: &[&str]) {
        self.script.lock().unwrap().elsewhere =
            names.iter().map(|name| (*name).to_owned()).collect();
    }

    /// Shows the daemon as running as `account`.
    fn runs_as(&self, account: u32) {
        self.script.lock().unwrap().account = Some(account);
    }

    /// Runs `action` just before the next `call`.
    fn before(&self, call: &'static str, action: impl FnOnce() + Send + 'static) {
        let mut script = self.script.lock().unwrap();
        script.before.insert(call, Box::new(action));
    }

    /// Makes the next `call`, an open, refuse its entry as a link.
    fn link(&self, call: &'static str) {
        self.script.lock().unwrap().link.insert(call);
    }

    /// Shows the directory `name` as belonging to `owner`.
    fn owned(&self, name: &'static str, owner: u32) {
        self.script.lock().unwrap().owner = Some((name, owner));
    }

    /// Shows the handle the next `call` looks at as of `kind`.
    fn show(&self, call: &'static str, kind: Kind) {
        self.script.lock().unwrap().shown.insert(call, kind);
    }

    fn mode(&self, call: &'static str, mode: u32) {
        self.script.lock().unwrap().mode.insert(call, mode);
    }

    fn file_size(&self, size: u64) {
        self.script.lock().unwrap().size = Some(size);
    }

    fn list_also(&self, name: OsString) {
        self.script.lock().unwrap().extra_name = Some(name);
    }

    /// Writes the call down, and fails it if that was asked.
    fn note(&self, call: &'static str, operands: &str) -> io::Result<()> {
        let mut script = self.script.lock().unwrap();
        script.log.push(format!("{call} {operands}"));
        let action = take_at(&mut script.before, call, operands);
        let failure = take_at(&mut script.fail, call, operands);
        drop(script);
        if let Some(action) = action {
            action();
        }
        failure.map_or(Ok(()), |kind| Err(kind.into()))
    }

    /// The same for an open, which can refuse a link.
    fn note_open(&self, call: &'static str, operands: &str) -> Result<(), Refused> {
        self.note(call, operands)?;
        let mut script = self.script.lock().unwrap();
        match key(script.link.iter(), call, operands) {
            Some(key) => {
                script.link.remove(key);
                Err(Refused::Link)
            }
            None => Ok(()),
        }
    }

    /// `status` as `call` was asked to show it.
    fn shown(&self, call: &'static str, operands: &str, mut status: Status) -> Status {
        let mut script = self.script.lock().unwrap();
        if let Some(kind) = take_at(&mut script.shown, call, operands) {
            status.kind = kind;
        }
        if let Some(mode) = take_at(&mut script.mode, call, operands) {
            status.mode = mode;
        }
        if let Some((_, owner)) = script.owner.filter(|(name, _)| *name == operands) {
            status.owner = owner;
        }
        drop(script);
        self.placed(operands, status)
    }

    /// `status` of what is named `name`, on the volume it is shown on.
    fn placed(&self, name: &str, mut status: Status) -> Status {
        let script = self.script.lock().unwrap();
        if script.elsewhere.iter().any(|shown| shown == name) {
            status.identity.device += 1;
        }
        status
    }

    /// Numbers a file just opened.
    fn number_file(&self, file: File) -> File {
        let number = self.opened_files.fetch_add(1, Ordering::Relaxed);
        let mut script = self.script.lock().unwrap();
        script.files.insert(file.as_raw_fd(), number);
        file
    }

    fn file_number(&self, file: &File) -> u32 {
        self.script.lock().unwrap().files[&file.as_raw_fd()]
    }

    fn named(&self, dir: HeldDir, name: &str) -> Named {
        self.open.fetch_add(1, Ordering::Relaxed);
        Named {
            dir,
            name: name.to_owned(),
            open: Arc::clone(&self.open),
        }
    }

    /// How many directories the driver has open.
    fn open_dirs(&self) -> u32 {
        self.open.load(Ordering::Relaxed)
    }
}

impl Host for Recorder {
    type Dir = Named;

    fn account(&self) -> u32 {
        let shown = self.script.lock().unwrap().account;
        shown.unwrap_or_else(|| StdHost.account())
    }

    fn open_top(&self) -> io::Result<Named> {
        self.note("open-top", "/")?;
        StdHost.open_top().map(|dir| self.named(dir, "/"))
    }

    fn try_lock(&self, dir: &Named) -> Result<(), TryLockError> {
        self.note("lock", &dir.name).map_err(TryLockError::Error)?;
        StdHost.try_lock(&dir.dir)
    }

    fn open_above(&self, dir: &Named, name: &str) -> Result<Named, Refused> {
        self.note_open("open-above", &format!("{} {name}", dir.name))?;
        StdHost
            .open_above(&dir.dir, name)
            .map(|dir| self.named(dir, name))
    }

    fn open_dir(&self, dir: &Named, name: &str) -> Result<Named, Refused> {
        self.note_open("open-dir", &format!("{} {name}", dir.name))?;
        StdHost
            .open_dir(&dir.dir, name)
            .map(|dir| self.named(dir, name))
    }

    fn dir_status(&self, dir: &Named) -> io::Result<Status> {
        self.note("dir-status", &dir.name)?;
        let status = StdHost.dir_status(&dir.dir)?;
        Ok(self.shown("dir-status", &dir.name, status))
    }

    fn entry(&self, dir: &Named, name: &str) -> io::Result<Status> {
        self.note("entry", &format!("{} {name}", dir.name))?;
        let status = StdHost.entry(&dir.dir, name)?;
        Ok(self.placed(name, status))
    }

    fn open_file(&self, dir: &Named, name: &str) -> Result<File, Refused> {
        self.note_open("open-file", &format!("{} {name}", dir.name))?;
        let file = StdHost.open_file(&dir.dir, name)?;
        Ok(self.number_file(file))
    }

    fn file_status(&self, file: &File) -> io::Result<Status> {
        let number = self.file_number(file).to_string();
        self.note("file-status", &number)?;
        let mut status = StdHost.file_status(file)?;
        if let Some(size) = self.script.lock().unwrap().size.take() {
            status.size = size;
        }
        Ok(self.shown("file-status", &number, status))
    }

    /// A failed read leaves what it read in `bytes`.
    fn read(&self, file: &File, offset: u64, bytes: &mut [u8]) -> io::Result<usize> {
        let operands = format!("{} {offset} {}", self.file_number(file), bytes.len());
        let noted = self.note("read", &operands);
        let len = StdHost.read(file, offset, bytes)?;
        noted.map(|()| len)
    }

    fn create_file(&self, dir: &Named, name: &str) -> io::Result<File> {
        self.note("create-file", &format!("{} {name}", dir.name))?;
        let file = StdHost.create_file(&dir.dir, name)?;
        Ok(self.number_file(file))
    }

    /// A failed write leaves the first half of the bytes.
    fn write(&self, file: &File, bytes: &[u8]) -> io::Result<()> {
        let operands = format!("{} {}", self.file_number(file), bytes.len());
        if let Err(error) = self.note("write", &operands) {
            StdHost.write(file, &bytes[..bytes.len() / 2])?;
            return Err(error);
        }
        StdHost.write(file, bytes)
    }

    fn sync_file(&self, file: &File) -> io::Result<()> {
        self.note("sync-file", &self.file_number(file).to_string())?;
        StdHost.sync_file(file)
    }

    fn sync_dir(&self, dir: &Named) -> io::Result<()> {
        self.note("sync-dir", &dir.name)?;
        StdHost.sync_dir(&dir.dir)
    }

    fn make_dir(&self, dir: &Named, name: &str) -> io::Result<()> {
        self.note("make-dir", &format!("{} {name}", dir.name))?;
        StdHost.make_dir(&dir.dir, name)
    }

    fn rename(&self, dir: &Named, from: &str, to: &str) -> io::Result<()> {
        self.note("rename", &format!("{} {from} {to}", dir.name))?;
        StdHost.rename(&dir.dir, from, to)
    }

    fn remove_file(&self, dir: &Named, name: &str) -> io::Result<()> {
        self.note("remove-file", &format!("{} {name}", dir.name))?;
        StdHost.remove_file(&dir.dir, name)
    }

    fn remove_dir(&self, dir: &Named, name: &str) -> io::Result<()> {
        self.note("remove-dir", &format!("{} {name}", dir.name))?;
        StdHost.remove_dir(&dir.dir, name)
    }

    fn entries(
        &self,
        dir: &Named,
    ) -> io::Result<impl Iterator<Item = io::Result<(OsString, Kind)>>> {
        self.note("entries", &dir.name)?;
        let entries = StdHost.entries(&dir.dir)?;
        let mut script = self.script.lock().unwrap();
        let extra = script.extra_name.take();
        let failure = take_at(&mut script.fail, "list-entry", &dir.name);
        Ok(entries
            .chain(extra.map(|name| Ok((name, Kind::File))))
            .chain(failure.map(|kind| Err(kind.into()))))
    }

    fn available(&self, dir: &Named) -> io::Result<u64> {
        self.note("available", &dir.name)?;
        Ok(1000)
    }
}
