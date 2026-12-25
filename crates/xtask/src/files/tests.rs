// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests for the shared filesystem steps, and [`Faults`], the staging
//! double other modules' tests fail a write with.

use std::cell::RefCell;
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use super::{
    Disk, Staging, publish_staged, read_if_exists, remove_dir, replace_staged, staged_path,
    write_staged,
};

/// Which step of a staged write [`Faults`] fails.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Fault {
    /// Creating the staged file.
    Create,
    /// Writing it: the file is created, and handed back read-only.
    Write,
    /// Writing it after a prefix: the first half of the contents is
    /// written, then the write fails.
    PartialWrite,
    /// Renaming it into place.
    Rename,
    /// Removing it when no rename of the write took effect.
    RemoveAfterFailedRename,
    /// Removing it after its rename took effect.
    RemoveAfterRename,
    /// Making it readable by its owner.
    Unreadable,
    /// Nothing fails: the file is created and made write-only for its
    /// owner through the creation handle, as an umask that masks the
    /// owner's read bit leaves it.
    #[cfg(unix)]
    WriteOnly,
    /// Nothing fails: once the file is created, a FIFO replaces it at the
    /// staged name, as another writer in the directory could.
    #[cfg(unix)]
    Fifo,
}

/// A staging call made through [`Faults`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Call {
    Create,
    Rename,
    Remove,
}

/// One staging call: the write it belongs to (counted from 1), the call,
/// its path (the target, for a rename), and whether it succeeded.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Op {
    pub(crate) write: usize,
    pub(crate) call: Call,
    pub(crate) path: PathBuf,
    pub(crate) done: bool,
}

#[derive(Debug, Default)]
struct Script {
    writes: usize,
    renamed: bool,
    armed: Vec<(usize, Fault)>,
    log: Vec<Op>,
}

/// A [`Staging`] that does every step on [`Disk`], except the steps it is
/// told to fail, and logs each call. A write is counted when its staged
/// file is created. Clones share one script, so a test keeps a clone of
/// the staging it hands to the code under test.
#[derive(Clone, Debug, Default)]
pub(crate) struct Faults(Rc<RefCell<Script>>);

impl Faults {
    pub(crate) fn new() -> Self {
        Self::default()
    }

    /// Fails `fault`'s step of the `nth` write (counted from 1).
    pub(crate) fn fail(self, nth: usize, fault: Fault) -> Self {
        self.0.borrow_mut().armed.push((nth, fault));
        self
    }

    /// Every call made, in order.
    pub(crate) fn log(&self) -> Vec<Op> {
        self.0.borrow().log.clone()
    }

    /// The failures armed that no call reached.
    pub(crate) fn unused(&self) -> Vec<(usize, Fault)> {
        self.0.borrow().armed.clone()
    }

    /// Whether `fault` is armed for the current write; disarms it if so.
    fn take(&self, fault: Fault) -> bool {
        let mut script = self.0.borrow_mut();
        let armed = (script.writes, fault);
        let found = script.armed.iter().position(|entry| *entry == armed);
        found.map(|index| script.armed.remove(index)).is_some()
    }

    fn logged<T>(&self, call: Call, path: &Path, result: io::Result<T>) -> io::Result<T> {
        let mut script = self.0.borrow_mut();
        let write = script.writes;
        script.log.push(Op {
            write,
            call,
            path: path.to_path_buf(),
            done: result.is_ok(),
        });
        result
    }
}

/// The error a planted failure reports: never `NotFound`.
fn planted() -> io::Error {
    io::Error::other("planted staging failure")
}

impl Staging for Faults {
    fn create_new(&self, path: &Path) -> io::Result<File> {
        {
            let mut script = self.0.borrow_mut();
            script.writes += 1;
            script.renamed = false;
        }
        let result = if self.take(Fault::Create) {
            Err(planted())
        } else {
            Disk.create_new(path).and_then(|file| {
                #[cfg(unix)]
                if self.take(Fault::WriteOnly) {
                    use std::os::unix::fs::PermissionsExt;

                    file.set_permissions(fs::Permissions::from_mode(0o200))?;
                }
                #[cfg(unix)]
                if self.take(Fault::Fifo) {
                    fs::remove_file(path)?;
                    let made = crate::Command::new("mkfifo").arg(path).status()?;
                    assert!(made.success(), "mkfifo {}", path.display());
                }
                if self.take(Fault::Write) {
                    drop(file);
                    File::open(path)
                } else {
                    Ok(file)
                }
            })
        };
        self.logged(Call::Create, path, result)
    }

