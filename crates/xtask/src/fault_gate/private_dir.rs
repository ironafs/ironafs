// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The one private scratch directory the witness stage, the release stage
//! and the self-test each make and remove. Every directory on its path,
//! from the filesystem root down, is inspected without following a link
//! before anything is made below it: it must be a directory, owned by this
//! user or by root, and writable by group or others only if it is sticky,
//! so no other user can rename what is in it. A missing directory is made
//! alone, with mode 0700, and inspected after it is made; the leaf is made
//! new, never reused. The identity of each directory, its device and
//! inode, is recorded as it is inspected, and the leaf is removed only
//! while each of them, the leaf among them, is still the one recorded: a
//! directory this run made.

use std::fs;
use std::path::{Path, PathBuf};

#[cfg(test)]
mod tests;

/// What the leaf's parent must be, besides a directory on a protected
/// path.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Parent {
    /// Any directory of the path: the witness and release stages', below
    /// the checkout's `target`.
    Protected,
    /// This user's own, writable by no one else: the self-test's, in the
    /// host's shared temporary directory.
    Own,
}

/// A private directory this run made, with the identities of the
/// directories from the filesystem root down to it.
#[derive(Debug)]
pub(crate) struct PrivateDir {
    path: PathBuf,
    #[cfg(unix)]
    chain: Vec<(PathBuf, Inspected)>,
    #[cfg(unix)]
    own: u32,
}

impl PrivateDir {
    /// The directory's path, below the canonical `top` it was made under.
    pub(crate) fn path(&self) -> &Path {
        &self.path
    }
}

/// A directory or file as its open handle, or an inspection that does not
/// follow a link, reports it.
#[cfg(any(unix, test))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Inspected {
    pub(crate) dir: bool,
    pub(crate) uid: u32,
    pub(crate) mode: u32,
    pub(crate) dev: u64,
    pub(crate) ino: u64,
}

#[cfg(unix)]
impl Inspected {
    fn from_metadata(metadata: &fs::Metadata) -> Self {
        use std::os::unix::fs::MetadataExt;
        Self {
            dir: metadata.is_dir(),
            uid: metadata.uid(),
            mode: metadata.mode(),
            dev: metadata.dev(),
            ino: metadata.ino(),
        }
    }

    /// The directory `path` names, inspected without following a link.
    ///
    /// # Errors
    ///
    /// Returns why it is not one: a link, not a directory, or not
    /// inspectable.
    pub(crate) fn directory(path: &Path) -> Result<Self, String> {
        let metadata = fs::symlink_metadata(path)
            .map_err(|error| format!("{} cannot be inspected: {error}", path.display()))?;
        if metadata.file_type().is_symlink() {
            Err(format!("{} is a link", path.display()))
        } else if metadata.is_dir() {
            Ok(Self::from_metadata(&metadata))
        } else {
            Err(format!("{} is not a directory", path.display()))
        }
    }

    /// Opens the directory `path`, which [`Self::directory`] read as
    /// `seen`, and reads it from its handle. The open is of `path/.`, which
    /// resolves only through a directory: a file put there since, a FIFO
    /// among them, is refused without being opened, so the open cannot
    /// block. The handle must be the directory that was seen, so a link
    /// put there since is refused too.
    ///
    /// # Errors
    ///
    /// Returns why it cannot be opened, or that it was replaced.
    pub(crate) fn open_dir(path: &Path, seen: &Self) -> Result<Self, String> {
        let opened = fs::File::open(path.join("."))
            .and_then(|file| file.metadata())
            .map(|metadata| Self::from_metadata(&metadata))
            .map_err(|error| {
                format!(
                    "{} cannot be opened as a directory: {error}",
                    path.display()
                )
            })?;
        if (opened.dev, opened.ino) == (seen.dev, seen.ino) {
            Ok(opened)
        } else {
            Err(format!(
                "{} was replaced after it was inspected",
                path.display()
            ))
        }
    }
}

