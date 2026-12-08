// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Lineage replay with synthetic objects and deciding receipts.

mod fuzz_invariants;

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
    assert_eq!(restriction(&state, &red), Ok(true));
    let state = step(&state, &green, false);
    assert_eq!(state.head, green);
    assert_eq!(
        restriction(&state, &green),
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
            baseline: Some((&baseline, pins())),
            transition: None,
        };
        Self::start(&baseline, pins(), &evidence, &FixtureJournal::default())
            .unwrap()
            .install(&FixtureJournal::only(JournalEntry::Start {
                baseline: &baseline,
                pins: pins(),
            }))
            .unwrap()
    }
}

struct FixtureEvidence<'a> {
    baseline: Option<(&'a Baseline, Pins)>,
    transition: Option<&'a Record>,
}

impl Evidence for FixtureEvidence<'_> {
    fn clean_landed(&self, baseline: &Baseline, deployment: Pins) -> bool {
        self.baseline == Some((baseline, deployment))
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
            Applied::Merge(self.delta())
        };
        Resolved {
            parents: &self.expected.parents,
            applied,
            author: &self.expected.author,
        }
    }

    fn delta(&self) -> ResolvedDelta<'_> {
        ResolvedDelta {
            tree: &self.applied.tree,
            patch: *self.applied.diff.as_bytes(),
            delta: &self.applied.delta,
            policy: *self.applied.policy.as_bytes(),
        }
    }

    fn entry<'a>(&'a self, wire: &'a str) -> JournalEntry<'a> {
        JournalEntry::Advance {
            before: self.expected.parents.first().unwrap(),
            after: &self.expected.result,
            record: wire.as_bytes(),
        }
    }

    fn propose<'a>(
        &self,
        state: &'a Lineage,
        wire: &'a str,
        extra: &[&Lineage],
    ) -> Result<Proposal<'a>, Refusal> {
        state.advance(wire.as_bytes(), &self.resolved(), extra, &self.evidence())
    }

    fn evidence(&self) -> FixtureEvidence<'_> {
        FixtureEvidence {
            baseline: None,
            transition: Some(&self.expected),
        }
    }

    fn advance(&self, state: &Lineage, wire: &str, extra: &[&Lineage]) -> Result<Lineage, Refusal> {
        self.propose(state, wire, extra)?
            .install(&FixtureJournal::only(self.entry(wire)))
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
    assert_eq!(restriction(state, expected), Ok(restricted));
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
    assert_eq!(restriction(&clean, &reverted), Err(Refusal::Predecessor));
    assert_eq!(
        restriction(&reverted_state, &base),
        Err(Refusal::Predecessor)
    );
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
    assert_eq!(restriction(&state, &green), Err(Refusal::Predecessor));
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
fn lineage_discard_closes_and_restart_requires_new_verified_baseline() {
    let red = pointer("task-a", 1, '2');
    let state = step(&Lineage::fixture(pointer("task-a", 0, '1')), &red, true);
    let clean = Baseline {
        task: "task-b".into(),
        commit: oid('b'),
        tree: oid('1'),
    };
    let proof = FixtureEvidence {
        baseline: Some((&clean, pins())),
        transition: None,
    };
    assert_eq!(
        state
            .restart(&clean, pins(), &proof, &FixtureJournal::default())
            .unwrap_err(),
        Refusal::Baseline
    );
    assert_eq!(
        state
            .discard(&pointer("task-a", 0, '1'), pins())
            .unwrap_err(),
        Refusal::Predecessor
    );
    let discarded = close(&state, &red);
    assert_eq!(discarded.pointer(), &red);
    assert!(discarded.status.restricted);
    assert_eq!(restriction(&discarded, &red), Err(Refusal::Closed));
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
            discarded
                .restart(&wrong, pins(), &proof, &FixtureJournal::default())
                .unwrap_err(),
            Refusal::Baseline
        );
    }
    let restarted = discarded
        .restart(&clean, pins(), &proof, &FixtureJournal::default())
        .unwrap()
        .install(&FixtureJournal::only(JournalEntry::Start {
            baseline: &clean,
            pins: pins(),
        }))
        .unwrap();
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

