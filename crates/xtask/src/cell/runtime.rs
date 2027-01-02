// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The container engine the cell runs on, driven as a child process, and
//! kept from every registry credential on the host.

use std::ffi::OsString;
use std::fs;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ExitStatus, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::thread;
use std::time::Duration;

use super::definition::is_word;
use super::machine::Entering;
use super::{Failure, is_plain};
use crate::Command;

/// The engine's program name: the cell uses Docker, on the local socket.
pub(super) const ENGINE: &str = "docker";

/// The environment variables that would choose another engine, another
/// configuration or another machine's engine (test cell specification,
/// section 3, check 4). A cell command refuses to start with one set.
pub(crate) const ENGINE_VARIABLES: [&str; 6] = [
    "DOCKER_HOST",
    "DOCKER_CONTEXT",
    "DOCKER_CONFIG",
    "DOCKER_TLS_VERIFY",
    "DOCKER_CERT_PATH",
    "IRONAFS_CELL_ENGINE",
];

/// The time a run's clean-up may take, all its steps together, whatever
/// the run itself used up.
pub(crate) const CLEAN_UP_LIMIT: Duration = Duration::from_mins(5);

/// The part of [`CLEAN_UP_LIMIT`] each of `objects` gets, so one removal
/// that hangs leaves the others their time.
pub(crate) fn clean_up_share(objects: usize) -> Duration {
    u32::try_from(objects)
        .ok()
        .and_then(|objects| CLEAN_UP_LIMIT.checked_div(objects))
        .unwrap_or_default()
}

/// How many lines of a failed step's error output are reported.
const DETAIL_LINES: usize = 20;

/// What is reported in place of a secret step's output.
pub(super) const WITHHELD: &str = "(output withheld: secret step)";

/// The most bytes a step may print on either stream, unless it sets its
/// own [`Step::limit`].
pub(crate) const OUTPUT_LIMIT: usize = 16 << 20;

#[cfg(test)]
pub(super) mod tests;

/// One invocation of the engine or of a tool of the host's.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Step {
    /// What the step does, as reported when it fails.
    pub(crate) name: &'static str,
    /// The arguments after the engine's program name; for a tool of the
    /// host's, the program first.
    pub(crate) args: Vec<OsString>,
    pub(crate) stdin: Option<Vec<u8>>,
    /// A step that handles key material: its output is never reported.
    pub(crate) secret: bool,
    /// The most bytes the step may print on each of its streams. At the
    /// first byte past it on either stream the process is killed and the
    /// step fails with [`Failure::OutputLimit`].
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
    /// Returns a failure if the step cannot be started,
    /// [`Failure::Deadline`] if the time limit ([`Run::allow`]) is over
    /// before the step ends or starts, and [`Failure::OutputLimit`] if it
    /// prints more than its [`Step::limit`] on either stream; a step that
    /// runs and fails is a [`Ran`] without `success`.
    fn run(&mut self, step: &Step) -> Result<Ran, Failure>;

    /// Starts a new time limit in place of the last: all the steps run
    /// from now on share `limit`.
    fn allow(&mut self, limit: Duration);
}

/// Refuses every one of [`ENGINE_VARIABLES`] that `is_set` finds set, to
/// whatever value, and then requires the engine where `on_path` looks.
///
/// # Errors
///
/// Returns [`Failure::EngineVariables`] naming each variable that is set,
/// never its value, and [`Failure::EngineNotFound`] if the engine is not
/// on `PATH`.
pub(crate) fn check_engine(
    is_set: impl Fn(&str) -> bool,
    on_path: impl Fn(&str) -> bool,
) -> Result<(), Failure> {
    let set: Vec<&str> = ENGINE_VARIABLES
        .into_iter()
        .filter(|name| is_set(name))
        .collect();
    if !set.is_empty() {
        return Err(Failure::EngineVariables(set));
    }
    if on_path(ENGINE) {
        Ok(())
    } else {
        Err(Failure::EngineNotFound("docker on PATH"))
    }
}

impl Step {
    /// A public step with no input.
    pub(crate) fn new<const N: usize>(name: &'static str, args: [&str; N]) -> Self {
        Self {
            name,
            args: args.into_iter().map(OsString::from).collect(),
            stdin: None,
            secret: false,
            limit: OUTPUT_LIMIT,
        }
    }
}

