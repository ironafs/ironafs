// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the coverage report covers: the workspace's libraries, each in one
//! table, less the files of the exclusion list.

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use super::CHECK;
use crate::deps::{CRATES, Kind};
use crate::metadata::Workspace;
use crate::rust_source::{self, Token, cfg_test_attribute, ident, is_punct};
use crate::{Error, bans};

#[cfg(test)]
mod tests;

/// The exclusion list, from the repository's root.
pub(super) const LIST: &str = "tests/coverage/exclusions.txt";

/// The directories of generated codec files, from the repository's root,
/// each ending in `/`. The change that adds a codec generator names its
/// output here.
const GENERATED: &[&str] = &[];

/// The report's tables, in order (testing specification 5.4, point 3).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Table {
    /// Hand-written code of the pure decoder and state-machine crates.
    Pure,
    /// Generated codec files, whatever their crate.
    Generated,
    /// The composition, the drivers and the operating-system layers.
    System,
    /// Everything else.
    Other,
}

/// A workspace crate's library.
#[derive(Debug)]
pub(super) struct Library {
    pub(super) name: String,
    /// The directory of its root file, from the repository's root, ending
    /// in `/`.
    pub(super) dir: String,
    /// The table of its hand-written code.
    pub(super) table: Table,
    /// Why it is not measured, if it is not.
    pub(super) unmeasured: Option<&'static str>,
}

#[derive(Debug)]
pub(super) struct Scope {
    /// Every workspace crate's directory, written as a library's is.
    pub(super) packages: Vec<String>,
    pub(super) libraries: Vec<Library>,
    /// The files of the exclusion list.
    pub(super) excluded: BTreeSet<String>,
    pub(super) generated: &'static [&'static str],
}

impl Scope {
    /// This repository's scope.
    ///
    /// # Errors
    ///
    /// As [`Scope::read`], or if the exclusion list cannot be read.
    pub(super) fn of_repository(workspace: &Workspace) -> Result<Self, Error> {
        let path = workspace.root.join(LIST);
        let list =
            fs::read_to_string(&path).map_err(Error::path_io("read coverage exclusions", &path))?;
        Self::read(workspace, CRATES, GENERATED, &list)
    }

    /// Reads the workspace's libraries and checks the exclusion list `list`
    /// against their source.
    ///
    /// # Errors
    ///
    /// Returns every library that `crates` does not name exactly once,
    /// every line of the list without a reason or a library's file, and
    /// every module file declared under exactly `#[cfg(test)]` that the
    /// list lacks; or why the source could not be read.
    pub(super) fn read(
        workspace: &Workspace,
        crates: &[(&str, Kind)],
        generated: &'static [&'static str],
        list: &str,
    ) -> Result<Self, Error> {
        let mut violations = Vec::new();
        let mut packages = Vec::new();
        let mut libraries = Vec::new();
        let mut sources = BTreeSet::new();
        let mut test_only = Vec::new();
        for member in &workspace.members {
            packages.push(slashed(workspace, &member.dir)? + "/");
            let (Some(root), Some(dir)) = (&member.lib_root, member.lib_dir()) else {
                continue;
            };
            let name = member.name.clone();
            let kinds: Vec<Kind> = crates
                .iter()
                .filter(|(entry, _)| *entry == name)
                .map(|(_, kind)| *kind)
                .collect();
            if let [kind] = *kinds {
                libraries.push(Library {
                    dir: slashed(workspace, dir)? + "/",
                    table: table_of(&name, kind),
                    unmeasured: unmeasured(&name, kind),
                    name,
                });
            } else {
                let count = kinds.len();
                violations.push(format!("crate `{name}` is in {count} coverage tables"));
            }
            let mut files = Vec::new();
            rust_source::files(dir, &|_| false, &mut files)?;
            for file in files {
                let source = slashed(workspace, &file)?;
                if is_test_file(&source) {
                    continue;
                }
                let tokens = rust_source::read(&file)?
                    .map_err(|reason| Error::rule(CHECK, format!("{source}: {reason}")))?;
                let children = if file == *root {
                    dir.to_path_buf()
                } else {
                    file.with_extension("")
                };
                for module in test_modules(&tokens) {
                    let [flat, _] = rust_source::module_candidates(&children, module);
                    test_only.push(slashed(workspace, &flat)?);
                }
                sources.insert(source);
            }
        }
        let excluded = read_list(list, &sources, &mut violations);
        for file in test_only {
            if !excluded.contains(&file) {
                violations.push(format!("{file} is test code that {LIST} does not name"));
            }
        }
        if !violations.is_empty() {
            return Err(Error::rules(CHECK, &violations));
        }
        Ok(Self {
            packages,
            libraries,
            excluded,
            generated,
        })
    }

    /// The tool's file-name pattern for the excluded files, if there are
    /// any. It starts at a `/`, not at the repository's root, whose name
    /// could hold characters the pattern would have to escape.
    pub(super) fn ignore_pattern(&self) -> Option<String> {
        let names: Vec<&str> = self.excluded.iter().map(String::as_str).collect();
        (!names.is_empty()).then(|| format!("/({})$", names.join("|").replace('.', "[.]")))
    }
}

