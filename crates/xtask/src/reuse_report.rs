// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The reuse and consistency inventory. Lines starting with # give the
//! resolved base..head (or WORKTREE) and ranking policy. Other rows use tabs.
//!
//! - An item row holds status, "path:line owner name", kind, start..end,
//!   "floor=N cap=N cut=N" and, for a move, the old identity and span.
//!   Split the second field from the right at its last two spaces. The
//!   owner is - at file scope. Percent signs and ASCII whitespace in owners
//!   are percent-encoded. Line numbers start at one. Spans count
//!   characters from zero, excluding the end. The identity includes the
//!   span, even when two bindings share a line, name and owner.
//! - Each following indented row holds a score and the candidate's same
//!   three identity fields. Only added and changed definitions are ranked.
//!   Removed items use base coordinates. All other rows use the head.
//! - A manual row gives a path requiring comparison by the reviewer,
//!   including changed Rust files without a changed supported item.
//!
//! Type rows cover structs, unions, enums and type aliases. A trait
//! defines an interface and serves as an enclosing scope only. Its
//! methods, associated constants and associated types get their own rows.
//!
//! This is a lexical inventory. It does not expand macros, resolve type
//! aliases or evaluate constant expressions. It reads complete written
//! `let` statements in macro token trees, skipping closure fragments that
//! end at a delimiter without a semicolon. Conditional `let` operands
//! also fall outside the inventory of named closure statements.

mod items;
mod score;
mod self_test;
mod tree;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::io::Write;
use std::path::{Path, PathBuf};

use crate::Error;
use crate::fixture;
use items::{Entry, Site};
use score::{CAP, FLOOR, Index};
use tree::{git_text, report};

#[cfg(test)]
mod tests;

const CHECK: &str = "reuse-report";
type Sources = BTreeMap<String, String>;

/// A committed range, an author's checkout against a commit, or planted cases.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Mode {
    Range(String, String),
    Worktree(String),
    SelfTest,
}

fn refusal(detail: impl Into<String>) -> Error {
    Error::rule(CHECK, detail)
}

/// Write only a complete comparison, or run the fixture checks.
///
/// # Errors
///
/// Returns an error on any missing input, unreadable item or failed tool.
pub(super) fn run(mode: &Mode, output: &mut impl Write) -> Result<(), Error> {
    let (base, head) = match mode {
        Mode::Range(base, head) => (base, Some(head.as_str())),
        Mode::Worktree(base) => (base, None),
        Mode::SelfTest => {
            let workspace = crate::metadata::load(None, &[])?;
            return self_test::run(&workspace.root, &workspace.target_dir, output);
        }
    };
    let root = PathBuf::from(
        git_text(Path::new("."), &["rev-parse", "--show-toplevel"])?.trim_end_matches(['\r', '\n']),
    );
    let root = root
        .canonicalize()
        .map_err(Error::path_io("locate repository", &root))?;
    let executable = std::env::current_exe().map_err(Error::io("locate xtask"))?;
    let scratch = fixture::fresh_dir(fixture::build_dir_of(&executable)?, CHECK)?;
    let result = report(&root, &scratch, base, head);
    fixture::remove_dir(&scratch)?;
    output
        .write_all(result?.as_bytes())
        .map_err(Error::io("write reuse report"))
}

impl Site {
    fn identity(&self) -> String {
        let mut owner = String::new();
        for ch in self.owner.chars() {
            if ch == '%' || ch.is_ascii_whitespace() {
                let _ = write!(owner, "%{:02X}", u32::from(ch));
            } else {
                owner.push(ch);
            }
        }
        format!(
            "{}:{} {} {}\t{}\t{}..{}",
            self.path, self.line, owner, self.name, self.kind, self.start, self.end
        )
    }
    fn same_binding(&self, other: &Self) -> bool {
        self.path == other.path
            && self.owner == other.owner
            && self.name == other.name
            && self.kind == other.kind
    }
}

struct Change<'a> {
    entry: &'a Entry,
    status: &'static str,
    from: Option<&'a Site>,
}

/// Keep a longest increasing subsequence of unchanged items that stayed
/// on the same side of every edited neighbour. Growing an edited body
/// shifts the following offsets without moving those items.
fn stationary(pairs: &[(&Entry, &Entry)], edits: &[(usize, usize)]) -> BTreeSet<usize> {
    let mut tails: Vec<usize> = Vec::new();
    let mut previous = BTreeMap::new();
    for (old, new) in pairs {
        let offset = old.site.start;
        if edits
            .iter()
            .any(|&(before, after)| (offset < before) != (new.site.start < after))
        {
            continue;
        }
        let pos = tails.partition_point(|end| *end < offset);
        if let Some(before) = pos.checked_sub(1).and_then(|i| tails.get(i)) {
            previous.insert(offset, *before);
        }
        if let Some(end) = tails.get_mut(pos) {
            *end = offset;
        } else {
            tails.push(offset);
        }
    }
    std::iter::successors(tails.last().copied(), |end| previous.get(end).copied()).collect()
}

