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
    match document {
        Ok(value) => check_document(input.len(), &value, &usage),
        Err(error) => {
            check_usage_bounds(&usage);
            assert!(error.offset() <= input.len());
        }
    }
}

/// Checks the memory accounting for a successful JSON decode.
///
/// # Panics
///
/// Panics if the document's resource usage disagrees with the budget.
#[track_caller]
pub(super) fn check_document(input_len: usize, value: &json::Value, usage: &json::Usage) {
    assert!(
        input_len <= json::Role::Handoff.byte_cap(),
        "JSON input exceeds the byte cap"
    );
    let mut measured = json::Usage::default();
    count_document(value, 1, &mut measured);
    check_usage_bounds(&measured);
    assert_eq!(&measured, usage, "JSON tree and parser trace disagree");
}

#[track_caller]
fn check_usage_bounds(usage: &json::Usage) {
    assert!(usage.nodes <= 512 && usage.members <= 160 && usage.depth <= 3);
}

/// Counts values and object members in the returned tree, with the root
/// container at depth one. Scalars contribute no container depth.
#[track_caller]
fn count_document(value: &json::Value, depth: usize, measured: &mut json::Usage) {
    measured.nodes += 1;
    if matches!(value, json::Value::Array(_) | json::Value::Object(_)) {
        assert!(depth <= 3, "JSON tree exceeds the container depth limit");
        measured.depth = measured.depth.max(depth);
    }
    match value {
        json::Value::Array(items) => {
            for item in items {
                count_document(item, depth + 1, measured);
            }
        }
        json::Value::Object(members) => {
            measured.members += members.len();
            for (_, item) in members {
                count_document(item, depth + 1, measured);
            }
        }
        _ => {}
    }
}
