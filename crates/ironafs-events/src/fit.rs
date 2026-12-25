// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Fitting an encoding to its sink's cap: cut server text, then drop
//! optional fields, and refuse an event whose identity and required fields
//! alone do not fit; and qualifying a cap against the records every sink
//! must carry (`docs/specs/events.md` §5.10; ADR 0005, point 1.7).

use alloc::vec::Vec;
use core::error::Error;
use core::fmt;

use crate::catalogue::{self, Role, Stream};
use crate::event::{Delivery, Dropped, Event, EventError};
use crate::field::{AuditEnvelope, AuditHost, AuditOutcome, CorrelationId, Value};
use crate::redaction::Policy;
use crate::render::{Limits, truncated};
use crate::sink::{Count, Sink};
use crate::syslog::HOSTNAME_MAX;

/// A complete encoded message, within its sink's cap.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Encoded {
    bytes: Vec<u8>,
    truncated: bool,
}

impl Encoded {
    /// The message's bytes, as the sink's transport sends them.
    #[must_use]
    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }

    /// The message's bytes, by value.
    #[must_use]
    pub fn into_bytes(self) -> Vec<u8> {
        self.bytes
    }

    /// Whether server text was cut or an optional field dropped to fit, or
    /// server text was cut when it arrived. The message is marked; the
    /// caller counts it ([`Loss::Truncated`](crate::Loss::Truncated)).
    #[must_use]
    pub fn truncated(&self) -> bool {
        self.truncated
    }
}

/// Why an event was not encoded (`docs/specs/events.md` §7, point 2).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EncodeError {
    /// The event's identity and required fields alone, encoded, exceed the
    /// cap. The event is not delivered: the caller sends
    /// [`Event::over_size`] in its place, through the same encoder, and
    /// counts the loss. A qualified cap always carries the replacement.
    OverSizeLimit {
        /// The refused event's stream.
        stream: Stream,
        /// The refused event's id.
        id: u16,
    },
}

impl fmt::Display for EncodeError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::OverSizeLimit { stream, id } => write!(
                formatter,
                "{} event {id} is over the size limit",
                stream.name()
            ),
        }
    }
}

impl Error for EncodeError {}

/// Why a cap was refused (`docs/specs/events.md` §7, point 6).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CapError {
    /// The cap cannot carry the records every sink must: the largest
    /// `events.over_size` and the largest one-range `audit.gap`, encoded by
    /// this encoder. A sink with this cap is unusable.
    Unusable {
        /// The bytes the largest of those records takes.
        needed: usize,
    },
}

impl fmt::Display for CapError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unusable { needed } => write!(
                formatter,
                "the cap cannot carry the loss records, which need {needed} bytes"
            ),
        }
    }
}

impl Error for CapError {}

/// Writes one event's whole message into a sink, with nothing cut.
pub(crate) type WholeWriter<'a> = dyn Fn(&mut dyn Sink, &Event) + 'a;

/// Checks that `cap` carries every record of [`mandatory_records`] whole,
/// as `write` encodes it (`docs/specs/events.md` §5.10, point 6).
pub(crate) fn qualify(cap: usize, write: &WholeWriter<'_>) -> Result<(), CapError> {
    let Some(records) = mandatory_records() else {
        return Err(CapError::Unusable { needed: usize::MAX });
    };
    let mut needed = 0_usize;
    for record in records {
        // Every record is built from the catalogue's own choices, so none
        // fails; if one did, the cap could not be shown to carry it.
        let Ok(record) = record else {
            return Err(CapError::Unusable { needed: usize::MAX });
        };
        let mut count = Count::default();
        write(&mut count, &record);
        needed = needed.max(count.0);
    }
    if needed > cap {
        Err(CapError::Unusable { needed })
    } else {
        Ok(())
    }
}

