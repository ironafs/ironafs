// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Store preflight and the permitted Git process context.

use std::borrow::Cow;
use std::collections::BTreeSet;
use std::ffi::OsString;
use std::fs::{self, File, Metadata};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use crate::{Command, Error, cell::read_capped, intake::Clock};

const SEPARATE: &str = "repository, scratch index and empty inputs must be separate";

use super::{process, refusal};

#[derive(Clone, Debug)]
pub(super) struct Store {
    executable: PathBuf,
    repo: PathBuf,
    index: PathBuf,
    index_lock: PathBuf,
    global: PathBuf,
    home: PathBuf,
    pub(super) clock: Option<Clock>,
}

impl Store {
    pub(super) fn open(
        executable: &Path,
        repo: &Path,
        index: &Path,
        global: &Path,
        home: &Path,
    ) -> Result<Self, Error> {
        let resolved_executable = check_executable(executable)?;
        let repo = directory(repo)?;
        let home = directory(home)?;
        check_global(global)?;
        let global = canonical(global)?;
        let (Some(parent), Some(name)) = (index.parent(), index.file_name()) else {
            return Err(refusal("scratch index must be an absolute file path"));
        };
        let index = directory(parent)?.join(name);
        let mut lock = index.as_os_str().to_os_string();
        lock.push(".lock");
        let index_lock = PathBuf::from(lock);
        let resolved_index = existing_path(&index)?;
        let resolved_lock = existing_path(&index_lock)?;
        let index_paths = [&resolved_index, &resolved_lock];
        if [
            &home,
            &global,
            &resolved_executable,
            &resolved_index,
            &resolved_lock,
        ]
        .iter()
        .any(|path| path.starts_with(&repo))
            || index_paths.iter().any(|path| {
                path.starts_with(&home) || **path == global || **path == resolved_executable
            })
            || resolved_executable.starts_with(&home)
            || resolved_executable == global
        {
            return Err(refusal(SEPARATE));
        }
        let store = Self {
            executable: executable.to_owned(),
            repo,
            index,
            index_lock,
            global,
            home,
            clock: None,
        };
        store.preflight()?;
        Ok(store)
    }

    /// The operation arguments are supplied only by the fixed plumbing methods.
    pub(super) fn run(
        &self,
        operation: &'static str,
        args: &[&str],
        input: Option<Vec<u8>>,
        cap: usize,
    ) -> Result<Vec<u8>, Error> {
        self.preflight()?;
        process::run(
            self.command().args(args),
            operation,
            input,
            cap,
            self.clock.as_ref(),
        )
    }

    /// Cleans a lock left by a failed index operation under controller serialization.
    pub(super) fn with_index_lock<T>(
        &self,
        operation: impl FnOnce() -> Result<T, Error>,
    ) -> Result<T, Error> {
        self.check_index_parent()?;
        let lock_was_absent = metadata(&self.index_lock)?.is_none();
        let result = operation();
        if result.is_err() && lock_was_absent {
            self.remove_index_lock()?;
        }
        result
    }

    /// Holds the same lock that Git takes before changing the scratch index.
    pub(super) fn discard_index(&self) -> Result<(), Error> {
        self.check_index_parent()?;
        let lock = File::options()
            .write(true)
            .create_new(true)
            .open(&self.index_lock)
            .map_err(Error::path_io(
                "lock quarantine index for discard",
                &self.index_lock,
            ))?;
        let result = self.with_index_lock(|| match fs::remove_file(&self.index) {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(()),
            Err(error) => Err(Error::path_io("discard quarantine index", &self.index)(
                error,
            )),
        });
        drop(lock);
        self.remove_index_lock()?;
        result
    }

    fn remove_index_lock(&self) -> Result<(), Error> {
        self.check_index_parent()?;
        match fs::remove_file(&self.index_lock) {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(()),
            Err(error) => Err(Error::path_io(
                "remove quarantine index lock",
                &self.index_lock,
            )(error)),
        }
    }

    fn check_index_parent(&self) -> Result<(), Error> {
        check_directory(
            self.index
                .parent()
                .ok_or_else(|| refusal("scratch index must have a parent"))?,
        )
    }

