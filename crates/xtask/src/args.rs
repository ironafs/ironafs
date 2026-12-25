// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Command-line grammar for repository automation.

use std::ffi::{OsStr, OsString};
use std::fmt;
use std::path::PathBuf;

use crate::abi::{Mode, legacy_target};

#[cfg(test)]
mod tests;

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Task {
    Check,
    ReuseReport(crate::reuse_report::Mode),
    CheckWorkflows(crate::workflows::Mode),
    LintWorkflows {
        actionlint: PathBuf,
        shellcheck: PathBuf,
        self_test: bool,
    },
    CheckBans {
        self_test: bool,
    },
    CheckDeps {
        self_test: bool,
    },
    CheckFuzzDeny {
        self_test: bool,
    },
    CheckFuzzManifest {
        self_test: bool,
    },
    CheckGrants {
        self_test: bool,
    },
    CheckLength {
        self_test: bool,
    },
    CheckPure {
        self_test: bool,
    },
    CheckSeams {
        self_test: bool,
    },
    CheckOs {
        self_test: bool,
    },
    CheckAbi {
        self_test: bool,
        target: Option<String>,
        mode: Mode,
    },
    CheckWipe {
        self_test: bool,
    },
    Fuzz {
        self_test: bool,
    },
    Inventory(crate::inventory::Mode),
    InstallHook {
        force: bool,
    },
    UninstallHook,
    Trailers(TrailerMode),
    Cell(CellCommand),
}

/// A `cell` subcommand.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum CellCommand {
    Pin,
}

/// Selects the trailer rules and where to read the message.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum TrailerMode {
    Pr,
    Commit(PathBuf),
    Main(Option<PathBuf>),
}

#[derive(Debug, PartialEq, Eq)]
pub(super) enum UsageError {
    MissingCommand,
    MissingRange,
    MissingHookSubcommand,
    MissingTrailerMode,
    MissingCommitMessagePath,
    MissingTarget,
    MissingInventoryValue(&'static str),
    MissingWorkflowManifest,
    MissingWorkflowTool,
    MissingCellSubcommand,
    UnknownCommand(OsString),
    UnknownCellSubcommand(OsString),
    UnknownHookSubcommand(OsString),
    UnknownTrailerMode(OsString),
    UnexpectedArgument(OsString),
}

impl fmt::Display for UsageError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingRange => write!(formatter, "missing commit range"),
            Self::MissingCommand => write!(formatter, "missing command"),
            Self::MissingHookSubcommand => write!(formatter, "missing hooks subcommand"),
            Self::MissingTrailerMode => write!(formatter, "missing trailers mode"),
            Self::MissingCommitMessagePath => write!(formatter, "missing commit message file path"),
            Self::MissingWorkflowTool => write!(formatter, "missing workflow lint executable"),
            Self::MissingWorkflowManifest => write!(formatter, "missing workflow manifest path"),
            Self::MissingTarget => write!(formatter, "missing target triple"),
            Self::MissingInventoryValue(option) => {
                write!(formatter, "missing value after {option}")
            }
            Self::UnknownCommand(command) => {
                write!(formatter, "unknown command {}", command.display())
            }
            Self::UnknownHookSubcommand(command) => {
                write!(formatter, "unknown hooks subcommand {}", command.display())
            }
            Self::UnknownTrailerMode(mode) => {
                write!(formatter, "unknown trailers mode {}", mode.display())
            }
            Self::MissingCellSubcommand => write!(formatter, "missing cell subcommand"),
            Self::UnknownCellSubcommand(command) => {
                write!(formatter, "unknown cell subcommand {}", command.display())
            }
            Self::UnexpectedArgument(argument) => {
                write!(formatter, "unexpected argument {}", argument.display())
            }
        }?;
        write!(
            formatter,
            "\nusage: cargo xtask check | check-workflows [--self-test | --manifest <file>] | lint-workflows <actionlint> <shellcheck> [--self-test] | check-bans [--self-test] | check-deps [--self-test] | check-fuzz-deny [--self-test] | check-fuzz-manifest [--self-test] | check-grants [--self-test] | check-length [--self-test] | check-pure [--self-test] | check-seams [--self-test] | check-os [--self-test] | check-abi [--self-test | --target <triple> [--legacy-glibc-2-28]] | check-wipe [--self-test] | fuzz [--self-test] | inventory [--base <rev>] [--tier <tier>] [--venue <venue>] [--report <junit.xml>]... | inventory update | inventory --self-test | reuse-report <base>..<head> | reuse-report --worktree [<base>] | reuse-report --require <base> <head> | reuse-report --self-test | hooks install [--force] | hooks uninstall | trailers pr | trailers commit <file> | trailers main [file] | cell pin"
        )
    }
}

