// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Schema and literal path validation for the handoff frame.

#[cfg(test)]
mod tests;

use std::io::Read;

use super::{Attempt, Digest, Excerpt, Hold, Observation, Origin, Reason, Role, display};
use crate::{
    json::{self, Value},
    workflows::is_oid,
};

/// Handoff bound to the outstanding request, with the decoded diff intact.
pub(crate) struct Handoff<'a> {
    origin: Origin<'a>,
    frame: Observation,
    task: String,
    base_tree: String,
    diff: String,
    diff_digest: Digest,
    inventory: Vec<Entry>,
    departures: Vec<String>,
}

/// A declared path and operation for later patch reconciliation.
pub(crate) struct Entry {
    pub(crate) path: String,
    pub(crate) op: Operation,
}

/// The three admitted inventory operations.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Operation {
    Add,
    Modify,
    Delete,
}

/// One numbered plain-text part, carrying the full decoded diff's metadata.
pub(crate) struct DiffExcerpt {
    pub(crate) part: usize,
    pub(crate) total: usize,
    pub(crate) bytes: usize,
    pub(crate) lines: usize,
    pub(crate) digest: Digest,
    pub(crate) excerpt: Excerpt,
}

impl<'a> Handoff<'a> {
    /// Returns the origin and full raw-frame observation.
    pub(crate) fn record(&self) -> (Origin<'a>, Observation) {
        (self.origin, self.frame)
    }

    /// Returns the task and base bound to this handoff.
    pub(crate) fn request(&self) -> (&str, &str) {
        (&self.task, &self.base_tree)
    }

    /// Borrows the unchanged decoded diff with its full digest.
    pub(crate) fn diff(&self) -> (&[u8], Digest) {
        (self.diff.as_bytes(), self.diff_digest)
    }

    /// Borrows the inventory and departure report. They grant no permission.
    pub(crate) fn declarations(&self) -> (&[Entry], &[String]) {
        (&self.inventory, &self.departures)
    }

    /// Renders every part of the diff in order. Seat delivery requires all
    /// parts and a plain-text renderer with markup and linkification off.
    pub(crate) fn diff_excerpts(&self) -> Vec<DiffExcerpt> {
        let mut chunks = Vec::new();
        let mut remaining = self.diff.as_str();
        while !remaining.is_empty() {
            chunks.push(display::chunk(&mut remaining));
        }
        let total = chunks.len();
        let lines = self.diff.split_terminator('\n').count();
        chunks
            .into_iter()
            .enumerate()
            .map(|(index, excerpt)| DiffExcerpt {
                part: index + 1,
                total,
                bytes: self.diff.len(),
                lines,
                digest: self.diff_digest,
                excerpt,
            })
            .collect()
    }
}

impl Attempt<'_> {
    /// Reads a handoff and binds its task and base tree to the outstanding
    /// request. The controller provides the origin and owns the deadline.
    ///
    /// # Errors
    ///
    /// Returns a hold for malformed, mismatched, incomplete or over-limit input.
    pub(crate) fn handoff<'a>(
        &self,
        origin: Origin<'a>,
        expected: (&str, &str),
        reader: impl Read,
        stop: impl FnOnce(),
    ) -> Result<Handoff<'a>, Box<Hold<'a>>> {
        let (bytes, frame) = Self::capture(
            self.sha256,
            self.elapsed,
            origin,
            reader,
            stop,
            Role::Handoff.cap(),
            None,
        )?;
        let hold = |reason| {
            Box::new(Hold {
                origin,
                reason,
                observed: Some(frame),
            })
        };
        if origin.role != Role::Handoff {
            return Err(hold(Reason::Identity));
        }
        let document =
            json::parse_limited(&bytes, json::Role::Handoff).map_err(|_| hold(Reason::Json))?;
        let keys = [
            "version",
            "task",
            "base_tree",
            "diff",
            "inventory",
            "departures",
        ];
        exact(&document, &keys, "frame members").map_err(hold)?;
        if !matches!(document.get("version"), Some(Value::Number(token)) if token == "1") {
            return Err(hold(Reason::Invalid("version")));
        }
        let task = text(&document, "task").map_err(hold)?;
        if task.len() > 64
            || !task
                .as_bytes()
                .first()
                .is_some_and(u8::is_ascii_alphanumeric)
            || !task.bytes().all(name_byte)
        {
            return Err(hold(Reason::Invalid("task")));
        }
        let base_tree = text(&document, "base_tree").map_err(hold)?;
        if !is_oid(base_tree) || base_tree.bytes().all(|byte| byte == b'0') {
            return Err(hold(Reason::Invalid("base tree")));
        }
        if (task, base_tree) != expected {
            return Err(hold(Reason::Invalid("identity")));
        }
        let diff = text(&document, "diff").map_err(hold)?;
        validate_diff_text(diff).map_err(hold)?;
        let inventory = inventory(&document).map_err(hold)?;
        let departures = departures(&document).map_err(hold)?;
        self.check_deadline().map_err(hold)?;
        let diff_digest =
            (self.sha256)(diff.as_bytes()).map_err(|error| hold(Reason::Hash(error.kind())))?;
        self.check_deadline().map_err(hold)?;
        Ok(Handoff {
            origin,
            frame,
            task: task.to_owned(),
            base_tree: base_tree.to_owned(),
            diff: diff.to_owned(),
            diff_digest,
            inventory,
            departures,
        })
    }
}