    fn write(&self, file: &mut File, contents: &[u8]) -> io::Result<()> {
        if self.take(Fault::PartialWrite) {
            let (prefix, _) = contents.split_at(contents.len() / 2);
            Disk.write(file, prefix)?;
            return Err(planted());
        }
        Disk.write(file, contents)
    }

    fn make_readable(&self, file: &File) -> io::Result<()> {
        if self.take(Fault::Unreadable) {
            return Err(planted());
        }
        Disk.make_readable(file)
    }

    fn rename(&self, from: &Path, to: &Path) -> io::Result<()> {
        let result = if self.take(Fault::Rename) {
            Err(planted())
        } else {
            Disk.rename(from, to)
        };
        self.0.borrow_mut().renamed = result.is_ok();
        self.logged(Call::Rename, to, result)
    }

    fn remove_file(&self, path: &Path) -> io::Result<()> {
        let fault = if self.0.borrow().renamed {
            Fault::RemoveAfterRename
        } else {
            Fault::RemoveAfterFailedRename
        };
        let result = if self.take(fault) {
            Err(planted())
        } else {
            Disk.remove_file(path)
        };
        self.logged(Call::Remove, path, result)
    }
}

fn fresh(name: &str) -> PathBuf {
    crate::fixture::test_dir(&format!("files-{name}")).unwrap()
}

