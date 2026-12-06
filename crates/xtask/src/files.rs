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

/// Creates a new file in `directory` under a name no other process or call
/// uses, `.ironafs-<tag>-<pid>-<n>`, fills it with `write`, and hands its
/// path to `publish`, which renames or links it into place. The staged file
/// is removed afterwards unless `publish` moved it.
///
/// # Errors
///
/// Returns `io_error` applied to the operation, path and failure of a
/// staging step, and `publish`'s error; a failure to remove the staged
/// file is reported after `publish`'s own.
pub(crate) fn write_staged<E>(
    directory: &Path,
    tag: &str,
    write: impl FnOnce(&mut File) -> io::Result<()>,
    publish: impl FnOnce(&Path) -> Result<(), E>,
    io_error: impl Fn(&'static str, &Path, io::Error) -> E,
) -> Result<(), E> {
    let (staged, written) = stage(&Disk, directory, tag, write, &io_error)?;
    let published = written.and_then(|()| publish(&staged));
    let cleaned = remove_staged(&Disk, &staged, &io_error);
    published.and(cleaned)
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
/// Returns `io_error` applied to the operation, path and failure of a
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
    let (staged, written) = stage(
        staging,
        directory,
        &tag,
        |file| {
            staging.write(file, contents)?;
            staging.make_readable(file)
        },
        &io_error,
    )?;
    let published = written.and_then(|()| {
        staging
            .rename(&staged, target)
            .map_err(|error| io_error("rename temporary file", target, error))
    });
    if published.is_ok() {
        return published;
    }
    let cleaned = remove_staged(staging, &staged, &io_error);
    published.and(cleaned)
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
