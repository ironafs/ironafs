// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Decoder assertions shared by stable seed replay and the fuzz target.

use super::yaml;

/// Checks the decoder on a single input.
///
/// # Panics
///
/// Panics if the decoder violates an invariant.
#[track_caller]
pub(super) fn check_input(input: &[u8]) {
    if let Ok(text) = std::str::from_utf8(input) {
        let first = yaml::parse(text);
        assert!(
            first.eq(&yaml::parse(text)),
            "workflow parse changed between calls"
        );
        match first {
            Ok(_) => assert!(input.len() <= yaml::MAX_BYTES),
            Err(error) => assert!((1..=text.lines().count() + 1).contains(&error.line())),
        }
    }
}
