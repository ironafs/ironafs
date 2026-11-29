// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The shared transport of an isolated Cargo build's evidence: the internal
//! rustc wrapper's session and its records, the JSON lines Cargo writes,
//! and rustc's split and attached option forms. Each check that uses it
//! keeps its own policy: which records it takes, which message reasons it
//! allows, and what it concludes.

use std::ffi::{OsStr, OsString};
use std::fs::{self, File};
use std::io::{Read as _, Write as _};
use std::path::{Path, PathBuf};
use std::process;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::json::{self, Value};
use crate::{Command, Error};

#[cfg(test)]
mod tests;

/// Cargo passes this to the internal wrapper along with rustc's argv.
pub(crate) const SESSION_ENV: &str = "__IRONAFS_CAPTURE";
const SESSION_FILE: &str = "session";
const MAX_RECORD: usize = 256 * 1024;

/// The policy that records every invocation, with its working directory.
pub(crate) const EVERY: &str = "every";

/// The check a policy's refusals are reported under.
fn check_of(policy: &str) -> &'static str {
    if policy == EVERY {
        "check-fault"
    } else {
        "check-wipe"
    }
}

/// A refusal of `check`.
pub(crate) fn refusal_of(check: &'static str, problem: impl Into<String>) -> Error {
    Error::Rules {
        check,
        violations: vec![problem.into()],
    }
}

fn create_dir(path: &Path) -> Result<(), Error> {
    fs::create_dir(path).map_err(Error::path_io("create fresh capture directory", path))
}

/// One build's capture: a directory named `capture-<pid>-<n>` in a
/// directory named `build`, holding a session file (the compiler, the
/// policy and the target) and one record file per recorded invocation.
#[derive(Debug)]
pub(crate) struct Session {
    pub(crate) dir: PathBuf,
    pub(crate) rustc: PathBuf,
    pub(crate) policy: String,
    pub(crate) target: String,
}

impl Session {
    /// Creates a session in `build_dir`.
    ///
    /// # Errors
    ///
    /// Returns an error if the directory or the session file cannot be
    /// written, or the compiler's path is not UTF-8.
    pub(crate) fn create(
        build_dir: &Path,
        rustc: &Path,
        policy: &str,
        target: &str,
    ) -> Result<Self, Error> {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let number = NEXT.fetch_add(1, Ordering::Relaxed);
        let leaf = format!("capture-{}-{number}", process::id());
        let dir = build_dir.join(&leaf);
        create_dir(&dir)?;
        let compiler = rustc.to_str().ok_or(invalid_session())?;
        let fields = [compiler, policy, target];
        let path = dir.join(SESSION_FILE);
        fs::write(&path, fields.join("\0"))
            .map_err(Error::path_io("write capture session", &path))?;
        Ok(Self {
            dir,
            rustc: rustc.to_path_buf(),
            policy: policy.to_owned(),
            target: target.to_owned(),
        })
    }

    /// Opens the session the wrapper was handed. The policy's own checks
    /// of the place and the target are the caller's.
    ///
    /// # Errors
    ///
    /// Returns an error if `dir` is not a session this process's build
    /// created, or the environment does not name its compiler.
    pub(crate) fn open(dir: &Path) -> Result<Self, Error> {
        let leaf = dir
            .file_name()
            .and_then(OsStr::to_str)
            .ok_or(invalid_session())?;
        let (pid, number) = leaf
            .strip_prefix("capture-")
            .and_then(|leaf| leaf.split_once('-'))
            .ok_or(invalid_session())?;
        if pid.parse::<u32>().is_err()
            || number.parse::<u64>().is_err()
            || !dir.is_absolute()
            || dir.parent().and_then(Path::file_name) != Some(OsStr::new("build"))
            || fs::canonicalize(dir).as_deref().ok() != Some(dir)
        {
            return Err(invalid_session());
        }
        let record = read_record(&dir.join(SESSION_FILE))?;
        let mut fields = record.split('\0');
        let rustc = PathBuf::from(fields.next().ok_or(invalid_session())?);
        let policy = fields.next().ok_or(invalid_session())?;
        let target = fields.next().ok_or(invalid_session())?;
        if fields.next().is_some()
            || !rustc.is_absolute()
            || std::env::var_os("RUSTC").as_deref() != Some(rustc.as_os_str())
            || rustc.file_name()
                != Some(OsStr::new(&format!(
                    "rustc{}",
                    std::env::consts::EXE_SUFFIX
                )))
        {
            return Err(invalid_session());
        }
        Ok(Self {
            dir: dir.to_path_buf(),
            rustc,
            policy: policy.to_owned(),
            target: target.to_owned(),
        })
    }