#[test]
fn record_requires_distinct_parent_tasks() {
    let state = Lineage::fixture(pointer("task-a", 0, '1'));
    let result = pointer("task-a", 1, '2');
    let mut fixture = Change::new(&state, &result, PATH, true);
    for extra in [
        state.head.clone(),
        pointer("task-a", 7, '7'),
        result.clone(),
    ] {
        fixture.expected.parents.push(extra);
        assert_eq!(
            Record::parse(fixture.wire().as_bytes()),
            Err(Refusal::Field("parents"))
        );
        fixture.expected.parents.pop();
    }
    fixture.expected.parents.push(pointer("task-b", 0, '5'));
    fixture.expected.parents.push(pointer("task-b", 1, '6'));
    assert_eq!(
        Record::parse(fixture.wire().as_bytes()),
        Err(Refusal::Field("parents"))
    );
}

#[test]
fn record_requires_result_to_follow_first_parent() {
    let state = Lineage::fixture(pointer("task-a", 0, '1'));
    let result = pointer("task-a", 1, '2');
    let mut fixture = Change::new(&state, &result, PATH, true);
    for wrong in [pointer("task-b", 1, '2'), pointer("task-a", 2, '2')] {
        fixture.expected.result = wrong;
        assert_eq!(
            Record::parse(fixture.wire().as_bytes()),
            Err(Refusal::Field("transition"))
        );
    }
    fixture.expected.parents[0].transition = u64::MAX;
    assert_eq!(
        Record::parse(fixture.wire().as_bytes()),
        Err(Refusal::Field("transition"))
    );
}

#[test]
fn record_refuses_zero_digests() {
    let state = Lineage::fixture(pointer("task-a", 0, '1'));
    let fixture = Change::new(&state, &pointer("task-a", 1, '2'), PATH, true);
    let wire = fixture.wire();
    for (field, value) in [
        ("policy", fixture.expected.pins.policy),
        ("checker", fixture.expected.pins.checker),
        ("patch", fixture.expected.patch),
        ("receipt", fixture.expected.receipt),
    ] {
        let bad = wire.replace(&hex(&value), &hex(&[0; 32]));
        assert_eq!(Record::parse(bad.as_bytes()), Err(Refusal::Field(field)));
    }
}

#[test]
fn lineage_fresh_patch_requires_exact_admitted_task_and_base() {
    let base = pointer("task-a", 0, '1');
    let state = Lineage::fixture(base.clone());
    let result = pointer("task-a", 1, '2');
    for (task, tree) in [("task-b", '1'), ("task-a", '7')] {
        let mut fixture = Change::new(&state, &result, PATH, true);
        fixture.applied.task = task.into();
        fixture.applied.base = oid(tree);
        assert_eq!(
            fixture.advance(&state, &fixture.wire(), &[]).unwrap_err(),
            Refusal::Applied
        );
        current(&state, &base, false);
    }
}

#[test]
fn lineage_fresh_patch_refuses_empty_delta() {
    let base = pointer("task-a", 0, '1');
    let state = Lineage::fixture(base.clone());
    let mut fixture = Change::new(&state, &pointer("task-a", 1, '1'), PATH, true);
    fixture.applied.delta.clear();
    fixture.expected.changes.clear();
    assert_eq!(
        fixture.advance(&state, &fixture.wire(), &[]).unwrap_err(),
        Refusal::Applied
    );
    current(&state, &base, false);
}

#[test]
fn record_requires_strict_path_order() {
    let state = Lineage::fixture(pointer("task-a", 0, '1'));
    let mut fixture = Change::new(&state, &pointer("task-a", 1, '2'), PATH, true);
    let duplicate = |path: &str| DeltaEntry {
        path: path.into(),
        op: crate::intake::frame::Operation::Add,
        old: None,
        new: Some((Mode::Regular, oid('a'))),
    };
    for path in ["a.txt", PATH] {
        fixture.expected.changes.push(duplicate(path));
        assert_eq!(
            Record::parse(fixture.wire().as_bytes()),
            Err(Refusal::Field("changes order"))
        );
        fixture.expected.changes.pop();
    }
}

