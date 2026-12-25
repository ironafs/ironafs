// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! No test is ever retried (coding standards rule 15).
//!
//! nextest takes a retry count from a profile, a per-test override, its
//! command line and an environment variable. The check reads:
//!
//! - `.config/nextest.toml`, whose `retries` keys may only say
//!   `retries = 0`, each on a line of its own;
//! - every file under `.github/`, every cargo configuration file, and every
//!   file of the xtask package, since `cargo xtask check` runs nextest.
//!   There the retry option must have 0 after it in one of a few exact
//!   forms (`zero_follows`), and the options and variables that name
//!   another nextest configuration, or set retries, may not appear.
//!
//! The check opens the first by its name. Git lists the others: the tracked
//! ones, and the untracked ones it does not ignore. Each is read as it is
//! in the working tree. A symbolic link is refused, both as one of these
//! files and in place of `.github`, `crates/xtask` or a `.cargo`, and so is
//! a cargo configuration that includes another. If a file cannot be read,
//! or there is none below `.github` or the xtask package, the check has no
//! result, unless another file shows a violation.
//!
//! In `.config/nextest.toml` only keys count, not comments. The files git
//! lists are matched as text, comments included, so a harmless spelling
//! there can be refused; the message says what to write. The check
//! cannot see a name that a command puts together from parts or spells with
//! escapes, or that a UTF-16 file without a byte order mark holds. None of
//! those commands is run, so code that changes or drops an accepted 0
//! before nextest gets it goes unnoticed, and so does anything that runs
//! nextest again after a failure, such as a loop or a workflow action. Nor
//! does it read:
//!
//! - a file that git ignores, or a repository nested in this one;
//! - the nextest configuration of another workspace in this repository,
//!   such as `fuzz/`;
//! - a cargo configuration that only `CARGO_HOME` or cargo's
//!   `--config <file>` names: the check does not follow either to find more
//!   input. A file they name still gets the ordinary text scan if it is one
//!   of the files selected for that scan;
//! - a script elsewhere that a command runs, or Rust code from outside the
//!   xtask package that is built into it;
//! - settings outside the repository.

mod self_test;

use std::io::Write;
use std::iter;
use std::path::Path;

use crate::bans::Violation;
use crate::bans::cargo_env::{self, keys, numbered};
use crate::cell::line_at;
use crate::{Error, pure, repository};

#[cfg(test)]
mod tests;

const CHECK: &str = "check-retries";

/// Relative to the repository root: nextest's configuration, GitHub's
/// directory and the xtask package.
const PROFILES: &str = ".config/nextest.toml";
const GITHUB: &str = ".github";
const XTASK: &str = "crates/xtask";

/// nextest's retry option, and the variables and options that set retries
/// or name another configuration, each in two parts because the check reads
/// this file too.
const OPTION: &str = concat!("--", "retries");
const REFUSED: [&str; 4] = [
    concat!("NEXTEST_", "RETRIES"),
    concat!("NEXTEST_", "CONFIG_FILE"),
    concat!("--", "config-file"),
    concat!("--", "tool-config-file"),
];

/// Each line of a nextest configuration that names a `retries` key and is
/// not `retries = 0`, whichever table holds it: a table header or a dotted
/// key is a retry policy. A line the reader cannot decode is refused, as it
/// could hold such a key.
fn profile_violations(text: &str) -> Vec<String> {
    let mut found = Vec::new();
    for (number, line, tokens) in numbered(text) {
        let Some(tokens) = tokens else {
            found.push(format!(
                "{PROFILES}:{number}: cannot read this line, so it could set retries"
            ));
            continue;
        };
        // The line's own text, since a token does not say whether it was
        // quoted, and "0" is a string.
        let plain_zero = line
            .split('#')
            .next()
            .and_then(|code| code.split_once('='))
            .is_some_and(|(key, value)| key.trim() == "retries" && value.trim() == "0");
        if keys(&tokens).contains(&"retries") && !plain_zero {
            found.push(format!(
                "{PROFILES}:{number}: expected `retries = 0` on its own line, found `{}`",
                line.trim()
            ));
        }
    }
    found
}

/// Whether the retry option between `before` and `rest` has 0 in one of the
/// accepted forms: ` 0` or `=0`, then white space or the end of the text,
/// or, with the option a whole string of a list, `"0"` as the next string,
/// then `,` or `]`.
fn zero_follows(before: &str, rest: &str) -> bool {
    if let Some(after) = rest.strip_prefix([' ', '=']) {
        return after.strip_prefix('0').is_some_and(|end| {
            end.is_empty() || end.starts_with(|c: char| c.is_ascii_whitespace())
        });
    }
    before
        .ends_with('"')
        .then_some(rest)
        .and_then(|rest| rest.strip_prefix("\","))
        .and_then(|next| next.trim_ascii_start().strip_prefix("\"0\""))
        .is_some_and(|end| end.trim_ascii_start().starts_with([',', ']']))
}

