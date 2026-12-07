// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Direct checks of workflow policy before final blob matching.

use super::{Classification, Node, check_content, check_data, yaml};

const PR: &str = include_str!("../../../../../.github/workflows/ci.yml");
const MAIN: &str = include_str!("../../../../../.github/workflows/ci-main.yml");

#[test]
fn review_data_refuses_implicit_and_whole_context_expressions() {
    for (source, reason) in [
        ("if: secrets.STAND_IN != ''\n", "(7) secret reference"),
        ("if: github.token != ''\n", "(8) token or whole context"),
        ("value: ${{ secrets }}\n", "(7) secret reference"),
        ("value: ${{ github }}\n", "(8) token or whole context"),
        (
            "value: ${{ format('{0}', github) }}\n",
            "(8) token or whole context",
        ),
        (
            "value: ${{ format('{0}', secrets) }}\n",
            "(7) secret reference",
        ),
    ] {
        assert_eq!(
            check_data(&yaml::parse(source).unwrap()),
            Err(reason),
            "{source}"
        );
    }
}

#[test]
fn review_compatibility_job_validates_dependency_and_is_pr_only() {
    let pr = PR.replacen("needs: ci-pr-ok", "needs: lint", 1);
    let root = yaml::parse(&pr).unwrap();
    assert_eq!(
        check_content(
            &root,
            Classification::Pr,
            root.get("jobs").and_then(Node::map).unwrap()
        ),
        Err("(1) compatibility terminal dependency differs")
    );
    let (_, compatibility) = PR.split_once("  ci-ok:\n").unwrap();
    let root = yaml::parse(&format!("{MAIN}\n  ci-ok:\n{compatibility}")).unwrap();
    assert_eq!(
        check_content(
            &root,
            Classification::Main,
            root.get("jobs").and_then(Node::map).unwrap()
        ),
        Err("(1) compatibility terminal is PR-only")
    );
}

#[test]
fn review_normalization_refuses_unsupported_line_breaks() {
    use super::normalized_trigger;
    let text = "on:\n# comment\rcontinued\npermissions: {}\n";
    assert_eq!(
        normalized_trigger(text, Classification::Pr, Some(0..1)),
        None
    );
}

#[test]
fn review_compatibility_job_refuses_a_checkout_and_changes_to_validation() {
    for changed in [
        PR.replacen(
            "name: Require PR CI success",
            "uses: actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1",
            1,
        ),
        PR.replacen("needs.ci-pr-ok.result", "needs.lint.result", 1),
        PR.replacen("test \"$PR_RESULT\" = success", "true", 1),
    ] {
        assert_ne!(changed, PR);
        let root = yaml::parse(&changed).unwrap();
        assert_eq!(
            check_content(
                &root,
                Classification::Pr,
                root.get("jobs").and_then(Node::map).unwrap()
            ),
            Err("(1) compatibility terminal validation differs"),
        );
    }
}

#[test]
fn minor_local_action_without_inventory_metadata_is_refused_as_absent() {
    use crate::workflows::{Inventory, Role, Workflow};

    let changed = PR.replacen(super::CHECKOUT, "./.github/actions/example", 1);
    assert_ne!(changed, PR);
    let file = Workflow::new("ci.yml".into(), changed).unwrap();
    let inventory = Inventory {
        role: Role::Candidate,
        reference: String::new(),
        tree: String::new(),
        commit: String::new(),
        local_actions: std::collections::BTreeSet::new(),
        files: Vec::new(),
    };
    assert_eq!(
        super::classify(&file, &inventory, None, std::slice::from_ref(&inventory)),
        Err(
            "(3) local action \"./.github/actions/example\" is absent from the supplied inventory"
                .into()
        ),
    );
}