#[test]
fn record_refuses_unchanged_sides() {
    let state = Lineage::fixture(pointer("task-a", 0, '1'));
    let mut fixture = Change::new(&state, &pointer("task-a", 1, '2'), PATH, true);
    let entry = fixture.expected.changes.first_mut().unwrap();
    entry.old = entry.new.clone();
    assert_eq!(
        Record::parse(fixture.wire().as_bytes()),
        Err(Refusal::Field("unchanged path"))
    );
}

#[test]
fn record_refuses_missing_glm_served_model() {
    let state = Lineage::fixture(pointer("task-a", 0, '1'));
    let mut fixture = Change::new(&state, &pointer("task-a", 1, '2'), PATH, true);
    fixture.expected.author.served_model = None;
    assert_eq!(
        Record::parse(fixture.wire().as_bytes()),
        Err(Refusal::Field("served_model"))
    );
}

#[test]
fn record_allows_human_author_without_served_model() {
    let state = Lineage::fixture(pointer("task-a", 0, '1'));
    let mut fixture = Change::new(&state, &pointer("task-a", 1, '2'), PATH, false);
    fixture.expected.author.served_model = None;
    assert_eq!(
        Record::parse(fixture.wire().as_bytes()),
        Ok(fixture.expected)
    );
}

fn restriction(state: &Lineage, pointer: &Pointer) -> Result<bool, Refusal> {
    state
        .require(pointer, pins())
        .map(|status| status.restricted)
}

#[derive(Default)]
struct FixtureJournal<'a> {
    reserved: &'a [&'a str],
    entry: Option<JournalEntry<'a>>,
    terminal: Option<JournalEntry<'a>>,
}

impl<'a> FixtureJournal<'a> {
    fn only(entry: JournalEntry<'a>) -> Self {
        Self {
            entry: Some(entry),
            ..Self::default()
        }
    }
}

impl Journal for FixtureJournal<'_> {
    fn fresh_task(&self, task: &str) -> bool {
        !self.reserved.contains(&task)
    }

    fn committed(&self, entry: JournalEntry<'_>) -> bool {
        self.entry.as_ref() == Some(&entry) || self.terminal.as_ref() == Some(&entry)
    }

    fn discarded(&self, task: &str) -> bool {
        self.entry.iter().chain(&self.terminal).any(
            |entry| matches!(entry, JournalEntry::Discard { pointer, .. } if pointer.task == task),
        )
    }
}

fn close(state: &Lineage, at: &Pointer) -> Lineage {
    state
        .discard(at, pins())
        .unwrap()
        .install(&FixtureJournal::only(JournalEntry::Discard {
            pointer: at,
            pins: pins(),
        }))
        .unwrap()
}

fn baseline(task: &str) -> Baseline {
    Baseline {
        task: task.into(),
        commit: oid('b'),
        tree: oid('1'),
    }
}

fn baseline_evidence(baseline: &Baseline) -> FixtureEvidence<'_> {
    FixtureEvidence {
        baseline: Some((baseline, pins())),
        transition: None,
    }
}

#[test]
fn lineage_replay_resolves_committed_patch_without_fresh_admission() {
    let landed = baseline("task-a");
    let journal = FixtureJournal {
        reserved: &["task-a"],
        ..FixtureJournal::only(JournalEntry::Start {
            baseline: &landed,
            pins: pins(),
        })
    };
    let state = Lineage::restore(&landed, pins(), &baseline_evidence(&landed), &journal).unwrap();
    let red = pointer("task-a", 1, '2');
    let fixture = Change::new(&state, &red, PATH, true);
    let wire = fixture.wire();
    let journal = FixtureJournal::only(fixture.entry(&wire));
    let mut resolved = Resolved {
        parents: &fixture.expected.parents,
        author: &fixture.expected.author,
        applied: fixture.delta(),
    };
    let replay = state
        .replay(
            wire.as_bytes(),
            &resolved,
            &[],
            &fixture.evidence(),
            &journal,
        )
        .unwrap();
    current(&replay, &red, true);
    assert_eq!(
        state
            .replay(
                wire.as_bytes(),
                &resolved,
                &[],
                &fixture.evidence(),
                &FixtureJournal::default()
            )
            .unwrap_err(),
        Refusal::Journal
    );
    resolved.applied.patch = [0x44; 32];
    assert_eq!(
        state
            .replay(
                wire.as_bytes(),
                &resolved,
                &[],
                &fixture.evidence(),
                &journal
            )
            .unwrap_err(),
        Refusal::Applied
    );
}

