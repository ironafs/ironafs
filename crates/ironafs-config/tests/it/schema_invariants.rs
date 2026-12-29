// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Shared invariants for schema property tests, seed replay and fuzzing.

use std::sync::Arc;

use ironafs_config::{
    ConfiguredCell, FileOutcome, History, Layer, LocalLayer, LocalOutcomes, LocalRefusal,
    PolicyDelivery, PolicyFile, PolicyKeys, PolicyState, Read, RefusalRules, SchemaError,
    SchemaErrorKind, Setting, Site, SourceName, SyntaxReason, validate_local, validate_policy,
    validate_policy_source,
};

use super::invariants::position_within;

const LOCAL: &[u8] = b"drop-in-\xff.toml";
const POLICY: &[u8] = b"policy-\xff.toml";

pub(super) fn read<'a>(name: &[u8], bytes: &'a [u8]) -> Read<'a> {
    Read {
        name: SourceName::new(Arc::from(name)),
        bytes,
    }
}

fn local(input: &[u8]) -> Result<LocalLayer, LocalRefusal> {
    let drop_ins = [
        FileOutcome::Read(read(LOCAL, input)),
        FileOutcome::Read(read(b"empty-drop-in.toml", b"")),
    ];
    validate_local(LocalOutcomes {
        main: Some(FileOutcome::Read(read(b"empty-main.toml", b""))),
        directory: None,
        failure: None,
        drop_ins: &drop_ins,
    })
}

#[track_caller]
fn site(input: &[u8], expected_name: &[u8], site: &Site) {
    assert_eq!(site.source.as_bytes(), expected_name);
    assert_eq!(position_within(input, site.position), Ok(()));
}

#[track_caller]
fn failure(input: &[u8], expected_name: &[u8], error: &SchemaError) {
    assert_eq!(error.source_name().as_bytes(), expected_name);
    if input.len() > 262_144 {
        assert_eq!(
            error.kind(),
            &SchemaErrorKind::Syntax(SyntaxReason::FileTooLarge)
        );
        assert_eq!(error.position(), None);
    } else {
        assert_ne!(
            error.kind(),
            &SchemaErrorKind::Syntax(SyntaxReason::FileTooLarge)
        );
        assert_eq!(
            error
                .position()
                .map(|position| position_within(input, position)),
            Some(Ok(())),
        );
    }
    assert_ne!(error.expected(), "");
    assert_ne!(error.hint(), "");
    if let Some(related) = error.related() {
        site(input, expected_name, related);
    }
    if let Some(path) = error.path() {
        assert!(path.len() <= 9);
        assert!(
            path.iter()
                .all(|segment| !segment.is_empty() && segment.len() <= 255)
        );
    }
    assert!(error.suggestions().len() <= 3);
}

/// Checks repeated local validation and the boundary of a varying drop-in.
///
/// # Panics
///
/// Panics if an invariant fails.
#[track_caller]
pub(crate) fn check_local(input: &[u8]) -> Result<LocalLayer, LocalRefusal> {
    let first = local(input);
    assert_eq!(
        first,
        local(input),
        "local validation disagrees on identical input"
    );
    let rules = match &first {
        Ok(layer) => {
            assert!(input.len() <= 262_144);
            assignment_sites(input, LOCAL, layer.settings(), layer.cells());
            layer.rules()
        }
        Err(refused) => {
            failure(input, LOCAL, refused.first());
            if matches!(refused.first().kind(), SchemaErrorKind::Syntax(_)) {
                assert_eq!(refused.rules().iter().count(), 0);
            }
            refused.rules()
        }
    };
    rule_sites(input, LOCAL, rules);
    first
}

