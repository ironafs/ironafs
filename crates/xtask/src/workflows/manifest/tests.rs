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
