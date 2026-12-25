// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! `cargo xtask coverage`: line, region and function coverage of the
//! workspace's libraries, in four tables (testing specification 5.4,
//! point 3).
//!
//! cargo-llvm-cov measures, and this module reads nothing of it but its JSON
//! export, so replacing the tool replaces [`tool`] and the export's
//! reader in [`report`]. No figure fails the command. It fails when the
//! export cannot be trusted, or when [`scope`] finds a library in no table
//! or an exclusion list that does not match the source.
//!
//! `--self-test` checks the repository's own crates and list first. It
//! runs in `cargo xtask check` and as a unit test, so they are checked
//! where the tool never runs.

mod report;
mod scope;
mod self_test;

use std::ffi::OsStr;
use std::fs;
use std::io::Write;
use std::path::Path;
use std::process::Stdio;

use crate::cell::read_capped;
use crate::{Command, Error, fixture, metadata};
use scope::Scope;

#[cfg(test)]
mod tests;

const CHECK: &str = "coverage";

/// Only the nightly coverage job sets this, to `1`: the tool runs nowhere
/// else.
const JOB_VARIABLE: &str = "IRONAFS_COVERAGE_JOB";

const TOOL: &str = "cargo llvm-cov nextest";

/// The largest export read, in bytes. A summary takes under 1 KiB for each
/// source file.
const EXPORT_LIMIT: usize = 4 * 1024 * 1024;

/// Measures the workspace and prints the report, or with `self_test`
/// checks the repository's crates and exclusion list and proves on planted
/// exports that each refusal fires.
///
/// # Errors
///
/// Returns every violation found, or why the report could not be made.
pub(super) fn run(self_test: bool, output: &mut impl Write) -> Result<(), Error> {
    let workspace = metadata::load(None, &[])?;
    let scope = Scope::of_repository(&workspace)?;
    if self_test {
        return self_test::run(&workspace.target_dir, output);
    }
    check_job(std::env::var_os(JOB_VARIABLE).as_deref())?;
    let root = workspace
        .root
        .to_str()
        .ok_or(Error::UnexpectedOutput("cargo metadata"))?;
    let export = fixture::with_fresh_dir(&workspace.target_dir, CHECK, |dir| {
        fs::create_dir_all(dir).map_err(Error::path_io("create export directory", dir))?;
        let path = dir.join("export.json");
        let status = tool(&workspace.root, &scope, &path)
            .status()
            .map_err(Error::io(TOOL))?;
        Error::check_status(TOOL, status)?;
        read_export(&path)
    })?;
    let text = report::report(&scope, root, &crate::abi::host_target()?, &export)?;
    output
        .write_all(text.as_bytes())
        .map_err(Error::io("write coverage report"))
}

/// Refuses to start the tool outside the nightly coverage job, given the
/// value of [`JOB_VARIABLE`].
fn check_job(value: Option<&OsStr>) -> Result<(), Error> {
    if value == Some(OsStr::new("1")) {
        return Ok(());
    }
    Err(Error::rule(
        CHECK,
        format!("the tool runs only in the nightly coverage job, which sets {JOB_VARIABLE}=1"),
    ))
}

/// The tool over the workspace's tests, writing a summary-only export to
/// `export`. Branch and doc-test coverage need a nightly compiler, so
/// neither is asked for, and `cfg(coverage)` stays unset. Standard input is
/// closed, so that a prompt cannot wait for an answer.
fn tool(root: &Path, scope: &Scope, export: &Path) -> Command {
    let mut command = Command::new("cargo");
    command
        .current_dir(root)
        .stdin(Stdio::null())
        .args(["llvm-cov", "nextest", "--workspace", "--locked"])
        .args(["--no-cfg-coverage", "--json", "--summary-only"])
        .arg("--output-path")
        .arg(export);
    if let Some(pattern) = scope.ignore_pattern() {
        command.args(["--ignore-filename-regex", &pattern]);
    }
    command.args(["--profile", "ci", "--retries", "0", "--no-tests", "fail"]);
    command
}

fn read_export(path: &Path) -> Result<String, Error> {
    let file = fs::File::open(path).map_err(Error::path_io("open coverage export", path))?;
    let bytes = read_capped(Some(file), EXPORT_LIMIT, || ())
        .map_err(Error::path_io("read coverage export", path))?
        .ok_or_else(|| {
            Error::rule(
                CHECK,
                format!("the export is larger than {EXPORT_LIMIT} bytes"),
            )
        })?;
    String::from_utf8(bytes).map_err(|_| Error::rule(CHECK, "the export is not UTF-8"))
}
