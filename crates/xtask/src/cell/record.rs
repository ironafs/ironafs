// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! What a cell run prints to the job log (test cell specification, section
//! 7): what it was made from, every step as it ends, and, after a failure
//! and before anything is removed, the containers' states and the servers'
//! logs. Text from the engine or a container is shown only through
//! [`EngineText`]. No environment is printed, and the cell has no key.

use std::fmt::Write as _;
use std::fs;
use std::io::{self, Write};
use std::path::Path;
use std::process::Stdio;
use std::time::Duration;

use super::archive::{parse_sha256sum, pinned_base_image};
use super::definition::{Arch, Definition, is_word};
use super::owned::Owned;
use super::runtime::{Ran, Run, Step, WITHHELD, checked_output};
use super::services::{DATABASE, FILE, within};
use super::state::Kind;
use super::{EngineText, Failure, finish, is_plain};
use crate::Command;
use crate::workflows::is_oid;

#[cfg(test)]
pub(super) mod tests;

/// The time the diagnostics after a failure may take, all together. It is
/// neither the run's, which may be used up, nor the removal's.
pub(crate) const DIAGNOSTICS_LIMIT: Duration = Duration::from_mins(1);

/// The most bytes read of one container's logs: [`LOGS`] prints at most 16
/// KiB of each.
const LOGS_LIMIT: usize = 512 << 10;

/// Prints the end of each log the servers and their `bosserver` wrote,
/// after its path.
pub(super) const LOGS: &str = r#"for log in /tmp/bosserver.console /var/log/openafs/*; do
    [ -f "$log" ] || continue
    printf '%s:\n' "$log"
    tail -c 16384 -- "$log"
done
"#;

/// Runs a tool of the host's: a step's first argument is the program. The
/// host is trusted, so such a step has no limit.
#[derive(Debug)]
pub(crate) struct HostRun;

impl Run for HostRun {
    fn run(&mut self, step: &Step) -> Result<Ran, Failure> {
        let mut args = step.args.iter();
        let program = args.next().map_or(Path::new(""), Path::new);
        let failed = |operation| Failure::io(operation, program);
        let mut child = Command::new(program)
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(failed("start the host's tool"))?;
        let input = step.stdin.as_deref().unwrap_or_default();
        if let Some(mut pipe) = child.stdin.take() {
            pipe.write_all(input)
                .map_err(failed("write to the host's tool"))?;
        }
        let ended = child
            .wait_with_output()
            .map_err(failed("wait for the host's tool"))?;
        Ok(Ran {
            success: ended.status.success(),
            code: ended.status.code(),
            stdout: ended.stdout,
            stderr: ended.stderr,
        })
    }

    /// Does nothing: no step here has a limit.
    fn allow(&mut self, _limit: Duration) {}
}

/// The commit checked out in the tree at `root`, read from the files of its
/// repository. `git` is not run, since it would read its configuration.
/// Changes not committed are not seen.
///
/// # Errors
///
/// Returns [`Failure::Io`] if they give no commit, or if the branch's own
/// file is there but cannot be read: its packed commit may be an older one.
fn source_revision(root: &Path) -> Result<String, Failure> {
    let failed = |path: &Path, error| Failure::io("read the source revision", path)(error);
    let link = root.join(".git");
    let none = || failed(&link, io::Error::other("it gives no commit"));
    let read = |path: &Path| fs::read_to_string(path).ok();
    // In a linked worktree `.git` is a file that names the directory, whose
    // branches are in the repository `commondir` names.
    let dir = match read(&link) {
        Some(text) => {
            let dir = text.strip_prefix("gitdir: ").ok_or_else(none)?;
            root.join(dir.trim_end())
        }
        None => link.clone(),
    };
    let common = match read(&dir.join("commondir")) {
        Some(text) => dir.join(text.trim_end()),
        None => dir.clone(),
    };
    let head = read(&dir.join("HEAD")).ok_or_else(none)?;
    let revision = match head.trim_end().strip_prefix("ref: ") {
        None => head,
        Some(branch) => {
            let loose = common.join(branch);
            match fs::read_to_string(&loose) {
                Err(error) if error.kind() == io::ErrorKind::NotFound => {
                    let packed = read(&common.join("packed-refs")).ok_or_else(none)?;
                    let commit = packed.lines().find_map(|line| {
                        let (id, name) = line.split_once(' ')?;
                        (name == branch).then(|| id.to_owned())
                    });
                    commit.ok_or_else(none)?
                }
                result => result.map_err(|error| failed(&loose, error))?,
            }
        }
    };
    Some(revision.trim_end().to_owned())
        .filter(|id| is_oid(id))
        .ok_or_else(none)
}

