// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The privileged mount step and the serving process's Linux entry checks.

use std::{
    convert::Infallible,
    ffi::OsStr,
    fs::{self, File, OpenOptions},
    io::{self, Write},
    os::{
        fd::{AsFd as _, AsRawFd as _, BorrowedFd},
        unix::{ffi::OsStrExt as _, fs::OpenOptionsExt as _},
    },
    path::Path,
    process::{ExitStatus, Stdio},
};

use ironafs_budget::{Account, PROCESS_BYTES};
use ironafs_client::{Datagram, MountConfig, Owner};
use ironafs_clock::SystemClock;
use ironafs_fuse::driver::Device;

use crate::{SystemRandom, model::ModelLink};

use super::{
    DETACH_WAIT, HELPER_INTERVAL, adapter, close_owner,
    nonblocking::{LINUX_O_NONBLOCK, fdinfo_has_nonblocking},
    number, serve,
};

mod timed;

#[cfg(all(test, target_env = "gnu"))]
pub(super) use timed::timed_detach;
pub use timed::{ProcessLimit, run_timed_parent, serve_lab, serve_timed_models, start_timed_child};

#[cfg(test)]
mod tests;

#[expect(
    clippy::disallowed_types,
    reason = "rule 7: mount supervision uses system utilities for privilege drop and bounded detach"
)]
type Command = std::process::Command;

/// Nonblocking file status flag from Linux `<fcntl.h>` on `x86_64` and `aarch64`
/// (`0o4000`, `0x800`, 2048).
///
/// Proved against the target's `<fcntl.h>` by
/// `o_nonblock_matches_target_fcntl_header` (seams and scheduling §5.7a,
/// point 5).
#[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
pub const O_NONBLOCK: i32 = LINUX_O_NONBLOCK;

#[cfg(not(any(target_arch = "x86_64", target_arch = "aarch64")))]
compile_error!("O_NONBLOCK value is verified only for x86_64 and aarch64 Linux");

/// Opens `path` read-write with [`O_NONBLOCK`] set on the open file
/// description.
///
/// `O_NONBLOCK` stays set on the shared open file description across
/// descriptor aliases (`try_clone` and `try_clone_to_owned`).
///
/// # Errors
///
/// Returns the operating system's error if `path` cannot be opened.
pub fn open_nonblocking_rw(path: &Path) -> io::Result<File> {
    OpenOptions::new()
        .read(true)
        .write(true)
        .custom_flags(O_NONBLOCK)
        .open(path)
}

/// Opens `/dev/fuse` read-write with [`O_NONBLOCK`] for the idle-service
/// mount driver (seams and scheduling §5.7a, point 5; first mount §5.5,
/// point 5).
///
/// # Errors
///
/// Returns the operating system's error if `/dev/fuse` cannot be opened.
pub fn open_fuse_nonblocking() -> io::Result<File> {
    open_nonblocking_rw(Path::new("/dev/fuse"))
}

pub(super) fn open_fuse_blocking() -> io::Result<File> {
    OpenOptions::new().read(true).write(true).open("/dev/fuse")
}

/// Reports whether [`O_NONBLOCK`] is set in `/proc/self/fdinfo/<fd>`.
///
/// # Errors
///
/// Returns an error if `/proc/self/fdinfo/<fd>` cannot be read or does not
/// contain a valid octal `flags:` field.
pub fn fd_has_nonblocking(fd: BorrowedFd<'_>) -> io::Result<bool> {
    let info = fs::read_to_string(format!("/proc/self/fdinfo/{}", fd.as_raw_fd()))?;
    fdinfo_has_nonblocking(&info, O_NONBLOCK)
}

/// The numeric user and group that the fixture assigned to the serving child.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChildIds {
    /// The unprivileged user.
    pub uid: u32,
    /// The unprivileged primary group.
    pub gid: u32,
}

impl ChildIds {
    /// Parses the numeric UID and GID arguments.
    ///
    /// # Errors
    ///
    /// Refuses a word outside the unsigned numeric ID range.
    pub fn parse(uid: &OsStr, gid: &OsStr) -> io::Result<Self> {
        Ok(Self {
            uid: number(uid)?,
            gid: number(gid)?,
        })
    }

