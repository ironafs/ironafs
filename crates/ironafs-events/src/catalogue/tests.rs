// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests for the catalogue's own rules (`docs/specs/events.md` §5.1): every
//! entry is checked, so a new entry that breaks a rule fails here.

use alloc::vec::Vec;

use super::{ALL, Audience, FieldKind, MAX_FIELDS, Roles, Stream, Subsystem, find};
use crate::limit::Loss;

fn is_name(text: &str, max: usize, extra: &[u8]) -> bool {
    !text.is_empty()
        && text.len() <= max
        && text
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || extra.contains(&byte))
}

#[test]
fn every_field_has_an_allowed_class() {
    for def in ALL {
        for field in def.fields {
            assert!(
                field.kind.allows(field.class),
                "{}.{}: {:?} may not be {:?}",
                def.name,
                field.name,
                field.kind,
                field.class
            );
        }
    }
}

#[test]
fn ids_are_unique_per_stream() {
    let mut seen = Vec::new();
    for def in ALL {
        assert!(
            !seen.contains(&(def.stream, def.id)),
            "{} reuses its id",
            def.name
        );
        seen.push((def.stream, def.id));
    }
}

#[test]
fn names_are_unique_and_well_formed() {
    let mut seen = Vec::new();
    for def in ALL {
        assert!(
            is_name(def.name, 32, b"._"),
            "{} is not a well-formed name",
            def.name
        );
        assert!(!seen.contains(&def.name), "{} is used twice", def.name);
        seen.push(def.name);
    }
}

#[test]
fn field_names_are_well_formed_and_unique_within_their_event() {
    for def in ALL {
        assert!(
            def.fields.len() <= MAX_FIELDS,
            "{} has too many fields",
            def.name
        );
        for (index, field) in def.fields.iter().enumerate() {
            assert!(
                is_name(field.name, 24, b"_"),
                "{}.{} is not well formed",
                def.name,
                field.name
            );
            assert_eq!(
                def.field_index(field.name),
                Some(index),
                "{}.{} is used twice",
                def.name,
                field.name
            );
        }
    }
}

/// The field names a template's placeholders give, or the reason it is
/// malformed.
fn placeholders(template: &str) -> Result<Vec<&str>, &'static str> {
    let mut names = Vec::new();
    let mut rest = template;
    while let Some((before, after)) = rest.split_once('{') {
        if before.contains('}') {
            return Err("a stray closing brace");
        }
        let (name, tail) = after.split_once('}').ok_or("an unclosed brace")?;
        if name.contains('{') {
            return Err("a nested brace");
        }
        names.push(name);
        rest = tail;
    }
    if rest.contains('}') {
        return Err("a stray closing brace");
    }
    Ok(names)
}

#[test]
fn a_condition_template_names_only_fields_it_leaves_set() {
    for def in ALL {
        let Some(condition) = def.condition else {
            continue;
        };
        for name in placeholders(condition.unset_template).unwrap() {
            assert!(
                def.field_index(name).is_some(),
                "{}: no field {name}",
                def.name
            );
            assert!(
                !condition.fields.contains(&name),
                "{}: {name} is unset there",
                def.name
            );
        }
    }
}

#[test]
fn only_unsigned_fields_have_a_maximum() {
    for def in ALL {
        for field in def.fields {
            if field.kind != FieldKind::Unsigned {
                assert_eq!(field.max, u64::MAX, "{}.{}", def.name, field.name);
            }
        }
    }
    let over_size = &super::EVENTS_OVER_SIZE;
    let event = &over_size.fields[over_size.field_index("event").unwrap()];
    assert_eq!(event.max, u64::from(u16::MAX));
    let unknown_policy = &super::CONFIG_UNKNOWN_POLICY_DELIVERY;
    let max_of = |name| unknown_policy.fields[unknown_policy.field_index(name).unwrap()].max;
    assert_eq!(max_of("total"), 262_144);
    assert_eq!(max_of("named"), 64);
    assert_eq!(max_of("omitted"), 262_080);
}

#[test]
fn templates_name_only_their_fields() {
    for def in ALL {
        for name in placeholders(def.template).unwrap_or_else(|why| panic!("{}: {why}", def.name)) {
            assert!(
                def.field_index(name).is_some(),
                "{}: no field {name}",
                def.name
            );
        }
    }
}

#[test]
fn audit_events_come_only_from_the_daemon() {
    for def in ALL {
        assert_eq!(
            def.stream == Stream::Audit,
            def.audience == Audience::Audit,
            "{}",
            def.name
        );
        if def.stream == Stream::Audit {
            assert_eq!(
                def.producers,
                Roles::DAEMON,
                "{} has another producer",
                def.name
            );
        }
    }
}

