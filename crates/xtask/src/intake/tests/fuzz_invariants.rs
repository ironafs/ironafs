// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Decoder assertions shared by stable seed replay and the fuzz target.

use super::handoff;
use crate::json;

/// Checks the decoder on a single input.
///
/// # Panics
///
/// Panics if the decoder violates an invariant.
#[track_caller]
pub(super) fn check_input(input: &[u8]) {
    let decode = || {
        handoff::parse(
            input,
            ("fixture", "1111111111111111111111111111111111111111"),
            |fields| {
                (
                    fields.task.to_owned(),
                    fields.base_tree.to_owned(),
                    fields.diff.to_owned(),
                    fields.inventory,
                    fields.departures,
                )
            },
        )
    };
    let first = decode();
    assert!(first.eq(&decode()), "handoff parse changed between calls");
    if first.is_ok() {
        assert!(input.len() <= json::Role::Handoff.byte_cap());
    }

    let mut usage = json::Usage::default();
    let document = json::parse_limited_traced(input, json::Role::Handoff, &mut usage);
    assert!(usage.nodes <= 512 && usage.members <= 160 && usage.depth <= 3);
    if let Err(error) = document {
        assert!(error.offset() <= input.len());
    }
}
