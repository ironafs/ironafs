// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The `cargo xtask` entry point and its diagnostic and exit-status handling.

mod abi;
mod args;
mod bans;
mod cell;
mod check;
mod deps;
mod files;
mod fixture;
mod fuzz;
mod fuzz_deny;
mod grants;
mod hooks;
mod json;
mod length;
mod metadata;
mod os;
mod plant;
mod prepush;
mod pure;
mod repository;
mod retries;
mod reuse_report;
mod rust_source;
mod seams;
mod trailers;
mod wipe;
mod workflows;

use std::ffi::OsString;
use std::fmt;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::ExitStatus;

#[cfg(test)]
mod tests;

/// The subprocess builder for repository automation: xtask runs cargo,
/// git, rustup, and the checks' and the cell's tools. Coding standards rule
/// 7 bans `std::process::Command` everywhere, since a subprocess can read
/// the host's clock or randomness; xtask is never shipped, so it is exempt
/// by this one alias, and every other ban still applies to it.
#[expect(
    clippy::disallowed_types,
    reason = "rule 7: xtask is repository automation, never shipped; it runs tools as \
              subprocesses"
)]
pub(crate) type Command = std::process::Command;

#[derive(Debug)]
enum Error {
    Usage(args::UsageError),
    Io {
        operation: &'static str,
        source: io::Error,
    },
    Failed {
        command: &'static str,
        status: ExitStatus,
    },
    UnexpectedOutput(&'static str),
    ForeignHook(PathBuf),
    PathIo {
        operation: &'static str,
        path: PathBuf,
        source: io::Error,
    },
    Trailer(trailers::Violation),
    /// A test cell command failed.
    Cell(cell::Failure),
    /// A rule check found violations, each written out.
    Rules {
        check: &'static str,
        violations: Vec<String>,
    },
    /// A check could not run and so verified nothing, for these reasons.
    Unverified {
        check: &'static str,
        reasons: Vec<String>,
    },
    /// A self-test case did not end as planted.
    SelfTest {
        check: &'static str,
        case: &'static str,
        found: Vec<String>,
    },
}

/// Capture UTF-8 stdout only on success. The caller chooses where stderr goes.
fn output_text(command: &mut Command, name: &'static str) -> Result<String, Error> {
    let output = command.output().map_err(Error::io(name))?;
    Error::check_status(name, output.status)?;
    String::from_utf8(output.stdout).map_err(|_| Error::UnexpectedOutput(name))
}

/// Keep one entry per finding, including duplicates and embedded newlines.
fn finding_lines<T: fmt::Display>(findings: &[T]) -> Vec<String> {
    findings.iter().map(ToString::to_string).collect()
}

/// The violations that `check` found, or none if it passed.
///
/// # Errors
///
/// Returns every other error of `result`.
fn refusals(check: &str, result: Result<(), Error>) -> Result<Vec<String>, Error> {
    match result {
        Ok(()) => Ok(Vec::new()),
        Err(Error::Rules {
            check: found,
            violations,
        }) if found == check => Ok(violations),
        Err(error) => Err(error),
    }
}

impl Error {
    fn rule(check: &'static str, detail: impl Into<String>) -> Self {
        Self::Rules {
            check,
            violations: vec![detail.into()],
        }
    }

    fn rules<T: fmt::Display>(check: &'static str, violations: &[T]) -> Self {
        Self::Rules {
            check,
            violations: finding_lines(violations),
        }
    }

    fn unverified<T: fmt::Display>(check: &'static str, reasons: &[T]) -> Self {
        Self::Unverified {
            check,
            reasons: finding_lines(reasons),
        }
    }

    /// Turns an error into the reason why `check` verified nothing, unless it
    /// says already what the check or its self-test found.
    fn could_not_run(check: &'static str) -> impl FnOnce(Self) -> Self {
        move |error| match error {
            Self::Rules { .. } | Self::SelfTest { .. } | Self::Unverified { .. } => error,
            other => Self::unverified(check, &[other]),
        }
    }

