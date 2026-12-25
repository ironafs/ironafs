// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The RFC 5424 encoding: golden vectors written by hand from
//! `docs/specs/events.md` §5.9, the size bound of §5.9, point 7, and
//! properties over arbitrary events.

use ironafs_events::syslog::{AppName, HOSTNAME_MAX, Origin, SYSLOG_FALLBACK_MAX, SyslogEncoder};
use ironafs_events::{
    AuditOutcome, CapError, Delivery, Dropped, EncodeError, Event, Policy, Role, ServerText,
    Stream, catalogue,
};
use ironafs_test_support::{Property, Source};

use crate::support::{
    arbitrary_event, daemon_audit_envelope, golden_volume_offline, largest_origin, parse_syslog,
    syslog_encoder, worst_case_gap_envelope,
};

#[test]
fn volume_offline_under_the_routine_policy_matches_its_vector() {
    let encoded = syslog_encoder(Policy::Routine)
        .encode(&golden_volume_offline())
        .unwrap();
    assert_eq!(
        String::from_utf8_lossy(encoded.bytes()),
        "<28>1 - client1 ironafsd 4242 ironafs.diag.200 - event=volume.offline v=1 subsystem=volume \
         audience=operational f_message=\"[server text, length 7]\" \
         msg=\"volume [omitted] offline: [server text, length 7]\""
    );
}

#[test]
fn volume_offline_revealing_identifiers_matches_its_vector() {
    let encoded = syslog_encoder(Policy::RevealIdentifiers)
        .encode(&golden_volume_offline())
        .unwrap();
    assert_eq!(
        String::from_utf8_lossy(encoded.bytes()),
        "<28>1 - client1 ironafsd 4242 ironafs.diag.200 - event=volume.offline v=1 subsystem=volume \
         audience=operational f_volume=536870915 f_message=\"[server text, length 7]\" \
         msg=\"volume 536870915 offline: [server text, length 7]\""
    );
}

#[test]
fn a_direct_audit_free_event_with_no_procid_and_a_long_host_matches_its_vector() {
    let origin = Origin::new(
        &"h".repeat(HOSTNAME_MAX + 1),
        AppName::new("afs").unwrap(),
        None,
    );
    let event = Event::builder(&catalogue::EVENTS_LOST, Role::Cli)
        .unwrap()
        .direct()
        .unwrap()
        .with("reason", "sink unavailable")
        .unwrap()
        .with("count", 1_u8)
        .unwrap()
        .build()
        .unwrap();
    let encoded = SyslogEncoder::new(origin, Policy::Routine)
        .encode(&event)
        .unwrap();
    assert_eq!(
        String::from_utf8_lossy(encoded.bytes()),
        "<28>1 - - afs - ironafs.diag.1 - event=events.lost v=1 subsystem=events \
         audience=operational direct=1 f_reason=\"sink unavailable\" f_count=1 \
         msg=\"1 events lost: sink unavailable\""
    );
}

#[test]
fn an_audit_event_uses_the_log_audit_facility() {
    let event = Event::builder(&catalogue::AUDIT_GAP, Role::Daemon)
        .unwrap()
        .with_audit(daemon_audit_envelope(
            "client1",
            0x12,
            AuditOutcome::Uncertain,
            77,
        ))
        .unwrap()
        .with("first", 1_u64)
        .unwrap()
        .with("last", 1_u64)
        .unwrap()
        .with("kind", "uncertain")
        .unwrap()
        .build()
        .unwrap();
    let encoded = syslog_encoder(Policy::Routine).encode(&event).unwrap();
    // Facility 13, severity 4: 13 * 8 + 4.
    let text = String::from_utf8(encoded.into_bytes()).unwrap();
    assert!(
        text.starts_with("<108>1 - client1 ironafsd 4242 ironafs.audit.32768 - "),
        "{text}"
    );
    let (_, pairs) = parse_syslog(&text).unwrap();
    let pair = |key: &str| {
        pairs
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_str())
    };
    assert_eq!(pair("a_seq"), Some("77"));
    assert_eq!(pair("a_corr"), Some("12121212121212121212121212121212"));
    assert_eq!(pair("a_user"), Some("daemon"));
    assert_eq!(pair("a_princ"), Some("-"));
    assert_eq!(pair("a_outcome"), Some("uncertain"));
    assert_eq!(pair("f_first"), Some("1"));
    assert_eq!(pair("f_last"), Some("1"));
}

#[test]
fn the_largest_over_size_event_fits_the_fallback_cap() {
    // The largest is a direct write naming an audit event.
    let event = Event::over_size(
        Dropped::Audit {
            id: u16::MAX,
            sequence: u64::MAX,
        },
        Role::Daemon,
        Delivery::Direct,
    )
    .unwrap();
    let encoded = SyslogEncoder::new(largest_origin(), Policy::Routine)
        .encode(&event)
        .unwrap();
    assert!(!encoded.truncated());
    assert!(
        encoded.bytes().len() <= SYSLOG_FALLBACK_MAX,
        "{} octets",
        encoded.bytes().len()
    );
    // Counted by hand from section 5.9: a 150-octet header, 136 octets of
    // pairs (` direct=1` among them), and the 85-octet message with
    // ` msg="` and its closing quote.
    assert_eq!(encoded.bytes().len(), 378);
}

