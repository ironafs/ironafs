// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The driver against a real directory of the system the tests run on, by
//! plain paths. [`Recorder`] passes each file call on, writes it down and
//! can make one fail.

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fs::{self, File, TryLockError};
use std::io::{self, ErrorKind};
use std::os::fd::{AsRawFd, RawFd};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

use ironafs_cache::{Disk, Durability, ReadRange, StoreDir, StoreName, StorePath};

use super::Driver;
use crate::host::{Host, Kind, Status};

mod calls;
mod conformance;
mod failures;
mod handles;
mod links;
mod opening;
mod std_host;
#[cfg(target_os = "linux")]
mod volume;

use std_host::{HeldDir, StdHost};

/// The whole of a file: none of these tests writes a longer one.
const WHOLE: ReadRange = ReadRange::Whole { max: 1 << 20 };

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
        let base = parent.join(format!("ironafs-disk-{}-{count}", std::process::id()));
        fs::create_dir(&base).unwrap();
        fs::create_dir(base.join("state")).unwrap();
        Self { base }
    }

    fn root(&self) -> PathBuf {
        self.base.join("state")
    }

    /// The path of `below` in the state directory.
    fn at(&self, below: &str) -> PathBuf {
        self.root().join(below)
    }

    fn driver(&self) -> Driver<StdHost> {
        Driver::open(StdHost, &self.root()).unwrap()
    }

    /// A driver whose calls are recorded, from after its construction.
    fn recorded(&self) -> (Driver<Recorder>, Recorder) {
        let recorder = Recorder::default();
        let driver = Driver::open(recorder.clone(), &self.root()).unwrap();
        recorder.take();
        (driver, recorder)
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
    driver.create(path, bytes, Durability::Unsynced).unwrap();
}

/// Something to do just before or just after a call.
type Action = Box<dyn FnOnce() + Send>;

#[derive(Default)]
struct Script {
    log: Vec<String>,
    fail: BTreeMap<&'static str, ErrorKind>,
    before: BTreeMap<&'static str, Action>,
    after: BTreeMap<&'static str, Action>,
    /// The calls that take effect and are reported as failed.
    uncertain: BTreeMap<&'static str, ErrorKind>,
    /// What the handle a call looks at is shown to be.
    shown: BTreeMap<&'static str, Kind>,
    /// Each open file's number, by its descriptor.
    files: BTreeMap<RawFd, u32>,
    /// The entry shown as on another volume.
    elsewhere: Option<&'static str>,
}

/// [`StdHost`] with its calls written down. A handle on a directory is
/// logged by its number, in the order they were opened, the root's being 0
/// and its parent's 1. Files are numbered apart, from 0. No lock is held
/// while an action runs, so an action can use the driver.
#[derive(Clone, Default)]
struct Recorder {
    script: Arc<Mutex<Script>>,
    opened: Arc<AtomicU32>,
    opened_files: Arc<AtomicU32>,
}

struct Numbered {
    dir: HeldDir,
    number: u32,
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

    /// Shows the entries named `name` as on another volume from now on.
    fn elsewhere(&self, name: &'static str) {
        self.script.lock().unwrap().elsewhere = Some(name);
    }

    /// Runs `action` just before the next `call`.
    fn before(&self, call: &'static str, action: impl FnOnce() + Send + 'static) {
        let mut script = self.script.lock().unwrap();
        script.before.insert(call, Box::new(action));
    }

    /// Runs `action` just after the next `call` took effect.
    fn after(&self, call: &'static str, action: impl FnOnce() + Send + 'static) {
        let mut script = self.script.lock().unwrap();
        script.after.insert(call, Box::new(action));
    }

    /// Reports the next `call` as failed with `kind` after it took effect.
    fn uncertain(&self, call: &'static str, kind: ErrorKind) {
        self.script.lock().unwrap().uncertain.insert(call, kind);
    }

    /// Shows the handle the next `call` looks at as of `kind`.
    fn show(&self, call: &'static str, kind: Kind) {
        self.script.lock().unwrap().shown.insert(call, kind);
    }

    /// Writes the call down, and fails it if that was asked.
    fn note(&self, call: &'static str, operands: &str) -> io::Result<()> {
        let mut script = self.script.lock().unwrap();
        script.log.push(format!("{call} {operands}"));
        let action = script.before.remove(call);
        let failure = script.fail.remove(call);
        drop(script);
        if let Some(action) = action {
            action();
        }
        failure.map_or(Ok(()), |kind| Err(kind.into()))
    }

