// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Runs local checks in order and reports missing optional tools.

use std::io::{self, Write};
use std::path::Path;
use std::process::{ExitStatus, Stdio};

use crate::{Command, Error};

#[cfg(test)]
mod tests;

/// Runs the local checks, printing a skip for each absent optional tool.
///
/// # Errors
///
/// Returns the first check failure, including failure to start a required tool.
pub(super) fn run(output: &mut impl Write) -> Result<(), Error> {
    crate::workflows::run(&crate::workflows::Mode::Inspect, output)?;
    crate::workflows::run(&crate::workflows::Mode::SelfTest, output)?;
    workflow_lint(in_path, output)?;
    crate::reuse_report::run(&crate::reuse_report::Mode::Worktree("HEAD".into()), output)?;
    crate::reuse_report::run(&crate::reuse_report::Mode::SelfTest, output)?;
    run_command(
        Command::new("cargo").args(["fmt", "--all", "--check"]),
        "cargo fmt --all --check",
    )?;
    crate::bans::lint_workspace()?;
    tests(output)?;
    run_command(
        Command::new("cargo").args(["test", "--doc", "--workspace"]),
        "cargo test --doc --workspace",
    )?;
    for self_test in [false, true] {
        crate::bans::run(self_test, output)?;
        crate::deps::run(self_test, output)?;
        crate::fuzz_deny::run(self_test, output)?;
        crate::fuzz::manifest::run(self_test, output)?;
        crate::grants::run(self_test, output)?;
        crate::length::run(self_test, output)?;
        crate::pure::run(self_test, output)?;
        crate::seams::run(self_test, output)?;
        crate::os::run(self_test, output)?;
    }
    // check-abi proves the host's own foreign declarations against its C
    // headers; on a host with none it has nothing to prove (and would fail
    // as a run that proves nothing), so the local aggregate says so. CI
    // runs it, unconditionally, on each Linux target that has rows.
    let (applies, host) = crate::abi::applies_here()?;
    if applies {
        crate::abi::run(false, None, crate::abi::Mode::Complete, output)?;
        crate::abi::run(true, None, crate::abi::Mode::Complete, output)?;
    } else {
        writeln!(
            output,
            "skipped check-abi: no row with a foreign item is implemented on {host}"
        )
        .map_err(Error::io("report skipped check"))?;
    }
    crate::inventory::run(&crate::inventory::Mode::SelfTest, output)?;
    // The replay itself needs the fuzz crate's nightly and cargo-fuzz; CI's
    // fuzz job runs it. Its judgement is proven here.
    crate::fuzz::run(true, output)?;
    crate::wipe::run(false, output)?;
    crate::wipe::run(true, output)?;

    check_reuse_result(
        Command::new("reuse").arg("lint").status(),
        || in_path("reuse"),
        output,
    )?;
    if cargo_has_deny()? {
        run_command(
            Command::new("cargo").args(["deny", "check"]),
            "cargo deny check",
        )
    } else {
        report_skipped("cargo-deny", output)
    }
}

/// Runs every test once: through the inventory check, which also compares
/// them by name, on a host the inventory keeps entries for.
fn tests(output: &mut impl Write) -> Result<(), Error> {
    use crate::inventory::{self, Mode, Place};

    let (applies, host) = inventory::applies_here()?;
    if applies {
        let check = Mode::Check {
            base: None,
            place: Place::default(),
            reports: Vec::new(),
        };
        return inventory::run(&check, output);
    }
    run_command(
        Command::new("cargo").args([
            "nextest",
            "run",
            "--workspace",
            "--retries",
            "0",
            "--no-tests",
            "fail",
        ]),
        "cargo nextest run --workspace --retries 0 --no-tests fail",
    )?;
    writeln!(output, "skipped inventory: it keeps no entry for {host}")
        .map_err(Error::io("report skipped check"))
}

fn workflow_lint(in_path: impl Fn(&str) -> bool, output: &mut impl Write) -> Result<(), Error> {
    let mut ready = true;
    for tool in ["actionlint", "shellcheck"] {
        if !in_path(tool) {
            report_skipped(tool, output)?;
            ready = false;
        }
    }
    if ready {
        for self_test in [false, true] {
            crate::workflows::lint::run(
                Path::new("actionlint"),
                Path::new("shellcheck"),
                self_test,
                output,
            )?;
        }
    }
    Ok(())
}

fn run_command(command: &mut Command, name: &'static str) -> Result<(), Error> {
    let status = command.status().map_err(Error::io(name))?;
    Error::check_status(name, status)
}

fn check_reuse_result(
    result: io::Result<ExitStatus>,
    reuse_in_path: impl FnOnce() -> bool,
    output: &mut impl Write,
) -> Result<(), Error> {
    match result {
        Ok(status) => Error::check_status("reuse lint", status),
        Err(error) if error.kind() == io::ErrorKind::NotFound && !reuse_in_path() => {
            report_skipped("reuse", output)
        }
        Err(error) => Err(Error::io("run reuse lint")(error)),
    }
}

/// Whether an executable called `name` is in a `PATH` directory. A
/// program that fails to start with `NotFound` may still be installed: the
/// OS also reports `NotFound` for a script whose interpreter is missing.
pub(crate) fn in_path(name: &str) -> bool {
    let executable = if cfg!(windows) {
        format!("{name}.exe")
    } else {
        name.to_owned()
    };
    std::env::var_os("PATH").is_some_and(|path| {
        std::env::split_paths(&path).any(|dir| dir.join(&executable).symlink_metadata().is_ok())
    })
}

fn cargo_has_deny() -> Result<bool, Error> {
    let output = Command::new("cargo")
        .arg("--list")
        .stderr(Stdio::inherit())
        .output()
        .map_err(Error::io("run cargo --list"))?;
    Error::check_status("cargo --list", output.status)?;
    lists_deny(&output.stdout)
}

fn lists_deny(output: &[u8]) -> Result<bool, Error> {
    let listing = String::from_utf8_lossy(output);
    let mut lines = listing.lines();
    if lines.next() != Some("Installed Commands:") {
        return Err(Error::UnexpectedOutput("cargo --list"));
    }
    let commands = lines.filter_map(|line| line.split_whitespace().next());
    // Cargo puts the built-in commands in the same list as external commands.
    let (has_check, has_deny) = commands.fold((false, false), |(check, deny), name| {
        (check || name == "check", deny || name == "deny")
    });
    if !has_check {
        return Err(Error::UnexpectedOutput("cargo --list"));
    }
    Ok(has_deny)
}

fn report_skipped(tool: &str, output: &mut impl Write) -> Result<(), Error> {
    writeln!(output, "skipped {tool} (not installed)").map_err(Error::io("report skipped tool"))
}
