// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! `check-retries --self-test`: a planted tree without retries passes, and
//! the same tree fails with one retry planted in each place the check
//! reads.

use std::io::Write;
use std::path::Path;

use super::{CHECK, GITHUB, OPTION, PROFILES, VARIABLE, XTASK, check};
use crate::Error;
use crate::fixture::{self, write_file};

const CARGO: &str = ".cargo/config.toml";

/// The planted files, each a path and its text, that set no retry.
fn clean() -> [(String, String); 4] {
    [
        (
            PROFILES.to_owned(),
            "[profile.default]\nretries = 0\n\n[[profile.ci.overrides]]\nretries = 0\n".to_owned(),
        ),
        (
            format!("{GITHUB}/workflows/ci.yml"),
            format!("run: cargo nextest run {OPTION} 0 --locked\n"),
        ),
        (
            CARGO.to_owned(),
            format!("[alias]\nt = [\"nextest\", \"run\", \"{OPTION}\", \"0\"]\n"),
        ),
        (
            format!("{XTASK}/check.rs"),
            format!("[\n    \"{OPTION}\",\n    \"0\",\n]\n"),
        ),
    ]
}

/// A planted case: its name, the file changed, the text replaced there and
/// its replacement, and the one violation expected.
type Case = (&'static str, String, &'static str, String, String);

fn cases() -> [Case; 6] {
    let workflow = format!("{GITHUB}/workflows/ci.yml");
    let source = format!("{XTASK}/check.rs");
    [
        (
            "a profile with retries = 1",
            PROFILES.to_owned(),
            "[profile.default]\nretries = 0",
            "[profile.default]\nretries = 1".to_owned(),
            format!("{PROFILES}:2: expected `retries = 0`, found `retries = 1`"),
        ),
        (
            "a per-test override with retries = 2",
            PROFILES.to_owned(),
            "overrides]]\nretries = 0",
            "overrides]]\nretries = 2".to_owned(),
            format!("{PROFILES}:5: expected `retries = 0`, found `retries = 2`"),
        ),
        (
            "a workflow command with one retry",
            workflow.clone(),
            " 0 ",
            " 1 ".to_owned(),
            format!("{workflow}:1: expected `{OPTION} 0`, found the value `1`"),
        ),
        (
            "a workflow environment that sets the variable",
            workflow.clone(),
            "run: ",
            format!("env:\n  {VARIABLE}: 1\nrun: "),
            format!("{workflow}:2: names {VARIABLE}, which overrides every profile"),
        ),
        (
            "a cargo alias with one retry",
            CARGO.to_owned(),
            "\"0\"",
            "\"1\"".to_owned(),
            format!("{CARGO}:2: expected `{OPTION} 0`, found the value `1`"),
        ),
        (
            "an xtask command with one retry",
            source.clone(),
            "\"0\"",
            "\"1\"".to_owned(),
            format!("{source}:2: expected `{OPTION} 0`, found the value `1`"),
        ),
    ]
}

/// Runs the self-test in a fixture directory under `target_dir`.
///
/// # Errors
///
/// Returns the first case that did not end as planted, or why the
/// fixtures could not be written.
pub(super) fn run(target_dir: &Path, output: &mut impl Write) -> Result<(), Error> {
    fixture::with_fresh_dir(target_dir, CHECK, |dir| run_in(dir, output))
}

fn run_in(dir: &Path, output: &mut impl Write) -> Result<(), Error> {
    let mut report = |line: String| {
        writeln!(output, "{line}").map_err(Error::io("report check-retries self-test"))
    };
    let clean = clean();
    let case = "a tree without retries";
    let found = check_planted(&clean, &dir.join("clean"))?;
    if !found.is_empty() {
        return Err(Error::self_test(CHECK, case, found));
    }
    report(format!("passed: {case}"))?;

    let cases = cases();
    for (index, (name, file, from, to, expected)) in cases.iter().enumerate() {
        let mut planted = clean.clone();
        for (path, text) in &mut planted {
            if path == file {
                *text = text.replacen(from, to, 1);
            }
        }
        let found = check_planted(&planted, &dir.join(format!("case-{index}")))?;
        if found != [expected.as_str()] {
            return Err(Error::self_test(CHECK, name, found));
        }
        report(format!("caught: {name}: {expected}"))?;
    }
    report(format!(
        "{CHECK} --self-test: the clean tree passed and {} planted cases failed as planted",
        cases.len()
    ))
}

/// Writes one case's files under `dir` and runs the check there.
fn check_planted(files: &[(String, String)], dir: &Path) -> Result<Vec<String>, Error> {
    for (path, text) in files {
        write_file(&dir.join(path), text)?;
    }
    Ok(check(dir, &dir.join("target"))?.0)
}
