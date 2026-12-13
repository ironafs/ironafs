// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Manifest validation before workflow evaluation.

use super::{MAIN, Role, ZERO, parse};
use crate::workflows::policy::MEASUREMENT_REF;

const MINIMAL: &str = r#"{
 "version":1,"repo":"ironafs/ironafs","ref":"refs/heads/main",
 "prior":"0000000000000000000000000000000000000000",
 "head":"1111111111111111111111111111111111111111",
 "base":"1111111111111111111111111111111111111111",
 "tree":"2222222222222222222222222222222222222222",
 "glm_bearing":false,"pr":null,"prior_workflows":null,"merge":null,
 "candidate":{"ref":"refs/heads/main","commit":"1111111111111111111111111111111111111111","tree":"2222222222222222222222222222222222222222","files":{}},
 "base_workflows":{"ref":"refs/heads/main","commit":"1111111111111111111111111111111111111111","tree":"2222222222222222222222222222222222222222","files":{}},
 "default_workflows":{"ref":"refs/heads/main","commit":"1111111111111111111111111111111111111111","tree":"2222222222222222222222222222222222222222","files":{}},
 "other":[]
}"#;

const PRIOR: &str = "3333333333333333333333333333333333333333";
const PRIOR_WORKFLOWS: &str = r#"{
 "ref":"refs/heads/main","commit":"3333333333333333333333333333333333333333",
 "tree":"4444444444444444444444444444444444444444",
 "files":{"ci.yml":{"oid":"7eb333f7a6390cb387f9d731cc7f52393f338dc0","text":"on: pull_request\n"}}
}"#;

fn prior_manifest(prior: &str, workflows: &str) -> String {
    // In MINIMAL the destination and candidate precede the base and default, which stay on main.
    let manifest = MINIMAL.replacen(MAIN, MEASUREMENT_REF, 2);
    let workflows = workflows.replace(MAIN, MEASUREMENT_REF);
    manifest.replace(ZERO, prior).replace(
        r#""prior_workflows":null"#,
        &format!(r#""prior_workflows":{workflows}"#),
    )
}

#[track_caller]
fn assert_refused(source: &str, expected: &str) {
    match parse(source) {
        Err(crate::Error::Rules { violations, .. }) => assert_eq!(violations, [expected]),
        _ => panic!("expected manifest refusal for {source}: {expected}"),
    }
}

#[test]
fn manifest_reads_literal_destination_and_snapshots() {
    let (destination, inventories) = parse(MINIMAL).unwrap();
    assert_eq!(destination.reference, "refs/heads/main");
    assert_eq!(destination.tree, "2222222222222222222222222222222222222222");
    assert!(!destination.glm);
    assert_eq!(inventories.len(), 3);
}

#[test]
fn manifest_binds_prior_workflows_to_the_branch_and_prior_commit() {
    let (destination, inventories) = parse(&prior_manifest(PRIOR, PRIOR_WORKFLOWS)).unwrap();
    let prior = inventories
        .iter()
        .find(|source| source.role == Role::Prior)
        .unwrap();
    assert_eq!(destination.reference, MEASUREMENT_REF);
    assert_ne!(destination.reference, MAIN);
    assert_eq!(prior.reference, destination.reference);
    assert_eq!(prior.commit, PRIOR);
    assert_ne!(prior.commit, destination.head);
    assert_eq!(prior.files[0].name, "ci.yml");

    let mismatch = "workflow inventory does not match its destination identity";
    let wrong_commit = PRIOR_WORKFLOWS.replace(PRIOR, "5555555555555555555555555555555555555555");
    let wrong_ref = PRIOR_WORKFLOWS.replace(MAIN, "refs/heads/other");
    assert_refused(&prior_manifest(PRIOR, &wrong_commit), mismatch);
    assert_refused(&prior_manifest(PRIOR, &wrong_ref), mismatch);
}

#[test]
fn manifest_refuses_inconsistent_prior_workflow_pairs() {
    let inconsistent = "inconsistent prior workflow inventory";
    assert_refused(&prior_manifest(PRIOR, "null"), inconsistent);
    assert_refused(&prior_manifest(ZERO, PRIOR_WORKFLOWS), inconsistent);
}

#[test]
fn manifest_refuses_unbound_and_unproved_inputs() {
    for (from, to, expected) in [
        (
            "\"other\":[]",
            "\"other\":[],\"other\":[]",
            "duplicate destination manifest key",
        ),
        (
            "\"glm_bearing\":false,",
            "",
            "unexpected or missing destination manifest members",
        ),
        (
            "\"glm_bearing\":false",
            "\"glm_bearing\":\"false\"",
            "destination provenance must be a Boolean",
        ),
        (
            "2222222222222222222222222222222222222222",
            "3333333333333333333333333333333333333333",
            "workflow inventory does not match its destination identity",
        ),
        (
            "\"candidate\":{\"ref\":\"refs/heads/main\",\"commit\":\"1111111111111111111111111111111111111111\"",
            "\"candidate\":{\"ref\":\"refs/heads/main\",\"commit\":\"3333333333333333333333333333333333333333\"",
            "workflow inventory does not match its destination identity",
        ),
        (
            "\"ref\":\"refs/heads/main\"",
            "\"ref\":\"refs/heads/candidate\"",
            "workflow inventory does not match its destination identity",
        ),
    ] {
        assert_refused(&MINIMAL.replacen(from, to, 1), expected);
    }
}

#[test]
fn minor_local_action_in_supplied_tree_is_named_and_refused() {
    use crate::workflows::{Workflow, policy};

    let supplied = MINIMAL.replace(
        "\"files\":{}",
        "\"files\":{},\"actions\":{\".github/actions/example/action.yml\":\"3333333333333333333333333333333333333333\"}",
    );
    let (_, sources) = parse(&supplied).unwrap();
    let source = sources.first().unwrap();
    let pr = include_str!("../../../../../.github/workflows/ci.yml");
    let changed = pr.replacen(
        "actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1",
        "./.github/actions/example",
        1,
    );
    assert_ne!(changed, pr);
    let workflow = Workflow::new("ci.yml".into(), changed).unwrap();
    assert_eq!(
        policy::classify(&workflow, source, None, &sources),
        Err("(3) local action resolved to .github/actions/example/action.yml and requires policy review".into()),
    );
    let (_, unsupplied) = parse(MINIMAL).unwrap();
    assert_eq!(
        policy::classify(&workflow, unsupplied.first().unwrap(), None, &sources),
        Err(
            "(3) local action \"./.github/actions/example\" is absent from the supplied inventory"
                .into()
        ),
    );
}

#[test]
fn minor_manifest_refuses_invalid_paths_and_conflicting_action_identities() {
    let entry = "\"files\":{},\"actions\":{\".github/actions/example/action.yaml\":\"3333333333333333333333333333333333333333\"}";
    for (source, diagnostic) in [
        (
            MINIMAL.replace("\"files\":{}", &entry.replace(".github/", "../")),
            "invalid local action inventory path",
        ),
        (
            MINIMAL.replace(
                "\"files\":{}",
                &entry.replace("3333333333333333333333333333333333333333", "bad-oid"),
            ),
            "invalid local action blob identity",
        ),
        (
            MINIMAL.replacen("\"files\":{}", entry, 1),
            "conflicting inventories for one immutable object",
        ),
    ] {
        assert_refused(&source, diagnostic);
    }
}
