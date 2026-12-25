// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests for the RFC 5424 header fields (`docs/specs/events.md` §5.9), and
//! for cutting server text to fit (§5.10, point 2) at a cap set below
//! qualification, where the catalogue's current entries are cut.

use alloc::string::String;

use super::{
    APP_NAME_MAX, AppName, HOSTNAME_MAX, Origin, OriginError, SYSLOG_FALLBACK_MAX, SyslogEncoder,
};
use crate::catalogue::{self, Role, Stream};
use crate::event::{Delivery, Dropped, Event};
use crate::field::{Reference, SERVER_TEXT_MAX, ServerText, TRUNCATION_MARKER};
use crate::fit::EncodeError;
use crate::redaction::Policy;
use crate::tests::volume::volume_offline;

#[test]
fn app_name_refuses_empty_long_and_unprintable_names() {
    assert_eq!(AppName::new(""), Err(OriginError::EmptyAppName));
    assert_eq!(
        AppName::new(&"a".repeat(49)),
        Err(OriginError::AppNameTooLong)
    );
    assert_eq!(
        AppName::new("iron afs"),
        Err(OriginError::AppNameNotPrintable)
    );
    assert_eq!(
        AppName::new("ironafs\u{e9}"),
        Err(OriginError::AppNameNotPrintable)
    );
    assert_eq!(
        AppName::new(&"a".repeat(48)).map(|name| name.as_str().len()),
        Ok(48)
    );
}

#[test]
fn a_host_name_outside_the_rules_is_the_nil_value() {
    let app = AppName::new("ironafsd").unwrap();
    for bad in [
        String::new(),
        "a".repeat(HOSTNAME_MAX + 1),
        String::from("host name"),
    ] {
        assert_eq!(
            Origin::new(&bad, app.clone(), None).hostname,
            None,
            "{bad:?}"
        );
    }
    let longest = "a".repeat(HOSTNAME_MAX);
    assert_eq!(Origin::new(&longest, app, None).hostname, Some(longest));
}

#[test]
fn with_cap_never_raises_the_cap() {
    let origin = Origin::new("h", AppName::new("ironafsd").unwrap(), None);
    let encoder = SyslogEncoder::new(origin, Policy::Routine);
    assert_eq!(
        encoder.clone().with_cap(usize::MAX).unwrap().cap,
        SYSLOG_FALLBACK_MAX
    );
    assert_eq!(encoder.with_cap(450).unwrap().cap, 450);
}

/// An encoder with `cap` set directly, below what `with_cap` qualifies.
fn unqualified(cap: usize) -> SyslogEncoder {
    let origin = Origin::new("client1", AppName::new("ironafsd").unwrap(), Some(4242));
    let mut encoder = SyslogEncoder::new(origin, Policy::Routine);
    encoder.cap = cap;
    encoder
}

#[test]
fn server_text_is_left_out_whole_to_fit_and_marked() {
    let event = volume_offline(Some(b"server message"));
    let whole = unqualified(SYSLOG_FALLBACK_MAX).encode(&event).unwrap();
    let encoded = unqualified(whole.bytes().len() - 1).encode(&event).unwrap();
    assert!(encoded.truncated());
    assert_eq!(
        String::from_utf8_lossy(encoded.bytes()),
        alloc::format!(
            "<28>1 - client1 ironafsd 4242 ironafs.diag.200 - event=volume.offline v=1 \
             subsystem=volume audience=operational truncated=1 \
             f_message=\"{TRUNCATION_MARKER}\" msg=\"volume [omitted] offline: {TRUNCATION_MARKER}\""
        )
    );
}

#[test]
fn an_event_whose_required_fields_do_not_fit_is_refused_below_qualification() {
    let event = Event::builder(&catalogue::SERVER_UNREACHABLE, Role::Daemon)
        .unwrap()
        .direct()
        .unwrap()
        .with("server", Reference::from_bytes([0xee; 32]))
        .unwrap()
        .build()
        .unwrap();
    let exact = unqualified(SYSLOG_FALLBACK_MAX)
        .encode(&event)
        .unwrap()
        .bytes()
        .len();
    assert!(unqualified(exact).encode(&event).is_ok());
    let refused = unqualified(exact - 1).encode(&event);
    assert_eq!(
        refused,
        Err(EncodeError::OverSizeLimit {
            stream: Stream::Diagnostic,
            id: 100
        })
    );
    let Err(EncodeError::OverSizeLimit { id, .. }) = refused else {
        panic!("expected OverSizeLimit below the required-fields size");
    };

    // Encode the replacement for that refusal with a qualified encoder of the
    // same origin, keeping the refused event's direct delivery.
    let origin = Origin::new("client1", AppName::new("ironafsd").unwrap(), Some(4242));
    let qualified = SyslogEncoder::new(origin, Policy::Routine)
        .with_cap(431)
        .unwrap();
    let replacement =
        Event::over_size(Dropped::Diagnostic { id }, Role::Daemon, Delivery::Direct).unwrap();
    assert_eq!(replacement.is_direct(), event.is_direct());
    let encoded = qualified.encode(&replacement).unwrap();
    assert!(!encoded.truncated());
    assert!(encoded.bytes().len() <= 431);
    let text = String::from_utf8(encoded.into_bytes()).unwrap();
    assert!(text.contains(" audience=operational direct=1 "), "{text}");
    assert!(
        text.contains("event dropped: over the size limit (diagnostic event 100)"),
        "{text}"
    );
}

#[test]
fn largest_origin_volume_offline_shortens_below_qualification() {
    let origin = Origin::new(
        &"h".repeat(HOSTNAME_MAX),
        AppName::new(&"a".repeat(APP_NAME_MAX)).unwrap(),
        Some(u32::MAX),
    );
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
    let mut encoder = SyslogEncoder::new(origin, Policy::RevealIdentifiers);
    let whole = encoder.encode(&volume).unwrap();
    assert_eq!(whole.bytes().len(), 394);
    encoder.cap = 378;
    let cut = encoder.encode(&volume).unwrap();
    assert_eq!(cut.bytes().len(), 344);
    assert!(cut.truncated());
    let text = String::from_utf8(cut.into_bytes()).unwrap();
    assert!(!text.contains("[server text"), "{text}");
    assert!(
        text.contains(&alloc::format!(" f_message=\"{TRUNCATION_MARKER}\" ")),
        "{text}"
    );
    assert!(text.contains(" f_volume=18446744073709551615 "), "{text}");
}
