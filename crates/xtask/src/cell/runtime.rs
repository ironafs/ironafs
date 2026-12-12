// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The container engine the cell runs on, driven as a child process, and
//! kept from every registry credential on the host.

use std::ffi::{OsStr, OsString};
use std::fs;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Stdio};
use std::sync::Mutex;
use std::thread;

use super::Failure;
use crate::Command;

/// The environment variable that picks the engine: `docker` or `podman`.
pub(crate) const ENGINE_VARIABLE: &str = "IRONAFS_CELL_ENGINE";

/// How many lines of a failed step's error output are reported.
const DETAIL_LINES: usize = 20;

/// What is reported in place of a secret step's output.
const WITHHELD: &str = "(output withheld: secret step)";

/// The most bytes a step may print on either stream, unless it sets its
/// own [`Step::limit`].
pub(crate) const OUTPUT_LIMIT: usize = 16 << 20;

#[cfg(test)]
pub(super) mod tests;

/// A container engine with a Docker-compatible command line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Engine {
    Docker,
    Podman,
}

/// One engine invocation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Step {
    /// What the step does, as reported when it fails.
    pub(crate) name: &'static str,
    /// The arguments after the engine's program name.
    pub(crate) args: Vec<OsString>,
    /// Argument position and public role of an engine-supplied object ID.
    #[cfg(test)]
    pub(super) object_id_label: Option<(usize, &'static str)>,
    pub(crate) stdin: Option<Vec<u8>>,
    /// A step that handles key material: its output is never reported.
    pub(crate) secret: bool,
    /// The most bytes the step may print on each of its streams. At the
    /// first byte past it on either stream, killing the engine process is
    /// tried, whether or not it succeeds, and no more of that stream is
    /// kept. The step's result waits until the input writer and both
    /// stream readers end, which needs every holder of the engine's pipes
    /// to close them: a process the engine started that keeps one open
    /// keeps the step waiting. Then the step fails with
    /// [`Failure::OutputLimit`], unless waiting for the engine fails
    /// first, which is reported instead.
    pub(crate) limit: usize,
}

/// What a step returned.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Ran {
    pub(crate) success: bool,
    pub(crate) code: Option<i32>,
    pub(crate) stdout: Vec<u8>,
    pub(crate) stderr: Vec<u8>,
}

/// Runs steps; tests replace it with a fake.
pub(crate) trait Run {
    /// Runs one step to completion.
    ///
    /// # Errors
    ///
    /// Returns a failure if the step cannot be started, and
    /// [`Failure::OutputLimit`] if it prints more than its
    /// [`Step::limit`] on either stream; a step that runs and fails is a
    /// [`Ran`] without `success`.
    fn run(&mut self, step: &Step) -> Result<Ran, Failure>;

    /// Feeds a measurement stream to a bounded reader and discards the bytes.
    /// The reader returns false to stop the child. The caller retains its error,
    /// while this returns the child's status and captured stderr if available.
    #[cfg(test)]
    fn stream(
        &mut self,
        step: &Step,
        read: impl FnOnce(&mut dyn Read) -> bool + Send,
    ) -> Result<Ran, Failure> {
        let mut ran = self.run(step)?;
        let _ = read(&mut ran.stdout.as_slice());
        ran.stdout.clear();
        Ok(ran)
    }
}

impl Engine {
    /// Picks the engine: the one `env_override` names, otherwise Docker,
    /// then Podman, whichever `on_path` finds first.
    ///
    /// # Errors
    ///
    /// Returns [`Failure::EngineNotFound`] if the override names neither
    /// engine, or the engine wanted is not on `PATH`.
    pub(crate) fn choose(
        env_override: Option<&OsStr>,
        on_path: impl Fn(&str) -> bool,
    ) -> Result<Self, Failure> {
        let Some(value) = env_override else {
            return [Self::Docker, Self::Podman]
                .into_iter()
                .find(|engine| on_path(engine.program()))
                .ok_or(Failure::EngineNotFound("docker or podman on PATH"));
        };
        let (engine, wanted) = match value.to_str() {
            Some("docker") => (Self::Docker, "docker on PATH (IRONAFS_CELL_ENGINE)"),
            Some("podman") => (Self::Podman, "podman on PATH (IRONAFS_CELL_ENGINE)"),
            _ => {
                return Err(Failure::EngineNotFound(
                    "IRONAFS_CELL_ENGINE set to docker or podman",
                ));
            }
        };
        if on_path(engine.program()) {
            Ok(engine)
        } else {
            Err(Failure::EngineNotFound(wanted))
        }
    }

