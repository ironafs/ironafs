// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests for the inventory's format, its reconciliation with a run, and the
//! rules checked against the base revision's inventory.

use super::{Files, Listed, Outcome, Place, Run, Violation, reconcile, self_test, update};
use crate::junit::Case;
use crate::{Error, fixture};

const TARGET: &str = "x86_64-unknown-linux-gnu";

/// A run on [`TARGET`] that listed `listed` (binary, name) in crate `demo`
/// and passed `passed`; every other listed test did not run.
fn run(listed: &[(&str, &str)], passed: &[(&str, &str)]) -> Run {
    Run {
        target: TARGET.to_owned(),
        features: "default".to_owned(),
        listed: listed
            .iter()
            .map(|(binary, name)| Listed {
                package: "demo".to_owned(),
                binary: (*binary).to_owned(),
                name: (*name).to_owned(),
            })
            .collect(),
        results: passed
            .iter()
            .map(|(binary, name)| Case {
                binary: (*binary).to_owned(),
                name: (*name).to_owned(),
                passed: true,
            })
            .collect(),
    }
}

/// The usual run: `demo` lists `a` and `b`, and both pass.
fn ordinary_run() -> Run {
    run(
        &[("demo", "a"), ("demo", "b")],
        &[("demo", "a"), ("demo", "b")],
    )
}

fn files(demo: &str, removed: Option<&str>) -> Files {
    Files {
        inventories: vec![("demo".to_owned(), demo.to_owned())],
        removed: removed.map(str::to_owned),
    }
}

fn violations(outcome: &Outcome) -> Vec<String> {
    outcome.violations.iter().map(ToString::to_string).collect()
}

fn assert_only(outcome: &Outcome, expect: impl Fn(&Violation) -> bool) {
    assert!(!outcome.violations.is_empty(), "nothing found");
    assert!(
        outcome.violations.iter().all(expect),
        "{:?}",
        violations(outcome)
    );
}

#[test]
fn inventory_check_passes_when_inventory_matches_the_run() {
    let current = files("demo a\ndemo b\n", None);
    let outcome = reconcile(&current, &current, Place::default(), &ordinary_run());

    assert_eq!(violations(&outcome), [] as [String; 0]);
    assert_eq!(outcome.compared, 2);
    assert_eq!(
        outcome.counts,
        ["demo: 2 tests on x86_64-unknown-linux-gnu (base 2, +0 -0)"]
    );
}

#[test]
fn inventory_check_fails_on_removed_test() {
    // The test `b` is gone from the source; its line is still listed.
    let current = files("demo a\ndemo b\n", None);
    let outcome = reconcile(
        &current,
        &current,
        Place::default(),
        &run(&[("demo", "a")], &[("demo", "a")]),
    );

    assert_only(
        &outcome,
        |found| matches!(found, Violation::NoSuchTest { key } if key.name == "b"),
    );
}

#[test]
fn inventory_check_fails_on_unlisted_test() {
    let current = files("demo a\n", None);
    let outcome = reconcile(&current, &current, Place::default(), &ordinary_run());

    assert_only(
        &outcome,
        |found| matches!(found, Violation::Unlisted { key, .. } if key.name == "b"),
    );
    assert!(violations(&outcome)[0].contains("demo b target=x86_64-unknown-linux-gnu"));
}

#[test]
fn inventory_check_fails_on_unrecorded_removal_against_main() {
    // Test and line removed together: the pull request's own files agree.
    let base = files("demo a\ndemo b\ndemo c\n", None);
    let current = files("demo a\ndemo b\n", None);
    let outcome = reconcile(&current, &base, Place::default(), &ordinary_run());

    assert_only(
        &outcome,
        |found| matches!(found, Violation::UnrecordedRemoval { binary, name } if binary == "demo" && name == "c"),
    );

    let recorded = files("demo a\ndemo b\n", Some("demo c #9 merged into b\n"));
    let outcome = reconcile(&recorded, &base, Place::default(), &ordinary_run());
    assert_eq!(violations(&outcome), [] as [String; 0]);
    assert_eq!(outcome.removed, ["demo c (#9 merged into b)"]);
}

