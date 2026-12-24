// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! No test is ever retried (coding standards rule 15).
//!
//! nextest takes a retry count from a profile, a per-test override, its
//! command line and an environment variable. The check reads:
//!
//! - `.config/nextest.toml`, whose `retries` keys may only say
//!   `retries = 0`, each on a line of its own;
//! - every file under `.github/`, the cargo configuration files in the
//!   repository, and xtask's own source, since `cargo xtask check` runs
//!   nextest. There the retry option must have 0 after it in one of a few
//!   exact forms (`zero_follows`), and the options and variables that name
//!   another nextest configuration, or set retries, may not appear.
//!
//! A cargo configuration may not include another file, and nothing under
//! `.github/` may be a symbolic link, since neither would be read.
//!
//! These files are matched as text, comments included, so a harmless
//! spelling can be refused; the message says what to write. The check
//! cannot see a name that a command puts together from parts or spells with
//! escapes, or that a UTF-16 file without a byte order mark holds. It does
//! not execute the commands it reads, so it cannot see code that changes or
//! drops an accepted 0 before nextest gets it. Nor does it read a script
//! elsewhere that a command runs, a file that cargo's `--config <file>`
//! names, or settings outside the repository.

mod self_test;

use std::fs;
use std::io::{self, Write};
use std::path::Path;

use crate::bans::Violation;
use crate::bans::cargo_env::{self, keys, tokens};
use crate::seams::display_path;
use crate::{Error, metadata, pure, rust_source};

#[cfg(test)]
mod tests;

const CHECK: &str = "check-retries";

/// Relative to the workspace root: nextest's configuration, GitHub's
/// directory and xtask's source.
const PROFILES: &str = ".config/nextest.toml";
const GITHUB: &str = ".github";
const XTASK: &str = "crates/xtask/src";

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
    // TOML skips a leading byte order mark; so does this.
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut found = Vec::new();
    for (line, number) in text.lines().zip(1..) {
        let Some(tokens) = tokens(line) else {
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

/// Whether `rest`, the text after the retry option, gives it 0 in one of
/// the accepted forms: ` 0` or `=0`, then white space or the end of the
/// text, or `"0"` as the next string of a list, then `,` or `]`.
fn zero_follows(rest: &str) -> bool {
    if let Some(after) = rest.strip_prefix([' ', '=']) {
        return after.strip_prefix('0').is_some_and(|end| {
            end.is_empty() || end.starts_with(|c: char| c.is_ascii_whitespace())
        });
    }
    rest.strip_prefix("\",")
        .and_then(|next| next.trim_ascii_start().strip_prefix("\"0\""))
        .is_some_and(|end| end.trim_ascii_start().starts_with([',', ']']))
}

/// Each use of the retry option in the text of `file` that is not one of
/// the accepted forms of 0, and each mention, in any case, of a name in
/// `REFUSED`: Windows ignores the case of a variable's name.
fn command_violations(file: &str, text: &str) -> Vec<String> {
    let line_at = |at: usize| text.bytes().take(at).filter(|&byte| byte == b'\n').count() + 1;
    let mut found = Vec::new();
    for (at, _) in text.match_indices(OPTION) {
        let rest = text.get(at + OPTION.len()..).unwrap_or_default();
        if !zero_follows(rest) {
            found.push(format!(
                "{file}:{}: write `{OPTION} 0` with a space after it, or `\"{OPTION}\", \"0\"` \
                 in a list; found `{OPTION}{}`",
                line_at(at),
                rest.lines().next().unwrap_or_default()
            ));
        }
    }
    let upper = text.to_ascii_uppercase();
    for name in REFUSED {
        for (at, _) in upper.match_indices(&name.to_ascii_uppercase()) {
            found.push(format!(
                "{file}:{}: names {name}, which can set retries past this check",
                line_at(at)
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

/// Reads every place under `root` that can set retries. Returns the
/// violations and the number of files read.
///
/// # Errors
///
/// Returns an error if a file or directory is missing or cannot be read, or
/// if a file starts with a UTF-16 byte order mark.
fn check(root: &Path, target_dir: &Path) -> Result<(Vec<String>, usize), Error> {
    // Every name looked for is ASCII, so a file that is not UTF-8 is still
    // searched, but UTF-16 would hide the names.
    let read = |file: &Path| {
        fs::read(file)
            .and_then(|bytes| {
                if bytes.starts_with(b"\xff\xfe") || bytes.starts_with(b"\xfe\xff") {
                    return Err(io::Error::new(
                        io::ErrorKind::InvalidData,
                        "it is UTF-16, which this check does not read; save it as UTF-8",
                    ));
                }
                Ok(String::from_utf8_lossy(&bytes).into_owned())
            })
            .map_err(Error::path_io("read file", file))
    };
    let shown = |file: &Path| display_path(file.strip_prefix(root).unwrap_or(file));
    let mut violations = profile_violations(&read(&root.join(PROFILES))?);
    let (mut files, links) = pure::package_files(&root.join(GITHUB), target_dir)?;
    violations.extend(links.iter().map(|link| {
        format!(
            "{}: a symbolic link, which this check does not follow",
            shown(link)
        )
    }));
    let configs = pure::config_files(root, target_dir)?;
    for file in &configs {
        violations.extend(include_violations(&shown(file), &read(file)?));
    }
    files.extend(configs);
    rust_source::files(&root.join(XTASK), &|_| false, &mut files)?;
    for file in &files {
        violations.extend(command_violations(&shown(file), &read(file)?));
    }
    Ok((violations, files.len() + 1))
}

/// Checks this repository, or with `self_test` proves on planted files that
/// a retry in each place read is caught.
///
/// # Errors
///
/// Returns the violations found, or why the check could not run.
pub(super) fn run(self_test: bool, output: &mut impl Write) -> Result<(), Error> {
    let workspace = metadata::load(None, &[])?;
    if self_test {
        return self_test::run(&workspace.target_dir, output);
    }
    let (violations, files) = check(&workspace.root, &workspace.target_dir)?;
    if !violations.is_empty() {
        return Err(Error::Rules {
            check: CHECK,
            violations,
        });
    }
    writeln!(
        output,
        "{CHECK}: {files} files read; no violation of the retry rule found"
    )
    .map_err(Error::io("report check-retries"))
}
