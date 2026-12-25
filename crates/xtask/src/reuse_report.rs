// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The reuse and consistency inventory. Lines starting with # give the
//! resolved base..head (or WORKTREE) and ranking policy. Worktree reports
//! append sorted, tab-free # strong lines for displayed matches at or
//! above the threshold and # caller lines for edited helpers. These
//! possible references cover unchanged files, aliases and function
//! values. Trace ambiguous names, indirection, renames and generated
//! calls by hand. Warnings are advisory. Other rows use tabs.
//!
//! - An item row holds status, "path:line owner name", kind, start..end,
//!   "floor=N cap=N cut=N" and, for a paired item, "from=" followed by
//!   its three old identity fields.
//!   Split the second field from the right at its last two spaces. The
//!   owner is - at file scope. Percent signs and ASCII whitespace in owners
//!   are percent-encoded. Line numbers start at one. Spans count
//!   characters from zero, excluding the end. The identity includes the
//!   span, even when two bindings share a line, name and owner.
//! - Each following indented row holds a score and the candidate's same
//!   three identity fields. Only added and changed definitions are ranked.
//!   Removed items use base coordinates. All other rows use the head.
//! - A manual row gives a path requiring comparison by the reviewer,
//!   including changed Rust files without an item row.
//! - Committed ranges contain unranked context rows for unchanged items
//!   touched by a diff hunk, such as a second binding on an edited line.
//!
//! `--require <base> <head>` checks the range from the merge base to the
//! pull request head. In added or modified `docs/reviews/*.md` files,
//! use `## Consistency pass` or `### Consistency pass`, then exactly one
//! `Commit: <40 lowercase hex digits>` line. For every added or changed
//! row, write `- [reuses] <identity> | Calls the existing reader.`
//! Replace `<identity>` with the three fields after the status, keeping
//! both tabs in `path:line owner name<TAB>kind<TAB>start..end`.
//! Use one label (`reuses`, `extends`, `new`, `departure` or `finding`)
//! and a reason. A top score of 100 or more rules out `new`, even in
//! tests and sibling trait implementations. The check covers identities
//! across all sections. Reviewers check actual reuse and the reasons.
//! A reviewed ancestor must agree with the head on all paths in scope,
//! as must their merge bases with the pull request base.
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

mod callers;
mod diff;
mod items;
mod require;
mod score;
mod self_test;
mod tree;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::io::Write;
use std::path::Path;

use crate::Error;
use crate::repository::{self, Sources, git_text};
use callers::Callers;
use items::{Entry, Site};
pub(crate) use require::heading as atx_heading;
use score::{CAP, FLOOR, Index, STRONG};
use tree::report;

#[cfg(test)]
mod tests;

const CHECK: &str = "reuse-report";

/// A committed range, a pull request, an author's checkout or planted cases.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Mode {
    Require(String, String),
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
/// Returns a refusal on an unreadable item, [`Error::Unverified`] on a
/// missing input or a failed tool, or why the report could not be written.
pub(super) fn run(mode: &Mode, output: &mut impl Write) -> Result<(), Error> {
    let text = match mode {
        Mode::Range(base, head) => in_scratch(|root, dir| report(root, dir, base, Some(head))),
        Mode::Worktree(base) => in_scratch(|root, dir| report(root, dir, base, None)),
        Mode::Require(base, head) => in_scratch(|root, dir| require::check(root, dir, base, head)),
        Mode::SelfTest => {
            let workspace =
                crate::metadata::load(None, &[]).map_err(Error::could_not_run(CHECK))?;
            return self_test::run(&workspace.root, &workspace.target_dir, output)
                .map_err(Error::could_not_run(CHECK));
        }
    }?;
    output
        .write_all(text.as_bytes())
        .map_err(Error::io("write reuse report"))
}

/// The text `write` gives at the repository root with private scratch
/// space.
///
/// # Errors
///
/// Returns a refusal, or [`Error::Unverified`] for every other error of
/// `write` and if it could not start.
fn in_scratch(write: impl FnOnce(&Path, &Path) -> Result<String, Error>) -> Result<String, Error> {
    let mut text = String::new();
    repository::with_scratch_settled(CHECK, |root, dir| {
        text = write(root, dir).map_err(Error::could_not_run(CHECK))?;
        Ok(())
    })?;
    Ok(text)
}

impl Site {
    fn binding(&self) -> String {
        let mut owner = String::new();
        for ch in self.owner.chars() {
            if ch == '%' || ch.is_ascii_whitespace() {
                let _ = write!(owner, "%{:02X}", u32::from(ch));
            } else {
                owner.push(ch);
            }
        }
        format!(
            "{owner} {}\t{}\t{}..{}",
            self.name, self.kind, self.start, self.end
        )
    }

