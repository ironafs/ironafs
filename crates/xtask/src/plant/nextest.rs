// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Runs the tests that plants name, and judges from nextest's own report
//! how each ended.
//!
//! The report is nextest's libtest-style JSON, which nextest still calls
//! experimental and enables by an environment variable. Output this module
//! cannot read proves nothing, so a change of that format can only turn a
//! verdict into "no result".

use std::collections::BTreeSet;
use std::path::Path;
use std::process::Stdio;

use super::record::Plant;
use crate::json;
use crate::pure::{CLEARED_ENVIRONMENT, first_error};
use crate::{Command, Error};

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
    /// It failed by a panic, at this place in the source.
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

/// Runs the tests of `plants` in the workspace at `tree`, building into
/// `build`. Variables that would change the compiler or its flags, or make
/// a plant's warnings errors, are removed.
///
/// # Errors
///
/// Returns an error if nextest cannot be started.
pub(super) fn run(tree: &Path, build: &Path, plants: &[&Plant]) -> Result<Ended, Error> {
    let filter: Vec<String> = plants
        .iter()
        .map(|plant| format!("(package(={}) & test(={}))", plant.package, plant.test))
        .collect();
    let packages: BTreeSet<&str> = plants.iter().map(|plant| plant.package.as_str()).collect();
    let mut command = Command::new("cargo");
    command
        .current_dir(tree)
        .args(["nextest", "run", "--locked", "--color", "never"])
        .args(["--profile", "default", "--no-fail-fast"])
        .args(["--retries", "0", "--no-tests", "fail"])
        .args(["--message-format", "libtest-json"])
        .arg("--target-dir")
        .arg(build)
        .arg("-E")
        .arg(filter.join(" + "))
        .env("NEXTEST_EXPERIMENTAL_LIBTEST_JSON", "1")
        .env_remove("CARGO_BUILD_WARNINGS")
        .stdin(Stdio::null());
    for package in packages {
        command.args(["--package", package]);
    }
    for name in CLEARED_ENVIRONMENT {
        command.env_remove(name);
    }
    let output = command.output().map_err(Error::io("cargo nextest run"))?;
    Ok(Ended {
        code: output.status.code(),
        stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
    })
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
        // Every run follows a change to a file the package is built from.
        // Without a rebuild its tests ran on some earlier text.
        let compiling = format!("Compiling {} v", plant.package);
        if !self
            .stderr
            .lines()
            .any(|line| line.trim_start().starts_with(&compiling))
        {
            return Err(format!("{} was not rebuilt", plant.package));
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
                    Some("failed") => ended.push(failure(text("reason"), text("stdout"))),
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
            (Some(_), others) => Err(format!("{} tests of this name ran", others + 1)),
        }
    }
}

/// How a failed test failed. nextest gives a reason only when it ended the
/// test itself, as it does at the time limit. The last panic is the one
/// that ended the test; a panic message may quote another.
fn failure(reason: Option<&str>, output: Option<&str>) -> Outcome {
    if let Some(reason) = reason {
        return Outcome::Unproven(format!("the test was stopped: {reason}"));
    }
    output
        .unwrap_or_default()
        .lines()
        .rev()
        .filter(|line| line.starts_with("thread '"))
        .find_map(|line| line.split_once(" panicked at "))
        .map_or_else(
            || Outcome::Unproven("the test failed without a panic".to_owned()),
            |(_, at)| Outcome::Panicked(at.trim_end_matches(':').to_owned()),
        )
}
