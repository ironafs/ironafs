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

/// The diagnostic wording for each capture policy.
#[derive(Debug)]
pub(crate) struct Words {
    check: &'static str,
    create_dir: &'static str,
    write_session: &'static str,
    staged: &'static str,
    publish: &'static str,
    list: &'static str,
    unexpected_file: &'static str,
    argv_record: &'static str,
    stat: &'static str,
    file_type: &'static str,
    open: &'static str,
    read: &'static str,
    oversized: &'static str,
    not_utf8: &'static str,
    invalid_session: &'static str,
    not_pinned: &'static str,
}

const WIPE_WORDS: Words = Words {
    check: "check-wipe",
    create_dir: "create fresh wipe directory",
    write_session: "write wipe capture session",
    staged: "wipe-argv",
    publish: "publish wipe capture",
    list: "list wipe capture",
    unexpected_file: "unexpected file in the wipe capture",
    argv_record: "wipe argv record",
    stat: "stat wipe capture",
    file_type: "wipe capture file type or size",
    open: "open wipe capture",
    read: "read wipe capture",
    oversized: "oversized wipe capture",
    not_utf8: "non-UTF-8 wipe capture",
    invalid_session: "internal wipe capture session",
    not_pinned: "Cargo did not supply the pinned rustc to the wipe wrapper",
};

const FAULT_WORDS: Words = Words {
    check: "check-fault",
    create_dir: "create fresh capture directory",
    write_session: "write capture session",
    staged: "capture-argv",
    publish: "publish capture",
    list: "list capture",
    unexpected_file: "unexpected file in the capture",
    argv_record: "capture argv record",
    stat: "stat capture",
    file_type: "capture file type or size",
    open: "open capture",
    read: "read capture",
    oversized: "oversized capture",
    not_utf8: "non-UTF-8 capture",
    invalid_session: "internal capture session",
    not_pinned: "Cargo did not supply the pinned rustc to the capture wrapper",
};

/// The words of `policy`.
fn words_of(policy: &str) -> &'static Words {
    if policy == EVERY {
        &FAULT_WORDS
    } else {
        &WIPE_WORDS
    }
}

/// Whether `policy` is the one a session at `dir` may hold: its words, by
/// value, are those of its place.
pub(crate) fn policy_fits_place(policy: &str, dir: &Path) -> bool {
    words_of(policy).check == words_at(dir).check
}

/// The words of the session at `dir`, before its policy is read: check-
/// fault's builds A, B and C hold theirs at `<A|B|C>/build/`, and any other
/// place is check-wipe's.
fn words_at(dir: &Path) -> &'static Words {
    let build = dir
        .parent()
        .and_then(Path::parent)
        .and_then(Path::file_name)
        .and_then(OsStr::to_str);
    if matches!(build, Some("A" | "B" | "C")) {
        &FAULT_WORDS
    } else {
        &WIPE_WORDS
    }
}

/// A refusal of `check`.
pub(crate) fn refusal_of(check: &'static str, problem: impl Into<String>) -> Error {
    Error::Rules {
        check,
        violations: vec![problem.into()],
    }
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
    words: &'static Words,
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
        let words = words_of(policy);
        fs::create_dir(&dir).map_err(Error::path_io(words.create_dir, &dir))?;
        let compiler = rustc
            .to_str()
            .ok_or(Error::UnexpectedOutput(words.invalid_session))?;
        let fields = [compiler, policy, target];
        let path = dir.join(SESSION_FILE);
        fs::write(&path, fields.join("\0")).map_err(Error::path_io(words.write_session, &path))?;
        Ok(Self {
            dir,
            rustc: rustc.to_path_buf(),
            policy: policy.to_owned(),
            target: target.to_owned(),
            words,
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
        let words = words_at(dir);
        let invalid_session = || Error::UnexpectedOutput(words.invalid_session);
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
        let record = read_record(&dir.join(SESSION_FILE), words)?;
        let mut fields = record.split('\0');
        let rustc = PathBuf::from(fields.next().ok_or(invalid_session())?);
        let policy = fields.next().ok_or(invalid_session())?;
        let target = fields.next().ok_or(invalid_session())?;
        if fields.next().is_some()
            || !policy_fits_place(policy, dir)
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
            words,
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
                self.words.check,
                "rustc argument vector exceeds the capture limit",
            ));
        }
        let path = self.dir.join(format!("{}.argv", process::id()));
        let publish = self.words.publish;
        crate::files::write_staged(
            &self.dir,
            self.words.staged,
            |file| file.write_all(record.as_bytes()),
            |staged| fs::hard_link(staged, &path).map_err(Error::path_io(publish, &path)),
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
        let action = self.words.list;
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
                return Err(refusal_of(self.words.check, self.words.unexpected_file));
            }
            let bytes = read_record(&entry.path(), self.words)?;
            let text = bytes
                .strip_suffix('\0')
                .ok_or(Error::UnexpectedOutput(self.words.argv_record))?;
            records.push(text.split('\0').map(str::to_owned).collect());
        }
        Ok(records)
    }
}