/// Runs `step`, which prints one line of plain text, and returns the line.
///
/// # Errors
///
/// As [`checked_output`], and [`Failure::UnexpectedOutput`] for anything
/// else.
fn one_line(run: &mut impl Run, step: &Step) -> Result<String, Failure> {
    checked_output(run, step)?
        .strip_suffix('\n')
        .filter(|line| is_word(line, is_plain))
        .map(str::to_owned)
        .ok_or(Failure::UnexpectedOutput {
            step: step.name,
            line: 1,
        })
}

/// An engine that prints each step to `output` as it ends. It reads the
/// time, and what is recorded about the host, with `host`'s tools.
///
/// A record that cannot be written stops no step, so everything made is
/// still removed; [`Recorder::close`] then fails the run.
#[derive(Debug)]
pub(crate) struct Recorder<'a, R, H, W> {
    run: R,
    host: H,
    output: &'a mut W,
    /// Whether a step's arguments and output are printed too.
    answers: bool,
    /// The first entry that could not be written, or time not read.
    lost: Option<Failure>,
}

impl<'a, R: Run, H: Run, W: Write> Recorder<'a, R, H, W> {
    pub(crate) const fn new(run: R, host: H, output: &'a mut W) -> Self {
        Self {
            run,
            host,
            output,
            answers: false,
            lost: None,
        }
    }

    /// Prints `entry`, whose lines end with a line end, at once.
    fn print(&mut self, entry: &str) {
        let written = self
            .output
            .write_all(entry.as_bytes())
            .and_then(|()| self.output.flush());
        if let Err(error) = written {
            let path = Path::new("standard output");
            self.lost
                .get_or_insert_with(|| Failure::io("write the run's record", path)(error));
        }
    }

    /// Prints the entry `name`, with `value`.
    fn note(&mut self, name: &str, value: &str) {
        self.print(&format!("{name}: {}\n", EngineText(value)));
    }

    /// The host's time, in UTC.
    fn time(&mut self) -> String {
        let step = Step::new("time", ["date", "-u", "+%Y-%m-%dT%H:%M:%S.%3NZ"]);
        one_line(&mut self.host, &step).unwrap_or_else(|failure| {
            self.lost.get_or_insert(failure);
            "a time that could not be read".to_owned()
        })
    }

    /// Prints what the run is made from and on: `pins` is the pin file's
    /// text, `definition` what it says, `root` the workspace's root, and
    /// `engine` the engine's version.
    ///
    /// # Errors
    ///
    /// Returns the first of these that cannot be told, but for the date
    /// ([`Recorder::close`]): [`Failure::Io`] for a tree whose commit
    /// cannot be read, and [`Failure::Definition`] if `arch` has no
    /// platform pin.
    pub(crate) fn describe(
        &mut self,
        root: &Path,
        pins: &str,
        definition: &Definition,
        arch: Arch,
        engine: &str,
    ) -> Result<(), Failure> {
        let date = self.time();
        self.note("date", &date);
        let revision = source_revision(root)?;
        self.note("source revision", &revision);
        // The bytes the run was read from, not the file read again.
        let digest = Step {
            stdin: Some(pins.into()),
            ..Step::new("pin file's digest", ["sha256sum"])
        };
        let shown = checked_output(&mut self.host, &digest)?;
        let digest = parse_sha256sum(digest.name, &shown)?;
        self.note("pin file's sha256", &digest.to_string());
        self.note("base image", &pinned_base_image(definition, arch)?);
        self.note("snapshot", &definition.snapshot.timestamp);
        let format = "{{.OperatingSystem}}, kernel {{.KernelVersion}}, {{.Architecture}}";
        let machine = Step::new("machine", ["info", "--format", format]);
        let shown = one_line(&mut self.run, &machine)?;
        self.note(machine.name, &shown);
        self.note("engine version", engine);
        Ok(())
    }

    /// Prints the packages the install added to the base image, which it
    /// has compared with `arch`'s pins, and the id of the image it made.
    /// From here on every step is printed with its answer.
    pub(crate) fn installed(&mut self, definition: &Definition, arch: Arch, image: &str) {
        for pin in definition.packages.iter().filter(|pin| pin.arch == arch) {
            let (name, version, arch) = (&pin.name, &pin.version, pin.deb_arch());
            self.note(
                "package",
                &format!("{name} {version} {arch} sha256:{}", pin.sha256),
            );
        }
        self.note("image", image);
        self.answers = true;
    }

