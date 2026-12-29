// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Whole-policy outcomes through the public API.

use std::fmt::Write;

use ironafs_config::{
    CellName, DirectoryFailure, History, HistoryAction, IgnoredKind, KnownValue, LocalOutcomes,
    PolicyDecision, PolicyDelivery, PolicyFile, PolicyInput, PolicyLayer, PolicyState, Position,
    ReadFailure, ReleaseVersion, SchemaError, SchemaErrorKind as Kind, SecurityKey, SourceName,
    SyntaxReason, Unmanaged, render_path, validate_local, validate_policy, validate_policy_source,
};

use super::schema_invariants::read;

const MANAGED: History = History::Managed {
    has_eligible_last_good: true,
};
const WITHOUT_COPY: History = History::Managed {
    has_eligible_last_good: false,
};

fn name(label: &str) -> SourceName {
    SourceName::new(label.as_bytes().into())
}

fn checked(label: &str, text: &str) -> PolicyFile {
    PolicyFile::Checked(validate_policy_source(read(label.as_bytes(), text.as_bytes())).into())
}

fn decide(
    files: Vec<PolicyFile>,
    failure: Option<DirectoryFailure>,
    client: &str,
    history: History,
) -> PolicyDecision {
    validate_policy(
        PolicyDelivery {
            directory: name("policy.d"),
            failure,
            files,
        },
        client,
        history,
    )
}

fn policy(text: &str) -> PolicyDecision {
    decide(vec![checked("a", text)], None, "2.10.0", MANAGED)
}

#[expect(
    clippy::unnecessary_wraps,
    reason = "rule 15: expected positions use the same optional shape as diagnostics"
)]
fn at(line: usize, column: usize) -> Option<Position> {
    Some(Position { line, column })
}

#[track_caller]
fn valid(decision: &PolicyDecision) -> &PolicyLayer {
    assert_eq!(decision.state.history_action(), HistoryAction::Remember);
    let Some(PolicyInput::Policy(layer)) = decision.state.merge_input() else {
        panic!("expected whole validated policy, got {:?}", decision.state);
    };
    layer
}

#[track_caller]
fn incompatible(decision: &PolicyDecision, kind: Kind) -> &SchemaError {
    let PolicyState::Incompatible(reason) = &decision.state else {
        panic!("expected incompatible, got {:?}", decision.state);
    };
    assert_eq!(reason.kind(), &kind);
    assert_eq!(decision.state.history_action(), HistoryAction::Keep);
    assert_eq!(decision.state.merge_input(), None);
    reason
}

#[track_caller]
fn unreadable(decision: &PolicyDecision, outcome: ReadFailure) -> &SchemaError {
    let PolicyState::Unreadable(reason, got) = &decision.state else {
        panic!("expected unreadable, got {:?}", decision.state);
    };
    assert_eq!(*got, outcome);
    assert_eq!(decision.state.history_action(), HistoryAction::Keep);
    assert_eq!(
        decision.state.merge_input(),
        (outcome == ReadFailure::Degraded).then_some(PolicyInput::LastGood)
    );
    reason
}

