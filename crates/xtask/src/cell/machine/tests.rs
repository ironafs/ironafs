// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests for the machine checks' own parts: reading a boot id, the lock,
//! and what the real machine says of a file; and the fake machine the
//! command's tests are refused on.

use std::collections::BTreeMap;
#[cfg(unix)]
use std::fs::TryLockError;
use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};

use super::{
    BOOT_ID, BootId, Entering, Facts, Host, MARK, Machine, MachineError, ThisMachine, check,
};
use crate::cell::Failure;

/// The fake machine's boot id, as the kernel shows it.
pub(in crate::cell) const BOOT: &str = "3f0c5a52-7b1e-4c7d-9a64-2d1f8e0b7c96\n";

/// Another boot's id.
pub(in crate::cell) const OTHER_BOOT: &str = "3f0c5a52-7b1e-4c7d-9a64-2d1f8e0b7c97\n";

/// [`BOOT`], read.
pub(in crate::cell) fn boot() -> BootId {
    BootId::parse(BOOT.as_bytes()).unwrap()
}

/// A machine that passed every check, with its files in `dir`.
pub(in crate::cell) fn machine(dir: &Path) -> Machine {
    check(&FakeHost::marked(dir), |_| false, |_| true).unwrap()
}

/// For the tests that start the real engine's runner by themselves.
pub(in crate::cell) const ENTERING: Entering = Entering(());

/// What a file of root's that only root may write is; `inode` tells files
/// apart.
const fn roots(inode: u64) -> Facts {
    Facts {
        other: None,
        owner: 0,
        mode: 0o644,
        identity: (1, inode),
    }
}

/// A machine whose files lie in a scratch directory, each with the facts
/// the test gives it.
pub(in crate::cell) struct FakeHost {
    pub(in crate::cell) system: &'static str,
    dir: PathBuf,
    files: BTreeMap<&'static str, Facts>,
    /// The facts of the mark once opened, if they are not its path's.
    opened: Option<Facts>,
}

impl FakeHost {
    /// A machine that meets every check, with its files in `dir`.
    pub(in crate::cell) fn marked(dir: &Path) -> Self {
        let mut host = Self {
            system: "linux",
            dir: dir.to_path_buf(),
            files: BTreeMap::new(),
            opened: None,
        };
        host.write(BOOT_ID, BOOT);
        host.write(MARK, BOOT);
        host
    }

    fn file(&self, path: &str) -> PathBuf {
        self.dir.join(path.replace('/', "-"))
    }

    fn write(&mut self, path: &'static str, text: &str) {
        let file = self.file(path);
        let _ = fs::remove_file(&file);
        fs::write(&file, text).unwrap();
        // The user who runs a cell command may only read the mark.
        #[cfg(unix)]
        if path == MARK {
            use std::os::unix::fs::PermissionsExt;

            fs::set_permissions(&file, fs::Permissions::from_mode(0o444)).unwrap();
        }
        let inode = u64::try_from(self.files.len()).unwrap();
        self.files.insert(path, roots(inode));
    }

    /// Has the mark hold `mark`, and the kernel show `boot`.
    pub(in crate::cell) fn ids(&mut self, mark: &str, boot: &str) {
        self.write(MARK, mark);
        self.write(BOOT_ID, boot);
    }

    pub(in crate::cell) fn unmark(&mut self) {
        self.files.remove(MARK);
    }

    pub(in crate::cell) fn plant(&mut self, path: &'static str) {
        self.write(path, "");
    }

    /// Has the mark's path name `other`, and opening it still give a file
    /// that meets every check, as opening a link can.
    pub(in crate::cell) fn mark_is(&mut self, other: &'static str) {
        let mark = self.files.get_mut(MARK).unwrap();
        self.opened = Some(*mark);
        mark.other = Some(other);
    }

    pub(in crate::cell) fn mark_owner(&mut self, owner: u32) {
        self.files.get_mut(MARK).unwrap().owner = owner;
    }

    pub(in crate::cell) fn mark_mode(&mut self, mode: u32) {
        self.files.get_mut(MARK).unwrap().mode = mode;
    }
}

/// Whether another open file holds the lock on `path`.
#[cfg(unix)]
impl FakeHost {
    pub(in crate::cell) fn is_locked(&self, path: &str) -> bool {
        let tried = File::open(self.file(path)).unwrap().try_lock();
        matches!(tried, Err(TryLockError::WouldBlock))
    }
}

