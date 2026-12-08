// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Literal SHA-1 object IDs shared by workflow, handoff and patch checks.

/// Checks the literal spelling of a lowercase SHA-1 object ID.
pub(crate) fn is_oid(value: &str) -> bool {
    value.len() == 40
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || matches!(byte, b'a'..=b'f'))
}

/// A full nonzero lowercase SHA-1 object ID.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Oid(String);

impl Oid {
    /// Returns the full object ID if it has the admitted spelling.
    pub(crate) fn new(text: &str) -> Option<Self> {
        (is_oid(text) && !text.bytes().all(|byte| byte == b'0')).then(|| Self(text.to_owned()))
    }

    /// Returns the full ID as hexadecimal text.
    pub(crate) fn as_str(&self) -> &str {
        &self.0
    }
}
