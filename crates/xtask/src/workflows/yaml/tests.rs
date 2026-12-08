// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Independent grammar fixtures for workflow YAML.

use super::{MAX_BYTES, Node, parse};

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

#[test]
fn review_yaml_comments_follow_scalar_boundaries() {
    let root = parse("plain: a 'b # comment\nquoted: 'a''b # c' # comment\nlist: ['x # y', \"z, q\"] # comment\n").unwrap();
    assert_eq!(root.get("plain").and_then(Node::scalar), Some("a 'b"));
    assert_eq!(root.get("quoted").and_then(Node::scalar), Some("a'b # c"));
    assert_eq!(
        root.get("list").and_then(Node::seq).unwrap(),
        [Node::Scalar("x # y".into()), Node::Scalar("z, q".into())]
    );
}

#[test]
fn review_yaml_refuses_opaque_flow_items_and_question_indicator() {
    for value in ["[main], extra]", "[a[b], c{d}]", "? item"] {
        assert!(
            parse(&format!("key: {value}\n"))
                .unwrap_err()
                .to_string()
                .contains("unparsed yaml")
        );
    }
}

#[test]
fn review_yaml_folds_blank_lines_between_plain_lines() {
    let root = parse("key: >\n  a\n\n  b\n").unwrap();
    assert_eq!(root.get("key").and_then(Node::scalar), Some("a\nb\n"));
}

#[test]
fn yaml_accepts_the_byte_limit_and_refuses_one_more_byte() {
    let mut source = String::from("key: value\n# é");
    source.push_str(&"x".repeat(MAX_BYTES - source.len()));
    assert_eq!(source.len(), 131_072);
    assert_eq!(
        parse(&source).unwrap().get("key").and_then(Node::scalar),
        Some("value")
    );

    source.push('x');
    assert_eq!(source.len(), MAX_BYTES + 1);
    assert_eq!(
        parse(&source).unwrap_err().to_string(),
        "line 1: unparsed yaml: exceeds the byte limit"
    );
}

#[test]
fn review_yaml_refuses_unsupported_characters_before_comment_stripping() {
    for ch in [
        '\r', '\u{7f}', '\u{85}', '\u{2028}', '\u{2029}', '\u{feff}', '\u{a0}', '\u{2000}',
        '\u{3000}',
    ] {
        assert_eq!(
            parse(&format!("key: a # comment{ch}\n"))
                .unwrap_err()
                .to_string(),
            "line 1: unparsed yaml: unsupported character"
        );
    }
    for source in ["example\u{a0}: false\n", "key: \u{a0}value\n"] {
        assert_eq!(
            parse(source).unwrap_err().to_string(),
            "line 1: unparsed yaml: unsupported character"
        );
    }
}

#[test]
fn minor_flow_sequence_refuses_comment_before_closing_bracket() {
    for source in ["key: [ # foo]\n", "key: [a, # foo]\n"] {
        assert_eq!(
            parse(source).unwrap_err().to_string(),
            "line 2: unparsed yaml: invalid literal sequence item",
            "{source}",
        );
    }
}

#[test]
fn minor_block_sequence_keeps_comment_colons_out_of_mapping_detection() {
    for (source, expected) in [
        ("items:\n  - main # note: only main\n", "main"),
        ("items:\n  - 'foo' # note: bar\n", "foo"),
    ] {
        let parsed = parse(source).unwrap();
        assert_eq!(
            parsed.get("items").and_then(Node::seq).unwrap(),
            [Node::Scalar(expected.into())],
        );
    }
}

#[test]
fn minor_block_sequence_preserves_comments_inside_flow_item_quotes() {
    let parsed = parse("items:\n  - ['a # b: note'] # trailing: comment\n").unwrap();
    assert_eq!(
        parsed.get("items").and_then(Node::seq).unwrap(),
        [Node::Seq(vec![Node::Scalar("a # b: note".into())])],
    );
}

#[test]
fn minor_mapping_pair_refuses_text_after_quoted_key_or_colon_in_comment() {
    for source in [
        "'key' trailing: text",
        "'key' # comment: value",
        "foo # comment: bar",
    ] {
        assert_eq!(super::pair(source), None, "{source}");
    }
    assert_eq!(super::pair("'key' : value"), Some(("'key'", "value")));
}