    /// The engine's program name.
    pub(crate) const fn program(self) -> &'static str {
        match self {
            Self::Docker => "docker",
            Self::Podman => "podman",
        }
    }
}

impl Step {
    /// A public step with no input.
    pub(crate) fn new<const N: usize>(name: &'static str, args: [&str; N]) -> Self {
        Self {
            name,
            args: args.into_iter().map(OsString::from).collect(),
            #[cfg(test)]
            object_id_label: None,
            stdin: None,
            secret: false,
            limit: OUTPUT_LIMIT,
        }
    }

    /// Pass the real ID to the engine and only its role to measurement evidence.
    #[cfg(test)]
    pub(super) fn with_object_id(mut self, id: &str, role: &'static str) -> Self {
        self.object_id_label = Some((self.args.len(), role));
        self.args.push(OsString::from(id));
        self
    }
}

/// The real engine, run with no registry credentials: every pull is
/// anonymous.
///
/// Docker reads credentials and credential helpers from the `config.json`
/// in `DOCKER_CONFIG`, and Podman from `REGISTRY_AUTH_FILE` (falling back
/// to Docker's file). Each step gets an empty directory and an empty
/// credential file instead, and `DOCKER_AUTH_CONFIG` is removed. `DOCKER_HOST`
/// is kept, so a rootless Podman or a remote engine socket still works.
#[derive(Debug)]
pub(crate) struct EngineRun {
    engine: Engine,
    config: PathBuf,
    auth: PathBuf,
}

impl EngineRun {
    /// Writes the empty configuration directory and credential file under
    /// `dir/engine/`.
    ///
    /// # Errors
    ///
    /// Returns [`Failure::Io`] if either cannot be written.
    pub(crate) fn new(engine: Engine, dir: &Path) -> Result<Self, Failure> {
        let config = dir.join("engine").join("docker-config");
        let auth = dir.join("engine").join("registry-auth.json");
        fs::create_dir_all(&config)
            .map_err(Failure::io("create the engine config directory", &config))?;
        fs::write(&auth, "{}").map_err(Failure::io(
            "write the empty registry credential file",
            &auth,
        ))?;
        Ok(Self {
            engine,
            config,
            auth,
        })
    }

    /// The engine command for `step`, with the credential isolation set.
    pub(crate) fn command(&self, step: &Step) -> Command {
        let mut command = Command::new(self.engine.program());
        command
            .args(&step.args)
            .env("DOCKER_CONFIG", &self.config)
            .env("REGISTRY_AUTH_FILE", &self.auth)
            .env_remove("DOCKER_AUTH_CONFIG");
        command
    }
}

impl EngineRun {
    fn spawn(&self, step: &Step) -> Result<Child, Failure> {
        let program = self.engine.program();
        self.command(step)
            .stdin(if step.stdin.is_some() {
                Stdio::piped()
            } else {
                Stdio::null()
            })
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|error| {
                if error.kind() == io::ErrorKind::NotFound {
                    Failure::EngineNotFound("docker or podman on PATH")
                } else {
                    Failure::io("start the container engine", Path::new(program))(error)
                }
            })
    }
}

impl Run for EngineRun {
    fn run(&mut self, step: &Step) -> Result<Ran, Failure> {
        collect(self.spawn(step)?, step, self.engine.program())
    }

    #[cfg(test)]
    fn stream(
        &mut self,
        step: &Step,
        read: impl FnOnce(&mut dyn Read) -> bool + Send,
    ) -> Result<Ran, Failure> {
        collect_with(
            self.spawn(step)?,
            step,
            self.engine.program(),
            |pipe, stop| {
                if !read(&mut pipe.ok_or(io::ErrorKind::BrokenPipe)?) {
                    stop();
                }
                Ok(Some(Vec::new()))
            },
        )
    }
}