    /// What `check` verified when it found `violations` and could not read
    /// `unread`: a violation is found even if another input was unread, so
    /// the violations come first and what was unread follows them.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Rules`] if there is a violation, or else
    /// [`Error::Unverified`] if anything was unread.
    fn verdict<V: fmt::Display, U: fmt::Display>(
        check: &'static str,
        violations: &[V],
        unread: &[U],
    ) -> Result<(), Self> {
        if !violations.is_empty() {
            let mut violations = finding_lines(violations);
            violations.extend(finding_lines(unread));
            return Err(Self::Rules { check, violations });
        }
        if !unread.is_empty() {
            return Err(Self::unverified(check, unread));
        }
        Ok(())
    }

    /// The verdict of `check` when `error` stopped it after it had found
    /// `violations` and could not read `unread`. If there is neither, it is
    /// `error`, as [`Error::could_not_run`] gives it.
    ///
    /// # Errors
    ///
    /// Always.
    fn cut_short<V: fmt::Display>(
        check: &'static str,
        violations: &[V],
        mut unread: Vec<String>,
        error: Self,
    ) -> Result<(), Self> {
        let mut found = finding_lines(violations);
        match Self::could_not_run(check)(error) {
            error if found.is_empty() && unread.is_empty() => return Err(error),
            Self::Rules {
                violations: more, ..
            } => found.extend(more),
            Self::Unverified { reasons, .. } => unread.extend(reasons),
            error => found.push(error.to_string()),
        }
        Self::verdict(check, &found, &unread)
    }

    /// The value of `result`, or none after its error was added to `unread`.
    fn or_unread<T, E: fmt::Display>(result: Result<T, E>, unread: &mut Vec<String>) -> Option<T> {
        result.map_err(|error| unread.push(error.to_string())).ok()
    }

    /// [`Error::verdict`] on `findings`, of which those that `unverified`
    /// picks only say that an input was not read or run: they follow
    /// `unread`, the reasons that came with no finding.
    ///
    /// # Errors
    ///
    /// As [`Error::verdict`].
    fn settle<V: fmt::Display>(
        check: &'static str,
        findings: Vec<V>,
        mut unread: Vec<String>,
        unverified: impl FnMut(&V) -> bool,
    ) -> Result<(), Self> {
        let (more, violations): (Vec<_>, Vec<_>) = findings.into_iter().partition(unverified);
        unread.extend(finding_lines(&more));
        Self::verdict(check, &violations, &unread)
    }

    fn io(operation: &'static str) -> impl FnOnce(io::Error) -> Self {
        move |source| Self::Io { operation, source }
    }

    fn path_io(operation: &'static str, path: &Path) -> impl FnOnce(io::Error) -> Self {
        move |source| Self::PathIo {
            operation,
            path: path.to_path_buf(),
            source,
        }
    }

    fn self_test(check: &'static str, case: &'static str, found: Vec<String>) -> Self {
        Error::SelfTest { check, case, found }
    }

    fn self_test_findings<T: fmt::Display>(
        check: &'static str,
        case: &'static str,
        found: &[T],
    ) -> Self {
        Self::self_test(check, case, finding_lines(found))
    }

    fn check_status(command: &'static str, status: ExitStatus) -> Result<(), Self> {
        if status.success() {
            Ok(())
        } else {
            Err(Self::Failed { command, status })
        }
    }

