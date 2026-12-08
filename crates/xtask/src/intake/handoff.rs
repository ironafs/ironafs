// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The JSON handoff schema and its literal declarations.

use super::display;
use crate::{
    json::{self, Value},
    oid::is_oid,
    patch_text::{Entry, Operation, name_byte, valid_path, validate_diff_text},
};

/// The checked fields, with strings borrowed from the parsed JSON document.
pub(super) struct Fields<'a> {
    pub(super) task: &'a str,
    pub(super) base_tree: &'a str,
    pub(super) diff: &'a str,
    pub(super) inventory: Vec<Entry>,
    pub(super) departures: Vec<String>,
}

/// A syntax, limit or schema refusal.
#[derive(Debug, Eq, PartialEq)]
pub(super) enum Refusal {
    Json(json::ParseError),
    Invalid(&'static str),
}

/// Parses a complete handoff and lends the validated fields to its caller.
///
/// # Errors
///
/// Refuses malformed, over-limit or mismatched frames.
pub(super) fn parse<T>(
    bytes: &[u8],
    expected: (&str, &str),
    accept: impl FnOnce(Fields<'_>) -> T,
) -> Result<T, Refusal> {
    let document = json::parse_limited(bytes, json::Role::Handoff).map_err(Refusal::Json)?;
    let keys = [
        "version",
        "task",
        "base_tree",
        "diff",
        "inventory",
        "departures",
    ];
    exact(&document, &keys, "frame members")?;
    if !matches!(document.get("version"), Some(Value::Number(token)) if token == "1") {
        return Err(Refusal::Invalid("version"));
    }
    let task = text(&document, "task")?;
    if task.len() > 64
        || !task
            .as_bytes()
            .first()
            .is_some_and(u8::is_ascii_alphanumeric)
        || !task.bytes().all(name_byte)
    {
        return Err(Refusal::Invalid("task"));
    }
    let base_tree = text(&document, "base_tree")?;
    if !is_oid(base_tree) || base_tree.bytes().all(|byte| byte == b'0') {
        return Err(Refusal::Invalid("base tree"));
    }
    if (task, base_tree) != expected {
        return Err(Refusal::Invalid("identity"));
    }
    let diff = text(&document, "diff")?;
    validate_diff_text(diff).map_err(Refusal::Invalid)?;
    let inventory = inventory(&document)?;
    let departures = departures(&document)?;
    Ok(accept(Fields {
        task,
        base_tree,
        diff,
        inventory,
        departures,
    }))
}

fn exact(value: &Value, keys: &[&str], field: &'static str) -> Result<(), Refusal> {
    if json::unique_members(value).is_ok_and(|members| json::exact_keys(&members, keys)) {
        Ok(())
    } else {
        Err(Refusal::Invalid(field))
    }
}

fn text<'a>(value: &'a Value, key: &'static str) -> Result<&'a str, Refusal> {
    value
        .get(key)
        .and_then(Value::as_str)
        .ok_or(Refusal::Invalid(key))
}

fn inventory(document: &Value) -> Result<Vec<Entry>, Refusal> {
    let items = document
        .get("inventory")
        .and_then(Value::as_array)
        .filter(|items| (1..=64).contains(&items.len()))
        .ok_or(Refusal::Invalid("inventory count"))?;
    let mut previous = None;
    items
        .iter()
        .map(|item| {
            exact(item, &["op", "path"], "inventory members")?;
            let op = match text(item, "op")? {
                "add" => Operation::Add,
                "modify" => Operation::Modify,
                "delete" => Operation::Delete,
                _ => return Err(Refusal::Invalid("inventory op")),
            };
            let path = text(item, "path")?;
            if !valid_path(path) {
                return Err(Refusal::Invalid("inventory path"));
            }
            if previous.is_some_and(|prior: &str| prior.as_bytes() >= path.as_bytes()) {
                return Err(Refusal::Invalid("inventory order"));
            }
            previous = Some(path);
            Ok(Entry {
                path: path.to_owned(),
                op,
            })
        })
        .collect()
}

fn departures(document: &Value) -> Result<Vec<String>, Refusal> {
    let items = document
        .get("departures")
        .and_then(Value::as_array)
        .filter(|items| items.len() <= 32)
        .ok_or(Refusal::Invalid("departure count"))?;
    let mut remaining = 8192_usize;
    items
        .iter()
        .map(|item| {
            let line = item
                .as_str()
                .filter(|line| {
                    (1..=512).contains(&line.len())
                        && !line
                            .chars()
                            .any(|ch| ch.is_control() || display::format_or_separator(ch))
                })
                .ok_or(Refusal::Invalid("departure text"))?;
            remaining = remaining
                .checked_sub(line.len())
                .ok_or(Refusal::Invalid("departure bytes"))?;
            Ok(line.to_owned())
        })
        .collect()
}
