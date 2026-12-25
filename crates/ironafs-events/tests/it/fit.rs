// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Fitting to the cap, qualifying a cap against complete audit gaps and
//! replacements, and the replacement of a refused event
//! (`docs/specs/events.md` §5.10 and §10.5; ADR 0005, point 1.7). With the
//! complete audit envelope on `audit.gap`, every current catalogue entry
//! fits every sink's least qualified cap, so shortening server text,
//! dropping optional fields, and `OverSizeLimit` refusal are exercised
//! below qualification in each encoder's unit tests.

use ironafs_events::journald::{JOURNALD_MAX_DATAGRAM, JournaldEncoder};
use ironafs_events::syslog::{
    APP_NAME_MAX, AppName, HOSTNAME_MAX, SYSLOG_FALLBACK_MAX, SyslogEncoder,
};
use ironafs_events::{
    AUDIT_ID_MAX, AUDIT_ID_MIN, CapError, DIAGNOSTIC_ID_MAX, Delivery, Dropped, EncodeError,
    Encoded, Event, Policy, Reference, Role, SERVER_TEXT_MAX, TRUNCATION_MARKER, catalogue,
};

use crate::support::{
    field, journald_encoder, largest_origin, parse_journald, parse_syslog, syslog_encoder,
    worst_case_gap_envelope,
};
use crate::volume::volume_offline;

/// The catalogue's largest event: a direct `server.unreachable`, whose
/// reference is written twice.
fn direct_server_unreachable() -> Event {
    Event::builder(&catalogue::SERVER_UNREACHABLE, Role::Daemon)
        .unwrap()
        .direct()
        .unwrap()
        .with("server", Reference::from_bytes([0xee; 32]))
        .unwrap()
        .build()
        .unwrap()
}

/// The records section 5.10, point 6, names, built here from the
/// specification and not from the crate's own list: a replacement for
/// each stream, delivered both ways, at the largest id and sequence the
/// builder accepts, and a complete `audit.gap` of each kind.
fn loss_records() -> Vec<Event> {
    let gap = |kind| {
        Event::builder(&catalogue::AUDIT_GAP, Role::Daemon)
            .unwrap()
            .with_audit(worst_case_gap_envelope())
            .unwrap()
            .with("first", u64::MAX - 1)
            .unwrap()
            .with("last", u64::MAX - 1)
            .unwrap()
            .with("kind", kind)
            .unwrap()
            .build()
            .unwrap()
    };
    let mut records = Vec::new();
    for delivery in [Delivery::Ordinary, Delivery::Direct] {
        for dropped in [
            Dropped::Audit {
                id: AUDIT_ID_MAX,
                sequence: u64::MAX,
            },
            Dropped::Diagnostic {
                id: DIAGNOSTIC_ID_MAX,
            },
        ] {
            records.push(Event::over_size(dropped, Role::Daemon, delivery).unwrap());
        }
    }
    records.extend([
        gap("known-loss"),
        gap("uncertain"),
        Event::builder(&catalogue::AUDIT_GAP, Role::Daemon)
            .unwrap()
            .with_audit(worst_case_gap_envelope())
            .unwrap()
            .with("kind", "possible-loss")
            .unwrap()
            .build()
            .unwrap(),
    ]);
    records
}

/// One sink's encoder at its full cap, as a cap-taking constructor and an
/// encode function, so each test runs over both sinks.
enum Sink {
    Journald(JournaldEncoder),
    Syslog(SyslogEncoder),
}

impl Sink {
    fn all() -> [Self; 3] {
        [
            Self::Journald(journald_encoder(Policy::Routine)),
            Self::Syslog(syslog_encoder(Policy::Routine)),
            Self::Syslog(SyslogEncoder::new(largest_origin(), Policy::Routine)),
        ]
    }

    fn with_cap(&self, cap: usize) -> Result<Self, CapError> {
        Ok(match self {
            Self::Journald(encoder) => Self::Journald(encoder.clone().with_cap(cap)?),
            Self::Syslog(encoder) => Self::Syslog(encoder.clone().with_cap(cap)?),
        })
    }

    fn encode(&self, event: &Event) -> Result<Encoded, EncodeError> {
        match self {
            Self::Journald(encoder) => encoder.encode(event),
            Self::Syslog(encoder) => encoder.encode(event),
        }
    }
}

