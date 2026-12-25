// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Where the inventory's inputs come from: nextest's list and run, the
//! files in the working tree, and the base revision's files through git.

use std::env;
use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};
use std::process::Stdio;

use super::{CHECK, DIR, FEATURE_SETS, Files, REMOVED, Run, listing};
use crate::cell::read_capped;
use crate::repository::git_text;
use crate::{Command, Error, junit, output_text, reuse_report};

/// nextest's exit status when tests ran and some failed; the run still
/// wrote its report.
const TESTS_FAILED: i32 = 100;

/// The nextest profile whose `JUnit` report the check reads (its `junit.path`
/// in `.config/nextest.toml`).
const PROFILE: &str = "ci";

/// The directory nextest writes its reports under, relative to the
/// workspace root: the default of its `store.dir` setting, which
/// `.config/nextest.toml` leaves alone. `CARGO_TARGET_DIR` does not move it;
/// the self-test, which builds its fixture elsewhere, shows that.
const STORE: &str = "target/nextest";

/// The largest report read, in bytes: over a hundred times what a passing
/// run of this workspace writes, to leave room for failing tests' output.
const REPORT_LIMIT: usize = 64 << 20;

/// Which workspace nextest runs in.
#[derive(Debug)]
pub(super) enum Cargo<'a> {
    /// This repository, with its lock file held fixed.
    Repository(&'a Path),
    /// A self-test fixture, which has no lock file and no network, and the
    /// target directory to build it in.
    Fixture { root: &'a Path, target: &'a Path },
}

impl Cargo<'_> {
    fn root(&self) -> &Path {
        match self {
            Self::Repository(root) | Self::Fixture { root, .. } => root,
        }
    }

    /// `cargo nextest <subcommand>` on the whole workspace, with the check's
    /// profile and none of the settings nextest takes from the environment.
    pub(super) fn nextest(&self, subcommand: &str) -> Command {
        let mut command = Command::new("cargo");
        // nextest reads its configuration from the workspace it runs in.
        command
            .current_dir(self.root())
            .args(["nextest", subcommand, "--workspace"])
            .args(["--profile", PROFILE]);
        for (name, _) in env::vars_os() {
            if name.as_encoded_bytes().starts_with(b"NEXTEST") {
                command.env_remove(name);
            }
        }
        match self {
            Self::Repository(_) => command.arg("--locked"),
            Self::Fixture { target, .. } => {
                command.arg("--offline").env("CARGO_TARGET_DIR", target)
            }
        };
        command
    }
}

/// Lists every test of the workspace for the host target with the default
/// feature set; nothing is run.
///
/// # Errors
///
/// Returns an error if nextest fails or its list cannot be read.
pub(super) fn list(cargo: &Cargo<'_>) -> Result<Run, Error> {
    let text = output_text(
        cargo
            .nextest("list")
            .args(["--message-format", "json"])
            .stderr(Stdio::inherit()),
        "cargo nextest list",
    )?;
    let (target, listed) = listing::parse(&text)?;
    Ok(Run {
        target,
        features: FEATURE_SETS.first().copied().unwrap_or_default().to_owned(),
        listed,
        results: Vec::new(),
        failed: false,
    })
}

/// Lists the tests, runs them and reads how each ended.
///
/// # Errors
///
/// Returns an error if nextest cannot list or run the tests (a build
/// failure, no tests), or if its report is missing, unreadable or holds no
/// test.
pub(super) fn run(cargo: &Cargo<'_>) -> Result<Run, Error> {
    let mut run = list(cargo)?;
    let (report, failed) = execute(cargo)?;
    run.results = read_report(&report, REPORT_LIMIT)?;
    run.failed = failed;
    Ok(run)
}

/// Runs every test once, with no retries and without stopping at a failure,
/// and returns where its `JUnit` report is and whether nextest called the
/// run failed. A report left by an earlier run is removed first, so only
/// this run's report is read.
fn execute(cargo: &Cargo<'_>) -> Result<(PathBuf, bool), Error> {
    const COMMAND: &str = "cargo nextest run";
    let report = cargo.root().join(STORE).join(PROFILE).join("junit.xml");
    match fs::remove_file(&report) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => {
            return Err(Error::path_io("remove the earlier JUnit report", &report)(
                error,
            ));
        }
        _ => {}
    }
    let status = cargo
        .nextest("run")
        .args(["--retries", "0", "--no-tests", "fail", "--no-fail-fast"])
        .status()
        .map_err(Error::io(COMMAND))?;
    let failed = status.code() == Some(TESTS_FAILED);
    if !failed {
        Error::check_status(COMMAND, status)?;
    }
    Ok((report, failed))
}

