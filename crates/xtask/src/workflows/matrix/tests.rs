// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Matrix product, exclusion and inclusion semantics.

use super::{Row, expand};
use crate::workflows::yaml::parse;

#[test]
fn matrix_expands_products_excludes_then_includes_without_overwriting_axes() {
    let matrix = parse("runner: [ubuntu-24.04, ubuntu-24.04-arm]\ntarget: [gnu, musl]\nexclude:\n  - runner: ubuntu-24.04-arm\n    target: musl\ninclude:\n  - target: gnu\n    cc: gcc\n  - runner: ubuntu-24.04-arm\n    target: musl\n    cc: musl-gcc\n").unwrap();
    let expected = [
        Row::from([("runner", "ubuntu-24.04"), ("target", "gnu"), ("cc", "gcc")]),
        Row::from([
            ("runner", "ubuntu-24.04-arm"),
            ("target", "gnu"),
            ("cc", "gcc"),
        ]),
        Row::from([("runner", "ubuntu-24.04"), ("target", "musl")]),
        Row::from([
            ("runner", "ubuntu-24.04-arm"),
            ("target", "musl"),
            ("cc", "musl-gcc"),
        ]),
    ];
    assert_eq!(expand(&matrix).unwrap(), expected);
}

#[test]
fn matrix_refuses_when_exclusions_remove_all_rows() {
    let matrix = parse("runner: [ubuntu-24.04]\nexclude:\n  - runner: ubuntu-24.04\n").unwrap();
    assert_eq!(expand(&matrix), Err("(13) matrix has no runner rows"));
}

#[test]
fn matrix_refuses_duplicate_runner_tuples() {
    let matrix = parse("runner: [ubuntu-24.04, ubuntu-24.04]\n").unwrap();
    assert_eq!(expand(&matrix), Err("(13) duplicate matrix row"));
}
