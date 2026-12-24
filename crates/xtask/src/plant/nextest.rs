// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Runs the tests that plants name, and judges from nextest's own report
//! how each ended.
//!
//! The report is nextest's libtest-style JSON, which nextest still calls
//! experimental and enables by an environment variable. Output this module
//! cannot read proves nothing, so a change of that format can only turn a
//! verdict into "no result". Whether the test harness itself reported a
//! test as failed is only in the text nextest prints beside that report.

use std::collections::BTreeSet;
use std::ffi::OsString;
use std::path::Path;
use std::process::Stdio;

use super::record::Plant;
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
    /// The harness reported it failed by its own panic, at this place.
    Panicked(String),
    /// Neither is shown, for this reason.
    Unproven(String),
}

/// One finished nextest run.
#[derive(Debug)]
pub(super) struct Ended {
    pub(super) code: Option<i32>,
    pub(super) stdout: String,
    pub(super) stderr: String,
}

/// Runs the tests of `plants` in the workspace at `tree`, building the tests
/// of all of `packages` into `build`. A probe gives every run the same
/// `packages`: cargo unifies features over them, so a run that built fewer
/// could differ from another by more than a plant.
///
/// # Errors
///
/// Returns an error if nextest cannot be started.
pub(super) fn run(
    tree: &Path,
    build: &Path,
    packages: &BTreeSet<&str>,
    plants: &[&Plant],
) -> Result<Ended, Error> {
    let inherited = std::env::vars_os().map(|(name, _)| name);
    let output = command(tree, build, packages, plants, inherited)?
        .output()
        .map_err(Error::io("cargo nextest run"))?;
    Ok(Ended {
        code: output.status.code(),
        stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
    })
}

/// The nextest command of [`run`], whatever the caller's settings:
/// `inherited` names the variables of its environment.
fn command(
    tree: &Path,
    build: &Path,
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
        .args(["--profile", "default", "--no-fail-fast"])
        .args(["--retries", "0", "--no-tests", "fail"])
        .args(["--failure-output", "immediate"])
        .args(["--message-format", "libtest-json"])
        .args(["--message-format-version", "0.1"])
        .arg("--ignore-default-filter")
        .arg("-E")
        .arg(filter.join(" + "));
    for package in packages {
        command.args(["--package", package]);
    }
    for name in inherited {
        if name.to_string_lossy().starts_with("NEXTEST_") {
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
        // With one thread, the harness splits the line that `failure`
        // looks for.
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
        for line in self.stdout.lines() {
            let event =
                json::parse(line).map_err(|error| format!("unreadable test report: {error}"))?;
            let text = |key| event.get(key).and_then(json::Value::as_str);
            // A test's name is `package::binary$test`.
            let named = text("name")
                .and_then(|name| name.split_once('$'))
                .is_some_and(|(binary, test)| {
                    test == plant.test && binary.split("::").next() == Some(plant.package.as_str())
                });
            if named && text("type") == Some("test") {
                match text("event") {
                    Some("ok") => ended.push(Outcome::Passed),
                    Some("failed") => {
                        ended.push(self.failure(plant, text("reason"), text("stdout")));
                    }
                    _ => {}
                }
            }
        }
        match (ended.pop(), ended.len()) {
            (Some(Outcome::Panicked(_)), 0) if self.code != Some(TESTS_FAILED) => {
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

    /// How the test of `plant`, which failed, did so. nextest gives a
    /// `reason` only when it ended the test itself, as it does at the time
    /// limit. Its report calls every other failure the same, and `output`
    /// can hold the message of a panic that was caught or was another
    /// thread's. So a panic counts only if the harness reported the test as
    /// failed, which a test that ended its process never reaches; and only
    /// if the test's own thread panicked and no error it returned follows.
    fn failure(&self, plant: &Plant, reason: Option<&str>, output: Option<&str>) -> Outcome {
        if let Some(reason) = reason {
            return Outcome::Unproven(format!("the test was stopped: {reason}"));
        }
        // Text the test printed can stand before it on the line.
        let reported = format!("test {} ... FAILED", plant.test);
        if !self.stderr.lines().any(|line| line.ends_with(&reported)) {
            return Outcome::Unproven("the test ended its own process".to_owned());
        }
        let thread = format!("thread '{}' ", plant.test);
        let mut panicked = None;
        for line in output.unwrap_or_default().lines() {
            if let Some(rest) = line.strip_prefix(&thread) {
                panicked = rest.split_once("panicked at ").map(|(_, at)| at);
            } else if line.starts_with("Error: ") {
                panicked = None;
            }
        }
        panicked.map_or_else(
            || Outcome::Unproven("the test failed without a panic".to_owned()),
            |at| Outcome::Panicked(at.trim_end_matches(':').replace('\\', "/")),
        )
    }
}