#[test]
fn policy_composes_split_envelope_and_witnesses_in_either_order() {
    for reverse in [false, true] {
        let mut files = vec![
            checked(
                "a",
                "[policy]\nrequired = [\"cells.*.dns_interface\", \"discovery.enabled\"]\n[cells.\"x\"]\nprotocol = \"afs3\"\n",
            ),
            checked(
                "b",
                "[policy]\nmin_client_version = \"2.9.4294967295\"\n[cells.x]\ndns_interface = \"eth0\"\n[discovery]\nenabled = false\n",
            ),
        ];
        if reverse {
            files.reverse();
        }
        let decision = decide(files, None, "2.10.0", History::Unmanaged);
        let layer = valid(&decision);
        assert_eq!(layer.settings().len(), 3);
        assert_eq!(layer.cells().len(), 1);
        let cell = &layer.cells()[0];
        assert_eq!(cell.first.source, name(if reverse { "b" } else { "a" }));
        assert_eq!(
            cell.additional[0].1.source,
            name(if reverse { "a" } else { "b" })
        );
        let debug = format!("{:?}", layer.envelope());
        assert!(!debug.contains("4294967295"), "{debug}");
        assert!(!debug.contains("cells.*.dns_interface"), "{debug}");
        let (minimum, origin) = layer.envelope().minimum.as_ref().unwrap();
        assert_eq!(*minimum, ReleaseVersion([2, 9, u32::MAX]));
        let debug = format!("{minimum:?}");
        assert!(!debug.contains("4294967295"), "{debug}");
        assert_eq!(origin.key.source, name("b"));
        assert_eq!(
            layer
                .envelope()
                .required_origin
                .as_ref()
                .unwrap()
                .key
                .source,
            name("a")
        );
        assert_eq!(layer.envelope().required[0].path, "cells.*.dns_interface");
        assert_eq!(
            layer.envelope().required[0].at.position,
            Position {
                line: 2,
                column: 13
            }
        );
        let switch = layer
            .settings()
            .iter()
            .find(|setting| setting.path() == "discovery.enabled")
            .unwrap();
        assert_eq!(switch.origin.key.source, name("b"));
        assert_eq!(switch.value, KnownValue::DiscoveryEnabled(false));
    }
}

#[test]
fn policy_reserved_value_refuses_only_its_cell_and_witnesses_requirement() {
    let decision = policy(
        "[policy]\nrequired = [\"cells.*.min_class\"]\n[cells.\"A.example\"]\nmin_class = \"rxgk\"\n[cells.\"b.example\"]\nprotocol = \"afs3\"\n",
    );
    let layer = valid(&decision);
    let refused = CellName::new(b"a.example").unwrap();
    let serving = CellName::new(b"B.example.").unwrap();
    let rule = layer.is_refused(&refused).unwrap();
    assert_eq!(rule.key, SecurityKey::MinClass);
    assert_eq!(
        rule.value.position,
        Position {
            line: 4,
            column: 13
        }
    );
    assert_eq!(layer.is_refused(&serving), None);
    assert_eq!(layer.rules().iter().count(), 1);
}

#[test]
fn policy_retains_security_rules_from_each_file() {
    let decision = decide(
        vec![
            checked("a", "[cells.x]\nmin_class = \"rxgk\"\n"),
            checked("b", "[cells.y]\nmin_class = \"rxgk\"\n"),
        ],
        None,
        "2.10.0",
        MANAGED,
    );
    let layer = valid(&decision);
    for (cell, source) in [(b"x", "a"), (b"y", "b")] {
        let rule = layer.is_refused(&CellName::new(cell).unwrap()).unwrap();
        assert_eq!(rule.key, SecurityKey::MinClass);
        assert_eq!(rule.value.source, name(source));
    }
    assert_eq!(layer.is_refused(&CellName::new(b"z").unwrap()), None);
}

#[test]
fn policy_cell_override_supplies_the_reason_for_its_security_key() {
    let decision = policy("[security]\nmin_class = \"global\"\n[cells.x]\nmin_class = \"cell\"\n");
    let layer = valid(&decision);
    for (cell, line) in [(b"x".as_slice(), 4), (b"discovered", 2)] {
        let rule = layer.is_refused(&CellName::new(cell).unwrap()).unwrap();
        assert_eq!(rule.value.position.line, line);
    }
}

#[test]
fn policy_refuses_duplicate_assignments_of_every_kind() {
    for (table, key, first, other) in [
        ("discovery", "enabled", "true", "false"),
        ("cells.x", "servers", "[]", "[\"192.0.2.1\"]"),
        ("cells.x", "min_class", "\"first-value\"", "\"next-value\""),
        ("policy", "required", "[]", "[\"home_cell\"]"),
        ("policy", "min_client_version", "\"1.0.0\"", "\"2.0.0\""),
        ("policy", "mode", "\"unmanaged\"", "\"future-mode\""),
    ] {
        for second in [first, other] {
            let decision = decide(
                vec![
                    checked("a", &format!("[{table}]\n{key} = {first}\n")),
                    checked("b", &format!("[{table}]\n\n{key} = {second}\n")),
                ],
                None,
                "2.10.0",
                MANAGED,
            );
            let reason = incompatible(&decision, Kind::DuplicateKey);
            assert_eq!(reason.source_name(), &name("b"));
            assert_eq!(reason.position(), at(3, 1));
            assert_eq!(reason.related().unwrap().source, name("a"));
            assert_eq!(Some(reason.related().unwrap().position), at(2, 1));
            assert!(!format!("{reason:?} {reason}").contains("first-value"));
        }
    }
}