#[test]
fn lineage_uncommitted_proofs_cannot_install_or_enable_restart() {
    let base = pointer("task-a", 0, '1');
    let state = Lineage::fixture(base.clone());
    let red = pointer("task-a", 1, '2');
    let fixture = Change::new(&state, &red, PATH, true);
    let wire = fixture.wire();
    let empty = FixtureJournal::default();
    assert_eq!(
        fixture
            .propose(&state, &wire, &[])
            .unwrap()
            .install(&empty)
            .unwrap_err(),
        Refusal::Journal
    );
    let changed_wire = wire.clone() + " ";
    let substituted = FixtureJournal::only(fixture.entry(&changed_wire));
    assert_eq!(
        fixture
            .propose(&state, &wire, &[])
            .unwrap()
            .install(&substituted)
            .unwrap_err(),
        Refusal::Journal
    );
    assert_eq!(
        state
            .discard(&base, pins())
            .unwrap()
            .install(&empty)
            .unwrap_err(),
        Refusal::Journal
    );
    let next = baseline("task-b");
    assert_eq!(
        state
            .restart(&next, pins(), &baseline_evidence(&next), &empty)
            .unwrap_err(),
        Refusal::Baseline
    );
    current(&state, &base, false);
}

#[test]
fn lineage_start_and_restart_refuse_globally_reserved_ids() {
    let a = baseline("task-a");
    let b = baseline("task-b");
    let first = Lineage::fixture(pointer("task-a", 0, '1'));
    let first = step(&first, &pointer("task-a", 1, '2'), true);
    let abandoned = close(&first, first.pointer());
    let reserved_a = FixtureJournal {
        reserved: &["task-a"],
        ..FixtureJournal::default()
    };
    let restarted = abandoned
        .restart(&b, pins(), &baseline_evidence(&b), &reserved_a)
        .unwrap()
        .install(&FixtureJournal::only(JournalEntry::Start {
            baseline: &b,
            pins: pins(),
        }))
        .unwrap();
    let abandoned_b = close(&restarted, restarted.pointer());
    let reserved_both = FixtureJournal {
        reserved: &["task-a", "task-b"],
        ..FixtureJournal::default()
    };
    assert_eq!(
        Lineage::start(&a, pins(), &baseline_evidence(&a), &reserved_both).unwrap_err(),
        Refusal::Task
    );
    assert_eq!(
        abandoned_b
            .restart(&a, pins(), &baseline_evidence(&a), &reserved_both)
            .unwrap_err(),
        Refusal::Task
    );
}

#[test]
fn lineage_require_checks_deployment_pins() {
    let base = Lineage::fixture(pointer("task-a", 0, '1'));
    let red = step(&base, &pointer("task-a", 1, '2'), true);
    let policy = Pins {
        policy: [0x77; 32],
        ..pins()
    };
    let checker = Pins {
        checker: [0x77; 32],
        ..pins()
    };
    assert_eq!(red.require(red.pointer(), policy), Err(Refusal::Policy));
    assert_eq!(red.require(red.pointer(), checker), Err(Refusal::Checker));
    current(&red, &pointer("task-a", 1, '2'), true);
}

#[test]
fn lineage_required_status_preserves_checkpoint_outcome() {
    let base = Lineage::fixture(pointer("task-a", 0, '1'));
    let red = step(&base, &pointer("task-a", 1, '2'), true);
    let green = step(&red, &pointer("task-a", 2, '3'), false);
    for (state, expected) in [
        (&base, Outcome::Green),
        (&red, Outcome::ExpectedRed),
        (&green, Outcome::Green),
    ] {
        assert_eq!(
            state.require(state.pointer(), pins()),
            Ok(Status {
                restricted: state.pointer().transition != 0,
                outcome: expected,
            })
        );
    }
}

