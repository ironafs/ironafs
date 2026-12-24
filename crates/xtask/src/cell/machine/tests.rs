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

use ironafs_test_support::{Property, Source};

use super::{
    BOOT_ID, BootId, CONTAINER_FILES, Entering, Facts, Host, MARK, Machine, MachineError,
    ThisMachine, check, docker_version,
};
use crate::cell::Failure;
#[cfg(not(target_os = "linux"))]
use crate::cell::runtime::tests::never_looked_for;
use crate::cell::runtime::tests::{FakeRun, ok};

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
    checked(&FakeHost::marked(dir)).unwrap()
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
    /// How many files were written so far: each write makes a new file.
    written: u64,
    /// The facts of the mark once opened, if they are not its path's.
    opened: Option<Facts>,
    /// The file that is there and may not be opened.
    denied: Option<&'static str>,
}

impl FakeHost {
    /// A machine that meets every check, with its files in `dir`.
    pub(in crate::cell) fn marked(dir: &Path) -> Self {
        let mut host = Self {
            system: "linux",
            dir: dir.to_path_buf(),
            files: BTreeMap::new(),
            written: 0,
            opened: None,
            denied: None,
        };
        host.ids(BOOT, BOOT);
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
        self.files.insert(path, roots(self.written));
        self.written += 1;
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

    /// Has the file at `path` stay as it is and refuse to be opened, and
    /// returns the error of opening it.
    pub(in crate::cell) fn deny(&mut self, path: &'static str) -> io::Error {
        self.denied = Some(path);
        self.open(path).unwrap_err()
    }

    /// Puts a directory where the file at `path` was, and returns the error
    /// of reading it once it is open.
    #[cfg(unix)]
    pub(in crate::cell) fn garble(&self, path: &str) -> io::Error {
        fs::remove_file(self.file(path)).unwrap();
        fs::create_dir(self.file(path)).unwrap();
        fs::read(self.file(path)).unwrap_err()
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
        match File::open(self.file(path)).unwrap().try_lock() {
            Ok(()) => false,
            Err(TryLockError::WouldBlock) => true,
            Err(TryLockError::Error(error)) => panic!("{error}"),
        }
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
        if self.denied == Some(path) {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        let opened = self.opened.filter(|_| path == MARK).unwrap_or(facts);
        let (file, _) = ThisMachine.open(self.file(path).to_str().unwrap())?;
        Ok((file, opened))
    }
}

/// What [`check`] says of `host`, with no variable set and an engine there.
pub(in crate::cell) fn checked(host: &impl Host) -> Result<Machine, Failure> {
    check(host, |_| false, |_| true)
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

/// The digits of an id, as the kernel writes them.
const DIGITS: &[u8] = b"0123456789abcdef";

/// An id's number, and the id as the kernel writes it, without a newline.
fn any_id(source: &mut Source) -> (u128, String) {
    let id = u128::from(source.u64()) << 64 | u128::from(source.u64());
    let digits = format!("{id:032x}");
    let mut text = String::new();
    for (at, digit) in digits.chars().enumerate() {
        if [8, 12, 16, 20].contains(&at) {
            text.push('-');
        }
        text.push(digit);
    }
    (id, text)
}

#[test]
fn boot_id_of_any_number_is_read_with_or_without_a_newline() {
    Property::new("BootId::parse: every id the kernel can write is read").check(
        any_id,
        |(id, text)| {
            assert_eq!(BootId::parse(text.as_bytes()), Some(BootId(*id)));
            assert_eq!(
                BootId::parse(format!("{text}\n").as_bytes()),
                Some(BootId(*id))
            );
        },
    );
}

#[test]
fn boot_id_with_a_byte_lost_a_digit_added_or_a_wrong_byte_is_refused() {
    const SPOILT: [&str; 4] = [
        "a byte lost",
        "a digit added",
        "a byte that is no digit",
        "an uppercase digit",
    ];
    let mut property = Property::new("BootId::parse: an id made invalid by one edit is refused");
    for label in SPOILT {
        property = property.require_label(label, 10);
    }
    property.check(
        |source| {
            let mut text = any_id(source).1.into_bytes();
            let at = source.usize_in(0..=text.len() - 1);
            let kind = source.usize_in(0..=SPOILT.len() - 1);
            source.mark_label(SPOILT[kind]);
            match kind {
                0 => {
                    text.remove(at);
                }
                1 => text.insert(at, *source.pick(DIGITS)),
                2 => {
                    let wrong = |byte: &u8| {
                        if text[at] == b'-' {
                            *byte != b'-'
                        } else {
                            !DIGITS.contains(byte)
                        }
                    };
                    let bytes: Vec<u8> = (0..=u8::MAX).filter(wrong).collect();
                    text[at] = *source.pick(&bytes);
                }
                _ => {
                    // Not a hyphen's place.
                    let at = if text[at] == b'-' { at + 1 } else { at };
                    text[at] = *source.pick(b"ABCDEF");
                }
            }
            text
        },
        |text| assert_eq!(BootId::parse(text), None),
    );
}

/// The accepted name, written out here so that a change of the program's
/// own constant fails these tests.
const NAME: &str = "\"Engine\"";

/// What [`docker_version`] makes of the engine's answer `shown`.
fn version(shown: &str) -> Result<String, Failure> {
    let mut run = FakeRun::strict();
    run.script("engine version", ok(shown.as_bytes()));
    docker_version(&mut run)
}

/// One to nine bytes from 0x21 to 0x7e.
fn any_version(source: &mut Source) -> String {
    let bytes = source.vec_of(1..=9, |source| source.u64_in(0x21..=0x7e));
    bytes
        .into_iter()
        .map(|byte| char::from(u8::try_from(byte).unwrap()))
        .collect()
}

#[test]
fn version_of_any_visible_ascii_is_read_with_or_without_a_newline() {
    Property::new("docker_version: every version before the specified name is read").check(
        any_version,
        |text| {
            for end in ["", "\n"] {
                assert_eq!(version(&format!("{text} {NAME}{end}")), Ok(text.clone()));
            }
        },
    );
}

#[test]
fn version_with_a_byte_outside_visible_ascii_is_refused() {
    let step = "engine version";
    Property::new("docker_version: a version with one other character is refused").check(
        |source| {
            let mut text = any_version(source);
            let at = source.usize_in(0..=text.len());
            // Every control character, and one beyond ASCII. A space ends
            // the version.
            let other = match source.u64_in(0..=0x21) {
                0x20 => '\u{7f}',
                0x21 => '\u{e9}',
                control => char::from(u8::try_from(control).unwrap()),
            };
            text.insert(at, other);
            text
        },
        |text| {
            let unread = Failure::UnexpectedOutput { step, line: 1 };
            assert_eq!(version(&format!("{text} {NAME}\n")), Err(unread));
        },
    );
}

#[test]
fn version_before_any_other_name_is_refused_with_that_name() {
    Property::new("docker_version: every other name is refused and shown").check(
        |source| {
            let name = source.ascii_string(12).replace('\n', "");
            // Also the specified name with something before or after it.
            let name = match source.usize_in(0..=2) {
                0 => format!("{NAME}x{name}"),
                1 => format!("{name}x{NAME}"),
                _ if name == NAME => String::new(),
                _ => name,
            };
            (any_version(source), name)
        },
        |(text, name)| {
            let refused = Failure::Machine(MachineError::NotDocker(name.clone()));
            assert_eq!(version(&format!("{text} {name}\n")), Err(refused));
        },
    );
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
        assert_eq!(checked(&host).unwrap_err(), Failure::Machine(expected));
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
            if CONTAINER_FILES.contains(&path) {
                return Err(io::ErrorKind::PermissionDenied.into());
            }
            self.0.look(path)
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

    let result = check(&ThisMachine, is_set, never_looked_for).map(|machine| machine.boot);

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