#[test]
fn inventory_check_fails_on_narrowed_target_against_main() {
    // Narrowing a line to one target removes it from the others.
    let base = files("demo a\ndemo b\ndemo c\n", None);
    let current = files(
        "demo a\ndemo b\ndemo c target=x86_64-unknown-linux-gnu\n",
        None,
    );
    let all = [("demo", "a"), ("demo", "b"), ("demo", "c")];
    let outcome = reconcile(&current, &base, Place::default(), &run(&all, &all));

    assert_only(
        &outcome,
        |found| matches!(found, Violation::UnrecordedRemoval { name, .. } if name == "c"),
    );
}

#[test]
fn inventory_check_fails_on_deleted_removal_record() {
    let base = files(
        "demo a\ndemo b\n",
        Some("demo c #9 merged\ndemo d #10 gone\n"),
    );
    let current = files("demo a\ndemo b\n", Some("demo d #10 gone\n"));
    let outcome = reconcile(&current, &base, Place::default(), &ordinary_run());

    assert_only(
        &outcome,
        |found| matches!(found, Violation::RemovalRecordDeleted { line } if line == "demo c #9 merged"),
    );

    let edited = files(
        "demo a\ndemo b\n",
        Some("demo c #9 merged!\ndemo d #10 gone\n"),
    );
    let outcome = reconcile(&edited, &base, Place::default(), &ordinary_run());
    assert_only(&outcome, |found| {
        matches!(found, Violation::RemovalRecordDeleted { .. })
    });
}

#[test]
fn inventory_check_fails_on_malformed_removal_record() {
    for line in ["demo c", "demo c 9 reason", "demo c #9", "demo c #x reason"] {
        let current = files("demo a\ndemo b\n", Some(&format!("{line}\n")));
        let outcome = reconcile(&current, &current, Place::default(), &ordinary_run());
        assert_only(
            &outcome,
            |found| matches!(found, Violation::Format { file, .. } if file == "removed.txt"),
        );
    }
}

#[test]
fn inventory_check_fails_on_dropped_quarantine_against_main() {
    let base = files("demo a\ndemo b\ndemo q quarantined=#7\n", None);
    let quarantined_run = run(
        &[("demo", "a"), ("demo", "b"), ("demo", "q")],
        &[("demo", "a"), ("demo", "b")],
    );

    // Dropped together with its test, even with a removal record.
    let dropped = files("demo a\ndemo b\n", Some("demo q #9 flaky\n"));
    let outcome = reconcile(&dropped, &base, Place::default(), &ordinary_run());
    assert_only(
        &outcome,
        |found| matches!(found, Violation::DroppedQuarantine { key, issue: 7 } if key.name == "q"),
    );

    // The mark removed while the test still does not run.
    let unmarked = files("demo a\ndemo b\ndemo q\n", None);
    let outcome = reconcile(&unmarked, &base, Place::default(), &quarantined_run);
    assert!(
        violations(&outcome)
            .iter()
            .any(|found| found.contains("demo q") && found.contains("#7")),
        "{:?}",
        violations(&outcome)
    );

    // The mark removed with the test running again passes.
    let running = run(
        &[("demo", "a"), ("demo", "b"), ("demo", "q")],
        &[("demo", "a"), ("demo", "b"), ("demo", "q")],
    );
    let outcome = reconcile(&unmarked, &base, Place::default(), &running);
    assert_eq!(violations(&outcome), [] as [String; 0]);
}

#[test]
fn inventory_check_fails_on_quarantine_without_issue() {
    let quarantined_run = run(
        &[("demo", "a"), ("demo", "b"), ("demo", "q")],
        &[("demo", "a"), ("demo", "b")],
    );
    for mark in [
        "quarantined",
        "quarantined=",
        "quarantined=7",
        "quarantined=#",
        "quarantined=#x",
    ] {
        let current = files(&format!("demo a\ndemo b\ndemo q {mark}\n"), None);
        let outcome = reconcile(&current, &current, Place::default(), &quarantined_run);
        assert_only(&outcome, |found| {
            matches!(found, Violation::QuarantineWithoutIssue { .. })
        });
    }
}

