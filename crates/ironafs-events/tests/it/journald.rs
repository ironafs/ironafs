// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The journald encoding: golden vectors written by hand from
//! `docs/specs/events.md` §5.8, and properties over arbitrary events.

use ironafs_events::journald::JOURNALD_MAX_DATAGRAM;
use ironafs_events::{
    AUDIT_ID_MIN, AuditOutcome, CapError, DataClass, EncodeError, Event, EventError, Policy,
    Reference, Role, catalogue,
};
use ironafs_test_support::{Property, Source};

use crate::support::{
    arbitrary_event, arbitrary_event_and_fields, daemon_audit_envelope, field,
    golden_volume_offline, is_journald_name, journald_encoder, parse_journald,
};

#[test]
fn volume_offline_under_the_routine_policy_matches_its_vector() {
    let encoded = journald_encoder(Policy::Routine)
        .encode(&golden_volume_offline())
        .unwrap();
    let expected: &[u8] = b"MESSAGE=volume [omitted] offline: [server text, length 7]\n\
MESSAGE_ID=771546f4bcf0d0b7054f7530000100c8\n\
PRIORITY=4\n\
SYSLOG_IDENTIFIER=ironafsd\n\
IRONAFS_EVENT=200\n\
IRONAFS_EVENT_VERSION=1\n\
IRONAFS_EVENT_NAME=volume.offline\n\
IRONAFS_STREAM=diagnostic\n\
IRONAFS_SUBSYSTEM=volume\n\
IRONAFS_AUDIENCE=operational\n\
IRONAFS_F_MESSAGE=[server text, length 7]\n";
    assert_eq!(
        String::from_utf8_lossy(encoded.bytes()),
        String::from_utf8_lossy(expected)
    );
    assert!(!encoded.truncated());
}

#[test]
fn volume_offline_revealing_identifiers_matches_its_vector() {
    let encoded = journald_encoder(Policy::RevealIdentifiers)
        .encode(&golden_volume_offline())
        .unwrap();
    let expected: &[u8] = b"MESSAGE=volume 536870915 offline: [server text, length 7]\n\
MESSAGE_ID=771546f4bcf0d0b7054f7530000100c8\n\
PRIORITY=4\n\
SYSLOG_IDENTIFIER=ironafsd\n\
IRONAFS_EVENT=200\n\
IRONAFS_EVENT_VERSION=1\n\
IRONAFS_EVENT_NAME=volume.offline\n\
IRONAFS_STREAM=diagnostic\n\
IRONAFS_SUBSYSTEM=volume\n\
IRONAFS_AUDIENCE=operational\n\
IRONAFS_F_VOLUME=536870915\n\
IRONAFS_F_MESSAGE=[server text, length 7]\n";
    assert_eq!(
        String::from_utf8_lossy(encoded.bytes()),
        String::from_utf8_lossy(expected)
    );
}

#[test]
fn a_direct_server_reachable_matches_its_vector() {
    let event = Event::builder(&catalogue::SERVER_REACHABLE, Role::Daemon)
        .unwrap()
        .direct()
        .unwrap()
        .with("server", Reference::from_bytes([0x1f; 32]))
        .unwrap()
        .build()
        .unwrap();
    let hex = "1f".repeat(32);
    let expected = format!(
        "MESSAGE=server {hex} reachable\n\
MESSAGE_ID=771546f4bcf0d0b7054f753000010065\n\
PRIORITY=5\n\
SYSLOG_IDENTIFIER=ironafsd\n\
IRONAFS_EVENT=101\n\
IRONAFS_EVENT_VERSION=1\n\
IRONAFS_EVENT_NAME=server.reachable\n\
IRONAFS_STREAM=diagnostic\n\
IRONAFS_SUBSYSTEM=server\n\
IRONAFS_AUDIENCE=admin\n\
IRONAFS_DIRECT=1\n\
IRONAFS_F_SERVER={hex}\n"
    );
    let encoded = journald_encoder(Policy::Routine).encode(&event).unwrap();
    assert_eq!(String::from_utf8_lossy(encoded.bytes()), expected);
}

