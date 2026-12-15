// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Placement and uniqueness of decoded site-list members.

use std::collections::BTreeSet;

use crate::json::Value;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Position {
    Root,
    Rows,
    Row,
    Status,
    Code,
    StandIn,
    Other,
}

impl Position {
    fn member(self, key: &str) -> Self {
        match (self, key) {
            (Self::Root, "rows") => Self::Rows,
            (Self::Row, "status") => Self::Status,
            (Self::Row, "code") => Self::Code,
            (Self::Code, "stand_in") => Self::StandIn,
            _ => Self::Other,
        }
    }

    fn requires_unique(self, key: &str) -> bool {
        matches!(self, Self::Row | Self::Status | Self::Code)
            || (self == Self::Root && key == "rows")
    }

    fn allows(self, key: &str) -> bool {
        match key {
            "approved_headers" | "code" => self == Self::Row,
            "headers" | "module" | "defines" | "qualified" | "expressions" | "extern_blocks"
            | "impls" | "c_facts" | "stand_in" => self == Self::Code,
            "blocks" => matches!(self, Self::Row | Self::Code | Self::StandIn),
            _ => true,
        }
    }
}

/// Check all decoded occurrences before any first-match lookup can hide them.
pub(super) fn problems(document: &Value) -> Vec<String> {
    let mut found = Vec::new();
    walk(document, Position::Root, "", &mut found);
    found
}

fn walk(value: &Value, position: Position, path: &str, found: &mut Vec<String>) {
    match value {
        Value::Object(members) => {
            let mut seen = BTreeSet::new();
            for (key, child) in members {
                let path = member_path(path, key);
                if position.requires_unique(key) && !seen.insert(key) {
                    found.push(format!("sites.json {path}: duplicate member {key:?}"));
                }
                if !position.allows(key) {
                    found.push(format!(
                        "sites.json {path}: member {key:?} is not allowed here"
                    ));
                }
                walk(child, position.member(key), &path, found);
            }
        }
        Value::Array(items) => {
            let child_position = if position == Position::Rows {
                Position::Row
            } else {
                Position::Other
            };
            for (index, child) in items.iter().enumerate() {
                walk(child, child_position, &format!("{path}[{index}]"), found);
            }
        }
        _ => {}
    }
}

fn member_path(path: &str, key: &str) -> String {
    let mut bytes = key.bytes();
    if bytes
        .next()
        .is_some_and(|byte| byte.is_ascii_alphabetic() || byte == b'_')
        && bytes.all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
    {
        if path.is_empty() {
            key.to_owned()
        } else {
            format!("{path}.{key}")
        }
    } else {
        format!("{path}[{key:?}]")
    }
}