#[test]
fn inventory_check_fails_on_listed_test_not_run() {
    // A feature-gated binary listed under the default feature set is never
    // built, so it is neither listed by nextest nor run.
    let current = files("demo a\ndemo b\ndemo::gated g\n", None);
    let outcome = reconcile(&current, &current, Place::default(), &ordinary_run());

    assert_only(
        &outcome,
        |found| matches!(found, Violation::NoSuchTest { key } if key.binary == "demo::gated"),
    );

    // Listed under a feature set no job runs: refused as unknown.
    let current = files("demo a\ndemo b\ndemo::gated g features=extra\n", None);
    let outcome = reconcile(&current, &current, Place::default(), &ordinary_run());
    assert_only(&outcome, |found| matches!(found, Violation::Format { .. }));
}

#[test]
fn inventory_check_fails_on_listed_test_that_failed() {
    let current = files("demo a\ndemo b\n", None);
    let mut failed = ordinary_run();
    failed.results[1].passed = false;
    let outcome = reconcile(&current, &current, Place::default(), &failed);

    assert_only(
        &outcome,
        |found| matches!(found, Violation::ListedNotRun { key } if key.name == "b"),
    );
}

#[test]
fn inventory_check_passes_on_marked_quarantine() {
    // `q` is ignored: listed by nextest, not run.
    let skipped_run = run(
        &[("demo", "a"), ("demo", "b"), ("demo", "q")],
        &[("demo", "a"), ("demo", "b")],
    );
    let marked = files("demo a\ndemo b\ndemo q quarantined=#7\n", None);
    let outcome = reconcile(&marked, &marked, Place::default(), &skipped_run);
    assert_eq!(violations(&outcome), [] as [String; 0]);
    assert_eq!(
        outcome.skipped,
        ["demo q on x86_64-unknown-linux-gnu, features default (quarantined, #7)"]
    );

    // A new mark is printed by name.
    let base = files("demo a\ndemo b\ndemo q\n", None);
    let outcome = reconcile(&marked, &base, Place::default(), &skipped_run);
    assert_eq!(violations(&outcome), [] as [String; 0]);
    assert_eq!(
        outcome.newly_quarantined,
        [
            "demo q on aarch64-apple-darwin, features default (#7)",
            "demo q on x86_64-unknown-linux-gnu, features default (#7)"
        ]
    );

    // The same test skipped without the mark fails.
    let unmarked = files("demo a\ndemo b\ndemo q\n", None);
    let outcome = reconcile(&unmarked, &unmarked, Place::default(), &skipped_run);
    assert_only(
        &outcome,
        |found| matches!(found, Violation::ListedNotRun { key } if key.name == "q"),
    );
}

#[test]
fn inventory_check_compares_nothing_on_an_empty_run() {
    let current = files("", None);
    let outcome = reconcile(&current, &current, Place::default(), &run(&[], &[]));

    assert_eq!(outcome.compared, 0);
}

#[test]
fn inventory_check_ignores_entries_for_other_targets() {
    // A run on the development Mac leaves the Linux-only line to CI.
    let current = files(
        "demo a\ndemo b\ndemo m target=x86_64-unknown-linux-gnu\n",
        None,
    );
    let mut mac = ordinary_run();
    mac.target = "aarch64-apple-darwin".to_owned();
    let outcome = reconcile(&current, &current, Place::default(), &mac);

    assert_eq!(violations(&outcome), [] as [String; 0]);
    assert_eq!(outcome.compared, 2);
}

#[test]
fn inventory_check_fails_on_malformed_lines() {
    for (text, bad) in [
        ("demo b\ndemo a\n", "unsorted"),
        ("demo a\ndemo a\ndemo b\n", "repeated"),
        (
            "demo a\ndemo a target=x86_64-unknown-linux-gnu\ndemo b\n",
            "overlapping",
        ),
        ("demo a\ndemo b\ndemo c speed=slow\n", "unknown tag"),
        ("demo a\ndemo b\ndemo c tier=hourly\n", "unknown tier"),
        (
            "demo a\ndemo b\ndemo c target=riscv64gc-unknown-linux-gnu\n",
            "unknown target",
        ),
        (
            "demo a\ndemo b\ndemo c target=x86_64-unknown-linux-gnu target=x86_64-unknown-linux-gnu\n",
            "repeated tag",
        ),
        ("demo a\ndemo b\nother c\n", "other crate"),
        ("demo a\ndemo b\ndemo\n", "no name"),
        ("demo a\ndemo b\n\n", "blank line"),
        ("demo a\ndemo  b\n", "double space"),
        ("demo a\ndemo b", "no final newline"),
    ] {
        let current = files(text, None);
        let outcome = reconcile(&current, &current, Place::default(), &ordinary_run());
        assert!(
            outcome
                .violations
                .iter()
                .any(|found| matches!(found, Violation::Format { .. })),
            "{bad}: {:?}",
            violations(&outcome)
        );
    }
}

