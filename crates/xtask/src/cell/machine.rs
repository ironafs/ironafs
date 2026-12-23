// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The boundary of every cell command that uses the engine: a Linux
//! machine that root marked as single-use during this boot, with Docker
//! running on it (test cell specification, section 3). The checks stop
//! accidents: root can mark any machine.

use std::fmt;
use std::fs::{self, File, Metadata, TryLockError};
use std::io;
use std::mem::ManuallyDrop;
use std::path::Path;

use super::definition::is_word;
use super::runtime::{Run, Step, check_engine, checked_output, read_capped};
use super::state::RunDir;
use super::{Failure, finish};
use crate::files;

#[cfg(test)]
pub(super) mod tests;

/// The mark: a file of root's that holds the id of the boot it was
/// written in.
const MARK: &str = "/run/ironafs-cell-machine";

/// Where the kernel shows the id it drew at this boot, on the host and in
/// every container on it.
const BOOT_ID: &str = "/proc/sys/kernel/random/boot_id";

/// The files that show a container: Docker's and Podman's.
const CONTAINER_FILES: [&str; 2] = ["/.dockerenv", "/run/.containerenv"];

/// The most bytes read of a file that holds a boot id, which has 36 and a
/// newline.
const ID_LIMIT: usize = 64;

/// The one name accepted for the first component of the engine's server, as
/// JSON, so that nothing in or after a name can pass for the end of it.
/// Docker gives the name (test cell specification, section 13, Q4). The call
/// that asks for it here awaits the measurement Q6: how Docker, Podman
/// behind a `docker` command and Podman's socket answer it. Any other answer
/// is refused.
const COMPONENT: &str = "\"Engine\"";

/// Why this machine, or the engine on it, may not run a cell command.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum MachineError {
    /// The program was built for this system, not for Linux.
    NotLinux(&'static str),
    NoMark,
    /// The mark is this instead of a regular file.
    NotAFile(&'static str),
    /// The file opened is not the one the mark's path named just before.
    Replaced,
    /// The mark belongs to this user id, not to root.
    NotRoots(u32),
    /// The mark's permission bits let its group or others write it.
    Writable(u32),
    /// What this names holds or reports no well-formed boot id.
    NotAnId(&'static str),
    /// The mark holds the id of another boot.
    OtherBoot,
    /// This file shows that the command runs in a container.
    InContainer(&'static str),
    /// Another run holds the lock on the mark.
    InUse,
    /// The first component of the engine's server has this name, as JSON,
    /// not [`COMPONENT`].
    NotDocker(String),
    /// The builder reports another boot id than this machine's.
    OtherKernel,
}

impl fmt::Display for MachineError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotLinux(system) => write!(
                formatter,
                "a cell command runs only on a single-use linux machine, and this program was \
                 built for {system}"
            ),
            Self::NoMark => write!(
                formatter,
                "this machine is not marked for the cell: {MARK} does not exist; on a linux \
                 virtual machine that holds nothing of value and is destroyed afterwards, root \
                 writes the contents of {BOOT_ID} to it"
            ),
            Self::NotAFile(found) => {
                write!(formatter, "{MARK} is {found}, not a regular file")
            }
            Self::Replaced => write!(formatter, "{MARK} was replaced while it was checked"),
            Self::NotRoots(owner) => {
                write!(formatter, "{MARK} belongs to user id {owner}, not to root")
            }
            Self::Writable(mode) => write!(
                formatter,
                "{MARK} has mode {mode:04o}, so others than root may write it"
            ),
            Self::NotAnId(place) => {
                write!(formatter, "{place} does not give a well-formed boot id")
            }
            Self::OtherBoot => write!(
                formatter,
                "{MARK} was written in another boot of a machine, so this one is not marked"
            ),
            Self::InContainer(file) => write!(
                formatter,
                "{file} exists, so this is a container; a cell command runs on the marked \
                 machine itself"
            ),
            Self::InUse => write!(
                formatter,
                "another cell command is running on this machine; wait until it ends"
            ),
            Self::NotDocker(found) => write!(
                formatter,
                "the engine's first component is named {found}, and the cell runs only on \
                 docker, which names it {COMPONENT}"
            ),
            Self::OtherKernel => write!(
                formatter,
                "the builder reports another boot id than this machine, so the engine runs its \
                 containers elsewhere"
            ),
        }
    }
}

/// A kernel's id for one boot: a UUID, as the kernel writes it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct BootId(u128);

impl BootId {
    /// Reads an id in lowercase, with or without a final newline.
    fn parse(text: &[u8]) -> Option<Self> {
        let text = std::str::from_utf8(text).ok()?;
        let id = text.strip_suffix('\n').unwrap_or(text);
        let digits = |group: &str| {
            group
                .bytes()
                .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
        };
        if !id.split('-').map(str::len).eq([8, 4, 4, 4, 12]) || !id.split('-').all(digits) {
            return None;
        }
        u128::from_str_radix(&id.replace('-', ""), 16)
            .ok()
            .map(Self)
    }
}

