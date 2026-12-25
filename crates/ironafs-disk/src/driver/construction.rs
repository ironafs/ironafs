// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The driver's construction (seams and scheduling specification, 5.5,
//! point 6): the walk to the state directory by open handles, the checks of
//! who may reach it, and its lock.
//!
//! It makes, changes and repairs nothing.
//!
//! TODO(#99): these checks wait for their calls in `ironafs-os` (section 13,
//! Q17): the access lists of the directories and of `clean`, and on macOS
//! the filesystem's id and whether it is local and respects ownership; and
//! the probes of O41, point 3. An error in reading one is a refusal.

use std::error::Error;
use std::fmt;
use std::fs::TryLockError;
use std::io::{self, ErrorKind};
use std::path::{Component, Path, PathBuf};

use super::{Opened, State, identify};
use crate::host::{Host, Kind, Refused, Status};

/// The administrator's account.
const ADMINISTRATOR: u32 = 0;

/// The rights of the group and of all others to write.
const OTHERS_WRITE: u32 = 0o022;

/// Every right of the group and of all others.
const OTHERS_ANY: u32 = 0o077;

/// Why the state directory was not opened. `Missing` can pass; any
/// other ends the start.
#[derive(Debug)]
pub(crate) enum OpenError {
    /// The daemon runs as the administrator (O24, point 1).
    Administrator,
    /// The path is not one from the top, made of plain names, to a
    /// directory below it.
    Path(PathBuf),
    /// The directory at this path, the state directory or one above it, is
    /// not there now.
    Missing(PathBuf, Cause),
    /// The directory at this path, the state directory or one above it, is
    /// not usable.
    Place(PathBuf, Fault),
    /// Another process holds the state directory.
    Locked,
    /// The lock cannot be taken, for a reason other than its holder.
    Lock(io::Error),
}

/// Why a directory counts as missing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Cause {
    /// Nothing has its name.
    Absent,
    /// The directory opened is not the one just seen under its name.
    Exchanged,
}

/// What is wrong with a directory on the way, or with the state directory.
#[derive(Debug)]
pub(crate) enum Fault {
    /// It cannot be opened or looked at.
    Io(io::Error),
    /// It is a symbolic link.
    Link,
    /// It is something else that is not a directory.
    NotDirectory,
    /// The state directory is on another volume than its parent.
    Volume,
    /// An account it must not belong to owns it.
    Owner,
    /// The owner lacks a right the daemon needs.
    OwnerAccess,
    /// Another account has a right to it that none may have.
    Access,
}

impl From<io::Error> for Fault {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

impl From<Refused> for Fault {
    fn from(refused: Refused) -> Self {
        match refused {
            Refused::Link => Self::Link,
            Refused::Io(error) if error.kind() == ErrorKind::NotADirectory => Self::NotDirectory,
            Refused::Io(error) => Self::Io(error),
        }
    }
}

impl fmt::Display for Fault {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(error) => write!(formatter, "it cannot be opened: {error}"),
            Self::Link => formatter.write_str("it is a symbolic link"),
            Self::NotDirectory => formatter.write_str("it is not a directory"),
            Self::Volume => formatter.write_str(
                "it is on another volume than its parent; mount the volume on the parent",
            ),
            Self::Owner => formatter.write_str("it belongs to another account"),
            Self::OwnerAccess => {
                formatter.write_str("the owner needs read, write and search rights")
            }
            Self::Access => formatter.write_str("other accounts have too many rights to it"),
        }
    }
}

impl fmt::Display for OpenError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Administrator => {
                formatter.write_str("the daemon must not run as the administrator")
            }
            Self::Missing(path, cause) => {
                let cause = match cause {
                    Cause::Absent => "it is not there",
                    Cause::Exchanged => "it was exchanged while it was opened",
                };
                write!(formatter, "missing {}: {cause}", path.display())
            }
            Self::Path(path) => write!(
                formatter,
                "the state directory's path is not absolute and plain: {}",
                path.display()
            ),
            Self::Place(path, fault) => {
                write!(formatter, "refused {}: {fault}", path.display())
            }
            Self::Locked => formatter.write_str("another process holds the state directory"),
            Self::Lock(error) => write!(formatter, "locking the state directory failed: {error}"),
        }
    }
}

impl Error for OpenError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Place(_, Fault::Io(error)) | Self::Lock(error) => Some(error),
            Self::Administrator
            | Self::Missing(..)
            | Self::Path(_)
            | Self::Place(..)
            | Self::Locked => None,
        }
    }
}