/// Each use of the retry option in the text of `file` that is not one of
/// the accepted forms of 0, and each mention, in any case, of a name in
/// `REFUSED`: Windows ignores the case of a variable's name.
fn command_violations(file: &str, text: &str) -> Vec<String> {
    let mut found = Vec::new();
    for (at, _) in text.match_indices(OPTION) {
        let before = text.get(..at).unwrap_or_default();
        let rest = text.get(at + OPTION.len()..).unwrap_or_default();
        if !zero_follows(before, rest) {
            found.push(format!(
                "{file}:{}: write `{OPTION} 0` with a space after it, or `\"{OPTION}\", \"0\"` \
                 in a list; found `{OPTION}{}`",
                line_at(text.as_bytes(), at),
                rest.lines().next().unwrap_or_default()
            ));
        }
    }
    let upper = text.to_ascii_uppercase();
    for name in REFUSED {
        for (at, _) in upper.match_indices(&name.to_ascii_uppercase()) {
            found.push(format!(
                "{file}:{}: names {name}, which can set retries past this check",
                line_at(text.as_bytes(), at)
            ));
        }
    }
    found
}

/// Each line of a cargo configuration that includes another file, or that
/// cannot be read and so could.
fn include_violations(file: &str, text: &str) -> Vec<String> {
    cargo_env::violations(text)
        .into_iter()
        .filter_map(|violation| match violation {
            Violation::CargoInclude { line } => Some(format!(
                "{file}:{line}: includes another cargo configuration, which this check does not \
                 read"
            )),
            Violation::Unreadable { line, .. } => Some(format!(
                "{file}:{line}: cannot read this line, so it could include another configuration"
            )),
            _ => None,
        })
        .collect()
}

/// Compare the ASCII prefix of a path or an environment variable name.
pub(crate) fn strip_prefix_ignore_case<'a>(name: &'a [u8], prefix: &[u8]) -> Option<&'a [u8]> {
    let (start, rest) = name.split_at_checked(prefix.len())?;
    start.eq_ignore_ascii_case(prefix).then_some(rest)
}

/// Whether `path` is below `dir`, and not `dir` itself. Names are compared
/// without regard to case, here and for the other inputs, as some file
/// systems do.
fn below(path: &str, dir: &str) -> bool {
    strip_prefix_ignore_case(path.as_bytes(), dir.as_bytes())
        .is_some_and(|rest| rest.starts_with(b"/") && rest != b"/")
}

/// Whether cargo run in some directory would read `path` as configuration.
fn is_cargo_config(path: &str) -> bool {
    path.rsplit_once('/').is_some_and(|(dir, name)| {
        is_cargo_dir(dir)
            && cargo_env::NAMES
                .iter()
                .any(|known| name.eq_ignore_ascii_case(known))
    })
}

/// Whether the last name of `path` is `.cargo`.
fn is_cargo_dir(path: &str) -> bool {
    path.rsplit('/')
        .next()
        .is_some_and(|name| name.eq_ignore_ascii_case(".cargo"))
}

/// Whether the check searches the listed `path`.
fn is_searched(path: &str) -> bool {
    below(path, GITHUB) || below(path, XTASK) || is_cargo_config(path)
}

/// Whether the listed `path` is one of the directories itself. Git lists it
/// so when it is a link, a plain file or a nested repository, the last with
/// a `/` at the end if untracked.
fn is_directory_name(path: &str) -> bool {
    let path = path.trim_end_matches('/');
    is_cargo_dir(path)
        || [GITHUB, XTASK]
            .iter()
            .any(|dir| path.eq_ignore_ascii_case(dir))
}

/// The text of the file at `path`, or `None` for a plain file in place of a
/// directory, which is no input. Every name looked for is ASCII, so a file
/// that is not UTF-8 is still searched, but UTF-16 would hide them.
///
/// # Errors
///
/// Returns an error if `path` is missing, is no regular file, cannot be
/// read or starts with a UTF-16 byte order mark.
fn read(root: &Path, path: &str) -> Result<Option<String>, Error> {
    let file = repository::working_file(CHECK, root, path)?;
    if path != PROFILES && !is_searched(path) {
        return Ok(None);
    }
    let bytes = pure::read(&file)?;
    if bytes.starts_with(b"\xff\xfe") || bytes.starts_with(b"\xfe\xff") {
        return Err(Error::rule(
            CHECK,
            format!("{path}: UTF-16, which this check does not read; save it as UTF-8"),
        ));
    }
    Ok(Some(String::from_utf8_lossy(&bytes).into_owned()))
}