#[test]
fn the_largest_one_range_gap_fits_the_fallback_cap() {
    let event = Event::builder(&catalogue::AUDIT_GAP, Role::Daemon)
        .unwrap()
        .with_audit(worst_case_gap_envelope())
        .unwrap()
        .with("first", u64::MAX)
        .unwrap()
        .with("last", u64::MAX)
        .unwrap()
        .with("kind", "known-loss")
        .unwrap()
        .build()
        .unwrap();
    let encoded = SyslogEncoder::new(largest_origin(), Policy::Routine)
        .encode(&event)
        .unwrap();
    assert!(!encoded.truncated());
    assert!(
        encoded.bytes().len() <= SYSLOG_FALLBACK_MAX,
        "{} octets",
        encoded.bytes().len()
    );
    // Counted by hand from section 5.9: a 156-octet header (`ironafs.audit.32768`
    // and 64-byte `HOSTNAME`), 51 octets of identity pairs, 117 octets of
    // daemon-only audit envelope pairs, 77 octets of payload pairs, and the
    // 69-octet message with ` msg="` and its closing quote.
    assert_eq!(encoded.bytes().len(), 477);
}

#[test]
fn every_encoding_is_printable_ascii_within_its_cap() {
    Property::new("syslog encodings are printable ASCII and within the cap").check(
        |source: &mut Source| {
            (
                arbitrary_event(source),
                source.usize_in(0..=SYSLOG_FALLBACK_MAX),
            )
        },
        |(event, cap)| {
            let sink = match syslog_encoder(Policy::Routine).with_cap(*cap) {
                Ok(sink) => sink,
                Err(CapError::Unusable { needed }) => {
                    assert!(*cap < needed && needed <= SYSLOG_FALLBACK_MAX);
                    return;
                }
            };
            match sink.encode(event) {
                Ok(encoded) => {
                    let bytes = encoded.bytes();
                    assert!(bytes.len() <= *cap);
                    assert!(bytes.iter().all(|byte| (0x20..=0x7e).contains(byte)));
                    let def = event.def();
                    let text = String::from_utf8_lossy(bytes);
                    let msgid = match def.stream() {
                        Stream::Diagnostic => format!("ironafs.diag.{}", def.id()),
                        Stream::Audit => format!("ironafs.audit.{}", def.id()),
                    };
                    let (header, pairs) = parse_syslog(&text).unwrap();
                    if let Some(audit) = event.audit() {
                        assert_eq!(header[2], audit.host().as_str(), "{text}");
                    }
                    assert_eq!(header[5], msgid, "{text}");
                    assert_eq!(header[6], "-", "{text}");
                    let keys: Vec<&str> = pairs.iter().map(|(key, _)| key.as_str()).collect();
                    assert_eq!(keys[..4], ["event", "v", "subsystem", "audience"], "{text}");
                    assert_eq!(keys.last(), Some(&"msg"), "{text}");
                    assert_eq!(pairs[0].1, def.name(), "{text}");
                    assert_eq!(pairs[1].1, def.version().to_string(), "{text}");
                    assert_eq!(keys.contains(&"truncated"), encoded.truncated(), "{text}");
                    let is_audit = def.stream() == Stream::Audit;
                    for key in ["a_seq", "a_corr", "a_user", "a_princ", "a_outcome"] {
                        assert_eq!(keys.contains(&key), is_audit, "{key} in {text}");
                    }
                }
                Err(EncodeError::OverSizeLimit { stream, id }) => {
                    assert_eq!((stream, id), (event.def().stream(), event.def().id()));
                    assert_ne!(id, catalogue::AUDIT_GAP.id());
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
                    let replacement = Event::over_size(dropped, Role::Daemon, delivery).unwrap();
                    assert_eq!(replacement.is_direct(), event.is_direct());
                    assert!(sink.encode(&replacement).is_ok());
                }
            }
        },
    );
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
    let encoded = syslog_encoder(Policy::Routine).encode(&event).unwrap();
    assert_eq!(
        String::from_utf8_lossy(encoded.bytes()),
        "<108>1 - client1 ironafsd 4242 ironafs.audit.32768 - event=audit.gap v=1 \
         subsystem=daemon audience=audit a_seq=7 a_corr=00000000000000000000000000000000 \
         a_user=\"daemon\" a_princ=\"-\" a_outcome=\"uncertain\" f_kind=\"possible-loss\" \
         msg=\"unsequenced audit events may be lost, count unknown: possible-loss\""
    );
}

#[test]
fn every_event_fits_the_fallback_cap_with_the_usual_origin() {
    Property::new("every event fits 480 octets").check(arbitrary_event, |event| {
        let encoded = syslog_encoder(Policy::RevealIdentifiers)
            .encode(event)
            .unwrap();
        assert!(encoded.bytes().len() <= SYSLOG_FALLBACK_MAX);
    });
}

#[test]
fn server_text_cannot_imitate_the_key_value_suffix() {
    let event = Event::builder(&catalogue::VOLUME_OFFLINE, Role::Daemon)
        .unwrap()
        .with("volume", 1_u64)
        .unwrap()
        .with(
            "message",
            ServerText::from_wire(b"x truncated=1 event=forged direct=1"),
        )
        .unwrap()
        .build()
        .unwrap();
    let encoded = syslog_encoder(Policy::Routine).encode(&event).unwrap();
    let (header, pairs) = parse_syslog(std::str::from_utf8(encoded.bytes()).unwrap()).unwrap();
    assert_eq!(header[5], "ironafs.diag.200");
    let keys: Vec<&str> = pairs.iter().map(|(key, _)| key.as_str()).collect();
    assert_eq!(
        keys,
        ["event", "v", "subsystem", "audience", "f_message", "msg"]
    );
    assert_eq!(pairs[0].1, "volume.offline");
    assert_eq!(pairs[4].1, "[server text, length 35]");
    assert_eq!(
        pairs[5].1,
        "volume [omitted] offline: [server text, length 35]"
    );
}