#[test]
fn policy_accepts_the_same_key_for_different_cells() {
    let decision = decide(
        vec![
            checked("a", "[cells.x]\nprotocol = \"afs3\"\n"),
            checked("b", "[cells.y]\nprotocol = \"afs3\"\n"),
        ],
        None,
        "2.10.0",
        MANAGED,
    );
    let settings = valid(&decision).settings();
    assert_eq!(settings.len(), 2);
    for (setting, cell) in settings.iter().zip(["x", "y"]) {
        assert_eq!(setting.path(), "cells.*.protocol");
        assert_eq!(setting.cell.as_ref().map(CellName::as_str), Some(cell));
    }
}

#[test]
fn policy_refuses_distinct_cell_spellings_even_for_empty_headers() {
    for (first, second) in [
        (
            "[cells.X]\nprotocol = \"afs3\"\n",
            "[cells.x]\ndiscovery = false\n",
        ),
        ("[cells.x]\n", "[cells.\"x.\"]\n"),
    ] {
        let decision = decide(
            vec![checked("a", first), checked("b", second)],
            None,
            "2.10.0",
            MANAGED,
        );
        let reason = incompatible(&decision, Kind::CellAlias);
        assert_eq!(reason.source_name(), &name("b"));
        assert_eq!(reason.position(), at(1, 1));
        assert_eq!(reason.related().unwrap().source, name("a"));
        assert_eq!(Some(reason.related().unwrap().position), at(1, 1));
    }
}

#[test]
fn policy_ignored_implicit_cells_do_not_claim_a_spelling() {
    let decision = decide(
        vec![
            checked("a", "[cells.\"X.\".future]\nanything = \"ignored-value\"\n"),
            checked("b", "[cells.x]\n"),
        ],
        None,
        "2.10.0",
        MANAGED,
    );
    let layer = valid(&decision);
    assert_eq!(layer.cells().len(), 1);
    assert_eq!(layer.cells()[0].first.source, name("b"));
    assert_eq!(decision.report.named().len(), 1);
    assert_eq!(decision.report.named()[0].kind, IgnoredKind::UnknownTable);
}

#[test]
fn policy_unknown_requirements_precede_missing_witnesses_and_withdrawal() {
    let decision = policy(
        "[policy]\nrequired = [\"home_cell\", \"future.secret-path\"]\nmode = \"unmanaged\"\n",
    );
    let reason = incompatible(&decision, Kind::UnknownRequirement);
    assert_eq!(reason.position(), at(2, 26));
    let future = policy("[policy]\nrequired = [\"future.*.key\"]\n");
    assert_eq!(
        incompatible(&future, Kind::UnknownRequirement).position(),
        at(2, 13)
    );
    for path in reason.path().unwrap() {
        assert!(!path.contains("secret-path"));
    }
    assert!(!format!("{reason:?} {reason}").contains("secret-path"));
    assert_eq!(
        incompatible(
            &policy("[policy]\nrequired = [\"policy.mode\"]\n"),
            Kind::UnknownRequirement
        )
        .position(),
        at(2, 13)
    );
}

#[test]
fn policy_presence_has_no_default_local_or_last_good_witness() {
    for path in [
        "discovery.enabled",
        "home_cell",
        "namespace.sysname",
        "cells.*.dns_interface",
    ] {
        let decision = policy(&format!("[policy]\nrequired = [\"{path}\"]\n"));
        assert_eq!(
            incompatible(&decision, Kind::MissingRequirement).position(),
            at(2, 13)
        );
    }
}

