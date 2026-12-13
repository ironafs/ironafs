// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Independent path and line inventories from Git's two-tree diff.
//! Disable rename pairing so each side retains its own path.

use std::collections::BTreeSet;
use std::ops::Range;
use std::path::Path;

use super::{Error, Site, git_text, refusal, tree};

#[cfg(test)]
mod tests;

#[derive(Default)]
pub(super) struct Paths {
    pub(super) scoped: BTreeSet<String>,
    pub(super) records: BTreeSet<String>,
}

pub(super) fn paths(root: &Path, base: &str, head: &str) -> Result<Paths, Error> {
    let text = git_text(
        root,
        &[
            "diff",
            "--no-ext-diff",
            "--no-textconv",
            "--no-renames",
            "--name-status",
            "-z",
            base,
            head,
            "--",
        ],
    )?;
    let mut fields = crate::repository::records(&text)?;
    let mut paths = Paths::default();
    let invalid = Error::UnexpectedOutput("git diff --name-status");
    while let Some(status) = fields.next() {
        let Some(path) = fields.next() else {
            return Err(invalid);
        };
        if !matches!(status, "A" | "M" | "D" | "T") || path.is_empty() {
            return Err(invalid);
        }
        let set = if tree::scoped(path) {
            &mut paths.scoped
        } else if matches!(status, "A" | "M")
            && path
                .strip_prefix("docs/reviews/")
                .is_some_and(|name| !name.contains('/') && name.strip_suffix(".md").is_some())
        {
            &mut paths.records
        } else {
            continue;
        };
        if !set.insert(tree::checked(path)?.to_owned()) {
            return Err(invalid);
        }
    }
    Ok(paths)
}

#[derive(Default)]
pub(super) struct Hunks {
    pub(super) before: Spans,
    pub(super) after: Spans,
}

/// Nonempty, disjoint character ranges in source order.
#[derive(Default)]
pub(super) struct Spans(Vec<Range<usize>>);

impl Spans {
    pub(super) fn touches(&self, site: &Site) -> bool {
        let pos = self.0.partition_point(|range| range.end <= site.start);
        self.0.get(pos).is_some_and(|range| range.start < site.end)
    }
}

/// Ask for one literal path at a time. This avoids interpreting quoted
/// pathnames in patch headers. Even a file marked binary must yield lines.
pub(super) fn hunks(
    root: &Path,
    base: &str,
    head: &str,
    path: &str,
    before: Option<&String>,
    after: Option<&String>,
) -> Result<Hunks, Error> {
    let output = git_text(
        root,
        &[
            "diff",
            "--no-ext-diff",
            "--no-textconv",
            "--no-renames",
            "--no-color",
            "--text",
            "-U0",
            "--inter-hunk-context=0",
            base,
            head,
            "--",
            &format!(":(literal){path}"),
        ],
    )?;
    parse(
        &output,
        before.map_or("", String::as_str),
        after.map_or("", String::as_str),
    )
    .ok_or_else(|| refusal(format!("invalid or incomplete git diff hunks for {path}")))
}

/// Convert Git's one-based lines to a zero-based range. For an empty
/// side Git names the line *before* the gap.
fn range(text: &str) -> Option<Range<usize>> {
    let (start, len) = text.split_once(',').unwrap_or((text, "1"));
    let start = start.parse::<usize>().ok()?;
    let len = len.parse::<usize>().ok()?;
    let start = if len == 0 {
        start
    } else {
        start.checked_sub(1)?
    };
    Some(start..start.checked_add(len)?)
}

#[derive(Default)]
struct Side {
    line: usize,
    offset: usize,
    touched: Spans,
}

impl Side {
    fn advance(&mut self, lines: &[&str], change: Range<usize>) -> Option<()> {
        let prefix = lines.get(self.line..change.start)?;
        let edited = lines.get(change.clone())?;
        let chars = |lines: &[&str]| lines.iter().map(|line| line.chars().count()).sum::<usize>();
        // Each line belongs to one slice of the original string, once.
        let start = self.offset.checked_add(chars(prefix))?;
        self.offset = start.checked_add(chars(edited))?;
        if !change.is_empty() {
            self.touched.0.push(start..self.offset);
        }
        self.line = change.end;
        Some(())
    }
}

/// Every gap, including the tail, must agree byte for byte. A lost or
/// truncated patch cannot silently turn a changed file into an empty diff.
fn parse(patch: &str, before: &str, after: &str) -> Option<Hunks> {
    let old: Vec<_> = before.split_inclusive('\n').collect();
    let new: Vec<_> = after.split_inclusive('\n').collect();
    let mut left = Side::default();
    let mut right = Side::default();
    let mut lines = patch
        .split_terminator('\n')
        .skip_while(|s| !s.starts_with("@@"))
        .peekable();
    while let Some(header) = lines.next() {
        let (coordinates, _) = header.strip_prefix("@@ -")?.split_once(" @@")?;
        let (minus, plus) = coordinates.split_once(" +")?;
        let minus = range(minus)?;
        let plus = range(plus)?;
        if (minus.is_empty() && plus.is_empty())
            || old.get(left.line..minus.start)? != new.get(right.line..plus.start)?
        {
            return None;
        }
        for (marker, changed) in [
            ('-', old.get(minus.clone())?),
            ('+', new.get(plus.clone())?),
        ] {
            for line in changed {
                let content = lines.next()?.strip_prefix(marker)?;
                if content != line.strip_suffix('\n').unwrap_or(line) {
                    return None;
                }
                if !line.ends_with('\n') {
                    lines.next_if(|note| note.starts_with("\\ "))?;
                }
            }
        }
        left.advance(&old, minus)?;
        right.advance(&new, plus)?;
    }
    (old.get(left.line..)? == new.get(right.line..)?).then_some(Hunks {
        before: left.touched,
        after: right.touched,
    })
}
