// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The journald encoding: golden vectors written by hand from
//! `docs/specs/events.md` §5.8, and properties over arbitrary events.

use ironafs_events::journald::{JOURNALD_MAX_DATAGRAM, JournaldEncoder};
use ironafs_events::syslog::{APP_NAME_MAX, AppName};
use ironafs_events::{
    CapError, DataClass, Delivery, Dropped, EncodeError, Event, EventError, Policy, Reference,
    Role, Stream, catalogue,
};
use ironafs_test_support::{Property, Source};

use crate::support::{
    arbitrary_event, arbitrary_event_and_fields, field, golden_volume_offline, is_journald_name,
    journald_encoder, largest_unknown_policy_delivery, parse_journald,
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
        Some(&b"771546f4bcf0d0b7054f753000020001"[..])
    );
    assert_eq!(field(&fields, "IRONAFS_STREAM"), Some(&b"audit"[..]));
}

#[test]
fn a_possible_loss_gap_writes_no_range() {
    let event = Event::builder(&catalogue::AUDIT_GAP, Role::Daemon)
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
    assert_eq!(field(&fields, "IRONAFS_F_FIRST"), None);
    assert_eq!(field(&fields, "IRONAFS_F_LAST"), None);
    assert_eq!(
        field(&fields, "IRONAFS_F_KIND"),
        Some(&b"possible-loss"[..])
    );
    assert!(!encoded.truncated());
}

#[test]
fn the_largest_unknown_policy_delivery_matches_its_vector() {
    let app = "a".repeat(APP_NAME_MAX);
    let max_encoder = JournaldEncoder::new(AppName::new(&app).unwrap(), Policy::Routine);
    let direct = largest_unknown_policy_delivery(true);
    let encoded = max_encoder.encode(&direct).unwrap();
    assert!(!encoded.truncated());
    assert!(encoded.bytes().len() <= JOURNALD_MAX_DATAGRAM);
    assert_eq!(encoded.bytes().len(), 543);
    let expected = format!(
        "MESSAGE=policy delivery unreadable-degraded: 262144 ignored paths \
         (64 named, 262080 omitted, overflow=false)\n\
MESSAGE_ID=771546f4bcf0d0b7054f75300001012c\n\
PRIORITY=5\n\
SYSLOG_IDENTIFIER={app}\n\
IRONAFS_EVENT=300\n\
IRONAFS_EVENT_VERSION=1\n\
IRONAFS_EVENT_NAME=config.unknown_policy_delivery\n\
IRONAFS_STREAM=diagnostic\n\
IRONAFS_SUBSYSTEM=config\n\
IRONAFS_AUDIENCE=admin\n\
IRONAFS_DIRECT=1\n\
IRONAFS_F_RESULT=unreadable-degraded\n\
IRONAFS_F_TOTAL=262144\n\
IRONAFS_F_NAMED=64\n\
IRONAFS_F_OMITTED=262080\n\
IRONAFS_F_OVERFLOW=false\n"
    );
    assert_eq!(String::from_utf8_lossy(encoded.bytes()), expected);

    let ordinary = largest_unknown_policy_delivery(false);
    assert_eq!(max_encoder.encode(&ordinary).unwrap().bytes().len(), 526);
    assert_eq!(
        journald_encoder(Policy::Routine)
            .encode(&direct)
            .unwrap()
            .bytes()
            .len(),
        503
    );
    assert_eq!(
        journald_encoder(Policy::Routine)
            .encode(&ordinary)
            .unwrap()
            .bytes()
            .len(),
        486
    );
}

#[test]
fn every_encoding_parses_names_well_and_stays_within_its_cap() {
    Property::new("journald encodings are well formed and within the cap")
        .cases(4_096)
        .check(
            |source: &mut Source| {
                let (event, set) = arbitrary_event_and_fields(source);
                (event, set, source.usize_in(0..=600))
            },
            |(event, set, cap)| {
                // Caps around the qualifying size, so refused caps, whole
                // encodings and same-sink replacements occur.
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
                        // Which fields are written follows from the inputs:
                        // a field set and not an identifier of a routine
                        // diagnostic event is written; a required one
                        // always, an optional one unless the event was cut.
                        for spec in def.fields() {
                            let name = format!("IRONAFS_F_{}", spec.name().to_ascii_uppercase());
                            let present = field(&fields, &name).is_some();
                            let expected = set.contains(&spec.name())
                                && !(spec.class() == DataClass::Identifier
                                    && def.stream() == Stream::Diagnostic);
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
                        assert_eq!((stream, id), (event.def().stream(), event.def().id()));
                        assert_eq!(
                            (stream, id),
                            (Stream::Diagnostic, 300),
                            "a qualified cap refused another event"
                        );
                        // The replacement goes through the same encoder.
                        let dropped = match stream {
                            Stream::Diagnostic => Dropped::Diagnostic { id },
                            Stream::Audit => Dropped::Audit { id, sequence: 1 },
                        };
                        let delivery = if event.is_direct() {
                            Delivery::Direct
                        } else {
                            Delivery::Ordinary
                        };
                        let replacement =
                            Event::over_size(dropped, Role::Daemon, delivery).unwrap();
                        assert_eq!(replacement.is_direct(), event.is_direct());
                        assert!(sink.encode(&replacement).is_ok());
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
            .with("event", 65_u64)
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