#[test]
fn every_definition_is_complete() {
    for def in ALL {
        assert!(def.version >= 1, "{}", def.name);
        assert!(!def.producers.is_empty(), "{}", def.name);
        assert!(!def.template.is_empty(), "{}", def.name);
        assert!(!def.meaning.is_empty(), "{}", def.name);
        assert!(!def.remedy.is_empty(), "{}", def.name);
    }
}

#[test]
fn find_returns_the_definition_of_that_stream_and_id() {
    assert_eq!(
        find(Stream::Audit, 1).map(|def| def.name),
        Some("audit.gap")
    );
    assert_eq!(
        find(Stream::Diagnostic, 1).map(|def| def.name),
        Some("events.lost")
    );
    assert_eq!(
        find(Stream::Diagnostic, 300).map(|def| def.name),
        Some("config.unknown_policy_delivery")
    );
    assert_eq!(find(Stream::Diagnostic, 65_535), None);
}

#[test]
fn an_event_has_at_most_one_server_text_field() {
    for def in ALL {
        let count = def
            .fields
            .iter()
            .filter(|field| field.kind == FieldKind::ServerText)
            .count();
        assert!(count <= 1, "{} has {count} server text fields", def.name);
    }
}

#[test]
fn static_fields_and_only_they_have_well_formed_choices() {
    for def in ALL {
        for field in def.fields {
            assert_eq!(
                field.kind == FieldKind::Static,
                !field.choices.is_empty(),
                "{}.{}",
                def.name,
                field.name
            );
            for choice in field.choices {
                assert!(
                    !choice.is_empty()
                        && choice.len() <= 32
                        && choice.bytes().all(|byte| (0x20..=0x7e).contains(&byte)),
                    "{}.{}: {choice:?}",
                    def.name,
                    field.name
                );
            }
        }
    }
}

/// Asserts `choices` and `written` are the same set: the same length, and
/// each in the other.
fn assert_same_set(what: &str, choices: &[&str], written: &[&str]) {
    assert_eq!(choices.len(), written.len(), "{what}: {choices:?}");
    for name in written {
        assert!(choices.contains(name), "{what}: {name} is not a choice");
    }
    for choice in choices {
        assert!(
            written.contains(choice),
            "{what}: {choice} is never written"
        );
    }
}

#[test]
fn the_summary_events_choices_are_the_names_the_code_writes() {
    let choices =
        |def: &super::EventDef, name: &str| def.fields[def.field_index(name).unwrap()].choices;
    let reasons: Vec<&str> = Loss::ALL.iter().map(|loss| loss.reason()).collect();
    assert_same_set(
        "loss reasons",
        choices(&super::EVENTS_LOST, "reason"),
        &reasons,
    );
    let names: Vec<&str> = Subsystem::ALL
        .iter()
        .map(|subsystem| subsystem.name())
        .collect();
    assert_same_set(
        "subsystems",
        choices(&super::EVENTS_SUPPRESSED, "subsystem"),
        &names,
    );
    let streams = [Stream::Diagnostic.name(), Stream::Audit.name()];
    assert_same_set(
        "streams",
        choices(&super::EVENTS_OVER_SIZE, "stream"),
        &streams,
    );
    // `docs/specs/events.md` §5.1, point 8.
    assert_same_set(
        "gap kinds",
        choices(&super::AUDIT_GAP, "kind"),
        &["known-loss", "uncertain", "possible-loss"],
    );
    assert_same_set(
        "policy delivery results",
        choices(&super::CONFIG_UNKNOWN_POLICY_DELIVERY, "result"),
        &[
            "unmanaged-absent",
            "unmanaged-directive",
            "valid",
            "unreadable-degraded",
            "unreadable-failed",
            "incompatible",
        ],
    );
}

#[test]
fn every_condition_names_a_choice_and_required_unsigned_fields() {
    for def in ALL {
        let Some(condition) = def.condition else {
            continue;
        };
        let selector = &def.fields[def.field_index(condition.selector).unwrap()];
        assert_eq!(selector.kind, FieldKind::Static, "{}", def.name);
        assert!(
            selector.choices.contains(&condition.unset_with),
            "{}: {} is not a choice",
            def.name,
            condition.unset_with
        );
        assert!(!condition.fields.is_empty(), "{}", def.name);
        for name in condition.fields {
            let index = def
                .field_index(name)
                .unwrap_or_else(|| panic!("{}: no field {name}", def.name));
            let field = &def.fields[index];
            assert_eq!(field.kind, FieldKind::Unsigned, "{}.{name}", def.name);
            assert!(field.required, "{}.{name} is optional", def.name);
            assert_ne!(*name, condition.selector, "{}", def.name);
        }
    }
}