    fn check(self) -> io::Result<()> {
        if self.uid == 0 || self.gid == 0 {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "root child id",
            ));
        }
        Ok(())
    }
}

/// Refuses the outer or a non-private mount namespace before accessing the device.
///
/// # Errors
///
/// Refuses a missing namespace identity, the outer namespace, non-private
/// propagation, or an unreadable or malformed kernel mount table.
pub fn check_namespace(outside: &OsStr) -> io::Result<()> {
    if !outside
        .as_bytes()
        .strip_prefix(b"mnt:[")
        .and_then(|value| value.strip_suffix(b"]"))
        .is_some_and(|number| !number.is_empty() && number.iter().all(u8::is_ascii_digit))
        || fs::read_link("/proc/self/ns/mnt")?.as_os_str() == outside
    {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "mount requires a separate mount namespace",
        ));
    }

    let table = fs::read("/proc/self/mountinfo")?;
    for entry in mount_entries(&table)? {
        if entry.has_optional_fields {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "mount namespace must have private propagation",
            ));
        }
    }
    Ok(())
}

/// Checks the serving process before giving it the inherited device.
///
/// # Errors
///
/// Refuses a uid, gid, group or capability that violates the child contract,
/// an unreadable status or a descriptor that cannot be duplicated.
pub fn serving_device(ids: ChildIds) -> io::Result<File> {
    ids.check()?;
    check_child_status(&fs::read_to_string("/proc/self/status")?, ids)?;
    Ok(File::from(io::stdin().as_fd().try_clone_to_owned()?))
}

/// Starts the fixed model mount on the verified serving device.
///
/// # Errors
///
/// Returns an error if the model owner cannot be constructed. Once the process
/// watchdog starts, the serving lifecycle exits the process after shutdown.
pub fn serve_models(device: impl Device, ids: ChildIds, link: ModelLink) -> io::Result<Infallible> {
    run_models(device, ids, link, &SystemClock::polling(), || {})
}

fn run_models(
    device: impl Device,
    ids: ChildIds,
    link: ModelLink,
    clock: &SystemClock,
    check: impl Fn(),
) -> io::Result<Infallible> {
    let account = Account::new(PROCESS_BYTES);
    let second = link.second_volume()?;
    adapter::with_model_owner(link, clock, &SystemRandom, |owner| {
        run_mount(
            device,
            owner,
            &account,
            adapter::model_config(ids.uid),
            second,
            check,
        )
    })
}

fn run_mount(
    device: impl Device,
    owner: Owner<'_, impl Datagram>,
    account: &Account,
    config: MountConfig<'_>,
    second: Option<&[u8]>,
    check: impl Fn(),
) -> io::Result<Infallible> {
    let (mut owner, storage) = adapter::prepare(owner, account).map_err(io::Error::other)?;
    serve(
        device,
        HELPER_INTERVAL,
        &mut owner,
        |owner, device| {
            check();
            let mut runner =
                adapter::start(owner, config, second, &SystemRandom).map_err(io::Error::other)?;
            adapter::run_prepared(device, &mut runner, storage).map_err(io::Error::other)
        },
        |owner| {
            check();
            close_owner(owner);
            check();
        },
    )
}

fn check_child_status(status: &str, ids: ChildIds) -> io::Result<()> {
    let field = |name: &str| status.lines().find_map(|line| line.strip_prefix(name));
    let matches_id = |name, expected| {
        field(name).is_some_and(|value| {
            let mut words = value.split_ascii_whitespace();
            words
                .by_ref()
                .take(4)
                .filter(|word| word.parse::<u32>() == Ok(expected))
                .count()
                == 4
                && words.next().is_none()
        })
    };
    let clear_caps = ["CapInh:", "CapPrm:", "CapEff:", "CapBnd:", "CapAmb:"]
        .into_iter()
        .all(|name| {
            field(name).is_some_and(|value| u64::from_str_radix(value.trim(), 16) == Ok(0))
        });
    if matches_id("Uid:", ids.uid)
        && matches_id("Gid:", ids.gid)
        && field("Groups:").is_some_and(|value| value.trim().is_empty())
        && clear_caps
        && field("NoNewPrivs:").is_some_and(|value| value.trim() == "1")
    {
        Ok(())
    } else {
        Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "serving process retained privilege",
        ))
    }
}

