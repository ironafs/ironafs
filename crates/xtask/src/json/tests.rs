// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests for the JSON reader used on `cargo metadata` output.

use super::{MAX_DEPTH, ParseError, Value, parse};

#[test]
fn parse_reads_nested_objects_arrays_and_scalars() {
    let value = parse(r#" {"a": [1, -2.5e3, true, false, null], "b": {"c": "d"}} "#).unwrap();

    let items = value.get("a").and_then(Value::as_array).unwrap();
    assert_eq!(
        items,
        &[
            Value::Number("1".into()),
            Value::Number("-2.5e3".into()),
            Value::Bool(true),
            Value::Bool(false),
            Value::Null,
        ]
    );
    assert_eq!(
        value
            .get("b")
            .and_then(|b| b.get("c"))
            .and_then(Value::as_str),
        Some("d")
    );
    assert_eq!(value.get("missing"), None);
}

#[test]
fn parse_decodes_escapes_and_surrogate_pairs() {
    let value = parse(r#""q\"b\\s\/n\nt\tu\u00e9p\ud83d\ude00""#).unwrap();

    assert_eq!(value.as_str(), Some("q\"b\\s/n\nt\tu\u{e9}p\u{1f600}"));
}

#[test]
fn parse_rejects_malformed_input_with_its_offset() {
    for (text, offset, reason) in [
        ("", 0, "expected a value"),
        ("{", 1, "expected a string"),
        ("[1,]", 3, "expected a value"),
        ("[1 2]", 3, "expected ',' or ']'"),
        ("{\"a\" 1}", 5, "expected ':'"),
        ("{\"a\": 1", 7, "expected ',' or '}'"),
        ("\"abc", 4, "unterminated string"),
        ("\"\\x\"", 2, "invalid escape"),
        ("\"\\ud800\"", 7, "unpaired surrogate"),
        ("\"a\nb\"", 2, "control character in string"),
        ("tru", 0, "expected a value"),
        ("1 2", 2, "trailing characters"),
        ("-", 1, "expected a digit"),
    ] {
        assert_eq!(
            parse(text),
            Err(ParseError { offset, reason }),
            "input {text:?}"
        );
    }
}

#[test]
fn parse_rejects_nesting_beyond_the_depth_cap() {
    let at_cap = format!("{}{}", "[".repeat(MAX_DEPTH), "]".repeat(MAX_DEPTH));
    assert!(parse(&at_cap).is_ok());

    let over = format!("{}{}", "[".repeat(MAX_DEPTH + 1), "]".repeat(MAX_DEPTH + 1));
    assert_eq!(
        parse(&over),
        Err(ParseError {
            offset: MAX_DEPTH,
            reason: "nesting too deep"
        })
    );
}

#[test]
fn limited_json_charges_each_role_before_building_the_next_entry() {
    use super::{Role, parse_limited};

    for (role, nodes, members, depth) in [
        (Role::Handoff, 512, 160, 3),
        (Role::ChatCompletions, 2048, 512, 8),
        (Role::ReadBack, 65_536, 16_384, 16),
        (Role::Lineage, 8192, 4096, 4),
    ] {
        let at_nodes = format!("[{}0]", "0,".repeat(nodes - 2));
        let at_members = format!("{{{}\"z\":0}}", "\"x\":0,".repeat(members - 1));
        let at_depth = "[".repeat(depth) + &"]".repeat(depth);
        for at_limit in [&at_nodes, &at_members, &at_depth] {
            assert!(parse_limited(at_limit.as_bytes(), role).is_ok());
        }
        // An invalid next token, key or child proves the cap wins before
        // the parser decodes or allocates that entry.
        for (over, offset, reason) in [
            (
                format!("[{}!]", "0,".repeat(nodes - 1)),
                2 * nodes - 1,
                "value node limit",
            ),
            (
                format!("{{{}\"\\x\":0}}", "\"x\":0,".repeat(members)),
                6 * members + 1,
                "object member limit",
            ),
            (
                "[".repeat(depth + 1) + &"]".repeat(depth + 1),
                depth,
                "nesting too deep",
            ),
        ] {
            assert_eq!(
                parse_limited(over.as_bytes(), role),
                Err(ParseError { offset, reason })
            );
        }
    }
}

#[test]
fn limited_json_preserves_seeded_values_and_rejects_trailers() {
    use super::{Role, parse_limited};
    use ironafs_test_support::Property;

    Property::new("bounded json retains raw numbers and decodes strings").check(
        |source| {
            let number = source.usize_in(0..=999);
            format!(r#"{{"n":{number}e0,"s":"\u00e9"}}"#)
        },
        |wire| {
            assert_eq!(parse_limited(wire.as_bytes(), Role::Handoff), parse(wire));
            assert_eq!(
                parse_limited(format!("{wire} []").as_bytes(), Role::Handoff),
                Err(ParseError {
                    offset: wire.len() + 1,
                    reason: "trailing characters"
                })
            );
        },
    );
}

#[test]
fn limited_json_checks_role_byte_cap_before_decoding() {
    use super::{Role, parse_limited};
    for (role, cap) in [
        (Role::Handoff, 2 << 20),
        (Role::ReadBack, 2 << 20),
        (Role::ChatCompletions, 8 << 20),
    ] {
        let mut wire = vec![b' '; cap];
        wire[0] = b'0';
        assert_eq!(parse_limited(&wire, role), Ok(Value::Number("0".into())));
        wire.push(0xff);
        assert_eq!(
            parse_limited(&wire, role),
            Err(ParseError {
                offset: cap,
                reason: "document byte limit"
            })
        );
    }
}

#[test]
fn exact_keys_cannot_count_duplicates_as_missing_members() {
    let parsed = parse(r#"{"op":"add","op":"delete"}"#).unwrap();
    assert!(matches!(
        super::unique_members(&parsed),
        Err(super::ObjectError::Duplicate)
    ));
    let parsed = parse(r#"{"op":"add","path":"a"}"#).unwrap();
    let members = super::unique_members(&parsed).ok().unwrap();
    assert!(super::exact_keys(&members, &["op", "path"]));
}