fn exact(value: &Value, keys: &[&str], field: &'static str) -> Result<(), Reason> {
    if json::unique_members(value).is_ok_and(|members| json::exact_keys(members, keys)) {
        Ok(())
    } else {
        Err(Reason::Invalid(field))
    }
}

fn text<'a>(value: &'a Value, key: &'static str) -> Result<&'a str, Reason> {
    value
        .get(key)
        .and_then(Value::as_str)
        .ok_or(Reason::Invalid(key))
}

fn validate_diff_text(diff: &str) -> Result<(), Reason> {
    if diff.is_empty() || diff.len() > 512 * 1024 {
        return Err(Reason::Invalid("diff bytes"));
    }
    for (index, line) in diff.split_terminator('\n').enumerate() {
        if index >= 32_768 {
            return Err(Reason::Invalid("diff lines"));
        }
        if line.len() > 8192 {
            return Err(Reason::Invalid("diff line bytes"));
        }
        if line.chars().any(forbidden_text) {
            return Err(Reason::Invalid("diff characters"));
        }
    }
    Ok(())
}

fn inventory(document: &Value) -> Result<Vec<Entry>, Reason> {
    let items = document
        .get("inventory")
        .and_then(Value::as_array)
        .filter(|items| (1..=64).contains(&items.len()))
        .ok_or(Reason::Invalid("inventory count"))?;
    let mut previous = None;
    items
        .iter()
        .map(|item| {
            exact(item, &["op", "path"], "inventory members")?;
            let op = match text(item, "op")? {
                "add" => Operation::Add,
                "modify" => Operation::Modify,
                "delete" => Operation::Delete,
                _ => return Err(Reason::Invalid("inventory op")),
            };
            let path = text(item, "path")?;
            if !valid_path(path) {
                return Err(Reason::Invalid("inventory path"));
            }
            if previous.is_some_and(|prior: &str| prior.as_bytes() >= path.as_bytes()) {
                return Err(Reason::Invalid("inventory order"));
            }
            previous = Some(path);
            Ok(Entry {
                path: path.to_owned(),
                op,
            })
        })
        .collect()
}

fn name_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-')
}

/// Checks the spelling of a literal, portable repository-relative path.
pub(crate) fn valid_path(path: &str) -> bool {
    (1..=180).contains(&path.len())
        && path.split('/').enumerate().all(|(index, part)| {
            index < 16
                && (1..=80).contains(&part.len())
                && part.bytes().all(name_byte)
                && !part.starts_with('-')
                && !part.ends_with('.')
                && !part.eq_ignore_ascii_case(".git")
                && !device_stem(part)
        })
}

fn device_stem(part: &str) -> bool {
    let stem = part
        .split_once('.')
        .map_or(part, |(stem, _)| stem)
        .to_ascii_uppercase();
    matches!(
        stem.as_bytes(),
        b"CON"
            | b"PRN"
            | b"AUX"
            | b"NUL"
            | [b'C', b'O', b'M', b'1'..=b'9']
            | [b'L', b'P', b'T', b'1'..=b'9']
    )
}

fn departures(document: &Value) -> Result<Vec<String>, Reason> {
    let items = document
        .get("departures")
        .and_then(Value::as_array)
        .filter(|items| items.len() <= 32)
        .ok_or(Reason::Invalid("departure count"))?;
    let mut remaining = 8192_usize;
    items
        .iter()
        .map(|item| {
            let line = item
                .as_str()
                .filter(|line| {
                    (1..=512).contains(&line.len())
                        && !line.contains('\n')
                        && !line.chars().any(forbidden_text)
                })
                .ok_or(Reason::Invalid("departure text"))?;
            remaining = remaining
                .checked_sub(line.len())
                .ok_or(Reason::Invalid("departure bytes"))?;
            Ok(line.to_owned())
        })
        .collect()
}

fn forbidden_text(ch: char) -> bool {
    (ch.is_control() && !matches!(ch, '\t' | '\n'))
        || matches!(ch, '\u{061c}' | '\u{200e}' | '\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
}