/// The records every sink must carry, at the largest values their fields
/// take: the replacement of a refused event for each stream, each
/// delivered through the daemon and directly, and an `audit.gap` of each
/// kind with its worst-case daemon-only audit envelope, with one range
/// where the kind has one (ADR 0005, point 1.7).
fn mandatory_records() -> Option<[Result<Event, EventError>; 7]> {
    // 64 bytes of `"` are valid RFC 5424 `PRINTUSASCII` and double to 128
    // bytes under escaping in journald.
    let host = AuditHost::new(&"\"".repeat(HOSTNAME_MAX)).ok()?;
    let envelope = || {
        AuditEnvelope::daemon_only(
            CorrelationId::from_bytes([0xff; 16]),
            host.clone(),
            AuditOutcome::Uncertain,
            u64::MAX,
        )
    };
    let gap = |kind: &'static str| {
        Event::builder(&catalogue::AUDIT_GAP, Role::Daemon)?
            .with_audit(envelope())?
            .with("first", u64::MAX - 1)?
            .with("last", u64::MAX - 1)?
            .with("kind", kind)?
            .build()
    };
    let audit = Dropped::Audit {
        id: catalogue::AUDIT_ID_MAX,
        sequence: u64::MAX,
    };
    let diagnostic = Dropped::Diagnostic {
        id: catalogue::DIAGNOSTIC_ID_MAX,
    };
    Some([
        Event::over_size(audit, Role::Daemon, Delivery::Ordinary),
        Event::over_size(audit, Role::Daemon, Delivery::Direct),
        Event::over_size(diagnostic, Role::Daemon, Delivery::Ordinary),
        Event::over_size(diagnostic, Role::Daemon, Delivery::Direct),
        gap("known-loss"),
        gap("uncertain"),
        Event::builder(&catalogue::AUDIT_GAP, Role::Daemon).and_then(|builder| {
            builder
                .with_audit(envelope())?
                .with("kind", "possible-loss")?
                .build()
        }),
    ])
}

/// Writes one message into a sink: the event, the limits it is rendered
/// under, and whether those limits cut it.
pub(crate) type Writer<'a> = dyn Fn(&mut dyn Sink, Limits, bool) + 'a;

/// Encodes `event` with `write` within `cap` bytes, cutting as section
/// 5.10 says. Every candidate is measured by writing it into a [`Count`];
/// the one buffer is allocated at the chosen message's exact size, after it
/// is known to fit.
pub(crate) fn fit(
    event: &Event,
    policy: Policy,
    cap: usize,
    write: &Writer<'_>,
) -> Result<Encoded, EncodeError> {
    let fits = |limits: Limits| {
        let truncated = truncated(event, policy, limits);
        let mut count = Count::default();
        write(&mut count, limits, truncated);
        (count.0 <= cap).then_some((limits, truncated, count.0))
    };
    let (limits, truncated, size) = choose(event, fits).ok_or_else(|| {
        let def = event.def();
        EncodeError::OverSizeLimit {
            stream: def.stream,
            id: def.id,
        }
    })?;
    let mut bytes = Vec::with_capacity(size);
    write(&mut bytes, limits, truncated);
    Ok(Encoded { bytes, truncated })
}

/// The limits of the message to send: the whole event if it fits; else the
/// largest server text rendering that fits with every field; else, with
/// optional fields dropped, the whole text or the largest rendering that
/// fits; else none.
fn choose<T>(event: &Event, fits: impl Fn(Limits) -> Option<T>) -> Option<T> {
    if let Some(whole) = fits(Limits::NONE) {
        return Some(whole);
    }
    let longest = longest_text(event);
    for drop_optional in [false, true] {
        if drop_optional {
            let whole_text = Limits {
                text: None,
                drop_optional,
            };
            if let Some(found) = fits(whole_text) {
                return Some(found);
            }
        }
        let limits = |text| Limits {
            text: Some(text),
            drop_optional,
        };
        let Some(mut best) = fits(limits(0)) else {
            continue;
        };
        // The largest length that fits lies in 0..longest: bisect, keeping
        // `low` a length that fits and `high` one past the last candidate.
        // The size grows with the length because an event has at most one
        // server text field (section 5.1, point 4).
        let mut low = 0_usize;
        let mut high = longest;
        while high.saturating_sub(low) > 1 {
            let middle = low + (high - low) / 2;
            if let Some(found) = fits(limits(middle)) {
                low = middle;
                best = found;
            } else {
                high = middle;
            }
        }
        return Some(best);
    }
    None
}

/// The longest derived value of any server text in `event`.
fn longest_text(event: &Event) -> usize {
    (0..event.def().fields.len())
        .filter_map(|index| match event.value(index) {
            Some(Value::ServerText(text)) => Some(text.rendered_len()),
            _ => None,
        })
        .max()
        .unwrap_or(0)
}
