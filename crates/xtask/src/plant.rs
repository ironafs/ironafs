// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! `cargo xtask plant`: applies each recorded defect to the guard it
//! breaks and checks that the named test turns red (testing.md 5.2.8, N2).
//!
//! [`record`] reads the plants from `tests/planted-defects.txt`. They are
//! applied only to a private copy of the working files below the build
//! directory. The working files are never written, so a run that is killed
//! leaves at most that copy behind.
//!
//! The named tests first run unplanted, together. Then each plant goes in
//! alone, its one test runs, and the original text goes back. The tests
//! run unplanted once more at the end. Every run builds the same packages
//! in the same way, so the plant is the only difference between a green
//! run and a red one. A plant is caught only if its test was green before
//! and after, and failed by a panic, as [`nextest`] judges it. Everything
//! else fails the command: a plant whose test still passes survived, and
//! an ending that proves neither is no result.

mod nextest;
mod record;
mod self_test;

use std::fs;
use std::io::Write;
use std::path::Path;

use crate::{Error, repository};
use nextest::{Ended, Outcome};
use record::Plant;

#[cfg(test)]
mod tests;

const CHECK: &str = "plant";

/// The record, relative to the repository root.
const RECORD: &str = "tests/planted-defects.txt";

/// Applies every recorded plant, or with `self_test` proves on a small
/// crate that each way a plant can end gets its own verdict.
///
/// # Errors
///
/// Returns every plant not caught, or why the probe could not run.
pub(super) fn run(self_test: bool, output: &mut impl Write) -> Result<(), Error> {
    repository::with_scratch(CHECK, |root, scratch| {
        if self_test {
            return self_test::run(scratch, output);
        }
        let path = repository::working_file(CHECK, root, RECORD)?;
        let text =
            fs::read_to_string(&path).map_err(Error::path_io("read planted defects", &path))?;
        let plants = record::parse(&text).map_err(|refused| Error::rules(CHECK, &refused))?;
        probe_copy(root, scratch, &plants, output)
    })
}

/// Probes `plants` on a copy of the working files of `root`, made and
/// built below `scratch`.
///
/// # Errors
///
/// As [`run`].
fn probe_copy(
    root: &Path,
    scratch: &Path,
    plants: &[Plant],
    output: &mut impl Write,
) -> Result<(), Error> {
    let tree = scratch.join("tree");
    let build = scratch.join("build");
    copy_working_files(root, &tree)?;
    let packages = plants.iter().map(|plant| plant.package.as_str()).collect();
    probe(
        &tree,
        plants,
        |tests| nextest::run(&tree, &build, &packages, tests),
        output,
    )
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

/// Applies each plant to `tree` in turn, with `run` running the tests of
/// the plants it is given on the tree as it then stands.
///
/// # Errors
///
/// Returns the plants that do not apply, before anything runs; the plants
/// not caught; or why a file or the runner failed, which ends the probe.
fn probe(
    tree: &Path,
    plants: &[Plant],
    mut run: impl FnMut(&[&Plant]) -> Result<Ended, Error>,
    output: &mut impl Write,
) -> Result<(), Error> {
    let mut edits = Vec::new();
    let mut refused = Vec::new();
    for plant in plants {
        let path = tree.join(&plant.file);
        let original =
            fs::read_to_string(&path).map_err(Error::path_io("read guarded file", &path))?;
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
                let write = |text: &str| {
                    fs::write(path, text).map_err(Error::path_io("write copied file", path))
                };
                write(planted)?;
                let ended = run(&[plant]);
                write(original)?;
                match ended?.outcome(plant) {
                    Outcome::Panicked(at) => format!("caught: {plant}: panicked at {at}"),
                    Outcome::Passed => format!(
                        "survived: {plant}: its test passed, or this build has no {}",
                        plant.file
                    ),
                    Outcome::Unproven(reason) => format!("no result: {plant}: {reason}"),
                }
            }
            Outcome::Panicked(at) => {
                format!("no result: {plant}: red before the plant, panicked at {at}")
            }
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
            return Err(Error::rules(CHECK, &[reason]));
        }
    }
    for verdict in &verdicts {
        writeln!(output, "{CHECK}: {verdict}").map_err(Error::io("report plant"))?;
    }
    verdicts.retain(|verdict| !verdict.starts_with("caught: "));
    if !verdicts.is_empty() {
        return Err(Error::rules(CHECK, &verdicts));
    }
    writeln!(output, "{CHECK}: {} plants caught", plants.len()).map_err(Error::io("report plant"))
}