#[test]
fn policy_reports_the_first_missing_requirement_in_list_order() {
    for (settings, column) in [("home_cell = \"x\"\n", 26), ("", 13)] {
        let decision = decide(
            vec![
                checked(
                    "a",
                    "[policy]\nrequired = [\"home_cell\", \"discovery.enabled\"]\n",
                ),
                checked("b", settings),
            ],
            None,
            "2.10.0",
            MANAGED,
        );
        let reason = incompatible(&decision, Kind::MissingRequirement);
        assert_eq!(reason.source_name(), &name("a"));
        assert_eq!(reason.position(), at(2, column));
    }
}

#[test]
fn policy_envelope_rejects_bad_shapes_in_check_order() {
    for (fields, kind, position) in [
        (
            "mode = false\nrequired = true\nmin_client_version = 7",
            Kind::WrongType,
            at(4, 22),
        ),
        (
            "mode = false\nrequired = true\nmin_client_version = \"99.0.0\"",
            Kind::WrongType,
            at(3, 12),
        ),
        (
            "mode = 1\nmin_client_version = \"99.0.0\"",
            Kind::WrongType,
            at(2, 8),
        ),
        (
            "mode = \"Unmanaged\"\nmin_client_version = \"99.0.0\"",
            Kind::UnsupportedEnum,
            at(2, 8),
        ),
        ("required = [true]", Kind::WrongType, at(2, 12)),
        (
            "required = [\"good\", \"bad..name\"]",
            Kind::InvalidRequirementPath,
            at(2, 21),
        ),
        (
            "required = [\"cells.example\"]",
            Kind::InvalidRequirementPath,
            at(2, 13),
        ),
        (
            "required = [\"cells.example\"]\nmode = 1\nmin_client_version = \"99.0.0\"",
            Kind::InvalidRequirementPath,
            at(2, 13),
        ),
        (
            "required = [\"cells.example.protocol\"]",
            Kind::InvalidRequirementPath,
            at(2, 13),
        ),
        (
            "required = [\"cells.*bad.protocol\"]",
            Kind::InvalidRequirementPath,
            at(2, 13),
        ),
        (
            "required = [\"home_cell\", \"home_cell\"]",
            Kind::DuplicateElement,
            at(2, 26),
        ),
        (
            "min_client_version = \"99.0.0\"\nrequired = [\"future\"]",
            Kind::NewerMinimum,
            at(2, 22),
        ),
    ] {
        let decision = policy(&format!("[policy]\n{fields}\n"));
        assert_eq!(
            incompatible(&decision, kind).position(),
            position,
            "{fields}"
        );
    }
}

#[test]
fn policy_versions_are_plain_unsigned_decimal_triples() {
    for value in [
        "1.2",
        "1.2.3.4",
        "01.2.3",
        "1.02.3",
        "1.2.03",
        "1.2.+3",
        "1.2.-3",
        "1.2.3-dev",
        "1.2.3+build",
        "1.2.4294967296",
        "1.2.３",
        "1.2.",
    ] {
        let decision = policy(&format!("[policy]\nmin_client_version = \"{value}\"\n"));
        assert_eq!(
            incompatible(&decision, Kind::InvalidVersion).position(),
            at(2, 22),
            "{value}"
        );
    }
    for client in ["2.10.0-dev", "2.10.0+build", "02.10.0"] {
        let decision = decide(
            vec![checked("a", "[policy]\nmin_client_version = \"0.0.0\"\n")],
            None,
            client,
            MANAGED,
        );
        incompatible(&decision, Kind::NewerMinimum);
        valid(&decide(vec![checked("a", "")], None, client, MANAGED));
    }
    let decision = policy("[policy]\nmin_client_version = \"2.10.0\"\n");
    valid(&decision);
}

#[test]
fn policy_required_list_respects_the_syntax_cap() {
    let paths = (0..256)
        .map(|n| format!("\"future{n}\""))
        .collect::<Vec<_>>()
        .join(",");
    incompatible(
        &policy(&format!("[policy]\nrequired = [{paths}]\n")),
        Kind::UnknownRequirement,
    );
    incompatible(
        &policy(&format!("[policy]\nrequired = [{paths},\"extra\"]\n")),
        Kind::Syntax(SyntaxReason::TooManyElements),
    );
}