    fn exit_code(&self) -> i32 {
        match self {
            Self::Usage(_) | Self::Unverified { .. } => 2,
            Self::Failed { status, .. } => {
                #[cfg(unix)]
                {
                    use std::os::unix::process::ExitStatusExt;

                    if let Some(signal) = status.signal() {
                        return 128 + signal;
                    }
                }
                status.code().unwrap_or(1)
            }
            _ => 1,
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Usage(error) => write!(formatter, "{error}"),
            Self::Io { operation, source } => write!(formatter, "{operation}: {source}"),
            Self::Failed { command, status } => write!(formatter, "{command} failed with {status}"),
            Self::UnexpectedOutput(command) => {
                write!(formatter, "unexpected output from {command}")
            }
            Self::ForeignHook(path) => {
                write!(
                    formatter,
                    "hook at {} was not written by xtask",
                    path.display()
                )
            }
            Self::PathIo {
                operation,
                path,
                source,
            } => {
                write!(formatter, "{operation} at {}: {source}", path.display())
            }
            Self::Trailer(violation) => write!(formatter, "{violation}"),
            Self::Cell(failure) => write!(formatter, "cell: {failure}"),
            Self::Rules { check, violations } => {
                write!(formatter, "{check} found {} violations:", violations.len())?;
                cell::write_each(formatter, violations)
            }
            Self::Unverified { check, reasons } => {
                write!(
                    formatter,
                    "{check} verified nothing, for {} reasons:",
                    reasons.len()
                )?;
                cell::write_each(formatter, reasons)
            }
            Self::SelfTest { check, case, found } => {
                write!(
                    formatter,
                    "{check} --self-test: case \"{case}\" did not end as planted; found {}:",
                    found.len()
                )?;
                cell::write_each(formatter, found)
            }
        }
    }
}

fn run_task(
    arguments: impl Iterator<Item = OsString>,
    output: &mut impl Write,
) -> Result<(), Error> {
    match args::parse(arguments).map_err(Error::Usage)? {
        args::Task::ReuseReport(mode) => reuse_report::run(&mode, output),
        args::Task::Check => check::run(output),
        args::Task::LintWorkflows {
            actionlint,
            shellcheck,
            self_test,
        } => workflows::lint::run(&actionlint, &shellcheck, self_test, output),
        args::Task::CheckWorkflows(mode) => workflows::run(&mode, output),
        args::Task::CheckBans { self_test } => bans::run(self_test, output),
        args::Task::CheckDeps { self_test } => deps::run(self_test, output),
        args::Task::CheckFuzzDeny { self_test } => fuzz_deny::run(self_test, output),
        args::Task::CheckFuzzManifest { self_test } => fuzz::manifest::run(self_test, output),
        args::Task::Fuzz { self_test } => fuzz::run(self_test, output),
        args::Task::CheckGrants { self_test } => grants::run(self_test, output),
        args::Task::CheckLength { self_test } => length::run(self_test, output),
        args::Task::CheckPure { self_test } => pure::run(self_test, output),
        args::Task::CheckRetries { self_test } => retries::run(self_test, output),
        args::Task::CheckOs { self_test } => os::run(self_test, output),
        args::Task::CheckAbi {
            self_test,
            target,
            mode,
        } => abi::run(self_test, target.as_deref(), mode, output),
        args::Task::CheckSeams { self_test } => seams::run(self_test, output),
        args::Task::CheckWipe { self_test } => wipe::run(self_test, output),
        args::Task::Plant { self_test } => plant::run(self_test, output),
        args::Task::InstallHook { force } => hooks::install(force, output),
        args::Task::UninstallHook => hooks::uninstall(),
        args::Task::PrePush => prepush::run(&mut io::stdin().lock(), output),
        args::Task::Trailers(mode) => trailers::run(mode, output),
        args::Task::Cell(command) => cell::run(command, output),
    }
}

/// Runs the selected task and returns its process exit status.
///
/// Pass arguments after the executable name. Usage errors return 2 and write
/// a diagnostic.
///
/// ```
/// let mut output = Vec::new();
/// let mut diagnostics = Vec::new();
/// let status = xtask::run(std::iter::empty(), &mut output, &mut diagnostics);
/// assert_eq!(status, 2);
/// assert!(diagnostics.starts_with(b"xtask: missing command\nusage: cargo xtask check"));
/// ```
pub fn run(
    arguments: impl Iterator<Item = OsString>,
    output: &mut impl Write,
    diagnostics: &mut impl Write,
) -> i32 {
    let result = match std::env::var_os(wipe::capture::SESSION_ENV) {
        Some(session) => wipe::capture::forward(Path::new(&session), arguments, diagnostics),
        None => run_task(arguments, output).map(|()| 0),
    };
    match result {
        Ok(status) => status,
        Err(error) => {
            let _ = writeln!(diagnostics, "xtask: {error}");
            error.exit_code()
        }
    }
}