/// Reserve unchanged occurrences first. Each old occurrence can account
/// for only one head occurrence, even for shadowed locals with equal names.
fn changes<'a>(
    before: &'a [Entry],
    after: &'a [Entry],
    paths: &BTreeSet<String>,
) -> Vec<Change<'a>> {
    let mut old: Vec<_> = before.iter().collect();
    let mut remaining = Vec::new();
    let mut paired = BTreeMap::<&str, Vec<_>>::new();
    let mut result = Vec::new();
    for entry in after.iter().filter(|item| paths.contains(&item.site.path)) {
        if let Some(pos) = old
            .iter()
            .position(|prior| entry.site.same_binding(&prior.site) && prior.exact == entry.exact)
        {
            paired
                .entry(&entry.site.path)
                .or_default()
                .push((old.remove(pos), entry));
        } else {
            remaining.push(entry);
        }
    }
    // An edited original may coexist with an exact copy of its old body.
    // Only a binding that disappeared can supply a move.
    let mut edits = BTreeMap::<&str, Vec<_>>::new();
    let mut unpaired = Vec::new();
    for entry in remaining {
        if let Some(pos) = old
            .iter()
            .position(|prior| entry.site.same_binding(&prior.site))
        {
            edits
                .entry(&entry.site.path)
                .or_default()
                .push((old.remove(pos).site.start, entry.site.start));
            result.push(Change {
                entry,
                status: if entry.declaration {
                    "declaration"
                } else {
                    "changed"
                },
                from: None,
            });
        } else {
            unpaired.push(entry);
        }
    }
    for (path, pairs) in paired {
        let kept = stationary(&pairs, edits.get(path).map_or(&[], Vec::as_slice));
        for (prior, entry) in pairs {
            if !kept.contains(&prior.site.start) {
                result.push(Change {
                    entry,
                    status: "moved",
                    from: Some(&prior.site),
                });
            }
        }
    }
    for entry in unpaired {
        if let Some(pos) = old.iter().position(|prior| prior.exact == entry.exact) {
            result.push(Change {
                entry,
                status: "moved",
                from: Some(&old.remove(pos).site),
            });
        } else {
            result.push(Change {
                entry,
                status: if entry.declaration {
                    "declaration"
                } else {
                    "added"
                },
                from: None,
            });
        }
    }
    result.extend(old.into_iter().map(|entry| Change {
        entry,
        status: "removed",
        from: None,
    }));
    result.sort_by_key(|change| &change.entry.site);
    result
}

fn compare(base: &Sources, head: &Sources, paths: &BTreeSet<String>) -> Result<String, Error> {
    let mut before = Vec::new();
    let mut after = Vec::new();
    for (path, source) in base {
        if paths.contains(path) {
            before.extend(items::read(path, source)?);
        } else if head.get(path) != Some(source) {
            return Err(refusal(format!("missing base path {path}")));
        }
    }
    for (path, source) in head {
        if !paths.contains(path) && !base.contains_key(path) {
            return Err(refusal(format!("missing head path {path}")));
        }
        after.extend(items::read(path, source)?);
    }
    let changes = changes(&before, &after, paths);
    let index = changes
        .iter()
        .any(|row| matches!(row.status, "added" | "changed"))
        .then(|| Index::new(&after));
    let mut result = score::legend();
    let mut rows = changes.into_iter().peekable();
    for path in paths {
        if rows.peek().is_none_or(|row| row.entry.site.path != *path) {
            let _ = writeln!(result, "manual\t{path}");
        }
        while let Some(change) = rows.next_if(|row| row.entry.site.path == *path) {
            let (hits, cut) = index
                .as_ref()
                .filter(|_| matches!(change.status, "added" | "changed"))
                .map_or_else(Default::default, |index| index.rank(change.entry));
            let _ = write!(
                result,
                "{}\t{}\tfloor={FLOOR} cap={CAP} cut={cut}",
                change.status,
                change.entry.site.identity()
            );
            if let Some(old) = change.from {
                let _ = write!(result, "\tfrom={}", old.identity());
            }
            result.push('\n');
            for (score, other) in hits {
                let _ = writeln!(result, "  {score}\t{}", other.site.identity());
            }
        }
    }
    if let Some(missing) = rows.next() {
        return Err(refusal(format!(
            "unreported item {}",
            missing.entry.site.identity()
        )));
    }
    Ok(result)
}