#[test]
fn policy_source_errors_outrank_composition_and_envelope() {
    for reverse in [false, true] {
        let mut files = vec![
            checked("a", "[policy]\nmin_client_version = \"99.0.0\"\n"),
            checked("b", "[cells.x]\nprotocol = \"unknown\"\n"),
            checked("c", "[policy]\nmin_client_version = false\n"),
        ];
        if reverse {
            files.reverse();
        }
        let decision = decide(files, None, "2.10.0", MANAGED);
        let reason = incompatible(&decision, Kind::UnsupportedEnum);
        assert_eq!(reason.source_name(), &name("b"));
        assert_eq!(reason.position(), at(2, 12));
    }
    let decision = decide(
        vec![checked("a", "bad"), PolicyFile::Untrusted(name("b"))],
        None,
        "2.10.0",
        MANAGED,
    );
    let PolicyState::Incompatible(reason) = &decision.state else {
        panic!("{decision:?}")
    };
    assert!(matches!(reason.kind(), Kind::Syntax(_)));
    assert_eq!(reason.source_name(), &name("a"));
    let decision = decide(
        vec![PolicyFile::Untrusted(name("a")), checked("b", "bad")],
        None,
        "2.10.0",
        MANAGED,
    );
    let reason = incompatible(&decision, Kind::Untrusted);
    assert_eq!(reason.position(), None);
    let display = reason.to_string();
    assert!(display.contains("untrusted policy source"), "{display}");
}

#[test]
fn policy_source_error_precedes_a_cross_file_duplicate() {
    let decision = decide(
        vec![
            checked("a", "home_cell = \"x\"\n"),
            checked("b", "home_cell = \"y\"\n"),
            checked("c", "[discovery]\nenabled = 1\n"),
        ],
        None,
        "2.10.0",
        MANAGED,
    );
    let reason = incompatible(&decision, Kind::WrongType);
    assert_eq!(reason.source_name(), &name("c"));
    assert_eq!(reason.position(), at(2, 11));
}

#[test]
fn policy_empty_cell_header_merges_with_same_spelling_setting() {
    let decision = decide(
        vec![
            checked("a", "[cells.x]\n"),
            checked("b", "[cells.x]\nprotocol = \"afs3\"\n"),
        ],
        None,
        "2.10.0",
        MANAGED,
    );
    let layer = valid(&decision);
    let [cell] = layer.cells() else {
        panic!("expected one cell, got {:?}", layer.cells());
    };
    assert_eq!(cell.spelling, "x");
    assert_eq!(cell.first.source, name("a"));
    let [(spelling, site)] = cell.additional.as_slice() else {
        panic!(
            "expected one additional cell site, got {:?}",
            cell.additional
        );
    };
    assert_eq!(spelling, "x");
    assert_eq!(site.source, name("b"));
    assert_eq!(layer.settings()[0].origin.key.source, name("b"));
}

#[test]
fn policy_envelope_refusal_runs_shared_diagnostic_checks() {
    let keys = super::schema_invariants::check_policy(b"[policy]\nmode = true\n");
    assert_eq!(keys.values().unwrap().envelope().len(), 1);
}

#[test]
fn policy_composition_selects_first_later_definition() {
    for (b, first_kind, position) in [
        (
            "[policy]\nrequired = []\n[cells.x]\n",
            Kind::DuplicateKey,
            at(2, 1),
        ),
        (
            "[cells.x]\n[policy]\nrequired = []\n",
            Kind::CellAlias,
            at(1, 1),
        ),
    ] {
        let decision = decide(
            vec![
                checked("a", "[policy]\nrequired = true\n[cells.X]\n"),
                checked("b", b),
                PolicyFile::Unreadable(name("c")),
            ],
            None,
            "2.10.0",
            MANAGED,
        );
        let reason = incompatible(&decision, first_kind);
        assert_eq!(reason.position(), position);
        assert_eq!(reason.source_name(), &name("b"));
    }
}

