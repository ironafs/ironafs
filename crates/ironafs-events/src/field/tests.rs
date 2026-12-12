// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests for server text's derived value (`docs/specs/events.md` §5.3),
//! the escaping of static text, and references.

use alloc::format;
use alloc::string::String;

use super::{Reference, SERVER_TEXT_MAX, ServerText, TRUNCATION_MARKER, push_escaped};

fn rendered(text: &ServerText, limit: Option<usize>) -> (String, bool) {
    let mut out = String::new();
    let cut = text.render(&mut out, limit);
    (out, cut)
}

fn escaped(text: &str) -> String {
    let mut out = String::new();
    push_escaped(&mut out, text);
    out
}

#[test]
fn server_text_renders_only_its_length() {
    let text = ServerText::from_wire(b"token=abc /vicepa/u\n");
    assert_eq!(
        rendered(&text, None),
        (String::from("[server text, length 20]"), false)
    );
}

#[test]
fn server_text_of_the_same_length_renders_the_same() {
    assert_eq!(
        ServerText::from_wire(b"secret"),
        ServerText::from_wire(b"\0\0\0\0\0\0")
    );
}

#[test]
fn rendered_len_is_the_length_of_the_derived_value() {
    let text = ServerText::from_wire(b"abc");
    assert_eq!(text.rendered_len(), "[server text, length 3]".len());
    assert_eq!(rendered(&text, None).0.len(), text.rendered_len());
}

#[test]
fn from_wire_counts_at_most_the_cap_and_marks_more() {
    let long = [b'a'; SERVER_TEXT_MAX + 1];
    let text = ServerText::from_wire(&long);
    assert!(text.was_cut());
    assert_eq!(
        rendered(&text, None),
        (
            format!("[server text, length 256]{TRUNCATION_MARKER}"),
            true
        )
    );

    let exact = ServerText::from_wire(&long[..SERVER_TEXT_MAX]);
    assert!(!exact.was_cut());
    assert_eq!(
        rendered(&exact, None),
        (String::from("[server text, length 256]"), false)
    );
}

#[test]
fn render_with_a_limit_writes_the_value_whole_or_not_at_all() {
    let text = ServerText::from_wire(b"ab");
    let whole = text.rendered_len();
    for limit in [0, 1, whole - 1] {
        assert_eq!(
            rendered(&text, Some(limit)),
            (String::from(TRUNCATION_MARKER), true),
            "limit {limit}"
        );
    }
    assert_eq!(
        rendered(&text, Some(whole)),
        (String::from("[server text, length 2]"), false)
    );
}

#[test]
fn debug_shows_only_the_derived_value() {
    let text = ServerText::from_wire(b"x\ny");
    assert_eq!(
        format!("{text:?}"),
        r#"ServerText("[server text, length 3]")"#
    );
}

#[test]
fn escape_keeps_printable_ascii() {
    assert_eq!(escaped("volume 7 = offline!~"), "volume 7 = offline!~");
}

#[test]
fn escape_backslashes_quote_and_backslash() {
    assert_eq!(escaped(r#"a"b\c"#), r#"a\"b\\c"#);
}

#[test]
fn escape_writes_controls_delete_and_non_ascii_as_hex() {
    assert_eq!(
        escaped("\n\r\0\u{1b}\u{7f}\u{e9}"),
        r"\x0a\x0d\x00\x1b\x7f\xc3\xa9"
    );
}

#[test]
fn reference_renders_as_64_lower_case_hex_digits() {
    let mut bytes = [0_u8; 32];
    bytes[0] = 0xab;
    bytes[31] = 0x0f;
    let mut out = String::new();
    Reference::from_bytes(bytes).push_hex(&mut out);
    assert_eq!(out.len(), 64);
    assert!(out.starts_with("ab00"));
    assert!(out.ends_with("000f"));
}
