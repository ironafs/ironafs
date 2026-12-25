// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Redaction through the encoders (`docs/specs/events.md` §5.2, point 5,
//! §5.4 and §5.5, point 2; ADR 0004, O4, point 4, O5 and O6, point 1).

use core::fmt;

use ironafs_events::{
    AuditOutcome, Event, Policy, REDACTION_MARKER, Reference, Role, ServerText, Unreachable,
    catalogue, write_redacted,
};

use crate::support::{
    daemon_audit_envelope, field, journald_encoder, parse_journald, parse_syslog, syslog_encoder,
};

/// A stand-in for a secret type: its owner writes both formats with the
/// marker, as section 5.2, point 5, asks.
struct SessionKey([u8; 16]);

impl fmt::Debug for SessionKey {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write_redacted(formatter)
    }
}

impl fmt::Display for SessionKey {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write_redacted(formatter)
    }
}

#[test]
fn formatting_a_secret_prints_the_marker() {
    let key = SessionKey([0x5a; 16]);
    assert_eq!(key.0.len(), 16);
    assert_eq!(format!("{key:?}"), REDACTION_MARKER);
    assert_eq!(format!("{key}"), "[redacted]");
    assert_eq!(format!("{:?}", Some(&key)), "Some([redacted])");
}

fn volume_offline() -> Event {
    Event::builder(&catalogue::VOLUME_OFFLINE, Role::Daemon)
        .unwrap()
        .with("volume", 1_234_u64)
        .unwrap()
        .with("message", ServerText::from_wire(b"x\ny"))
        .unwrap()
        .build()
        .unwrap()
}

#[test]
fn routine_logs_omit_identifiers_from_both_encodings() {
    let journald = journald_encoder(Policy::Routine)
        .encode(&volume_offline())
        .unwrap();
    let fields = parse_journald(journald.bytes()).unwrap();
    assert_eq!(field(&fields, "IRONAFS_F_VOLUME"), None);
    assert!(!journald.bytes().windows(4).any(|window| window == b"1234"));
    let syslog = syslog_encoder(Policy::Routine)
        .encode(&volume_offline())
        .unwrap();
    assert!(!syslog.bytes().windows(4).any(|window| window == b"1234"));
}

#[test]
fn both_policies_yield_the_same_derived_value() {
    for policy in [Policy::Routine, Policy::RevealIdentifiers] {
        let encoded = journald_encoder(policy).encode(&volume_offline()).unwrap();
        let fields = parse_journald(encoded.bytes()).unwrap();
        assert_eq!(
            field(&fields, "IRONAFS_F_MESSAGE"),
            Some(&b"[server text, length 3]"[..]),
            "{policy:?}"
        );
        let encoded = syslog_encoder(policy).encode(&volume_offline()).unwrap();
        let (_, pairs) = parse_syslog(std::str::from_utf8(encoded.bytes()).unwrap()).unwrap();
        let message = pairs.iter().find(|(key, _)| key == "f_message").unwrap();
        assert_eq!(message.1, "[server text, length 3]", "{policy:?}");
    }
}

fn fallback_server_reachable(reference: Option<Reference>) -> Event {
    let builder = Event::builder(&catalogue::SERVER_REACHABLE, Role::Daemon)
        .unwrap()
        .direct_fallback(Unreachable::References)
        .unwrap();
    match reference {
        Some(reference) => builder.with("server", reference).unwrap(),
        None => builder,
    }
    .build()
    .unwrap()
}

#[test]
fn a_fallback_direct_write_omits_the_unreachable_reference_from_both_encodings() {
    for reference in [None, Some(Reference::from_bytes([0x1f; 32]))] {
        let event = fallback_server_reachable(reference);
        for policy in [Policy::Routine, Policy::RevealIdentifiers] {
            let journald = journald_encoder(policy).encode(&event).unwrap();
            let fields = parse_journald(journald.bytes()).unwrap();
            assert_eq!(
                field(&fields, "MESSAGE"),
                Some(&b"server [omitted] reachable"[..])
            );
            assert_eq!(field(&fields, "IRONAFS_DIRECT"), Some(&b"1"[..]));
            assert_eq!(field(&fields, "IRONAFS_F_SERVER"), None);
            assert!(!journald.truncated());

            let syslog = syslog_encoder(policy).encode(&event).unwrap();
            assert_eq!(
                String::from_utf8_lossy(syslog.bytes()),
                "<29>1 - client1 ironafsd 4242 ironafs.diag.101 - event=server.reachable v=1 \
                 subsystem=server audience=admin direct=1 msg=\"server [omitted] reachable\""
            );
        }
    }
}