#[test]
fn inventory_check_without_base_inventory_checks_the_run() {
    let current = files("demo a\n", None);
    let outcome = reconcile(
        &current,
        &Files::default(),
        Place::default(),
        &ordinary_run(),
    );

    assert_only(&outcome, |found| {
        matches!(found, Violation::Unlisted { .. })
    });
}

#[test]
fn update_adds_new_tests_and_keeps_every_line() {
    let current = files("demo a quarantined=#7\ndemo gone\n", None);
    let listed = run(&[("demo", "a"), ("demo", "b"), ("demo::test/it", "c")], &[]);

    let changed = update(&current, &listed);
    assert_eq!(
        changed,
        [(
            "demo".to_owned(),
            "demo a quarantined=#7\ndemo b\ndemo gone\ndemo::test/it c\n".to_owned()
        )]
    );
}

#[test]
fn update_writes_a_file_for_a_new_crate_and_nothing_when_complete() {
    let current = files("demo a\ndemo b\n", None);
    assert_eq!(update(&current, &ordinary_run()), []);

    let mut listed = ordinary_run();
    listed.listed.push(Listed {
        package: "fresh".to_owned(),
        binary: "fresh".to_owned(),
        name: "t".to_owned(),
    });
    assert_eq!(
        update(&current, &listed),
        [("fresh".to_owned(), "fresh t\n".to_owned())]
    );
}

#[test]
fn inventory_exits_2_when_it_could_not_run_and_1_on_violations() {
    let unrun = super::could_not_run(Error::UnexpectedOutput("cargo nextest list"));
    assert!(matches!(
        unrun,
        Error::CouldNotRun {
            check: "inventory",
            ..
        }
    ));
    assert_eq!(unrun.exit_code(), 2);

    let found = super::could_not_run(Error::Rules {
        check: "inventory",
        violations: vec!["x".to_owned()],
    });
    assert_eq!(found.exit_code(), 1);
}

#[test]
fn inventory_verdict_refuses_a_run_that_compared_nothing() {
    let empty = Outcome::default();
    assert!(matches!(
        super::verdict(&empty),
        Err(Error::CouldNotRun {
            check: "inventory",
            ..
        })
    ));

    let compared = Outcome {
        compared: 1,
        ..Outcome::default()
    };
    assert!(super::verdict(&compared).is_ok());

    let found = Outcome {
        violations: vec![Violation::RemovalRecordDeleted {
            line: "x".to_owned(),
        }],
        ..Outcome::default()
    };
    assert!(matches!(super::verdict(&found), Err(Error::Rules { .. })));
}

#[test]
fn inventory_check_fails_on_quarantined_test_not_listed() {
    // The test's source is deleted; its marked line stays. nextest lists
    // ignored and filtered tests, so a quarantined test is still listed.
    let current = files("demo a\ndemo b\ndemo gone quarantined=#7\n", None);
    let outcome = reconcile(&current, &current, Place::default(), &ordinary_run());

    assert_only(
        &outcome,
        |found| matches!(found, Violation::NoSuchTest { key } if key.name == "gone"),
    );
}

#[test]
fn inventory_check_fails_on_removal_excused_by_an_old_record() {
    // `c` was removed once, recorded, re-created, and is now removed again.
    let old = "demo c #9 merged into b\n";
    let base = files("demo a\ndemo b\ndemo c\n", Some(old));
    let current = files("demo a\ndemo b\n", Some(old));
    let outcome = reconcile(&current, &base, Place::default(), &ordinary_run());

    assert_only(
        &outcome,
        |found| matches!(found, Violation::UnrecordedRemoval { name, .. } if name == "c"),
    );

    let again = files(
        "demo a\ndemo b\n",
        Some("demo c #9 merged into b\ndemo c #12 gone again\n"),
    );
    let outcome = reconcile(&again, &base, Place::default(), &ordinary_run());
    assert_eq!(violations(&outcome), [] as [String; 0]);
    assert_eq!(outcome.removed, ["demo c (#12 gone again)"]);
}

