// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Independent grammar fixtures for workflow YAML.

use super::{Node, parse};

#[test]
fn install_step_alias_expands_to_the_same_mapping() {
    let source = "jobs:\n  first:\n    steps:\n      - &install-nextest\n        name: Install cargo-nextest\n        run: |\n          echo safe\n  second:\n    steps:\n      - *install-nextest\n";
    let parsed = parse(source).unwrap();
    let jobs = parsed.get("jobs").unwrap();
    let first = jobs.get("first").unwrap().get("steps").unwrap();
    let second = jobs.get("second").unwrap().get("steps").unwrap();
    assert_eq!(first, second);
    let step = second.seq().unwrap().first().unwrap();
    assert_eq!(step.get("run").and_then(Node::scalar), Some("echo safe\n"));
}

#[test]
fn blank_lines_and_shell_hashes_remain_inside_literal_block() {
    let source =
        "run: |\n  echo '# data'\n\n  # shell comment\nnext: >-\n  words on\n  two lines\n";
    let root = parse(source).unwrap();
    assert_eq!(
        root.get("run").and_then(Node::scalar),
        Some("echo '# data'\n\n# shell comment\n")
    );
    assert_eq!(
        root.get("next").and_then(Node::scalar),
        Some("words on two lines")
    );
}

#[test]
fn empty_commented_and_duplicate_inputs_report_specific_errors() {
    for (source, diagnostic) in [
        ("# only a comment\n", "line 2: empty workflow"),
        ("on: push\non: pull_request\n", "line 2: duplicate key"),
        (
            "run: >-\n  admitted\n broken\n",
            "line 3: unparsed yaml: invalid block indentation",
        ),
    ] {
        assert_eq!(parse(source).unwrap_err().to_string(), diagnostic);
    }
}

#[test]
fn quoted_literal_sequences_preserve_values_and_refuse_duplicate_keys() {
    use ironafs_test_support::Property;

    Property::new("quoted literal sequence values and duplicate keys").check(
        |source| {
            let first = source.usize_in(0..=999);
            let second = source.usize_in(0..=999);
            let plain = format!("axis: [runner-{first}, runner-{second}]\n");
            let quoted = format!("axis:\n  - 'runner-{first}'\n  - \"runner-{second}\"\n");
            (plain, quoted)
        },
        |(plain, quoted)| {
            assert_eq!(parse(plain).unwrap(), parse(quoted).unwrap());
            let duplicate = format!("{plain}{quoted}");
            assert_eq!(
                parse(&duplicate).unwrap_err().to_string(),
                "line 2: duplicate key"
            );
        },
    );
}
