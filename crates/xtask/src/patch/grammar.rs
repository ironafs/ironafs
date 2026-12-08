// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Literal Git sections, canonical hunk ranges and exact text reconstruction.

use std::{collections::BTreeMap, iter::Peekable, ops::Range, str::SplitInclusive};

use crate::{
    oid::Oid,
    patch_text::{DIFF_BYTES, Entry, Operation, valid_path, validate_diff_text},
};

pub(super) const BLOB_BYTES: usize = 512 * 1024;

/// Why a diff could not be parsed or its hunks could not rebuild a blob.
#[derive(Debug, Eq, PartialEq)]
pub(crate) enum Refusal {
    Grammar(&'static str),
    Inventory,
    Hunk,
    BlobLimit,
}

const ZERO: &str = "0000000000000000000000000000000000000000";
const MARKER: &str = "\\ No newline at end of file\n";
type Lines<'a> = Peekable<SplitInclusive<'a, char>>;

#[derive(Debug, Eq, PartialEq)]
pub(super) struct Section<'a> {
    pub(super) op: Operation,
    pub(super) index: Option<(Option<Oid>, Option<Oid>)>,
    hunks: Vec<Hunk<'a>>,
}

#[derive(Debug, Eq, PartialEq)]
struct Hunk<'a> {
    old: Range<usize>,
    new: Range<usize>,
    body: Vec<Line<'a>>,
}

#[derive(Debug, Eq, PartialEq)]
struct Line<'a> {
    old: bool,
    new: bool,
    bytes: &'a [u8],
}

/// A complete parsed patch that agrees with the literal inventory.
#[derive(Debug, Eq, PartialEq)]
pub(crate) struct Patch<'a> {
    pub(super) diff: &'a [u8],
    pub(super) sections: BTreeMap<&'a str, Section<'a>>,
}

impl<'a> Patch<'a> {
    /// Parses the complete diff and reconciles its path/operation pairs.
    ///
    /// # Errors
    ///
    /// Refuses noncanonical grammar, resource limits and mismatched inventory.
    pub(crate) fn parse(diff: &'a [u8], inventory: &[Entry]) -> Result<Self, Refusal> {
        let patch = Self {
            diff,
            sections: parse_grammar(diff)?,
        };
        if !patch.declarations().eq(inventory
            .iter()
            .map(|entry| (entry.path.as_str(), entry.op)))
        {
            return Err(Refusal::Inventory);
        }
        Ok(patch)
    }

    /// Lists the checked path/operation pairs by literal path.
    pub(crate) fn declarations(&self) -> impl Iterator<Item = (&'a str, Operation)> + '_ {
        declarations(&self.sections)
    }
}

/// Parses the bounded diff grammar before inventory reconciliation.
///
/// # Errors
///
/// Refuses noncanonical grammar or resource limits.
pub(super) fn parse_grammar(diff: &[u8]) -> Result<BTreeMap<&str, Section<'_>>, Refusal> {
    if diff.len() > DIFF_BYTES {
        return Err(Refusal::Grammar("diff bytes"));
    }
    let text = std::str::from_utf8(diff).map_err(|_| Refusal::Grammar("diff utf-8"))?;
    validate_diff_text(text).map_err(Refusal::Grammar)?;
    sections(text)
}

/// Lists the declarations in literal path order.
pub(super) fn declarations<'a>(
    sections: &BTreeMap<&'a str, Section<'a>>,
) -> impl Iterator<Item = (&'a str, Operation)> {
    sections.iter().map(|(&path, section)| (path, section.op))
}

/// Consumes every line in order. A section has no generic header fallback.
fn sections(text: &str) -> Result<BTreeMap<&str, Section<'_>>, Refusal> {
    if !text.ends_with('\n') {
        return Err(Refusal::Grammar("final lf"));
    }
    let mut lines = text.split_inclusive('\n').peekable();
    let mut sections = BTreeMap::new();
    while let Some(line) = lines.next() {
        let header = line
            .strip_prefix("diff --git a/")
            .and_then(|line| line.strip_suffix('\n'))
            .and_then(|line| line.split_once(" b/"))
            .ok_or(Refusal::Grammar("section start"))?;
        if !valid_path(header.0) || !valid_path(header.1) {
            return Err(Refusal::Grammar("section path"));
        }
        if header.0 != header.1 {
            return Err(Refusal::Grammar("rename or copy"));
        }
        if sections.len() == 64 {
            return Err(Refusal::Grammar("section count"));
        }
        let path = header.0;
        if sections.contains_key(path) {
            return Err(Refusal::Grammar("duplicate section"));
        }
        sections.insert(path, section(path, &mut lines)?);
    }
    Ok(sections)
}