impl Session {
    /// The error of a wrapper that was not handed a session its check
    /// made, in this session's words.
    pub(crate) fn invalid(&self) -> Error {
        Error::UnexpectedOutput(self.words.invalid_session)
    }
}

fn read_record(path: &Path, words: &Words) -> Result<String, Error> {
    let metadata = fs::symlink_metadata(path).map_err(Error::path_io(words.stat, path))?;
    if !metadata.is_file() || metadata.len() > MAX_RECORD as u64 {
        return Err(Error::UnexpectedOutput(words.file_type));
    }
    let file = File::open(path).map_err(Error::path_io(words.open, path))?;
    let mut bytes = Vec::new();
    file.take((MAX_RECORD + 1) as u64)
        .read_to_end(&mut bytes)
        .map_err(Error::path_io(words.read, path))?;
    if bytes.len() > MAX_RECORD {
        return Err(Error::UnexpectedOutput(words.oversized));
    }
    String::from_utf8(bytes).map_err(|_| Error::UnexpectedOutput(words.not_utf8))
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
    let compiler = argv.next().ok_or_else(|| session.invalid())?;
    if Path::new(&compiler) != session.rustc || !Path::new(&compiler).is_absolute() {
        return Err(refusal_of(session.words.check, session.words.not_pinned));
    }
    let argv: Vec<_> = argv.collect();
    if argv.is_empty() {
        return Err(session.invalid());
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

/// One line of Cargo's JSON output, typed.
///
/// # Errors
///
/// Returns an error if the line is not JSON.
pub(crate) fn decode(line: &str) -> Result<Message, Error> {
    let message = json::parse(line).map_err(|_| Error::UnexpectedOutput("Cargo build messages"))?;
    let reason = message.get("reason").and_then(Value::as_str);
    Ok(match reason {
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
    })
}

/// The lines of Cargo's JSON `stdout`, each to be decoded in turn, so a
/// caller can stop at its first refusal before a later line is read.
///
/// # Errors
///
/// Returns an error if the output is not UTF-8.
pub(crate) fn lines(stdout: &[u8]) -> Result<std::str::Lines<'_>, Error> {
    std::str::from_utf8(stdout)
        .map(str::lines)
        .map_err(|_| Error::UnexpectedOutput("Cargo build messages"))
}

/// Every line of Cargo's JSON `stdout`, typed.
///
/// # Errors
///
/// Returns an error if the output is not UTF-8 or a line is not JSON.
pub(crate) fn messages(stdout: &[u8]) -> Result<Vec<Message>, Error> {
    lines(stdout)?.map(decode).collect()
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

/// Whether a rustc word names a response file, `@<path>`: neither reader
/// of recorded rustc argv expands one.
pub(crate) fn response_file(word: &str) -> bool {
    word.starts_with('@')
}

/// Whether a rustc word names an explicit output, `-o` or `-o<path>`.
pub(crate) fn explicit_output(word: &str) -> bool {
    word.starts_with("-o")
}
