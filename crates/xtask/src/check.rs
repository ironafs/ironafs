// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Runs the aggregate checks in order with local or supervised licences.

use std::fmt;
use std::io::{self, Write};
use std::process::{ExitStatus, Stdio};

use crate::{Command, Error};

#[cfg(test)]
mod tests;

/// Selects locally launched or supervisor-owned licence checks.
pub(super) enum Mode<'a> {
    Local,
    A6(&'a mut dyn LicencePort),
}

/// Exchanges licence requests with the supervisor and ends the session.
pub(super) trait LicencePort {
    /// Returns the single response bound to this request instance.
    ///
    /// The transport correlates each reply with its request using a sequence
    /// or challenge and refuses unsolicited frames.
    fn request(&mut self, action: LicenceAction) -> Result<LicenceResponse, ReplyError>;

    /// Ends the request stream and drains replies to the end of the session.
    ///
    /// Returns an error for a trailing response or an unclean end.
    fn finish(&mut self) -> Result<(), ReplyError>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum LicenceAction {
    ReuseLint,
    CargoDenyLockedOfflineCheck,
}

#[derive(Debug)]
pub(super) struct LicenceResponse {
    pub(super) action: LicenceAction,
    pub(super) outcome: LicenceOutcome,
}

#[derive(Debug)]
pub(super) enum LicenceOutcome {
    /// The child was waited on. A status without a numeric exit code fails.
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "TODO(#282): the A6 supervisor adapter reports a waited exit"
        )
    )]
    Completed(Option<i32>),
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "TODO(#282): the A6 supervisor adapter reports a missing tool"
        )
    )]
    ToolMissing,
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "TODO(#282): the A6 supervisor adapter reports a skipped action"
        )
    )]
    NotRun,
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "TODO(#282): the A6 supervisor adapter reports a refusal"
        )
    )]
    Refused(LicenceRefusal),
}

#[derive(Debug, PartialEq, Eq)]
pub(super) enum LicenceRefusal {
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "TODO(#282): the A6 supervisor adapter reports missing advisory data"
        )
    )]
    MissingAdvisoryData,
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "TODO(#282): the A6 supervisor adapter reports expired advisory data"
        )
    )]
    ExpiredAdvisoryData,
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "TODO(#282): the A6 supervisor adapter reports a policy refusal"
        )
    )]
    Policy,
}

#[derive(Debug, PartialEq, Eq)]
pub(super) enum ReplyError {
    SupervisorUnavailable,
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "TODO(#282): the A6 supervisor adapter reports a missing response"
        )
    )]
    MissingResponse,
    DuplicateResponse,
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "TODO(#282): the A6 supervisor adapter reports a transport failure"
        )
    )]
    TransportFailure,
}

#[derive(Debug, PartialEq, Eq)]
pub(super) enum LicenceFailure {
    Reply(ReplyError),
    ReorderedResponse(LicenceAction),
    ToolMissing,
    NotRun,
    Refused(LicenceRefusal),
    NonzeroExit(Option<i32>),
}

impl fmt::Display for LicenceFailure {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = match self {
            Self::Reply(ReplyError::SupervisorUnavailable) => "supervisor unavailable",
            Self::Reply(ReplyError::MissingResponse) => "missing supervisor response",
            Self::Reply(ReplyError::DuplicateResponse) => "duplicate supervisor response",
            Self::Reply(ReplyError::TransportFailure) => "supervisor transport failed",
            Self::ReorderedResponse(received) => {
                return write!(formatter, "out-of-order supervisor response for {received}");
            }
            Self::ToolMissing => "required tool missing",
            Self::NotRun => "required check did not run",
            Self::Refused(LicenceRefusal::MissingAdvisoryData) => {
                "supervisor refused missing advisory data"
            }
            Self::Refused(LicenceRefusal::ExpiredAdvisoryData) => {
                "supervisor refused expired advisory data"
            }
            Self::Refused(LicenceRefusal::Policy) => "supervisor refused the action",
            Self::NonzeroExit(Some(code)) => return write!(formatter, "exit status {code}"),
            Self::NonzeroExit(None) => "child terminated without an exit code",
        };
        formatter.write_str(message)
    }
}

