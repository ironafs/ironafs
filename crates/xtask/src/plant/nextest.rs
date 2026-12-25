// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Runs the tests that plants name, and judges from nextest's report
//! whether each passed or failed.
//!
//! The report is nextest's libtest-style JSON, which nextest still calls
//! experimental and enables by an environment variable. A report that is not
//! UTF-8, a line of it that is not JSON, or no event for the named test
//! gives no result.
//!
//! A test failed if the report says so, nextest did not stop it, and the
//! harness's own line for it says `FAILED`. nextest prints that line beside
//! the report, below its own line for the test and its package. It is
//! missing when the test's process exited or crashed. How the test failed is
//! not judged: a panic, a returned error and an unmet `should_panic` count
//! alike, wherever they arose. A test that prints the harness's line itself
//! before it exits is taken for a failed one.

use std::collections::BTreeSet;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use super::record::Plant;
use crate::fixture::write_file;
use crate::json;
use crate::pure::first_error;
use crate::{Command, Error, bans, os};

#[cfg(test)]
mod tests;

/// nextest's exit code when no test ran.
const NO_TESTS_RUN: i32 = 4;

/// nextest's exit code when a test failed.
const TESTS_FAILED: i32 = 100;

/// nextest's exit code when the tests did not build.
const BUILD_FAILED: i32 = 101;

/// How one named test ended.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Outcome {
    Passed,
    Failed,
    /// Neither is shown, for this reason.
    Unproven(String),
}

/// One finished nextest run.
#[derive(Debug)]
pub(super) struct Ended {
    pub(super) code: Option<i32>,
    pub(super) stdout: Vec<u8>,
    pub(super) stderr: String,
}

/// Writes the nextest settings of every run into `dir` and returns the
/// file's path. They stop a test at `limit`: a plant can make a test endless,
/// and nextest by itself only warns about one. The file takes the place of
/// the probed workspace's own, which could lift that limit or have the
/// harness leave a test out.
///
/// # Errors
///
/// Returns an error if the file cannot be written.
pub(super) fn write_config(dir: &Path, limit: Duration) -> Result<PathBuf, Error> {
    let path = dir.join("nextest.toml");
    let text = format!(
        "[profile.default]\n\
         slow-timeout = {{ period = \"{}s\", terminate-after = 1 }}\n",
        limit.as_secs()
    );
    write_file(&path, &text)?;
    Ok(path)
}

/// Runs the tests of `plants` in the workspace at `tree`, building the tests
/// of all of `packages` into `build`, with the `config` file that
/// [`write_config`] wrote. A probe gives every run the same
/// `packages`: cargo unifies features over them, so a run that built fewer
/// could differ from another by more than a plant.
///
/// # Errors
///
/// Returns an error if nextest cannot be started.
pub(super) fn run(
    tree: &Path,
    build: &Path,
    config: &Path,
    packages: &BTreeSet<&str>,
    plants: &[&Plant],
) -> Result<Ended, Error> {
    let inherited = std::env::vars_os().map(|(name, _)| name);
    let output = command(tree, build, config, packages, plants, inherited)?
        .output()
        .map_err(Error::io("cargo nextest run"))?;
    Ok(Ended {
        code: output.status.code(),
        stdout: output.stdout,
        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
    })
}

/// The nextest command of [`run`]. It overrides the caller's settings that
/// are known to change what is built, run or printed; `inherited` names
/// the variables of the caller's environment.
fn command(
    tree: &Path,
    build: &Path,
    config: &Path,
    packages: &BTreeSet<&str>,
    plants: &[&Plant],
    inherited: impl Iterator<Item = OsString>,
) -> Result<Command, Error> {
    let filter: Vec<String> = plants
        .iter()
        .map(|plant| format!("(package(={}) & test(={}))", plant.package, plant.test))
        .collect();
    let mut command = Command::new("cargo");
    command
        .current_dir(tree)
        .args(["nextest", "run", "--locked"])
        .arg("--config-file")
        .arg(config)
        .args(["--no-fail-fast", "--retries", "0", "--no-tests", "fail"])
        // No test group of the workspace keeps two tests apart here.
        .args(["--test-threads", "1"])
        .args(["--failure-output", "immediate"])
        .args(["--message-format", "libtest-json"])
        .args(["--message-format-version", "0.1"])
        .arg("-E")
        .arg(filter.join(" + "));
    for package in packages {
        command.args(["--package", package]);
    }
    for name in inherited {
        // Windows reads a variable by its name in any case.
        let upper = name.to_string_lossy().to_ascii_uppercase();
        if upper.starts_with("NEXTEST_") {
            command.env_remove(name);
        }
    }
    os::pin::without_wrappers(&mut command);
    bans::plain_terminal(&mut command);
    bans::isolated_build(&mut command, build)?;
    command
        .env("NEXTEST_EXPERIMENTAL_LIBTEST_JSON", "1")
        // Set but empty, it also stands over the flags of a target or a
        // configuration file.
        .env("CARGO_ENCODED_RUSTFLAGS", "")
        // A plant may leave a name unused.
        .env("CARGO_BUILD_WARNINGS", "warn")
        .env_remove("CARGO_BUILD_TARGET")
        // With one thread, the harness prints the name before the test
        // runs, and what the test prints can split the line that
        // `failure` looks for.
        .env("RUST_TEST_THREADS", "2")
        .stdin(Stdio::null());
    Ok(command)
}

