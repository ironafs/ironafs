// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests for the journald field forms and identifiers
//! (`docs/specs/events.md` §5.8), and for dropping optional fields to fit
//! (§5.10, point 3) at a cap set below qualification, where the
//! catalogue's current entries are cut.

use alloc::vec::Vec;

use super::{JOURNALD_MAX_DATAGRAM, JournaldEncoder, message_id, push_field};
use crate::catalogue::Stream;
use crate::redaction::Policy;
use crate::syslog::AppName;
use crate::tests::volume::volume_offline;

#[test]
fn message_id_is_the_prefix_then_the_stream_and_the_id() {
    assert_eq!(
        &message_id(Stream::Diagnostic, 200),
        b"771546f4bcf0d0b7054f7530000100c8"
    );
    assert_eq!(
        &message_id(Stream::Audit, 0xffff),
        b"771546f4bcf0d0b7054f75300002ffff"
    );
}

#[test]
fn a_value_with_no_newline_takes_the_simple_form() {
    let mut out = Vec::new();
    push_field(&mut out, "PRIORITY", b"4");
    assert_eq!(out, b"PRIORITY=4\n");
}

#[test]
fn a_value_with_a_newline_takes_the_length_prefixed_form() {
    let mut out = Vec::new();
    push_field(&mut out, "MESSAGE", b"a\nb");
    assert_eq!(out, b"MESSAGE\n\x03\x00\x00\x00\x00\x00\x00\x00a\nb\n");
}

#[test]
fn with_cap_never_raises_the_cap() {
    let encoder = JournaldEncoder::new(AppName::new("ironafsd").unwrap(), Policy::Routine);
    assert_eq!(
        encoder.clone().with_cap(usize::MAX).unwrap().cap,
        JOURNALD_MAX_DATAGRAM
    );
    assert_eq!(encoder.with_cap(1_000).unwrap().cap, 1_000);
}

/// An encoder with `cap` set directly, below what `with_cap` qualifies.
fn unqualified(cap: usize) -> JournaldEncoder {
    let mut encoder = JournaldEncoder::new(AppName::new("ironafsd").unwrap(), Policy::Routine);
    encoder.cap = cap;
    encoder
}

#[test]
fn cutting_text_marks_both_message_and_field() {
    let event = volume_offline(Some(b"server message"));
    let whole = unqualified(JOURNALD_MAX_DATAGRAM).encode(&event).unwrap();
    let encoded = unqualified(whole.bytes().len() - 1).encode(&event).unwrap();
    assert!(encoded.truncated());
    let text = alloc::string::String::from_utf8(encoded.into_bytes()).unwrap();
    let marker = crate::field::TRUNCATION_MARKER;
    assert!(
        text.starts_with(&alloc::format!(
            "MESSAGE=volume [omitted] offline: {marker}\n"
        )),
        "{text}"
    );
    assert!(
        text.contains(&alloc::format!("\nIRONAFS_F_MESSAGE={marker}\n")),
        "{text}"
    );
}

#[test]
fn optional_fields_are_dropped_when_cutting_text_is_not_enough() {
    let without = unqualified(JOURNALD_MAX_DATAGRAM)
        .encode(&volume_offline(None))
        .unwrap();
    let cap = without.bytes().len() + b"IRONAFS_TRUNCATED=1\n".len();
    let encoded = unqualified(cap)
        .encode(&volume_offline(Some(b"server message")))
        .unwrap();
    assert!(encoded.truncated());
    let text = alloc::string::String::from_utf8(encoded.into_bytes()).unwrap();
    assert!(
        text.starts_with("MESSAGE=volume [omitted] offline: -\n"),
        "{text}"
    );
    assert!(text.contains("\nIRONAFS_TRUNCATED=1\n"), "{text}");
    assert!(!text.contains("IRONAFS_F_MESSAGE"), "{text}");
    assert!(text.contains("\nIRONAFS_EVENT=200\n"), "{text}");
}
