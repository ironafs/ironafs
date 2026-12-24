// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! No test is ever retried (coding standards rule 15).
//!
//! nextest takes a retry count from a profile, a per-test override, its
//! command line and an environment variable. The check reads each place in
//! the repository that holds one:
//!
//! - `.config/nextest.toml`, whose `retries` keys may only say `retries = 0`;
//! - every file under `.github/`, every cargo configuration file, and
//!   xtask's own source, since `cargo xtask check` runs nextest. There the
//!   command-line option must be followed by 0, and the environment
//!   variable may not be named at all.
//!
//! Commands are matched as text, comments included, so the check does not
//! depend on how YAML, TOML, a shell or Rust reads them. It cannot see a
//! name that a command puts together from parts or spells with escapes.

mod self_test;

use std::fs;
use std::io::Write;
use std::path::Path;

use crate::bans::cargo_env::{Token, keys, tokens};
use crate::{Error, metadata, pure, rust_source};

#[cfg(test)]
mod tests;

const CHECK: &str = "check-retries";

/// Relative to the workspace root: nextest's configuration, GitHub's
/// directory and xtask's source.
const PROFILES: &str = ".config/nextest.toml";
const GITHUB: &str = ".github";
const XTASK: &str = "crates/xtask/src";

/// nextest's option and variable, each in two parts because the check
/// reads this file too.
const OPTION: &str = concat!("--", "retries");
const VARIABLE: &str = concat!("NEXTEST_", "RETRIES");

/// Each line of a nextest configuration that names a `retries` key and is
/// not `retries = 0`, whichever table holds it: a table header or a dotted
/// key is a retry policy. A line the reader cannot decode is refused, as it
/// could hold such a key.
fn profile_violations(text: &str) -> Vec<String> {
    let mut found = Vec::new();
    for (line, number) in text.lines().zip(1..) {
        let Some(tokens) = tokens(line) else {
            found.push(format!(
                "{PROFILES}:{number}: cannot read this line, so it could set retries"
            ));
            continue;
        };
        let plain_zero = matches!(
            tokens.as_slice(),
            [Token::Word(_), Token::Punct('='), Token::Word(value)] if value == "0"
        );
        if keys(&tokens).contains(&"retries") && !plain_zero {
            found.push(format!(
                "{PROFILES}:{number}: expected `retries = 0`, found `{}`",
                line.trim()
            ));
        }
    }
    found
}

/// Each use of nextest's option with anything but 0 after it, and each
/// mention of its variable, in the text of `file`. White space, `=`, `,`
/// and quotes may stand between the option and its value, so a shell word,
/// a TOML array and Rust arguments all read alike.
fn command_violations(file: &str, text: &str) -> Vec<String> {
    let line_at = |at: usize| text.bytes().take(at).filter(|&byte| byte == b'\n').count() + 1;
    let mut found = Vec::new();
    for (at, _) in text.match_indices(OPTION) {
        let value = text
            .get(at + OPTION.len()..)
            .unwrap_or_default()
            .trim_start_matches(|c: char| c.is_whitespace() || "=,\"'".contains(c))
            .split(|c: char| c.is_whitespace() || "\"'`,;)]".contains(c))
            .next()
            .unwrap_or_default();
        if value != "0" {
            found.push(format!(
                "{file}:{}: expected `{OPTION} 0`, found the value `{value}`",
                line_at(at)
            ));
        }
    }
    for (at, _) in text.match_indices(VARIABLE) {
        found.push(format!(
            "{file}:{}: names {VARIABLE}, which overrides every profile",
            line_at(at)
        ));
    }
    found
}

/// Reads every place under `root` that can set retries. Returns the
/// violations and the number of files read.
///
/// # Errors
///
/// Returns an error if a file or directory is missing or cannot be read.
fn check(root: &Path, target_dir: &Path) -> Result<(Vec<String>, usize), Error> {
    let read = |file: &Path| fs::read_to_string(file).map_err(Error::path_io("read file", file));
    let mut violations = profile_violations(&read(&root.join(PROFILES))?);
    // A symbolic link is read as the file it names.
    let (mut files, links) = pure::package_files(&root.join(GITHUB), target_dir)?;
    files.extend(links);
    files.extend(pure::config_files(root, target_dir)?);
    rust_source::files(&root.join(XTASK), &|_| false, &mut files)?;
    for file in &files {
        let shown = file.strip_prefix(root).unwrap_or(file).display();
        violations.extend(command_violations(&shown.to_string(), &read(file)?));
    }
    Ok((violations, files.len() + 1))
}

/// Checks this repository, or with `self_test` proves on planted files that
/// each way to set a retry is caught.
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
        "{CHECK}: {files} files read; no profile, override, command or environment retries a test"
    )
    .map_err(Error::io("report check-retries"))
}
