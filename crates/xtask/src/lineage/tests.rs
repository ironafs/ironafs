// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Lineage replay with synthetic objects and deciding receipts.

use ironafs_test_support::Property;

use super::*;
use crate::{intake::tests::digest, quarantine::Mode};

fn pins() -> Pins {
    Pins {
        policy: *digest(b"policy").as_bytes(),
        checker: [0x22; 32],
    }
}
const PATH: &str = "tests/check.rs";

fn oid(digit: char) -> Oid {
    Oid::parse(&digit.to_string().repeat(40)).unwrap()
}

fn pointer(task: &str, transition: u64, tree: char) -> Pointer {
    Pointer {
        task: task.into(),
        transition,
        tree: oid(tree),
    }
}

#[test]
fn lineage_retains_glm_after_non_glm_transition() {
    let initial = pointer("task-a", 0, '1');
    let red = pointer("task-a", 1, '2');
    let green = pointer("task-a", 2, '3');
    let state = Lineage::fixture(initial);
    let state = step(&state, &red, true);
    assert_eq!(state.require(&red), Ok(true));
    let state = step(&state, &green, false);
    assert_eq!(state.head, green);
    assert_eq!(
        state.require(&green),
        Ok(true),
        "restriction survives a later author"
    );
}

fn step(state: &Lineage, result: &Pointer, glm: bool) -> Lineage {
    let fixture = Change::new(state, result, PATH, glm);
    fixture.advance(state, &fixture.wire(), &[]).unwrap()
}

impl Lineage {
    fn fixture(head: Pointer) -> Self {
        let baseline = Baseline {
            task: head.task.clone(),
            commit: oid('b'),
            tree: head.tree,
        };
        let evidence = FixtureEvidence {
            baseline: Some(&baseline),
            transition: None,
        };
        Self::start(&baseline, pins(), &evidence).unwrap()
    }
}

struct FixtureEvidence<'a> {
    baseline: Option<&'a Baseline>,
    transition: Option<&'a Record>,
}

impl Evidence for FixtureEvidence<'_> {
    fn clean_landed(&self, baseline: &Baseline, deployment: Pins) -> bool {
        deployment == pins()
            && self.baseline.is_some_and(|proof| {
                (proof.task.as_str(), &proof.commit, &proof.tree)
                    == (baseline.task.as_str(), &baseline.commit, &baseline.tree)
            })
    }

    fn decide(&self, record: &Record) -> Option<Outcome> {
        self.transition
            .filter(|proof| *proof == record)
            .map(|proof| proof.outcome)
    }
}

struct Change {
    expected: Record,
    applied: Accepted,
}

impl Change {
    fn new(state: &Lineage, result: &Pointer, path: &str, glm: bool) -> Self {
        let applied = Accepted {
            task: state.head.task.clone(),
            base: state.head.tree.clone(),
            tree: result.tree.clone(),
            delta: vec![DeltaEntry {
                path: path.into(),
                op: crate::intake::frame::Operation::Add,
                old: None,
                new: Some((Mode::Regular, oid('a'))),
            }],
            policy: digest(b"policy"),
            frame: digest(b"synthetic handoff"),
            diff: digest(b"synthetic patch bytes"),
        };
        let expected = Record {
            result: result.clone(),
            parents: vec![state.head.clone()],
            patch: *applied.diff.as_bytes(),
            changes: vec![DeltaEntry {
                path: path.into(),
                op: crate::intake::frame::Operation::Add,
                old: None,
                new: Some((Mode::Regular, oid('a'))),
            }],
            author: Author {
                id: if glm { "agent-glm" } else { "agent-other" }.into(),
                served_model: Some(if glm { "glm-fixture" } else { "other-fixture" }.into()),
                glm,
            },
            receipt: [0x33; 32],
            outcome: if glm {
                Outcome::ExpectedRed
            } else {
                Outcome::Green
            },
            pins: pins(),
        };
        Self { expected, applied }
    }

