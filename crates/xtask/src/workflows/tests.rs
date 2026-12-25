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
        local_actions: std::collections::BTreeSet::new(),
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
fn approved_base_refuses_a_step_between_the_two_it_removes() {
    let first = "        run: cargo --locked xtask check-retries\n";
    for source in [
        include_str!("../../../../.github/workflows/ci.yml"),
        include_str!("../../../../.github/workflows/ci-main.yml"),
    ] {
        self_test::approved_base(source).unwrap();
        let planted = source.replace(first, &format!("{first}      - run: \"true\"\n"));
        assert_ne!(planted, source);
        let found = self_test::approved_base(&planted);
        assert!(
            matches!(&found, Err(crate::Error::SelfTest { found, .. })
                if *found == ["fixture replacement did not change the input"]),
            "{found:?}"
        );
    }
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
    for absent in ["", &"0".repeat(40)] {
        assert_eq!(
            hosted_event("push", "refs/heads/main", "", absent),
            Err("hosted workflow event does not carry a commit ID")
        );
    }
}

#[test]
fn review_mixed_ci_requires_the_clean_measurement_destination() {
    let source = Inventory {
        role: Role::Candidate,
        reference: super::policy::MEASUREMENT_REF.into(),
        tree: "1".repeat(40),
        commit: "2".repeat(40),
        local_actions: std::collections::BTreeSet::new(),
        files: vec![
            Workflow::new(
                "ci.yml".into(),
                include_str!("../../tests/fixtures/workflows/mixed-ci.yml").into(),
            )
            .unwrap(),
            Workflow::new(
                "cell-isolation-measure.yml".into(),
                include_str!("../../tests/fixtures/workflows/cell-isolation-measure.yml").into(),
            )
            .unwrap(),
        ],
    };
    let inspection = evaluate(None, std::slice::from_ref(&source));
    assert!(
        inspection
            .violations
            .iter()
            .any(|issue| issue.contains("(1) sole pull_request trigger"))
    );
    assert!(
        inspection
            .outcomes
            .iter()
            .any(|outcome| outcome.contains("destination unverified"))
    );
    let dest = super::Destination {
        reference: source.reference.clone(),
        head: source.commit.clone(),
        base: "3".repeat(40),
        tree: source.tree.clone(),
        glm: false,
        pr: None,
    };
    let admission = evaluate(Some(&dest), &[source]);
    assert_eq!(admission.violations, Vec::<String>::new());
    assert!(
        admission
            .outcomes
            .iter()
            .any(|outcome| outcome.contains("mixed CI, no route from this destination"))
    );
}