/// Parses one command and rejects extra arguments.
///
/// # Errors
///
/// Returns a usage error if the arguments do not specify a supported command.
pub(super) fn parse(mut arguments: impl Iterator<Item = OsString>) -> Result<Task, UsageError> {
    let command = arguments.next().ok_or(UsageError::MissingCommand)?;
    let task = match command.to_str() {
        Some("reuse-report") => Task::ReuseReport(parse_report(&mut arguments)?),
        Some("check") => Task::Check,
        Some("check-workflows") => Task::CheckWorkflows(parse_workflows(&mut arguments)?),
        Some("lint-workflows") => {
            let mut tool = || {
                arguments
                    .next()
                    .filter(|name| !name.is_empty() && !name.as_encoded_bytes().starts_with(b"-"))
                    .map(PathBuf::from)
                    .ok_or(UsageError::MissingWorkflowTool)
            };
            Task::LintWorkflows {
                actionlint: tool()?,
                shellcheck: tool()?,
                self_test: parse_self_test(&mut arguments)?,
            }
        }
        Some("check-bans") => Task::CheckBans {
            self_test: parse_self_test(&mut arguments)?,
        },
        Some("check-deps") => Task::CheckDeps {
            self_test: parse_self_test(&mut arguments)?,
        },
        Some("check-fuzz-deny") => Task::CheckFuzzDeny {
            self_test: parse_self_test(&mut arguments)?,
        },
        Some("check-fuzz-manifest") => Task::CheckFuzzManifest {
            self_test: parse_self_test(&mut arguments)?,
        },
        Some("check-grants") => Task::CheckGrants {
            self_test: parse_self_test(&mut arguments)?,
        },
        Some("check-length") => Task::CheckLength {
            self_test: parse_self_test(&mut arguments)?,
        },
        Some("check-pure") => Task::CheckPure {
            self_test: parse_self_test(&mut arguments)?,
        },
        Some("check-os") => Task::CheckOs {
            self_test: parse_self_test(&mut arguments)?,
        },
        Some("check-abi") => parse_check_abi(&mut arguments)?,
        Some("check-seams") => Task::CheckSeams {
            self_test: parse_self_test(&mut arguments)?,
        },
        Some("check-wipe") => Task::CheckWipe {
            self_test: parse_self_test(&mut arguments)?,
        },
        Some("fuzz") => Task::Fuzz {
            self_test: parse_self_test(&mut arguments)?,
        },
        Some("inventory") => Task::Inventory(parse_inventory(&mut arguments)?),
        Some("hooks") => parse_hooks(&mut arguments)?,
        Some("trailers") => Task::Trailers(parse_trailers(&mut arguments)?),
        Some("cell") => Task::Cell(parse_cell(&mut arguments)?),
        _ => return Err(UsageError::UnknownCommand(command)),
    };
    if let Some(argument) = arguments.next() {
        return Err(UsageError::UnexpectedArgument(argument));
    }
    Ok(task)
}

fn parse_self_test(arguments: &mut impl Iterator<Item = OsString>) -> Result<bool, UsageError> {
    match arguments.next() {
        Some(argument) if argument == OsStr::new("--self-test") => Ok(true),
        Some(argument) => Err(UsageError::UnexpectedArgument(argument)),
        None => Ok(false),
    }
}

fn parse_report(
    arguments: &mut impl Iterator<Item = OsString>,
) -> Result<crate::reuse_report::Mode, UsageError> {
    use crate::reuse_report::Mode;
    let rev =
        |name: &str| !name.is_empty() && !name.starts_with(['-', '.']) && !name.contains("..");
    let input = arguments.next().ok_or(UsageError::MissingRange)?;
    let revision = |value: OsString| match value.to_str().filter(|name| rev(name)) {
        Some(name) => Ok(name.to_owned()),
        None => Err(UsageError::UnexpectedArgument(value)),
    };
    match input.to_str() {
        Some("--self-test") => Ok(Mode::SelfTest),
        Some("--require") => Ok(Mode::Require(
            revision(arguments.next().ok_or(UsageError::MissingRange)?)?,
            revision(arguments.next().ok_or(UsageError::MissingRange)?)?,
        )),
        Some("--worktree") => {
            revision(arguments.next().unwrap_or_else(|| "HEAD".into())).map(Mode::Worktree)
        }
        Some(range)
            if let Some((base, head)) = range.split_once("..")
                && rev(base)
                && rev(head) =>
        {
            Ok(Mode::Range(base.to_owned(), head.to_owned()))
        }
        _ => Err(UsageError::UnexpectedArgument(input)),
    }
}

fn parse_workflows(
    arguments: &mut impl Iterator<Item = OsString>,
) -> Result<crate::workflows::Mode, UsageError> {
    use crate::workflows::Mode;

    match arguments.next() {
        None => Ok(Mode::Inspect),
        Some(argument) if argument == "--self-test" => Ok(Mode::SelfTest),
        Some(argument) if argument == "--manifest" => arguments
            .next()
            .filter(|path| !path.as_encoded_bytes().starts_with(b"--"))
            .map(|path| Mode::Admit(path.into()))
            .ok_or(UsageError::MissingWorkflowManifest),
        Some(argument) => Err(UsageError::UnexpectedArgument(argument)),
    }
}