#[test]
fn a_fallback_without_the_policy_omits_identifiers_under_every_policy() {
    let event = Event::builder(&catalogue::VOLUME_OFFLINE, Role::Daemon)
        .unwrap()
        .direct_fallback(Unreachable::Policy)
        .unwrap()
        .with("volume", 1_234_u64)
        .unwrap()
        .build()
        .unwrap();
    let journald = journald_encoder(Policy::RevealIdentifiers)
        .encode(&event)
        .unwrap();
    let fields = parse_journald(journald.bytes()).unwrap();
    assert_eq!(field(&fields, "IRONAFS_F_VOLUME"), None);
    assert_eq!(
        field(&fields, "MESSAGE"),
        Some(&b"volume [omitted] offline: -"[..])
    );
    let syslog = syslog_encoder(Policy::RevealIdentifiers)
        .encode(&event)
        .unwrap();
    assert!(!syslog.bytes().windows(4).any(|window| window == b"1234"));
}

#[test]
fn audit_fields_are_written_under_the_routine_policy() {
    let event = Event::builder(&catalogue::AUDIT_GAP, Role::Daemon)
        .unwrap()
        .with_audit(daemon_audit_envelope(
            "client1",
            0x33,
            AuditOutcome::Uncertain,
            50,
        ))
        .unwrap()
        .with("first", 5_u64)
        .unwrap()
        .with("last", 9_u64)
        .unwrap()
        .with("kind", "uncertain")
        .unwrap()
        .build()
        .unwrap();
    let fields = parse_journald(
        journald_encoder(Policy::Routine)
            .encode(&event)
            .unwrap()
            .bytes(),
    )
    .unwrap();
    assert_eq!(field(&fields, "IRONAFS_AUDIT_SEQUENCE"), Some(&b"50"[..]));
    assert_eq!(field(&fields, "IRONAFS_AUDIT_HOST"), Some(&b"client1"[..]));
    assert_eq!(field(&fields, "IRONAFS_AUDIT_USER"), Some(&b"daemon"[..]));
    assert_eq!(field(&fields, "IRONAFS_AUDIT_PRINCIPAL"), Some(&b"-"[..]));
    assert_eq!(
        field(&fields, "IRONAFS_AUDIT_OUTCOME"),
        Some(&b"uncertain"[..])
    );
    assert_eq!(field(&fields, "IRONAFS_F_FIRST"), Some(&b"5"[..]));
    assert_eq!(field(&fields, "IRONAFS_F_LAST"), Some(&b"9"[..]));
}

#[test]
fn a_second_fallback_declaration_keeps_identifiers_out_of_both_encodings() {
    for (first, second) in [
        (Unreachable::Policy, Unreachable::References),
        (Unreachable::References, Unreachable::Policy),
    ] {
        let event = Event::builder(&catalogue::VOLUME_OFFLINE, Role::Daemon)
            .unwrap()
            .direct_fallback(first)
            .unwrap()
            .direct_fallback(second)
            .unwrap()
            .with("volume", 1_234_u64)
            .unwrap()
            .build()
            .unwrap();
        let journald = journald_encoder(Policy::RevealIdentifiers)
            .encode(&event)
            .unwrap();
        let fields = parse_journald(journald.bytes()).unwrap();
        assert_eq!(
            field(&fields, "IRONAFS_F_VOLUME"),
            None,
            "{first:?} {second:?}"
        );
        assert_eq!(
            field(&fields, "MESSAGE"),
            Some(&b"volume [omitted] offline: -"[..])
        );
        let syslog = syslog_encoder(Policy::RevealIdentifiers)
            .encode(&event)
            .unwrap();
        assert!(
            !syslog.bytes().windows(4).any(|window| window == b"1234"),
            "{first:?} {second:?}"
        );
    }
}