/// Feeds a started engine `child` the input of `step` and reads both of
/// its output streams, each capped at the step's limit, then waits for
/// it. `program` names the engine in errors.
///
/// # Errors
///
/// Returns [`Failure::OutputLimit`] if either stream passes the step's
/// limit, and [`Failure::Io`] if a stream cannot be read or the child
/// waited for.
fn collect(child: Child, step: &Step, program: &str) -> Result<Ran, Failure> {
    collect_with(child, step, program, |pipe, stop| {
        read_capped(pipe, step.limit, stop)
    })
}

fn collect_with(
    mut child: Child,
    step: &Step,
    program: &str,
    read_stdout: impl FnOnce(
        Option<std::process::ChildStdout>,
        &dyn Fn(),
    ) -> io::Result<Option<Vec<u8>>>
    + Send,
) -> Result<Ran, Failure> {
    let pipe = child.stdin.take();
    let stdout = child.stdout.take();
    let stderr = child.stderr.take();
    let child = Mutex::new(child);
    // A stream past the step's limit tries to kill the engine process at
    // once, ignoring whether that succeeds, and no more of that stream is
    // held. All three threads are then joined, so any process still holding
    // one of the engine's pipes open delays the result until it closes it.
    let end = || {
        if let Ok(mut child) = child.lock() {
            let _ = child.kill();
        }
    };
    // The input and each output stream have their own thread, so a
    // step that fills one pipe before reading all its input cannot
    // deadlock.
    let (written, out, err) = thread::scope(|scope| {
        let writer = scope.spawn(|| match (pipe, step.stdin.as_deref()) {
            (Some(mut pipe), Some(input)) => pipe.write_all(input),
            _ => Ok(()),
        });
        let out = scope.spawn(|| read_stdout(stdout, &end));
        let err = scope.spawn(|| read_capped(stderr, step.limit, end));
        (writer.join(), out.join(), err.join())
    });
    let read = |joined: thread::Result<io::Result<Option<Vec<u8>>>>| match joined {
        Ok(Ok(read)) => within_limit(step, read),
        Ok(Err(error)) => Err(Failure::io(
            "read the container engine's output",
            Path::new(program),
        )(error)),
        Err(_) => Err(Failure::Io {
            operation: "read the container engine's output",
            path: PathBuf::from(program),
            error: "the reader thread panicked".to_owned(),
        }),
    };
    let (stdout, stderr) = (read(out), read(err));
    let status = child
        .into_inner()
        .map_err(|_| Failure::Io {
            operation: "wait for the container engine",
            path: PathBuf::from(program),
            error: "a reader thread panicked holding the engine".to_owned(),
        })?
        .wait()
        .map_err(Failure::io(
            "wait for the container engine",
            Path::new(program),
        ))?;
    let ran = Ran {
        success: status.success(),
        code: status.code(),
        stdout: stdout?,
        stderr: stderr?,
    };
    Ok(with_input(
        ran,
        match written {
            Ok(result) => result.map_err(|error| error.to_string()),
            Err(_) => Err("the writer thread panicked".to_owned()),
        },
    ))
}

/// Folds the result of writing a step's input into what the step returned.
/// A failed write fails the step, which keeps its own status and output, so
/// the engine's diagnostic is reported with the write failure after it.
pub(crate) fn with_input(mut ran: Ran, written: Result<(), String>) -> Ran {
    if let Err(error) = written {
        ran.success = false;
        ran.stderr
            .extend_from_slice(format!("write the step's input: {error}\n").as_bytes());
    }
    ran
}