/// The names in `dir`, sorted.
pub(crate) fn entries(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

/// Makes the file at `path` one that is there but cannot be read as text,
/// and returns the system's words for that.
pub(crate) fn make_unreadable(path: &Path) -> String {
    fs::write(path, [0xff]).unwrap();
    fs::read_to_string(path).unwrap_err().to_string()
}

/// Describes a staging failure by its operation and kind.
fn describe() -> impl Fn(&'static str, &Path, io::Error) -> String {
    |operation, _, error| format!("{operation}: {}", error.kind())
}

#[test]
fn remove_dir_missing_is_already_removed() {
    let root = fresh("remove-missing");
    let dir = root.join("absent");

    assert_eq!(remove_dir(&dir, |error| error.kind()), Ok(()));
    fs::remove_dir_all(&root).unwrap();
}

#[test]
fn remove_dir_removes_contents() {
    let dir = fresh("remove-contents");
    fs::write(dir.join("file"), b"x").unwrap();

    assert_eq!(remove_dir(&dir, |error| error.kind()), Ok(()));
    assert!(!dir.exists());
}

#[test]
fn read_if_exists_missing_is_none_and_any_other_failure_an_error() {
    let dir = fresh("read-if-exists");
    let path = dir.join("file");
    let read = || read_if_exists(&path, |error| error.kind());

    assert_eq!(read(), Ok(None));
    fs::write(&path, "text\n").unwrap();
    assert_eq!(read(), Ok(Some("text\n".to_owned())));
    make_unreadable(&path);
    assert_eq!(read(), Err(io::ErrorKind::InvalidData));
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn staged_paths_differ_between_calls() {
    let dir = PathBuf::from("d");

    assert_ne!(staged_path(&dir, "latest"), staged_path(&dir, "latest"));
}

#[test]
fn write_staged_rename_publishes_and_leaves_nothing_staged() {
    let dir = fresh("rename");
    let target = dir.join("latest");

    write_staged(
        &dir,
        "latest",
        |file| file.write_all(b"r1"),
        |staged| fs::rename(staged, &target).map_err(|error| error.to_string()),
        describe(),
    )
    .unwrap();

    assert_eq!(fs::read_to_string(&target).unwrap(), "r1");
    assert_eq!(entries(&dir), ["latest"]);
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn write_staged_failed_publish_removes_the_staged_file() {
    let dir = fresh("publish-fails");

    let result = write_staged(
        &dir,
        "latest",
        |file| file.write_all(b"r1"),
        |_| Err("refused".to_owned()),
        describe(),
    );

    assert_eq!(result, Err("refused".to_owned()));
    assert_eq!(entries(&dir), Vec::<String>::new());
    fs::remove_dir_all(&dir).unwrap();
}

/// Describes a staging failure by its operation and path.
fn located() -> impl Fn(&'static str, &Path, io::Error) -> (String, PathBuf) {
    |operation, path, _| (operation.to_owned(), path.to_path_buf())
}

/// A directory holding `target` with the text `prior`.
fn with_prior(name: &str) -> (PathBuf, PathBuf) {
    let dir = fresh(name);
    let target = dir.join("state.txt");
    fs::write(&target, "prior\n").unwrap();
    (dir, target)
}

/// The calls in `log` as (write, call, done).
fn calls(log: &[Op]) -> Vec<(usize, Call, bool)> {
    log.iter().map(|op| (op.write, op.call, op.done)).collect()
}

/// The staged path the first create in `log` used.
fn staged_of(log: &[Op]) -> PathBuf {
    log.first().unwrap().path.clone()
}

#[test]
fn replace_staged_renames_and_leaves_nothing_staged() {
    let (dir, target) = with_prior("replace");
    let faults = Faults::new();

    let result = replace_staged(&faults, &target, b"new\n", located());

    assert_eq!(result, Ok(()));
    assert_eq!(fs::read_to_string(&target).unwrap(), "new\n");
    assert_eq!(entries(&dir), ["state.txt"]);
    assert_eq!(
        calls(&faults.log()),
        [(1, Call::Create, true), (1, Call::Rename, true)]
    );
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn replace_staged_create_failure_publishes_nothing() {
    let (dir, target) = with_prior("replace-create");
    let faults = Faults::new().fail(1, Fault::Create);

    let result = replace_staged(&faults, &target, b"new\n", located());

    let log = faults.log();
    assert_eq!(
        result,
        Err(("create temporary file".to_owned(), staged_of(&log)))
    );
    assert_eq!(fs::read_to_string(&target).unwrap(), "prior\n");
    assert_eq!(entries(&dir), ["state.txt"]);
    assert_eq!(calls(&log), [(1, Call::Create, false)]);
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn replace_staged_write_failure_removes_the_staged_file_and_publishes_nothing() {
    let (dir, target) = with_prior("replace-write");
    let faults = Faults::new().fail(1, Fault::Write);

    let result = replace_staged(&faults, &target, b"new\n", located());

    let log = faults.log();
    assert_eq!(
        result,
        Err(("write temporary file".to_owned(), staged_of(&log)))
    );
    assert_eq!(fs::read_to_string(&target).unwrap(), "prior\n");
    assert_eq!(entries(&dir), ["state.txt"]);
    assert_eq!(
        calls(&log),
        [(1, Call::Create, true), (1, Call::Remove, true)]
    );
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn replace_staged_rename_failure_removes_the_staged_file_and_publishes_nothing() {
    let (dir, target) = with_prior("replace-rename");
    let faults = Faults::new().fail(1, Fault::Rename);

    let result = replace_staged(&faults, &target, b"new\n", located());

    assert_eq!(
        result,
        Err(("rename temporary file".to_owned(), target.clone()))
    );
    assert_eq!(fs::read_to_string(&target).unwrap(), "prior\n");
    assert_eq!(entries(&dir), ["state.txt"]);
    assert_eq!(
        calls(&faults.log()),
        [
            (1, Call::Create, true),
            (1, Call::Rename, false),
            (1, Call::Remove, true)
        ]
    );
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn replace_staged_rename_and_cleanup_failure_reports_only_the_rename() {
    let (dir, target) = with_prior("replace-rename-cleanup");
    let faults = Faults::new()
        .fail(1, Fault::Rename)
        .fail(1, Fault::RemoveAfterFailedRename);

    let result = replace_staged(&faults, &target, b"new\n", located());

    let log = faults.log();
    assert_eq!(
        result,
        Err(("rename temporary file".to_owned(), target.clone()))
    );
    assert_eq!(fs::read_to_string(&target).unwrap(), "prior\n");
    // The staged file stays: its removal failed and is not reported.
    let staged = staged_of(&log);
    assert_eq!(fs::read_to_string(&staged).unwrap(), "new\n");
    assert_eq!(
        calls(&log),
        [
            (1, Call::Create, true),
            (1, Call::Rename, false),
            (1, Call::Remove, false)
        ]
    );
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn replace_staged_attempts_no_removal_after_the_rename() {
    let (dir, target) = with_prior("replace-no-removal");
    let faults = Faults::new().fail(1, Fault::RemoveAfterRename);

    let result = replace_staged(&faults, &target, b"new\n", located());

    assert_eq!(result, Ok(()));
    assert_eq!(fs::read_to_string(&target).unwrap(), "new\n");
    assert_eq!(faults.unused(), [(1, Fault::RemoveAfterRename)]);
    assert!(faults.log().iter().all(|op| op.call != Call::Remove));
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn write_staged_cleanup_failure_after_publish_is_still_reported() {
    let dir = fresh("cleanup-after-publish");
    let target = dir.join("latest");
    let mut staged_at = None;

    let result = write_staged(
        &dir,
        "latest",
        |file| file.write_all(b"r1"),
        |staged| {
            fs::rename(staged, &target).map_err(|error| error.to_string())?;
            // Something else now holds the staged name, and it cannot be
            // removed as a file.
            fs::create_dir(staged).unwrap();
            fs::write(staged.join("x"), b"x").unwrap();
            staged_at = Some(staged.to_path_buf());
            Ok(())
        },
        |operation, _, _| operation.to_owned(),
    );

    assert_eq!(result, Err("remove temporary file".to_owned()));
    assert_eq!(fs::read_to_string(&target).unwrap(), "r1");
    assert!(staged_at.unwrap().is_dir());
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn publish_staged_removes_nothing_after_a_rename_that_took_effect() {
    let dir = fresh("publish-rename");
    let target = dir.join("latest");
    let faults = Faults::new().fail(1, Fault::RemoveAfterRename);

    let result = publish_staged(
        &faults,
        &dir,
        "latest",
        |file| file.write_all(b"r1"),
        |staged| {
            staged.rename(&target).map_err(|error| error.to_string())?;
            // Something else now holds the staged name.
            fs::write(staged.path(), b"other").unwrap();
            Ok(())
        },
        describe(),
    );

    let log = faults.log();
    assert_eq!(result, Ok(()));
    assert_eq!(fs::read_to_string(&target).unwrap(), "r1");
    assert_eq!(fs::read_to_string(staged_of(&log)).unwrap(), "other");
    assert_eq!(faults.unused(), [(1, Fault::RemoveAfterRename)]);
    assert_eq!(
        calls(&log),
        [(1, Call::Create, true), (1, Call::Rename, true)]
    );
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn publish_staged_reports_an_error_that_follows_the_rename_and_removes_nothing() {
    let dir = fresh("publish-error-after-rename");
    let target = dir.join("latest");
    let faults = Faults::new().fail(1, Fault::RemoveAfterRename);

    let result = publish_staged(
        &faults,
        &dir,
        "latest",
        |file| file.write_all(b"r1"),
        |staged| {
            staged.rename(&target).map_err(|error| error.to_string())?;
            Err("report failed".to_owned())
        },
        describe(),
    );

    assert_eq!(result, Err("report failed".to_owned()));
    assert_eq!(fs::read_to_string(&target).unwrap(), "r1");
    assert_eq!(entries(&dir), ["latest"]);
    assert_eq!(faults.unused(), [(1, Fault::RemoveAfterRename)]);
    assert_eq!(
        calls(&faults.log()),
        [(1, Call::Create, true), (1, Call::Rename, true)]
    );
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn publish_staged_failed_rename_removes_the_staged_file_and_reports_the_rename() {
    let dir = fresh("publish-rename-fails");
    let target = dir.join("latest");
    let faults = Faults::new().fail(1, Fault::Rename);

    let result = publish_staged(
        &faults,
        &dir,
        "latest",
        |file| file.write_all(b"r1"),
        |staged| staged.rename(&target).map_err(|_| "replace".to_owned()),
        describe(),
    );

    assert_eq!(result, Err("replace".to_owned()));
    assert_eq!(entries(&dir), Vec::<String>::new());
    assert_eq!(
        calls(&faults.log()),
        [
            (1, Call::Create, true),
            (1, Call::Rename, false),
            (1, Call::Remove, true)
        ]
    );
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn publish_staged_link_publishes_and_removes_the_staged_file() {
    let dir = fresh("publish-link");
    let target = dir.join("latest");
    let faults = Faults::new();

    let result = publish_staged(
        &faults,
        &dir,
        "latest",
        |file| file.write_all(b"r1"),
        |staged| fs::hard_link(staged.path(), &target).map_err(|error| error.to_string()),
        describe(),
    );

    assert_eq!(result, Ok(()));
    assert_eq!(fs::read_to_string(&target).unwrap(), "r1");
    assert_eq!(entries(&dir), ["latest"]);
    assert_eq!(
        calls(&faults.log()),
        [(1, Call::Create, true), (1, Call::Remove, true)]
    );
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn replace_staged_unreadable_staged_file_publishes_nothing() {
    let (dir, target) = with_prior("replace-unreadable");
    let faults = Faults::new().fail(1, Fault::Unreadable);

    let result = replace_staged(&faults, &target, b"new\n", located());

    let log = faults.log();
    assert_eq!(
        result,
        Err(("write temporary file".to_owned(), staged_of(&log)))
    );
    assert_eq!(fs::read_to_string(&target).unwrap(), "prior\n");
    assert_eq!(entries(&dir), ["state.txt"]);
    assert_eq!(
        calls(&log),
        [(1, Call::Create, true), (1, Call::Remove, true)]
    );
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn replace_staged_failure_after_a_partial_write_publishes_nothing() {
    let (dir, target) = with_prior("replace-partial");
    // The cleanup fails too, so the staged file shows what was written.
    let faults = Faults::new()
        .fail(1, Fault::PartialWrite)
        .fail(1, Fault::RemoveAfterFailedRename);

    let result = replace_staged(&faults, &target, b"new text\n", located());

    let log = faults.log();
    let staged = staged_of(&log);
    assert_eq!(
        result,
        Err(("write temporary file".to_owned(), staged.clone()))
    );
    assert_eq!(fs::read_to_string(&staged).unwrap(), "new ");
    assert_eq!(fs::read_to_string(&target).unwrap(), "prior\n");
    assert_eq!(
        calls(&log),
        [(1, Call::Create, true), (1, Call::Remove, false)]
    );
    fs::remove_dir_all(&dir).unwrap();
}

/// Whether this process can read a file its owner cannot, as root can.
#[cfg(unix)]
fn permissions_bypassed(dir: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;

    let probe = dir.join("permission-probe");
    fs::write(&probe, b"x").unwrap();
    fs::set_permissions(&probe, fs::Permissions::from_mode(0o200)).unwrap();
    let readable = File::open(&probe).is_ok();
    fs::remove_file(&probe).unwrap();
    readable
}

#[cfg(unix)]
#[test]
fn replace_staged_publishes_a_file_its_owner_can_read_under_a_read_masking_umask() {
    let (dir, target) = with_prior("replace-write-only");
    if permissions_bypassed(&dir) {
        // Every file reads back for such an account, so the case would
        // pass whatever the code does.
        eprintln!(
            "skipped: this account reads files their modes forbid, so a \
             write-only staged file cannot be told from a readable one"
        );
        fs::remove_dir_all(&dir).unwrap();
        return;
    }
    let faults = Faults::new().fail(1, Fault::WriteOnly);

    let result = replace_staged(&faults, &target, b"new\n", located());

    assert_eq!(result, Ok(()));
    assert_eq!(fs::read_to_string(&target).unwrap(), "new\n");
    fs::remove_dir_all(&dir).unwrap();
}

#[cfg(unix)]
#[test]
fn replace_staged_does_not_reopen_the_staged_name() {
    use std::os::unix::fs::FileTypeExt;

    let (dir, target) = with_prior("replace-fifo");
    let faults = Faults::new().fail(1, Fault::Fifo);

    // A FIFO with no writer blocks any open of it for reading: the call
    // returns only if nothing opens the staged name again.
    let result = replace_staged(&faults, &target, b"new\n", located());

    assert_eq!(result, Ok(()));
    // The rename moves whatever holds the staged name: a protected run
    // directory, not this function, is what keeps that name the run's.
    assert!(fs::symlink_metadata(&target).unwrap().file_type().is_fifo());
    fs::remove_dir_all(&dir).unwrap();
}
