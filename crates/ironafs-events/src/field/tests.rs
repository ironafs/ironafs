// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests for server text's derived value (`docs/specs/events.md` §5.3),
//! the escaping of static text, references, and bounded audit envelope
//! fields (§5.2, point 7).

use alloc::format;
use alloc::string::{String, ToString};

use super::{
    AUDIT_PRINCIPAL_MAX, AUDIT_SID_MAX, AuditActor, AuditEnvelope, AuditFieldError, AuditHost,
    AuditOutcome, AuditPrincipal, AuditPrincipalName, AuditSid, CorrelationId, Reference,
    SERVER_TEXT_MAX, ServerText, TRUNCATION_MARKER, push_escaped,
};
use crate::syslog::HOSTNAME_MAX;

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

#[test]
fn correlation_id_renders_as_32_lower_case_hex_digits() {
    let mut bytes = [0_u8; 16];
    bytes[0] = 0xab;
    bytes[15] = 0x0f;
    let id = CorrelationId::from_bytes(bytes);
    assert_eq!(id.as_bytes(), &bytes);
    let mut out = String::new();
    id.push_hex(&mut out);
    assert_eq!(out, "ab00000000000000000000000000000f");
}

#[test]
fn audit_host_enforces_bounds_and_printable_ascii() {
    assert_eq!(AuditHost::new(""), Err(AuditFieldError::EmptyHost));
    assert_eq!(AuditHost::new("-"), Err(AuditFieldError::ReservedHost));
    assert_eq!(
        AuditHost::new(&"a".repeat(HOSTNAME_MAX + 1)),
        Err(AuditFieldError::HostTooLong)
    );
    for bad in ["bad host", "host\n", "host\u{e9}"] {
        assert_eq!(
            AuditHost::new(bad),
            Err(AuditFieldError::HostNotPrintable),
            "{bad:?}"
        );
    }
    let longest = "\"".repeat(HOSTNAME_MAX);
    assert_eq!(AuditHost::new(&longest).unwrap().as_str(), longest);
}

#[test]
fn audit_host_from_os_keeps_valid_and_derives_stand_in_for_unusable() {
    assert_eq!(AuditHost::from_os(b"client1").as_str(), "client1");
    let longest = "\"".repeat(HOSTNAME_MAX);
    assert_eq!(AuditHost::from_os(longest.as_bytes()).as_str(), longest);

    let too_long = [b'a'; HOSTNAME_MAX + 1];
    for bad in [
        &b""[..],
        b"-",
        &too_long,
        b"bad host",
        b"host\n",
        b"host\xc3\xa9",
        b"\xff\xfe",
    ] {
        let derived = AuditHost::from_os(bad);
        let expected = format!("[unusable-host:len={}]", bad.len());
        assert_eq!(derived.as_str(), expected);
        assert_eq!(AuditHost::new(derived.as_str()), Ok(derived));
    }
}

#[test]
fn audit_sid_validates_canonical_form_and_max_length() {
    for good in ["S-1-0-0", "S-1-5-18", "S-1-5-21-1-2-3-1001"] {
        assert_eq!(AuditSid::new(good).unwrap().as_str(), good);
    }
    // 32-bit max authority (4294967295) + 15 u32::MAX sub-authorities = 179 bytes.
    let mut max_sid = String::from("S-1-4294967295");
    for _ in 0..15 {
        max_sid.push_str("-4294967295");
    }
    assert_eq!(max_sid.len(), AUDIT_SID_MAX);
    assert_eq!(AuditSid::new(&max_sid).unwrap().as_str(), max_sid);

    let mut sixteen_subs = String::from("S-1-5");
    for _ in 0..16 {
        sixteen_subs.push_str("-1");
    }
    for bad in [
        "",
        "S-1-5",
        "S-1-5-",
        "S-2-5-18",
        "S-1-05-18",
        "S-1-5-018",
        "S-1-4294967296-0",
        "S-1-281474976710655-0",
        "S-1-281474976710656-0",
        "S-1-0x000000010000-0",
        "S-1-5-4294967296",
        "S-1-5-18\n",
        "S-1-5-1a",
        sixteen_subs.as_str(),
    ] {
        assert_eq!(
            AuditSid::new(bad),
            Err(AuditFieldError::InvalidSid),
            "{bad:?}"
        );
    }
}

#[test]
fn audit_principal_name_enforces_bounds_and_printable_ascii() {
    assert_eq!(
        AuditPrincipalName::new(""),
        Err(AuditFieldError::EmptyPrincipal)
    );
    assert_eq!(
        AuditPrincipalName::new("-"),
        Err(AuditFieldError::ReservedPrincipal)
    );
    for imitation in [
        "[unusable-principal:len=0]",
        "[unusable-principal:len=5]",
        "[unusable-principal:len=27]",
        "[unusable-principal:len=385]",
        "[unusable-principal:len=abc]",
    ] {
        assert_eq!(
            AuditPrincipalName::new(imitation),
            Err(AuditFieldError::ReservedPrincipal),
            "{imitation:?}"
        );
    }
    assert_eq!(
        AuditPrincipalName::new(&"a".repeat(AUDIT_PRINCIPAL_MAX + 1)),
        Err(AuditFieldError::PrincipalTooLong)
    );
    for bad in ["alice bob", "alice\nbob", "alice\u{e9}"] {
        assert_eq!(
            AuditPrincipalName::new(bad),
            Err(AuditFieldError::PrincipalNotPrintable),
            "{bad:?}"
        );
    }
    assert_eq!(
        AuditPrincipalName::new("alice/admin@EXAMPLE.COM")
            .unwrap()
            .as_str(),
        "alice/admin@EXAMPLE.COM"
    );
    let longest_cell = format!(
        "{}.{}.{}.{}",
        "a".repeat(63),
        "b".repeat(63),
        "c".repeat(63),
        "d".repeat(61)
    );
    assert_eq!(longest_cell.len(), 253);
    let with_longest_cell = format!("alice/admin@{longest_cell}");
    assert_eq!(
        AuditPrincipalName::new(&with_longest_cell)
            .unwrap()
            .as_str(),
        with_longest_cell
    );
    let max = "p".repeat(AUDIT_PRINCIPAL_MAX);
    assert_eq!(AuditPrincipalName::new(&max).unwrap().as_str(), max);
}

