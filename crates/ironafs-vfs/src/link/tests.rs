// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests for what a link target may hold.

use alloc::format;

use super::{LinkTarget, LinkTargetError, MAX_LINK_TARGET_BYTES};

#[test]
fn link_target_keeps_its_bytes() {
    for bytes in [
        &b"a"[..],
        b"../other/file",
        b"/afs/example.org/user",
        b".",
        b"\xff\xfe",
    ] {
        assert_eq!(LinkTarget::new(bytes).unwrap().as_bytes(), bytes);
    }
}

#[test]
fn link_target_refuses_empty() {
    assert_eq!(LinkTarget::new(b""), Err(LinkTargetError::Empty));
}

#[test]
fn link_target_holds_at_most_its_cap() {
    assert_eq!(MAX_LINK_TARGET_BYTES, 4095);
    let at_cap = [b'a'; 4095];
    assert_eq!(LinkTarget::new(&at_cap).unwrap().as_bytes(), &at_cap[..]);
    assert_eq!(
        LinkTarget::new(&[b'a'; 4096]),
        Err(LinkTargetError::TooLong)
    );
}

#[test]
fn link_target_refuses_a_nul_anywhere() {
    for bytes in [&b"\0"[..], b"\0a", b"a\0", b"a\0b"] {
        assert_eq!(
            LinkTarget::new(bytes),
            Err(LinkTargetError::Nul),
            "{bytes:?}"
        );
    }
}

#[test]
fn link_target_too_long_is_reported_before_a_nul() {
    let mut bytes = [b'a'; 4096];
    bytes[0] = 0;
    assert_eq!(LinkTarget::new(&bytes), Err(LinkTargetError::TooLong));
}

#[test]
fn link_target_debug_escapes_its_bytes() {
    let shown = format!("{:?}", LinkTarget::new(b"a\n\xff").unwrap());
    assert_eq!(shown, "LinkTarget(\"a\\n\\xff\")");
}

#[test]
fn link_target_errors_display_in_lower_case_with_no_period() {
    for error in [
        LinkTargetError::Empty,
        LinkTargetError::Nul,
        LinkTargetError::TooLong,
    ] {
        let shown = format!("{error}");
        assert!(shown.starts_with("the link target "), "{shown}");
        assert_eq!(shown, shown.to_lowercase(), "{shown}");
        assert!(!shown.ends_with('.'), "{shown}");
    }
}
