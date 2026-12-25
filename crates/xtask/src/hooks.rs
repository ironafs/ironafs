// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Management of the opt-in Git hooks.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::Stdio;

use crate::files::{self, Disk, Staged};
use crate::{Command, Error};

#[cfg(test)]
mod tests;

const HOOK_HEADER: &str = "\
#!/bin/sh
# SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
# SPDX-License-Identifier: GPL-3.0-or-later
# Managed by IronAFS cargo xtask
";

struct Hook {
    name: &'static str,
    command: &'static str,
    /// The commands that earlier versions on `main` wrote.
    earlier: &'static [&'static str],
}

const HOOKS: [Hook; 2] = [
    Hook {
        name: "pre-push",
        command: "exec cargo xtask pre-push\n",
        earlier: &["exec cargo xtask check\n"],
    },
    Hook {
        name: "commit-msg",
        command: "exec cargo xtask trailers commit \"$1\"\n",
        earlier: &[],
    },
];

const RESERVE_BACKUP: &str =
    "reserve hook backup (inspect the backup and remove it if no longer needed)";

/// Installs the pre-push and commit-msg hooks in the directory Git reports,
/// and brings up to date the ones an earlier version wrote.
///
/// # Errors
///
/// Returns an error if Git, filesystem access or backup reporting fails.
/// Replacing a foreign hook, which a managed one becomes when it is edited,
/// requires `force` and an unused backup path.
pub(super) fn install(force: bool, output: &mut impl Write) -> Result<(), Error> {
    install_in(&hooks_directory()?, force, output)
}

fn install_in(directory: &Path, force: bool, output: &mut impl Write) -> Result<(), Error> {
    let mut pending = Vec::new();
    // Check both destinations before changing either hook.
    for hook in HOOKS {
        let path = directory.join(hook.name);
        if needs_install(&hook, &path, force)? {
            pending.push((hook, path));
        }
    }
    if !pending.is_empty() {
        fs::create_dir_all(directory).map_err(Error::io("create hooks directory"))?;
        for (hook, path) in pending {
            install_hook(&hook, directory, &path, force, output)?;
        }
    }
    Ok(())
}

fn needs_install(hook: &Hook, path: &Path, force: bool) -> Result<bool, Error> {
    match installed_command(hook, path) {
        Ok(command) => Ok(force || command != Some(hook.command)),
        Err(Error::ForeignHook(_)) if force => {
            let backup = path.with_extension("xtask-backup");
            let error = match fs::symlink_metadata(&backup) {
                Ok(_) => io::ErrorKind::AlreadyExists.into(),
                Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(true),
                Err(error) => error,
            };
            Err(Error::path_io(RESERVE_BACKUP, &backup)(error))
        }
        Err(error) => Err(error),
    }
}

fn install_hook(
    hook: &Hook,
    directory: &Path,
    path: &Path,
    force: bool,
    output: &mut impl Write,
) -> Result<(), Error> {
    files::publish_staged(
        &Disk,
        directory,
        hook.name,
        |file| write_hook(file, hook.command),
        |staged| publish_hook(staged, hook, path, force, output),
        |operation, staged, error| Error::path_io(operation, staged)(error),
    )
}

/// The whole hook that runs `command`.
fn hook_text(command: &str) -> String {
    format!("{HOOK_HEADER}{command}")
}

fn write_hook(file: &mut File, command: &str) -> io::Result<()> {
    file.write_all(hook_text(command).as_bytes())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;

        file.set_permissions(fs::Permissions::from_mode(0o755))?;
    }
    Ok(())
}

