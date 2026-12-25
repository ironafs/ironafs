// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! From the tool's JSON export to the report.
//!
//! The export is LLVM's coverage export in its summary-only form, which has
//! one summary for each source file and no function records, with the tool's
//! version added. It is another program's output: a field that is missing or
//! is not what it should be is refused, never read as zero.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;

use super::CHECK;
use super::scope::{Library, Scope, Table, is_test_file};
use crate::json::{self, Value};
use crate::{Error, repository};

#[cfg(test)]
mod tests;

/// The pinned version of cargo-llvm-cov.
pub(super) const TOOL_VERSION: &str = "0.9.1";

const EXPORT_TYPE: &str = "llvm.coverage.json.export";

/// The measures reported, as the export names them and in the order of
/// [`Figures`].
const MEASURES: [&str; 3] = ["lines", "regions", "functions"];

type Figures = [Counts; MEASURES.len()];

/// The figures of each table's crates.
type Totals<'a> = BTreeMap<(Table, &'a str), Figures>;

/// How many items there are, and how many of them ran and did not.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Counts {
    count: u64,
    covered: u64,
    uncovered: u64,
}

impl Counts {
    fn read(summary: &Value, measure: &str) -> Option<Self> {
        let measure = summary.get(measure)?;
        let number = |key| match measure.get(key)? {
            Value::Number(text) => text.parse::<u64>().ok(),
            _ => None,
        };
        let (count, covered) = (number("count")?, number("covered")?);
        Some(Self {
            count,
            covered,
            uncovered: count.checked_sub(covered)?,
        })
    }

    fn plus(self, other: Self) -> Option<Self> {
        Some(Self {
            count: self.count.checked_add(other.count)?,
            covered: self.covered.checked_add(other.covered)?,
            uncovered: self.uncovered.checked_add(other.uncovered)?,
        })
    }
}

/// The Markdown report of `export`, measured on `target` in the repository
/// at `root`.
///
/// # Errors
///
/// Returns why the export cannot be read, or every violation in it.
pub(super) fn report(
    scope: &Scope,
    root: &str,
    target: &str,
    export: &str,
) -> Result<String, Error> {
    let files = parse(export).map_err(|reason| Error::rule(CHECK, reason))?;
    let totals = tabulate(scope, root, &files).map_err(|found| Error::rules(CHECK, &found))?;
    Ok(render(scope, target, &totals))
}

/// Each source file of the export, with its absolute path.
fn parse(text: &str) -> Result<Vec<(String, Figures)>, String> {
    let export = json::parse(text).map_err(|error| format!("the export is not JSON: {error}"))?;
    let found = export.get("type").and_then(Value::as_str);
    if found != Some(EXPORT_TYPE) {
        return Err(format!("the export's type is {found:?}, not {EXPORT_TYPE}"));
    }
    let version = export
        .get("cargo_llvm_cov")
        .and_then(|it| it.get("version"));
    let version = version.and_then(Value::as_str);
    if version != Some(TOOL_VERSION) {
        return Err(format!(
            "the export is from tool version {version:?}, not {TOOL_VERSION}"
        ));
    }
    let Some([data]) = export.get("data").and_then(Value::as_array) else {
        return Err("the export's `data` is not one item".to_owned());
    };
    // The records of functions would go unread, one without a file's
    // summary among them.
    if data.get("functions").is_some() {
        return Err("the export has function records, so it is not summary-only".to_owned());
    }
    let files = data.get("files").and_then(Value::as_array);
    let files = files.ok_or("the export has no `files`")?;
    if files.is_empty() {
        return Err("the export is empty: no file was measured".to_owned());
    }
    files.iter().map(file).collect()
}

fn file(value: &Value) -> Result<(String, Figures), String> {
    let path = value.get("filename").and_then(Value::as_str);
    let path = path.ok_or("the export has a file without a name")?;
    let mut figures = Figures::default();
    for (counts, measure) in figures.iter_mut().zip(MEASURES) {
        *counts = value
            .get("summary")
            .and_then(|summary| Counts::read(summary, measure))
            .ok_or_else(|| format!("{path}: `{measure}` is not a part of a count"))?;
    }
    Ok((path.to_owned(), figures))
}