/// Opens the state directory at `path` in the steps of 5.5, point 6.
pub(super) fn construct<H: Host>(host: H, path: &Path) -> Result<State<H>, OpenError> {
    let account = host.account();
    if account == ADMINISTRATOR {
        return Err(OpenError::Administrator);
    }
    let names = plain_names(path).ok_or_else(|| OpenError::Path(path.to_owned()))?;
    let Some((name, above)) = names.split_last() else {
        return Err(OpenError::Path(path.to_owned()));
    };
    // Above the state directory nobody but the administrator may exchange
    // the next name or add one. The state directory is the daemon's alone.
    let above_it = |status| check(status, ADMINISTRATOR, OTHERS_WRITE);

    // The walk, each directory checked before the next name is looked up.
    let mut at = PathBuf::from("/");
    let place = |at: &Path, fault: Fault| OpenError::Place(at.to_owned(), fault);
    let mut parent = host.open_top().map_err(|error| place(&at, error.into()))?;
    let mut held = host
        .dir_status(&parent)
        .map_err(|error| place(&at, error.into()))?;
    above_it(held).map_err(|fault| place(&at, fault))?;
    for name in above {
        at.push(name);
        (parent, held) = step(&host, &parent, name, &at, H::open_above)?;
        above_it(held).map_err(|fault| place(&at, fault))?;
    }

    // The state directory itself.
    at.push(name);
    let (root, status) = step(&host, &parent, name, &at, H::open_dir)?;
    let device = status.identity.device;
    if device != held.identity.device {
        return Err(place(&at, Fault::Volume));
    }
    check_own(status, account).map_err(|fault| place(&at, fault))?;

    // The lock, on the directory just checked.
    host.try_lock(&root).map_err(|error| match error {
        TryLockError::WouldBlock => OpenError::Locked,
        TryLockError::Error(error) => OpenError::Lock(error),
    })?;

    Ok(State { host, root, device })
}

/// The names of `path` from the top down, or `None` if it does not start
/// there, climbs, or has a name that is not text.
fn plain_names(path: &Path) -> Option<Vec<&str>> {
    let mut components = path.components();
    if components.next() != Some(Component::RootDir) {
        return None;
    }
    components
        .map(|component| match component {
            Component::Normal(name) => name.to_str(),
            _ => None,
        })
        .collect()
}

/// Opens the directory `name` in `dir`, whose path is `at`, with `open`,
/// and says what it is.
fn step<H: Host>(
    host: &H,
    dir: &H::Dir,
    name: &str,
    at: &Path,
    open: impl Fn(&H, &H::Dir, &str) -> Result<H::Dir, Refused>,
) -> Result<(H::Dir, Status), OpenError> {
    let place = |fault| OpenError::Place(at.to_owned(), fault);
    let missing = |cause| OpenError::Missing(at.to_owned(), cause);
    let failed = |refused| match refused {
        Refused::Io(error) if error.kind() == ErrorKind::NotFound => missing(Cause::Absent),
        refused => place(refused.into()),
    };
    let entry = host
        .entry(dir, name)
        .map_err(|error| failed(error.into()))?;
    match entry.kind {
        Kind::Dir => {}
        Kind::Link => return Err(place(Fault::Link)),
        Kind::File | Kind::Special => return Err(place(Fault::NotDirectory)),
    }
    let opened = open(host, dir, name).map_err(failed)?;
    match identify(host, opened, entry.identity).map_err(|error| place(error.into()))? {
        Opened::Same(dir, status) => Ok((dir, status)),
        Opened::NoDirectory => Err(place(Fault::NotDirectory)),
        Opened::Another => Err(missing(Cause::Exchanged)),
    }
}

/// Refuses a directory that `owner` does not own, or to which the mode
/// gives the group or all others one of the rights `forbidden`.
fn check(status: Status, owner: u32, forbidden: u32) -> Result<(), Fault> {
    if status.owner != owner {
        return Err(Fault::Owner);
    }
    if status.mode & forbidden != 0 {
        return Err(Fault::Access);
    }
    Ok(())
}

/// Checks that `account` alone owns, reads, writes and searches the directory.
pub(super) fn check_own(status: Status, account: u32) -> Result<(), Fault> {
    check(status, account, OTHERS_ANY)?;
    if status.mode & 0o700 != 0o700 {
        return Err(Fault::OwnerAccess);
    }
    Ok(())
}
