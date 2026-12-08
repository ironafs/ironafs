// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Decoder assertions shared by stable seed replay and the fuzz target.

use super::grammar;
use crate::patch_text;

/// Checks the decoder on a single input.
///
/// # Panics
///
/// Panics if the decoder violates an invariant.
#[track_caller]
pub(super) fn check_input(input: &[u8]) {
    let inventory = [patch_text::Entry {
        path: "fixture.txt".to_owned(),
        op: patch_text::Operation::Add,
    }];
    let first = grammar::Patch::parse(input, &inventory);
    assert!(
        first.eq(&grammar::Patch::parse(input, &inventory)),
        "patch parse changed between calls"
    );
    if first.is_ok() {
        assert!(input.len() <= patch_text::DIFF_BYTES);
    }
}