#[test]
fn policy_incomplete_delivery_checks_incompatibility_but_defers_presence() {
    for failure in [None, Some(DirectoryFailure::Unreadable(name("ancestor")))] {
        for (fields, kind) in [
            ("required = [\"future\"]", Kind::UnknownRequirement),
            ("min_client_version = \"3.0.0\"", Kind::NewerMinimum),
            ("required = false", Kind::WrongType),
            (
                "mode = \"unmanaged\"\nrequired = [\"discovery.enabled\"]",
                Kind::MixedDirective,
            ),
            (
                "mode = \"unmanaged\"\nrequired = [\"cells.*.min_class\"]",
                Kind::MixedDirective,
            ),
        ] {
            let decision = decide(
                vec![
                    checked("a", &format!("[policy]\n{fields}\n")),
                    PolicyFile::Unreadable(name("b")),
                ],
                failure.clone(),
                "2.10.0",
                MANAGED,
            );
            incompatible(&decision, kind);
        }
        for body in [
            "[policy]\nrequired = [\"home_cell\"]\n",
            "[policy]\nrequired = [\"home_cell\"]\n[discovery]\nenabled = false\n",
            "home_cell = \"x\"\n[policy]\nrequired = [\"home_cell\"]\n",
            "[policy]\nmode = \"unmanaged\"\nrequired = []\n",
        ] {
            let decision = decide(
                vec![
                    checked("a", body),
                    PolicyFile::Unreadable(name("b")),
                    PolicyFile::Unreadable(name("c")),
                ],
                failure.clone(),
                "2.10.0",
                MANAGED,
            );
            let reason = unreadable(&decision, ReadFailure::Degraded);
            assert_eq!(
                reason.source_name(),
                &name(if failure.is_some() { "ancestor" } else { "b" })
            );
            assert_eq!(reason.kind(), &Kind::Unreadable);
            assert_eq!(reason.position(), None);
        }
    }
}

#[test]
fn policy_mixed_withdrawal_outranks_an_unreadable_sibling() {
    for (other, position) in [("home_cell = \"x\"\n", at(1, 1)), ("[cells.x]\n", at(1, 1))] {
        let decision = decide(
            vec![
                checked("a", "[policy]\nmode = \"unmanaged\"\n"),
                checked("b", other),
                PolicyFile::Unreadable(name("c")),
            ],
            None,
            "2.10.0",
            MANAGED,
        );
        let reason = incompatible(&decision, Kind::MixedDirective);
        assert_eq!(reason.source_name(), &name("b"));
        assert_eq!(reason.position(), position);
        let related = reason.related().unwrap();
        assert_eq!(related.source, name("a"));
        assert_eq!(Some(related.position), at(2, 8));
    }
}

#[test]
fn policy_withdrawal_reports_required_before_an_earlier_setting() {
    let decision = decide(
        vec![
            checked("a", "home_cell = \"x\"\n"),
            checked("b", "[policy]\nmode = \"unmanaged\"\n"),
            checked("c", "[policy]\nrequired = [\"home_cell\"]\n"),
        ],
        None,
        "2.10.0",
        MANAGED,
    );
    let reason = incompatible(&decision, Kind::MixedDirective);
    assert_eq!(reason.source_name(), &name("c"));
    assert_eq!(reason.position(), at(2, 13));
    let related = reason.related().unwrap();
    assert_eq!(related.source, name("b"));
    assert_eq!(Some(related.position), at(2, 8));
}

#[test]
fn policy_withdrawal_reports_both_sites_in_either_source_order() {
    for (other, position) in [
        ("[policy]\nrequired = [\"home_cell\"]\n", at(2, 13)),
        ("[discovery]\nenabled = false\n", at(2, 1)),
        ("[cells.x]\n", at(1, 1)),
    ] {
        for reverse in [false, true] {
            let mut files = vec![
                checked("a", "[policy]\nmode = \"unmanaged\"\n"),
                checked("b", other),
            ];
            if reverse {
                files.reverse();
            }
            let decision = decide(files, None, "2.10.0", MANAGED);
            let reason = incompatible(&decision, Kind::MixedDirective);
            let directive = at(2, 8);
            assert_eq!(reason.source_name(), &name(if reverse { "a" } else { "b" }));
            assert_eq!(
                reason.position(),
                if reverse { directive } else { position }
            );
            let display = reason.to_string();
            assert_eq!(
                display.contains(": policy.mode: expected "),
                reverse,
                "{display}"
            );
            let earlier = reason.related().unwrap();
            assert_eq!(earlier.source, name(if reverse { "b" } else { "a" }));
            assert_eq!(
                Some(earlier.position),
                if reverse { position } else { directive }
            );
        }
    }
}