/// What a file is, by its metadata.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Facts {
    /// What it is instead of a regular file, if it is not one.
    other: Option<&'static str>,
    owner: u32,
    /// Its permission bits.
    mode: u32,
    /// Its device and inode, which name one file while it is open.
    identity: (u64, u64),
}

impl Facts {
    fn of(metadata: &Metadata) -> Self {
        #[cfg(unix)]
        let (owner, mode, identity) = {
            use std::os::unix::fs::MetadataExt;

            (
                metadata.uid(),
                metadata.mode() & 0o7777,
                (metadata.dev(), metadata.ino()),
            )
        };
        // No owner and mode a check accepts: only Linux gets this far.
        #[cfg(not(unix))]
        let (owner, mode, identity) = (u32::MAX, 0o7777, (0, 0));
        let other = if metadata.is_file() {
            None
        } else if metadata.is_symlink() {
            Some("a symbolic link")
        } else {
            Some("a directory or a special file")
        };
        Self {
            other,
            owner,
            mode,
            identity,
        }
    }
}

/// The machine [`check`] examines; tests replace it with a fake.
pub(crate) trait Host {
    /// The system the program was built for.
    fn system(&self) -> &'static str;

    /// What `path` itself is: a link is not followed.
    ///
    /// # Errors
    ///
    /// Returns the system's error, `NotFound` if nothing is there.
    fn look(&self, path: &str) -> io::Result<Facts>;

    /// Opens `path` for reading; the facts are those of the open file.
    ///
    /// # Errors
    ///
    /// Returns the system's error.
    fn open(&self, path: &str) -> io::Result<(File, Facts)>;
}

/// The real machine.
#[derive(Debug)]
pub(crate) struct ThisMachine;

impl Host for ThisMachine {
    fn system(&self) -> &'static str {
        std::env::consts::OS
    }

    fn look(&self, path: &str) -> io::Result<Facts> {
        fs::symlink_metadata(path).map(|metadata| Facts::of(&metadata))
    }

    fn open(&self, path: &str) -> io::Result<(File, Facts)> {
        let file = File::open(path)?;
        let facts = Facts::of(&file.metadata()?);
        Ok((file, facts))
    }
}

/// A machine that passed [`check`], and the lock on its mark.
#[derive(Debug)]
pub(crate) struct Machine {
    boot: BootId,
    /// Never closed, so nothing gives the lock up before the process exits.
    /// An engine client does not inherit it: the standard library opens
    /// files so that a started program does not get them.
    lock: ManuallyDrop<File>,
}

/// What a cell command holds while it runs, clean-up included: it passed
/// checks 1 to 6 ([`enter`]).
#[derive(Debug)]
pub(crate) struct Guard {
    /// The host's boot id as it was checked, for [`check_builder`].
    pub(crate) boot: BootId,
    /// The engine's version, from check 6.
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "TODO(#269): `cell smoke` records it")
    )]
    pub(crate) version: String,
    /// The private run directory; the command removes it.
    pub(crate) dir: RunDir,
    _lock: ManuallyDrop<File>,
}

/// Shows that [`enter`] is starting the engine, the only code outside the
/// tests that can make one: the field is private to this module.
#[derive(Debug)]
pub(crate) struct Entering(());

const fn refuse<T>(error: MachineError) -> Result<T, Failure> {
    Err(Failure::Machine(error))
}

/// Makes checks 1 to 5 of the test cell specification, section 3, in that
/// order, and writes nothing. `is_set` and `on_path` are [`check_engine`]'s.
/// The mark that is examined, read and locked is one open file.
///
/// # Errors
///
/// Returns [`Failure::Machine`] for the first check the machine does not
/// pass, the failure of [`check_engine`], and [`Failure::Io`] if a file
/// cannot be examined, read or locked.
pub(crate) fn check(
    host: &impl Host,
    is_set: impl Fn(&str) -> bool,
    on_path: impl Fn(&str) -> bool,
) -> Result<Machine, Failure> {
    let system = host.system();
    if system != "linux" {
        return refuse(MachineError::NotLinux(system));
    }
    let mark = open_mark(host)?;
    let marked = read_id(&mark, MARK)?;
    let (kernel, _) = host
        .open(BOOT_ID)
        .map_err(Failure::io("open the boot id", Path::new(BOOT_ID)))?;
    let boot = read_id(&kernel, BOOT_ID)?;
    if marked != boot {
        return refuse(MachineError::OtherBoot);
    }
    for file in CONTAINER_FILES {
        match host.look(file) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => {
                let path = Path::new(file);
                return Err(Failure::io("look for a container's file", path)(error));
            }
            Ok(_) => return refuse(MachineError::InContainer(file)),
        }
    }
    check_engine(is_set, on_path)?;
    match mark.try_lock() {
        Ok(()) => {}
        Err(TryLockError::WouldBlock) => return refuse(MachineError::InUse),
        Err(TryLockError::Error(error)) => {
            return Err(Failure::io("lock the mark", Path::new(MARK))(error));
        }
    }
    let lock = ManuallyDrop::new(mark);
    Ok(Machine { boot, lock })
}