impl Host for FakeHost {
    fn system(&self) -> &'static str {
        self.system
    }

    fn look(&self, path: &str) -> io::Result<Facts> {
        let facts = self.files.get(path).copied();
        facts.ok_or_else(|| io::ErrorKind::NotFound.into())
    }

    fn open(&self, path: &str) -> io::Result<(File, Facts)> {
        let facts = self.look(path)?;
        let opened = self.opened.filter(|_| path == MARK).unwrap_or(facts);
        let (file, _) = ThisMachine.open(self.file(path).to_str().unwrap())?;
        Ok((file, opened))
    }
}

/// What [`check`] says of `host`, with no variable set and an engine there.
fn checked(host: &impl Host) -> Result<BootId, Failure> {
    check(host, |_| false, |_| true).map(|machine| machine.boot)
}

#[test]
fn boot_id_is_read_only_as_the_kernel_writes_it() {
    let id = Some(BootId(0x3f0c_5a52_7b1e_4c7d_9a64_2d1f_8e0b_7c96));
    assert_eq!(BootId::parse(BOOT.as_bytes()), id);
    assert_eq!(BootId::parse(BOOT.trim_end().as_bytes()), id);
    for text in [
        "",
        "\n",
        "----",
        "3f0c5a527b1e4c7d9a642d1f8e0b7c96",
        "3f0c5a52-7b1e-4c7d-9a64-2d1f8e0b7c9",
        "3f0c5a52-7b1e-4c7d-9a64-2d1f8e0b7c966",
        "3f0c5a5-27b1e-4c7d-9a64-2d1f8e0b7c96",
        "3f0c5a52-7b1e-4c7d-9a64-2d1f8e0b7c96-",
        "3F0C5A52-7B1E-4C7D-9A64-2D1F8E0B7C96",
        "+f0c5a52-7b1e-4c7d-9a64-2d1f8e0b7c96",
        "gf0c5a52-7b1e-4c7d-9a64-2d1f8e0b7c96",
        " 3f0c5a52-7b1e-4c7d-9a64-2d1f8e0b7c96",
        "3f0c5a52-7b1e-4c7d-9a64-2d1f8e0b7c96\n\n",
        "3f0c5a52-7b1e-4c7d-9a64-2d1f8e0b7c96\r\n",
    ] {
        assert_eq!(BootId::parse(text.as_bytes()), None, "{text:?}");
    }
    assert_eq!(BootId::parse(&[0xff; 36]), None);
}

#[test]
fn check_judges_the_opened_mark_not_only_its_path() {
    let scratch = crate::fixture::test_dir("cell-machine-opened").unwrap();
    let mut host = FakeHost::marked(&scratch);
    let mark = host.look(MARK).unwrap();
    for (opened, expected) in [
        (roots(99), MachineError::Replaced),
        (Facts { owner: 501, ..mark }, MachineError::NotRoots(501)),
        (
            Facts {
                mode: 0o666,
                ..mark
            },
            MachineError::Writable(0o666),
        ),
        (
            Facts {
                other: Some("a directory or a special file"),
                ..mark
            },
            MachineError::NotAFile("a directory or a special file"),
        ),
    ] {
        host.opened = Some(opened);
        assert_eq!(checked(&host), Err(Failure::Machine(expected)));
    }
    fs::remove_dir_all(&scratch).unwrap();
}

#[test]
fn check_file_that_cannot_be_examined_is_a_failure_not_an_absence() {
    /// A machine whose container files cannot be looked at.
    struct Blind(FakeHost);
    impl Host for Blind {
        fn system(&self) -> &'static str {
            self.0.system()
        }
        fn look(&self, path: &str) -> io::Result<Facts> {
            if path == MARK {
                return self.0.look(path);
            }
            Err(io::ErrorKind::PermissionDenied.into())
        }
        fn open(&self, path: &str) -> io::Result<(File, Facts)> {
            self.0.open(path)
        }
    }
    let scratch = crate::fixture::test_dir("cell-machine-blind").unwrap();

    let result = checked(&Blind(FakeHost::marked(&scratch)));

    let Err(Failure::Io { path, .. }) = result else {
        panic!("{result:?}");
    };
    assert_eq!(path, Path::new("/.dockerenv"));
    fs::remove_dir_all(&scratch).unwrap();
}