#[test]
fn policy_absence_and_unreadability_respect_history() {
    let absent = decide(vec![], None, "2.10.0", History::Unmanaged);
    assert_eq!(absent.state, PolicyState::Unmanaged(Unmanaged::Absent));
    assert_eq!(absent.state.history_action(), HistoryAction::Keep);
    assert_eq!(absent.state.merge_input(), Some(PolicyInput::Unmanaged));
    assert_eq!(absent.report.named(), []);
    assert_eq!(absent.report.omitted(), 0);
    for (history, outcome) in [
        (MANAGED, ReadFailure::Degraded),
        (WITHOUT_COPY, ReadFailure::Failed),
    ] {
        let gone = decide(vec![], None, "2.10.0", history);
        let reason = unreadable(&gone, outcome);
        assert_eq!(reason.kind(), &Kind::PolicyAbsent);
        assert_eq!(reason.source_name(), &name("policy.d"));
        assert_eq!(reason.position(), None);
    }
    for (history, outcome) in [
        (History::Unmanaged, ReadFailure::Failed),
        (WITHOUT_COPY, ReadFailure::Failed),
        (MANAGED, ReadFailure::Degraded),
    ] {
        let decision = decide(
            vec![],
            Some(DirectoryFailure::Unreadable(name("ancestor"))),
            "2.10.0",
            history,
        );
        let reason = unreadable(&decision, outcome);
        assert_eq!(reason.source_name(), &name("ancestor"));
        assert_eq!(reason.position(), None);
        assert_eq!(decision.report.named(), []);
        assert_eq!(decision.report.omitted(), 0);
    }
}

#[test]
fn policy_empty_file_replaces_managed_policy_and_local_failure_is_independent() {
    let previous = policy("home_cell = \"x\"\n");
    assert_eq!(valid(&previous).settings().len(), 1);
    let empty = policy("");
    assert_eq!(valid(&empty).settings(), []);
    assert_eq!(empty.report.named(), []);
    assert_eq!(empty.report.omitted(), 0);
    let local = validate_local(LocalOutcomes {
        main: Some(ironafs_config::FileOutcome::Read(read(
            b"local",
            b"typo = true\n",
        ))),
        directory: None,
        failure: None,
        drop_ins: &[],
    });
    assert_eq!(local.unwrap_err().first().kind(), &Kind::UnknownKey);
    assert_eq!(empty.state.history_action(), HistoryAction::Remember);
}

#[test]
fn policy_directive_alone_clears_and_retires_even_when_already_unmanaged() {
    for history in [MANAGED, WITHOUT_COPY, History::Unmanaged] {
        let decision = decide(
            vec![
                checked(
                    "a",
                    "[policy]\nmode = \"unmanaged\"\nrequired = []\nmin_client_version = \"2.0.0\"\n",
                ),
                checked("b", "[discovery]\nfuture = \"ignored-value\"\n[network]\n"),
            ],
            None,
            "2.10.0",
            history,
        );
        let PolicyState::Unmanaged(Unmanaged::Directive(origin)) = &decision.state else {
            panic!("{decision:?}")
        };
        assert_eq!(origin.key.source, name("a"));
        assert_eq!(Some(origin.key.position), at(2, 1));
        assert_eq!(Some(origin.value), at(2, 8));
        assert_eq!(
            decision.state.history_action(),
            HistoryAction::ClearAndRetire
        );
        assert_eq!(decision.state.merge_input(), Some(PolicyInput::Unmanaged));
        assert_eq!(decision.report.named().len(), 1);
        assert_eq!(decision.report.omitted(), 0);
    }
}

fn ignored_assignments(count: usize, literal: &str) -> String {
    let mut assignments = String::new();
    for n in 0..count {
        writeln!(assignments, "future{n} = {literal}").unwrap();
    }
    assignments
}