fn parse_check_abi(arguments: &mut impl Iterator<Item = OsString>) -> Result<Task, UsageError> {
    let legacy = OsStr::new("--legacy-glibc-2-28");
    match arguments.next() {
        None => Ok(Task::CheckAbi {
            self_test: false,
            target: None,
            mode: Mode::Complete,
        }),
        Some(argument) if argument == OsStr::new("--self-test") => Ok(Task::CheckAbi {
            self_test: true,
            target: None,
            mode: Mode::Complete,
        }),
        Some(argument) if argument == OsStr::new("--target") || argument == legacy => {
            let legacy_first = argument == legacy;
            if legacy_first {
                let option = arguments.next().ok_or(UsageError::MissingTarget)?;
                if option != OsStr::new("--target") {
                    return Err(UsageError::UnexpectedArgument(option));
                }
            }
            let target = arguments
                .next()
                .ok_or(UsageError::MissingTarget)?
                .into_string()
                .map_err(UsageError::UnexpectedArgument)?;
            let legacy_selected = if legacy_first {
                true
            } else {
                match arguments.next() {
                    Some(option) if option == legacy => true,
                    Some(option) => return Err(UsageError::UnexpectedArgument(option)),
                    None => false,
                }
            };
            let mode = if legacy_selected {
                if !legacy_target(&target) {
                    return Err(UsageError::UnexpectedArgument(target.into()));
                }
                Mode::LegacyGlibc228
            } else {
                Mode::Complete
            };
            Ok(Task::CheckAbi {
                self_test: false,
                target: Some(target),
                mode,
            })
        }
        Some(argument) => Err(UsageError::UnexpectedArgument(argument)),
    }
}

fn parse_inventory(
    arguments: &mut impl Iterator<Item = OsString>,
) -> Result<crate::inventory::Mode, UsageError> {
    use crate::inventory::{Mode, Place};

    let mut base = None;
    let mut place = Place::default();
    let mut reports = Vec::new();
    let mut first = true;
    while let Some(argument) = arguments.next() {
        let mut value = |option| {
            arguments
                .next()
                .filter(|value| !value.is_empty() && !value.as_encoded_bytes().starts_with(b"-"))
                .ok_or(UsageError::MissingInventoryValue(option))
        };
        match argument.to_str() {
            Some("--self-test") if first => return Ok(Mode::SelfTest),
            Some("update") if first => return Ok(Mode::Update),
            Some("--base") if base.is_none() => {
                base = Some(
                    value("--base")?
                        .into_string()
                        .map_err(UsageError::UnexpectedArgument)?,
                );
            }
            Some("--tier") => {
                let name = value("--tier")?;
                if !name.to_str().is_some_and(|name| place.set_tier(name)) {
                    return Err(UsageError::UnexpectedArgument(name));
                }
            }
            Some("--venue") => {
                let name = value("--venue")?;
                if !name.to_str().is_some_and(|name| place.set_venue(name)) {
                    return Err(UsageError::UnexpectedArgument(name));
                }
            }
            Some("--report") => reports.push(value("--report")?.into()),
            _ => return Err(UsageError::UnexpectedArgument(argument)),
        }
        first = false;
    }
    Ok(Mode::Check {
        base,
        place,
        reports,
    })
}

fn parse_trailers(
    arguments: &mut impl Iterator<Item = OsString>,
) -> Result<TrailerMode, UsageError> {
    let mode = arguments.next().ok_or(UsageError::MissingTrailerMode)?;
    match mode.to_str() {
        Some("pr") => Ok(TrailerMode::Pr),
        Some("commit") => arguments
            .next()
            .map(|path| TrailerMode::Commit(path.into()))
            .ok_or(UsageError::MissingCommitMessagePath),
        Some("main") => Ok(TrailerMode::Main(arguments.next().map(PathBuf::from))),
        _ => Err(UsageError::UnknownTrailerMode(mode)),
    }
}

fn parse_cell(arguments: &mut impl Iterator<Item = OsString>) -> Result<CellCommand, UsageError> {
    let command = arguments.next().ok_or(UsageError::MissingCellSubcommand)?;
    match command.to_str() {
        Some("pin") => Ok(CellCommand::Pin),
        _ => Err(UsageError::UnknownCellSubcommand(command)),
    }
}

fn parse_hooks(arguments: &mut impl Iterator<Item = OsString>) -> Result<Task, UsageError> {
    let command = arguments.next().ok_or(UsageError::MissingHookSubcommand)?;
    match command.to_str() {
        Some("install") => match arguments.next() {
            Some(argument) if argument == OsStr::new("--force") => {
                Ok(Task::InstallHook { force: true })
            }
            Some(argument) => Err(UsageError::UnexpectedArgument(argument)),
            None => Ok(Task::InstallHook { force: false }),
        },
        Some("uninstall") => Ok(Task::UninstallHook),
        _ => Err(UsageError::UnknownHookSubcommand(command)),
    }
}