    /// The session directory's own name, `capture-<pid>-<n>`.
    pub(crate) fn leaf(&self) -> &str {
        self.dir
            .file_name()
            .and_then(OsStr::to_str)
            .unwrap_or_default()
    }

    /// Records `argv` in a file of its own, which no later record can
    /// replace.
    ///
    /// # Errors
    ///
    /// Returns an error if an argument is not UTF-8, the record is too
    /// long, or it cannot be published.
    pub(crate) fn record(&self, argv: &[OsString]) -> Result<(), Error> {
        let words = argv
            .iter()
            .map(|word| {
                word.to_str()
                    .ok_or(Error::UnexpectedOutput("non-UTF-8 rustc argv"))
            })
            .collect::<Result<Vec<_>, _>>()?;
        let mut record = words.join("\0");
        record.push('\0');
        if record.len() > MAX_RECORD {
            return Err(refusal_of(
                check_of(&self.policy),
                "rustc argument vector exceeds the capture limit",
            ));
        }
        let path = self.dir.join(format!("{}.argv", process::id()));
        crate::files::write_staged(
            &self.dir,
            "capture-argv",
            |file| file.write_all(record.as_bytes()),
            |staged| fs::hard_link(staged, &path).map_err(Error::path_io("publish capture", &path)),
            |operation, path, error| Error::path_io(operation, path)(error),
        )
    }

    /// Every record, each as the words it was written with.
    ///
    /// # Errors
    ///
    /// Returns an error if the directory holds anything but the session
    /// and records, or a record cannot be read.
    pub(crate) fn records(&self) -> Result<Vec<Vec<String>>, Error> {
        let mut records = Vec::new();
        let action = "list capture";
        for entry in fs::read_dir(&self.dir).map_err(Error::path_io(action, &self.dir))? {
            let entry = entry.map_err(Error::path_io(action, &self.dir))?;
            let name = entry.file_name();
            if name == SESSION_FILE {
                continue;
            }
            if name
                .to_str()
                .and_then(|name| name.strip_suffix(".argv"))
                .and_then(|pid| pid.parse::<u32>().ok())
                .is_none()
                || !entry
                    .file_type()
                    .map_err(Error::path_io(action, &entry.path()))?
                    .is_file()
            {
                return Err(refusal_of(
                    check_of(&self.policy),
                    "unexpected file in the capture",
                ));
            }
            let bytes = read_record(&entry.path())?;
            let text = bytes
                .strip_suffix('\0')
                .ok_or(Error::UnexpectedOutput("capture argv record"))?;
            records.push(text.split('\0').map(str::to_owned).collect());
        }
        Ok(records)
    }
}

/// The error of a wrapper that was not handed a session its check made.
pub(crate) fn invalid_session() -> Error {
    Error::UnexpectedOutput("internal capture session")
}

fn read_record(path: &Path) -> Result<String, Error> {
    let metadata = fs::symlink_metadata(path).map_err(Error::path_io("stat capture", path))?;
    if !metadata.is_file() || metadata.len() > MAX_RECORD as u64 {
        return Err(Error::UnexpectedOutput("capture file type or size"));
    }
    let file = File::open(path).map_err(Error::path_io("open capture", path))?;
    let mut bytes = Vec::new();
    file.take((MAX_RECORD + 1) as u64)
        .read_to_end(&mut bytes)
        .map_err(Error::path_io("read capture", path))?;
    if bytes.len() > MAX_RECORD {
        return Err(Error::UnexpectedOutput("oversized capture"));
    }
    String::from_utf8(bytes).map_err(|_| Error::UnexpectedOutput("non-UTF-8 capture"))
}

