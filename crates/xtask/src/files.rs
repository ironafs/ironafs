// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Filesystem steps several commands share, each taking the caller's
//! mapping from an I/O error to its own error type.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process;
use std::sync::atomic::{AtomicU64, Ordering};

#[cfg(test)]
pub(crate) mod tests;

/// Removes `dir` and everything in it; a missing directory is already
/// removed.
///
/// # Errors
///
/// Returns `error` applied to the failure if the directory exists and
/// cannot be removed.
pub(crate) fn remove_dir<E>(dir: &Path, error: impl FnOnce(io::Error) -> E) -> Result<(), E> {
    match fs::remove_dir_all(dir) {
        Err(failure) if failure.kind() != io::ErrorKind::NotFound => Err(error(failure)),
        _ => Ok(()),
    }
}

/// The UTF-8 text of the file at `path`, or `None` if it does not exist.
///
/// # Errors
///
/// Returns `error` applied to the failure if the file cannot be read for
/// any other reason, or is not UTF-8.
pub(crate) fn read_if_exists<E>(
    path: &Path,
    error: impl FnOnce(io::Error) -> E,
) -> Result<Option<String>, E> {
    match fs::read_to_string(path) {
        Err(failure) if failure.kind() == io::ErrorKind::NotFound => Ok(None),
        result => result.map(Some).map_err(error),
    }
}

/// The filesystem steps of a staged write: creating the staged file,
/// renaming it into place, and removing it.
pub(crate) trait Staging {
    /// Creates `path`, failing if it exists, opened for writing.
    ///
    /// # Errors
    ///
    /// Returns the system's error, [`io::ErrorKind::AlreadyExists`] among
    /// them.
    fn create_new(&self, path: &Path) -> io::Result<File>;

    /// Writes all of `contents` to `file`.
    ///
    /// # Errors
    ///
    /// Returns the system's error; part of `contents` may have been
    /// written.
    fn write(&self, file: &mut File, contents: &[u8]) -> io::Result<()>;

    /// Makes `file` readable and writable by its owner, through its handle
    /// and so whatever its path now names. On Unix this sets the mode to
    /// 0o600, which the umask does not mask. Elsewhere nothing is done and
    /// nothing is checked: on Windows the file keeps the access list it
    /// inherits from its directory, and one that allows creating, writing
    /// and renaming but denies reading leaves a file that cannot be read
    /// back.
    ///
    /// # Errors
    ///
    /// Returns the system's error.
    fn make_readable(&self, file: &File) -> io::Result<()>;

    /// Renames `from` to `to`, replacing `to`. On the local filesystems a
    /// command's target directory is expected on, a rename within one
    /// directory is atomic: `rename(2)` on Linux and macOS, `MoveFileExW`
    /// with `MOVEFILE_REPLACE_EXISTING` on Windows, and a failure leaves
    /// both names as they were.
    ///
    /// # Errors
    ///
    /// Returns the system's error; the rename then did not take effect.
    fn rename(&self, from: &Path, to: &Path) -> io::Result<()>;

    /// Removes the file `path`.
    ///
    /// # Errors
    ///
    /// Returns the system's error, [`io::ErrorKind::NotFound`] among them.
    fn remove_file(&self, path: &Path) -> io::Result<()>;
}

/// The real filesystem.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Disk;

impl Staging for Disk {
    fn create_new(&self, path: &Path) -> io::Result<File> {
        OpenOptions::new().create_new(true).write(true).open(path)
    }

    fn write(&self, file: &mut File, contents: &[u8]) -> io::Result<()> {
        file.write_all(contents)
    }

    fn make_readable(&self, file: &File) -> io::Result<()> {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;

            file.set_permissions(fs::Permissions::from_mode(0o600))
        }
        #[cfg(not(unix))]
        {
            let _ = file;
            Ok(())
        }
    }

    fn rename(&self, from: &Path, to: &Path) -> io::Result<()> {
        fs::rename(from, to)
    }

    fn remove_file(&self, path: &Path) -> io::Result<()> {
        fs::remove_file(path)
    }
}

/// A staged file, as [`publish_staged`] hands it to its `publish`.
#[derive(Debug)]
pub(crate) struct Staged<'a, S> {
    staging: &'a S,
    path: &'a Path,
    renamed: bool,
}

impl<S: Staging> Staged<'_, S> {
    /// The staged file's path, for a `publish` that links it into place.
    pub(crate) fn path(&self) -> &Path {
        self.path
    }

    /// Renames the staged file to `target`, replacing it
    /// ([`Staging::rename`]). After a rename that took effect the staged
    /// name no longer holds the file, and [`publish_staged`] removes
    /// nothing there.
    ///
    /// # Errors
    ///
    /// Returns the system's error; the rename then did not take effect.
    pub(crate) fn rename(&mut self, target: &Path) -> io::Result<()> {
        self.staging.rename(self.path, target)?;
        self.renamed = true;
        Ok(())
    }
}