/// Mounts at a fixture-owned path and runs the child with the device as stdin.
///
/// The command and arguments come from the fixture or the mount executable.
/// A successful result proves that the target is absent from the mount table.
/// The returned status is the serving child's own exit status.
///
/// # Errors
///
/// Refuses failed isolation checks or I/O, failed child launch or wait, or a
/// mount that remains after the two bounded detach attempts, or a mountpoint
/// occupied by a different mount.
/// If the new mount cannot be identified after mounting, its device is closed
/// and the owner of the mount namespace must remove the remaining mount.
pub fn run_parent(
    target: &Path,
    outside: &OsStr,
    ids: ChildIds,
    executable: &Path,
    arguments: &[&OsStr],
) -> io::Result<ExitStatus> {
    let mut command = user_command(ids.uid, ids.gid);
    command.arg(executable).args(arguments);
    mount_and_wait(target, outside, ids, command)
}

/// Builds the child command with the mount fixture's privilege restrictions.
pub(in crate::mount) fn user_command(uid: u32, gid: u32) -> Command {
    let mut command = Command::new("/usr/bin/setpriv");
    command.args([
        "--reuid",
        &uid.to_string(),
        "--regid",
        &gid.to_string(),
        "--clear-groups",
        "--no-new-privs",
        "--bounding-set=-all",
        "--inh-caps=-all",
        "--ambient-caps=-all",
        "--",
    ]);
    command
}

pub(super) fn mount_and_wait(
    target: &Path,
    outside: &OsStr,
    ids: ChildIds,
    mut command: Command,
) -> io::Result<ExitStatus> {
    with_mount(
        target,
        outside,
        ids,
        open_fuse_blocking,
        || Ok(()),
        |target, mount_id, device| {
            command.stdin(Stdio::from(device));
            let child = command.spawn();
            // Command owns the parent's device copy even after spawn returns.
            drop(command);
            let result = child.and_then(|mut child| child.wait());
            detach(target, mount_id)?;
            result
        },
    )
}

pub(super) fn with_mount<T>(
    target: &Path,
    outside: &OsStr,
    ids: ChildIds,
    open_device: impl FnOnce() -> io::Result<File>,
    before_mount: impl FnOnce() -> io::Result<()>,
    run: impl FnOnce(&Path, u64, File) -> io::Result<T>,
) -> io::Result<T> {
    check_namespace(outside)?;
    ids.check()?;
    let target = target.canonicalize()?;
    if is_mounted(&target)? {
        return Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            "mountpoint is already mounted",
        ));
    }
    let device = open_device()?;
    before_mount()?;
    writeln!(
        io::stderr().lock(),
        "warning: the contents shown by this lab mount are not authenticated"
    )?;
    ironafs_os::mount_fuse(&target, device.as_fd(), 0o40755, ids.uid, ids.gid)?;
    let MountAt::IronAfs(mount_id) = mount_at(&target)? else {
        return Err(io::Error::other("could not identify the new mount"));
    };

    run(&target, mount_id, device)
}

/// Whether the target still has a mount in this namespace.
///
/// # Errors
///
/// Returns the mount table's I/O or framing error.
pub fn is_mounted(target: &Path) -> io::Result<bool> {
    Ok(mount_at(target)? != MountAt::Empty)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum MountAt {
    Empty,
    IronAfs(u64),
    Occupied,
}

impl MountAt {
    /// Authorizes a detach attempt only for the one mount recorded at startup.
    fn may_detach(self, mount_id: u64) -> io::Result<bool> {
        match self {
            Self::Empty => Ok(false),
            Self::IronAfs(id) if id == mount_id => Ok(true),
            Self::IronAfs(_) | Self::Occupied => Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                "mountpoint is occupied by another mount",
            )),
        }
    }
}

fn mount_at(target: &Path) -> io::Result<MountAt> {
    mount_at_in(&fs::read("/proc/self/mountinfo")?, target)
}