#[test]
fn a_cap_is_qualified_against_the_largest_loss_records() {
    for sink in Sink::all() {
        let needed = loss_records()
            .iter()
            .map(|record| sink.encode(record).unwrap().bytes().len())
            .max()
            .unwrap();
        assert_eq!(
            sink.with_cap(needed - 1).err(),
            Some(CapError::Unusable { needed })
        );
        assert_eq!(sink.with_cap(0).err(), Some(CapError::Unusable { needed }));
        let qualified = sink.with_cap(needed).unwrap();
        for record in loss_records() {
            let encoded = qualified.encode(&record).unwrap();
            assert!(!encoded.truncated());
        }
    }
}

/// Builds the worst-case daemon-only `audit.gap` of `kind`.
fn complete_gap(kind: &'static str) -> Event {
    let builder = Event::builder(&catalogue::AUDIT_GAP, Role::Daemon)
        .unwrap()
        .with_audit(worst_case_gap_envelope())
        .unwrap()
        .with("kind", kind)
        .unwrap();
    if kind == "possible-loss" {
        builder.build().unwrap()
    } else {
        builder
            .with("first", u64::MAX - 1)
            .unwrap()
            .with("last", u64::MAX - 1)
            .unwrap()
            .build()
            .unwrap()
    }
}

#[track_caller]
fn assert_syslog_complete_gap(
    encoder: &SyslogEncoder,
    gap: &Event,
    kind: &str,
    expected_len: usize,
) {
    let output = encoder.encode(gap).unwrap();
    assert!(!output.truncated(), "{kind}");
    assert_eq!(output.bytes().len(), expected_len, "syslog {kind}");
    assert!(output.bytes().len() <= SYSLOG_FALLBACK_MAX);

    let raw_host = "\"".repeat(HOSTNAME_MAX);
    let max_u64 = u64::MAX.to_string();
    let max_end = (u64::MAX - 1).to_string();
    let max_corr = "ff".repeat(16);
    let text = String::from_utf8(output.into_bytes()).unwrap();
    let (header, pairs) = parse_syslog(&text).unwrap();
    assert_eq!(header[2], raw_host, "{kind}");
    assert_eq!(header[5], "ironafs.audit.32768", "{kind}");
    let pair = |key: &str| {
        pairs
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_str())
    };
    assert_eq!(pair("a_seq"), Some(max_u64.as_str()), "{kind}");
    assert_eq!(pair("a_corr"), Some(max_corr.as_str()), "{kind}");
    assert_eq!(pair("a_user"), Some("daemon"), "{kind}");
    assert_eq!(pair("a_princ"), Some("-"), "{kind}");
    assert_eq!(pair("a_outcome"), Some("uncertain"), "{kind}");
    if kind == "possible-loss" {
        assert_eq!(pair("f_first"), None, "{kind}");
        assert_eq!(pair("f_last"), None, "{kind}");
    } else {
        assert_eq!(pair("f_first"), Some(max_end.as_str()), "{kind}");
        assert_eq!(pair("f_last"), Some(max_end.as_str()), "{kind}");
    }
}

#[track_caller]
fn assert_journald_complete_gap(
    encoder: &JournaldEncoder,
    gap: &Event,
    kind: &str,
    expected_len: usize,
) {
    let output = encoder.encode(gap).unwrap();
    assert!(!output.truncated(), "{kind}");
    assert_eq!(output.bytes().len(), expected_len, "journald {kind}");
    assert!(output.bytes().len() <= JOURNALD_MAX_DATAGRAM);

    let escaped_host = r#"\""#.repeat(HOSTNAME_MAX);
    let max_u64 = u64::MAX.to_string();
    let max_end = (u64::MAX - 1).to_string();
    let max_corr = "ff".repeat(16);
    let fields = parse_journald(output.bytes()).unwrap();
    assert_eq!(
        field(&fields, "MESSAGE_ID"),
        Some(&b"771546f4bcf0d0b7054f753000028000"[..])
    );
    assert_eq!(field(&fields, "IRONAFS_EVENT"), Some(&b"32768"[..]));
    assert_eq!(
        field(&fields, "IRONAFS_AUDIT_SEQUENCE"),
        Some(max_u64.as_bytes())
    );
    assert_eq!(
        field(&fields, "IRONAFS_AUDIT_CORRELATION"),
        Some(max_corr.as_bytes())
    );
    assert_eq!(
        field(&fields, "IRONAFS_AUDIT_HOST"),
        Some(escaped_host.as_bytes())
    );
    assert_eq!(field(&fields, "IRONAFS_AUDIT_USER"), Some(&b"daemon"[..]));
    assert_eq!(field(&fields, "IRONAFS_AUDIT_PRINCIPAL"), Some(&b"-"[..]));
    assert_eq!(
        field(&fields, "IRONAFS_AUDIT_OUTCOME"),
        Some(&b"uncertain"[..])
    );
    if kind == "possible-loss" {
        assert_eq!(field(&fields, "IRONAFS_F_FIRST"), None);
        assert_eq!(field(&fields, "IRONAFS_F_LAST"), None);
    } else {
        assert_eq!(field(&fields, "IRONAFS_F_FIRST"), Some(max_end.as_bytes()));
        assert_eq!(field(&fields, "IRONAFS_F_LAST"), Some(max_end.as_bytes()));
    }
}