/// Creates a new file in `directory` under a name no other process or call
/// uses, `.ironafs-<tag>-<pid>-<n>`, fills it with `write`, and hands it
/// to `publish`, which links it into place by [`Staged::path`] or renames
/// it there with [`Staged::rename`]. The staged file is removed afterwards
/// unless that rename took effect: the staged name then no longer holds
/// the file, and removing it could only remove something else's.
///
/// # Errors
///
/// Returns `io_error` applied to the operation, its path and failure of a
/// staging step, and `publish`'s error, also when it follows a rename that
/// took effect. A failure to remove the staged file is reported after a
/// `publish` that succeeded, and not beside `publish`'s own error.
pub(crate) fn publish_staged<S: Staging, E>(
    staging: &S,
    directory: &Path,
    tag: &str,
    write: impl FnOnce(&mut File) -> io::Result<()>,
    publish: impl FnOnce(&mut Staged<'_, S>) -> Result<(), E>,
    io_error: impl Fn(&'static str, &Path, io::Error) -> E,
) -> Result<(), E> {
    let (path, written) = stage(staging, directory, tag, write, &io_error)?;
    let mut staged = Staged {
        staging,
        path: &path,
        renamed: false,
    };
    let published = written.and_then(|()| publish(&mut staged));
    if staged.renamed {
        return published;
    }
    let cleaned = remove_staged(staging, &path, &io_error);
    published.and(cleaned)
}

/// [`publish_staged`] on the real filesystem, for a `publish` that links
/// the staged file into place and so needs only its path. Such a `publish`
/// cannot say that it moved the file, so the staged name is always removed
/// afterwards, a name already gone counting as removed; a `publish` that
/// renames the file takes [`publish_staged`] and [`Staged::rename`].
///
/// # Errors
///
/// As [`publish_staged`].
pub(crate) fn write_staged<E>(
    directory: &Path,
    tag: &str,
    write: impl FnOnce(&mut File) -> io::Result<()>,
    publish: impl FnOnce(&Path) -> Result<(), E>,
    io_error: impl Fn(&'static str, &Path, io::Error) -> E,
) -> Result<(), E> {
    publish_staged(
        &Disk,
        directory,
        tag,
        write,
        |staged| publish(staged.path()),
        io_error,
    )
}

/// Writes `contents` to a new staged file beside `target`, named as
/// [`write_staged`] names it, and renames it into place, so a reader sees
/// the old contents or the new, never a partial file. Once written, the
/// staged file is made readable by its owner through the handle that
/// created it ([`Staging::make_readable`]), and no path is opened again
/// between the creation and the rename. If that fails, so does the write,
/// before anything is published. On Unix a file that is published can
/// therefore be read back by the account that wrote it whatever the umask;
/// on Windows nothing establishes or checks that, and a published file is
/// readable only if the access list it inherits allows it. The staged
/// file is removed only if the rename did not take effect: after
/// one that did, the staged name no longer holds the file, and removing it
/// could only remove something else's.
///
/// # Errors
///
/// Returns `io_error` applied to the operation, its path and failure of a
/// failed create or write (which includes making it readable), at the
/// staged path, or of a failed rename, at `target`. An error means the rename did not take effect, as
/// [`Staging::rename`] reports it; a failure to remove the staged file
/// after a failed rename is not reported beside the rename's own.
pub(crate) fn replace_staged<E>(
    staging: &impl Staging,
    target: &Path,
    contents: &[u8],
    io_error: impl Fn(&'static str, &Path, io::Error) -> E,
) -> Result<(), E> {
    let directory = target.parent().unwrap_or_else(|| Path::new("."));
    let tag = target
        .file_name()
        .map_or_else(|| "file".into(), |name| name.to_string_lossy());
    publish_staged(
        staging,
        directory,
        &tag,
        |file| {
            staging.write(file, contents)?;
            staging.make_readable(file)
        },
        |staged| {
            staged
                .rename(target)
                .map_err(|error| io_error("rename temporary file", target, error))
        },
        &io_error,
    )
}

/// Creates the next staged file for `tag` in `directory` and fills it with
/// `write`. Returns its path and the write's result; a file that cannot be
/// created is an error, with nothing to remove.
fn stage<E>(
    staging: &impl Staging,
    directory: &Path,
    tag: &str,
    write: impl FnOnce(&mut File) -> io::Result<()>,
    io_error: &impl Fn(&'static str, &Path, io::Error) -> E,
) -> Result<(PathBuf, Result<(), E>), E> {
    let staged = staged_path(directory, tag);
    let mut file = staging
        .create_new(&staged)
        .map_err(|error| io_error("create temporary file", &staged, error))?;
    let written =
        write(&mut file).map_err(|error| io_error("write temporary file", &staged, error));
    drop(file);
    Ok((staged, written))
}

/// Removes a staged file; one already gone is removed.
fn remove_staged<E>(
    staging: &impl Staging,
    staged: &Path,
    io_error: &impl Fn(&'static str, &Path, io::Error) -> E,
) -> Result<(), E> {
    match staging.remove_file(staged) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => {
            Err(io_error("remove temporary file", staged, error))
        }
        _ => Ok(()),
    }
}

/// The next staging path for `tag` in `directory`.
fn staged_path(directory: &Path, tag: &str) -> PathBuf {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    directory.join(format!(".ironafs-{tag}-{}-{n}", process::id()))
}
