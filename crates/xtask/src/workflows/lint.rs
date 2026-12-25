// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Run actionlint with `ShellCheck` over the complete workflow inventory.

mod self_test;
#[cfg(test)]
mod tests;

use std::io::Write;
use std::path::{Path, PathBuf};

use super::{DIRECTORY, inspect, matrix};
use crate::{Command, Error, fixture, output_text};

const CHECK: &str = "lint-workflows";

/// Run the required lint or its planted cases with the given executables.
///
/// # Errors
///
/// Fails on findings, or with [`Error::Unverified`] on missing inputs, tool
/// failures or incomplete evidence alone.
pub(crate) fn run(
    actionlint: &Path,
    shellcheck: &Path,
    self_test: bool,
    output: &mut impl Write,
) -> Result<(), Error> {
    run_in_scratch(actionlint, shellcheck, self_test, output).map_err(Error::could_not_run(CHECK))
}

/// As [`run`], with each error as it arose.
fn run_in_scratch(
    actionlint: &Path,
    shellcheck: &Path,
    self_test: bool,
    output: &mut impl Write,
) -> Result<(), Error> {
    let actionlint = tool_path(actionlint)?;
    let shellcheck = tool_path(shellcheck)?;
    let executable = std::env::current_exe().map_err(Error::io("locate xtask"))?;
    let scratch = fixture::fresh_dir(fixture::build_dir_of(&executable)?, CHECK)?;
    // actionlint calls extra labels self-hosted even when they are hosted
    // images missing from its built-in list. Use only the measured labels.
    let config = scratch.join("actionlint.yaml");
    fixture::write_file(
        &config,
        &format!(
            "self-hosted-runner:\n  labels: [{}]\n",
            matrix::LABELS.join(", ")
        ),
    )?;
    let result = if self_test {
        self_test::run(&scratch, &actionlint, &shellcheck, &config, output)
    } else {
        invoke(Path::new("."), &actionlint, &shellcheck, &config, output)
    };
    fixture::remove_dir(&scratch)?;
    result
}

// Keep bare commands on PATH and resolve relative paths before entering
// the self-test directory.
fn tool_path(path: &Path) -> Result<PathBuf, Error> {
    if path.components().count() == 1 {
        Ok(path.to_owned())
    } else {
        std::path::absolute(path).map_err(Error::path_io("resolve workflow lint tool", path))
    }
}

fn invoke(
    root: &Path,
    actionlint: &Path,
    shellcheck: &Path,
    config: &Path,
    output: &mut impl Write,
) -> Result<(), Error> {
    let inventory = inspect(root)?;
    if inventory.files.is_empty() {
        return Err(Error::unverified(CHECK, &["empty workflow inventory"]));
    }

    // actionlint silently disables ShellCheck if it cannot find it.
    let shell = output_text(
        Command::new(shellcheck).arg("--version"),
        "run shellcheck --version",
    )?;
    let action = output_text(
        Command::new(actionlint).arg("-version"),
        "run actionlint -version",
    )?;
    let report = |error| Error::io("report workflow lint")(error);
    writeln!(
        output,
        "actionlint {}\n{}",
        action.trim_end(),
        shell.trim_end()
    )
    .map_err(report)?;

    let directory = Path::new(DIRECTORY);
    let mut files = Vec::new();
    for file in &inventory.files {
        let path = directory.join(&file.name);
        let path = path
            .to_str()
            .ok_or(Error::UnexpectedOutput("workflow path"))?;
        files.push(path.to_owned());
    }
    let mut findings = Vec::new();
    let mut failures = Vec::new();
    let mut failure = None;
    for file in &files {
        match lint_file(root, actionlint, shellcheck, config, file, output) {
            Ok(()) => {}
            Err(Error::Rules { violations, .. }) => findings.extend(violations),
            Err(error) => {
                writeln!(output, "{CHECK}: {file}: {error}").map_err(report)?;
                failures.push(format!("{file}: {error}"));
                failure.get_or_insert(error);
            }
        }
    }
    // A finding stands even if another file was not proved clean, which
    // follows it; a failure alone returns the tool's own error.
    if findings.is_empty()
        && let Some(error) = failure
    {
        return Err(error);
    }
    Error::verdict(CHECK, &findings, &failures)?;
    for file in files {
        writeln!(output, "{CHECK}: {file}: zero findings").map_err(report)?;
    }
    Ok(())
}

/// Lints one file in a process of its own. Given several files, actionlint
/// logs them side by side and can mix their lines, which spoils the summary
/// line that [`completed`] needs.
///
/// # Errors
///
/// Returns the file's findings as [`Error::Rules`], and any other error if
/// the tool failed or did not prove that it checked the file.
fn lint_file(
    root: &Path,
    actionlint: &Path,
    shellcheck: &Path,
    config: &Path,
    file: &str,
    output: &mut impl Write,
) -> Result<(), Error> {
    let result = Command::new(actionlint)
        .current_dir(root)
        .args(["-verbose", "-no-color", "-oneline", "-config-file"])
        .arg(config)
        .arg("-shellcheck")
        .arg(shellcheck)
        .arg(file)
        .env_remove("SHELLCHECK_OPTS")
        .output()
        .map_err(Error::io("run actionlint"))?;
    let log =
        std::str::from_utf8(&result.stderr).map_err(|_| Error::UnexpectedOutput("actionlint"))?;
    if result.status.code() == Some(1) && !result.stdout.is_empty() {
        let findings = std::str::from_utf8(&result.stdout)
            .map_err(|_| Error::UnexpectedOutput("actionlint"))?;
        return Err(Error::Rules {
            check: CHECK,
            violations: findings.lines().map(str::to_owned).collect(),
        });
    }
    if let Err(error) = Error::check_status("actionlint", result.status) {
        writeln!(output, "{log}").map_err(Error::io("report workflow lint"))?;
        return Err(error);
    }
    if !result.stdout.is_empty() {
        return Err(Error::UnexpectedOutput("actionlint"));
    }
    completed(log, file)
}

/// A zero exit alone also covers a disabled rule or a skipped file.
fn completed(log: &str, file: &str) -> Result<(), Error> {
    let mut totals = log.lines().filter_map(|line| {
        let (result, path) = line
            .strip_prefix("verbose: Found total ")?
            .split_once(" ms for ")?;
        (Path::new(path) == Path::new(file)).then_some(result)
    });
    let clean = totals
        .next()
        .and_then(|result| result.strip_prefix("0 errors in "))
        .is_some_and(|time| time.parse::<u64>().is_ok());
    if !clean || totals.next().is_some() || log.contains("Rule \"shellcheck\" was disabled") {
        return Err(Error::UnexpectedOutput("actionlint"));
    }
    Ok(())
}