/// Turns a failed step into [`Failure::Step`].
///
/// # Errors
///
/// Returns [`Failure::Step`] with the last lines of the step's error
/// output, or none of it for a secret step.
pub(crate) fn require_success(step: &Step, ran: &Ran) -> Result<(), Failure> {
    if ran.success {
        return Ok(());
    }
    let detail = if step.secret {
        WITHHELD.to_owned()
    } else {
        let stderr = String::from_utf8_lossy(&ran.stderr);
        let lines: Vec<&str> = stderr.lines().collect();
        let tail = lines
            .get(lines.len().saturating_sub(DETAIL_LINES)..)
            .unwrap_or_default();
        tail.join("\n")
    };
    Err(Failure::Step {
        name: step.name,
        code: ran.code,
        detail,
    })
}

/// Runs `step` and requires it to succeed; returns its standard output as
/// bytes, as the step printed them.
///
/// # Errors
///
/// Returns the failure to start the step, or [`Failure::Step`].
pub(crate) fn run_bytes(run: &mut impl Run, step: &Step) -> Result<Vec<u8>, Failure> {
    let ran = run.run(step)?;
    require_success(step, &ran)?;
    Ok(ran.stdout)
}

/// Runs `step` and requires it to succeed; returns its standard output,
/// read as text ([`run_bytes`]).
///
/// # Errors
///
/// As [`run_bytes`].
pub(crate) fn run_step(run: &mut impl Run, step: &Step) -> Result<String, Failure> {
    Ok(String::from_utf8_lossy(&run_bytes(run, step)?).into_owned())
}

/// Runs `step` and requires it to succeed with nothing on its error stream
/// and UTF-8 on its output; returns the output.
///
/// # Errors
///
/// Returns the failed step, [`Failure::Stderr`] with the first line of
/// any error output, or none of it for a secret step, and
/// [`Failure::UnexpectedOutput`] naming the line where output that is not
/// UTF-8 starts.
pub(crate) fn checked_output(run: &mut impl Run, step: &Step) -> Result<String, Failure> {
    let ran = run.run(step)?;
    require_success(step, &ran)?;
    if !ran.stderr.is_empty() {
        let line = if step.secret {
            WITHHELD.to_owned()
        } else {
            let stderr = String::from_utf8_lossy(&ran.stderr);
            stderr.lines().next().unwrap_or_default().to_owned()
        };
        return Err(Failure::Stderr {
            step: step.name,
            line,
        });
    }
    String::from_utf8(ran.stdout).map_err(|error| Failure::UnexpectedOutput {
        step: step.name,
        line: utf8_error_line(error.as_bytes(), error.utf8_error()),
    })
}

/// The 1-based line of `bytes` where text that is not UTF-8 starts, by
/// `error`, the error reading `bytes` as UTF-8 gave.
pub(crate) fn utf8_error_line(bytes: &[u8], error: std::str::Utf8Error) -> usize {
    bytes
        .get(..error.valid_up_to())
        .map_or(1, |valid| valid.split(|byte| *byte == b'\n').count())
}

/// One of `step`'s output streams, as [`read_capped`] read it at the
/// step's limit: `None`, a stream past the limit, fails the step with
/// [`Failure::OutputLimit`]. The engine runner and the test double both
/// decide by it.
///
/// # Errors
///
/// Returns [`Failure::OutputLimit`] for `None`.
pub(crate) fn within_limit(step: &Step, read: Option<Vec<u8>>) -> Result<Vec<u8>, Failure> {
    read.ok_or(Failure::OutputLimit {
        step: step.name,
        limit: step.limit,
    })
}

/// Reads `reader` to its end, keeping at most `limit` bytes: at the first
/// byte past the limit it calls `stop`, which ends the process writing
/// it, and returns `None`. An absent reader reads as empty.
///
/// # Errors
///
/// Returns the read's error.
pub(crate) fn read_capped(
    reader: Option<impl Read>,
    limit: usize,
    stop: impl FnOnce(),
) -> io::Result<Option<Vec<u8>>> {
    let Some(reader) = reader else {
        return Ok(Some(Vec::new()));
    };
    let mut bytes = Vec::new();
    let wanted = u64::try_from(limit).unwrap_or(u64::MAX).saturating_add(1);
    reader.take(wanted).read_to_end(&mut bytes)?;
    if bytes.len() > limit {
        stop();
        return Ok(None);
    }
    Ok(Some(bytes))
}