/// The real engine, run with no registry credentials: every pull is
/// anonymous.
///
/// Docker reads credentials and credential helpers from the `config.json`
/// in `DOCKER_CONFIG`; Podman, which a `docker` command may stand for,
/// reads them from `REGISTRY_AUTH_FILE` (falling back to Docker's file).
/// Each step gets an empty directory and an empty credential file instead,
/// and `DOCKER_AUTH_CONFIG` is removed.
#[derive(Debug)]
pub(crate) struct EngineRun {
    /// The steps' time limit, or why it did not start: then no step runs.
    countdown: io::Result<Countdown>,
    config: PathBuf,
    auth: PathBuf,
}

impl EngineRun {
    /// Writes the empty configuration directory and credential file under
    /// `dir/engine/`, and starts the steps' time limit, `limit`
    /// ([`Run::allow`]). Only [`enter`](super::machine::enter) starts an
    /// engine, on a machine that was checked.
    ///
    /// # Errors
    ///
    /// Returns [`Failure::Io`] if either cannot be written.
    pub(crate) fn new(_: &Entering, dir: &Path, limit: Duration) -> Result<Self, Failure> {
        let config = dir.join("engine").join("docker-config");
        let auth = dir.join("engine").join("registry-auth.json");
        fs::create_dir_all(&config)
            .map_err(Failure::io("create the engine config directory", &config))?;
        fs::write(&auth, "{}").map_err(Failure::io(
            "write the empty registry credential file",
            &auth,
        ))?;
        Ok(Self {
            countdown: Countdown::new(limit),
            config,
            auth,
        })
    }

    /// The engine command for `step`, with the credential isolation set.
    pub(crate) fn command(&self, step: &Step) -> Command {
        let mut command = Command::new(ENGINE);
        command
            .args(&step.args)
            .env("DOCKER_CONFIG", &self.config)
            .env("REGISTRY_AUTH_FILE", &self.auth)
            .env_remove("DOCKER_AUTH_CONFIG");
        command
    }
}

impl Run for EngineRun {
    fn run(&mut self, step: &Step) -> Result<Ran, Failure> {
        let countdown = self.countdown.as_ref().map_err(|error| Failure::Io {
            operation: "start the steps' time limit",
            path: ENGINE.into(),
            error: error.to_string(),
        })?;
        if countdown.over() {
            return Err(Failure::Deadline(step.name));
        }
        let child = spawn(&mut self.command(step), step).map_err(|error| {
            if error.kind() == io::ErrorKind::NotFound {
                Failure::EngineNotFound("docker on PATH")
            } else {
                Failure::io("start the container engine", Path::new(ENGINE))(error)
            }
        })?;
        collect(child, &engine_client(), step, countdown)
    }

    fn allow(&mut self, limit: Duration) {
        self.countdown = Countdown::new(limit);
    }
}

/// A program that runs a step as a child process, and what its failures
/// call it.
#[derive(Clone, Copy, Debug)]
pub(super) struct Program<'a> {
    pub(super) path: &'a Path,
    /// The operation reported when its output cannot be read.
    pub(super) read: &'static str,
    /// The operation reported when it cannot be waited for.
    pub(super) wait: &'static str,
    /// The operation reported when it cannot be killed.
    pub(super) end: &'static str,
}

/// The engine's client.
fn engine_client() -> Program<'static> {
    Program {
        path: Path::new(ENGINE),
        read: "read the container engine's output",
        wait: "wait for the container engine",
        end: "end the engine client, which may still run,",
    }
}