    fn identity(&self) -> String {
        format!("{}:{} {}", self.path, self.line, self.binding())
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
    hunks: &BTreeMap<String, diff::Hunks>,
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
            let prior = old.remove(pos);
            edits
                .entry(&entry.site.path)
                .or_default()
                .push((prior.site.start, entry.site.start));
            result.push(Change {
                entry,
                status: if entry.declaration {
                    "declaration"
                } else {
                    "changed"
                },
                from: Some(&prior.site),
            });
        } else {
            unpaired.push(entry);
        }
    }
    for (path, pairs) in paired {
        let kept = stationary(&pairs, edits.get(path).map_or(&[], Vec::as_slice));
        for (prior, entry) in pairs {
            let status = if !kept.contains(&prior.site.start) {
                "moved"
            } else if hunks
                .get(path)
                .is_some_and(|h| h.before.touches(&prior.site) || h.after.touches(&entry.site))
            {
                "context"
            } else {
                continue;
            };
            result.push(Change {
                entry,
                status,
                from: Some(&prior.site),
            });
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
    Ok(Inventory::read(base, head, paths, false)?.rows()?.text)
}

/// The renderer and reader each associate the full head identity with
/// its best displayed candidate, including the absence of a match.
type Rankings = BTreeMap<String, Option<(usize, String)>>;

struct Report {
    text: String,
    ranked: Rankings,
}

/// Source locations and diff spans, before any pairing or ranking.
struct Inventory {
    paths: BTreeSet<String>,
    before: Vec<Entry>,
    after: Vec<Entry>,
    callers: Option<Callers>,
    hunks: BTreeMap<String, diff::Hunks>,
}

impl Inventory {
    fn read(
        base: &Sources,
        head: &Sources,
        paths: &BTreeSet<String>,
        worktree: bool,
    ) -> Result<Self, Error> {
        let mut callers = worktree.then(Callers::default);
        let mut before = Vec::new();
        let mut after = Vec::new();
        for (path, source) in base {
            if paths.contains(path) {
                before.extend(items::read(path, source, None)?);
            } else if head.get(path) != Some(source) {
                return Err(refusal(format!("missing base path {path}")));
            }
        }
        for (path, source) in head {
            if !paths.contains(path) && !base.contains_key(path) {
                return Err(refusal(format!("missing head path {path}")));
            }
            after.extend(items::read(path, source, callers.as_mut())?);
        }
        Ok(Self {
            before,
            after,
            callers,
            paths: paths.clone(),
            hunks: BTreeMap::new(),
        })
    }

    fn render(&self, base: &str, head: &str) -> Result<Report, Error> {
        let mut report = self.rows()?;
        report.text.insert_str(0, &format!("# {base}..{head}\n"));
        Ok(report)
    }

    fn rows(&self) -> Result<Report, Error> {
        let paths = &self.paths;
        let changes = changes(&self.before, &self.after, paths, &self.hunks);
        let index = changes
            .iter()
            .any(|row| matches!(row.status, "added" | "changed"))
            .then(|| Index::new(&self.after));
        let mut result = score::legend();
        let mut ranked = Rankings::new();
        let mut warnings = BTreeSet::new();
        let mut rows = changes.into_iter().peekable();
        for path in paths {
            if rows.peek().is_none_or(|row| row.entry.site.path != *path) {
                let _ = writeln!(result, "manual\t{path}");
            }
            while let Some(change) = rows.next_if(|row| row.entry.site.path == *path) {
                let site = &change.entry.site;
                let id = site.identity();
                if let Some(callers) = &self.callers
                    && change.status == "changed"
                    && matches!(site.kind, "fn" | "closure")
                {
                    callers.warn(site, &self.after, &mut warnings);
                }
                let (hits, cut) = if let Some(index) = &index
                    && matches!(change.status, "added" | "changed")
                {
                    let (hits, cut) = index.rank(change.entry);
                    let top = hits
                        .first()
                        .map(|(score, other)| (*score, other.site.identity()));
                    ranked.insert(id.clone(), top);
                    (hits, cut)
                } else {
                    (Vec::new(), 0)
                };
                let _ = write!(
                    result,
                    "{}\t{id}\tfloor={FLOOR} cap={CAP} cut={cut}",
                    change.status
                );
                if let Some(old) = change.from {
                    let _ = write!(result, "\tfrom={}", old.identity());
                }
                result.push('\n');
                for (score, other) in hits {
                    let candidate = other.site.identity();
                    let _ = writeln!(result, "  {score}\t{candidate}");
                    if self.callers.is_some() && score >= STRONG {
                        warnings.insert(format!("# strong {id} -> {score} {candidate}"));
                    }
                }
            }
        }
        if let Some(missing) = rows.next() {
            return Err(refusal(format!(
                "unreported item {}",
                missing.entry.site.identity()
            )));
        }
        for warning in warnings {
            let _ = writeln!(result, "{}", warning.replace('\t', " "));
        }
        Ok(Report {
            text: result,
            ranked,
        })
    }
}
