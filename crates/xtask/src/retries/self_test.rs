// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! `check-retries --self-test`: a planted tree without retries passes, and
//! the same tree fails with one retry planted in each place the check
//! reads. The command's exit status tells a pass, a violation and a check
//! that could not run apart.

use std::fs;
use std::io::Write;
use std::path::Path;
use std::process::Stdio;

use super::{CHECK, could_not_run, scan};
use crate::fixture::{git, write_file};
use crate::{Command, Error};

// The planted spellings are written here again, and not taken from the
// check, so that a misspelled name there is caught. Each is in two parts
// because the check reads this file too.
pub(super) const OPTION: &str = concat!("--ret", "ries");
pub(super) const VARIABLE: &str = concat!("NEXTEST_RET", "RIES");
pub(super) const CONFIG_OPTION: &str = concat!("--config", "-file");

const PROFILES: &str = ".config/nextest.toml";
const WORKFLOW: &str = ".github/workflows/ci.yml";
const CARGO: &str = ".cargo/config.toml";
const OLD_CARGO: &str = "tools/.cargo/config";
const SOURCE: &str = "crates/xtask/src/check.rs";
const SHARED: &str = "crates/xtask/shared.rs";

/// The violation for the option with `rest` after it on its line.
pub(super) fn refused(file: &str, line: usize, rest: &str) -> String {
    format!(
        "{file}:{line}: write `{OPTION} 0` with a space after it, or `\"{OPTION}\", \"0\"` in a \
         list; found `{OPTION}{rest}`"
    )
}