    /// Follows a call that took effect.
    fn done(&self, call: &'static str) -> io::Result<()> {
        let mut script = self.script.lock().unwrap();
        let action = script.after.remove(call);
        let failure = script.uncertain.remove(call);
        drop(script);
        if let Some(action) = action {
            action();
        }
        failure.map_or(Ok(()), |kind| Err(kind.into()))
    }

    /// `status` as `call` was asked to show it.
    fn shown(&self, call: &'static str, mut status: Status) -> Status {
        if let Some(kind) = self.script.lock().unwrap().shown.remove(call) {
            status.kind = kind;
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

    fn number(&self, dir: HeldDir) -> Numbered {
        let number = self.opened.fetch_add(1, Ordering::Relaxed);
        Numbered { dir, number }
    }
}

impl Host for Recorder {
    type Dir = Numbered;

    fn root_entry(&self, path: &Path) -> io::Result<Status> {
        self.note("root-entry", "state")?;
        StdHost.root_entry(path)
    }

    fn open_root(&self, path: &Path) -> io::Result<Numbered> {
        self.note("open-root", "state")?;
        StdHost.open_root(path).map(|dir| self.number(dir))
    }

    fn try_lock(&self, dir: &Numbered) -> Result<(), TryLockError> {
        self.note("lock", &dir.number.to_string())
            .map_err(TryLockError::Error)?;
        StdHost.try_lock(&dir.dir)
    }

    fn open_dir(&self, dir: &Numbered, name: &str) -> io::Result<Numbered> {
        self.note("open-dir", &format!("{} {name}", dir.number))?;
        StdHost.open_dir(&dir.dir, name).map(|dir| self.number(dir))
    }

    fn dir_status(&self, dir: &Numbered) -> io::Result<Status> {
        self.note("dir-status", &dir.number.to_string())?;
        let status = StdHost.dir_status(&dir.dir)?;
        Ok(self.shown("dir-status", status))
    }

    fn entry(&self, dir: &Numbered, name: &str) -> io::Result<Status> {
        self.note("entry", &format!("{} {name}", dir.number))?;
        let mut status = StdHost.entry(&dir.dir, name)?;
        if self.script.lock().unwrap().elsewhere == Some(name) {
            status.identity.device += 1;
        }
        Ok(status)
    }

    fn open_file(&self, dir: &Numbered, name: &str) -> io::Result<File> {
        self.note("open-file", &format!("{} {name}", dir.number))?;
        let file = StdHost.open_file(&dir.dir, name)?;
        Ok(self.number_file(file))
    }

    fn file_status(&self, file: &File) -> io::Result<Status> {
        self.note("file-status", &self.file_number(file).to_string())?;
        Ok(self.shown("file-status", StdHost.file_status(file)?))
    }

    fn read(&self, file: &File, offset: u64, limit: u64) -> io::Result<Vec<u8>> {
        let number = self.file_number(file);
        self.note("read", &format!("{number} {offset} {limit}"))?;
        StdHost.read(file, offset, limit)
    }

    fn create_file(&self, dir: &Numbered, name: &str) -> io::Result<File> {
        self.note("create-file", &format!("{} {name}", dir.number))?;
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

    fn sync_dir(&self, dir: &Numbered) -> io::Result<()> {
        self.note("sync-dir", &dir.number.to_string())?;
        StdHost.sync_dir(&dir.dir)
    }

    fn make_dir(&self, dir: &Numbered, name: &str) -> io::Result<()> {
        self.note("make-dir", &format!("{} {name}", dir.number))?;
        StdHost.make_dir(&dir.dir, name)?;
        self.done("make-dir")
    }

    fn rename(&self, dir: &Numbered, from: &str, to: &str) -> io::Result<()> {
        self.note("rename", &format!("{} {from} {to}", dir.number))?;
        StdHost.rename(&dir.dir, from, to)
    }

    fn remove_file(&self, dir: &Numbered, name: &str) -> io::Result<()> {
        self.note("remove-file", &format!("{} {name}", dir.number))?;
        StdHost.remove_file(&dir.dir, name)
    }

    fn remove_dir(&self, dir: &Numbered, name: &str) -> io::Result<()> {
        self.note("remove-dir", &format!("{} {name}", dir.number))?;
        StdHost.remove_dir(&dir.dir, name)?;
        self.done("remove-dir")
    }

    fn entries(
        &self,
        dir: &Numbered,
    ) -> io::Result<impl Iterator<Item = io::Result<(OsString, Kind)>>> {
        self.note("entries", &dir.number.to_string())?;
        StdHost.entries(&dir.dir)
    }

    fn available(&self, dir: &Numbered) -> io::Result<u64> {
        self.note("available", &dir.number.to_string())?;
        Ok(1000 + u64::from(dir.number))
    }
}
