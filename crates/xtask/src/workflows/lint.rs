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
/// Fails on missing inputs, tool failures, findings or incomplete evidence.
pub(crate) fn run(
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
        return Err(Error::rule(CHECK, "empty workflow inventory"));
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
    let files: Vec<_> = inventory
        .files
        .iter()
        .map(|file| directory.join(&file.name))
        .collect();
    let result = Command::new(actionlint)
        .current_dir(root)
        .args(["-verbose", "-no-color", "-oneline", "-config-file"])
        .arg(config)
        .arg("-shellcheck")
        .arg(shellcheck)
        .args(&files)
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
        writeln!(output, "{log}").map_err(report)?;
        return Err(error);
    }
    if !result.stdout.is_empty() {
        return Err(Error::UnexpectedOutput("actionlint"));
    }
    for path in files {
        let file = path
            .to_str()
            .ok_or(Error::UnexpectedOutput("workflow path"))?;
        completed(log, file)?;
        writeln!(output, "{CHECK}: {file}: zero findings").map_err(report)?;
    }
    Ok(())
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