/// Starts `command` for `step`, with a pipe on each output stream, and one
/// for the input if the step has any, for [`collect`].
pub(super) fn spawn(command: &mut Command, step: &Step) -> io::Result<Child> {
    command
        .stdin(if step.stdin.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
}

/// Runs a prepared tool command with bounded capture and a deadline.
///
/// # Errors
///
/// Returns a failure if the child cannot be launched, read or waited for,
/// exceeds the output limit or outlasts the deadline.
pub(crate) fn capture(
    command: &mut Command,
    name: &'static str,
    limit: Duration,
) -> Result<Ran, Failure> {
    let program = Program {
        path: Path::new(name),
        read: "read tool output",
        wait: "wait for tool",
        end: "end tool",
    };
    let countdown =
        Countdown::new(limit).map_err(Failure::io("start tool deadline", program.path))?;
    let step = Step::new(name, []);
    let child = spawn(command, &step).map_err(Failure::io("start tool", program.path))?;
    collect(child, &program, &step, &countdown)
}

/// A time limit that runs out by itself. A thread waits for it, so no
/// clock is read (coding standards rule 7).
#[derive(Debug)]
pub(super) struct Countdown {
    over: Arc<AtomicBool>,
    /// Never sent on: dropped with the countdown, it ends the thread, if
    /// there is one.
    _running: mpsc::Sender<()>,
}

impl Countdown {
    /// Starts the time limit `limit`.
    ///
    /// # Errors
    ///
    /// Returns the error if the thread cannot be started.
    fn new(limit: Duration) -> io::Result<Self> {
        let over = Arc::new(AtomicBool::new(limit.is_zero()));
        let (running, stopped) = mpsc::channel::<()>();
        let ends = Arc::clone(&over);
        thread::Builder::new().spawn(move || {
            if stopped.recv_timeout(limit) == Err(RecvTimeoutError::Timeout) {
                ends.store(true, Ordering::Relaxed);
            }
        })?;
        Ok(Self {
            over,
            _running: running,
        })
    }

    /// A limit that never ends, for which no thread waits.
    pub(super) fn never() -> Self {
        Self {
            over: Arc::default(),
            _running: mpsc::channel().0,
        }
    }

    fn over(&self) -> bool {
        self.over.load(Ordering::Relaxed)
    }
}

/// How often a step that waits looks at its time limit.
const TICK: Duration = Duration::from_millis(10);

/// How long a step may wait before it looks at `countdown` again: once the
/// time is over, not at all, so only what is there already is taken.
fn next_wait(countdown: &Countdown) -> Duration {
    if countdown.over() {
        Duration::ZERO
    } else {
        TICK
    }
}

/// What one of a step's three pipes came to.
enum Part {
    Written(io::Result<()>),
    Out(io::Result<Option<Vec<u8>>>),
    Err(io::Result<Option<Vec<u8>>>),
}

/// Feeds a started `child`, which runs `program`, the input of `step` and
/// reads both of its output streams, each capped at the step's limit, then
/// waits for it. If that fails, or `countdown` is over first, it kills the
/// process and waits for nothing more: not for another process that still
/// holds one of the pipes open, whose thread is left behind.
///
/// # Errors
///
/// Returns [`Failure::Deadline`] if the time limit ends first,
/// [`Failure::OutputLimit`] if either stream passes the step's limit, and
/// [`Failure::Io`] if a pipe's thread cannot be started, a stream cannot be
/// read or the child cannot be waited for. If the child then cannot be
/// killed and is not shown to have ended, that is reported with it
/// ([`after_kill`]).
pub(super) fn collect(
    mut child: Child,
    program: &Program<'_>,
    step: &Step,
    countdown: &Countdown,
) -> Result<Ran, Failure> {
    finished(&mut child, program, step, countdown).map_err(|failure| {
        let killed = child.kill();
        // This collects the ended process, without waiting for it.
        after_kill(failure, program, killed, &child.try_wait())
    })
}

/// The failure to report for a step that ended with `failure`, once its
/// `program` was killed, with the result `killed`, and then `seen`: one
/// that could not be killed and is not shown to have ended is reported too.
fn after_kill(
    failure: Failure,
    program: &Program<'_>,
    killed: io::Result<()>,
    seen: &io::Result<Option<ExitStatus>>,
) -> Failure {
    match (killed, seen) {
        (Ok(()), _) | (Err(_), Ok(Some(_))) => failure,
        (Err(error), Ok(None) | Err(_)) => {
            failure.and_teardown(Failure::io(program.end, program.path)(error))
        }
    }
}

/// [`collect`], leaving the child as it is on a failure.
fn finished(
    child: &mut Child,
    program: &Program<'_>,
    step: &Step,
    countdown: &Countdown,
) -> Result<Ran, Failure> {
    let failed = |operation| Failure::io(operation, program.path);
    let refused = |error: io::Error| {
        let error = format!("a thread for one of its pipes did not start: {error}");
        failed(program.read)(io::Error::other(error))
    };
    // The input and each output stream have their own thread, so a step
    // that fills one pipe before reading all its input cannot deadlock.
    let (send, parts) = mpsc::channel();
    let limit = step.limit;
    let (pipe, input, done) = (child.stdin.take(), step.stdin.clone(), send.clone());
    let write = move || {
        let written = match (pipe, input) {
            (Some(mut pipe), Some(input)) => pipe.write_all(&input),
            _ => Ok(()),
        };
        done.send(Part::Written(written))
    };
    thread::Builder::new().spawn(write).map_err(refused)?;
    let (stdout, done) = (child.stdout.take(), send.clone());
    let read_out = move || done.send(Part::Out(read_capped(stdout, limit, || ())));
    thread::Builder::new().spawn(read_out).map_err(refused)?;
    let stderr = child.stderr.take();
    let read_err = move || send.send(Part::Err(read_capped(stderr, limit, || ())));
    thread::Builder::new().spawn(read_err).map_err(refused)?;

    let read = |read: io::Result<_>| {
        let read = read.map_err(failed(program.read))?;
        within_limit(step, read)
    };
    let (mut written, mut stdout, mut stderr) = (None, None, None);
    let (written, stdout, stderr) = loop {
        match parts.recv_timeout(next_wait(countdown)) {
            Ok(Part::Written(result)) => written = Some(result),
            Ok(Part::Out(result)) => stdout = Some(read(result)?),
            Ok(Part::Err(result)) => stderr = Some(read(result)?),
            Err(_) if countdown.over() => return Err(Failure::Deadline(step.name)),
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => {
                let error = io::Error::other("a thread on one of its pipes panicked");
                return Err(failed(program.read)(error));
            }
        }
        if let (Some(written), Some(stdout), Some(stderr)) =
            (&mut written, &mut stdout, &mut stderr)
        {
            break (
                std::mem::replace(written, Ok(())),
                std::mem::take(stdout),
                std::mem::take(stderr),
            );
        }
    };
    let status = loop {
        let status = child.try_wait().map_err(failed(program.wait))?;
        if let Some(status) = status {
            break status;
        }
        if countdown.over() {
            return Err(Failure::Deadline(step.name));
        }
        thread::sleep(TICK);
    };
    let ran = Ran {
        success: status.success(),
        code: status.code(),
        stdout,
        stderr,
    };
    Ok(with_input(ran, written.map_err(|error| error.to_string())))
}

/// Folds the result of writing a step's input into what the step returned.
/// A failed write fails the step, which keeps its own status and output, so
/// the program's diagnostic is reported with the write failure after it.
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
/// output, saying so if there were more, or none of it for a secret step.
pub(crate) fn require_success(step: &Step, ran: &Ran) -> Result<(), Failure> {
    if ran.success {
        return Ok(());
    }
    let detail = if step.secret {
        WITHHELD.to_owned()
    } else {
        let stderr = String::from_utf8_lossy(&ran.stderr);
        let lines: Vec<&str> = stderr.lines().collect();
        match lines.len().checked_sub(DETAIL_LINES) {
            None | Some(0) => lines.join("\n"),
            Some(cut) => format!(
                "(the last {DETAIL_LINES} of {} lines)\n{}",
                lines.len(),
                lines.get(cut..).unwrap_or_default().join("\n")
            ),
        }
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

/// Runs `step` and returns its output as [`checked`] does.
///
/// # Errors
///
/// Returns the failure to start the step, and as [`checked`].
pub(crate) fn checked_output(run: &mut impl Run, step: &Step) -> Result<String, Failure> {
    let ran = run.run(step)?;
    checked(step, ran)
}

/// Runs `step`, which prints one line of plain text, and returns the line.
///
/// # Errors
///
/// As [`checked_output`], and [`Failure::UnexpectedOutput`] for anything
/// else.
pub(super) fn one_line(run: &mut impl Run, step: &Step) -> Result<String, Failure> {
    checked_output(run, step)?
        .strip_suffix('\n')
        .filter(|line| is_word(line, is_plain))
        .map(str::to_owned)
        .ok_or(Failure::UnexpectedOutput {
            step: step.name,
            line: 1,
        })
}

/// Requires `step`, which returned `ran`, to have succeeded with nothing on
/// its error stream and UTF-8 on its output; returns the output.
///
/// # Errors
///
/// Returns the failed step, [`Failure::Stderr`] with the first line of
/// any error output, or none of it for a secret step, and
/// [`Failure::UnexpectedOutput`] naming the line where output that is not
/// UTF-8 starts.
pub(crate) fn checked(step: &Step, ran: Ran) -> Result<String, Failure> {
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
        line: line_at(error.as_bytes(), error.utf8_error().valid_up_to()),
    })
}

/// The 1-based line of `bytes` that the offset `at` is on.
pub(crate) fn line_at(bytes: &[u8], at: usize) -> usize {
    bytes
        .get(..at)
        .map_or(1, |before| before.split(|byte| *byte == b'\n').count())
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