#[test]
fn an_audit_gap_carries_the_audit_stream_and_its_own_message_id() {
    let event = Event::builder(&catalogue::AUDIT_GAP, Role::Daemon)
        .unwrap()
        .with_audit(daemon_audit_envelope(
            "client1",
            0xab,
            AuditOutcome::Recorded,
            99,
        ))
        .unwrap()
        .with("first", 10_u64)
        .unwrap()
        .with("last", 12_u64)
        .unwrap()
        .with("kind", "known-loss")
        .unwrap()
        .build()
        .unwrap();
    let encoded = journald_encoder(Policy::Routine).encode(&event).unwrap();
    let fields = parse_journald(encoded.bytes()).unwrap();
    assert_eq!(
        field(&fields, "MESSAGE"),
        Some(&b"audit events 10 to 12: known-loss"[..])
    );
    assert_eq!(
        field(&fields, "MESSAGE_ID"),
        Some(&b"771546f4bcf0d0b7054f753000028000"[..])
    );
    assert_eq!(field(&fields, "IRONAFS_EVENT"), Some(&b"32768"[..]));
    assert_eq!(field(&fields, "IRONAFS_STREAM"), Some(&b"audit"[..]));
    assert_eq!(field(&fields, "IRONAFS_AUDIT_SEQUENCE"), Some(&b"99"[..]));
    assert_eq!(
        field(&fields, "IRONAFS_AUDIT_CORRELATION"),
        Some(&b"abababababababababababababababab"[..])
    );
    assert_eq!(field(&fields, "IRONAFS_AUDIT_HOST"), Some(&b"client1"[..]));
    assert_eq!(field(&fields, "IRONAFS_AUDIT_USER"), Some(&b"daemon"[..]));
    assert_eq!(field(&fields, "IRONAFS_AUDIT_PRINCIPAL"), Some(&b"-"[..]));
    assert_eq!(
        field(&fields, "IRONAFS_AUDIT_OUTCOME"),
        Some(&b"recorded"[..])
    );
    assert_eq!(field(&fields, "IRONAFS_F_FIRST"), Some(&b"10"[..]));
    assert_eq!(field(&fields, "IRONAFS_F_LAST"), Some(&b"12"[..]));
}

#[test]
fn a_possible_loss_gap_writes_no_range() {
    let event = Event::builder(&catalogue::AUDIT_GAP, Role::Daemon)
        .unwrap()
        .with_audit(daemon_audit_envelope(
            "client1",
            0x00,
            AuditOutcome::Uncertain,
            7,
        ))
        .unwrap()
        .with("kind", "possible-loss")
        .unwrap()
        .build()
        .unwrap();
    let encoded = journald_encoder(Policy::Routine).encode(&event).unwrap();
    let fields = parse_journald(encoded.bytes()).unwrap();
    assert_eq!(
        field(&fields, "MESSAGE"),
        Some(&b"unsequenced audit events may be lost, count unknown: possible-loss"[..])
    );
    assert_eq!(field(&fields, "IRONAFS_AUDIT_SEQUENCE"), Some(&b"7"[..]));
    assert_eq!(
        field(&fields, "IRONAFS_AUDIT_CORRELATION"),
        Some(&b"00000000000000000000000000000000"[..])
    );
    assert_eq!(field(&fields, "IRONAFS_AUDIT_HOST"), Some(&b"client1"[..]));
    assert_eq!(field(&fields, "IRONAFS_AUDIT_USER"), Some(&b"daemon"[..]));
    assert_eq!(field(&fields, "IRONAFS_AUDIT_PRINCIPAL"), Some(&b"-"[..]));
    assert_eq!(
        field(&fields, "IRONAFS_AUDIT_OUTCOME"),
        Some(&b"uncertain"[..])
    );
    assert_eq!(field(&fields, "IRONAFS_F_FIRST"), None);
    assert_eq!(field(&fields, "IRONAFS_F_LAST"), None);
    assert_eq!(
        field(&fields, "IRONAFS_F_KIND"),
        Some(&b"possible-loss"[..])
    );
    assert!(!encoded.truncated());
}

