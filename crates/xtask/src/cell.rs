// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! `cargo xtask cell`: the disposable AFS test cell, built from one pinned
//! definition in which every input is verified (ADR 0004 L40).
//!
//! The cell runs Debian's OpenAFS packages in containers; its MIT Kerberos
//! packages are installed, but no Kerberos server is started. None is
//! linked, shipped or vendored (ADR 0001, "Test tools and test data"). The
//! cell's names are synthetic, under the reserved `.invalid` top-level
//! domain. Every cell command runs only on a marked single-use Linux
//! machine ([`machine`]).

mod archive;
mod ca;
mod definition;
mod index;
mod install;
mod machine;
mod owned;
mod pin;
mod probe;
mod record;
mod runtime;
pub(crate) use runtime::{line_at, read_capped};
mod services;
mod state;

use std::fmt;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::args::CellCommand;
use crate::files::Staging;
use crate::metadata::{self, Workspace};
use crate::{Error, check, files};
use owned::{Owned, RunId};
use record::{HostRun, Recorder};
use runtime::{EngineRun, Run};
use state::{RunDir, State};

use ca::CaError;
use definition::{Arch, Definition, DefinitionError};
use index::IndexError;
use install::InstallViolation;
use machine::{BootId, Entering, Host, Machine, MachineError, ThisMachine};
use pin::BindError;

#[cfg(test)]
mod tests;

/// The most bytes a failure shows of one text the engine or a container
/// printed: a line, or the message that quotes it.
const TEXT_LIMIT: usize = 4096;

/// The most violations of the pins a failure lists.
const LISTED: usize = 20;

/// Whether `ch` is shown as it is: not a control character, a
/// bidirectional control or another character with no glyph of its own.
fn is_plain(ch: char) -> bool {
    matches!(ch, '\'' | '"' | '\\') || ch.escape_debug().len() == 1
}

/// Text the engine or a container printed, as every [`Failure`] shows it:
/// each character that is not plain ([`is_plain`]) escaped, and at most its
/// first [`TEXT_LIMIT`] bytes, cut between characters, which the text then
/// says.
///
/// A hosted runner takes a printed line for a command to itself if the line
/// starts with `::`, after any white space, or holds `##[` anywhere. So the
/// first colon of a `::` that starts the text, after any white space, and
/// the bracket of every `##[` are escaped too.
struct EngineText<'a>(&'a str);

impl fmt::Display for EngineText<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (shown, cut) = self.0.split_at(self.0.floor_char_boundary(TEXT_LIMIT));
        let start = shown.trim_start();
        let command = start
            .starts_with("::")
            .then(|| shown.len().saturating_sub(start.len()));
        for (at, ch) in shown.char_indices() {
            let hashes = || shown.get(..at).is_some_and(|text| text.ends_with("##"));
            if command == Some(at) || (ch == '[' && hashes()) {
                write!(formatter, "{}", ch.escape_unicode())?;
            } else if is_plain(ch) {
                write!(formatter, "{ch}")?;
            } else {
                write!(formatter, "{}", ch.escape_debug())?;
            }
        }
        if cut.is_empty() {
            return Ok(());
        }
        let (shown, whole) = (shown.len(), self.0.len());
        write!(formatter, " (cut: the first {shown} of {whole} bytes)")
    }
}