/// What a scan of the repository found.
struct Scan {
    /// The number of files read.
    files: usize,
    violations: Vec<String>,
    /// What could not be read: a file, or `.github` or the xtask package if
    /// no file is below it.
    unread: Vec<String>,
}

/// Reads every place in the repository at `root`, a canonical path, that
/// can set retries.
///
/// # Errors
///
/// Returns why git could not list the files.
fn scan(root: &Path) -> Result<Scan, Error> {
    let (paths, _) = repository::working_paths(CHECK, root, |path| {
        is_searched(path) || is_directory_name(path)
    })?;
    let mut files = 0;
    let mut violations = Vec::new();
    let mut unread: Vec<_> = [GITHUB, XTASK]
        .iter()
        .filter(|dir| !paths.iter().any(|path| below(path, dir)))
        .map(|dir| format!("{dir}/: no file to read"))
        .collect();
    for path in iter::once(PROFILES).chain(paths.iter().map(String::as_str)) {
        match read(root, path) {
            Ok(None) => {}
            Ok(Some(text)) => {
                files += 1;
                if path == PROFILES {
                    violations.extend(profile_violations(&text));
                    continue;
                }
                if is_cargo_config(path) {
                    violations.extend(include_violations(path, &text));
                }
                violations.extend(command_violations(path, &text));
            }
            Err(Error::Rules {
                violations: refused,
                ..
            }) => violations.extend(refused),
            Err(error) => unread.push(error.to_string()),
        }
    }
    Ok(Scan {
        files,
        violations,
        unread,
    })
}

/// Scans the repository at `root` and returns the number of files read.
///
/// # Errors
///
/// As [`scan`]; or every violation, followed by what could not be read; or
/// [`Error::Unverified`] if there is only the latter.
fn check(root: &Path) -> Result<usize, Error> {
    let Scan {
        files,
        mut violations,
        unread,
    } = scan(root)?;
    if !violations.is_empty() {
        violations.extend(unread);
        return Err(Error::Rules {
            check: CHECK,
            violations,
        });
    }
    if !unread.is_empty() {
        return Err(Error::unverified(CHECK, &unread));
    }
    Ok(files)
}

/// Checks this repository, or with `self_test` proves on planted files that
/// a retry in each place read is caught.
///
/// # Errors
///
/// As [`run_at`], or as [`self_test::run`] and [`settle`]. Either gives
/// [`Error::Unverified`] if it could not start.
pub(super) fn run(self_test: bool, output: &mut impl Write) -> Result<(), Error> {
    if !self_test {
        return run_at(&repository::root().map_err(could_not_run)?, output);
    }
    let mut ended = None;
    let scratch = repository::with_scratch(CHECK, |_, scratch| {
        ended = Some(self_test::run(scratch, output));
        Ok(())
    });
    settle(ended, scratch)
}

/// The result of a run that `ended` so, or never started, in a scratch
/// directory whose making and removal gave `scratch`. What the run itself
/// says comes first.
///
/// # Errors
///
/// Returns the error of the run; that of the removal if the run had none;
/// or [`Error::Unverified`] if there was no run.
fn settle(ended: Option<Result<(), Error>>, scratch: Result<(), Error>) -> Result<(), Error> {
    match (ended, scratch) {
        (Some(result), scratch) => result.and(scratch),
        (None, Err(error)) => Err(could_not_run(error)),
        (None, Ok(())) => Err(Error::unverified(CHECK, &["the run did not start"])),
    }
}

/// Checks the repository at `root`, a canonical path, and reports a pass.
///
/// # Errors
///
/// Returns the violations found, [`Error::Unverified`] if the check could
/// not run, or why the report of a pass could not be written.
fn run_at(root: &Path, output: &mut impl Write) -> Result<(), Error> {
    let files = check(root).map_err(could_not_run)?;
    writeln!(output, "{CHECK}: {files} files passed").map_err(Error::io("report check-retries"))
}

/// `error` as the reason the check verified nothing, unless it says already
/// what the check or its self-test found.
fn could_not_run(error: Error) -> Error {
    error.could_not_run(CHECK)
}