fn mount_at_in(table: &[u8], target: &Path) -> io::Result<MountAt> {
    let mut matches = mount_entries_at(table, target)?;
    Ok(match (matches.next(), matches.next()) {
        (None, _) => MountAt::Empty,
        (Some(entry), None) if entry.filesystem == b"fuse" && entry.source == b"ironafs" => {
            MountAt::IronAfs(entry.id)
        }
        _ => MountAt::Occupied,
    })
}

pub(super) fn mount_entries_at<'a>(
    table: &'a [u8],
    target: &Path,
) -> io::Result<impl Iterator<Item = MountEntry<'a>> + use<'a>> {
    // The kernel quotes space, tab, newline and backslash as octal.
    let mut encoded = Vec::new();
    for &byte in target.as_os_str().as_bytes() {
        match byte {
            b' ' => encoded.extend(b"\\040"),
            b'\t' => encoded.extend(b"\\011"),
            b'\n' => encoded.extend(b"\\012"),
            b'\\' => encoded.extend(b"\\134"),
            byte => encoded.push(byte),
        }
    }
    Ok(mount_entries(table)?.filter(move |entry| entry.path == encoded))
}

#[derive(Debug, PartialEq, Eq)]
pub(super) struct MountEntry<'a> {
    id: u64,
    path: &'a [u8],
    pub(super) options: &'a [u8],
    pub(super) filesystem: &'a [u8],
    pub(super) source: &'a [u8],
    has_optional_fields: bool,
}

fn mount_entries(table: &[u8]) -> io::Result<impl Iterator<Item = MountEntry<'_>>> {
    let mut entries = Vec::new();
    let invalid = io::ErrorKind::InvalidData;
    for line in table
        .split(|byte| *byte == b'\n')
        .filter(|line| !line.is_empty())
    {
        let mut fields = line.split(|byte| *byte == b' ');
        let id = fields
            .next()
            .and_then(|word| str::from_utf8(word).ok())
            .and_then(|word| word.parse().ok())
            .filter(|id| *id != 0)
            .ok_or(invalid)?;
        let path = fields.nth(3).ok_or(invalid)?;
        let options = fields.next().ok_or(invalid)?;
        let separator = fields.position(|field| field == b"-").ok_or(invalid)?;
        let filesystem = fields.next().ok_or(invalid)?;
        let source = fields.next().ok_or(invalid)?;
        let super_options = fields.next().ok_or(invalid)?;
        if [path, options, filesystem, source, super_options]
            .iter()
            .any(|field| field.is_empty())
        {
            return Err(invalid.into());
        }
        entries.push(MountEntry {
            id,
            path,
            options,
            filesystem,
            source,
            has_optional_fields: separator != 0,
        });
    }
    if entries.is_empty() {
        return Err(invalid.into());
    }
    Ok(entries.into_iter())
}

fn detach(target: &Path, mount_id: u64) -> io::Result<()> {
    let seconds = format!("{}s", DETACH_WAIT.as_secs());
    detach_with(target, mount_id, |flags| {
        let mut command = Command::new("/usr/bin/timeout");
        command.args(["--signal=KILL", &seconds, "/usr/bin/umount"]);
        let _ = detach_command(&mut command, target, flags).status();
        true
    })
    .map(|_| ())
}

/// Returns false if the attempt was interrupted before detach could be proved.
fn detach_with(
    target: &Path,
    mount_id: u64,
    mut attempt: impl FnMut(&[&str]) -> bool,
) -> io::Result<bool> {
    for flags in [&[][..], &["-l"][..]] {
        if !mount_at(target)?.may_detach(mount_id)? {
            return Ok(true);
        }
        if !attempt(flags) {
            return Ok(false);
        }
    }
    if mount_at(target)?.may_detach(mount_id)? {
        Err(io::Error::other("mount remains after detach"))
    } else {
        Ok(true)
    }
}

fn detach_command<'a>(command: &'a mut Command, target: &Path, flags: &[&str]) -> &'a mut Command {
    command
        .args(["--internal-only", "--no-canonicalize"])
        .args(flags)
        .arg("--")
        .arg(target)
}