    fn preflight(&self) -> Result<(), Error> {
        check_executable(&self.executable)?;
        check_directory(&self.repo)?;
        self.check_index_parent()?;
        if std::env::var_os("GIT_ALTERNATE_OBJECT_DIRECTORIES").is_some() {
            return Err(refusal(
                "alternate objects are forbidden in the parent environment",
            ));
        }
        check_global(&self.global)?;
        if !empty_directory(&self.home)? {
            return Err(refusal("home directory is not empty"));
        }
        if metadata(&self.index)?.is_some_and(|meta| !meta.is_file()) {
            return Err(refusal("scratch index is not a regular file"));
        }
        for name in ["config.worktree", "commondir", "gitdir", "worktrees"] {
            absent(&self.repo.join(name), "worktree configuration is forbidden")?;
        }
        check_objects(&self.repo.join("objects"))?;
        for name in ["objects/info/alternates", "objects/info/http-alternates"] {
            absent(&self.repo.join(name), "alternate objects are forbidden")?;
        }
        absent(&self.repo.join("shallow"), "shallow history is forbidden")?;
        absent(
            &self.repo.join("info/grafts"),
            "grafted history is forbidden",
        )?;
        let hooks = self.repo.join("hooks");
        if metadata(&hooks)?.is_some() && !empty_directory(&hooks)? {
            return Err(refusal("hooks directory is not empty"));
        }
        let info = self.repo.join("info");
        if metadata(&info)?.is_some_and(|meta| !meta.is_dir()) {
            return Err(refusal("repository info is not a regular directory"));
        }
        absent(
            &info.join("attributes"),
            "repository attributes are forbidden",
        )?;
        let path = self.repo.join("config");
        if !metadata(&path)?.is_some_and(|meta| meta.is_file()) {
            return Err(refusal("local config is not a regular file"));
        }
        let file = File::open(&path).map_err(Error::path_io("open quarantine config", &path))?;
        let bytes = read_capped(Some(file), 4096, || ())
            .map_err(Error::path_io("read quarantine config", &path))?
            .ok_or_else(|| refusal("local config exceeds the byte limit"))?;
        check_config(&bytes)
    }

    pub(super) fn command(&self) -> Command {
        let mut command = Command::new(&self.executable);
        command
            .current_dir(&self.home)
            .env_clear()
            .env("GIT_DIR", &self.repo) // Selects the bare store.
            .env("GIT_INDEX_FILE", &self.index) // Selects the only writable index.
            .env("GIT_CONFIG_NOSYSTEM", "1") // Disables system config.
            .env("GIT_CONFIG_GLOBAL", &self.global) // Replaces HOME and XDG config.
            .env("HOME", &self.home) // Sets Git's home to the empty directory.
            .env("LC_ALL", "C") // Selects a stable locale.
            .env("GIT_ATTR_NOSYSTEM", "1") // Disables system attributes.
            .env("GIT_NO_REPLACE_OBJECTS", "1") // Reads only original objects.
            .env("GIT_NO_LAZY_FETCH", "1") // Backs up the transport denial.
            .args(["--no-pager", "--no-replace-objects"])
            // Preflight refuses hooks, fsmonitor and local attribute inputs.
            // These overrides back up that check. protocol.allow independently
            // denies all transports; remote configuration is forbidden too.
            .arg("-c")
            .arg(setting("core.hooksPath=", &self.home))
            .arg("-c")
            .arg(setting("core.attributesFile=", &self.global))
            .args(["-c", "core.fsmonitor=false", "-c", "protocol.allow=never"]);
        command
    }
}

fn setting(key: &str, path: &Path) -> OsString {
    let mut value = OsString::from(key);
    value.push(path);
    value
}

fn check_executable(path: &Path) -> Result<PathBuf, Error> {
    if !path.is_absolute()
        || !native_executable_path(path)
        || !metadata(path)?.is_some_and(|meta| meta.is_file())
    {
        return Err(refusal("git executable must be an absolute regular file"));
    }
    let resolved = canonical(path)?;
    if executable_spelling(&resolved).as_os_str() != path.as_os_str() {
        return Err(refusal("git executable path must be canonical"));
    }
    Ok(resolved)
}

#[cfg(not(windows))]
fn native_executable_path(_: &Path) -> bool {
    true
}

#[cfg(windows)]
fn native_executable_path(path: &Path) -> bool {
    use std::path::{Component, Prefix};

    let mut parts = path.components();
    matches!(parts.next(), Some(Component::Prefix(prefix)) if matches!(prefix.kind(), Prefix::Disk(_)))
        && !parts
            .as_path()
            .as_os_str()
            .as_encoded_bytes()
            .contains(&b':')
        && path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("exe"))
}

/// Windows canonicalize returns a verbatim path. Compare its local disk
/// spelling to the caller's plain disk path without accepting verbatim inputs.
#[cfg(windows)]
pub(super) fn executable_spelling(resolved: &Path) -> Cow<'_, Path> {
    use std::path::{Component, Prefix};

    let mut parts = resolved.components();
    if let Some(Component::Prefix(prefix)) = parts.next()
        && let Prefix::VerbatimDisk(drive) = prefix.kind()
    {
        let mut native = PathBuf::from(format!("{}:", char::from(drive)));
        native.push(parts.as_path());
        return Cow::Owned(native);
    }
    Cow::Borrowed(resolved)
}

#[cfg(not(windows))]
pub(super) fn executable_spelling(resolved: &Path) -> Cow<'_, Path> {
    Cow::Borrowed(resolved)
}

