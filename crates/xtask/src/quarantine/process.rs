// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Deadline and byte limits for the fixed Git subprocesses.

use std::io::{self, Read, Write};
use std::process::{Child, Stdio};
use std::sync::mpsc::{self, Sender};
use std::thread;
use std::time::{Duration, Instant};

use crate::{Command, Error, cell::read_capped, intake::Clock};

use super::refusal;

const DEADLINE: Duration = Duration::from_secs(10);
const POLL: Duration = Duration::from_millis(5);
const STDERR_LIMIT: usize = 16 * 1024;

enum Finished {
    Stdout(Vec<u8>),
    Stderr,
    Stdin(io::Result<()>),
}

/// System clock adapter for the xtask process deadline.
#[expect(
    clippy::disallowed_methods,
    reason = "rule 7: system clock adapter for the xtask process deadline"
)]
fn clock() -> Instant {
    Instant::now()
}

pub(super) fn run(
    command: &mut Command,
    operation: &'static str,
    input: Option<Vec<u8>>,
    stdout_cap: usize,
    attempt: Option<&Clock>,
) -> Result<Vec<u8>, Error> {
    let started = clock();
    run_bounded(command, operation, input, stdout_cap, attempt, || {
        clock().saturating_duration_since(started)
    })
}

pub(super) fn run_bounded(
    command: &mut Command,
    operation: &'static str,
    input: Option<Vec<u8>>,
    stdout_cap: usize,
    attempt: Option<&Clock>,
    elapsed: impl Fn() -> Duration,
) -> Result<Vec<u8>, Error> {
    run_until(command, operation, input, stdout_cap, || {
        remaining(elapsed(), attempt)
    })
}

pub(super) fn remaining(elapsed: Duration, attempt: Option<&Clock>) -> Duration {
    let child = DEADLINE.saturating_sub(elapsed);
    attempt.map_or(child, |attempt| child.min(attempt.remaining()))
}

pub(super) fn run_until(
    command: &mut Command,
    operation: &'static str,
    input: Option<Vec<u8>>,
    stdout_cap: usize,
    remaining: impl Fn() -> Duration,
) -> Result<Vec<u8>, Error> {
    if remaining().is_zero() {
        return Err(refusal("git operation exceeded its wall time limit"));
    }
    let mut child = command
        .stdin(if input.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(Error::io(operation))?;
    let result = collect(&mut child, operation, input, stdout_cap, remaining);
    if result.is_err() {
        if child.kill().is_ok() {
            child.wait().map_err(Error::io("reap quarantine git"))?;
        } else {
            let _ = child.try_wait();
        }
    }
    result
}

/// Drains both pipes while feeding input. Only the collector waits on the
/// child; it never joins a thread blocked on an I/O handle.
fn collect(
    child: &mut Child,
    operation: &'static str,
    input: Option<Vec<u8>>,
    stdout_cap: usize,
    remaining: impl Fn() -> Duration,
) -> Result<Vec<u8>, Error> {
    let (sender, receiver) = mpsc::channel();
    read(
        sender.clone(),
        child.stdout.take(),
        stdout_cap,
        Finished::Stdout,
        "git stdout exceeds the byte limit",
    )?;
    read(
        sender.clone(),
        child.stderr.take(),
        STDERR_LIMIT,
        |_| Finished::Stderr,
        "git stderr exceeds the byte limit",
    )?;
    let mut written = Some(Ok(()));
    if let Some(input) = input {
        written = None;
        let mut pipe = child
            .stdin
            .take()
            .ok_or(Error::UnexpectedOutput("git stdin"))?;
        thread::Builder::new()
            .spawn(move || {
                let result = pipe.write_all(&input);
                drop(pipe);
                let _ = sender.send(Ok(Finished::Stdin(result)));
            })
            .map_err(Error::io("start git stdin writer"))?;
    }
    let mut stdout = None;
    let mut stderr_read = false;
    loop {
        let left = remaining();
        if left.is_zero() {
            return Err(refusal("git operation exceeded its wall time limit"));
        }
        for result in receiver.try_iter() {
            match result? {
                Finished::Stdout(bytes) => stdout = Some(bytes),
                Finished::Stderr => stderr_read = true,
                Finished::Stdin(result) => written = Some(result),
            }
        }
        if stderr_read
            && stdout.is_some()
            && written.is_some()
            && let Some(status) = child
                .try_wait()
                .map_err(Error::io("wait for quarantine git"))?
        {
            Error::check_status(operation, status)?;
            if let Some(result) = written {
                result.map_err(Error::io("write quarantine git stdin"))?;
            }
            return stdout.ok_or(Error::UnexpectedOutput(operation));
        }
        thread::sleep(left.min(POLL));
    }
}

fn read(
    sender: Sender<Result<Finished, Error>>,
    pipe: Option<impl Read + Send + 'static>,
    cap: usize,
    finish: impl FnOnce(Vec<u8>) -> Finished + Send + 'static,
    excess: &'static str,
) -> Result<(), Error> {
    let pipe = pipe.ok_or(Error::UnexpectedOutput("git output pipe"))?;
    thread::Builder::new()
        .spawn(move || {
            let result = read_capped(Some(pipe), cap, || ())
                .map_err(Error::io("read quarantine git output"))
                .and_then(|bytes| bytes.map(finish).ok_or_else(|| refusal(excess)));
            // The receiver may already have refused this operation.
            let _ = sender.send(result);
        })
        .map_err(Error::io("start git output reader"))?;
    Ok(())
}