#[test]
fn policy_unknown_report_is_global_ordered_and_value_free_on_failure() {
    let a = ignored_assignments(63, "\"report-value\"");
    let b = "\"odd.é\" = \"report-value\"\n[discovery]\nenabled = 1\nfuture = false\n[cells.x.future]\nfield = 1\n[cells.x.future.sub]\n";
    let decision = decide(
        vec![
            checked("a", &a),
            checked("b", b),
            checked("c", "future0 = 1\n"),
            checked("d", "future1 = 2\n?"),
        ],
        None,
        "2.10.0",
        MANAGED,
    );
    incompatible(&decision, Kind::WrongType);
    let records = decision.report.named();
    assert_eq!(records.len(), 64);
    assert_eq!(decision.report.omitted(), 3);
    for (n, record) in records[..63].iter().enumerate() {
        assert_eq!(record.path, [format!("future{n}")]);
        assert_eq!(record.at.source, name("a"));
    }
    let last = records.last().unwrap();
    assert_eq!(last.at.source, name("b"));
    assert_eq!(Some(last.at.position), at(1, 1));
    let mut escaped = String::new();
    render_path(&last.path, &mut escaped).unwrap();
    assert_eq!(escaped, r#""odd.\xc3\xa9""#);
    assert!(!format!("{decision:?}").contains("report-value"));
}

#[test]
fn policy_report_counts_repeated_paths_and_per_file_omissions_once() {
    let a = ignored_assignments(66, "1");
    let decision = decide(
        vec![checked("a", &a), checked("b", &a)],
        None,
        "2.10.0",
        MANAGED,
    );
    valid(&decision);
    assert_eq!(decision.report.named().len(), 64);
    assert_eq!(decision.report.omitted(), 68);
    let decision = decide(
        vec![checked("a", "future = 1\n"), checked("b", "future = 2\n")],
        None,
        "2.10.0",
        MANAGED,
    );
    assert_eq!(
        decision
            .report
            .named()
            .iter()
            .map(|item| item.at.source.clone())
            .collect::<Vec<_>>(),
        [name("a"), name("b")]
    );
    assert_eq!(decision.report.omitted(), 0);
}

#[test]
fn policy_report_counts_omissions_at_the_delivery_limit() {
    let body = ignored_assignments(4_096, "1");
    let files = (0..64)
        .map(|n| checked(&format!("{n:02}"), &body))
        .collect();
    let decision = decide(files, None, "2.10.0", MANAGED);
    valid(&decision);
    assert_eq!(decision.report.named().len(), 64);
    assert_eq!(decision.report.omitted(), 262_080);
}

#[test]
fn policy_untrusted_directory_without_files_is_incompatible() {
    let decision = decide(
        vec![],
        Some(DirectoryFailure::Untrusted(name("ancestor"))),
        "2.10.0",
        MANAGED,
    );
    let reason = incompatible(&decision, Kind::Untrusted);
    assert_eq!(reason.source_name(), &name("ancestor"));
    assert_eq!(reason.position(), None);
}

#[test]
fn policy_overflow_reports_only_the_bounded_prefix() {
    for failure in [
        None,
        Some(DirectoryFailure::Unreadable(name("ancestor"))),
        Some(DirectoryFailure::Untrusted(name("ancestor"))),
    ] {
        let files = (0..65)
            .map(|n| checked(&format!("{n:02}"), "future = 1\nother = 2\n"))
            .collect();
        let decision = decide(files, failure.clone(), "2.10.0", MANAGED);
        let (kind, source) = if matches!(failure, Some(DirectoryFailure::Untrusted(_))) {
            (Kind::Untrusted, "ancestor")
        } else {
            (Kind::TooMany, "policy.d")
        };
        let reason = incompatible(&decision, kind);
        assert_eq!(reason.source_name(), &name(source));
        assert_eq!(reason.position(), None);
        assert_eq!(decision.report.named().len(), 64);
        assert_eq!(decision.report.omitted(), 64);
    }
    let decision = decide(
        vec![],
        Some(DirectoryFailure::TooMany(name("policy.d"))),
        "2.10.0",
        MANAGED,
    );
    let reason = incompatible(&decision, Kind::TooMany);
    assert_eq!(reason.position(), None);
    let display = reason.to_string();
    assert!(display.contains("too many policy sources"), "{display}");
    assert_eq!(decision.report.named(), []);
    assert_eq!(decision.report.omitted(), 0);
}