/// A path as the export and the list write it: from the repository's root,
/// with `/` between its parts.
fn slashed(workspace: &Workspace, path: &Path) -> Result<String, Error> {
    workspace
        .shown(path)
        .to_str()
        .map(|text| text.replace('\\', "/"))
        .ok_or(Error::UnexpectedOutput("cargo metadata"))
}

/// The table of a crate's hand-written code. `ironafs-time` and
/// `ironafs-crypto` are pure, but neither decodes nor holds a state machine.
fn table_of(name: &str, kind: Kind) -> Table {
    match kind {
        Kind::Pure if matches!(name, "ironafs-time" | "ironafs-crypto") => Table::Other,
        Kind::Pure => Table::Pure,
        Kind::Composition | Kind::Driver | Kind::Layer => Table::System,
        Kind::Binary | Kind::Automation | Kind::TestOnly => Table::Other,
    }
}

fn unmeasured(name: &str, kind: Kind) -> Option<&'static str> {
    if name == bans::CANARY {
        Some("it has no code without its `planted` feature")
    } else if kind == Kind::Layer {
        Some("its venue tests do not run instrumented")
    } else {
        None
    }
}

/// Whether a path is a unit-test file or lies in a test directory (coding
/// standards rule 15). The tool leaves these out by itself.
pub(super) fn is_test_file(path: &str) -> bool {
    path.split('/')
        .any(|part| matches!(part, "tests" | "tests.rs"))
}

/// The modules in files of their own that `tokens` declares under exactly
/// `#[cfg(test)]`, `tests` left out.
fn test_modules(tokens: &[Token]) -> impl Iterator<Item = &str> {
    (0..tokens.len()).filter_map(|hash| {
        let gate = cfg_test_attribute(tokens, hash).filter(|gate| !gate.inner)?;
        // More attributes and a visibility may stand before `mod`, and none
        // of them holds a `;` or a brace.
        let at = (gate.end..tokens.len())
            .take_while(|&at| !is_punct(tokens, at, ';') && !is_punct(tokens, at, '{'))
            .find(|&at| ident(tokens.get(at)) == Some("mod"))?;
        let name = ident(tokens.get(at + 1))?;
        (is_punct(tokens, at + 2, ';') && name != "tests").then_some(name)
    })
}

/// Reads the exclusion list, whose every line must give a reason and name
/// one of `sources`.
fn read_list(
    list: &str,
    sources: &BTreeSet<String>,
    violations: &mut Vec<String>,
) -> BTreeSet<String> {
    let mut excluded = BTreeSet::new();
    for line in list.lines().map(str::trim) {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let (path, reason) = line.split_once('#').unwrap_or((line, ""));
        let path = path.trim();
        if reason.trim().is_empty() {
            violations.push(format!("{LIST}: {path} has no reason"));
        }
        if !sources.contains(path) {
            violations.push(format!("{LIST}: {path} is not a library source file"));
        }
        excluded.insert(path.to_owned());
    }
    excluded
}