fn section<'a>(path: &str, lines: &mut Lines<'a>) -> Result<Section<'a>, Refusal> {
    let op = match lines.peek().copied() {
        Some("new file mode 100644\n") => {
            lines.next();
            Operation::Add
        }
        Some("deleted file mode 100644\n") => {
            lines.next();
            Operation::Delete
        }
        Some(line)
            if [
                "rename ",
                "copy ",
                "similarity index ",
                "dissimilarity index ",
            ]
            .iter()
            .any(|prefix| line.starts_with(prefix)) =>
        {
            return Err(Refusal::Grammar("rename or copy"));
        }
        _ => Operation::Modify,
    };
    let index = if lines.peek().is_some_and(|line| line.starts_with("index ")) {
        let line = lines.next().ok_or(Refusal::Grammar("index line"))?;
        Some(index_line(line, op)?)
    } else {
        None
    };
    let old_path = match op {
        Operation::Add => "--- /dev/null\n".to_owned(),
        Operation::Modify | Operation::Delete => format!("--- a/{path}\n"),
    };
    let new_path = match op {
        Operation::Delete => "+++ /dev/null\n".to_owned(),
        Operation::Add | Operation::Modify => format!("+++ b/{path}\n"),
    };
    if lines.next() != Some(old_path.as_str()) || lines.next() != Some(new_path.as_str()) {
        return Err(Refusal::Grammar("section headers"));
    }

    let mut hunks = Vec::new();
    let (mut old_end, mut new_end) = (0, 0);
    let (mut old_marked, mut new_marked) = (false, false);
    while let Some(header) = lines.next_if(|line| line.starts_with("@@ ")) {
        let (old, new) = hunk_ranges(header)?;
        let gap = old
            .start
            .checked_sub(old_end)
            .ok_or(Refusal::Grammar("hunk coordinates"))?;
        if Some(gap) != new.start.checked_sub(new_end) {
            return Err(Refusal::Grammar("hunk coordinates"));
        }
        if gap != 0 && (old_marked || new_marked) {
            return Err(Refusal::Grammar("newline marker"));
        }
        match op {
            Operation::Add if old.end != 0 => {
                return Err(Refusal::Grammar("hunk coordinates"));
            }
            Operation::Delete if new.end != 0 => {
                return Err(Refusal::Grammar("hunk coordinates"));
            }
            _ => {}
        }
        let body = hunk_body(lines, old.len(), new.len())?;
        for line in &body {
            if (line.old && old_marked) || (line.new && new_marked) {
                return Err(Refusal::Grammar("newline marker"));
            }
            if !line.bytes.ends_with(b"\n") {
                old_marked |= line.old;
                new_marked |= line.new;
            }
        }
        (old_end, new_end) = (old.end, new.end);
        hunks.push(Hunk { old, new, body });
    }
    if hunks.is_empty() {
        return Err(Refusal::Grammar("missing hunk"));
    }
    for hunk in &hunks {
        if !hunk.has_context() && (hunks.len() != 1 || hunk.old.start != 0 || hunk.new.start != 0) {
            return Err(Refusal::Grammar("partial zero-context hunk"));
        }
    }
    Ok(Section { op, index, hunks })
}

fn index_line(line: &str, op: Operation) -> Result<(Option<Oid>, Option<Oid>), Refusal> {
    let bad = Refusal::Grammar("index line");
    let line = line
        .strip_prefix("index ")
        .and_then(|line| {
            line.strip_suffix(if op == Operation::Modify {
                " 100644\n"
            } else {
                "\n"
            })
        })
        .and_then(|line| line.split_once(".."))
        .ok_or(bad)?;
    Ok((
        index_oid(line.0, op != Operation::Add)?,
        index_oid(line.1, op != Operation::Delete)?,
    ))
}

fn index_oid(text: &str, present: bool) -> Result<Option<Oid>, Refusal> {
    if present {
        Oid::new(text)
            .map(Some)
            .ok_or(Refusal::Grammar("index line"))
    } else if text == ZERO {
        Ok(None)
    } else {
        Err(Refusal::Grammar("index line"))
    }
}

fn hunk_ranges(header: &str) -> Result<(Range<usize>, Range<usize>), Refusal> {
    let (old, rest) = header
        .strip_prefix("@@ -")
        .and_then(|head| head.split_once(" +"))
        .ok_or(Refusal::Grammar("hunk header"))?;
    let (new, label) = rest
        .split_once(" @@")
        .ok_or(Refusal::Grammar("hunk header"))?;
    if label != "\n" && label.strip_prefix(' ').is_none_or(|text| text == "\n") {
        return Err(Refusal::Grammar("hunk header"));
    }
    let old = range(old).ok_or(Refusal::Grammar("hunk range"))?;
    let new = range(new).ok_or(Refusal::Grammar("hunk range"))?;
    Ok((old, new))
}

