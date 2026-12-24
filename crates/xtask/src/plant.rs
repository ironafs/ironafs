// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! `cargo xtask plant`: applies each recorded defect to the guard it
//! breaks and checks that the named test turns red (testing.md 5.2.8, N2).
//!
//! [`record`] reads the plants from `tests/planted-defects.txt`. They are
//! applied only to a private copy of the working files below the build
//! directory. The working files are never written.
//!
//! The copy, what is built from it and the nextest profile lie in one
//! directory, `xtask-self-test/plant-<process id>` beside the xtask
//! executable, as a rule in `target/debug`. The command removes it when it
//! ends, but a run that is killed leaves it behind, `build` with all its
//! compiled files included. Do not count on a later run to clear it: delete
//! the directory by hand once that process is gone, or use `cargo clean`.
//!
//! The named tests first run unplanted, together. Then each plant whose test
//! was green goes in alone, its one test runs, and the original text goes
//! back. Those green tests run unplanted once more at the end. Every run
//! builds the same packages with the same options. A plant is caught only
//! if its test was green before and after, and failed with the plant in, as
//! [`nextest`] judges it. Everything else fails the command: a plant whose
//! test still passes survived, and an ending that proves neither is no
//! result.
//!
//! The exit status is 0 if every plant was caught. It is 1 if the record is
//! malformed or no longer fits the files, or if a plant was not caught
//! although at least one was seen caught or surviving. It is 2 if no plant
//! got either verdict: the probe could not run, every plant ended with no
//! result, or the tests were not green again at the end. If every plant was
//! caught, but the report could not be written or the directory not removed,
//! it is 1. Where the probe itself failed, neither changes the status or the
//! error shown, and a directory that stays is not mentioned.
//!
//! So a caught plant shows that the named test fails with the change and
//! passes without it. Why it failed is not shown. The record is reviewed
//! text, and an entry or a test written to mislead is not detected: one
//! that changes test code inside a source file, a test that reads the
//! source when it runs or prints the harness's own lines, or an ignored
//! test of the same name in another binary.

mod nextest;
mod record;
mod self_test;

use std::collections::BTreeSet;
use std::fs;
use std::io::{ErrorKind, Write};
use std::path::Path;
use std::time::{Duration, UNIX_EPOCH};

use crate::{Error, repository};
use nextest::{Ended, Outcome};
use record::Plant;

#[cfg(test)]
mod tests;

const CHECK: &str = "plant";

/// The record, relative to the repository root.
const RECORD: &str = "tests/planted-defects.txt";

/// How long one test may run: as long as the repository's own nextest
/// profile gives it.
const TIME_LIMIT: Duration = Duration::from_secs(60);

/// Applies every recorded plant, or with `self_test` proves on a small
/// crate that each way a plant can end gets its own verdict.
///
/// # Errors
///
/// Returns every plant not caught or the self-test case that failed; as
/// [`Error::Unverified`], why nothing could be verified; or, after a probe
/// or self-test without an error of its own, why its scratch directory could
/// not be removed. A report that cannot be written is an error too.
pub(super) fn run(self_test: bool, output: &mut impl Write) -> Result<(), Error> {
    let mut ended = None;
    let scratch = repository::with_scratch(CHECK, |root, scratch| {
        ended = Some(if self_test {
            self_test::run(scratch, output)
        } else {
            recorded(root)
                .map_err(could_not_run)
                .and_then(|plants| probe_copy(root, scratch, &plants, TIME_LIMIT, output))
        });
        Ok(())
    });
    settle(ended, scratch)
}

/// The result of a run that `ended` so, or never started, in a scratch
/// directory whose making and removal gave `scratch`. An error of the run
/// itself comes first.
///
/// # Errors
///
/// Returns the error of the run; if it had none, that of the removal; and if
/// it never started, [`Error::Unverified`].
fn settle(ended: Option<Result<(), Error>>, scratch: Result<(), Error>) -> Result<(), Error> {
    match (ended, scratch) {
        (Some(result), scratch) => result.and(scratch),
        (None, Err(error)) => Err(could_not_run(error)),
        (None, Ok(())) => Err(Error::unverified(CHECK, &["the run did not start"])),
    }
}