fn publish_hook(
    staged: &mut Staged<'_, Disk>,
    hook: &Hook,
    path: &Path,
    force: bool,
    output: &mut impl Write,
) -> Result<(), Error> {
    let replace = |staged: &mut Staged<'_, Disk>| {
        staged
            .rename(path)
            .map_err(Error::path_io("replace hook", path))
    };
    if force {
        let backup = backup_foreign_hook(hook, path)?;
        let replaced = replace(staged);
        if let Some(backup) = backup {
            let reported = writeln!(output, "moved existing hook to {}", backup.display())
                .map_err(Error::io("report hook backup"));
            return replaced.and(reported);
        }
        return replaced;
    }

    // A hard link publishes the complete hook and fails if a hook is at the
    // path. One that an install wrote is replaced, which brings it up to date.
    // A custom hook saved there between the look and the rename is lost, here
    // and with `force`.
    match fs::hard_link(staged.path(), path) {
        Err(error)
            if error.kind() == io::ErrorKind::AlreadyExists
                && installed_command(hook, path)?.is_some() =>
        {
            replace(staged)
        }
        result => result.map_err(Error::path_io("install hook", path)),
    }
}

/// Moves a foreign hook to its backup path, which must be unused.
fn backup_foreign_hook(hook: &Hook, path: &Path) -> Result<Option<PathBuf>, Error> {
    match installed_command(hook, path) {
        Ok(_) => return Ok(None),
        Err(Error::ForeignHook(_)) => (),
        Err(error) => return Err(error),
    }

    let backup = path.with_extension("xtask-backup");
    // Reserve the name atomically so rename can only replace our own file.
    let reservation = OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(&backup)
        .map_err(Error::path_io(RESERVE_BACKUP, &backup))?;
    drop(reservation);
    if let Err(error) = fs::rename(path, &backup) {
        let _ = fs::remove_file(&backup);
        return Err(Error::path_io("move hook to backup", &backup)(error));
    }
    Ok(Some(backup))
}

/// Removes the managed hooks. An absent hook is already uninstalled.
///
/// # Errors
///
/// Returns an error if Git or the filesystem fails, or a hook is foreign,
/// which a managed one becomes when it is edited.
pub(super) fn uninstall() -> Result<(), Error> {
    uninstall_in(&hooks_directory()?)
}

fn uninstall_in(directory: &Path) -> Result<(), Error> {
    let hooks = HOOKS.map(|hook| (directory.join(hook.name), hook));
    // Check both hooks before removing either.
    for (path, hook) in &hooks {
        installed_command(hook, path)?;
    }
    for (path, hook) in hooks {
        if installed_command(&hook, &path)?.is_some() {
            fs::remove_file(&path).map_err(Error::path_io("remove hook", &path))?;
        }
    }
    Ok(())
}

/// The command that the hook at `path` runs, or `None` if there is no hook.
/// Only exactly what this or an earlier version writes for `hook` is ours.
/// Any other hook there is foreign, an edited managed one included.
fn installed_command(hook: &Hook, path: &Path) -> Result<Option<&'static str>, Error> {
    match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.is_file() => {
            let contents = fs::read(path).map_err(Error::path_io("read hook", path))?;
            for command in [&[hook.command], hook.earlier].concat() {
                if contents == hook_text(command).as_bytes() {
                    return Ok(Some(command));
                }
            }
        }
        Ok(_) => (),
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(Error::path_io("inspect hook", path)(error)),
    }
    Err(Error::ForeignHook(path.to_path_buf()))
}

fn hooks_directory() -> Result<PathBuf, Error> {
    const COMMAND: &str = "git rev-parse --git-path hooks";
    let output = Command::new("git")
        .args(["rev-parse", "--git-path", "hooks"])
        .stderr(Stdio::inherit())
        .output()
        .map_err(Error::io(COMMAND))?;
    Error::check_status(COMMAND, output.status)?;
    let path = output
        .stdout
        .strip_suffix(b"\n")
        .ok_or(Error::UnexpectedOutput(COMMAND))?;
    #[cfg(windows)]
    let path = path.strip_suffix(b"\r").unwrap_or(path);
    if path.is_empty() || path.contains(&0) {
        return Err(Error::UnexpectedOutput(COMMAND));
    }

    #[cfg(unix)]
    {
        use std::ffi::OsStr;
        use std::os::unix::ffi::OsStrExt;

        Ok(PathBuf::from(OsStr::from_bytes(path)))
    }
    #[cfg(not(unix))]
    {
        std::str::from_utf8(path)
            .map(PathBuf::from)
            .map_err(|_| Error::UnexpectedOutput(COMMAND))
    }
}