/// Why another user could replace `dir`, or an entry in it, if one could:
/// it is not a directory, its owner is neither root nor `own`, or group or
/// others can write to it and it is not sticky. Checked of each directory
/// before anything below it is relied on, so each entry on the path keeps
/// naming the directory inspected.
#[cfg(any(unix, test))]
pub(crate) fn component_problem(dir: &Path, inspected: &Inspected, own: u32) -> Option<String> {
    if !inspected.dir {
        Some(format!("{} is not a directory", dir.display()))
    } else if inspected.uid != 0 && inspected.uid != own {
        Some(format!(
            "{} is owned by uid {}, not this user's {own} or root's: its owner can replace what \
             is in it",
            dir.display(),
            inspected.uid
        ))
    } else if inspected.mode & 0o022 != 0 && inspected.mode & 0o1000 == 0 {
        Some(format!(
            "group or others can replace what is in {}",
            dir.display()
        ))
    } else {
        None
    }
}

/// Why the leaf's parent, as inspected, cannot hold this user's private
/// directory under `rule`, if it cannot: under [`Parent::Own`], another
/// user owns it, or group or others can write to it.
#[cfg(any(unix, test))]
pub(crate) fn parent_problem(parent: &Inspected, rule: Parent, own: u32) -> Option<String> {
    if rule == Parent::Protected {
        None
    } else if parent.uid != own {
        Some(format!(
            "is owned by uid {}, not this user's {own}",
            parent.uid
        ))
    } else if parent.mode & 0o022 != 0 {
        Some("group or others can write to it".to_owned())
    } else {
        None
    }
}

/// Why the leaf, as its handle reports it after creation, is not the one
/// this run made, if it is not: a directory of `own` with mode 0700.
#[cfg(any(unix, test))]
pub(crate) fn leaf_problem(leaf: &Inspected, own: u32) -> Option<String> {
    if leaf.uid != own {
        Some(format!(
            "is owned by uid {}, not this user's {own}",
            leaf.uid
        ))
    } else if leaf.mode & 0o777 != 0o700 {
        Some(format!("has mode {:04o}, not 0700", leaf.mode & 0o777))
    } else {
        None
    }
}

/// This process's user id: the owner, read from its open handle, of a
/// file this run creates new in `dir` and then removes. No path lookup a
/// second user could redirect stands between the creation and the read.
///
/// # Errors
///
/// Returns why the file cannot be created or read.
#[cfg(unix)]
pub(crate) fn process_uid(dir: &Path) -> Result<u32, String> {
    use std::os::unix::fs::MetadataExt;
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let number = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let path = dir.join(format!(".check-fault-uid-{}-{number}", std::process::id()));
    let unread = |error: std::io::Error| {
        format!(
            "this process's user cannot be read at {}: {error}",
            path.display()
        )
    };
    let file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)
        .map_err(unread)?;
    let uid = file.metadata().map(|metadata| metadata.uid());
    drop(file);
    let removed = fs::remove_file(&path);
    let uid = uid.map_err(unread)?;
    removed.map_err(unread)?;
    Ok(uid)
}