#[test]
fn lineage_merge_requires_the_resolver_policy() {
    let base = Lineage::fixture(pointer("task-a", 0, '1'));
    let extra = Lineage::fixture(pointer("task-b", 0, '3'));
    let mut fixture = Change::new(&base, &pointer("task-a", 1, '2'), PATH, true);
    fixture.expected.parents.push(extra.head.clone());
    let wire = fixture.wire();
    let accepted = fixture.advance(&base, &wire, &[&extra]).unwrap();
    current(&accepted, &fixture.expected.result, true);
    fixture.applied.policy = digest(b"stale merge policy");
    assert_eq!(
        fixture.advance(&base, &wire, &[&extra]).unwrap_err(),
        Refusal::Policy
    );
    current(&base, &fixture.expected.parents[0], false);
}

#[test]
fn lineage_start_refuses_zero_pins_even_with_clean_evidence() {
    let base = baseline("task-a");
    let evidence = baseline_evidence(&base);
    let journal = FixtureJournal::default();
    for (bad, refusal) in [
        (
            Pins {
                policy: [0; 32],
                ..pins()
            },
            Refusal::Policy,
        ),
        (
            Pins {
                checker: [0; 32],
                ..pins()
            },
            Refusal::Checker,
        ),
    ] {
        assert_eq!(
            Lineage::start(&base, bad, &evidence, &journal).unwrap_err(),
            refusal
        );
    }
}

struct DiskJournal<'a> {
    dir: &'a std::path::Path,
    before: &'a Pointer,
}

impl Journal for DiskJournal<'_> {
    fn fresh_task(&self, _: &str) -> bool {
        false
    }

    fn committed(&self, entry: JournalEntry<'_>) -> bool {
        let JournalEntry::Advance {
            before,
            after,
            record,
        } = entry
        else {
            return false;
        };
        before == self.before
            && std::fs::read(self.dir.join("record")).is_ok_and(|bytes| bytes == record)
            && std::fs::read_to_string(self.dir.join("head"))
                .is_ok_and(|head| head == pointer_json(after))
    }

    fn discarded(&self, _: &str) -> bool {
        false
    }
}