/// Adds each library file to its crate's figures. A file outside the
/// repository, or a crate's code outside its library (a binary, a build
/// script), is left out.
///
/// # Errors
///
/// Returns every path that is not plain or comes twice, every test file,
/// excluded file and file of no crate, every sum out of range, and every
/// measured crate without a hand-written line.
fn tabulate<'a>(
    scope: &'a Scope,
    root: &str,
    files: &[(String, Figures)],
) -> Result<Totals<'a>, Vec<String>> {
    let mut violations = Vec::new();
    let mut seen = BTreeSet::new();
    let mut totals = Totals::new();
    for (path, figures) in files {
        let plain = path
            .strip_prefix('/')
            .is_some_and(|rest| repository::checked(CHECK, rest).is_ok());
        if !plain {
            violations.push(format!("{path:?} is not a plain absolute path"));
            continue;
        }
        let inside = path.strip_prefix(root.trim_end_matches('/'));
        let Some(source) = inside.and_then(|rest| rest.strip_prefix('/')) else {
            continue;
        };
        if !seen.insert(source) {
            violations.push(format!("{source} is in the export twice"));
            continue;
        }
        if is_test_file(source) {
            violations.push(format!("test file {source} is counted as covered code"));
            continue;
        }
        if scope.excluded.contains(source) {
            violations.push(format!("excluded file {source} is in the export"));
            continue;
        }
        if !scope.packages.iter().any(|dir| source.starts_with(dir)) {
            violations.push(format!("{source} belongs to no workspace crate"));
            continue;
        }
        let library = scope.libraries.iter().find_map(|library| {
            let inside = source.strip_prefix(&library.dir)?;
            (inside != "main.rs" && !inside.starts_with("bin/")).then_some(library)
        });
        let Some(library) = library.filter(|library| library.unmeasured.is_none()) else {
            continue;
        };
        let generated = scope.generated.iter().any(|dir| source.starts_with(dir));
        let table = if generated {
            Table::Generated
        } else {
            library.table
        };
        let total = totals.entry((table, library.name.as_str())).or_default();
        for (sum, counts) in total.iter_mut().zip(figures) {
            match sum.plus(*counts) {
                Some(next) => *sum = next,
                None => violations.push(format!("{source}: a sum of its crate is out of range")),
            }
        }
    }
    for library in &scope.libraries {
        let own = totals.get(&(library.table, library.name.as_str()));
        if library.unmeasured.is_none() && own.is_none_or(|[lines, ..]| lines.count == 0) {
            violations.push(format!(
                "crate `{}` has no hand-written line in the export",
                library.name
            ));
        }
    }
    if violations.is_empty() {
        Ok(totals)
    } else {
        Err(violations)
    }
}

fn render(scope: &Scope, target: &str, totals: &Totals<'_>) -> String {
    let mut text = format!(
        "# Coverage of library code on {target}\n\n\
         Measured by cargo-llvm-cov {TOOL_VERSION}. Each figure is covered/total.\n\n\
         - Branch coverage is not available: it needs a nightly compiler.\n\
         - Doc-tests are not measured, for the same reason.\n\
         - Code that this target does not build is not measured, and is not in a total.\n\
         - No figure here passes or fails anything.\n"
    );
    for (table, title) in [
        (
            Table::Pure,
            "1. Pure decoders and state machines, hand-written code",
        ),
        (Table::Generated, "2. Generated codec files"),
        (
            Table::System,
            "3. Client, drivers and operating-system layers",
        ),
        (Table::Other, "4. Everything else"),
    ] {
        let mut rows: Vec<String> = totals
            .iter()
            .filter(|((of, _), _)| *of == table)
            .map(|((_, name), figures)| {
                let cells = figures.map(|counts| {
                    let Counts {
                        count,
                        covered,
                        uncovered,
                    } = counts;
                    format!("{covered}/{count} ({uncovered} uncovered)")
                });
                format!(
                    "| {name} | {target} | {} | not available |",
                    cells.join(" | ")
                )
            })
            .collect();
        rows.extend(scope.libraries.iter().filter(|library| library.table == table).filter_map(
            |Library { name, unmeasured, .. }| {
                let why = (*unmeasured)?;
                Some(format!(
                    "| {name} | {target} | not measured: {why} | not measured | not measured | not available |"
                ))
            },
        ));
        rows.sort();
        // Writing to a `String` cannot fail.
        let _ = write!(text, "\n## {title}\n\n");
        if rows.is_empty() {
            text.push_str("The workspace has none yet.\n");
            continue;
        }
        let _ = writeln!(
            text,
            "| Crate | Target | Lines | Regions | Functions | Branches |\n|---|---|---|---|---|---|\n{}",
            rows.join("\n")
        );
    }
    text
}
