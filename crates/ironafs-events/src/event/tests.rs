// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests for building events (`docs/specs/events.md` §5.5 and §7, point
//! 1).

use alloc::string::ToString;

use super::{Delivery, Dropped, Event, EventError, Unreachable};
use crate::catalogue::{self, AUDIT_ID_MIN, DIAGNOSTIC_ID_MAX, DataClass, Role};
use crate::field::{
    AuditActor, AuditEnvelope, AuditHost, AuditOutcome, AuditPrincipal, AuditPrincipalName,
    AuditSid, CorrelationId, Reference, ServerText, Value,
};

fn daemon_envelope(sequence: u64) -> AuditEnvelope {
    AuditEnvelope::daemon_only(
        CorrelationId::from_bytes([0x11; 16]),
        AuditHost::new("client1").unwrap(),
        AuditOutcome::Recorded,
        sequence,
    )
}

#[test]
fn builder_refuses_a_role_the_definition_does_not_list() {
    assert_eq!(
        Event::builder(&catalogue::VOLUME_OFFLINE, Role::Cli).err(),
        Some(EventError::RoleNotAllowed {
            event: "volume.offline",
            role: Role::Cli
        })
    );
    for role in [
        Role::Adapter,
        Role::SmbFrontEnd,
        Role::WindowsHelper,
        Role::Cli,
        Role::LoginService,
    ] {
        assert_eq!(
            Event::builder(&catalogue::AUDIT_GAP, role).err(),
            Some(EventError::RoleNotAllowed {
                event: "audit.gap",
                role
            })
        );
    }
}

#[test]
fn direct_audit_is_refused() {
    let builder = Event::builder(&catalogue::AUDIT_GAP, Role::Daemon).unwrap();
    assert_eq!(
        builder.direct().err(),
        Some(EventError::DirectAudit { event: "audit.gap" })
    );
}

#[test]
fn direct_diagnostic_is_marked() {
    let event = Event::builder(&catalogue::EVENTS_LOST, Role::Adapter)
        .unwrap()
        .direct()
        .unwrap()
        .with("reason", "queue full")
        .unwrap()
        .with("count", 1_u64)
        .unwrap()
        .build()
        .unwrap();
    assert!(event.is_direct());
}

#[test]
fn with_refuses_an_unknown_field() {
    let builder = Event::builder(&catalogue::EVENTS_LOST, Role::Daemon).unwrap();
    assert_eq!(
        builder.with("token", 1_u64).err(),
        Some(EventError::UnknownField {
            event: "events.lost"
        })
    );
}

#[test]
fn with_refuses_a_value_of_another_kind() {
    let builder = Event::builder(&catalogue::VOLUME_OFFLINE, Role::Daemon).unwrap();
    assert_eq!(
        builder.clone().with("message", "static text").err(),
        Some(EventError::KindMismatch {
            event: "volume.offline",
            field: "message"
        })
    );
    assert_eq!(
        builder.with("volume", ServerText::from_wire(b"7")).err(),
        Some(EventError::KindMismatch {
            event: "volume.offline",
            field: "volume"
        })
    );
}

#[test]
fn with_refuses_a_second_value() {
    let builder = Event::builder(&catalogue::EVENTS_LOST, Role::Daemon)
        .unwrap()
        .with("count", 1_u64)
        .unwrap();
    assert_eq!(
        builder.with("count", 2_u64).err(),
        Some(EventError::DuplicateField {
            event: "events.lost",
            field: "count"
        })
    );
}

#[test]
fn build_refuses_a_missing_required_field() {
    let builder = Event::builder(&catalogue::EVENTS_LOST, Role::Daemon)
        .unwrap()
        .with("count", 1_u64)
        .unwrap();
    assert_eq!(
        builder.build().err(),
        Some(EventError::MissingField {
            event: "events.lost",
            field: "reason"
        })
    );
}

#[test]
fn build_accepts_a_missing_optional_field() {
    let event = Event::builder(&catalogue::VOLUME_OFFLINE, Role::Daemon)
        .unwrap()
        .with("volume", 7_u32)
        .unwrap()
        .build()
        .unwrap();
    assert_eq!(event.value(0), Some(&Value::Unsigned(7)));
    assert_eq!(event.value(1), None);
}

#[test]
fn over_size_names_the_dropped_event() {
    let event = Event::over_size(
        Dropped::Diagnostic { id: 200 },
        Role::Daemon,
        Delivery::Ordinary,
    )
    .unwrap();
    assert_eq!(event.def().name, "events.over_size");
    assert_eq!(event.value(0), Some(&Value::Static("diagnostic")));
    assert_eq!(event.value(1), Some(&Value::Unsigned(200)));
    assert_eq!(event.value(2), None);
}