#[test]
fn lineage_interrupted_publication_recovers_prior_record_and_pointer() {
    use std::{
        fs,
        io::{ErrorKind, Write},
    };

    let old = Lineage::fixture(pointer("task-a", 0, '1'));
    let red = pointer("task-a", 1, '2');
    let prior = Change::new(&old, &red, PATH, true);
    let prior_wire = prior.wire();
    let state = prior.advance(&old, &prior_wire, &[]).unwrap();
    let next = Change::new(&state, &pointer("task-a", 2, '3'), "next.rs", false);
    let wire = next.wire();
    let loser = Change::new(&state, &pointer("task-a", 2, '4'), "loser.rs", false);
    let losing_wire = loser.wire();
    let competing = loser.propose(&state, &losing_wire, &[]).unwrap();

    let dir = crate::fixture::test_dir("lineage-interrupted").unwrap();
    let head = dir.join("head");
    let record = dir.join("record");
    let prior_record = dir.join("prior");
    fs::write(&prior_record, &prior_wire).unwrap();
    fs::write(&head, pointer_json(&red)).unwrap();
    let journal = DiskJournal {
        dir: &dir,
        before: &red,
    };
    // Install the new record durably, then fail the manifest publication.
    let interrupted = crate::files::write_staged(
        &dir,
        "record",
        |file| {
            file.write_all(wire.as_bytes())?;
            file.sync_all()
        },
        |staged| {
            fs::rename(staged, &record).map_err(|error| error.kind())?;
            crate::files::write_staged(
                &dir,
                "head",
                |file| {
                    file.write_all(pointer_json(&next.expected.result).as_bytes())?;
                    file.sync_all()
                },
                |_| Err(ErrorKind::Interrupted),
                |_, _, error| error.kind(),
            )
        },
        |_, _, error| error.kind(),
    );
    assert_eq!(interrupted, Err(ErrorKind::Interrupted));
    assert_eq!(fs::read_to_string(&record).unwrap(), wire);
    assert_eq!(fs::read_to_string(&head).unwrap(), pointer_json(&red));
    assert_eq!(
        Record::parse(&fs::read(&prior_record).unwrap()).unwrap(),
        prior.expected
    );
    assert_eq!(
        next.propose(&state, &wire, &[])
            .unwrap()
            .install(&journal)
            .unwrap_err(),
        Refusal::Journal
    );
    current(&state, &red, true);
    // The complementary partial state also fails at the proof boundary.
    fs::remove_file(&record).unwrap();
    fs::write(&head, pointer_json(&next.expected.result)).unwrap();
    assert_eq!(
        next.propose(&state, &wire, &[])
            .unwrap()
            .install(&journal)
            .unwrap_err(),
        Refusal::Journal
    );
    fs::write(&record, &wire).unwrap();
    let installed = next
        .propose(&state, &wire, &[])
        .unwrap()
        .install(&journal)
        .unwrap();
    assert_eq!(competing.install(&journal).unwrap_err(), Refusal::Journal);
    assert_eq!(
        loser.propose(&installed, &losing_wire, &[]).unwrap_err(),
        Refusal::Predecessor
    );
    current(&installed, &next.expected.result, true);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn lineage_start_and_restore_bind_clean_evidence_to_deployment_pins() {
    let landed = baseline("task-a");
    let approved = Pins {
        policy: [0x44; 32],
        checker: [0x55; 32],
    };
    let evidence = FixtureEvidence {
        baseline: Some((&landed, approved)),
        transition: None,
    };
    let journal = FixtureJournal::only(JournalEntry::Start {
        baseline: &landed,
        pins: approved,
    });
    let installed = Lineage::start(&landed, approved, &evidence, &journal)
        .unwrap()
        .install(&journal)
        .unwrap();
    let restored = Lineage::restore(&landed, approved, &evidence, &journal).unwrap();
    let head = pointer("task-a", 0, '1');
    for state in [&installed, &restored] {
        assert_eq!(
            state.require(&head, approved),
            Ok(Status {
                restricted: false,
                outcome: Outcome::Green,
            })
        );
    }
    for wrong in [
        Pins {
            policy: [0x66; 32],
            ..approved
        },
        Pins {
            checker: [0x77; 32],
            ..approved
        },
    ] {
        let journal = FixtureJournal::only(JournalEntry::Start {
            baseline: &landed,
            pins: wrong,
        });
        let start = Lineage::start(&landed, wrong, &evidence, &journal).map(drop);
        let restore = Lineage::restore(&landed, wrong, &evidence, &journal).map(drop);
        assert_eq!(
            [start, restore],
            [Err(Refusal::Baseline), Err(Refusal::Baseline)]
        );
    }
}

#[test]
fn lineage_restore_refuses_task_with_later_committed_discard() {
    let landed = baseline("task-a");
    let evidence = baseline_evidence(&landed);
    let mut journal = FixtureJournal::only(JournalEntry::Start {
        baseline: &landed,
        pins: pins(),
    });
    let state = Lineage::restore(&landed, pins(), &evidence, &journal).unwrap();
    current(&state, &pointer("task-a", 0, '1'), false);
    let terminal = pointer("task-a", 1, '2');
    journal.terminal = Some(JournalEntry::Discard {
        pointer: &terminal,
        pins: pins(),
    });
    assert!(journal.committed(JournalEntry::Start {
        baseline: &landed,
        pins: pins()
    }));
    assert!(journal.committed(JournalEntry::Discard {
        pointer: &terminal,
        pins: pins()
    }));
    assert_eq!(
        Lineage::restore(&landed, pins(), &evidence, &journal).unwrap_err(),
        Refusal::Closed
    );
}

#[test]
fn replay_tracked_fuzz_seeds() {
    crate::fuzz::replay_seeds("xtask_lineage_record", fuzz_invariants::check_input);
}
