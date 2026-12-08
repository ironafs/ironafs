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
pub(super) fn check_input(input: &[u8]) -> Result<grammar::Patch<'_>, grammar::Refusal> {
    let sections = grammar::parse_grammar(input);
    // Supply the complete parser with the grammar's literal declarations
    // in path order. Compare the full tree or refusal from both parses.
    let inventory: Vec<_> = sections
        .as_ref()
        .into_iter()
        .flat_map(grammar::declarations)
        .map(|(path, op)| patch_text::Entry {
            path: path.to_owned(),
            op,
        })
        .collect();
    let checked = grammar::Patch::parse(input, &inventory);
    assert!(
        checked
            .as_ref()
            .map(|patch| &patch.sections)
            .eq(&sections.as_ref()),
        "patch parse changed between calls"
    );
    if let Ok(patch) = &checked {
        assert!(input.len() <= patch_text::DIFF_BYTES);
        assert!(patch.diff.eq(input), "patch bytes changed during parsing");
    }
    checked
}