/// The internal wrapper: forwards the compiler Cargo supplied, preserving
/// its status and streams, and records what the session's policy takes.
///
/// # Errors
///
/// Returns an error if the session is not one a check made, or Cargo did
/// not supply the session's compiler.
pub(crate) fn forward(
    dir: &Path,
    mut argv: impl Iterator<Item = OsString>,
    diagnostics: &mut impl std::io::Write,
) -> Result<i32, Error> {
    let session = Session::open(dir)?;
    let compiler = argv.next().ok_or(invalid_session())?;
    if Path::new(&compiler) != session.rustc || !Path::new(&compiler).is_absolute() {
        return Err(refusal_of(
            check_of(&session.policy),
            "Cargo did not supply the pinned rustc to the capture wrapper",
        ));
    }
    let argv: Vec<_> = argv.collect();
    if argv.is_empty() {
        return Err(invalid_session());
    }
    if session.policy == EVERY {
        return forward_every(&session, &compiler, &argv);
    }
    crate::wipe::capture::forward_stage(&session, &compiler, &argv, diagnostics)
}

/// Runs `compiler` with `argv`, returning its status as an exit code.
///
/// # Errors
///
/// Returns an error if the compiler cannot be started.
pub(crate) fn run_compiler(compiler: &OsStr, argv: &[OsString]) -> Result<Option<i32>, Error> {
    let status = Command::new(compiler)
        .args(argv)
        .env_remove(SESSION_ENV)
        .status()
        .map_err(Error::io("forward to pinned rustc"))?;
    Ok(Error::check_status("pinned rustc", status)
        .err()
        .map(|failed| failed.exit_code()))
}

/// The `EVERY` policy: each invocation, probe or compilation, host or
/// target, is recorded before it runs, its working directory first.
fn forward_every(session: &Session, compiler: &OsStr, argv: &[OsString]) -> Result<i32, Error> {
    let cwd = std::env::current_dir().map_err(Error::io("read the working directory"))?;
    let mut record = vec![cwd.into_os_string()];
    record.extend(argv.iter().cloned());
    session.record(&record)?;
    Ok(run_compiler(compiler, argv)?.unwrap_or(0))
}

/// One JSON line of a Cargo build, as the transport types it. The reasons
/// a caller allows, and where, are its own policy.
#[derive(Debug)]
pub(crate) enum Message {
    /// A `compiler-artifact`, whole.
    Artifact(Value),
    /// A `compiler-message`: its diagnostic's level, and the line whole.
    Compiler { level: Option<String>, line: Value },
    /// A `build-finished`, with its `success` if it is a boolean.
    Finished(Option<bool>),
    /// A `build-script-executed`, by its reason alone: its payload is not
    /// read.
    BuildScriptExecuted,
    /// Any other reason, or none.
    Other,
}

/// Every line of Cargo's JSON `stdout`, typed.
///
/// # Errors
///
/// Returns an error if the output is not UTF-8 or a line is not JSON.
pub(crate) fn messages(stdout: &[u8]) -> Result<Vec<Message>, Error> {
    let stdout =
        std::str::from_utf8(stdout).map_err(|_| Error::UnexpectedOutput("Cargo build messages"))?;
    let mut found = Vec::new();
    for line in stdout.lines() {
        let message =
            json::parse(line).map_err(|_| Error::UnexpectedOutput("Cargo build messages"))?;
        let reason = message.get("reason").and_then(Value::as_str);
        found.push(match reason {
            Some("build-finished") => Message::Finished(match message.get("success") {
                Some(Value::Bool(success)) => Some(*success),
                _ => None,
            }),
            Some("compiler-message") => Message::Compiler {
                level: message
                    .get("message")
                    .and_then(|message| message.get("level"))
                    .and_then(Value::as_str)
                    .map(str::to_owned),
                line: message,
            },
            Some("compiler-artifact") => Message::Artifact(message),
            Some("build-script-executed") => Message::BuildScriptExecuted,
            _ => Message::Other,
        });
    }
    Ok(found)
}

/// A rustc word as an option and its attached value: `--key=value`,
/// `-Cvalue` (and `-L`, `-A`, `-W`, `-D`, `-F`), or the word alone, whose
/// value, if it takes one, is the next word.
pub(crate) fn split_option(word: &str) -> (&str, Option<&str>) {
    if word.starts_with("--") {
        return word
            .split_once('=')
            .map_or((word, None), |(key, value)| (key, Some(value)));
    }
    for key in ["-C", "-L", "-A", "-W", "-D", "-F"] {
        if let Some(value) = word.strip_prefix(key) {
            return (key, (!value.is_empty()).then_some(value));
        }
    }
    (word, None)
}