/// The planted files, each a path and its text, that set no retry.
fn clean() -> [(&'static str, String); 6] {
    let alias = format!("[alias]\nt = [\"nextest\", \"run\", \"{OPTION}\", \"0\"]\n");
    let source = format!("[\n    \"{OPTION}\",\n    \"0\",\n]\n");
    [
        (
            PROFILES,
            "[profile.default]\nretries = 0\n\n[[profile.ci.overrides]]\nfilter = \"all()\"\n\
             retries = 0\n"
                .to_owned(),
        ),
        (
            WORKFLOW,
            format!("run: cargo nextest run {OPTION} 0 --locked\n"),
        ),
        (CARGO, alias.clone()),
        (OLD_CARGO, alias),
        (SOURCE, source.clone()),
        (SHARED, source),
    ]
}

/// A planted case: its name, the file changed, the text replaced there and
/// its replacement, and the one violation expected.
type Case = (&'static str, &'static str, &'static str, String, String);

fn cases() -> [Case; 12] {
    [
        (
            "a profile with retries = 1",
            PROFILES,
            "[profile.default]\nretries = 0",
            "[profile.default]\nretries = 1".to_owned(),
            format!("{PROFILES}:2: expected `retries = 0` on its own line, found `retries = 1`"),
        ),
        (
            "a per-test override with retries = 2",
            PROFILES,
            "\"all()\"\nretries = 0",
            "\"all()\"\nretries = 2".to_owned(),
            format!("{PROFILES}:6: expected `retries = 0` on its own line, found `retries = 2`"),
        ),
        (
            "a workflow command with one retry",
            WORKFLOW,
            " 0 ",
            " 1 ".to_owned(),
            refused(WORKFLOW, 1, " 1 --locked"),
        ),
        (
            "a retry in a workflow comment",
            WORKFLOW,
            "run: ",
            format!("# cargo nextest run {OPTION} 1\nrun: "),
            refused(WORKFLOW, 1, " 1"),
        ),
        (
            "a workflow environment that sets the variable",
            WORKFLOW,
            "run: ",
            format!("env:\n  {VARIABLE}: 1\nrun: "),
            format!("{WORKFLOW}:2: names {VARIABLE}, which can set retries past this check"),
        ),
        (
            "the variable in lower case",
            WORKFLOW,
            "run: ",
            format!("env:\n  {}: 1\nrun: ", VARIABLE.to_ascii_lowercase()),
            format!("{WORKFLOW}:2: names {VARIABLE}, which can set retries past this check"),
        ),
        (
            "a workflow command with another nextest configuration",
            WORKFLOW,
            " --locked",
            format!(" {CONFIG_OPTION} x.toml"),
            format!("{WORKFLOW}:1: names {CONFIG_OPTION}, which can set retries past this check"),
        ),
        (
            "a cargo alias with one retry",
            CARGO,
            "\"0\"",
            "\"1\"".to_owned(),
            refused(CARGO, 2, "\", \"1\"]"),
        ),
        (
            "a cargo alias with one retry in a file without an extension",
            OLD_CARGO,
            "\"0\"",
            "\"1\"".to_owned(),
            refused(OLD_CARGO, 2, "\", \"1\"]"),
        ),
        (
            "a cargo configuration that includes another",
            CARGO,
            "[alias]",
            "include = \"x.toml\"\n[alias]".to_owned(),
            format!(
                "{CARGO}:1: includes another cargo configuration, which this check does not read"
            ),
        ),
        (
            "an xtask command with one retry",
            SOURCE,
            "\"0\"",
            "\"1\"".to_owned(),
            refused(SOURCE, 2, "\","),
        ),
        (
            "an xtask command with one retry outside src",
            SHARED,
            "\"0\"",
            "\"1\"".to_owned(),
            refused(SHARED, 2, "\","),
        ),
    ]
}

/// One step on a planted repository: its name, a file and the text written
/// to it (`None` removes it), and then the command's exit status and part
/// of what it prints.
type Exit = (
    &'static str,
    &'static str,
    Option<String>,
    i32,
    &'static str,
);

/// The steps build on each other, from the clean tree.
fn exits() -> [Exit; 5] {
    let zero = format!("run: cargo nextest run {OPTION} 0\n");
    [
        (
            "no retry",
            WORKFLOW,
            Some(zero.clone()),
            0,
            "check-retries: 6 files read; no violation",
        ),
        (
            "a retry",
            WORKFLOW,
            Some(zero.replace('0', "1")),
            1,
            "xtask: check-retries found 1 violations:\n  .github/workflows/ci.yml:1: ",
        ),
        (
            "a retry and a missing file",
            PROFILES,
            None,
            1,
            "xtask: check-retries found 2 violations:\n  .github/workflows/ci.yml:1: ",
        ),
        (
            "a missing file alone",
            WORKFLOW,
            Some(zero),
            2,
            "xtask: check-retries verified nothing, for 1 reasons:\n  inspect source at ",
        ),
        (
            "an index git cannot read",
            ".git/index",
            Some("no index".to_owned()),
            2,
            "xtask: check-retries verified nothing, for 1 reasons:\n  git ls-files failed with ",
        ),
    ]
}

/// Takes one step in the repository at `root`, and runs `check-retries`
/// there.
///
/// # Errors
///
/// As [`ends`], or why the file could not be changed.
fn exit_status(root: &Path, (name, file, text, status, says): &Exit) -> Result<(), Error> {
    let path = root.join(file);
    match text {
        Some(text) => write_file(&path, text)?,
        None => fs::remove_file(&path).map_err(Error::path_io("remove fixture file", &path))?,
    }
    ends(root, &[CHECK], name, *status, says)
}

/// Runs this executable with `arguments` in `dir`, as a user would.
///
/// # Errors
///
/// Returns a self-test failure of the case `name` if the exit status is not
/// `status` or the output lacks `says`, or why it could not be run.
fn ends(
    dir: &Path,
    arguments: &[&str],
    name: &'static str,
    status: i32,
    says: &str,
) -> Result<(), Error> {
    let executable = std::env::current_exe().map_err(Error::io("locate xtask"))?;
    let output = Command::new(executable)
        .args(arguments)
        .current_dir(dir)
        .stdin(Stdio::null())
        .output()
        .map_err(Error::io("run xtask check-retries"))?;
    let mut text = String::from_utf8_lossy(&output.stdout).into_owned();
    text.push_str(&String::from_utf8_lossy(&output.stderr));
    if output.status.code() != Some(status) || !text.contains(says) {
        let found = vec![output.status.to_string(), text];
        return Err(Error::self_test(CHECK, name, found));
    }
    Ok(())
}

/// Runs the self-test in the scratch directory `dir`.
///
/// # Errors
///
/// Returns the first case that did not end as planted,
/// [`Error::Unverified`] if a case could not be set up or run, or why the
/// report could not be written.
pub(super) fn run(dir: &Path, output: &mut impl Write) -> Result<(), Error> {
    let mut report = |line: String| {
        writeln!(output, "{line}").map_err(Error::io("report check-retries self-test"))
    };
    let clean = clean();
    let case = "a tree without retries";
    let found = check_planted(&clean, &dir.join("clean")).map_err(could_not_run)?;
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
        let found =
            check_planted(&planted, &dir.join(format!("case-{index}"))).map_err(could_not_run)?;
        if found != [expected.as_str()] {
            return Err(Error::self_test(CHECK, name, found));
        }
        report(format!("caught: {name}: {expected}"))?;
    }

    let root = dir.join("exit");
    plant(&clean, &root).map_err(could_not_run)?;
    for exit in &exits() {
        exit_status(&root, exit).map_err(could_not_run)?;
        report(format!("passed: {}: exit status {}", exit.0, exit.3))?;
    }

    // Git stops at a `.git` file that leads nowhere, so it finds no
    // repository here, nor the one around this directory.
    let outside = dir.join("outside");
    write_file(&outside.join(".git"), "gitdir: missing\n").map_err(could_not_run)?;
    let case = "the self-test outside a repository";
    let says = "xtask: check-retries verified nothing, for 1 reasons:\n  git failed with ";
    ends(&outside, &[CHECK, "--self-test"], case, 2, says).map_err(could_not_run)?;
    report(format!("passed: {case}: exit status 2"))?;
    report(format!(
        "{CHECK} --self-test: the clean tree passed and {} planted cases failed as planted",
        cases.len()
    ))
}

/// Writes one case's files to a new repository at `dir`.
fn plant(files: &[(&str, String)], dir: &Path) -> Result<(), Error> {
    for (path, text) in files {
        write_file(&dir.join(path), text)?;
    }
    git(dir, &["init", "-q"])?;
    git(dir, &["add", "-f", "-A"])
}

/// Plants one case at `dir` and returns the violations found there.
///
/// # Errors
///
/// Returns why the case could not be planted, or [`Error::Unverified`] if
/// not all of it could be read, whatever the rest shows.
pub(super) fn check_planted(files: &[(&str, String)], dir: &Path) -> Result<Vec<String>, Error> {
    plant(files, dir)?;
    let root = dir
        .canonicalize()
        .map_err(Error::path_io("locate planted repository", dir))?;
    let found = scan(&root)?;
    if found.unread.is_empty() {
        Ok(found.violations)
    } else {
        Err(Error::unverified(CHECK, &found.unread))
    }
}
