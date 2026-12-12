// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Manifest validation before workflow evaluation.

use super::parse;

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

#[test]
fn manifest_reads_literal_destination_and_snapshots() {
    let (destination, inventories) = parse(MINIMAL).unwrap();
    assert_eq!(destination.reference, "refs/heads/main");
    assert_eq!(destination.tree, "2222222222222222222222222222222222222222");
    assert!(!destination.glm);
    assert_eq!(inventories.len(), 3);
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
        match parse(&MINIMAL.replacen(from, to, 1)) {
            Err(crate::Error::Rules { violations, .. }) => assert_eq!(violations, [expected]),
            _ => panic!("expected manifest refusal for {from}"),
        }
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
        match parse(&source) {
            Err(crate::Error::Rules { violations, .. }) => assert_eq!(violations, [diagnostic]),
            _ => panic!("expected local action inventory refusal"),
        }
    }
}