#[test]
fn audit_principal_from_untrusted_keeps_valid_and_marks_unusable() {
    let render = |principal: &AuditPrincipal| {
        let mut out = String::new();
        principal.push_escaped(&mut out);
        out
    };
    let valid_name = AuditPrincipalName::new("alice/admin@EXAMPLE.COM").unwrap();
    let valid = AuditPrincipal::from_untrusted(valid_name.as_str().as_bytes());
    assert_eq!(valid, AuditPrincipal::Named(valid_name));
    assert_eq!(render(&valid), "alice/admin@EXAMPLE.COM");

    let max = "p".repeat(AUDIT_PRINCIPAL_MAX);
    let max_name = AuditPrincipalName::new(&max).unwrap();
    let max_principal = AuditPrincipal::from_untrusted(max.as_bytes());
    assert_eq!(max_principal, AuditPrincipal::Named(max_name));

    let too_long = [b'a'; AUDIT_PRINCIPAL_MAX + 1];
    for bad in [
        &b""[..],
        b"-",
        b"alice bob",
        "alice\u{e9}".as_bytes(),
        b"\xff\xfe",
        &too_long,
        b"[unusable-principal:len=5]",
        b"[unusable-principal:len=27]",
    ] {
        let derived = AuditPrincipal::from_untrusted(bad);
        assert_eq!(derived, AuditPrincipal::Unusable { len: bad.len() });
        let rendered = render(&derived);
        let expected = format!("[unusable-principal:len={}]", bad.len());
        assert_eq!(rendered, expected);
        assert!(rendered.len() <= 45, "{rendered}");
        assert_eq!(
            AuditPrincipalName::new(&rendered),
            Err(AuditFieldError::ReservedPrincipal)
        );
    }
}

#[test]
fn audit_actor_and_principal_render_distinctly() {
    let render_actor = |actor: &AuditActor| {
        let mut out = String::new();
        actor.push_to(&mut out);
        out
    };
    assert_eq!(render_actor(&AuditActor::Daemon), "daemon");
    assert_eq!(render_actor(&AuditActor::Uid(0)), "uid:0");
    assert_eq!(
        render_actor(&AuditActor::Sid(AuditSid::new("S-1-5-18").unwrap())),
        "S-1-5-18"
    );

    let render_principal = |principal: &AuditPrincipal| {
        let mut out = String::new();
        principal.push_escaped(&mut out);
        out
    };
    assert_eq!(render_principal(&AuditPrincipal::Absent), "-");
    assert_eq!(
        render_principal(&AuditPrincipal::Named(
            AuditPrincipalName::new(r#"a"b\c"#).unwrap()
        )),
        r#"a\"b\\c"#
    );
}

#[test]
fn audit_envelope_debug_hides_raw_values_and_daemon_only_predicate() {
    let envelope = AuditEnvelope::new(
        CorrelationId::from_bytes([0xde; 16]),
        AuditHost::new("secret-host-name").unwrap(),
        AuditActor::Uid(1000),
        AuditPrincipal::Named(AuditPrincipalName::new("alice@EXAMPLE.COM").unwrap()),
        AuditOutcome::Success,
        987_654,
    );
    assert!(!envelope.is_daemon_only());
    let shown = format!("{envelope:?}");
    assert!(!shown.contains("secret-host-name"), "{shown}");
    assert!(!shown.contains("alice@EXAMPLE.COM"), "{shown}");
    assert!(!shown.contains("1000"), "{shown}");
    assert!(!shown.contains("987654"), "{shown}");
    assert!(!shown.contains("dedede"), "{shown}");

    let daemon = AuditEnvelope::daemon_only(
        CorrelationId::from_bytes([0x11; 16]),
        AuditHost::new("client1").unwrap(),
        AuditOutcome::Recorded,
        42,
    );
    assert!(daemon.is_daemon_only());
    assert_eq!(daemon.sequence(), 42);
    assert_eq!(daemon.outcome(), AuditOutcome::Recorded);

    let unusable = AuditEnvelope::new(
        CorrelationId::from_bytes([0x33; 16]),
        AuditHost::new("client1").unwrap(),
        AuditActor::Daemon,
        AuditPrincipal::from_untrusted(b"alice bob"),
        AuditOutcome::Failure,
        7,
    );
    assert!(!unusable.is_daemon_only());
    let shown_unusable = format!("{unusable:?}");
    assert!(shown_unusable.contains("unusable"), "{shown_unusable}");
    assert!(!shown_unusable.contains('9'), "{shown_unusable}");
}

#[test]
fn audit_field_errors_display_in_lower_case() {
    for error in [
        AuditFieldError::EmptyHost,
        AuditFieldError::ReservedHost,
        AuditFieldError::HostTooLong,
        AuditFieldError::HostNotPrintable,
        AuditFieldError::InvalidSid,
        AuditFieldError::EmptyPrincipal,
        AuditFieldError::ReservedPrincipal,
        AuditFieldError::PrincipalTooLong,
        AuditFieldError::PrincipalNotPrintable,
    ] {
        let text = error.to_string();
        assert!(!text.ends_with('.'), "{text}");
        assert!(text.starts_with("the audit "), "{text}");
    }
}
