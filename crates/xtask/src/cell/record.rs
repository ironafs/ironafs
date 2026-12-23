// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! What a cell run prints to the job log (test cell specification, section
//! 7): what it was made from, every step as it ends, and, after a failure
//! and before anything is removed, the containers' states and the servers'
//! logs. Text from the engine or a container is shown only through
//! [`EngineText`]. No environment is printed, and the cell has no key.

use std::fmt::Write as _;
use std::fs;
use std::io::Write;
use std::path::Path;
use std::process::Stdio;
use std::time::Duration;

use super::definition::{Arch, Definition, Digest, is_word};
use super::owned::Owned;
use super::runtime::{Ran, Run, Step, WITHHELD, checked_output, with_input, within_limit};
use super::services::{DATABASE, FILE, within};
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
/// host is trusted, so such a step has no time limit.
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
        let written = match child.stdin.take() {
            Some(mut pipe) => pipe.write_all(input),
            None => Ok(()),
        };
        let ended = child
            .wait_with_output()
            .map_err(failed("wait for the host's tool"))?;
        let kept = |stream: Vec<u8>| {
            within_limit(step, Some(stream).filter(|bytes| bytes.len() <= step.limit))
        };
        let ran = Ran {
            success: ended.status.success(),
            code: ended.status.code(),
            stdout: kept(ended.stdout)?,
            stderr: kept(ended.stderr)?,
        };
        Ok(with_input(ran, written.map_err(|error| error.to_string())))
    }

    /// Does nothing: no step here has a time limit.
    fn allow(&mut self, _limit: Duration) {}
}

/// The commit checked out in the tree at `root`, read from the files of its
/// repository, or `None` if they do not give one. `git` is not run, since
/// it would read its configuration. Changes not committed are not seen.
fn source_revision(root: &Path) -> Option<String> {
    let read = |path: &Path| fs::read_to_string(path).ok();
    let link = root.join(".git");
    // In a linked worktree `.git` is a file that names the directory, whose
    // branches are in the repository `commondir` names.
    let dir = match read(&link) {
        Some(text) => root.join(text.strip_prefix("gitdir: ")?.trim_end()),
        None => link,
    };
    let common = match read(&dir.join("commondir")) {
        Some(text) => dir.join(text.trim_end()),
        None => dir.clone(),
    };
    let head = read(&dir.join("HEAD"))?;
    let revision = match head.trim_end().strip_prefix("ref: ") {
        None => head,
        Some(branch) => read(&common.join(branch)).or_else(|| {
            read(&common.join("packed-refs"))?.lines().find_map(|line| {
                let (id, name) = line.split_once(' ')?;
                (name == branch).then(|| id.to_owned())
            })
        })?,
    };
    Some(revision.trim_end().to_owned()).filter(|id| is_oid(id))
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

    /// Prints what the run is made from and on, a tree without a commit to
    /// read included: `pins` is the pin file's
    /// text, `definition` what it says, and `root` the workspace's root.
    ///
    /// # Errors
    ///
    /// Returns the first other of these that cannot be told.
    pub(crate) fn describe(
        &mut self,
        root: &Path,
        pins: &str,
        definition: &Definition,
        arch: Arch,
    ) -> Result<(), Failure> {
        let date = self.time();
        self.note("date", &date);
        let revision = source_revision(root);
        let revision = revision.as_deref().unwrap_or("none can be read here");
        self.note("source revision", revision);
        // The bytes the run was read from, not the file read again.
        let digest = Step {
            stdin: Some(pins.into()),
            ..Step::new("pin file's digest", ["sha256sum"])
        };
        let digest = one_line(&mut self.host, &digest)?
            .strip_suffix("  -")
            .and_then(Digest::parse_hex)
            .ok_or(Failure::UnexpectedOutput {
                step: digest.name,
                line: 1,
            })?;
        self.note("pin file's sha256", &digest.to_string());
        for (_, digest) in definition
            .image
            .platforms
            .iter()
            .filter(|(pinned, _)| *pinned == arch)
        {
            let image = format!("{}@sha256:{digest}", definition.image.repository);
            self.note("base image", &image);
        }
        self.note("snapshot", &definition.snapshot.timestamp);
        for (name, args) in [
            (
                "machine",
                [
                    "info",
                    "--format",
                    "{{.OperatingSystem}}, kernel {{.KernelVersion}}, {{.Architecture}}",
                ],
            ),
            (
                "engine version",
                [
                    "version",
                    "--format",
                    "client {{.Client.Version}}, server {{.Server.Version}}",
                ],
            ),
        ] {
            let shown = one_line(&mut self.run, &Step::new(name, args))?;
            self.note(name, &shown);
        }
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

    /// Prints `failure`, then the state and exit code of each container the
    /// run made and the logs of its servers, within
    /// [`DIAGNOSTICS_LIMIT`]. What cannot be read is printed as such and
    /// hides nothing else. Call it before anything is removed.
    pub(crate) fn diagnose(&mut self, failure: &Failure, owned: &Owned) {
        self.print(&format!("stopped, before the clean-up: {failure}\n"));
        self.answers = true;
        self.allow(DIAGNOSTICS_LIMIT);
        for (role, container) in owned.containers() {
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

    /// Prints how the run ended and returns it: `result`, or, beside it,
    /// the first part of the record that was lost.
    ///
    /// # Errors
    ///
    /// Returns `result`'s failure and the record's.
    pub(crate) fn close(mut self, result: Result<(), Failure>) -> Result<(), Failure> {
        match &result {
            Ok(()) => self.print("passed: every answer was right and everything made is gone\n"),
            Err(failure) => self.print(&format!("failed: {failure}\n")),
        }
        finish(result, self.lost.map_or(Ok(()), Err))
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