#[test]
fn over_size_names_an_audit_event_with_its_sequence() {
    let event = Event::over_size(
        Dropped::Audit {
            id: AUDIT_ID_MIN,
            sequence: 42,
        },
        Role::Daemon,
        Delivery::Ordinary,
    )
    .unwrap();
    assert_eq!(event.value(0), Some(&Value::Static("audit")));
    assert_eq!(
        event.value(1),
        Some(&Value::Unsigned(u64::from(AUDIT_ID_MIN)))
    );
    assert_eq!(event.value(2), Some(&Value::Unsigned(42)));
}

#[test]
fn over_size_of_an_audit_event_requires_its_sequence() {
    let result = Event::builder(&catalogue::EVENTS_OVER_SIZE, Role::Daemon)
        .unwrap()
        .with("stream", "audit")
        .unwrap()
        .with("event", AUDIT_ID_MIN)
        .unwrap()
        .build();
    assert_eq!(
        result.err(),
        Some(EventError::MissingField {
            event: "events.over_size",
            field: "sequence"
        })
    );
}

#[test]
fn over_size_refuses_event_id_outside_its_streams_range() {
    for dropped in [
        Dropped::Audit { id: 0, sequence: 1 },
        Dropped::Audit { id: 1, sequence: 1 },
        Dropped::Audit {
            id: DIAGNOSTIC_ID_MAX,
            sequence: 1,
        },
        Dropped::Diagnostic { id: 0 },
        Dropped::Diagnostic { id: AUDIT_ID_MIN },
        Dropped::Diagnostic { id: u16::MAX },
    ] {
        assert_eq!(
            Event::over_size(dropped, Role::Daemon, Delivery::Ordinary).err(),
            Some(EventError::ValueNotAllowed {
                event: "events.over_size",
                field: "event"
            }),
            "{dropped:?}"
        );
    }
    assert!(
        Event::over_size(
            Dropped::Audit {
                id: AUDIT_ID_MIN,
                sequence: 1
            },
            Role::Daemon,
            Delivery::Ordinary,
        )
        .is_ok()
    );
    assert!(
        Event::over_size(
            Dropped::Diagnostic {
                id: DIAGNOSTIC_ID_MAX
            },
            Role::Daemon,
            Delivery::Ordinary,
        )
        .is_ok()
    );
}

#[test]
fn over_size_of_a_diagnostic_event_refuses_a_sequence() {
    let result = Event::builder(&catalogue::EVENTS_OVER_SIZE, Role::Daemon)
        .unwrap()
        .with("stream", "diagnostic")
        .unwrap()
        .with("event", 1_u16)
        .unwrap()
        .with("sequence", 5_u64)
        .unwrap()
        .build();
    assert_eq!(
        result.err(),
        Some(EventError::FieldNotAllowed {
            event: "events.over_size",
            field: "sequence"
        })
    );
}

fn gap(first: Option<u64>, last: Option<u64>, kind: &'static str) -> Result<Event, EventError> {
    let mut builder = Event::builder(&catalogue::AUDIT_GAP, Role::Daemon)?
        .with_audit(daemon_envelope(99))?
        .with("kind", kind)?;
    if let Some(first) = first {
        builder = builder.with("first", first)?;
    }
    if let Some(last) = last {
        builder = builder.with("last", last)?;
    }
    builder.build()
}

#[test]
fn audit_event_requires_audit_envelope_and_diagnostic_refuses_it() {
    let missing = Event::builder(&catalogue::AUDIT_GAP, Role::Daemon)
        .unwrap()
        .with("kind", "possible-loss")
        .unwrap()
        .build();
    assert_eq!(
        missing.err(),
        Some(EventError::MissingAuditEnvelope { event: "audit.gap" })
    );

    let on_diag = Event::builder(&catalogue::EVENTS_LOST, Role::Daemon)
        .unwrap()
        .with_audit(daemon_envelope(1));
    assert_eq!(
        on_diag.err(),
        Some(EventError::AuditOnDiagnostic {
            event: "events.lost"
        })
    );

    let duplicate = Event::builder(&catalogue::AUDIT_GAP, Role::Daemon)
        .unwrap()
        .with_audit(daemon_envelope(1))
        .unwrap()
        .with_audit(daemon_envelope(2));
    assert_eq!(
        duplicate.err(),
        Some(EventError::DuplicateField {
            event: "audit.gap",
            field: "audit"
        })
    );
}

