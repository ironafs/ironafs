// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The record of planted defects: for each guard the file, the text the
//! plant replaces, its replacement and the test that must fail.
//!
//! An entry is six `key: value` lines in the order of [`KEYS`]. Entries
//! are separated by empty lines or `#` comments. A line this reader cannot
//! read exactly is refused, never skipped, since a skipped plant would go
//! unprobed while the command still passed.

use std::collections::BTreeSet;
use std::fmt;
use std::path::Path;

use super::CHECK;
use crate::repository;

#[cfg(test)]
mod tests;

const KEYS: [&str; 6] = ["guard", "file", "anchor", "change", "package", "test"];

/// One guard's planted defect.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Plant {
    /// The line of the record where the entry starts.
    pub(super) line: usize,
    /// What the guard refuses, in a few words.
    pub(super) guard: String,
    /// The guarded source file, relative to the repository root.
    pub(super) file: String,
    /// The text the plant replaces, which occurs once in the file.
    pub(super) anchor: String,
    /// What replaces it.
    pub(super) change: String,
    /// The package that holds the test.
    pub(super) package: String,
    /// The test's full name within its binary.
    pub(super) test: String,
}

impl fmt::Display for Plant {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "line {}: {} ({} {})",
            self.line, self.guard, self.package, self.test
        )
    }
}

impl Plant {
    /// `text` with the anchor replaced.
    ///
    /// # Errors
    ///
    /// Returns the refusal if the anchor does not occur exactly once.
    pub(super) fn apply(&self, text: &str) -> Result<String, String> {
        // `str::matches` would pass over an overlapping occurrence.
        let found = text
            .char_indices()
            .filter_map(|(at, _)| text.get(at..))
            .filter(|rest| rest.starts_with(&self.anchor));
        match found.count() {
            1 => Ok(text.replacen(&self.anchor, &self.change, 1)),
            count => Err(format!(
                "no result: {self}: the anchor occurs {count} times in {}, not once",
                self.file
            )),
        }
    }
}

/// Reads the record.
///
/// # Errors
///
/// Returns every refused entry, in order, or that there is none.
pub(super) fn parse(text: &str) -> Result<Vec<Plant>, Vec<String>> {
    let lines: Vec<(usize, &str)> = (1..).zip(text.lines()).collect();
    let mut plants = Vec::new();
    let mut refused = Vec::new();
    let mut guards = BTreeSet::new();
    for block in lines
        .split(|(_, line)| line.is_empty() || line.starts_with('#'))
        .filter(|block| !block.is_empty())
    {
        match entry(block) {
            Ok(plant) if !guards.insert(plant.guard.clone()) => refused.push(format!(
                "line {}: guard {:?} is recorded twice",
                plant.line, plant.guard
            )),
            Ok(plant) => plants.push(plant),
            Err(reason) => refused.push(reason),
        }
    }
    if plants.is_empty() && refused.is_empty() {
        refused.push("the record holds no plant".to_owned());
    }
    if refused.is_empty() {
        Ok(plants)
    } else {
        Err(refused)
    }
}

/// Reads one entry from its numbered lines.
fn entry(block: &[(usize, &str)]) -> Result<Plant, String> {
    let mut lines = block.iter();
    let start = block.first().map_or(0, |(line, _)| *line);
    let mut values = KEYS.map(|_| String::new());
    for (key, value) in KEYS.iter().zip(&mut values) {
        let Some((line, text)) = lines.next() else {
            return Err(format!("line {start}: the entry has no {key}"));
        };
        text.strip_prefix(key)
            .and_then(|rest| rest.strip_prefix(": "))
            .filter(|found| !found.is_empty() && found.trim() == *found)
            .ok_or_else(|| format!("line {line}: expected `{key}: <text>`"))?
            .clone_into(value);
    }
    if let Some((line, _)) = lines.next() {
        return Err(format!("line {line}: more lines than an entry has"));
    }
    let [guard, file, anchor, change, package, test] = values;
    if repository::checked(CHECK, &file).is_err() {
        return Err(format!(
            "line {start}: unsupported repository path {file:?}"
        ));
    }
    if !guarded_source(&file) {
        return Err(format!(
            "line {start}: {file:?} is no Rust source of a crate, or is test code"
        ));
    }
    if anchor == change {
        return Err(format!("line {start}: the change is the anchor itself"));
    }
    // Both names go into a nextest filter, where other characters have a
    // meaning of their own, and the package into an argument.
    let word = |byte: u8| byte.is_ascii_alphanumeric() || byte == b'_';
    if package.starts_with('-') || !package.bytes().all(|byte| word(byte) || byte == b'-') {
        return Err(format!("line {start}: {package:?} is no package name"));
    }
    if !test.bytes().all(|byte| word(byte) || byte == b':') {
        return Err(format!("line {start}: {test:?} is no test name"));
    }
    Ok(Plant {
        line: start,
        guard,
        file,
        anchor,
        change,
        package,
        test,
    })
}

/// Whether `file` is what a plant may change: a `.rs` file under a crate's
/// `src`, but no `tests.rs` and nothing in a `tests` directory, where a
/// change could make the named test fail by itself. Only the path is
/// looked at, so test code inside another source file is not refused.
fn guarded_source(file: &str) -> bool {
    let mut parts = file.split('/');
    parts.next() == Some("crates")
        && parts.nth(1) == Some("src")
        && Path::new(file).extension() == Some("rs".as_ref())
        && !parts.any(|part| matches!(part, "tests" | "tests.rs"))
}