/// Opens the mark, and requires the open file to be the one the path names
/// itself, not through a link, and to be a regular file that root owns and
/// only root may write. A link is looked for first, since opening follows
/// it, and opening a pipe would wait.
fn open_mark(host: &impl Host) -> Result<File, Failure> {
    let path = Path::new(MARK);
    let named = match host.look(MARK) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return refuse(MachineError::NoMark);
        }
        result => result.map_err(Failure::io("examine the mark", path))?,
    };
    if let Some(found) = named.other {
        return refuse(MachineError::NotAFile(found));
    }
    let (mark, facts) = host
        .open(MARK)
        .map_err(Failure::io("open the mark", path))?;
    if facts.identity != named.identity {
        return refuse(MachineError::Replaced);
    }
    if let Some(found) = facts.other {
        return refuse(MachineError::NotAFile(found));
    }
    if facts.owner != 0 {
        return refuse(MachineError::NotRoots(facts.owner));
    }
    if facts.mode & 0o022 != 0 {
        return refuse(MachineError::Writable(facts.mode));
    }
    Ok(mark)
}

/// Reads the boot id that `file`, opened at `path`, holds.
fn read_id(file: &File, path: &'static str) -> Result<BootId, Failure> {
    read_capped(Some(file), ID_LIMIT, || ())
        .map_err(Failure::io("read a boot id", Path::new(path)))?
        .and_then(|text| BootId::parse(&text))
        .ok_or(Failure::Machine(MachineError::NotAnId(path)))
}

/// The rest of the entry every cell command that uses the engine makes,
/// after [`check`]: creates the private run directory under `target_dir`,
/// starts the engine in it with `start`, and makes check 6 before anything
/// else is asked of the engine. If that fails, the run directory is
/// removed again.
///
/// # Errors
///
/// As [`RunDir::create_new`], the failure of `start`, and as
/// [`docker_version`]; each of the last two with the failure to remove the
/// run directory beside it, if that fails too.
pub(crate) fn enter<R: Run>(
    machine: Machine,
    target_dir: &Path,
    start: impl FnOnce(&Entering, &Path) -> Result<R, Failure>,
) -> Result<(Guard, R), Failure> {
    let dir = RunDir::create_new(target_dir, std::process::id())?;
    let started = start(&Entering(()), &dir.root).and_then(|mut engine| {
        let version = docker_version(&mut engine)?;
        Ok((version, engine))
    });
    match started {
        Ok((version, engine)) => {
            let guard = Guard {
                boot: machine.boot,
                version,
                dir,
                _lock: machine.lock,
            };
            Ok((guard, engine))
        }
        Err(failure) => {
            let error = Failure::io("remove the run directory", &dir.root);
            finish(Err(failure), files::remove_dir(&dir.root, error))
        }
    }
}

/// Makes check 6: requires the first component of the engine's server to be
/// named [`COMPONENT`], and returns the server's version.
///
/// # Errors
///
/// Returns [`Failure::Machine`] for any other name or further text,
/// [`Failure::UnexpectedOutput`] for an answer without a version, and the
/// failed step, as for a server that lists no component.
fn docker_version(run: &mut impl Run) -> Result<String, Failure> {
    let step = Step::new(
        "engine version",
        [
            "version",
            "--format",
            "{{.Server.Version}} {{json (index .Server.Components 0).Name}}",
        ],
    );
    let shown = checked_output(run, &step)?;
    let (version, name) = shown
        .strip_suffix('\n')
        .unwrap_or(&shown)
        .split_once(' ')
        .filter(|(version, _)| is_word(version, |ch| ch.is_ascii_graphic()))
        .ok_or(Failure::UnexpectedOutput {
            step: step.name,
            line: 1,
        })?;
    if name == COMPONENT {
        Ok(version.to_owned())
    } else {
        refuse(MachineError::NotDocker(name.to_owned()))
    }
}

/// Makes check 7: requires the builder `container` to report `host`, the
/// host's boot id ([`Guard::boot`]).
///
/// # Errors
///
/// Returns [`Failure::Machine`] for another or no well-formed id, and the
/// failed step.
pub(crate) fn check_builder(
    run: &mut impl Run,
    host: BootId,
    container: &str,
) -> Result<(), Failure> {
    let step = Step::new("builder's boot id", ["exec", container, "cat", BOOT_ID]);
    let shown = checked_output(run, &step)?;
    match BootId::parse(shown.as_bytes()) {
        None => refuse(MachineError::NotAnId("the builder")),
        Some(boot) if boot != host => refuse(MachineError::OtherKernel),
        Some(_) => Ok(()),
    }
}
