// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Store preflight and the permitted Git process context.

use std::collections::BTreeSet;
use std::ffi::OsString;
use std::fs::{self, File, Metadata};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use crate::{Command, Error, cell::read_capped};

use super::{process, refusal};

#[derive(Debug)]
pub(super) struct Store {
    executable: PathBuf,
    repo: PathBuf,
    index: PathBuf,
    global: PathBuf,
    home: PathBuf,
}

impl Store {
    pub(super) fn open(
        executable: &Path,
        repo: &Path,
        index: &Path,
        global: &Path,
        home: &Path,
    ) -> Result<Self, Error> {
        check_executable(executable)?;
        let repo = directory(repo)?;
        let home = directory(home)?;
        let global = canonical(global)?;
        let (Some(parent), Some(name)) = (index.parent(), index.file_name()) else {
            return Err(refusal("scratch index must be an absolute file path"));
        };
        let index = directory(parent)?.join(name);
        if [&index, &home, &global]
            .iter()
            .any(|path| path.starts_with(&repo))
            || index.starts_with(&home)
            || index == global
        {
            return Err(refusal(
                "repository, scratch index and empty inputs must be separate",
            ));
        }
        let store = Self {
            executable: canonical(executable)?,
            repo,
            index,
            global,
            home,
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
        process::run(self.command().args(args), operation, input, cap)
    }

    fn preflight(&self) -> Result<(), Error> {
        check_executable(&self.executable)?;
        if std::env::var_os("GIT_ALTERNATE_OBJECT_DIRECTORIES").is_some() {
            return Err(refusal(
                "alternate objects are forbidden in the parent environment",
            ));
        }
        if !metadata(&self.global)?.is_some_and(|meta| meta.is_file() && meta.len() == 0) {
            return Err(refusal("global config must be an empty regular file"));
        }
        if !empty_directory(&self.home)? {
            return Err(refusal("home directory is not empty"));
        }
        if metadata(&self.index)?.is_some_and(|meta| !meta.is_file()) {
            return Err(refusal("scratch index is not a regular file"));
        }
        for name in ["config.worktree", "commondir", "gitdir", "worktrees"] {
            absent(&self.repo.join(name), "worktree configuration is forbidden")?;
        }
        for name in ["objects", "objects/info", "objects/pack"] {
            if !metadata(&self.repo.join(name))?.is_some_and(|meta| meta.is_dir()) {
                return Err(refusal("object directory is not a regular directory"));
            }
        }
        for name in ["objects/info/alternates", "objects/info/http-alternates"] {
            absent(&self.repo.join(name), "alternate objects are forbidden")?;
        }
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

    fn command(&self) -> Command {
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

fn check_executable(path: &Path) -> Result<(), Error> {
    let native_name = !cfg!(windows)
        || path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("exe"));
    if !path.is_absolute() || !native_name || !metadata(path)?.is_some_and(|meta| meta.is_file()) {
        return Err(refusal("git executable must be an absolute regular file"));
    }
    Ok(())
}

fn directory(path: &Path) -> Result<PathBuf, Error> {
    if !path.is_absolute() || !metadata(path)?.is_some_and(|meta| meta.is_dir()) {
        return Err(refusal(
            "quarantine directory must be an absolute regular directory",
        ));
    }
    canonical(path)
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

/// Recognizes the deliberately small subset emitted by bare SHA-1 init.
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
            | ("filemode" | "ignorecase" | "precomposeunicode", "true" | "false") => {}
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