/// `demo a`, `demo b` and an ignored test of a Linux guest.
fn guest_run() -> Run {
    run(
        &[("demo", "a"), ("demo", "b"), ("demo", "g")],
        &[("demo", "a"), ("demo", "b")],
    )
}

fn linux_guest() -> Place {
    let mut place = Place::default();
    assert!(place.set_venue("linux-guest"));
    place
}

#[test]
fn inventory_check_reconciles_only_own_tier_and_venue() {
    let current = files(
        "demo a\ndemo b\ndemo g venue=linux-guest\ndemo n tier=nightly\n",
        None,
    );
    let mut run = guest_run();
    run.listed.push(Listed {
        package: "demo".to_owned(),
        binary: "demo".to_owned(),
        name: "n".to_owned(),
    });
    let outcome = reconcile(&current, &current, Place::default(), &run);
    assert_eq!(violations(&outcome), [] as [String; 0]);
    assert_eq!(outcome.compared, 2);
    let left: Vec<_> = outcome
        .left
        .iter()
        .map(|(place, count)| format!("{place}: {count}"))
        .collect();
    assert_eq!(
        left,
        [
            "tier nightly, venue hosted: 1",
            "tier pull-request, venue linux-guest: 1"
        ]
    );

    // The guest's own job leaves the others in turn.
    run.results = vec![Case {
        binary: "demo".to_owned(),
        name: "g".to_owned(),
        passed: true,
    }];
    let outcome = reconcile(&current, &current, linux_guest(), &run);
    assert_eq!(violations(&outcome), [] as [String; 0]);
    assert_eq!(outcome.compared, 1);
}

#[test]
fn inventory_check_fails_on_unknown_venue_tag() {
    let current = files("demo a\ndemo b\ndemo g venue=desk\n", None);
    let outcome = reconcile(&current, &current, Place::default(), &ordinary_run());
    assert_only(
        &outcome,
        |found| matches!(found, Violation::Format { line: 3, reason, .. } if reason.starts_with("unknown tag `venue=desk`")),
    );
}

#[test]
fn inventory_check_fails_on_unrun_venue_entry() {
    let current = files("demo a\ndemo b\ndemo g venue=linux-guest\n", None);
    let outcome = reconcile(&current, &current, linux_guest(), &guest_run());
    assert_only(
        &outcome,
        |found| matches!(found, Violation::ListedNotRun { key } if key.name == "g"),
    );
}

#[test]
fn inventory_check_fails_on_venue_entry_without_a_test_or_failed_here() {
    let current = files("demo a\ndemo b\ndemo g venue=linux-guest\n", None);
    let outcome = reconcile(&current, &current, Place::default(), &ordinary_run());
    assert_only(
        &outcome,
        |found| matches!(found, Violation::NoSuchTest { key } if key.name == "g"),
    );

    let mut failed = guest_run();
    failed.results.push(Case {
        binary: "demo".to_owned(),
        name: "g".to_owned(),
        passed: false,
    });
    let outcome = reconcile(&current, &current, Place::default(), &failed);
    assert_only(
        &outcome,
        |found| matches!(found, Violation::ListedNotRun { key } if key.name == "g"),
    );
}

#[test]
fn inventory_check_prints_an_entry_moved_to_another_venue() {
    let base = files(
        "demo a\ndemo b\ndemo g target=x86_64-unknown-linux-gnu\n",
        None,
    );
    let current = files(
        "demo a\ndemo b\ndemo g target=x86_64-unknown-linux-gnu venue=linux-guest\n",
        None,
    );
    let outcome = reconcile(&current, &base, Place::default(), &guest_run());
    assert_eq!(violations(&outcome), [] as [String; 0]);
    assert_eq!(
        outcome.moved,
        [
            "demo g on x86_64-unknown-linux-gnu, features default: from tier pull-request, \
             venue hosted to tier pull-request, venue linux-guest"
        ]
    );
}