    /// If `result` is a failure, or a part of the record is already lost,
    /// prints that failure, then the state and exit code of each container
    /// the run made and the logs of its servers, within
    /// [`DIAGNOSTICS_LIMIT`]. A container whose creation returned no id is
    /// looked for by its name and must carry the run's label. What cannot be
    /// read is printed as such and hides nothing else. Call it before
    /// anything is removed.
    pub(crate) fn diagnose(&mut self, result: &Result<(), Failure>, owned: &Owned) {
        // A lost part stays in `lost`, for `close` to return.
        let Some(failure) = result.as_ref().err().or(self.lost.as_ref()) else {
            return;
        };
        let stopped = format!("stopped, before the clean-up: {failure}\n");
        self.print(&stopped);
        self.answers = true;
        self.allow(DIAGNOSTICS_LIMIT);
        for (role, id) in owned.containers() {
            let found = match id {
                Some(id) => Ok(Some(id.to_owned())),
                None => owned.find(self, Kind::Container, &owned.name(role)),
            };
            let container = match &found {
                Ok(Some(container)) => container,
                Ok(None) => continue,
                Err(failure) => {
                    self.print(&format!(
                        "no diagnostics of the {role} container: {failure}\n"
                    ));
                    continue;
                }
            };
            let format = "{{.State.Status}} {{.State.ExitCode}}";
            let state = Step::new("container's state", ["inspect", "-f", format, container]);
            // Each result is printed as the step ends.
            let _ = self.run(&state);
            if [DATABASE, FILE].contains(&role) {
                let logs = Step {
                    limit: LOGS_LIMIT,
                    ..within("servers' logs", container, ["sh", "-c", LOGS])
                };
                let _ = self.run(&logs);
            }
        }
    }

    /// Prints how the run ended and returns it: `result` and, beside it, the
    /// first part of the record that was lost. A run that ended well fails
    /// if that last line is lost.
    ///
    /// # Errors
    ///
    /// Returns `result`'s failure and the record's.
    pub(crate) fn close(mut self, result: Result<(), Failure>) -> Result<(), Failure> {
        let result = finish(result, self.lost.take().map_or(Ok(()), Err));
        match &result {
            Ok(()) => self.print("passed: every answer was right and everything made is gone\n"),
            Err(failure) => self.print(&format!("failed: {failure}\n")),
        }
        result.and(self.lost.map_or(Ok(()), Err))
    }
}

/// Adds `stream`, one of a step's output streams called `name`, to `entry`,
/// each line as [`EngineText`] shows it.
fn add_stream(entry: &mut String, name: &str, stream: &[u8]) {
    if stream.is_empty() {
        let _ = writeln!(entry, "  {name}: empty");
        return;
    }
    let _ = writeln!(entry, "  {name}:");
    for line in String::from_utf8_lossy(stream).split_terminator('\n') {
        let _ = writeln!(entry, "  | {}", EngineText(line));
    }
}

impl<R: Run, H: Run, W: Write> Run for Recorder<'_, R, H, W> {
    fn run(&mut self, step: &Step) -> Result<Ran, Failure> {
        let started = self.time();
        let result = self.run.run(step);
        let ended = self.time();
        let mut entry = format!("step {}\n", step.name);
        // Writing to a string cannot fail.
        if self.answers && !step.secret {
            let args: Vec<String> = step
                .args
                .iter()
                .map(|arg| format!("{:?}", arg.display()))
                .collect();
            let _ = writeln!(entry, "  docker {}", EngineText(&args.join(" ")));
        }
        let _ = write!(entry, "  {started} to {ended}: ");
        let _ = match &result {
            Ok(Ran {
                code: Some(code), ..
            }) => writeln!(entry, "exit {code}"),
            Ok(_) => writeln!(entry, "ended by a signal"),
            Err(failure) => writeln!(entry, "{failure}"),
        };
        if let (true, Ok(ran)) = (self.answers, &result) {
            if step.secret {
                let _ = writeln!(entry, "  {WITHHELD}");
            } else {
                add_stream(&mut entry, "output", &ran.stdout);
                add_stream(&mut entry, "error output", &ran.stderr);
            }
        }
        self.print(&entry);
        result
    }

    fn allow(&mut self, limit: Duration) {
        self.run.allow(limit);
    }
}
