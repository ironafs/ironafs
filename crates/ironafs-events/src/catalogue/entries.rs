// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The catalogue's entries (`docs/specs/events.md` §5.1, point 8). No
//! entry is published yet, so none is frozen (ADR 0004, O2, point 2).

use super::{
    Audience, Condition, DataClass, EventDef, FieldKind, FieldSpec, Roles, Severity, Stream,
    Subsystem,
};

const fn field(name: &'static str, kind: FieldKind, class: DataClass, required: bool) -> FieldSpec {
    FieldSpec {
        name,
        kind,
        class,
        required,
        choices: &[],
        max: u64::MAX,
    }
}

/// A required unsigned field of public class that takes values up to
/// `max`.
const fn bounded(name: &'static str, max: u64) -> FieldSpec {
    FieldSpec {
        name,
        kind: FieldKind::Unsigned,
        class: DataClass::Public,
        required: true,
        choices: &[],
        max,
    }
}

/// A required static text field that takes only `choices`.
const fn choice(name: &'static str, choices: &'static [&'static str]) -> FieldSpec {
    FieldSpec {
        name,
        kind: FieldKind::Static,
        class: DataClass::Public,
        required: true,
        choices,
        max: u64::MAX,
    }
}

/// The reasons `events.lost` names: [`Loss::reason`](crate::Loss::reason)
/// of each loss.
const LOSS_REASONS: &[&str] = &[
    "over the size limit",
    "queue full",
    "sink stalled",
    "sink unavailable",
    "truncated, delivered in part",
];

/// The subsystems' names, as [`Subsystem::name`] gives them.
const SUBSYSTEM_NAMES: &[&str] = &[
    "events", "daemon", "rx", "server", "volume", "cache", "config", "adapter",
];

/// The streams' names, as [`Stream::name`] gives them.
const STREAM_NAMES: &[&str] = &["diagnostic", "audit"];

/// The kinds of audit gap (ADR 0004, O9, point 4).
const GAP_KINDS: &[&str] = &["known-loss", "uncertain", "possible-loss"];

/// The gap kind with no sequence range: events never admitted before a
/// crash, of unknown count (ADR 0004, O9, point 4, and O10, point 9).
const UNSEQUENCED_GAP: &str = "possible-loss";

/// The delivery results `config.unknown_policy_delivery` names
/// (`docs/specs/config-schema.md` §5.8, point 2, and §5.9, point 3).
const POLICY_DELIVERY_RESULTS: &[&str] = &[
    "unmanaged-absent",
    "unmanaged-directive",
    "valid",
    "unreadable-degraded",
    "unreadable-failed",
    "incompatible",
];

/// Events lost at a bound, with the reason and how many (ADR 0004, O3,
/// point 3, and O7, point 3).
pub static EVENTS_LOST: EventDef = EventDef {
    stream: Stream::Diagnostic,
    id: 1,
    version: 1,
    name: "events.lost",
    severity: Severity::Warning,
    audience: Audience::Operational,
    subsystem: Subsystem::Events,
    fields: &[
        choice("reason", LOSS_REASONS),
        field("count", FieldKind::Unsigned, DataClass::Public, true),
    ],
    template: "{count} events lost: {reason}",
    meaning: "Events were not delivered to the log because a bound was reached.",
    remedy: "If it repeats, look for the cause of the event volume or the stalled log sink.",
    producers: Roles::ALL,
    condition: None,
};

/// Events a subsystem's rate limit refused, summarised (ADR 0004, O7,
/// points 1 and 2).
pub static EVENTS_SUPPRESSED: EventDef = EventDef {
    stream: Stream::Diagnostic,
    id: 2,
    version: 1,
    name: "events.suppressed",
    severity: Severity::Notice,
    audience: Audience::Operational,
    subsystem: Subsystem::Events,
    fields: &[
        choice("subsystem", SUBSYSTEM_NAMES),
        field("count", FieldKind::Unsigned, DataClass::Public, true),
    ],
    template: "{count} {subsystem} events suppressed by the rate limit",
    meaning: "A subsystem emitted more events than its limit allows; these were counted and not logged.",
    remedy: "Look at the subsystem's first events before the suppression for the cause.",
    producers: Roles::ALL,
    condition: None,
};

/// "Event dropped: over the size limit" (ADR 0005, point 1.7). Its fields
/// name the dropped event: its stream, its id and, for an audit event, the
/// sequence it was assigned, so each lost audit occurrence is named.
pub static EVENTS_OVER_SIZE: EventDef = EventDef {
    stream: Stream::Diagnostic,
    id: 3,
    version: 1,
    name: "events.over_size",
    severity: Severity::Warning,
    audience: Audience::Operational,
    subsystem: Subsystem::Events,
    fields: &[
        choice("stream", STREAM_NAMES),
        // An event id is 16 bits (ADR 0004, O2, point 6).
        bounded("event", u16::MAX as u64),
        field("sequence", FieldKind::Unsigned, DataClass::Public, true),
    ],
    template: "event dropped: over the size limit ({stream} event {event}, sequence {sequence})",
    meaning: "An event's identity and required fields did not fit the log sink's size limit, so it was not delivered.",
    remedy: "Report it: the event's definition needs a smaller encoding. For an audit event, treat its sequence as missing from the audit record.",
    producers: Roles::ALL,
    condition: Some(Condition {
        selector: "stream",
        unset_with: "diagnostic",
        fields: &["sequence"],
        unset_template: "event dropped: over the size limit ({stream} event {event})",
        // Only the daemon assigns audit sequences (ADR 0004, O9, point 1).
        set_by: Roles::DAEMON,
    }),
};

/// A server stopped answering. Logged once per state change (ADR 0004, O7,
/// point 1).
pub static SERVER_UNREACHABLE: EventDef = EventDef {
    stream: Stream::Diagnostic,
    id: 100,
    version: 1,
    name: "server.unreachable",
    severity: Severity::Error,
    audience: Audience::Admin,
    subsystem: Subsystem::Server,
    fields: &[field(
        "server",
        FieldKind::Reference,
        DataClass::Reference,
        true,
    )],
    template: "server {server} unreachable",
    meaning: "A server stopped answering; requests to it fail over or wait.",
    remedy: "Check the server and the network path to it.",
    producers: Roles::DAEMON,
    condition: None,
};

/// A server answers again (ADR 0004, O7, point 1).
pub static SERVER_REACHABLE: EventDef = EventDef {
    stream: Stream::Diagnostic,
    id: 101,
    version: 1,
    name: "server.reachable",
    severity: Severity::Notice,
    audience: Audience::Admin,
    subsystem: Subsystem::Server,
    fields: &[field(
        "server",
        FieldKind::Reference,
        DataClass::Reference,
        true,
    )],
    template: "server {server} reachable",
    meaning: "A server that was unreachable answers again.",
    remedy: "None.",
    producers: Roles::DAEMON,
    condition: None,
};

/// A volume is offline. The server's message appears only as its derived
/// value (`docs/specs/events.md` §5.3).
pub static VOLUME_OFFLINE: EventDef = EventDef {
    stream: Stream::Diagnostic,
    id: 200,
    version: 1,
    name: "volume.offline",
    severity: Severity::Warning,
    audience: Audience::Operational,
    subsystem: Subsystem::Volume,
    fields: &[
        field("volume", FieldKind::Unsigned, DataClass::Identifier, true),
        field(
            "message",
            FieldKind::ServerText,
            DataClass::ServerText,
            false,
        ),
    ],
    template: "volume {volume} offline: {message}",
    meaning: "A file server reports a volume offline; reads of it fail until it returns.",
    remedy: "Ask the cell's administrators why the volume is offline.",
    producers: Roles::DAEMON,
    condition: None,
};

/// Summary of ignored policy paths from one policy delivery
/// (`docs/specs/config-schema.md` §5.9, point 3; ADR 0004, O6, point 1,
/// and O19, point 2).
pub static CONFIG_UNKNOWN_POLICY_DELIVERY: EventDef = EventDef {
    stream: Stream::Diagnostic,
    id: 300,
    version: 1,
    name: "config.unknown_policy_delivery",
    severity: Severity::Notice,
    audience: Audience::Admin,
    subsystem: Subsystem::Config,
    fields: &[
        choice("result", POLICY_DELIVERY_RESULTS),
        // At most `config.sources_max` (64) files times `MAX_DEFINITIONS`
        // (4,096) (`docs/specs/config-schema.md` §6).
        bounded("total", 262_144),
        // At most `config.unknown_reported_max` (64)
        // (`docs/specs/config-schema.md` §5.2.9).
        bounded("named", 64),
        // At most `262,144 - 64` (`docs/specs/config-schema.md` §6).
        bounded("omitted", 262_080),
        field("overflow", FieldKind::Bool, DataClass::Public, true),
    ],
    template: "policy delivery {result}: {total} ignored paths ({named} named, {omitted} omitted, overflow={overflow})",
    meaning: "A policy delivery completed or was refused; the summary records its result and counts of ignored policy paths, while ordered path details remain in authorised diagnostics.",
    remedy: "Inspect the ordered unknown-policy report with afs status, afs config show, or an authorised support bundle.",
    producers: Roles::DAEMON,
    condition: None,
};

/// Audit events lost or of uncertain outcome, by sequence range (ADR 0004,
/// O9, point 4). `kind` is `known-loss` or `uncertain`, with the range
/// `first` to `last`, `first <= last`; or `possible-loss`, with no range:
/// events never admitted, of unknown count (O10, point 9).
pub static AUDIT_GAP: EventDef = EventDef {
    stream: Stream::Audit,
    id: 1,
    version: 1,
    name: "audit.gap",
    severity: Severity::Warning,
    audience: Audience::Audit,
    subsystem: Subsystem::Daemon,
    fields: &[
        field("first", FieldKind::Unsigned, DataClass::Public, true),
        field("last", FieldKind::Unsigned, DataClass::Public, true),
        choice("kind", GAP_KINDS),
    ],
    template: "audit events {first} to {last}: {kind}",
    meaning: "Audit events in this sequence range were lost, or may have been; with possible-loss and no range, events never admitted before a crash may have been lost, in unknown number.",
    remedy: "Treat the range as missing from the audit record, and look for the stalled or failed sink.",
    producers: Roles::DAEMON,
    condition: Some(Condition {
        selector: "kind",
        unset_with: UNSEQUENCED_GAP,
        fields: &["first", "last"],
        unset_template: "unsequenced audit events may be lost, count unknown: {kind}",
        set_by: Roles::DAEMON,
    }),
};

/// Every entry of the catalogue.
pub static ALL: &[&EventDef] = &[
    &EVENTS_LOST,
    &EVENTS_SUPPRESSED,
    &EVENTS_OVER_SIZE,
    &SERVER_UNREACHABLE,
    &SERVER_REACHABLE,
    &VOLUME_OFFLINE,
    &CONFIG_UNKNOWN_POLICY_DELIVERY,
    &AUDIT_GAP,
];