#[test]
fn every_encoding_parses_names_well_and_stays_within_its_cap() {
    Property::new("journald encodings are well formed and within the cap")
        .cases(4_096)
        .check(
            |source: &mut Source| {
                let (event, set) = arbitrary_event_and_fields(source);
                (event, set, source.usize_in(0..=900))
            },
            |(event, set, cap)| {
                // Caps around the qualifying size, so refused caps and whole
                // encodings occur; a refused event is a failure below.
                let sink = match journald_encoder(Policy::Routine).with_cap(*cap) {
                    Ok(sink) => sink,
                    Err(CapError::Unusable { needed }) => {
                        assert!(*cap < needed && needed <= JOURNALD_MAX_DATAGRAM);
                        return;
                    }
                };
                match sink.encode(event) {
                    Ok(encoded) => {
                        assert!(encoded.bytes().len() <= *cap);
                        let fields = parse_journald(encoded.bytes()).unwrap();
                        for (name, value) in &fields {
                            assert!(is_journald_name(name), "{name}");
                            assert!(
                                value.iter().all(|byte| (0x20..=0x7e).contains(byte)),
                                "{name} is not printable"
                            );
                        }
                        let def = event.def();
                        assert_eq!(
                            field(&fields, "IRONAFS_EVENT"),
                            Some(def.id().to_string().as_bytes())
                        );
                        assert_eq!(
                            field(&fields, "IRONAFS_EVENT_NAME"),
                            Some(def.name().as_bytes())
                        );
                        assert_eq!(
                            field(&fields, "IRONAFS_TRUNCATED").is_some(),
                            encoded.truncated()
                        );
                        let is_audit = def.stream() == catalogue::Stream::Audit;
                        for name in [
                            "IRONAFS_AUDIT_SEQUENCE",
                            "IRONAFS_AUDIT_CORRELATION",
                            "IRONAFS_AUDIT_HOST",
                            "IRONAFS_AUDIT_USER",
                            "IRONAFS_AUDIT_PRINCIPAL",
                            "IRONAFS_AUDIT_OUTCOME",
                        ] {
                            assert_eq!(field(&fields, name).is_some(), is_audit, "{name}");
                        }
                        // Which fields are written follows from the inputs:
                        // a field set and not an identifier of a routine
                        // diagnostic event is written; a required one
                        // always, an optional one unless the event was cut.
                        for spec in def.fields() {
                            let name = format!("IRONAFS_F_{}", spec.name().to_ascii_uppercase());
                            let present = field(&fields, &name).is_some();
                            let expected = set.contains(&spec.name())
                                && !(spec.class() == DataClass::Identifier
                                    && def.stream() == catalogue::Stream::Diagnostic);
                            if !expected {
                                assert!(!present, "{name} was written");
                            } else if spec.required() {
                                assert!(present, "{name} is required");
                            } else {
                                assert!(present || encoded.truncated(), "{name} dropped unmarked");
                            }
                        }
                    }
                    Err(EncodeError::OverSizeLimit { stream, id }) => {
                        // A qualified cap carries every current catalogue
                        // event, fitted where necessary, so a refusal is a
                        // defect here (a refusal's same-sink replacement is
                        // checked in `it::fit` and `it::syslog`).
                        panic!("a qualified cap refused {stream:?} event {id}");
                    }
                }
            },
        );
}

#[test]
fn every_event_fits_the_full_journald_cap() {
    Property::new("every event fits 16 KiB").check(arbitrary_event, |event| {
        let encoded = journald_encoder(Policy::RevealIdentifiers)
            .encode(event)
            .unwrap();
        assert!(encoded.bytes().len() <= JOURNALD_MAX_DATAGRAM);
    });
}

#[test]
fn the_public_role_restriction_is_the_one_build_enforces() {
    for def in catalogue::ALL {
        assert_eq!(def.set_by().is_some(), def.unset_template().is_some());
    }
    // `events.over_size` may be built by any role, and carries a sequence
    // (naming an audit event) only from the daemon.
    let def = &catalogue::EVENTS_OVER_SIZE;
    let set_by = def.set_by().unwrap();
    assert!(set_by.contains(Role::Daemon));
    assert!(!set_by.contains(Role::Cli));
    let audit_drop = |role| {
        Event::builder(def, role)
            .unwrap()
            .with("stream", "audit")
            .unwrap()
            .with("event", u64::from(AUDIT_ID_MIN))
            .unwrap()
            .with("sequence", 1_u64)
            .unwrap()
            .build()
    };
    assert!(audit_drop(Role::Daemon).is_ok());
    assert!(matches!(
        audit_drop(Role::Cli),
        Err(EventError::RoleNotAllowed { .. })
    ));
}

#[test]
fn the_public_template_is_the_one_the_message_uses() {
    let unsequenced = Event::builder(&catalogue::AUDIT_GAP, Role::Daemon)
        .unwrap()
        .with_audit(daemon_audit_envelope(
            "client1",
            0x01,
            AuditOutcome::Uncertain,
            1,
        ))
        .unwrap()
        .with("kind", "possible-loss")
        .unwrap()
        .build()
        .unwrap();
    let def = unsequenced.def();
    assert_eq!(def.template(), "audit events {first} to {last}: {kind}");
    assert_eq!(
        def.unset_template(),
        Some("unsequenced audit events may be lost, count unknown: {kind}")
    );
    assert_eq!(unsequenced.template(), def.unset_template().unwrap());
    let encoded = journald_encoder(Policy::Routine)
        .encode(&unsequenced)
        .unwrap();
    let fields = parse_journald(encoded.bytes()).unwrap();
    assert_eq!(
        field(&fields, "MESSAGE"),
        Some(
            unsequenced
                .template()
                .replace("{kind}", "possible-loss")
                .as_bytes()
        )
    );
    assert_eq!(catalogue::VOLUME_OFFLINE.unset_template(), None);
}
