// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Literal path, operation and text limits shared by handoff and patch parsing.

/// A declared path and operation for later patch reconciliation.
#[derive(Debug, Eq, PartialEq)]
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

/// Maximum decoded patch size before consuming its text.
pub(crate) const DIFF_BYTES: usize = 512 * 1024;

/// Checks the shared diff limits and character rules.
pub(crate) fn validate_diff_text(diff: &str) -> Result<(), &'static str> {
    if diff.is_empty() || diff.len() > DIFF_BYTES {
        return Err("diff bytes");
    }
    let mut hunks = 0;
    for (index, line) in diff.split_terminator('\n').enumerate() {
        if index >= 32_768 {
            return Err("diff lines");
        }
        if line.len() > 8192 {
            return Err("diff line bytes");
        }
        hunks += usize::from(line.starts_with("@@ "));
        if hunks > 1024 {
            return Err("diff hunks");
        }
        if line.chars().any(forbidden_text) {
            return Err("diff characters");
        }
    }
    Ok(())
}

/// Checks a controller task identifier shared by handoff and lineage records.
pub(crate) fn valid_task(task: &str) -> bool {
    task.len() <= 64
        && task
            .as_bytes()
            .first()
            .is_some_and(u8::is_ascii_alphanumeric)
        && task.bytes().all(name_byte)
}

/// Whether an ASCII byte can occur in a name.
pub(crate) fn name_byte(byte: u8) -> bool {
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

/// Whether a character is barred in a diff or changed blob.
pub(crate) fn forbidden_text(ch: char) -> bool {
    (ch.is_control() && !matches!(ch, '\t' | '\n'))
        || matches!(ch, '\u{061c}' | '\u{200e}' | '\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
}
