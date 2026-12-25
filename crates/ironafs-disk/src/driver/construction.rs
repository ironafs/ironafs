// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The driver's construction (seams and scheduling specification, 5.5,
//! point 6): the walk to the state directory by open handles, the checks of
//! who may reach it, its lock, and the sync of its parent.
//!
//! It changes nothing but the last step's directory of the clean tree, and
//! repairs nothing.
//!
//! TODO(#99): the probes of the root's volume (O41, point 3), and what an
//! access list grants beside the mode (section 13, Q16), are not checked
//! yet.

use std::error::Error;
use std::fmt;
use std::fs::TryLockError;
use std::io::{self, ErrorKind};
use std::path::{Component, Path, PathBuf};

use ironafs_cache::CLEAN_DIR;

use super::{State, enter};
use crate::host::{Host, Kind, Refused, Status};

/// The administrator's account.
const ADMINISTRATOR: u32 = 0;

/// The rights of the group and of all others to write.
const OTHERS_WRITE: u32 = 0o022;

/// Every right of the group and of all others.
const OTHERS_ANY: u32 = 0o077;

/// Why the state directory was not opened. The daemon does not start.
#[derive(Debug)]
pub(crate) enum OpenError {
    /// The path is not one from the top, made of plain names, to a
    /// directory below it.
    Path(PathBuf),
    /// The directory at this path, the state directory or one above it, is
    /// not usable.
    Place(PathBuf, Fault),
    /// Another process holds the state directory.
    Locked,
    /// The lock cannot be taken, for a reason other than its holder.
    Lock(io::Error),
    /// The state directory's parent cannot be synced.
    Parent(io::Error),
}

/// What is wrong with a directory on the way, or with the state directory.
#[derive(Debug)]
pub(crate) enum Fault {
    /// It cannot be opened or looked at, or is not there.
    Io(io::Error),
    /// It is a symbolic link.
    Link,
    /// It is something else that is not a directory.
    NotDirectory,
    /// It was exchanged between the look and the open.
    Exchanged,
    /// An account it must not belong to owns it.
    Owner,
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
            Self::Exchanged => formatter.write_str("it was exchanged while it was opened"),
            Self::Owner => formatter.write_str("it belongs to another account"),
            Self::Access => formatter.write_str("other accounts have too many rights to it"),
        }
    }
}

impl fmt::Display for OpenError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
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
            Self::Place(_, Fault::Io(error)) | Self::Lock(error) | Self::Parent(error) => {
                Some(error)
            }
            Self::Path(_) | Self::Place(..) | Self::Locked => None,
        }
    }
}

/// Opens the state directory at `path` in the five steps of 5.5, point 6.
pub(super) fn construct<H: Host>(host: H, path: &Path) -> Result<State<H>, OpenError> {
    let names = plain_names(path).ok_or_else(|| OpenError::Path(path.to_owned()))?;
    let Some((name, above)) = names.split_last() else {
        return Err(OpenError::Path(path.to_owned()));
    };
    let account = host.account();
    // Above the state directory no other account may exchange the next name
    // or, in the parent, add one. The state directory is the daemon's alone.
    let above_it = |status| check(status, &[ADMINISTRATOR, account], OTHERS_WRITE);
    let itself = |status| check(status, &[account], OTHERS_ANY);

    // 1. The walk, each directory checked before the next name is looked up.
    let mut at = PathBuf::from("/");
    let place = |at: &Path, fault: Fault| OpenError::Place(at.to_owned(), fault);
    let mut parent = host.open_top().map_err(|error| place(&at, error.into()))?;
    let status = host
        .dir_status(&parent)
        .map_err(|error| place(&at, error.into()))?;
    above_it(status).map_err(|fault| place(&at, fault))?;
    for name in above {
        at.push(name);
        let (dir, status) = step(&host, &parent, name).map_err(|fault| place(&at, fault))?;
        above_it(status).map_err(|fault| place(&at, fault))?;
        parent = dir;
    }

    // 2. The state directory itself.
    at.push(name);
    let (root, status) = step(&host, &parent, name).map_err(|fault| place(&at, fault))?;
    itself(status).map_err(|fault| place(&at, fault))?;

    // 3. The lock, on the directory just checked.
    host.try_lock(&root).map_err(|error| match error {
        TryLockError::WouldBlock => OpenError::Locked,
        TryLockError::Error(error) => OpenError::Lock(error),
    })?;

    // 4. The state directory's own entry.
    host.sync_dir(&parent).map_err(OpenError::Parent)?;

    // 5. Mostly it is there already. If it cannot be made, the calls on the
    // clean tree say so.
    let _ = host.make_dir(&root, CLEAN_DIR);

    Ok(State {
        host,
        root,
        device: status.identity.device,
    })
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

/// Opens the directory `name` in `dir`, and says what it is.
fn step<H: Host>(host: &H, dir: &H::Dir, name: &str) -> Result<(H::Dir, Status), Fault> {
    let entry = host.entry(dir, name)?;
    match entry.kind {
        Kind::Dir => enter(host, dir, name, entry.identity)?.ok_or(Fault::Exchanged),
        Kind::Link => Err(Fault::Link),
        Kind::File | Kind::Special => Err(Fault::NotDirectory),
    }
}

/// Refuses a directory that none of `owners` owns, or to which the mode
/// gives the group or all others one of the rights `forbidden`.
fn check(status: Status, owners: &[u32], forbidden: u32) -> Result<(), Fault> {
    if !owners.contains(&status.owner) {
        return Err(Fault::Owner);
    }
    if status.mode & forbidden != 0 {
        return Err(Fault::Access);
    }
    Ok(())
}
