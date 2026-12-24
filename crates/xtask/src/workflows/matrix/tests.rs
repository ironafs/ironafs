// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Matrix product, exclusion and inclusion semantics.

use std::fmt::Write;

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

#[test]
fn review_matrix_requires_simple_identifiers() {
    let mut row = Row::new();
    row.insert("runner || 'other'", "ubuntu-24.04");
    assert_eq!(
        super::resolve("${{ matrix.runner || 'other' }}", &row),
        None
    );
    for payload in [
        "1runner: [linux]\n",
        "include:\n  - 1runner: linux\n",
        "exclude:\n  - 1runner: linux\n",
    ] {
        assert_eq!(
            expand(&parse(payload).unwrap()),
            Err("(13) invalid matrix identifier")
        );
    }
}

#[test]
fn review_matrix_caps_dimensions_rules_and_combined_row_width() {
    let mut axes = String::new();
    for n in 0..17 {
        writeln!(axes, "axis{n}: [a]").unwrap();
    }
    assert_eq!(
        expand(&parse(&axes).unwrap()),
        Err("(13) matrix exceeds the dimension limit")
    );
    let many = "runner: [ubuntu-24.04]\ninclude:\n".to_owned() + &"  - target: a\n".repeat(257);
    assert_eq!(
        expand(&parse(&many).unwrap()),
        Err("(13) matrix exceeds the include/exclude rule limit")
    );
    let mut wide = "runner: [ubuntu-24.04]\ninclude:\n".to_owned();
    for n in 0..33 {
        writeln!(wide, "  - key{n}: a").unwrap();
    }
    assert_eq!(
        expand(&parse(&wide).unwrap()),
        Err("(13) matrix row exceeds the key limit")
    );
}