/// Acceptance test `complete_gap_fit` (`docs/specs/events.md` §10.5):
/// all three `audit.gap` kinds with the final 5-digit audit id (`32_768`),
/// maximum escaped daemon-only identities (`"` repeated 64 times), full
/// headers and framing fit within `SYSLOG_FALLBACK_MAX` (480 octets) and
/// `JOURNALD_MAX_DATAGRAM` (16 KiB) without truncation or substitution,
/// and caps below the qualified minimum are refused.
#[test]
fn complete_gap_fit() {
    let syslog_largest = SyslogEncoder::new(largest_origin(), Policy::Routine);
    let syslog_usual = syslog_encoder(Policy::Routine);
    let journald_largest = JournaldEncoder::new(
        AppName::new(&"a".repeat(APP_NAME_MAX)).unwrap(),
        Policy::Routine,
    );
    let journald_usual = journald_encoder(Policy::Routine);

    // Refusal strictly below the qualified minimum on every sink.
    assert_eq!(
        syslog_largest.clone().with_cap(476).err(),
        Some(CapError::Unusable { needed: 477 })
    );
    assert_eq!(
        syslog_usual.clone().with_cap(430).err(),
        Some(CapError::Unusable { needed: 431 })
    );
    assert_eq!(
        journald_largest.clone().with_cap(775).err(),
        Some(CapError::Unusable { needed: 776 })
    );
    assert_eq!(
        journald_usual.clone().with_cap(735).err(),
        Some(CapError::Unusable { needed: 736 })
    );

    let syslog_largest_q = syslog_largest.with_cap(477).unwrap();
    let syslog_usual_q = syslog_usual.with_cap(431).unwrap();
    let journald_largest_q = journald_largest.with_cap(776).unwrap();
    let journald_usual_q = journald_usual.with_cap(736).unwrap();

    for (kind, s_largest, s_usual, j_largest, j_usual) in [
        ("known-loss", 477_usize, 431_usize, 776_usize, 736_usize),
        ("uncertain", 475, 429, 774, 734),
        ("possible-loss", 420, 374, 703, 663),
    ] {
        let gap = complete_gap(kind);
        assert_syslog_complete_gap(&syslog_largest_q, &gap, kind, s_largest);
        assert_syslog_complete_gap(&syslog_usual_q, &gap, kind, s_usual);
        assert_journald_complete_gap(&journald_largest_q, &gap, kind, j_largest);
        assert_journald_complete_gap(&journald_usual_q, &gap, kind, j_usual);
    }
}

#[test]
fn a_direct_replacement_fits_the_least_qualified_cap() {
    for sink in Sink::all() {
        let Err(CapError::Unusable { needed }) = sink.with_cap(0) else {
            panic!("a zero cap was qualified");
        };
        let sink = sink.with_cap(needed).unwrap();
        // Every current catalogue event fits at the least qualified cap;
        // exact refusal below qualification is exercised in `syslog::tests`.
        assert!(sink.encode(&direct_server_unreachable()).is_ok());
        let replacement = Event::over_size(
            Dropped::Diagnostic { id: 100 },
            Role::Daemon,
            Delivery::Direct,
        )
        .unwrap();
        let encoded = sink.encode(&replacement).unwrap();
        let text = String::from_utf8(encoded.bytes().to_vec()).unwrap();
        assert!(
            text.contains("event dropped: over the size limit (diagnostic event 100)"),
            "{text}"
        );
        match sink {
            Sink::Journald(_) => assert!(text.contains("\nIRONAFS_DIRECT=1\n"), "{text}"),
            Sink::Syslog(_) => assert!(text.contains(" audience=operational direct=1 "), "{text}"),
        }
        assert!(!encoded.truncated());
    }
}