/// Why a cell command stopped. A variant keeps what a step printed as it
/// was; only [`fmt::Display`] makes it safe to show ([`EngineText`]).
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Failure {
    /// The cell pins cannot be used; each error is listed.
    Definition(Vec<DefinitionError>),
    /// No container engine to run the cell on; names what was looked for.
    EngineNotFound(&'static str),
    /// Environment variables that would choose another engine are set;
    /// their names, never their values.
    EngineVariables(Vec<&'static str>),
    /// This machine, or the engine on it, is not one the cell may run on.
    Machine(MachineError),
    /// The time limit ended while a step ran, or before it could start.
    Deadline(&'static str),
    /// A step ran and failed.
    Step {
        name: &'static str,
        code: Option<i32>,
        /// The end of the step's error output, unless the step is secret.
        detail: String,
    },
    /// An apt step reported an unverified source, an error, a warning or a
    /// notice, even with a zero exit status: the step, and the first line
    /// it reported.
    AptReported { step: &'static str, line: String },
    /// The builder has apt sources other than the cell's before the
    /// download, or none, or any at all after the sources were removed;
    /// every one listed.
    OtherSources(Vec<String>),
    /// The image's apt configuration weakens TLS or the signature check,
    /// or moves the sources: the key of the line of `apt-config dump` that
    /// does, never its value, which may hold a credential.
    AptConfig(String),
    /// The image's apt configuration does not set a directory the cell
    /// requires at its default; the setting.
    AptUnset(&'static str),
    /// A download directory holds links or files that are not regular;
    /// every one listed. Nothing was read from it.
    NotRegular(Vec<String>),
    /// The run-local CA data differs from the cell's pin.
    Ca(CaError),
    /// The snapshot's signed index does not authenticate what was asked
    /// of it.
    Index(IndexError),
    /// A package apt would fetch is not bound to exactly one record of the
    /// signed index, or is bound to one the installer refuses.
    Bind(BindError),
    /// A step whose error stream must stay empty printed on it; the first
    /// line.
    Stderr { step: &'static str, line: String },
    /// The engine already holds the base image's exact reference, but for
    /// another platform than the one pinned.
    WrongPlatform {
        image: String,
        wanted: String,
        found: String,
    },
    /// A recorded image whose owner is not known: the run that recorded it
    /// did not record whether the image was already there, so teardown
    /// keeps it.
    OwnerUnknown(String),
    /// The downloads, the builder or the package table are not what the pins
    /// and the base image require.
    Install(Vec<InstallViolation>),
    /// A step printed more than its limit on one of its streams.
    OutputLimit { step: &'static str, limit: usize },
    /// A step's output could not be read; the step and the 1-based line.
    UnexpectedOutput { step: &'static str, line: usize },
    /// A step ran, but what it printed is not the answer the run must get.
    WrongAnswer(&'static str),
    /// The run directory already exists or already holds keys.
    RunDirInUse(PathBuf),
    /// Teardown could not remove everything; each failure is listed, and
    /// what was not removed stays recorded.
    Teardown(Vec<Failure>),
    /// The engine shows this name or id without the run's own label, or an
    /// image under another id than its commit returned, so it is not taken
    /// as the run's: it is neither used nor removed.
    NotOwned(String),
    /// The engine still knows this id after the object was removed.
    NotRemoved(String),
    /// The builder was asked to stop, but the engine shows it in this
    /// state; nothing is committed from it.
    NotStopped(String),
    /// Committing the image was cut short or returned no id, or the engine
    /// showed the committed image under another id or label; an image has no
    /// name to find it by.
    ImageLost,
    /// Removing what the run created failed; each failure is listed.
    CleanUp(Vec<Failure>),
    /// A command failed, and so did its clean-up or its record; or a step
    /// did, and so did ending its program.
    AndTeardown {
        failure: Box<Failure>,
        teardown: Box<Failure>,
    },
    /// A file or directory could not be read or written.
    Io {
        operation: &'static str,
        path: PathBuf,
        error: String,
    },
}

impl Failure {
    /// Maps an I/O error at `path` to [`Failure::Io`].
    pub(crate) fn io(operation: &'static str, path: &Path) -> impl FnOnce(io::Error) -> Self {
        move |error| Self::Io {
            operation,
            path: path.to_path_buf(),
            error: error.to_string(),
        }
    }

    /// This failure, with `teardown`, the one of the clean-up after it.
    fn and_teardown(self, teardown: Self) -> Self {
        Self::AndTeardown {
            failure: Box::new(self),
            teardown: Box::new(teardown),
        }
    }
}

impl fmt::Display for Failure {
    #[expect(
        clippy::too_many_lines,
        reason = "coding standards rule 10: one arm per failure, so one place shows how each \
                  is reported"
    )]
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Definition(errors) => {
                write!(
                    formatter,
                    "the cell pins cannot be used, {} errors:",
                    errors.len()
                )?;
                errors
                    .iter()
                    .try_for_each(|error| write!(formatter, "\n  {error}"))
            }
            Self::EngineNotFound(wanted) => {
                write!(formatter, "no container engine: wanted {wanted}")
            }
            Self::EngineVariables(names) => write!(
                formatter,
                "the cell uses docker on the local socket and refuses to run with these set: {}",
                names.join(", ")
            ),
            Self::Machine(error) => write!(formatter, "{}", EngineText(&error.to_string())),
            Self::Deadline(step) => {
                write!(formatter, "the time limit expired at step {step}")
            }
            Self::Step { name, code, detail } => {
                match code {
                    Some(code) => write!(formatter, "step {name} failed with exit code {code}"),
                    None => write!(formatter, "step {name} was ended by a signal"),
                }?;
                write!(formatter, ":")?;
                detail
                    .split('\n')
                    .try_for_each(|line| write!(formatter, "\n  | {}", EngineText(line)))
            }
            Self::AptReported { step, line } => write!(
                formatter,
                "step {step} reported an unverified source, an error, a warning or a notice: \
                 {}",
                EngineText(line)
            ),
            Self::OtherSources(sources) if sources.is_empty() => write!(
                formatter,
                "the builder lists no apt source, though the cell's own is required at this step"
            ),
            Self::OtherSources(sources) => write!(
                formatter,
                "the builder has apt sources it must not have at this step: {}",
                EngineText(&format!("{sources:?}"))
            ),
            Self::AptConfig(key) => write!(
                formatter,
                "the image's apt configuration weakens the archive's checks: {}",
                EngineText(key)
            ),
            Self::AptUnset(name) => write!(
                formatter,
                "the image's apt configuration does not set {name}, which the cell requires at \
                 its default"
            ),
            Self::NotRegular(paths) => write!(
                formatter,
                "the download holds links or files that are not regular: {}",
                EngineText(&format!("{paths:?}"))
            ),
            Self::Ca(error) => write!(formatter, "{}", EngineText(&error.to_string())),
            Self::Index(error) => write!(formatter, "{}", EngineText(&error.to_string())),
            Self::Bind(error) => write!(formatter, "{}", EngineText(&error.to_string())),
            Self::Stderr { step, line } => write!(
                formatter,
                "step {step} printed on its error stream: {}",
                EngineText(line)
            ),
            Self::WrongPlatform {
                image,
                wanted,
                found,
            } => write!(
                formatter,
                "the engine already holds {image} for platform \"{}\", not {wanted}",
                EngineText(found)
            ),
            Self::OwnerUnknown(image) => write!(
                formatter,
                "image {} was recorded without whether the run pulled it, so it was not \
                 removed; remove it by hand if no one else uses it, then tear the run down \
                 again forgetting images whose owner is unknown",
                EngineText(image)
            ),
            Self::Install(violations) => {
                write!(
                    formatter,
                    "the install differs from the pins or the base image in {} ways:",
                    violations.len()
                )?;
                violations.iter().take(LISTED).try_for_each(|violation| {
                    write!(formatter, "\n  {}", EngineText(&violation.to_string()))
                })?;
                match violations.len().saturating_sub(LISTED) {
                    0 => Ok(()),
                    more => write!(formatter, "\n  and {more} more"),
                }
            }
            Self::OutputLimit { step, limit } => {
                write!(formatter, "step {step} printed more than {limit} bytes")
            }
            Self::UnexpectedOutput { step, line } => {
                write!(formatter, "step {step} printed an unexpected line {line}")
            }
            Self::WrongAnswer(step) => write!(
                formatter,
                "step {step} did not print the answer this run must get"
            ),
            Self::RunDirInUse(path) => write!(
                formatter,
                "the run directory {} is in use",
                EngineText(&path.display().to_string())
            ),
            Self::Teardown(failures) => {
                write!(
                    formatter,
                    "teardown left {} failures; what was not removed stays recorded in the run directory:",
                    failures.len()
                )?;
                write_each(formatter, failures)
            }
            Self::NotOwned(object) => write!(
                formatter,
                "{object} is not shown to be this run's by its id and label, so it was not used or removed"
            ),
            Self::NotRemoved(id) => {
                write!(formatter, "the engine still knows {id} after its removal")
            }
            Self::NotStopped(state) => write!(
                formatter,
                "the builder is not stopped, so it was not committed; its state: \"{}\"",
                EngineText(state)
            ),
            Self::ImageLost => write!(
                formatter,
                "the run's image could not be identified, so one may remain"
            ),
            Self::CleanUp(failures) => {
                write!(formatter, "the clean-up had {} failures:", failures.len())?;
                write_each(formatter, failures)
            }
            Self::AndTeardown { failure, teardown } => {
                write!(formatter, "{failure}\nthis also failed: {teardown}")
            }
            Self::Io {
                operation,
                path,
                error,
            } => {
                let path = path.display().to_string();
                write!(
                    formatter,
                    "{operation} at {}: {}",
                    EngineText(&path),
                    EngineText(error)
                )
            }
        }
    }
}

/// Writes each of `failures` on its own line, indented.
pub(crate) fn write_each<T: fmt::Display>(
    formatter: &mut fmt::Formatter<'_>,
    failures: &[T],
) -> fmt::Result {
    failures
        .iter()
        .try_for_each(|failure| write!(formatter, "\n  {failure}"))
}

/// Combines a command's result with a second one beside it, such as its
/// teardown's or its record's: both failures are kept when both fail.
fn finish<T>(result: Result<T, Failure>, teardown: Result<(), Failure>) -> Result<T, Failure> {
    match (result, teardown) {
        (Ok(value), Ok(())) => Ok(value),
        (Err(failure), Ok(())) | (Ok(_), Err(failure)) => Err(failure),
        (Err(failure), Err(teardown)) => Err(failure.and_teardown(teardown)),
    }
}

/// Whether the environment variable `name` is set, even to nothing.
fn is_set(name: &str) -> bool {
    std::env::var_os(name).is_some()
}

/// Checks `host` ([`machine::check`]) with this process's own environment.
///
/// # Errors
///
/// As [`machine::check`].
fn check_with_environment(host: &impl Host) -> Result<Machine, Failure> {
    machine::check(host, is_set, check::in_path)
}

/// Runs a cell command on this machine, which is checked before anything
/// else ([`machine::check`]).
///
/// # Errors
///
/// Returns [`Error::Cell`] if the command fails, and an error if the
/// workspace cannot be read or the output cannot be written.
pub(super) fn run(command: CellCommand, output: &mut impl Write) -> Result<(), Error> {
    dispatch(
        command,
        || check_with_environment(&ThisMachine),
        || metadata::load(None, &[]),
        |entering: &Entering, dir: &Path| EngineRun::new(entering, dir, time_limit(command)),
        output,
    )
}

/// Runs `command` on the machine `machine` has checked, in the workspace
/// `workspace` then reads, on the engine `start` starts in the run
/// directory, writing its result to `output`. A machine that is refused
/// stops every command before anything else is done.
///
/// # Errors
///
/// Returns [`Error::Cell`] if the command fails, and an error if the
/// workspace cannot be read or the output cannot be written.
fn dispatch<R: Run>(
    command: CellCommand,
    machine: impl FnOnce() -> Result<Machine, Failure>,
    workspace: impl FnOnce() -> Result<Workspace, Error>,
    start: impl FnOnce(&Entering, &Path) -> Result<R, Failure>,
    output: &mut impl Write,
) -> Result<(), Error> {
    let machine = machine().map_err(Error::Cell)?;
    let workspace = workspace()?;
    match command {
        CellCommand::Pin => {
            let pins = pin_command(&workspace, machine, start, files::Disk).map_err(Error::Cell)?;
            output
                .write_all(pins.as_bytes())
                .map_err(Error::io("write the pin file"))
        }
        CellCommand::Smoke => {
            let arch = Arch::host().ok_or_else(|| {
                let arch = std::env::consts::ARCH;
                Error::Cell(Failure::Definition(vec![DefinitionError::MissingArch {
                    arch,
                }]))
            })?;
            let draw = RunId::random;
            smoke_command(&workspace, machine, start, HostRun, arch, draw, output)
                .map_err(Error::Cell)
        }
    }
}

/// The time `command` may take before its clean-up, or before its
/// diagnostics if it has any.
const fn time_limit(command: CellCommand) -> Duration {
    match command {
        CellCommand::Pin => PIN_LIMIT,
        CellCommand::Smoke => SMOKE_LIMIT,
    }
}

/// The time `cell pin` may take before its teardown. Its containers for
/// the other architecture run under emulation, so it is generous. The one
/// run measured took less than two minutes (test cell specification,
/// section 13, T7).
const PIN_LIMIT: Duration = Duration::from_hours(1);

/// The time `cell smoke` may take before its diagnostics and clean-up. With
/// theirs it stays under the 30 minutes after which the run's containers
/// end by themselves.
const SMOKE_LIMIT: Duration = Duration::from_mins(20);

/// `cell pin`: resolves the closure and returns the new pin file, which
/// must still parse with every required pin. The pin file is the
/// workspace's ([`definition::load`]). `start` starts the engine on the
/// checked `machine` ([`machine::enter`]). The run's state file is written
/// through `staging`.
fn pin_command<R: Run>(
    workspace: &Workspace,
    machine: Machine,
    start: impl FnOnce(&Entering, &Path) -> Result<R, Failure>,
    staging: impl Staging + Clone,
) -> Result<String, Failure> {
    let (text, definition) = definition::load(&workspace.root)?;
    let (guard, mut engine) = machine::enter(machine, &workspace.target_dir, start)?;
    let dir = &guard.dir;
    dir.mark_latest()?;
    let mut state = State::with_staging(staging);
    let result = pin::pin(&mut engine, &definition, guard.boot, dir, &mut state);
    let torn_down = state::teardown(&mut engine, dir, &state);
    let packages = finish(result, torn_down)?;
    let rendered = pin::render(&text, &packages);
    definition::parse(&rendered).map_err(Failure::Definition)?;
    Ok(rendered)
}

/// `cell smoke`: builds the cell's image for `arch`, starts the cell from
/// it, asks its servers the questions whose answers only this run can give,
/// and removes everything it made, whatever happened (test cell
/// specification, section 4). Each step is printed to `output` as it ends
/// ([`Recorder`]), with the time that `host`'s tools give. `start` starts the
/// engine on the checked `machine`, as for [`pin_command`], and `draw` draws
/// the run's id and the names of its two volumes.
///
/// # Errors
///
/// Returns the failure to start, and as [`end_smoke`].
fn smoke_command<R: Run>(
    workspace: &Workspace,
    machine: Machine,
    start: impl FnOnce(&Entering, &Path) -> Result<R, Failure>,
    host: impl Run,
    arch: Arch,
    mut draw: impl FnMut() -> Result<RunId, Failure>,
    output: &mut impl Write,
) -> Result<(), Failure> {
    let (pins, definition) = definition::load(&workspace.root)?;
    let run_id = draw()?;
    let volumes = [probe::volume_name(draw()?), probe::volume_name(draw()?)];
    let (guard, engine) = machine::enter(machine, &workspace.target_dir, start)?;
    let mut run = Recorder::new(engine, host, output);
    let mut owned = Owned::new(run_id);
    let result = run
        .describe(&workspace.root, &pins, &definition, arch, &guard.version)
        .and_then(|()| {
            smoke(
                &mut run,
                &definition,
                arch,
                guard.boot,
                &mut owned,
                &volumes,
            )
        });
    end_smoke(run, &guard.dir, &owned, result)
}

/// Step 9 of the flow, whatever `result` the steps before it had: after a
/// failure, or if a part of the record is already lost, the diagnostics,
/// then the removal of everything in `owned`, and last of the run directory
/// `dir`.
///
/// # Errors
///
/// Returns `result`'s failure, and beside it each of the clean-up's. A
/// removal that fails, or a record that cannot be written, fails a run
/// whose answers were all right.
fn end_smoke<R: Run, H: Run, W: Write>(
    mut run: Recorder<'_, R, H, W>,
    dir: &RunDir,
    owned: &Owned,
    result: Result<(), Failure>,
) -> Result<(), Failure> {
    run.diagnose(&result, owned);
    let result = finish(result, owned.remove(&mut run));
    let result = finish(result, state::remove_dir(&dir.root));
    run.close(result)
}

/// Steps 2 to 8 of the flow: the image, the containers, the servers and
/// the questions. `made` is the volume the run makes and `absent` the one
/// it never does, and `host` the host's boot id. What is created is in
/// `owned`, for the caller to remove.
///
/// # Errors
///
/// Returns the first failed step, check or answer.
fn smoke<R: Run, H: Run, W: Write>(
    run: &mut Recorder<'_, R, H, W>,
    definition: &Definition,
    arch: Arch,
    host: BootId,
    owned: &mut Owned,
    [made, absent]: &[String; 2],
) -> Result<(), Failure> {
    let image = install::install(run, definition, arch, host, owned)?;
    run.installed(definition, arch, &image);
    let cell = services::start_containers(run, owned, &definition.cell.cell, &image)?;
    services::start_databases(run, &cell)?;
    probe::databases_ready(run, &cell)?;
    services::start_file_servers(run, &cell)?;
    probe::file_servers_ready(run, &cell)?;
    probe::right_answers(run, &cell, made, absent)
}
