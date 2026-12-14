// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests for the RFC 5424 header fields (`docs/specs/events.md` §5.9), and
//! for cutting server text to fit (§5.10, point 2) at a cap set below
//! qualification, where the catalogue's current entries are cut.

use alloc::string::String;

use super::{AppName, HOSTNAME_MAX, Origin, OriginError, SYSLOG_FALLBACK_MAX, SyslogEncoder};
use crate::catalogue::{self, Role};
use crate::event::Event;
use crate::field::{ServerText, TRUNCATION_MARKER};
use crate::redaction::Policy;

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
    assert_eq!(encoder.with_cap(400).unwrap().cap, 400);
}

/// An encoder with `cap` set directly, below what `with_cap` qualifies.
fn unqualified(cap: usize) -> SyslogEncoder {
    let origin = Origin::new("client1", AppName::new("ironafsd").unwrap(), Some(4242));
    let mut encoder = SyslogEncoder::new(origin, Policy::Routine);
    encoder.cap = cap;
    encoder
}

fn volume_offline() -> Event {
    Event::builder(&catalogue::VOLUME_OFFLINE, Role::Daemon)
        .unwrap()
        .with("volume", 7_u64)
        .unwrap()
        .with("message", ServerText::from_wire(b"server message"))
        .unwrap()
        .build()
        .unwrap()
}

#[test]
fn server_text_is_left_out_whole_to_fit_and_marked() {
    let event = volume_offline();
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
    assert_eq!(
        unqualified(50).encode(&volume_offline()),
        Err(crate::fit::EncodeError::OverSizeLimit {
            stream: catalogue::Stream::Diagnostic,
            id: 200
        })
    );
}