    fn resolved(&self) -> Resolved<'_> {
        let applied = if self.expected.parents.len() == 1 {
            Applied::Patch(&self.applied)
        } else {
            Applied::Merge {
                tree: &self.applied.tree,
                patch: *self.applied.diff.as_bytes(),
                delta: &self.applied.delta,
            }
        };
        Resolved {
            parents: &self.expected.parents,
            applied,
            author: &self.expected.author,
        }
    }

    fn evidence(&self) -> FixtureEvidence<'_> {
        FixtureEvidence {
            baseline: None,
            transition: Some(&self.expected),
        }
    }

    fn advance(&self, state: &Lineage, wire: &str, extra: &[&Lineage]) -> Result<Lineage, Refusal> {
        state.advance(wire.as_bytes(), &self.resolved(), extra, &self.evidence())
    }

    fn wire(&self) -> String {
        let r = &self.expected;
        let parents = r
            .parents
            .iter()
            .map(pointer_json)
            .collect::<Vec<_>>()
            .join(",");
        let changes = r
            .changes
            .iter()
            .map(|entry| {
                format!(
                    r#"{{"path":"{}","old":{},"new":{}}}"#,
                    entry.path,
                    side_json(entry.old.as_ref()),
                    side_json(entry.new.as_ref())
                )
            })
            .collect::<Vec<_>>()
            .join(",");
        let model = r
            .author
            .served_model
            .as_ref()
            .map_or_else(|| "null".into(), |model| format!(r#""{model}""#));
        let lane = if r.author.glm { "glm" } else { "other" };
        let outcome = match r.outcome {
            Outcome::ExpectedRed => "expected-red",
            Outcome::Green => "green",
        };
        format!(
            concat!(
                r#"{{"version":1,"result":{},"parents":[{parents}],"changes":[{changes}],"patch":"{}","#,
                r#""author":{{"id":"{}","served_model":{model},"lane":"{lane}"}},"outcome":"{outcome}","#,
                r#""receipt":"{}","policy":"{}","checker":"{}"}}"#
            ),
            pointer_json(&r.result),
            hex(&r.patch),
            r.author.id,
            hex(&r.receipt),
            hex(&r.pins.policy),
            hex(&r.pins.checker),
            parents = parents,
            changes = changes,
            model = model,
            lane = lane,
            outcome = outcome
        )
    }
}

fn pointer_json(p: &Pointer) -> String {
    format!(
        r#"{{"task":"{}","transition":{},"tree":"{}"}}"#,
        p.task,
        p.transition,
        p.tree.as_str()
    )
}

fn side_json(side: Option<&(Mode, Oid)>) -> String {
    side.map_or_else(
        || "null".into(),
        |(mode, blob)| {
            let mode = if *mode == Mode::Regular {
                "100644"
            } else {
                "100755"
            };
            format!(r#"{{"mode":"{mode}","blob":"{}"}}"#, blob.as_str())
        },
    )
}

fn hex(digest: &[u8; 32]) -> String {
    use std::fmt::Write as _;
    digest.iter().fold(String::new(), |mut hex, byte| {
        write!(hex, "{byte:02x}").unwrap();
        hex
    })
}

#[track_caller]
fn current(state: &Lineage, expected: &Pointer, restricted: bool) {
    assert_eq!(state.pointer(), expected);
    assert_eq!(state.require(expected), Ok(restricted));
}

#[test]
fn lineage_restricts_first_tests_only_or_prose_only_patch() {
    for path in [PATH, "notes.txt"] {
        let base = pointer("task-a", 0, '1');
        let red = pointer("task-a", 1, '2');
        let state = Lineage::fixture(base.clone());
        let fixture = Change::new(&state, &red, path, true);
        let accepted = fixture.advance(&state, &fixture.wire(), &[]).unwrap();
        current(&state, &base, false);
        current(&accepted, &red, true);
    }
}

#[test]
fn lineage_retains_restriction_across_move_and_identical_tree() {
    use crate::intake::frame::Operation::{Add, Delete};

    let base = pointer("task-a", 0, '1');
    let red = pointer("task-a", 1, '2');
    let moved = pointer("task-a", 2, '3');
    let reverted = pointer("task-a", 3, '1');
    let state = step(&Lineage::fixture(base.clone()), &red, true);
    let mut fixture = Change::new(&state, &moved, "moved.rs", false);
    for delta in [&mut fixture.expected.changes, &mut fixture.applied.delta] {
        *delta = vec![
            DeltaEntry {
                path: "moved.rs".into(),
                op: Add,
                old: None,
                new: Some((Mode::Regular, oid('a'))),
            },
            DeltaEntry {
                path: PATH.into(),
                op: Delete,
                old: Some((Mode::Regular, oid('a'))),
                new: None,
            },
        ];
    }
    let moved_state = fixture.advance(&state, &fixture.wire(), &[]).unwrap();
    current(&moved_state, &moved, true);
    let mut fixture = Change::new(&moved_state, &reverted, "moved.rs", false);
    for delta in [&mut fixture.expected.changes, &mut fixture.applied.delta] {
        let entry = delta.first_mut().unwrap();
        entry.op = Delete;
        std::mem::swap(&mut entry.old, &mut entry.new);
    }
    let reverted_state = fixture.advance(&moved_state, &fixture.wire(), &[]).unwrap();
    current(&reverted_state, &reverted, true);
    let clean = Lineage::fixture(pointer("clean", 0, '1'));
    current(&clean, &pointer("clean", 0, '1'), false);
    assert_eq!(clean.require(&reverted), Err(Refusal::Predecessor));
    assert_eq!(reverted_state.require(&base), Err(Refusal::Predecessor));
}

#[test]
fn lineage_requires_all_merge_parents_in_resolved_order() {
    let base = pointer("task-a", 0, '1');
    let state = Lineage::fixture(base.clone());
    let clean = Lineage::fixture(pointer("task-b", 0, '4'));
    let imported = pointer("task-c", 1, '4');
    let restricted = step(
        &Lineage::fixture(pointer("task-c", 0, '5')),
        &imported,
        true,
    );
    let result = pointer("task-a", 1, '1');
    let mut fixture = Change::new(&state, &result, "a.txt", false);
    fixture
        .expected
        .parents
        .extend([clean.head.clone(), imported.clone()]);
    fixture.expected.changes.clear();
    fixture.applied.delta.clear();
    let wire = fixture.wire();
    let merged = fixture
        .advance(&state, &wire, &[&clean, &restricted])
        .unwrap();
    current(&merged, &result, true);
    for extra in [&[&clean][..], &[&restricted, &clean], &[&clean, &clean]] {
        assert_eq!(
            fixture.advance(&state, &wire, extra).unwrap_err(),
            Refusal::Parents
        );
        current(&state, &base, false);
    }
    let mut resolved = fixture.resolved();
    let reordered = [base.clone(), imported, clean.head.clone()];
    resolved.parents = &reordered;
    assert_eq!(
        state
            .advance(
                wire.as_bytes(),
                &resolved,
                &[&clean, &restricted],
                &fixture.evidence()
            )
            .unwrap_err(),
        Refusal::Parents
    );
    current(&state, &base, false);
}

#[test]
fn lineage_refuses_missing_or_substituted_transition_evidence() {
    let red = pointer("task-a", 1, '2');
    let green = pointer("task-a", 2, '3');
    let state = step(&Lineage::fixture(pointer("task-a", 0, '1')), &red, true);
    let fixture = Change::new(&state, &green, "code.rs", false);
    let wire = fixture.wire();
    for (bad, refusal) in [
        (wire.replace("code.rs", "swapped.rs"), Refusal::Applied),
        (
            wire.replace(green.tree.as_str(), oid('9').as_str()),
            Refusal::Applied,
        ),
        (
            wire.replace("other-fixture", "substituted-model"),
            Refusal::Author,
        ),
        (wire.replace("green", "expected-red"), Refusal::Evidence),
        (
            wire.replace(&hex(&fixture.expected.receipt), &hex(&[0x88; 32])),
            Refusal::Evidence,
        ),
    ] {
        assert_eq!(fixture.advance(&state, &bad, &[]).unwrap_err(), refusal);
        current(&state, &red, true);
    }
    assert_eq!(
        state
            .advance(&[], &fixture.resolved(), &[], &fixture.evidence())
            .unwrap_err(),
        Record::parse(&[]).unwrap_err()
    );
    assert_eq!(
        state
            .advance(
                wire.as_bytes(),
                &fixture.resolved(),
                &[],
                &FixtureEvidence {
                    baseline: None,
                    transition: None
                }
            )
            .unwrap_err(),
        Refusal::Evidence
    );
    assert_eq!(state.require(&green), Err(Refusal::Predecessor));
    current(&state, &red, true);
}

#[test]
fn lineage_refuses_missing_or_mismatched_checker_and_policy_pins() {
    let base = pointer("task-a", 0, '1');
    let state = Lineage::fixture(base.clone());
    let mut fixture = Change::new(&state, &pointer("task-a", 1, '2'), "a.txt", true);
    let wire = fixture.wire();
    for (name, bytes, refusal) in [
        ("checker", pins().checker, Refusal::Checker),
        ("policy", pins().policy, Refusal::Policy),
    ] {
        let field = format!(r#","{name}":"{}""#, hex(&bytes));
        let missing = wire.replace(&field, "");
        assert_eq!(
            fixture.advance(&state, &missing, &[]).unwrap_err(),
            Refusal::Field(name)
        );
        let different = wire.replace(&field, &format!(r#","{name}":"{}""#, hex(&[0x77; 32])));
        assert_eq!(
            fixture.advance(&state, &different, &[]).unwrap_err(),
            refusal
        );
        current(&state, &base, false);
    }
    fixture.applied.policy = digest(b"other policy");
    assert_eq!(
        fixture.advance(&state, &wire, &[]).unwrap_err(),
        Refusal::Policy
    );
    current(&state, &base, false);
}

#[test]
fn lineage_racing_or_interrupted_proposals_require_current_predecessor() {
    let base = pointer("task-a", 0, '1');
    let winner = pointer("task-a", 1, '2');
    let loser = pointer("task-a", 1, '3');
    let state = Lineage::fixture(base.clone());
    let first = Change::new(&state, &winner, PATH, true);
    let second = Change::new(&state, &loser, "a.txt", false);
    let uninstalled = first.advance(&state, &first.wire(), &[]).unwrap();
    current(&uninstalled, &winner, true);
    let dir = crate::fixture::test_dir("lineage-interrupted").unwrap();
    let journal = dir.join("journal");
    std::fs::write(&journal, pointer_json(&base)).unwrap();
    let result = crate::files::write_staged(
        &dir,
        "journal",
        |file| std::io::Write::write_all(file, first.wire().as_bytes()),
        |_| Err(std::io::ErrorKind::Interrupted),
        |_, _, error| error.kind(),
    );
    assert_eq!(result, Err(std::io::ErrorKind::Interrupted));
    assert_eq!(
        std::fs::read_to_string(&journal).unwrap(),
        pointer_json(&base)
    );
    current(&state, &base, false);
    let competing = second.advance(&state, &second.wire(), &[]).unwrap();
    current(&competing, &loser, false);
    let installed = first.advance(&state, &first.wire(), &[]).unwrap();
    assert_eq!(
        second.advance(&installed, &second.wire(), &[]).unwrap_err(),
        Refusal::Predecessor
    );
    current(&installed, &winner, true);
}

#[test]
fn lineage_discard_closes_and_restart_requires_new_verified_baseline() {
    let red = pointer("task-a", 1, '2');
    let state = step(&Lineage::fixture(pointer("task-a", 0, '1')), &red, true);
    let clean = Baseline {
        task: "task-b".into(),
        commit: oid('b'),
        tree: oid('1'),
    };
    let proof = FixtureEvidence {
        baseline: Some(&clean),
        transition: None,
    };
    assert_eq!(
        state.restart(&clean, pins(), &proof).unwrap_err(),
        Refusal::Baseline
    );
    assert_eq!(
        state.discard(&pointer("task-a", 0, '1')).unwrap_err(),
        Refusal::Predecessor
    );
    let discarded = state.discard(&red).unwrap();
    assert_eq!(discarded.pointer(), &red);
    assert!(discarded.restricted);
    assert_eq!(discarded.require(&red), Err(Refusal::Closed));
    let fixture = Change::new(&state, &pointer("task-a", 2, '3'), "a.txt", false);
    assert_eq!(
        fixture
            .advance(&discarded, &fixture.wire(), &[])
            .unwrap_err(),
        Refusal::Closed
    );
    for wrong in [
        Baseline {
            task: "task-a".into(),
            commit: oid('b'),
            tree: oid('1'),
        },
        Baseline {
            task: clean.task.clone(),
            commit: oid('c'),
            tree: oid('1'),
        },
        Baseline {
            task: clean.task.clone(),
            commit: oid('b'),
            tree: red.tree.clone(),
        },
    ] {
        assert_eq!(
            discarded.restart(&wrong, pins(), &proof).unwrap_err(),
            Refusal::Baseline
        );
    }
    let restarted = discarded.restart(&clean, pins(), &proof).unwrap();
    current(&restarted, &pointer("task-b", 0, '1'), false);
}

#[test]
fn record_reader_enforces_cap_and_refuses_ambiguous_input() {
    let state = Lineage::fixture(pointer("task-a", 0, '1'));
    let fixture = Change::new(&state, &pointer("task-a", 1, '2'), PATH, true);
    let wire = fixture.wire();
    let mut at_cap = wire.clone().into_bytes();
    at_cap.resize(262_144, b' ');
    assert_eq!(Record::parse(&at_cap).unwrap(), fixture.expected);
    at_cap.push(0xff);
    let Err(Refusal::Json(error)) = Record::parse(&at_cap) else {
        panic!("byte limit")
    };
    assert_eq!(error.to_string(), "document byte limit at byte 262144");
    for (bad, field) in [
        (wire.replace(r#""version":1"#, r#""version":2"#), "version"),
        (
            wire.replace(r#""version":1"#, r#""version":1,"\u0076ersion":1"#),
            "record",
        ),
        (
            wire.replace(r#""version":1"#, r#""version":1,"extension":true"#),
            "record",
        ),
        (
            wire.replace(r#""transition":1"#, r#""transition":1e0"#),
            "transition",
        ),
        (wire.replace("100644", "120000"), "mode"),
        (wire.replace(PATH, "../outside"), "path"),
    ] {
        assert_eq!(
            Record::parse(bad.as_bytes()).unwrap_err(),
            Refusal::Field(field)
        );
    }
}

#[test]
fn record_reader_preserves_seeded_claims_and_rejects_trailing_values() {
    Property::new("lineage record claims").seed(0x51ae).check(
        |source| (source.usize_in(0..=10_000), source.usize_in(0..=1) == 1),
        |&(number, glm)| {
            let state = Lineage::fixture(pointer("task-a", 0, '1'));
            let path = format!("src/file-{number}.rs");
            let fixture = Change::new(&state, &pointer("task-a", 1, '2'), &path, glm);
            let wire = fixture.wire();
            assert_eq!(Record::parse(wire.as_bytes()).unwrap(), fixture.expected);
            assert!(matches!(
                Record::parse(format!("{wire} null").as_bytes()),
                Err(Refusal::Json(_))
            ));
        },
    );
}