#[test]
fn audit_gap_requires_daemon_only_actor() {
    let host = AuditHost::new("client1").unwrap();
    let corr = CorrelationId::from_bytes([0x22; 16]);
    for envelope in [
        AuditEnvelope::new(
            corr,
            host.clone(),
            AuditActor::Uid(0),
            AuditPrincipal::Absent,
            AuditOutcome::Recorded,
            1,
        ),
        AuditEnvelope::new(
            corr,
            host.clone(),
            AuditActor::Uid(1000),
            AuditPrincipal::Absent,
            AuditOutcome::Recorded,
            1,
        ),
        AuditEnvelope::new(
            corr,
            host.clone(),
            AuditActor::Sid(AuditSid::new("S-1-5-21-1-2-3-1001").unwrap()),
            AuditPrincipal::Absent,
            AuditOutcome::Recorded,
            1,
        ),
        AuditEnvelope::new(
            corr,
            host.clone(),
            AuditActor::Daemon,
            AuditPrincipal::Named(AuditPrincipalName::new("alice@EXAMPLE.COM").unwrap()),
            AuditOutcome::Recorded,
            1,
        ),
        AuditEnvelope::new(
            corr,
            host,
            AuditActor::Daemon,
            AuditPrincipal::from_untrusted(b"alice bob"),
            AuditOutcome::Recorded,
            1,
        ),
    ] {
        let result = Event::builder(&catalogue::AUDIT_GAP, Role::Daemon)
            .unwrap()
            .with_audit(envelope)
            .unwrap()
            .with("kind", "possible-loss")
            .unwrap()
            .build();
        assert_eq!(
            result.err(),
            Some(EventError::DaemonActorRequired { event: "audit.gap" })
        );
    }
}

#[test]
fn audit_gap_sequence_is_distinct_from_lost_range() {
    let envelope = AuditEnvelope::daemon_only(
        CorrelationId::from_bytes([0xab; 16]),
        AuditHost::new("audit-host-9").unwrap(),
        AuditOutcome::Recorded,
        99,
    );
    let event = Event::builder(&catalogue::AUDIT_GAP, Role::Daemon)
        .unwrap()
        .with_audit(envelope)
        .unwrap()
        .with("first", 10_u64)
        .unwrap()
        .with("last", 12_u64)
        .unwrap()
        .with("kind", "known-loss")
        .unwrap()
        .build()
        .unwrap();
    assert_eq!(event.audit().unwrap().sequence(), 99);
    assert_eq!(event.value(0), Some(&Value::Unsigned(10)));
    assert_eq!(event.value(1), Some(&Value::Unsigned(12)));
    let shown = alloc::format!("{event:?}");
    assert!(!shown.contains("audit-host-9"), "{shown}");
    assert!(!shown.contains("abab"), "{shown}");
    assert!(!shown.contains("99"), "{shown}");
    assert!(shown.contains("audit.gap"), "{shown}");

    for kind in ["known-loss", "uncertain"] {
        for sequence in [10_u64, 11, 12] {
            let result = Event::builder(&catalogue::AUDIT_GAP, Role::Daemon)
                .unwrap()
                .with_audit(daemon_envelope(sequence))
                .unwrap()
                .with("first", 10_u64)
                .unwrap()
                .with("last", 12_u64)
                .unwrap()
                .with("kind", kind)
                .unwrap()
                .build();
            assert_eq!(
                result.err(),
                Some(EventError::SequenceInLostRange { event: "audit.gap" }),
                "{kind} {sequence}"
            );
        }
        for sequence in [9_u64, 13] {
            let result = Event::builder(&catalogue::AUDIT_GAP, Role::Daemon)
                .unwrap()
                .with_audit(daemon_envelope(sequence))
                .unwrap()
                .with("first", 10_u64)
                .unwrap()
                .with("last", 12_u64)
                .unwrap()
                .with("kind", kind)
                .unwrap()
                .build();
            assert!(result.is_ok(), "{kind} {sequence}");
        }
    }
}

#[test]
fn audit_gap_refuses_a_reversed_range() {
    for kind in ["known-loss", "uncertain"] {
        assert_eq!(
            gap(Some(9), Some(5), kind).err(),
            Some(EventError::ReversedRange { event: "audit.gap" }),
            "{kind}"
        );
    }
}

