// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Decoder assertions shared by stable seed replay and the fuzz target.

use super::record::{Record, Refusal};
use crate::json::{self, Role, Usage, Value};

/// Checks the decoder on a single input.
///
/// # Panics
///
/// Panics if the decoder violates an invariant.
#[track_caller]
pub(super) fn check_input(input: &[u8]) {
    let cap = Role::Lineage.byte_cap();
    let first = Record::parse(input);
    assert!(
        first.eq(&Record::parse(input)),
        "lineage parse changed between calls"
    );
    if let Err(Refusal::Json(error)) = &first {
        assert!(error.offset() <= input.len());
    }
    if input.len() > cap {
        assert!(
            matches!(&first, Err(Refusal::Json(error))
                if error.to_string() == format!("document byte limit at byte {cap}")),
            "lineage input over the cap must fail at the byte limit"
        );
    }

    let mut usage = Usage::default();
    let document = json::parse_limited_traced(input, Role::Lineage, &mut usage);
    check_usage_bounds(&usage);
    if input.len() > cap {
        assert_eq!(
            usage,
            Usage::default(),
            "oversized input reached JSON decoding"
        );
    }
    if let Ok(value) = document {
        let mut measured = Usage::default();
        count_document(&value, 1, &mut measured);
        check_usage_bounds(&measured);
        assert_eq!(measured, usage, "JSON tree and parser trace disagree");
    }
}

#[track_caller]
fn check_usage_bounds(usage: &Usage) {
    assert!(usage.nodes <= 8192 && usage.members <= 4096 && usage.depth <= 4);
}

#[track_caller]
fn count_document(value: &Value, depth: usize, measured: &mut Usage) {
    measured.nodes += 1;
    match value {
        Value::Array(items) => {
            assert!(depth <= 4, "JSON tree exceeds the container depth limit");
            measured.depth = measured.depth.max(depth);
            for item in items {
                count_document(item, depth + 1, measured);
            }
        }
        Value::Object(members) => {
            assert!(depth <= 4, "JSON tree exceeds the container depth limit");
            measured.depth = measured.depth.max(depth);
            measured.members += members.len();
            for (_, item) in members {
                count_document(item, depth + 1, measured);
            }
        }
        _ => {}
    }
}