impl fmt::Display for LicenceAction {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::ReuseLint => "reuse lint",
            Self::CargoDenyLockedOfflineCheck => "cargo deny --locked --offline check",
        })
    }
}

/// Refuses supervisor operations when no channel has been supplied.
pub(super) struct NoSupervisor;

impl LicencePort for NoSupervisor {
    fn request(&mut self, _: LicenceAction) -> Result<LicenceResponse, ReplyError> {
        Err(ReplyError::SupervisorUnavailable)
    }

    fn finish(&mut self) -> Result<(), ReplyError> {
        Err(ReplyError::SupervisorUnavailable)
    }
}

/// Runs the local checks with the selected licence policy.
///
/// # Errors
///
/// Returns the first check failure, including failure to start a required tool.
pub(super) fn run(mode: Mode<'_>, output: &mut impl Write) -> Result<(), Error> {
    run_with(
        mode,
        output,
        crate::workflows::run,
        run_checks,
        run_optional_licences,
    )
}

fn run_with<W: Write>(
    mode: Mode<'_>,
    output: &mut W,
    mut workflow: impl FnMut(&crate::workflows::Mode, &mut W) -> Result<(), Error>,
    checks: impl FnOnce(&mut W) -> Result<(), Error>,
    optional_licences: impl FnOnce(&mut W) -> Result<(), Error>,
) -> Result<(), Error> {
    workflow(&crate::workflows::Mode::Inspect, output)?;
    workflow(&crate::workflows::Mode::SelfTest, output)?;
    checks(output)?;
    match mode {
        Mode::Local => optional_licences(output),
        Mode::A6(port) => run_a6_licences(port, output),
    }
}

fn run_a6_licences(port: &mut dyn LicencePort, output: &mut impl Write) -> Result<(), Error> {
    let mut previous = None;
    for action in [
        LicenceAction::ReuseLint,
        LicenceAction::CargoDenyLockedOfflineCheck,
    ] {
        let refused = |failure| Error::A6 {
            action: Some(action),
            failure,
        };
        let response = port
            .request(action)
            .map_err(|error| refused(LicenceFailure::Reply(error)))?;
        if response.action != action {
            let failure = if Some(response.action) == previous {
                LicenceFailure::Reply(ReplyError::DuplicateResponse)
            } else {
                LicenceFailure::ReorderedResponse(response.action)
            };
            return Err(refused(failure));
        }
        let failure = match response.outcome {
            LicenceOutcome::Completed(Some(0)) => {
                previous = Some(action);
                continue;
            }
            LicenceOutcome::Completed(code) => LicenceFailure::NonzeroExit(code),
            LicenceOutcome::ToolMissing => LicenceFailure::ToolMissing,
            LicenceOutcome::NotRun => LicenceFailure::NotRun,
            LicenceOutcome::Refused(reason) => LicenceFailure::Refused(reason),
        };
        return Err(refused(failure));
    }
    port.finish().map_err(|error| Error::A6 {
        action: None,
        failure: LicenceFailure::Reply(error),
    })?;
    writeln!(output, "check --a6: passed").map_err(Error::io("report a6 aggregate pass"))
}

fn run_checks(output: &mut impl Write) -> Result<(), Error> {
    run_command(
        Command::new("cargo").args(["fmt", "--all", "--check"]),
        "cargo fmt --all --check",
    )?;
    crate::bans::lint_workspace()?;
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
    // The replay itself needs the fuzz crate's nightly and cargo-fuzz; CI's
    // fuzz job runs it. Its judgement is proven here.
    crate::fuzz::run(true, output)?;
    crate::wipe::run(false, output)?;
    crate::wipe::run(true, output)
}

fn run_optional_licences(output: &mut impl Write) -> Result<(), Error> {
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
