// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! What a cell run prints to the job log (test cell specification, section
//! 7): what it was made from, every step as it ends, and, after a failure
//! and before anything is removed, the containers' states and the ends of
//! the servers' logs. Text from the engine or a container is shown only
//! through [`EngineText`]. No environment is printed, and the cell has no
//! key.

use std::fmt::Write as _;
use std::io::{self, Write};
use std::path::Path;
use std::time::Duration;

use super::archive::{digest_of, pinned_base_image};
use super::definition::{Arch, Definition};
use super::owned::Owned;
use super::runtime::{
    Countdown, ENGINE, Program, Ran, Run, Step, WITHHELD, checked_output, collect, one_line, spawn,
};
use super::services::{DATABASE, FILE, within};
use super::{EngineText, Failure, finish};
use crate::Command;
use crate::files::read_if_exists;
use crate::workflows::is_oid;

#[cfg(test)]
pub(super) mod tests;

/// The time the diagnostics after a failure may take, all together. It is
/// neither the run's, which may be used up, nor the removal's.
pub(crate) const DIAGNOSTICS_LIMIT: Duration = Duration::from_mins(1);

/// The most bytes that [`LOGS`] may print to one stream, with room for the
/// ends of 32 logs: at most 16 KiB of each, and 1 KiB for the line with its
/// path and the line end after its text.
const LOGS_LIMIT: usize = 32 * ((16 + 1) << 10);

/// Prints the end of each log the servers and their `bosserver` wrote,
/// after a line that says so and gives its path, and a line end after each,
/// so that the next such line stands by itself. What is no regular file, or
/// is gone by then, is skipped. If a `tail` fails it goes on with the others
/// and ends with status 1.
pub(super) const LOGS: &str = r#"status=0
for log in /tmp/bosserver.console /var/log/openafs/*; do
    [ -f "$log" ] || continue
    printf 'at most the last 16 KiB of %s:\n' "$log"
    tail -c 16384 -- "$log" || status=1
    printf '\n'
done
exit "$status"
"#;

/// Runs a tool of the host's: a step's first argument is the program. The
/// host is trusted, so such a step has no time limit.
#[derive(Debug)]
pub(crate) struct HostRun;

impl Run for HostRun {
    fn run(&mut self, step: &Step) -> Result<Ran, Failure> {
        let mut args = step.args.iter();
        let path = args.next().map_or(Path::new(""), Path::new);
        let child = spawn(Command::new(path).args(args), step)
            .map_err(Failure::io("start the host's tool", path))?;
        let program = Program {
            path,
            read: "read the host tool's output",
            wait: "wait for the host's tool",
            end: "end the host's tool, which may still run,",
        };
        collect(child, &program, step, &Countdown::never())
    }

    /// Does nothing: no step here has a time limit.
    fn allow(&mut self, _limit: Duration) {}
}

/// The commit checked out in the tree at `root`, read from the files of its
/// repository. `git` is not run, since it would read its configuration.
/// Changes not committed are not seen.
///
/// # Errors
///
/// Returns [`Failure::Io`] if they give no commit, or if one of them is
/// there but cannot be read: what is read in place of a missing one may give
/// another commit.
fn source_revision(root: &Path) -> Result<String, Failure> {
    let operation = "read the source revision";
    let link = root.join(".git");
    let none = || Failure::io(operation, &link)(io::Error::other("it gives no commit"));
    let read = |path: &Path| {
        let text = read_if_exists(path, Failure::io(operation, path))?;
        // Only the line end goes: a name can end in a space.
        Ok(text.map(|text| text.trim_end_matches(['\r', '\n']).to_owned()))
    };
    // In a linked worktree `.git` is a file that names the directory, whose
    // branches are in the repository `commondir` names.
    let file = if link.is_dir() { None } else { read(&link)? };
    let dir = match file {
        Some(text) => {
            let dir = text.strip_prefix("gitdir: ").ok_or_else(none)?;
            root.join(dir)
        }
        None => link.clone(),
    };
    let common = match read(&dir.join("commondir"))? {
        Some(text) => dir.join(text),
        None => dir.clone(),
    };
    let head = read(&dir.join("HEAD"))?.ok_or_else(none)?;
    let revision = match head.strip_prefix("ref: ") {
        None => head,
        Some(branch) => {
            if let Some(commit) = read(&common.join(branch))? {
                commit
            } else {
                let packed = read(&common.join("packed-refs"))?.ok_or_else(none)?;
                let commit = packed.lines().find_map(|line| {
                    let (id, name) = line.split_once(' ')?;
                    (name == branch).then(|| id.to_owned())
                });
                commit.ok_or_else(none)?
            }
        }
    };
    Some(revision).filter(|id| is_oid(id)).ok_or_else(none)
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
        let digest = digest_of("pin file's digest", [], pins.as_bytes(), |step| {
            checked_output(&mut self.host, step)
        })?;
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

    /// Prints each pinned package for `arch`, which the install has checked
    /// in the committed image, and the id of that image.
    /// From here on every step is printed with its answer.
    pub(crate) fn installed(&mut self, definition: &Definition, arch: Arch, image: &str) {
        for pin in definition.packages_for(arch) {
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
    /// the run made and the ends of its servers' logs, within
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
        for (role, object) in owned.containers() {
            let container = match owned.id_of(self, object) {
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
            let state = Step::new("container's state", ["inspect", "-f", format, &container]);
            // Each result is printed as the step ends.
            let _ = self.run(&state);
            if [DATABASE, FILE].contains(&role) {
                let logs = Step {
                    limit: LOGS_LIMIT,
                    ..within("servers' logs", &container, ["sh", "-c", LOGS])
                };
                let _ = self.run(&logs);
            }
        }
    }

    /// Prints how the run ended and returns it: `result` and, beside it, the
    /// first part of the record that was lost, this last line included.
    ///
    /// # Errors
    ///
    /// Returns `result`'s failure and the record's.
    pub(crate) fn close(mut self, result: Result<(), Failure>) -> Result<(), Failure> {
        let lost = self.lost.take();
        let lost_before = lost.is_some();
        let result = finish(result, lost.map_or(Ok(()), Err));
        match &result {
            Ok(()) => self.print("passed: every answer was right and everything made is gone\n"),
            Err(failure) => self.print(&format!("failed: {failure}\n")),
        }
        if lost_before {
            result
        } else {
            finish(result, self.lost.map_or(Ok(()), Err))
        }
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
            let _ = writeln!(entry, "  {ENGINE} {}", EngineText(&args.join(" ")));
        }
        let (started, ended) = (EngineText(&started), EngineText(&ended));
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