fn check_global(path: &Path) -> Result<(), Error> {
    if !path.is_absolute() || !metadata(path)?.is_some_and(|meta| meta.is_file() && meta.len() == 0)
    {
        return Err(refusal(
            "global config must be an absolute empty regular file",
        ));
    }
    Ok(())
}

fn check_directory(path: &Path) -> Result<(), Error> {
    if !path.is_absolute() || !metadata(path)?.is_some_and(|meta| meta.is_dir()) {
        return Err(refusal(
            "quarantine directory must be an absolute regular directory",
        ));
    }
    Ok(())
}

fn directory(path: &Path) -> Result<PathBuf, Error> {
    check_directory(path)?;
    canonical(path)
}

fn existing_path(path: &Path) -> Result<PathBuf, Error> {
    if metadata(path)?.is_some_and(|meta| meta.is_file() || meta.is_dir()) {
        canonical(path)
    } else {
        Ok(path.to_owned())
    }
}

fn check_objects(path: &Path) -> Result<(), Error> {
    if !metadata(path)?.is_some_and(|meta| meta.is_dir()) {
        return Err(refusal("object directory is not a regular directory"));
    }
    let entries = fs::read_dir(path).map_err(Error::path_io("list quarantine objects", path))?;
    for entry in entries {
        let entry = entry.map_err(Error::path_io("read quarantine object directory", path))?;
        let name = entry.file_name();
        let bytes = name.as_encoded_bytes();
        let approved = matches!(bytes, b"info" | b"pack")
            || (bytes.len() == 2
                && bytes
                    .iter()
                    .all(|byte| byte.is_ascii_digit() || matches!(byte, b'a'..=b'f')));
        if !approved
            || !entry
                .file_type()
                .map_err(Error::path_io(
                    "inspect quarantine object directory entry",
                    path,
                ))?
                .is_dir()
        {
            return Err(refusal("invalid object store directory entry"));
        }
    }
    for name in ["info", "pack"] {
        if !metadata(&path.join(name))?.is_some_and(|meta| meta.is_dir()) {
            return Err(refusal("object directory is not a regular directory"));
        }
    }
    Ok(())
}

fn canonical(path: &Path) -> Result<PathBuf, Error> {
    fs::canonicalize(path).map_err(Error::path_io("resolve quarantine path", path))
}

fn metadata(path: &Path) -> Result<Option<Metadata>, Error> {
    match fs::symlink_metadata(path) {
        Ok(metadata) => Ok(Some(metadata)),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(error) => Err(Error::path_io("inspect quarantine path", path)(error)),
    }
}

fn empty_directory(path: &Path) -> Result<bool, Error> {
    if !metadata(path)?.is_some_and(|meta| meta.is_dir()) {
        return Err(refusal("quarantine path is not a regular directory"));
    }
    let mut entries =
        fs::read_dir(path).map_err(Error::path_io("inspect quarantine directory", path))?;
    Ok(entries
        .next()
        .transpose()
        .map_err(Error::path_io("read quarantine directory", path))?
        .is_none())
}

fn absent(path: &Path, reason: &'static str) -> Result<(), Error> {
    if metadata(path)?.is_some() {
        return Err(refusal(reason));
    }
    Ok(())
}

/// Recognizes the controller's bare SHA-1 config. Its initializer writes
/// ignorecase and precomposeunicode as false to preserve literal names.
/// Each accepted line has the same interpretation in Git. All unrecognized
/// sections, keys, values, duplicates and Git quoting syntax are refused.
fn check_config(bytes: &[u8]) -> Result<(), Error> {
    let bad = || refusal("forbidden local config");
    let text = std::str::from_utf8(bytes).map_err(|_| bad())?;
    let mut core = false;
    let mut seen = BTreeSet::new();
    for line in text.lines() {
        let line = line.trim_matches([' ', '\t']).to_ascii_lowercase();
        match line.as_str() {
            "" => continue,
            "[core]" => {
                core = true;
                continue;
            }
            line if line.starts_with("[include") => {
                return Err(refusal("config includes are forbidden"));
            }
            _ if !core => return Err(bad()),
            _ => {}
        }
        let (key, value) = line.split_once('=').ok_or_else(bad)?;
        let key = key.trim_end_matches([' ', '\t']);
        let value = value.trim_start_matches([' ', '\t']);
        match (key, value) {
            ("worktree", _) | ("bare", "false") => {
                return Err(refusal("worktree configuration is forbidden"));
            }
            ("fsmonitor", _) => return Err(refusal("fsmonitor configuration is forbidden")),
            ("repositoryformatversion", "0")
            | ("bare", "true")
            | ("filemode", "true" | "false")
            | ("ignorecase" | "precomposeunicode", "false") => {}
            _ => return Err(bad()),
        }
        if !seen.insert(key.to_owned()) {
            return Err(bad());
        }
    }
    if !seen.contains("repositoryformatversion") || !seen.contains("bare") {
        return Err(refusal("repository must have bare sha-1 configuration"));
    }
    Ok(())
}