#[test]
fn the_largest_accepted_loss_record_fits_the_least_qualified_cap() {
    let largest = complete_gap("known-loss");
    let over_size = Event::over_size(
        Dropped::Audit {
            id: AUDIT_ID_MAX,
            sequence: u64::MAX,
        },
        Role::Daemon,
        Delivery::Direct,
    )
    .unwrap();
    for sink in Sink::all() {
        let Err(CapError::Unusable { needed }) = sink.with_cap(0) else {
            panic!("a zero cap was qualified");
        };
        let qualified = sink.with_cap(needed).unwrap();
        let encoded = qualified.encode(&largest).unwrap();
        assert_eq!(encoded.bytes().len(), needed);
        assert!(!encoded.truncated());
        let replacement = qualified.encode(&over_size).unwrap();
        assert!(replacement.bytes().len() <= needed);
        assert!(!replacement.truncated());
    }
    // The largest syslog origin: 156 header octets, 51 identity pairs,
    // 117 audit envelope pairs, 77 payload pairs, and 76 of message
    // (section 10.5).
    let Err(CapError::Unusable { needed }) = Sink::all()[2].with_cap(0) else {
        panic!("a zero cap was qualified");
    };
    assert_eq!(needed, 477);
}

#[test]
fn a_qualified_cap_refuses_caps_below_the_complete_gap_size() {
    assert_eq!(
        SyslogEncoder::new(largest_origin(), Policy::Routine)
            .with_cap(378)
            .err(),
        Some(CapError::Unusable { needed: 477 })
    );
    assert_eq!(
        syslog_encoder(Policy::Routine).with_cap(275).err(),
        Some(CapError::Unusable { needed: 431 })
    );
    assert_eq!(
        journald_encoder(Policy::Routine).with_cap(434).err(),
        Some(CapError::Unusable { needed: 736 })
    );
}

#[test]
fn each_audit_replacement_names_its_sequence() {
    for sequence in [41_u64, 42] {
        let replacement = Event::over_size(
            Dropped::Audit {
                id: AUDIT_ID_MIN,
                sequence,
            },
            Role::Daemon,
            Delivery::Ordinary,
        )
        .unwrap();
        let message = format!(
            "event dropped: over the size limit (audit event {AUDIT_ID_MIN}, sequence {sequence})"
        );

        let journald = journald_encoder(Policy::Routine)
            .encode(&replacement)
            .unwrap();
        let fields = parse_journald(journald.bytes()).unwrap();
        assert_eq!(field(&fields, "MESSAGE"), Some(message.as_bytes()));
        assert_eq!(field(&fields, "IRONAFS_F_STREAM"), Some(&b"audit"[..]));
        assert_eq!(
            field(&fields, "IRONAFS_F_EVENT"),
            Some(AUDIT_ID_MIN.to_string().as_bytes())
        );
        assert_eq!(
            field(&fields, "IRONAFS_F_SEQUENCE"),
            Some(sequence.to_string().as_bytes())
        );

        let syslog = syslog_encoder(Policy::Routine)
            .encode(&replacement)
            .unwrap();
        assert_eq!(
            String::from_utf8_lossy(syslog.bytes()),
            format!(
                "<28>1 - client1 ironafsd 4242 ironafs.diag.3 - event=events.over_size v=1 \
                 subsystem=events audience=operational f_stream=\"audit\" f_event={AUDIT_ID_MIN} \
                 f_sequence={sequence} msg=\"{message}\""
            )
        );
    }
}

#[test]
fn text_counted_up_to_the_cap_is_marked_even_when_it_fits() {
    let event = volume_offline(Some(&[b'b'; SERVER_TEXT_MAX + 10]));
    let encoded = journald_encoder(Policy::Routine).encode(&event).unwrap();
    assert!(encoded.truncated());
    let fields = parse_journald(encoded.bytes()).unwrap();
    assert_eq!(
        field(&fields, "IRONAFS_F_MESSAGE"),
        Some(format!("[server text, length {SERVER_TEXT_MAX}]{TRUNCATION_MARKER}").as_bytes())
    );
    assert_eq!(field(&fields, "IRONAFS_TRUNCATED"), Some(&b"1"[..]));
}

/// The output buffer's capacity equals its length. That the size is
/// measured before the buffer is made is the structure of `fit` (spec
/// 5.10, point 1); this test checks only its visible result.
#[test]
fn the_output_buffer_is_exactly_its_length() {
    let event = volume_offline(Some(&[b'\n'; SERVER_TEXT_MAX]));
    for bytes in [
        journald_encoder(Policy::Routine)
            .encode(&event)
            .unwrap()
            .into_bytes(),
        syslog_encoder(Policy::Routine)
            .encode(&event)
            .unwrap()
            .into_bytes(),
    ] {
        assert_eq!(bytes.capacity(), bytes.len());
    }
}
