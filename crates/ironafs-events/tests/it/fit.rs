// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Fitting to the cap, qualifying a cap, and the replacement of a refused
//! event (`docs/specs/events.md` §5.10; ADR 0005, point 1.7). Cutting
//! server text and dropping optional fields happen only below a qualified
//! cap for the catalogue's current entries, so the unit tests of each
//! encoder exercise them.

use ironafs_events::journald::JournaldEncoder;
use ironafs_events::syslog::{APP_NAME_MAX, AppName, HOSTNAME_MAX, Origin, SyslogEncoder};
use ironafs_events::{
    CapError, Dropped, EncodeError, Encoded, Event, Policy, Reference, Role, SERVER_TEXT_MAX,
    ServerText, Stream, TRUNCATION_MARKER, catalogue,
};

use crate::support::{field, journald_encoder, parse_journald, syslog_encoder};

fn volume_offline(message: Option<&[u8]>) -> Event {
    let builder = Event::builder(&catalogue::VOLUME_OFFLINE, Role::Daemon)
        .unwrap()
        .with("volume", 7_u64)
        .unwrap();
    match message {
        Some(bytes) => builder
            .with("message", ServerText::from_wire(bytes))
            .unwrap(),
        None => builder,
    }
    .build()
    .unwrap()
}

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
/// specification and not from the crate's own list.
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
    vec![
        Event::over_size(
            Dropped::Audit {
                id: u16::MAX,
                sequence: u64::MAX,
            },
            Role::Daemon,
        )
        .unwrap(),
        Event::builder(&catalogue::EVENTS_OVER_SIZE, Role::Cli)
            .unwrap()
            .direct()
            .unwrap()
            .with("stream", "diagnostic")
            .unwrap()
            .with("event", u16::MAX)
            .unwrap()
            .build()
            .unwrap(),
        gap("known-loss"),
        gap("uncertain"),
        Event::builder(&catalogue::AUDIT_GAP, Role::Daemon)
            .unwrap()
            .with("kind", "possible-loss")
            .unwrap()
            .build()
            .unwrap(),
    ]
}

/// One sink's encoder at its full cap, as a cap-taking constructor and an
/// encode function, so each test runs over both sinks.
enum Sink {
    Journald(JournaldEncoder),
    Syslog(SyslogEncoder),
}

impl Sink {
    fn all() -> [Self; 3] {
        let largest = Origin::new(
            &"h".repeat(HOSTNAME_MAX),
            AppName::new(&"a".repeat(APP_NAME_MAX)).unwrap(),
            Some(u32::MAX),
        );
        [
            Self::Journald(journald_encoder(Policy::Routine)),
            Self::Syslog(syslog_encoder(Policy::Routine)),
            Self::Syslog(SyslogEncoder::new(largest, Policy::Routine)),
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
        // with the same cap.
        let sink = sink.with_cap(needed).unwrap();
        let refused = sink.encode(&direct_server_unreachable()).unwrap_err();
        assert_eq!(
            refused,
            EncodeError::OverSizeLimit {
                stream: Stream::Diagnostic,
                id: 100
            }
        );
        let EncodeError::OverSizeLimit { id, .. } = refused;
        let replacement = Event::over_size(Dropped::Diagnostic { id }, Role::Daemon).unwrap();
        let encoded = sink.encode(&replacement).unwrap();
        let text = String::from_utf8(encoded.bytes().to_vec()).unwrap();
        assert!(
            text.contains("event dropped: over the size limit (diagnostic event 100, sequence -)"),
            "{text}"
        );
        assert!(!encoded.truncated());
    }
}

#[test]
fn each_audit_replacement_names_its_sequence() {
    for sequence in [41_u64, 42] {
        let replacement =
            Event::over_size(Dropped::Audit { id: 7, sequence }, Role::Daemon).unwrap();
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