/// Only on Unix, for the lock, as the second run's test is.
#[cfg(unix)]
#[test]
fn check_refuses_by_the_specification_s_order_when_every_check_would_fail() {
    let scratch = crate::fixture::test_dir("cell-machine-order").unwrap();
    let mut host = FakeHost::marked(&scratch);
    checked(&host).unwrap();
    host.system = "macos";
    host.mark_owner(1000);
    host.plant("/.dockerenv");
    let refusal = |host: &FakeHost, set: bool| {
        let result = check(host, |name| set && name == "DOCKER_HOST", |_| true);
        result.map(|machine| machine.boot).unwrap_err()
    };
    let machine = Failure::Machine;

    assert_eq!(
        refusal(&host, true),
        machine(MachineError::NotLinux("macos"))
    );
    host.system = "linux";
    assert_eq!(refusal(&host, true), machine(MachineError::NotRoots(1000)));
    host.mark_owner(0);
    assert_eq!(
        refusal(&host, true),
        machine(MachineError::InContainer("/.dockerenv"))
    );
    host.files.remove("/.dockerenv");
    assert_eq!(
        refusal(&host, true),
        Failure::EngineVariables(vec!["DOCKER_HOST"])
    );
    assert_eq!(refusal(&host, false), machine(MachineError::InUse));
    fs::remove_dir_all(&scratch).unwrap();
}

/// The build itself is refused on macOS and Windows (R9 and R10), whatever
/// is on the machine.
#[cfg(not(target_os = "linux"))]
#[test]
fn this_build_is_refused_before_it_looks_at_the_machine() {
    let is_set = |_: &str| panic!("read a variable");
    let on_path = |_: &str| panic!("looked for an engine");

    let result = check(&ThisMachine, is_set, on_path).map(|machine| machine.boot);

    let system = if cfg!(windows) { "windows" } else { "macos" };
    assert_eq!(
        result,
        Err(Failure::Machine(MachineError::NotLinux(system)))
    );
}

#[cfg(unix)]
#[test]
fn this_machine_tells_a_file_from_a_link_and_a_directory_and_knows_an_open_file() {
    use std::os::unix::fs::{MetadataExt, PermissionsExt, symlink};

    let scratch = crate::fixture::test_dir("cell-machine-real").unwrap();
    let file = scratch.join("file");
    let link = scratch.join("link");
    fs::write(&file, BOOT).unwrap();
    fs::set_permissions(&file, fs::Permissions::from_mode(0o620)).unwrap();
    symlink(&file, &link).unwrap();
    let look = |path: &Path| ThisMachine.look(path.to_str().unwrap()).unwrap();

    let facts = look(&file);
    assert_eq!((facts.other, facts.mode), (None, 0o620));
    assert_eq!(facts.owner, fs::metadata(&scratch).unwrap().uid());
    assert_eq!(look(&link).other, Some("a symbolic link"));
    assert_eq!(look(&scratch).other, Some("a directory or a special file"));
    // Opening follows the link, and shows the file it leads to.
    let (_, opened) = ThisMachine.open(link.to_str().unwrap()).unwrap();
    assert_eq!(opened, facts);
    assert_ne!(opened.identity, look(&link).identity);
    // A link to nowhere is there; only looking through it finds nothing.
    fs::remove_file(&file).unwrap();
    assert_eq!(look(&link).other, Some("a symbolic link"));
    let missing = ThisMachine.look(scratch.join("none").to_str().unwrap());
    assert_eq!(missing.unwrap_err().kind(), io::ErrorKind::NotFound);
    fs::remove_dir_all(&scratch).unwrap();
}

/// Only on macOS, where `/dev/fd/<n>` looked up by its path is not the file
/// that opening it gives. That stands for a path that names another file
/// once it is open, which a test cannot place between two calls inside
/// `open`.
#[cfg(target_os = "macos")]
#[test]
fn this_machine_takes_the_facts_from_the_open_file_not_from_its_path() {
    use std::os::fd::AsRawFd;

    let scratch = crate::fixture::test_dir("cell-machine-open-file").unwrap();
    let path = scratch.join("file");
    fs::write(&path, BOOT).unwrap();
    let file = File::open(&path).unwrap();
    let named = format!("/dev/fd/{}", file.as_raw_fd());

    let (_, facts) = ThisMachine.open(&named).unwrap();

    assert_eq!(facts, Facts::of(&file.metadata().unwrap()));
    assert_ne!(facts, Facts::of(&fs::metadata(&named).unwrap()));
    fs::remove_dir_all(&scratch).unwrap();
}