/// The cases of the report at `path`, which holds at most `limit` bytes.
///
/// # Errors
///
/// Returns an error if the report is missing, unreadable, too long or holds
/// no test.
pub(super) fn read_report(path: &Path, limit: usize) -> Result<Vec<junit::Case>, Error> {
    let unread = |reason: String| Error::CouldNotRun {
        check: CHECK,
        reason: format!("{}: {reason}", path.display()),
    };
    let read = Error::path_io("read JUnit report", path);
    let bytes = File::open(path)
        .and_then(|file| read_capped(Some(file), limit, || ()))
        .map_err(read)?
        .ok_or_else(|| unread(format!("the report is longer than {limit} bytes")))?;
    let text = String::from_utf8(bytes).map_err(|error| unread(error.to_string()))?;
    let cases = junit::parse(&text).map_err(|error| unread(error.to_string()))?;
    if cases.is_empty() {
        return Err(unread("the report holds no test".to_owned()));
    }
    Ok(cases)
}

/// The stem of a path relative to the inventory's directory, if the path is
/// one of its files: a crate's list or the removal record, directly in the
/// directory. The working tree and the base revision are both read by this
/// rule.
fn stem(name: &str) -> Option<&str> {
    name.strip_suffix(".txt")
        .filter(|stem| !stem.is_empty() && !stem.contains('/'))
}

/// Files a crate's inventory, or the removal record, under its name. Any
/// other file is left out.
fn file(
    files: &mut Files,
    name: &str,
    text: impl FnOnce() -> Result<String, Error>,
) -> Result<(), Error> {
    if name == REMOVED {
        files.removed = Some(text()?);
    } else if let Some(stem) = stem(name) {
        files.inventories.push((stem.to_owned(), text()?));
    }
    Ok(())
}

/// Reads the inventory files in `dir`; a missing directory holds none.
///
/// # Errors
///
/// Returns an error if the directory or a file cannot be read.
pub(super) fn read_files(dir: &Path) -> Result<Files, Error> {
    let mut files = Files::default();
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(files),
        Err(error) => return Err(Error::path_io("list the inventory", dir)(error)),
    };
    for entry in entries {
        let path = entry
            .map_err(Error::path_io("list the inventory", dir))?
            .path();
        if let Some(name) = path.file_name().and_then(|name| name.to_str()) {
            file(&mut files, name, || {
                fs::read_to_string(&path).map_err(Error::path_io("read the inventory", &path))
            })?;
        }
    }
    files.inventories.sort();
    Ok(files)
}

/// Writes each changed crate file into `dir`.
///
/// # Errors
///
/// Returns an error if a file cannot be written.
pub(super) fn write_files(dir: &Path, changed: &[(String, String)]) -> Result<(), Error> {
    fs::create_dir_all(dir).map_err(Error::path_io("create the inventory", dir))?;
    for (name, text) in changed {
        let path = dir.join(format!("{name}.txt"));
        fs::write(&path, text).map_err(Error::path_io("write the inventory", &path))?;
    }
    Ok(())
}

/// Without `--base`: where this branch left `main`, the merge base of
/// `HEAD` and `origin/main`.
///
/// # Errors
///
/// Returns that the check could not run, and what to do, if git cannot find
/// it: in a shallow clone, or in one without that remote branch.
pub(super) fn default_base(root: &Path) -> Result<String, Error> {
    let base = git_text(root, &["merge-base", "HEAD", "origin/main"]).map_err(|error| {
        Error::CouldNotRun {
            check: CHECK,
            reason: format!(
                "no merge base of HEAD and origin/main: {error}; fetch main, or name the revision to compare with: --base <rev>"
            ),
        }
    })?;
    Ok(base.trim_end().to_owned())
}

/// The inventory files of revision `base`, through git, and how to show
/// the revision. `scratch` is space for the read.
///
/// # Errors
///
/// Returns that the check could not run if the revision does not exist or a
/// file cannot be read, or if the revision lists no test: with nothing to
/// compare against, a removed test would go unseen.
pub(super) fn base_files(
    root: &Path,
    scratch: &Path,
    base: &str,
) -> Result<(String, Files), Error> {
    let could_not_run = |reason: String| Error::CouldNotRun {
        check: CHECK,
        reason,
    };
    let id = reuse_report::resolve(root, base)?;
    let shown = format!("{base} ({id})");
    let prefix = format!("{DIR}/");
    let found = reuse_report::snapshot(
        root,
        scratch,
        &id,
        |path| path.strip_prefix(&prefix).and_then(stem).is_some(),
        |_| true,
    )
    .map_err(|error| could_not_run(format!("the inventory of {shown}: {error}")))?;
    let mut files = Files::default();
    for (path, text) in found.files {
        if let Some(name) = path.strip_prefix(&prefix) {
            file(&mut files, name, || Ok(text))?;
        }
    }
    if files.inventories.iter().all(|(_, text)| text.is_empty()) {
        return Err(could_not_run(format!(
            "{shown} lists no test in {DIR}, so a removal could not be seen; name a revision that does: --base <rev>"
        )));
    }
    Ok((shown, files))
}