/// Checks repeated policy validation and source-local evidence bounds.
///
/// # Panics
///
/// Panics if an invariant fails.
#[track_caller]
pub(crate) fn check_policy(input: &[u8]) -> PolicyKeys {
    let first = validate_policy_source(read(POLICY, input));
    let repeated = validate_policy_source(read(POLICY, input));
    assert_eq!(
        first, repeated,
        "policy validation disagrees on identical input"
    );
    let decision = validate_policy(
        PolicyDelivery {
            directory: read(b"policy.d", b"").name,
            failure: None,
            files: vec![
                PolicyFile::Checked(validate_policy_source(read(b"empty.toml", b"")).into()),
                PolicyFile::Checked(repeated.into()),
            ],
        },
        "1.0.0",
        History::Unmanaged,
    );
    assert_eq!(&decision.report, first.unknowns());
    let consistent = match (&decision.state, first.values()) {
        (PolicyState::Incompatible(actual), Err(expected)) => actual.as_ref() == expected,
        (PolicyState::Incompatible(actual), Ok(values)) => {
            failure(input, POLICY, actual);
            assert_eq!(actual.layer(), Layer::Policy);
            assert_eq!(actual.suggestions(), [] as [&str; 0]);
            let display = actual.to_string();
            assert!(display.contains(actual.expected()), "{display}");
            assert!(display.contains(actual.hint()), "{display}");
            !values.envelope().is_empty()
        }
        (PolicyState::Valid(layer), Ok(values)) => {
            assert_eq!(layer.settings(), values.settings());
            assert_eq!(layer.cells(), values.cells());
            assert_eq!(layer.rules(), values.rules());
            true
        }
        (PolicyState::Unmanaged(ironafs_config::Unmanaged::Directive(_)), Ok(values)) => {
            assert_eq!(values.settings(), []);
            assert_eq!(values.cells(), []);
            values
                .envelope()
                .iter()
                .any(|entry| entry.field == ironafs_config::EnvelopeKey::Mode)
        }
        _ => false,
    };
    assert!(
        consistent,
        "unexpected policy delivery state: {:?}",
        decision.state
    );
    assert_eq!(first.source().as_bytes(), POLICY);
    let unknown = first.unknowns();
    assert!(unknown.named().len() <= 64);
    assert!(unknown.named().len() + unknown.omitted() <= 4096);
    for ignored in unknown.named() {
        site(input, POLICY, &ignored.at);
        assert_ne!(ignored.path.len(), 0);
        assert!(ignored.path.len() <= 9);
        assert!(
            ignored
                .path
                .iter()
                .all(|segment| !segment.is_empty() && segment.len() <= 255)
        );
    }
    rule_sites(input, POLICY, first.rules());
    match first.values() {
        Ok(values) => {
            assert!(input.len() <= 262_144);
            assignment_sites(input, POLICY, values.settings(), values.cells());
            assert!(values.envelope().len() <= 3);
            for envelope in values.envelope() {
                site(input, POLICY, &envelope.origin.key);
                assert_eq!(position_within(input, envelope.origin.value), Ok(()));
            }
        }
        Err(error) => {
            failure(input, POLICY, error);
            assert_eq!(error.suggestions(), [] as [&str; 0]);
            if matches!(error.kind(), SchemaErrorKind::Syntax(_)) {
                assert_eq!(first.rules().iter().count(), 0);
                assert_eq!(unknown.named().len(), 0);
                assert_eq!(unknown.omitted(), 0);
            }
        }
    }
    first
}

#[track_caller]
fn assignment_sites(input: &[u8], name: &[u8], settings: &[Setting], cells: &[ConfiguredCell]) {
    assert!(settings.len() + cells.len() <= 4096);
    for setting in settings {
        site(input, name, &setting.origin.key);
        assert_eq!(position_within(input, setting.origin.value), Ok(()));
    }
    for cell in cells {
        site(input, name, &cell.first);
        assert_eq!(cell.additional.len(), 0);
    }
}

#[track_caller]
fn rule_sites(input: &[u8], name: &[u8], rules: &RefusalRules) {
    assert!(rules.iter().count() <= 4096);
    for rule in rules.iter() {
        site(input, name, &rule.value);
    }
}
