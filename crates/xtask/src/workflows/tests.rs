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
fn approved_base_removes_crossing_and_listing_probe_cases() {
    for source in [
        include_str!("../../../../.github/workflows/ci.yml"),
        include_str!("../../../../.github/workflows/ci-main.yml"),
    ] {
        let base = self_test::approved_base(source).unwrap();
        assert!(base.contains("cutoff::mark_cuts_off_startup_idle_calls_and_owed_replies"));
        assert!(base.contains("lab::lab_notice_follows_validation\n"));
        assert!(base.contains(r#"install -m 0755 "$mount_program" "$fixture/ironafs-rx-mount""#));
        assert!(base.contains(r#"install -m 0755 "$socket_child" "$fixture/mount-socket-child""#));
        assert!(base.contains("acceptance::follows_a_relative_link"));
        assert!(!base.contains("            crossing::"));
        assert!(!base.contains("lab::mount_lab_crosses_to_the_second_model_over_loopback"));
        assert!(!base.contains("lab::sending_mark_ends_a_pending_crossing_and_detaches"));
        assert!(!base.contains("listing_cases"));
        assert!(base.contains("acceptance::middle_read_crosses_four_mib"));
        assert!(base.contains(r#"install -m 0755 "$binary" "$fixture/lab-tests""#));

        let found = self_test::approved_base(&base);
        assert!(
            matches!(&found, Err(crate::Error::SelfTest { found, .. })
                if *found == ["fixture replacement did not change the input"]),
            "{found:?}"
        );
    }
}

#[test]
fn both_ci_workflows_name_every_xtask_self_test() {
    // By command alone: the reviewed blob pins bind each step's job and
    // conditions.
    // TODO(#73): add a CI step for `plant --self-test`.
    let unwired = ["plant"];
    let usage = crate::args::UsageError::MissingCommand.to_string();
    let (_, commands) = usage.split_once("usage: cargo xtask ").unwrap();
    let inventory: std::collections::BTreeSet<&str> = commands
        .split(" | ")
        .filter(|entry| entry.contains("--self-test"))
        .filter_map(|entry| entry.split_whitespace().next())
        .filter(|command| !unwired.contains(command))
        .collect();
    assert!(inventory.contains("reuse-report"), "{inventory:?}");
    for (file, source) in [
        (
            "ci.yml",
            include_str!("../../../../.github/workflows/ci.yml"),
        ),
        (
            "ci-main.yml",
            include_str!("../../../../.github/workflows/ci-main.yml"),
        ),
    ] {
        let run: std::collections::BTreeSet<&str> = source
            .lines()
            .filter_map(|line| {
                let line = line.trim_start();
                let mut words = line
                    .strip_prefix("run: ")
                    .unwrap_or(line)
                    .strip_prefix("cargo --locked xtask ")?
                    .split_whitespace();
                let command = words.next()?;
                words.any(|word| word == "--self-test").then_some(command)
            })
            .collect();
        let missing: Vec<_> = inventory.difference(&run).collect();
        assert_eq!(missing, Vec::<&&str>::new(), "{file}");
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