#[test]
fn audit_gap_accepts_a_range_of_one_and_of_many() {
    assert!(gap(Some(5), Some(5), "known-loss").is_ok());
    let many_before = Event::builder(&catalogue::AUDIT_GAP, Role::Daemon)
        .unwrap()
        .with_audit(daemon_envelope(4))
        .unwrap()
        .with("first", 5_u64)
        .unwrap()
        .with("last", u64::MAX)
        .unwrap()
        .with("kind", "uncertain")
        .unwrap()
        .build();
    assert!(many_before.is_ok());
    let many_after = Event::builder(&catalogue::AUDIT_GAP, Role::Daemon)
        .unwrap()
        .with_audit(daemon_envelope(u64::MAX))
        .unwrap()
        .with("first", 5_u64)
        .unwrap()
        .with("last", u64::MAX - 1)
        .unwrap()
        .with("kind", "uncertain")
        .unwrap()
        .build();
    assert!(many_after.is_ok());
}

#[test]
fn a_sequenced_gap_requires_both_ends() {
    assert_eq!(
        gap(Some(5), None, "known-loss").err(),
        Some(EventError::MissingField {
            event: "audit.gap",
            field: "last"
        })
    );
    assert_eq!(
        gap(None, Some(5), "uncertain").err(),
        Some(EventError::MissingField {
            event: "audit.gap",
            field: "first"
        })
    );
}

#[test]
fn a_possible_loss_gap_has_no_range() {
    let event = gap(None, None, "possible-loss").unwrap();
    assert_eq!(event.value(0), None);
    assert_eq!(event.value(1), None);
    assert_eq!(event.value(2), Some(&Value::Static("possible-loss")));
}

#[test]
fn a_possible_loss_gap_refuses_a_range() {
    assert_eq!(
        gap(Some(1), Some(2), "possible-loss").err(),
        Some(EventError::FieldNotAllowed {
            event: "audit.gap",
            field: "first"
        })
    );
    assert_eq!(
        gap(None, Some(2), "possible-loss").err(),
        Some(EventError::FieldNotAllowed {
            event: "audit.gap",
            field: "last"
        })
    );
}

#[test]
fn a_fallback_direct_write_may_leave_an_unreachable_field_unset() {
    for unreachable in [Unreachable::References, Unreachable::Both] {
        let event = Event::builder(&catalogue::SERVER_REACHABLE, Role::Daemon)
            .unwrap()
            .direct_fallback(unreachable)
            .unwrap()
            .build()
            .unwrap();
        assert!(event.is_direct());
        assert!(event.omits(DataClass::Reference));
    }
    let event = Event::builder(&catalogue::VOLUME_OFFLINE, Role::Daemon)
        .unwrap()
        .direct_fallback(Unreachable::Policy)
        .unwrap()
        .build()
        .unwrap();
    assert!(event.omits(DataClass::Identifier));
}

#[test]
fn a_fallback_still_requires_the_fields_it_can_reach() {
    let result = Event::builder(&catalogue::SERVER_REACHABLE, Role::Daemon)
        .unwrap()
        .direct_fallback(Unreachable::Policy)
        .unwrap()
        .build();
    assert_eq!(
        result.err(),
        Some(EventError::MissingField {
            event: "server.reachable",
            field: "server"
        })
    );
}

#[test]
fn ordinary_and_plain_direct_writes_still_require_every_required_field() {
    let ordinary = Event::builder(&catalogue::SERVER_REACHABLE, Role::Daemon).unwrap();
    let direct = ordinary.clone().direct().unwrap();
    for builder in [ordinary, direct] {
        assert_eq!(
            builder.build().err(),
            Some(EventError::MissingField {
                event: "server.reachable",
                field: "server"
            })
        );
    }
}

#[test]
fn a_fallback_omits_only_the_class_it_cannot_reach() {
    let event = |unreachable| {
        Event::builder(&catalogue::SERVER_REACHABLE, Role::Daemon)
            .unwrap()
            .direct_fallback(unreachable)
            .unwrap()
            .with("server", Reference::from_bytes([1; 32]))
            .unwrap()
            .build()
            .unwrap()
    };
    let policy = event(Unreachable::Policy);
    assert!(policy.omits(DataClass::Identifier));
    assert!(!policy.omits(DataClass::Reference));
    let references = event(Unreachable::References);
    assert!(!references.omits(DataClass::Identifier));
    assert!(references.omits(DataClass::Reference));
    for class in [DataClass::Public, DataClass::ServerText] {
        assert!(!event(Unreachable::Both).omits(class), "{class:?}");
    }
}

#[test]
fn direct_fallback_of_audit_is_refused() {
    let builder = Event::builder(&catalogue::AUDIT_GAP, Role::Daemon).unwrap();
    assert_eq!(
        builder.direct_fallback(Unreachable::Both).err(),
        Some(EventError::DirectAudit { event: "audit.gap" })
    );
}

#[test]
fn errors_display_in_lower_case_with_no_value() {
    let error = EventError::KindMismatch {
        event: "volume.offline",
        field: "volume",
    };
    assert_eq!(
        error.to_string(),
        "field volume of event volume.offline has another kind"
    );
}