#[test]
fn inventory_check_fails_on_a_quarantine_mark_replaced_by_a_venue_tag() {
    let base = files("demo a\ndemo b\ndemo g quarantined=#7\n", None);
    let current = files("demo a\ndemo b\ndemo g venue=linux-guest\n", None);
    let outcome = reconcile(&current, &base, Place::default(), &guest_run());
    assert_only(
        &outcome,
        |found| matches!(found, Violation::QuarantineLifted { key, issue: 7 } if key.name == "g"),
    );
}

/// A report of `cases` (name, passed) in binary `demo`.
fn shard(cases: &[(&str, bool)]) -> String {
    let cases: Vec<_> = cases
        .iter()
        .map(|(name, passed)| {
            let child = if *passed { "" } else { "<failure/>" };
            format!("<testcase name=\"{name}\">{child}</testcase>")
        })
        .collect();
    format!(
        "<testsuites><testsuite name=\"demo\">{}</testsuite></testsuites>",
        cases.concat()
    )
}

#[test]
fn inventory_check_reconciles_union_of_shards() {
    let dir = fixture::test_dir("inventory-shards").unwrap();
    let (one, two) = (dir.join("one.xml"), dir.join("two.xml"));
    let current = files("demo a\ndemo b\n", None);
    let check = |reports: &[_]| {
        let mut run = run(&[("demo", "a"), ("demo", "b")], &[]);
        run.results = super::source::read_reports(reports)?;
        Ok::<_, Error>(reconcile(&current, &current, Place::default(), &run))
    };
    fixture::write_file(&one, &shard(&[("a", true)])).unwrap();
    fixture::write_file(&two, &shard(&[("b", true)])).unwrap();
    let outcome = check(&[one.clone(), two.clone()]).unwrap();
    assert_eq!(violations(&outcome), [] as [String; 0]);
    assert_eq!(outcome.compared, 2);

    // One shard alone does not cover the other's test.
    assert_only(
        &check(std::slice::from_ref(&one)).unwrap(),
        |found| matches!(found, Violation::ListedNotRun { key } if key.name == "b"),
    );

    // A test that failed in one shard failed, whichever is read last.
    fixture::write_file(&two, &shard(&[("a", false), ("b", true)])).unwrap();
    for shards in [[&one, &two], [&two, &one]] {
        assert_only(
            &check(&shards.map(Clone::clone)).unwrap(),
            |found| matches!(found, Violation::ListedNotRun { key } if key.name == "a"),
        );
    }

    // A shard that ran nothing, or wrote no report, verified nothing.
    fixture::write_file(&two, &shard(&[])).unwrap();
    assert!(matches!(
        check(&[one.clone(), two.clone()]),
        Err(Error::CouldNotRun { .. })
    ));
    fixture::remove_dir(&dir).unwrap();
    assert!(matches!(check(&[one, two]), Err(Error::PathIo { .. })));
}

#[test]
fn inventory_default_base_says_what_to_do_without_a_remote_main() {
    let dir = fixture::test_dir("inventory-default-base").unwrap();
    fixture::git(&dir, &["init", "-q"]).unwrap();
    let base = super::source::default_base(&dir);
    fixture::remove_dir(&dir).unwrap();
    let Err(Error::CouldNotRun { reason, .. }) = base else {
        panic!("not reported as unable to run: {base:?}");
    };
    assert!(reason.contains("--base <rev>"), "{reason}");
}

#[test]
fn update_tags_a_test_listed_only_for_another_target() {
    let current = files("demo a\ndemo z target=x86_64-unknown-linux-gnu\n", None);
    let mut mac = run(&[("demo", "a"), ("demo", "z")], &[]);
    mac.target = "aarch64-apple-darwin".to_owned();
    assert_eq!(
        update(&current, &mac),
        [(
            "demo".to_owned(),
            "demo a\ndemo z target=aarch64-apple-darwin\ndemo z target=x86_64-unknown-linux-gnu\n"
                .to_owned()
        )]
    );
}

#[test]
fn inventory_self_test_reads_a_run_built_outside_its_workspace() {
    let dir = fixture::test_dir("inventory-self-test").unwrap();
    let mut output = Vec::new();
    let result = self_test::run(&dir, &mut output);
    fixture::remove_dir(&dir).unwrap();
    result.unwrap();
    let output = String::from_utf8(output).unwrap();
    assert!(
        output.contains("the empty run ended as planted"),
        "{output}"
    );
}
