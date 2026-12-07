// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Deciding workflow policy tests.

use super::{Classification, Inventory, Role, Workflow, evaluate, self_test};

#[test]
fn empty_definition_is_refused_as_empty() {
    let source = Inventory {
        role: Role::Candidate,
        reference: String::new(),
        tree: String::new(),
        commit: String::new(),
        files: vec![
            Workflow::new("ci.yml".into(), String::new()).unwrap(),
            Workflow::new(
                "ci-main.yml".into(),
                include_str!("../../../../.github/workflows/ci-main.yml").into(),
            )
            .unwrap(),
        ],
    };
    let found = evaluate(None, &[source]);
    assert_eq!(found.violations, ["ci.yml: line 1: empty workflow"]);
    assert_eq!(
        found.classes.into_iter().collect::<Vec<_>>(),
        [Classification::Main, Classification::Refused]
    );
}

#[test]
fn planted_workflow_cases_match_their_deciding_outcomes() {
    self_test::run(&mut Vec::new()).unwrap();
}

#[test]
fn archived_ci_is_inspectable_only_beside_the_exact_branch_measurement() {
    // These identities stand in for the reader's Git hashes. The policy
    // must treat the pair as measurement inspection without PR admission.
    let source = Inventory {
        role: Role::Candidate,
        reference: String::new(),
        tree: String::new(),
        commit: String::new(),
        files: vec![
            Workflow {
                name: "ci.yml".into(),
                text: String::new(),
                oid: "ad76a3f6596f91129b497cd783f472707a963b63".into(),
            },
            Workflow::new(
                "cell-isolation-measure.yml".into(),
                include_str!("../../tests/fixtures/workflows/cell-isolation-measure.yml").into(),
            )
            .unwrap(),
        ],
    };
    let found = evaluate(None, std::slice::from_ref(&source));
    assert_eq!(found.violations, Vec::<String>::new());
    assert_eq!(
        found.classes.into_iter().collect::<Vec<_>>(),
        [Classification::Measurement]
    );
    let mut other = source;
    other.files.last_mut().unwrap().name = "copy.yml".into();
    assert!(
        evaluate(None, &[other])
            .violations
            .iter()
            .any(|line| line.ends_with("measurement blob at an unapproved path"))
    );
}

#[test]
fn hosted_inspection_reconciles_only_the_two_pinned_events() {
    use super::hosted_event;
    let sha = "1111111111111111111111111111111111111111";
    assert_eq!(
        hosted_event("pull_request", "refs/pull/42/merge", "main", sha),
        Ok(())
    );
    assert_eq!(hosted_event("push", "refs/heads/main", "", sha), Ok(()));
    assert_eq!(
        hosted_event("pull_request", "refs/pull/42/head", "main", sha),
        Err("hosted workflow event does not match the inspected PR or main route")
    );
    assert_eq!(
        hosted_event("push", "refs/heads/candidate", "", sha),
        Err("hosted workflow event does not match the inspected PR or main route")
    );
    assert_eq!(
        hosted_event("pull_request", "refs/pull/42/merge", "other", sha),
        Err("hosted workflow event does not match the inspected PR or main route")
    );
    assert_eq!(
        hosted_event("push", "refs/heads/main", "", ""),
        Err("hosted workflow event does not carry a commit ID")
    );
}