#[test]
fn with_refuses_a_static_value_outside_the_fields_choices() {
    let builder = Event::builder(&catalogue::AUDIT_GAP, Role::Daemon).unwrap();
    assert_eq!(
        builder.with("kind", "anything at all").err(),
        Some(EventError::ValueNotAllowed {
            event: "audit.gap",
            field: "kind"
        })
    );
}

#[test]
fn debug_shows_no_field_value() {
    let event = Event::builder(&catalogue::VOLUME_OFFLINE, Role::Daemon)
        .unwrap()
        .with("volume", 123_456_u64)
        .unwrap()
        .with("message", ServerText::from_wire(b"sensitive"))
        .unwrap()
        .build()
        .unwrap();
    let shown = alloc::format!("{event:?}");
    assert!(!shown.contains("123456"), "{shown}");
    assert!(!shown.contains("sensitive"), "{shown}");
    assert!(shown.contains("volume.offline"), "{shown}");
}

#[test]
fn over_size_carries_the_delivery_of_the_refused_event() {
    for (delivery, direct) in [(Delivery::Ordinary, false), (Delivery::Direct, true)] {
        let event =
            Event::over_size(Dropped::Diagnostic { id: 100 }, Role::Adapter, delivery).unwrap();
        assert_eq!(event.is_direct(), direct, "{delivery:?}");
    }
}

#[test]
fn only_the_daemon_names_a_lost_audit_sequence() {
    let audit = Dropped::Audit {
        id: AUDIT_ID_MIN,
        sequence: 5,
    };
    for role in [
        Role::Adapter,
        Role::SmbFrontEnd,
        Role::WindowsHelper,
        Role::Cli,
        Role::LoginService,
    ] {
        assert_eq!(
            Event::over_size(audit, role, Delivery::Ordinary).err(),
            Some(EventError::RoleNotAllowed {
                event: "events.over_size",
                role
            })
        );
        let built = Event::builder(&catalogue::EVENTS_OVER_SIZE, role)
            .unwrap()
            .with("stream", "audit")
            .unwrap()
            .with("event", AUDIT_ID_MIN)
            .unwrap()
            .with("sequence", 5_u64)
            .unwrap()
            .build();
        assert_eq!(
            built.err(),
            Some(EventError::RoleNotAllowed {
                event: "events.over_size",
                role
            })
        );
        assert!(Event::over_size(Dropped::Diagnostic { id: 1 }, role, Delivery::Direct).is_ok());
    }
    assert!(Event::over_size(audit, Role::Daemon, Delivery::Direct).is_ok());
}

#[test]
fn with_refuses_an_event_id_above_16_bits() {
    let builder = Event::builder(&catalogue::EVENTS_OVER_SIZE, Role::Daemon).unwrap();
    assert_eq!(
        builder.clone().with("event", u64::from(u16::MAX) + 1).err(),
        Some(EventError::ValueNotAllowed {
            event: "events.over_size",
            field: "event"
        })
    );
    assert!(builder.with("event", u64::from(u16::MAX)).is_ok());
}

#[test]
fn a_second_fallback_declaration_adds_to_the_first() {
    for (first, second) in [
        (Unreachable::Policy, Unreachable::References),
        (Unreachable::References, Unreachable::Policy),
        (Unreachable::Both, Unreachable::Policy),
        (Unreachable::References, Unreachable::Both),
    ] {
        let event = Event::builder(&catalogue::VOLUME_OFFLINE, Role::Daemon)
            .unwrap()
            .direct_fallback(first)
            .unwrap()
            .direct_fallback(second)
            .unwrap()
            .build()
            .unwrap();
        assert!(event.omits(DataClass::Identifier), "{first:?} {second:?}");
        assert!(event.omits(DataClass::Reference), "{first:?} {second:?}");
    }
    let event = Event::builder(&catalogue::VOLUME_OFFLINE, Role::Daemon)
        .unwrap()
        .direct_fallback(Unreachable::Policy)
        .unwrap()
        .direct_fallback(Unreachable::Policy)
        .unwrap()
        .build()
        .unwrap();
    assert!(!event.omits(DataClass::Reference));
}

#[test]
fn the_message_template_follows_the_condition() {
    let unsequenced = gap(None, None, "possible-loss").unwrap();
    assert_eq!(
        unsequenced.template(),
        "unsequenced audit events may be lost, count unknown: {kind}"
    );
    let ranged = gap(Some(1), Some(2), "known-loss").unwrap();
    assert_eq!(ranged.template(), "audit events {first} to {last}: {kind}");
}