/// Converts canonical unified-diff ranges to zero-based half-open ranges.
fn range(text: &str) -> Option<Range<usize>> {
    let (start, count) = match text.split_once(',') {
        Some((start, count)) => {
            let count = number(count)?;
            if count == 1 {
                return None;
            }
            (number(start)?, count)
        }
        None => (number(text)?, 1),
    };
    let start = if count == 0 {
        start
    } else {
        start.checked_sub(1)?
    };
    let end = start.checked_add(count)?;
    (end <= BLOB_BYTES).then_some(start..end)
}

fn number(text: &str) -> Option<usize> {
    if (text.len() > 1 && text.starts_with('0')) || !text.bytes().all(|byte| byte.is_ascii_digit())
    {
        return None;
    }
    text.parse().ok()
}

fn hunk_body<'a>(
    lines: &mut Lines<'a>,
    mut old: usize,
    mut new: usize,
) -> Result<Vec<Line<'a>>, Refusal> {
    let mut body = Vec::new();
    let mut changed = false;
    while old != 0 || new != 0 {
        let (&tag, bytes) = lines
            .next()
            .and_then(|line| line.as_bytes().split_first())
            .filter(|(tag, _)| matches!(tag, b' ' | b'+' | b'-'))
            .ok_or(Refusal::Grammar("hunk body"))?;
        let on_old = tag != b'+';
        let on_new = tag != b'-';
        old = old
            .checked_sub(usize::from(on_old))
            .ok_or(Refusal::Grammar("hunk body"))?;
        new = new
            .checked_sub(usize::from(on_new))
            .ok_or(Refusal::Grammar("hunk body"))?;
        let bytes = if lines.next_if_eq(&MARKER).is_some() {
            bytes
                .strip_suffix(b"\n")
                .filter(|line| !line.is_empty())
                .ok_or(Refusal::Grammar("newline marker"))?
        } else {
            bytes
        };
        changed |= tag != b' ';
        body.push(Line {
            old: on_old,
            new: on_new,
            bytes,
        });
    }
    if !changed {
        return Err(Refusal::Grammar("empty hunk"));
    }
    Ok(body)
}

impl Hunk<'_> {
    fn has_context(&self) -> bool {
        self.body.iter().any(|line| line.old && line.new)
    }
}

impl Section<'_> {
    /// Calculates the complete output size before allocation and then rebuilds
    /// the new bytes. Old line equality includes the presence of a final LF.
    pub(super) fn rebuild(&self, old: &[u8], cap: usize) -> Result<Vec<u8>, Refusal> {
        let len = self.new_size(old.len())?;
        if len > cap {
            return Err(Refusal::BlobLimit);
        }
        let mut output = Vec::with_capacity(len);
        let mut lines = old.split_inclusive(|&byte| byte == b'\n').peekable();
        let mut old_end = 0;
        for hunk in &self.hunks {
            for _ in old_end..hunk.old.start {
                append(&mut output, lines.next().ok_or(Refusal::Hunk)?, len)?;
            }
            for line in &hunk.body {
                if line.old && lines.next() != Some(line.bytes) {
                    return Err(Refusal::Hunk);
                }
                if line.new {
                    append(&mut output, line.bytes, len)?;
                }
            }
            old_end = hunk.old.end;
            // Git anchors a hunk with no trailing context at old EOF.
            if !hunk.body.last().is_some_and(|line| line.old && line.new) && lines.peek().is_some()
            {
                return Err(Refusal::Hunk);
            }
        }
        for line in lines {
            append(&mut output, line, len)?;
        }
        if output.len() != len {
            return Err(Refusal::Hunk);
        }
        Ok(output)
    }

    fn new_size(&self, old: usize) -> Result<usize, Refusal> {
        let (removed, inserted) = self
            .hunks
            .iter()
            .flat_map(|hunk| &hunk.body)
            .try_fold((0_usize, 0_usize), |(removed, inserted), line| {
                Some((
                    removed.checked_add(if line.new { 0 } else { line.bytes.len() })?,
                    inserted.checked_add(if line.old { 0 } else { line.bytes.len() })?,
                ))
            })
            .ok_or(Refusal::BlobLimit)?;
        old.checked_sub(removed)
            .ok_or(Refusal::Hunk)?
            .checked_add(inserted)
            .ok_or(Refusal::BlobLimit)
    }
}

/// Only the final line can omit LF, even when the next line is untouched.
fn append(out: &mut Vec<u8>, line: &[u8], predicted: usize) -> Result<(), Refusal> {
    if out.last().is_some_and(|&byte| byte != b'\n')
        || out
            .len()
            .checked_add(line.len())
            .is_none_or(|end| end > predicted)
    {
        return Err(Refusal::Hunk);
    }
    out.extend_from_slice(line);
    Ok(())
}