/// Makes the private directory `top/<below…>/<leaf>`. This user's id is
/// read first, from a file made and removed in the host's temporary
/// directory, outside the path. Then each directory from the filesystem
/// root down to `top`, canonical, and down each of `below` is inspected,
/// and judged, before the next is relied on; one of `below` that does not
/// exist is made alone, with mode 0700, and inspected after it is made.
/// The leaf's parent must also pass `rule`. The leaf is made new, with
/// mode 0700, and must be this user's, with that mode, from its handle,
/// and its canonical path its own.
///
/// # Errors
///
/// Returns each refusal: a link, a file, a directory another user could
/// change, an existing leaf, or a directory that cannot be inspected or
/// made.
#[cfg(unix)]
pub(crate) fn make(
    top: &Path,
    below: &[&str],
    leaf: &str,
    rule: Parent,
) -> Result<PrivateDir, String> {
    let temporary = fs::canonicalize(std::env::temp_dir())
        .map_err(|error| format!("the temporary directory cannot be resolved: {error}"))?;
    let own = process_uid(&temporary)?;
    let top = fs::canonicalize(top)
        .map_err(|error| format!("{} cannot be resolved: {error}", top.display()))?;
    let mut chain = Vec::new();
    let mut downward: Vec<&Path> = top.ancestors().collect();
    downward.reverse();
    for dir in downward {
        judged(&mut chain, dir, Inspected::directory(dir)?, own)?;
    }
    let mut dir = top.clone();
    for part in below {
        dir.push(part);
        let seen = match fs::symlink_metadata(&dir) {
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                match new_dir(&dir) {
                    Err(error) if error.kind() != std::io::ErrorKind::AlreadyExists => {
                        return Err(format!("{} cannot be created: {error}", dir.display()));
                    }
                    _ => {}
                }
                let seen = Inspected::directory(&dir)?;
                Inspected::open_dir(&dir, &seen)?
            }
            _ => Inspected::directory(&dir)?,
        };
        judged(&mut chain, &dir, seen, own)?;
    }
    let parent = chain.last().map(|(_, parent)| *parent);
    if let Some(problem) = parent.and_then(|parent| parent_problem(&parent, rule, own)) {
        return Err(format!("{}: {problem}", dir.display()));
    }
    let path = dir.join(leaf);
    new_dir(&path).map_err(|error| {
        if error.kind() == std::io::ErrorKind::AlreadyExists {
            format!("{} already exists: it is not this run's", path.display())
        } else {
            format!("{} cannot be created: {error}", path.display())
        }
    })?;
    let seen = Inspected::directory(&path)?;
    let made = Inspected::open_dir(&path, &seen)?;
    if let Some(problem) = leaf_problem(&made, own) {
        return Err(format!("{} {problem}", path.display()));
    }
    let canonical = fs::canonicalize(&path)
        .map_err(|error| format!("{} cannot be resolved: {error}", path.display()))?;
    if canonical != path {
        return Err(format!(
            "{} resolves to {}, not itself",
            path.display(),
            canonical.display()
        ));
    }
    chain.push((path.clone(), made));
    Ok(PrivateDir { path, chain, own })
}

/// Off Unix, where the check does not run: nothing is made.
///
/// # Errors
///
/// Always.
#[cfg(not(unix))]
pub(crate) fn make(
    _top: &Path,
    _below: &[&str],
    _leaf: &str,
    _rule: Parent,
) -> Result<PrivateDir, String> {
    Err(super::WINDOWS_MISSING.to_owned())
}

/// Adds `dir`, as `inspected`, to `chain` once it passes
/// [`component_problem`].
#[cfg(unix)]
fn judged(
    chain: &mut Vec<(PathBuf, Inspected)>,
    dir: &Path,
    inspected: Inspected,
    own: u32,
) -> Result<(), String> {
    if let Some(problem) = component_problem(dir, &inspected, own) {
        return Err(problem);
    }
    chain.push((dir.to_path_buf(), inspected));
    Ok(())
}

/// Creates `dir`, which must not exist, with mode 0700.
#[cfg(unix)]
fn new_dir(dir: &Path) -> std::io::Result<()> {
    let mut builder = fs::DirBuilder::new();
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
    builder.create(dir)
}

impl PrivateDir {
    /// Removes the directory and what it holds, once each directory from
    /// the filesystem root down to it, the leaf among them, is still the
    /// one recorded when it was made or first inspected, with the owner it
    /// had then, and still passes [`component_problem`]. A directory
    /// replaced since is left in place.
    ///
    /// # Errors
    ///
    /// Returns why it was left in place, or why it cannot be removed.
    #[cfg(unix)]
    pub(crate) fn remove(self) -> Result<(), String> {
        for (dir, recorded) in &self.chain {
            let now = Inspected::directory(dir)?;
            if (now.dev, now.ino, now.uid) != (recorded.dev, recorded.ino, recorded.uid) {
                return Err(format!(
                    "{} is not the directory this run inspected or made: {} is left in place",
                    dir.display(),
                    self.path.display()
                ));
            }
            if let Some(problem) = component_problem(dir, &now, self.own) {
                return Err(problem);
            }
        }
        fs::remove_dir_all(&self.path)
            .map_err(|error| format!("{} cannot be removed: {error}", self.path.display()))
    }

    /// Off Unix, where the check does not run.
    ///
    /// # Errors
    ///
    /// Returns why it cannot be removed.
    #[cfg(not(unix))]
    pub(crate) fn remove(self) -> Result<(), String> {
        fs::remove_dir_all(&self.path)
            .map_err(|error| format!("{} cannot be removed: {error}", self.path.display()))
    }
}
