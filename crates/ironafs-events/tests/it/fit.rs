// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Fitting to the cap, qualifying a cap, and the replacement of a refused
//! event (`docs/specs/events.md` §5.10; ADR 0005, point 1.7). Shortening
//! server text, where its field stays and holds only the marker, happens
//! at a qualified cap, and is checked here. Dropping an optional field
//! happens only below a qualified cap for the catalogue's current entries,
//! so the unit tests of each encoder exercise it.

use ironafs_events::journald::JournaldEncoder;
use ironafs_events::syslog::SyslogEncoder;
use ironafs_events::{
    CapError, Delivery, Dropped, EncodeError, Encoded, Event, Policy, Reference, Role,
    SERVER_TEXT_MAX, ServerText, Stream, TRUNCATION_MARKER, catalogue,
};

use crate::support::{
    field, journald_encoder, largest_origin, largest_unknown_policy_delivery, parse_journald,
    syslog_encoder,
};
use crate::volume::volume_offline;

/// A direct `server.unreachable`, whose 64-hex-digit reference is written
/// twice (385 octets with the largest syslog header, above its 378-octet
/// least qualified cap).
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
/// builder accepts, and a gap of each kind.
fn loss_records() -> Vec<Event> {
    let gap = |kind| {
        Event::builder(&catalogue::AUDIT_GAP, Role::Daemon)
            .unwrap()
            .with("first", u64::MAX)
            .unwrap()
            .with("last", u64::MAX)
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
                id: u16::MAX,
                sequence: u64::MAX,
            },
            Dropped::Diagnostic { id: u16::MAX },
        ] {
            records.push(Event::over_size(dropped, Role::Daemon, delivery).unwrap());
        }
    }
    records.extend([
        gap("known-loss"),
        gap("uncertain"),
        Event::builder(&catalogue::AUDIT_GAP, Role::Daemon)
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

#[test]
fn the_replacement_fits_wherever_the_original_was_refused() {
    for sink in Sink::all() {
        let Err(CapError::Unusable { needed }) = sink.with_cap(0) else {
            panic!("a zero cap was qualified");
        };
        // The original and its replacement go through the same encoder,
        // with the same cap, and the replacement is delivered as the
        // original was: directly. At its least qualified cap journald still
        // carries `server.unreachable`, so only the syslog sinks refuse the
        // original; the direct replacement is checked on every sink.
        let sink = sink.with_cap(needed).unwrap();
        let original = sink.encode(&direct_server_unreachable());
        match sink {
            Sink::Journald(_) => assert!(original.is_ok(), "{original:?}"),
            Sink::Syslog(_) => assert_eq!(
                original,
                Err(EncodeError::OverSizeLimit {
                    stream: Stream::Diagnostic,
                    id: 100
                })
            ),
        }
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
    let largest = Event::over_size(
        Dropped::Audit {
            id: u16::MAX,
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
        let encoded = sink.with_cap(needed).unwrap().encode(&largest).unwrap();
        assert_eq!(encoded.bytes().len(), needed);
    }
    // The largest syslog origin: 150 header octets, 136 of pairs and 92 of
    // message (section 10.5).
    let Err(CapError::Unusable { needed }) = Sink::all()[2].with_cap(0) else {
        panic!("a zero cap was qualified");
    };
    assert_eq!(needed, 378);
}

/// What a qualified cap promises is only the loss records (section 5.10,
/// point 6). At the least qualified cap of the largest syslog origin, 378
/// octets: a direct `server.unreachable` (385) is refused; the ordinary one
/// (376) fits; and the largest `volume.offline` (a direct write revealing
/// identifiers, volume 2^64 - 1, more than 256 bytes of server text: 394
/// whole) is shortened to 344: its `message` field is still written, and
/// holds only the marker in place of the derived value. No field is
/// dropped.
#[test]
fn a_qualified_cap_promises_only_the_loss_records() {
    let sink = SyslogEncoder::new(largest_origin(), Policy::Routine)
        .with_cap(378)
        .unwrap();
    assert_eq!(
        sink.encode(&direct_server_unreachable()),
        Err(EncodeError::OverSizeLimit {
            stream: Stream::Diagnostic,
            id: 100
        })
    );
    let ordinary = Event::builder(&catalogue::SERVER_UNREACHABLE, Role::Daemon)
        .unwrap()
        .with("server", Reference::from_bytes([0xee; 32]))
        .unwrap()
        .build()
        .unwrap();
    assert_eq!(sink.encode(&ordinary).unwrap().bytes().len(), 376);
    let volume = Event::builder(&catalogue::VOLUME_OFFLINE, Role::Daemon)
        .unwrap()
        .direct()
        .unwrap()
        .with("volume", u64::MAX)
        .unwrap()
        .with(
            "message",
            ServerText::from_wire(&[b'x'; SERVER_TEXT_MAX + 1]),
        )
        .unwrap()
        .build()
        .unwrap();
    let revealing = SyslogEncoder::new(largest_origin(), Policy::RevealIdentifiers);
    let whole = revealing.encode(&volume).unwrap();
    assert_eq!(whole.bytes().len(), 394);
    let cut = revealing.with_cap(378).unwrap().encode(&volume).unwrap();
    assert_eq!(cut.bytes().len(), 344);
    assert!(cut.truncated());
    let text = String::from_utf8(cut.into_bytes()).unwrap();
    assert!(!text.contains("[server text"), "{text}");
    assert!(
        text.contains(&format!(" f_message=\"{TRUNCATION_MARKER}\" ")),
        "{text}"
    );
    assert!(text.contains(" f_volume=18446744073709551615 "), "{text}");
}

#[test]
fn unknown_policy_delivery_is_replaced_at_journalds_least_qualified_cap() {
    let sink = journald_encoder(Policy::Routine).with_cap(434).unwrap();
    assert_eq!(
        sink.encode(&largest_unknown_policy_delivery(true)),
        Err(EncodeError::OverSizeLimit {
            stream: Stream::Diagnostic,
            id: 300
        })
    );
    let replacement = Event::over_size(
        Dropped::Diagnostic { id: 300 },
        Role::Daemon,
        Delivery::Direct,
    )
    .unwrap();
    assert!(sink.encode(&replacement).is_ok());
}

#[test]
fn each_audit_replacement_names_its_sequence() {
    for sequence in [41_u64, 42] {
        let replacement = Event::over_size(
            Dropped::Audit { id: 7, sequence },
            Role::Daemon,
            Delivery::Ordinary,
        )
        .unwrap();
        let message =
            format!("event dropped: over the size limit (audit event 7, sequence {sequence})");

        let journald = journald_encoder(Policy::Routine)
            .encode(&replacement)
            .unwrap();
        let fields = parse_journald(journald.bytes()).unwrap();
        assert_eq!(field(&fields, "MESSAGE"), Some(message.as_bytes()));
        assert_eq!(field(&fields, "IRONAFS_F_STREAM"), Some(&b"audit"[..]));
        assert_eq!(field(&fields, "IRONAFS_F_EVENT"), Some(&b"7"[..]));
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
                 subsystem=events audience=operational f_stream=\"audit\" f_event=7 \
                 f_sequence={sequence} msg=\"{message}\""
            )
        );
    }
}

#[test]
fn an_event_whose_required_fields_do_not_fit_is_refused() {
    let event = direct_server_unreachable();
    let exact = syslog_encoder(Policy::Routine)
        .encode(&event)
        .unwrap()
        .bytes()
        .len();
    assert!(
        syslog_encoder(Policy::Routine)
            .with_cap(exact)
            .unwrap()
            .encode(&event)
            .is_ok()
    );
    assert_eq!(
        syslog_encoder(Policy::Routine)
            .with_cap(exact - 1)
            .unwrap()
            .encode(&event),
        Err(EncodeError::OverSizeLimit {
            stream: Stream::Diagnostic,
            id: 100
        })
    );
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
