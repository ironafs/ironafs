// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Rule 10's note for Rust files over 3,000 newline bytes.
//!
//! Write `// Keep whole: <reason>` after the SPDX header, among the opening
//! comments before any code. The reason starts on that line. The
//! consistency pass judges the explanation. Remove the note when the file
//! has 3,000 lines or fewer.

mod self_test;

use std::cmp::Reverse;
use std::collections::BTreeMap;
use std::fs;
use std::io::Write;
use std::path::Path;

use crate::Error;
use crate::fuzz::{git_ls_files_text, staged_file};
use crate::{repository, rust_source};

#[cfg(test)]
mod tests;

const CHECK: &str = "check-length";
const LIMIT: usize = 3000;
const MARKER: &str = "// Keep whole:";

/// Check the staged Rust files or exercise the check on a planted index.
///
/// # Errors
///
/// Returns every rule violation, [`Error::Unverified`] if the scan could
/// not be completed, or why the report of a pass could not be written.
pub(super) fn run(self_test: bool, output: &mut impl Write) -> Result<(), Error> {
    repository::with_scratch_settled(CHECK, |root, scratch| {
        if self_test {
            return self_test::run(scratch, output).map_err(Error::could_not_run(CHECK));
        }
        let mut files = BTreeMap::new();
        scan(root, scratch, &mut files).map_err(Error::could_not_run(CHECK))?;
        report(files, output)
    })
}

/// Each path must name exactly one blob. A conflict, a link or a
/// malformed record leaves the index unverified.
fn staged(listing: &str) -> Result<BTreeMap<&str, &str>, Error> {
    let mut blobs = BTreeMap::new();
    for row in repository::records(listing)? {
        let (path, id) = staged_file(row).map_err(|entry| {
            Error::rule(
                CHECK,
                format!("expected a regular staged file at {entry:?}"),
            )
        })?;
        let path = repository::checked(CHECK, path)?;
        if path.strip_suffix(".rs").is_none() || blobs.insert(path, id).is_some() {
            return Err(Error::UnexpectedOutput("git ls-files"));
        }
    }
    Ok(blobs)
}

/// Only staged bytes determine counts and notes. Compare the working
/// bytes directly, since Git can skip paths marked assume-unchanged. An
/// empty index, or a staged blob git cannot give, verifies nothing; a
/// working copy that cannot be read is listed after the violations.
fn scan(root: &Path, scratch: &Path, files: &mut BTreeMap<String, usize>) -> Result<(), Error> {
    let listing = git_ls_files_text(root, &["--stage"], Path::new("*.rs"))?;
    let blobs = staged(&listing)?;
    if blobs.is_empty() {
        return Err(Error::unverified(
            CHECK,
            &["no Rust files in the git index"],
        ));
    }
    let sources = repository::read_blobs(root, scratch, &blobs, |path| {
        Error::unverified(CHECK, &[format!("{path}: cannot read staged blob")])
    })?;
    let mut violations = Vec::new();
    let mut unread = Vec::new();
    for (path, source) in sources {
        let working = repository::working_file(CHECK, root, &path)
            .and_then(|file| fs::read(&file).map_err(Error::path_io("read working copy", &file)));
        match working {
            Ok(working) if working != source.as_bytes() => {
                violations.push(format!("{path}: working copy differs from staged blob"));
            }
            Ok(_) => {}
            Err(Error::Rules {
                violations: refused,
                ..
            }) => violations.extend(refused),
            Err(error) => unread.push(error.to_string()),
        }
        let lines = source.bytes().filter(|&byte| byte == b'\n').count();
        if let Err(reason) = check_note(&path, &source, lines) {
            violations.push(reason);
        }
        files.insert(path, lines);
    }
    Error::verdict(CHECK, &violations, &unread)
}

fn check_note(path: &str, source: &str, lines: usize) -> Result<(), String> {
    let comments =
        rust_source::opening_comments(source).map_err(|error| format!("{path}: {error}"))?;
    let mut noted = false;
    for comment in comments {
        if comment.starts_with("// SPDX-")
            || comment.strip_prefix("/*").is_some_and(|body| {
                body.trim_start_matches(|c: char| c.is_whitespace() || c == '*')
                    .starts_with("SPDX-")
            })
        {
            noted = false;
        }
        if let Some(reason) = comment.strip_prefix(MARKER) {
            if lines <= LIMIT {
                return Err(format!("{path}: {lines} lines, stale {MARKER} note"));
            }
            if reason.trim().is_empty() {
                return Err(format!("{path}: {MARKER} needs a reason on the same line"));
            }
            noted = true;
        }
    }
    if lines > LIMIT && !noted {
        return Err(format!(
            "{path}: {lines} lines, missing opening {MARKER} <reason>"
        ));
    }
    Ok(())
}

fn report(files: BTreeMap<String, usize>, output: &mut impl Write) -> Result<(), Error> {
    let mut largest: Vec<_> = files.into_iter().collect();
    largest.sort_by_key(|(_, lines)| Reverse(*lines));
    writeln!(output, "{CHECK}: checked {} Rust files", largest.len())
        .map_err(Error::io("report check-length"))?;
    for (path, lines) in largest.into_iter().take(3) {
        writeln!(output, "{lines} {path}").map_err(Error::io("report check-length"))?;
    }
    Ok(())
}