/// `error` as the reason nothing was verified, unless it says already what
/// the probe or its self-test found.
fn could_not_run(error: Error) -> Error {
    match error {
        Error::Rules { .. } | Error::SelfTest { .. } | Error::Unverified { .. } => error,
        other => Error::unverified(CHECK, &[other]),
    }
}

/// Reads the plants recorded in the repository at `root`.
///
/// # Errors
///
/// Returns the refused entries, that the record is no regular file or not
/// UTF-8, or why it cannot be read.
fn recorded(root: &Path) -> Result<Vec<Plant>, Error> {
    let path = repository::working_file(CHECK, root, RECORD)?;
    let bytes = fs::read(&path).map_err(Error::path_io("read planted defects", &path))?;
    let text = String::from_utf8(bytes)
        .map_err(|error| Error::rule(CHECK, format!("{RECORD}: not UTF-8: {error}")))?;
    record::parse(&text).map_err(|refused| Error::rules(CHECK, &refused))
}

/// Probes `plants` on a copy of the working files of `root`, made and
/// built below `scratch`, and reports the verdicts. A test is stopped at
/// `limit`.
///
/// # Errors
///
/// As [`probe`], with every failure to run as [`Error::Unverified`], and as
/// [`report`].
fn probe_copy(
    root: &Path,
    scratch: &Path,
    plants: &[Plant],
    limit: Duration,
    output: &mut impl Write,
) -> Result<(), Error> {
    let tree = scratch.join("tree");
    let build = scratch.join("build");
    let probed = || {
        copy_working_files(root, &tree).map_err(|error| match error {
            // A working file that cannot be copied is no fault of the record.
            Error::Rules { violations, .. } => Error::unverified(CHECK, &violations),
            other => other,
        })?;
        let profile = nextest::write_profile(scratch, limit)?;
        let packages: BTreeSet<_> = plants.iter().map(|plant| plant.package.as_str()).collect();
        probe(&tree, plants, |tests| {
            nextest::run(&tree, &build, &profile, &packages, tests)
        })
    };
    report(probed().map_err(could_not_run)?, output)
}

/// Copies the tracked files, and the untracked ones git does not ignore,
/// as they are in the working directory.
fn copy_working_files(root: &Path, tree: &Path) -> Result<(), Error> {
    let (paths, _) = repository::working_paths(CHECK, root, |_| true)?;
    for path in &paths {
        let from = repository::working_file(CHECK, root, path)?;
        let to = tree.join(path);
        if let Some(parent) = to.parent() {
            fs::create_dir_all(parent).map_err(Error::path_io("create copy directory", parent))?;
        }
        fs::copy(&from, &to).map_err(Error::path_io("copy working file", &from))?;
    }
    Ok(())
}

/// 1 January 2100, counted from 1970: 130 years with 32 leap days.
const YEAR_2100: Duration = Duration::from_hours((130 * 365 + 32) * 24);

/// Writes `text` to the copied file at `path` so that cargo builds it
/// again. Cargo takes a source for unchanged unless it is newer than the
/// last build. The file is therefore dated 2100: later than any build,
/// whatever the clock does between two runs and however coarse the times
/// are that the file system keeps.
fn write_for_rebuild(path: &Path, text: &str) -> Result<(), Error> {
    let dated = || {
        fs::write(path, text)?;
        // A second handle: Windows may set the time of the write only when
        // the first is closed.
        let file = fs::File::options().write(true).open(path)?;
        file.set_modified(UNIX_EPOCH + YEAR_2100)
    };
    dated().map_err(Error::path_io("write copied file", path))
}