impl Ended {
    /// How the test of `plant` ended in this run.
    pub(super) fn outcome(&self, plant: &Plant) -> Outcome {
        self.judge(plant).unwrap_or_else(Outcome::Unproven)
    }

    /// The outcome, or why the run shows none.
    fn judge(&self, plant: &Plant) -> Result<Outcome, String> {
        match self.code {
            Some(0 | TESTS_FAILED) => {}
            Some(NO_TESTS_RUN) => return Err("no test ran".to_owned()),
            Some(BUILD_FAILED) => {
                return Err(format!(
                    "the build failed: {}",
                    first_error(self.stderr.as_bytes())
                ));
            }
            code => return Err(format!("nextest ended with {code:?}")),
        }
        let mut ended = Vec::new();
        let report = std::str::from_utf8(&self.stdout)
            .map_err(|error| format!("the test report is not UTF-8: {error}"))?;
        for line in report.lines() {
            let event =
                json::parse(line).map_err(|error| format!("unreadable test report: {error}"))?;
            let text = |key| event.get(key).and_then(json::Value::as_str);
            // A test's name is `package::binary$test`.
            let named = text("name")
                .and_then(|name| name.split_once('$'))
                .is_some_and(|(binary, test)| names(plant, binary, test));
            if named && text("type") == Some("test") {
                match text("event") {
                    Some("ok") => ended.push(Outcome::Passed),
                    Some("failed") => {
                        ended.push(self.failure(plant, text("reason")));
                    }
                    _ => {}
                }
            }
        }
        match (ended.pop(), ended.len()) {
            (Some(Outcome::Failed), 0) if self.code != Some(TESTS_FAILED) => {
                Err("the test failed but the run did not".to_owned())
            }
            (Some(outcome), 0) => Ok(outcome),
            (None, _) => Err("no test of this name ran".to_owned()),
            (Some(_), others) => Err(format!(
                "{} test binaries of {} have a test of this name; a plant needs one",
                others + 1,
                plant.package
            )),
        }
    }

    /// What a `failed` event for the test of `plant` shows. nextest gives a
    /// `reason` only when it ended the test itself, as it does at the time
    /// limit.
    fn failure(&self, plant: &Plant, reason: Option<&str>) -> Outcome {
        if let Some(reason) = reason {
            return Outcome::Unproven(format!("the test was stopped: {reason}"));
        }
        // Text the test printed can stand before it on the line.
        let reported = ["", " - should panic"]
            .map(|expected| format!("test {}{expected} ... FAILED", plant.test));
        let mut own = false;
        let harness = self.stderr.lines().any(|line| {
            if let Some((status, binary, test)) = ended_test(line) {
                own = status.starts_with("FAIL") && names(plant, binary, test);
            }
            own && reported.iter().any(|end| line.ends_with(end))
        });
        if harness {
            Outcome::Failed
        } else {
            Outcome::Unproven("the harness did not report its failure on one line".to_owned())
        }
    }
}

/// Whether `test` in `binary` is the test of `plant`. nextest names a binary
/// by its package, which `::` and a name of its own may follow.
fn names(plant: &Plant, binary: &str, test: &str) -> bool {
    test == plant.test && binary.split("::").next() == Some(plant.package.as_str())
}

/// The status, the binary and the test in nextest's own line on a test, such
/// as `FAIL [   0.005s] (1/2) a::it tests::red`. The count is a setting of the
/// user's and may be missing. A line that a test printed is told from it only
/// by this form.
fn ended_test(line: &str) -> Option<(&str, &str, &str)> {
    let (status, rest) = line.trim_start().split_once(" [")?;
    let word = |byte: u8| byte.is_ascii_uppercase() || byte.is_ascii_digit();
    if !status
        .bytes()
        .all(|byte| word(byte) || b"-+ ".contains(&byte))
    {
        return None;
    }
    let (time, named) = rest.split_once("] ")?;
    let seconds = time.strip_suffix('s')?.trim_start_matches(['>', ' ']);
    seconds.parse::<f64>().ok()?;
    let counted = named
        .strip_prefix('(')
        .and_then(|rest| rest.split_once(") "));
    let (binary, test) = counted.map_or(named, |(_, named)| named).split_once(' ')?;
    (!test.contains(' ')).then_some((status, binary, test))
}