/// Applies each plant to `tree` in turn, with `run` running the tests of
/// the plants it is given on the tree as it then stands. Returns a line for
/// each plant that starts with its verdict.
///
/// # Errors
///
/// Returns the plants that do not apply, before anything runs; that the
/// tests were not green at the end; or why a file or the runner failed,
/// which ends the probe. If a file cannot be restored after a run that gave
/// a report, that is all it says, even if the report was of a failed build.
fn probe(
    tree: &Path,
    plants: &[Plant],
    mut run: impl FnMut(&[&Plant]) -> Result<Ended, Error>,
) -> Result<Vec<String>, Error> {
    let mut edits = Vec::new();
    let mut refused = Vec::new();
    for plant in plants {
        let path = tree.join(&plant.file);
        let original = match fs::read_to_string(&path) {
            Ok(text) => text,
            Err(error) if error.kind() == ErrorKind::NotFound => {
                refused.push(format!("no result: {plant}: there is no {}", plant.file));
                continue;
            }
            Err(error) => return Err(Error::path_io("read guarded file", &path)(error)),
        };
        match plant.apply(&original) {
            Ok(planted) => edits.push((plant, path, original, planted)),
            Err(reason) => refused.push(reason),
        }
    }
    if !refused.is_empty() {
        return Err(Error::rules(CHECK, &refused));
    }

    let before = run(&plants.iter().collect::<Vec<_>>())?;
    let mut green = Vec::new();
    let mut verdicts = Vec::new();
    for (plant, path, original, planted) in &edits {
        let plant = *plant;
        verdicts.push(match before.outcome(plant) {
            Outcome::Passed => {
                green.push(plant);
                write_for_rebuild(path, planted)?;
                let ended = run(&[plant]);
                let restored = write_for_rebuild(path, original);
                let ended = ended?;
                restored?;
                match ended.outcome(plant) {
                    Outcome::Failed => format!("caught: {plant}: its test failed"),
                    Outcome::Passed => format!(
                        "survived: {plant}: its test passed, or this build has no {}",
                        plant.file
                    ),
                    Outcome::Unproven(reason) => format!("no result: {plant}: {reason}"),
                }
            }
            Outcome::Failed => format!("no result: {plant}: red before the plant"),
            Outcome::Unproven(reason) => {
                format!("no result: {plant}: before the plant, {reason}")
            }
        });
    }

    // Until the tests are green again, a plant may have outlived its own
    // run, and no verdict stands.
    if !green.is_empty() {
        let after = run(&green)?;
        let restored = after.code == Some(0)
            && green
                .iter()
                .all(|plant| after.outcome(plant) == Outcome::Passed);
        if !restored {
            let reason = "no result: the tests were not green after the plants were taken out";
            return Err(Error::unverified(CHECK, &[reason]));
        }
    }
    Ok(verdicts)
}

/// Writes the `verdicts` of a probe, then their number if every plant was
/// caught.
///
/// # Errors
///
/// Returns the plants not caught, as [`Error::Unverified`] if none was seen
/// caught or surviving; or, if all were caught, why the report could not be
/// written.
fn report(mut verdicts: Vec<String>, output: &mut impl Write) -> Result<(), Error> {
    let written = verdicts
        .iter()
        .try_for_each(|verdict| writeln!(output, "{CHECK}: {verdict}"));
    if verdicts
        .iter()
        .all(|verdict| verdict.starts_with("no result: "))
    {
        return Err(Error::unverified(CHECK, &verdicts));
    }
    let plants = verdicts.len();
    verdicts.retain(|verdict| !verdict.starts_with("caught: "));
    if !verdicts.is_empty() {
        return Err(Error::rules(CHECK, &verdicts));
    }
    written
        .and_then(|()| writeln!(output, "{CHECK}: {plants} plants caught"))
        .map_err(Error::io("report plant"))
}
