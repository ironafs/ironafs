// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests for the inventory's format, its reconciliation with a run, and the
//! rules checked against the base revision's inventory.

use super::{Base, Files, Listed, Outcome, Run, Violation, parse_base, self_test, source, update};
use crate::junit::Case;
use crate::reuse_report::commit;
use crate::{Error, finding_lines, fixture};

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
        failed: false,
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

#[track_caller]
fn reconcile(current: &Files, base: &Files, run: &Run) -> Outcome {
    super::reconcile(current, &parse_base(base, "base").unwrap(), run)
}

fn violations(outcome: &Outcome) -> Vec<String> {
    finding_lines(&outcome.violations)
}

#[track_caller]
fn assert_only(outcome: &Outcome, expect: impl Fn(&Violation) -> bool) {
    assert!(
        self_test::only(outcome, expect),
        "{:?}",
        violations(outcome)
    );
}

#[test]
fn inventory_check_passes_when_inventory_matches_the_run() {
    let current = files("demo a\ndemo b\n", None);
    let outcome = reconcile(&current, &current, &ordinary_run());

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
    let outcome = reconcile(&current, &current, &run(&[("demo", "a")], &[("demo", "a")]));

    assert_only(
        &outcome,
        |found| matches!(found, Violation::NoSuchTest { key } if key.name == "b"),
    );
}

#[test]
fn inventory_check_fails_on_unlisted_test() {
    let current = files("demo a\n", None);
    let outcome = reconcile(&current, &current, &ordinary_run());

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
    let outcome = reconcile(&current, &base, &ordinary_run());

    assert_only(
        &outcome,
        |found| matches!(found, Violation::UnrecordedRemoval { binary, name } if binary == "demo" && name == "c"),
    );

    let recorded = files("demo a\ndemo b\n", Some("demo c #9 merged into b\n"));
    let outcome = reconcile(&recorded, &base, &ordinary_run());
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
    let outcome = reconcile(&current, &base, &run(&all, &all));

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
    let outcome = reconcile(&current, &base, &ordinary_run());

    assert_only(
        &outcome,
        |found| matches!(found, Violation::RemovalRecordChanged { line } if line == "demo c #9 merged"),
    );

    let edited = files(
        "demo a\ndemo b\n",
        Some("demo c #9 merged!\ndemo d #10 gone\n"),
    );
    let outcome = reconcile(&edited, &base, &ordinary_run());
    assert_only(&outcome, |found| {
        matches!(found, Violation::RemovalRecordChanged { .. })
    });
}

#[test]
fn inventory_check_fails_on_a_removal_record_not_added_at_the_end() {
    let lists = "demo a\ndemo b\n";
    let base = files(lists, Some("demo c #9 merged\ndemo d #10 gone\n"));
    for (removed, moved) in [
        // The base's two lines swapped, then a new line above and between them.
        ("demo d #10 gone\ndemo c #9 merged\n", "demo c #9 merged"),
        (
            "demo e #11 gone\ndemo c #9 merged\ndemo d #10 gone\n",
            "demo c #9 merged",
        ),
        (
            "demo c #9 merged\ndemo e #11 gone\ndemo d #10 gone\n",
            "demo d #10 gone",
        ),
    ] {
        let outcome = reconcile(&files(lists, Some(removed)), &base, &ordinary_run());
        assert_eq!(
            outcome.violations,
            [Violation::RemovalRecordChanged {
                line: moved.to_owned()
            }]
        );
    }

    let appended = files(
        lists,
        Some("demo c #9 merged\ndemo d #10 gone\ndemo e #11 gone\n"),
    );
    let outcome = reconcile(&appended, &base, &ordinary_run());
    assert_eq!(violations(&outcome), [] as [String; 0]);
}

#[test]
fn inventory_check_fails_on_malformed_removal_record() {
    for line in [
        "demo c",
        "demo c 9 reason",
        "demo c #9",
        "demo c #x reason",
        "demo c #0 reason",
        "demo c #9 ",
        "demo c #9   ",
        "demo c #9 reason ",
        "demo c #9  reason",
        "demo c #9 \u{0}",
        "demo c #9 merged\ndemo c #9 merged",
        "demo c #9 merged\ndemo c #09 merged  again",
    ] {
        let current = files("demo a\ndemo b\n", Some(&format!("{line}\n")));
        let outcome = reconcile(&current, &files("demo a\ndemo b\n", None), &ordinary_run());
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
    let outcome = reconcile(&dropped, &base, &ordinary_run());
    assert_only(
        &outcome,
        |found| matches!(found, Violation::DroppedQuarantine { key, issue: 7 } if key.name == "q"),
    );

    // The mark removed while the test still does not run.
    let unmarked = files("demo a\ndemo b\ndemo q\n", None);
    let outcome = reconcile(&unmarked, &base, &quarantined_run);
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
    let outcome = reconcile(&unmarked, &base, &running);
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
        "quarantined=#0",
    ] {
        let current = files(&format!("demo a\ndemo b\ndemo q {mark}\n"), None);
        let outcome = reconcile(
            &current,
            &files("demo a\ndemo b\ndemo q\n", None),
            &quarantined_run,
        );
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
    let outcome = reconcile(&current, &current, &ordinary_run());

    assert_only(
        &outcome,
        |found| matches!(found, Violation::NoSuchTest { key } if key.binary == "demo::gated"),
    );

    // Built and listed by nextest, but not run.
    let current = files("demo a\ndemo b\n", None);
    let skipped = run(&[("demo", "a"), ("demo", "b")], &[("demo", "a")]);
    let outcome = reconcile(&current, &current, &skipped);
    assert_only(
        &outcome,
        |found| matches!(found, Violation::ListedNotRun { key } if key.name == "b"),
    );

    // Listed under a feature set no job runs: refused as unknown.
    let current = files("demo a\ndemo b\ndemo::gated g features=extra\n", None);
    let outcome = reconcile(&current, &files("demo a\ndemo b\n", None), &ordinary_run());
    assert_only(&outcome, |found| matches!(found, Violation::Format { .. }));
}

#[test]
fn inventory_check_fails_on_listed_test_that_failed() {
    let current = files("demo a\ndemo b\n", None);
    let mut failed = ordinary_run();
    failed.results[1].passed = false;
    let outcome = reconcile(&current, &current, &failed);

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
    let outcome = reconcile(&marked, &marked, &skipped_run);
    assert_eq!(violations(&outcome), [] as [String; 0]);
    assert_eq!(
        outcome.skipped,
        ["demo q on x86_64-unknown-linux-gnu, features default (quarantined, #7)"]
    );

    // A new mark is printed by name.
    let base = files("demo a\ndemo b\ndemo q\n", None);
    let outcome = reconcile(&marked, &base, &skipped_run);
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
    let outcome = reconcile(&unmarked, &unmarked, &skipped_run);
    assert_only(
        &outcome,
        |found| matches!(found, Violation::ListedNotRun { key } if key.name == "q"),
    );
}

#[test]
fn inventory_check_compares_nothing_on_an_empty_run() {
    let current = files("", None);
    let outcome = reconcile(&current, &files("demo a\n", None), &run(&[], &[]));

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
    let outcome = reconcile(&current, &current, &mac);

    assert_eq!(violations(&outcome), [] as [String; 0]);
    assert_eq!(outcome.compared, 2);
}

#[test]
fn inventory_check_fails_on_malformed_lines() {
    let spaces = "separated by one space";
    for (text, reason) in [
        (
            "demo a\ndemo b\ndemo c\tz target=aarch64-apple-darwin\n",
            "control character",
        ),
        ("demo a\r\n", "control character"),
        ("demo::\x1b a\n", "control character"),
        ("demo b\ndemo a\n", "lines are sorted"),
        ("demo a\ndemo a\ndemo b\n", "each appears once"),
        (
            "demo a\ndemo a target=x86_64-unknown-linux-gnu\ndemo b\n",
            "is listed by two lines",
        ),
        (
            "demo a\ndemo b\ndemo c speed=slow\n",
            "unknown tag `speed=slow`",
        ),
        (
            "demo a\ndemo b\ndemo c target=riscv64gc-unknown-linux-gnu\n",
            "unknown tag `target=riscv64gc-unknown-linux-gnu`",
        ),
        (
            "demo a\ndemo b\ndemo c target=x86_64-unknown-linux-gnu target=x86_64-unknown-linux-gnu\n",
            "the tag target appears twice",
        ),
        (
            "demo a\ndemo b\nother c\n",
            "belongs in tests/inventory/other.txt",
        ),
        ("demo\ndemo a\ndemo b\n", "a line is"),
        ("\ndemo a\ndemo b\n", spaces),
        ("demo  a\ndemo b\n", spaces),
        ("demo a\ndemo b", "does not end with a newline"),
    ] {
        let current = files(text, None);
        let outcome = reconcile(&current, &files("demo a\ndemo b\n", None), &ordinary_run());
        assert!(
            outcome.violations.iter().any(
                |found| matches!(found, Violation::Format { reason: found, .. } if found.contains(reason))
            ),
            "{reason}: {:?}",
            violations(&outcome)
        );
    }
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
fn inventory_report_failure_preserves_the_verdict() {
    let run = ordinary_run();
    let current = files("demo a\ndemo b\n", None);
    let report = |outcome: &Outcome| {
        let mut full: &mut [u8] = &mut [];
        super::report("base", &run, outcome, &mut full)
    };
    let found = reconcile(&files("demo a\n", None), &current, &run);
    let error = report(&found).unwrap_err();
    assert_eq!(error.exit_code(), 1);
    assert!(
        matches!(error, Error::Rules { violations: ref lines, .. } if *lines == violations(&found)),
        "{error}"
    );

    let error = report(&reconcile(&current, &current, &run)).unwrap_err();
    assert_eq!(error.exit_code(), 1);
    assert!(matches!(
        error,
        Error::Io {
            operation: "report inventory",
            ..
        }
    ));
    assert_unverified(report(&Outcome::default()), "no inventory entry");
}

#[test]
fn inventory_self_test_exits_1_when_its_report_fails() {
    use std::io;

    // Leave a file where cleanup expects a directory, so both operations fail.
    struct BrokenReport<'a>(&'a std::path::Path);

    impl io::Write for BrokenReport<'_> {
        fn write(&mut self, _: &[u8]) -> io::Result<usize> {
            fixture::remove_dir(self.0).unwrap();
            fixture::write_file(self.0, "blocks cleanup").unwrap();
            Err(io::ErrorKind::BrokenPipe.into())
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    let executable = std::env::current_exe().unwrap();
    let scratch =
        fixture::fresh_dir(fixture::build_dir_of(&executable).unwrap(), super::CHECK).unwrap();
    let result = super::run(&super::Mode::SelfTest, &mut BrokenReport(&scratch));
    std::fs::remove_file(scratch).unwrap();
    let error = result.unwrap_err();
    assert_eq!(error.exit_code(), 1, "{error}");
    assert!(matches!(
        error,
        Error::Io {
            operation: "report inventory --self-test",
            ..
        }
    ));
}

#[test]
fn inventory_verdict_refuses_a_run_that_compared_nothing() {
    let empty = Outcome::default();
    assert_unverified(super::verdict(&empty), "no inventory entry");

    let compared = Outcome {
        compared: 1,
        ..Outcome::default()
    };
    assert!(super::verdict(&compared).is_ok());

    let found = Outcome {
        violations: vec![Violation::RemovalRecordChanged {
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
    let outcome = reconcile(&current, &current, &ordinary_run());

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
    let outcome = reconcile(&current, &base, &ordinary_run());

    assert_only(
        &outcome,
        |found| matches!(found, Violation::UnrecordedRemoval { name, .. } if name == "c"),
    );

    let again = files(
        "demo a\ndemo b\n",
        Some("demo c #9 merged into b\ndemo c #12 gone again\n"),
    );
    let outcome = reconcile(&again, &base, &ordinary_run());
    assert_eq!(violations(&outcome), [] as [String; 0]);
    assert_eq!(outcome.removed, ["demo c (#12 gone again)"]);
}

/// `demo a`, `demo b` and an ignored test that needs its job's setup.
fn guest_run() -> Run {
    run(
        &[("demo", "a"), ("demo", "b"), ("demo", "g")],
        &[("demo", "a"), ("demo", "b")],
    )
}

#[test]
fn inventory_check_reconciles_only_own_tier_and_venue() {
    let current = files("demo a\ndemo b\ndemo g venue=hosted-setup\n", None);
    let outcome = reconcile(&current, &current, &guest_run());
    assert_eq!(violations(&outcome), [] as [String; 0]);
    assert_eq!(outcome.compared, 2);
    let left: Vec<_> = outcome
        .left
        .iter()
        .map(|(place, count)| format!("{place}: {count}"))
        .collect();
    assert_eq!(left, ["tier=pull-request venue=hosted-setup: 1"]);
}

#[test]
fn inventory_check_fails_on_unknown_venue_tag() {
    // All but the first two are of the test strategy, but no job runs tests
    // there.
    for tags in [
        "venue=desk",
        "tier=hourly",
        "venue=linux-guest",
        "venue=lab",
        "tier=nightly",
        "tier=nightly venue=fixed-machine",
        "tier=weekly venue=test-cell",
        "tier=phase-gate venue=test-cell",
        "tier=phase-gate venue=linux-guest",
        "tier=phase-gate venue=windows-guest",
        "tier=phase-gate venue=macos-guest",
        "tier=phase-gate venue=private-ci",
        "tier=phase-gate venue=lab",
    ] {
        let current = files(&format!("demo a\ndemo b\ndemo g {tags}\n"), None);
        let outcome = reconcile(&current, &files("demo a\ndemo b\n", None), &ordinary_run());
        assert_only(
            &outcome,
            |found| matches!(found, Violation::Format { line: 3, reason, .. } if reason.starts_with("no job runs tests at ")),
        );
    }
}

#[test]
fn inventory_check_fails_on_a_result_nextest_does_not_list() {
    // A report that is not this run's: `c` is gone from the source.
    let current = files("demo a\ndemo b\ndemo c\n", None);
    let mut stale = ordinary_run();
    stale.results.push(Case {
        binary: "demo".to_owned(),
        name: "c".to_owned(),
        passed: true,
    });
    let outcome = reconcile(&current, &current, &stale);
    assert_only(
        &outcome,
        |found| matches!(found, Violation::NoSuchTest { key } if key.name == "c"),
    );
}

#[test]
fn inventory_check_fails_when_nextest_calls_the_run_failed() {
    let current = files("demo a\ndemo b\n", None);
    let mut failed = ordinary_run();
    failed.failed = true;
    let outcome = reconcile(&current, &current, &failed);
    assert_only(&outcome, |found| matches!(found, Violation::RunFailed));
}

#[test]
fn nextest_takes_the_check_s_profile_and_nothing_from_the_environment() {
    const MIXED: &str = "Nextest_Inventory_Test";
    if std::env::var_os(MIXED).is_none() {
        fixture::rerun_test(
            "inventory::tests::nextest_takes_the_check_s_profile_and_nothing_from_the_environment",
            |child| {
                child
                    .env(MIXED, "default")
                    .env("CARGO_BUILD_TARGET", "foreign");
            },
        );
        return;
    }
    // The runner of this test sets variables of its own.
    let set: Vec<_> = std::env::vars_os()
        .map(|(name, _)| name)
        .filter(|name| name.as_encoded_bytes().starts_with(b"NEXTEST") || name == MIXED)
        .collect();
    assert!(
        set.iter().any(|name| name != MIXED),
        "this test needs nextest as its runner"
    );
    let root = std::path::Path::new(".");
    for subcommand in ["list", "run"] {
        let target = root.join("build");
        let command = source::Cargo::Fixture {
            root,
            target: &target,
        }
        .nextest(subcommand)
        .unwrap();
        let changes: std::collections::BTreeMap<_, _> = command.get_envs().collect();
        for (name, value) in [
            ("CARGO_BUILD_TARGET", None),
            ("CARGO_BUILD_BUILD_DIR", Some(target.as_os_str())),
            ("RUSTC_WRAPPER", Some("".as_ref())),
            ("RUSTC_WORKSPACE_WRAPPER", Some("".as_ref())),
        ] {
            assert_eq!(
                changes.get(std::ffi::OsStr::new(name)),
                Some(&value),
                "{name}"
            );
        }
        let command = source::Cargo::Repository(root).nextest(subcommand).unwrap();
        for name in &set {
            assert!(
                command.get_envs().any(|change| change == (name, None)),
                "{name:?}"
            );
        }
        let arguments: Vec<_> = command.get_args().collect();
        assert!(
            arguments.windows(2).any(|pair| pair == ["--profile", "ci"]),
            "{arguments:?}"
        );
    }
}

#[test]
fn inventory_check_fails_on_venue_entry_without_a_test_or_failed_here() {
    let current = files("demo a\ndemo b\ndemo g venue=hosted-setup\n", None);
    let outcome = reconcile(&current, &current, &ordinary_run());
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
    let outcome = reconcile(&current, &current, &failed);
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
        "demo a\ndemo b\ndemo g target=x86_64-unknown-linux-gnu venue=hosted-setup\n",
        None,
    );
    let outcome = reconcile(&current, &base, &guest_run());
    assert_eq!(violations(&outcome), [] as [String; 0]);
    assert_eq!(
        outcome.moved,
        [
            "demo g on x86_64-unknown-linux-gnu, features default: from \
             tier=pull-request venue=hosted to tier=pull-request venue=hosted-setup"
        ]
    );
}

#[test]
fn inventory_check_fails_on_a_quarantine_mark_replaced_by_a_venue_tag() {
    let base = files("demo a\ndemo b\ndemo g quarantined=#7\n", None);
    let current = files("demo a\ndemo b\ndemo g venue=hosted-setup\n", None);
    let outcome = reconcile(&current, &base, &guest_run());
    assert_only(
        &outcome,
        |found| matches!(found, Violation::QuarantineLifted { key, issue: 7 } if key.name == "g"),
    );
}

#[test]
fn inventory_check_fails_on_a_quarantine_lifted_after_a_move_to_an_unchecked_place() {
    let base = files("demo a\ndemo b\ndemo g quarantined=#7\n", None);
    let moved = files(
        "demo a\ndemo b\ndemo g venue=hosted-setup quarantined=#7\n",
        None,
    );
    let lifted = files("demo a\ndemo b\ndemo g venue=hosted-setup\n", None);

    // The first change moves the entry and keeps its mark.
    let outcome = reconcile(&moved, &base, &guest_run());
    assert_eq!(violations(&outcome), [] as [String; 0]);
    assert_eq!(outcome.moved.len(), 2, "{:?}", outcome.moved);

    // The second, on top of it, drops the mark: the test still never ran.
    let outcome = reconcile(&lifted, &moved, &guest_run());
    assert_only(
        &outcome,
        |found| matches!(found, Violation::QuarantineLifted { key, issue: 7 } if key.name == "g"),
    );

    // With a passing result the mark may go.
    let mut passing = guest_run();
    passing.results.push(Case {
        binary: "demo".to_owned(),
        name: "g".to_owned(),
        passed: true,
    });
    let outcome = reconcile(&lifted, &moved, &passing);
    assert_eq!(violations(&outcome), [] as [String; 0]);
}

/// Writes each file of `present`, a name and its text, below the inventory's
/// directory of a new repository and reads the files back from the working
/// tree and from a commit.
fn read_both(test: &str, present: &[(&str, &str)]) -> (Files, Result<Base, Error>) {
    let dir = fixture::test_dir(test).unwrap();
    let root = dir.join("root");
    for (path, text) in present {
        fixture::write_file(&root.join(super::DIR).join(path), text).unwrap();
    }
    fixture::git(&root, &["init", "-q"]).unwrap();
    let base = commit(&root, None).unwrap();
    let tree = source::read_files(&root.canonicalize().unwrap());
    let committed = source::base_files(&root, &dir.join("scratch"), &base);
    fixture::remove_dir(&dir).unwrap();
    (tree.unwrap(), committed.map(|(_, files)| files))
}

#[test]
fn inventory_limits_each_working_file() {
    let root = fixture::test_dir("inventory-limit")
        .unwrap()
        .canonicalize()
        .unwrap();
    let path = root.join(super::DIR).join("demo.txt");
    let mut changed = [("demo".to_owned(), "demo a\n".to_owned())];
    source::write_files(&root, &changed).unwrap();
    changed[0].1 = "x".repeat(source::FILE_LIMIT);
    source::write_files(&root, &changed).unwrap();
    let whole = source::read_files(&root).unwrap();
    assert_eq!(whole.inventories, changed);
    changed[0].1.push('x');
    fixture::write_file(&path, &changed[0].1).unwrap();
    let long = source::read_files(&root);
    fixture::remove_dir(&root).unwrap();
    assert_unverified(long.map(|_| ()), "longer");
}

#[cfg(unix)]
#[test]
fn inventory_refuses_a_link_on_read_and_write() {
    let dir = fixture::test_dir("inventory-link").unwrap();
    let root = dir.join("root");
    let lists = root.join(super::DIR);
    let outside = dir.join("outside");
    fixture::write_file(&outside, "demo a\n").unwrap();
    std::fs::create_dir_all(&lists).unwrap();
    std::os::unix::fs::symlink(&outside, lists.join("demo.txt")).unwrap();
    let read = source::read_files(&root);
    let write = source::write_files(&root, &[("demo".to_owned(), "demo b\n".to_owned())]);
    let kept = std::fs::read_to_string(&outside).unwrap();
    fixture::remove_dir(&dir).unwrap();
    assert_eq!(kept, "demo a\n");
    for error in [read.unwrap_err(), write.unwrap_err()] {
        assert!(
            matches!(&error, Error::Rules { check: "inventory", violations }
            if violations == &["tests/inventory/demo.txt: expected a regular repository file"]),
            "{error}"
        );
    }
}

#[cfg(unix)]
#[test]
fn inventory_refuses_a_linked_directory() {
    let dir = fixture::test_dir("inventory-link-dir").unwrap();
    let root = dir.join("root");
    let lists = root.join(super::DIR);
    std::fs::create_dir_all(lists.parent().unwrap()).unwrap();
    std::os::unix::fs::symlink(&dir, &lists).unwrap();
    let read = source::read_files(&root);
    let write = source::write_files(&root, &[("demo".to_owned(), "demo a\n".to_owned())]);
    fixture::remove_dir(&dir).unwrap();
    for error in [read.unwrap_err(), write.unwrap_err()] {
        assert!(
            matches!(&error, Error::Rules { check: "inventory", violations }
            if violations == &["tests/inventory: expected a directory"]),
            "{error}"
        );
    }
}

#[cfg(unix)]
#[test]
fn inventory_base_names_the_check_that_refused_a_link() {
    let dir = fixture::test_dir("inventory-base-link").unwrap();
    let root = dir.join("root");
    let lists = root.join(super::DIR);
    std::fs::create_dir_all(&lists).unwrap();
    std::os::unix::fs::symlink("other", lists.join("demo.txt")).unwrap();
    fixture::git(&root, &["init", "-q"]).unwrap();
    let base = commit(&root, None).unwrap();
    let result = source::base_files(&root, &dir.join("scratch"), &base);
    fixture::remove_dir(&dir).unwrap();
    assert_unverified(result, "inventory found 1 violations");
}

#[test]
fn inventory_base_holds_the_files_the_working_tree_holds() {
    let (tree, base) = read_both(
        "inventory-same-files",
        &[
            ("README.md", "not a list\n"),
            ("demo.txt", "demo a\n"),
            ("other.txt", "other b\n"),
            ("removed.txt", "demo c #9 merged\n"),
            ("sub/nested.txt", "nested n\n"),
        ],
    );
    let base = base.unwrap();
    assert_eq!(
        tree.inventories,
        [("demo", "demo a\n"), ("other", "other b\n")]
            .map(|(name, text)| (name.to_owned(), text.to_owned()))
    );
    assert_eq!(tree.removed.as_deref(), Some("demo c #9 merged\n"));
    assert_eq!(base, parse_base(&tree, "tree").unwrap());
}

#[test]
fn inventory_refuses_a_base_whose_directory_holds_no_list() {
    for present in [
        &[
            ("README.md", "not a list\n"),
            ("sub/nested.txt", "nested n\n"),
        ][..],
        &[("removed.txt", "demo c #9 merged\n")],
        &[(".txt", "demo a\n")],
        &[("demo.txt", "")],
    ] {
        let (tree, base) = read_both("inventory-no-list", present);
        assert!(
            tree.inventories.iter().all(|(_, text)| text.is_empty()),
            "{present:?}: {tree:?}"
        );
        assert_unverified(base, "lists no test in tests/inventory");
    }
}

#[test]
fn inventory_refuses_a_base_with_a_blank_line() {
    let (_, base) = read_both("inventory-blank", &[("demo.txt", "\n")]);
    assert_unverified(base, "tests/inventory/demo.txt:1:");
}

#[test]
fn inventory_refuses_a_base_with_a_malformed_entry_among_good_ones() {
    let (_, base) = read_both(
        "inventory-malformed",
        &[("demo.txt", "demo a\ndemo b bad\ndemo c\n")],
    );
    assert_unverified(base, "tests/inventory/demo.txt:2:");
}

#[test]
fn inventory_refuses_a_base_with_overlapping_targets() {
    let (_, base) = read_both(
        "inventory-overlap",
        &[(
            "demo.txt",
            "demo a\ndemo a target=x86_64-unknown-linux-gnu\n",
        )],
    );
    assert_unverified(base, "tests/inventory/demo.txt:2:");
}

#[test]
fn inventory_refuses_a_base_with_a_malformed_removal_record() {
    let (_, base) = read_both(
        "inventory-bad-removal",
        &[
            ("demo.txt", "demo a\n"),
            ("removed.txt", "demo c #9 merged\ndemo d\n"),
        ],
    );
    assert_unverified(base, "tests/inventory/removed.txt:2:");
}

#[track_caller]
fn assert_unverified<T: std::fmt::Debug>(result: Result<T, Error>, expected: &str) {
    let error = result.unwrap_err();
    assert_eq!(error.exit_code(), 2);
    assert!(
        matches!(&error, Error::Unverified { check: "inventory", reasons }
            if reasons.iter().any(|reason| reason.contains(expected))),
        "{error}"
    );
}

#[test]
fn inventory_report_must_hold_a_test_and_fit_its_limit() {
    let dir = fixture::test_dir("inventory-report").unwrap();
    let path = dir.join("junit.xml");
    let report =
        "<testsuites><testsuite name=\"demo\"><testcase name=\"a\"/></testsuite></testsuites>";
    let read = |text: &str, limit| {
        fixture::write_file(&path, text).unwrap();
        source::read_report(&path, limit)
    };
    let whole = read(report, report.len());
    let long = read(report, report.len() - 1);
    let empty = read("<testsuites/>", report.len());
    fixture::remove_dir(&dir).unwrap();
    let missing = source::read_report(&path, report.len());

    assert_eq!(whole.unwrap(), ordinary_run().results[..1]);
    assert_unverified(long, "longer");
    assert_unverified(empty, "no test");
    assert!(matches!(missing, Err(Error::PathIo { .. })));
}

#[test]
fn inventory_refuses_a_target_it_keeps_no_entries_for() {
    let mut other = ordinary_run();
    assert!(super::check_target(&other).is_ok());
    other.target = "riscv64gc-unknown-linux-gnu".to_owned();
    assert_unverified(super::check_target(&other), &other.target);
}

#[test]
fn inventory_default_base_refuses_a_criss_cross_merge() {
    use crate::reuse_report::commit_with_parents;

    let dir = fixture::test_dir("inventory-criss-cross").unwrap();
    fixture::git(&dir, &["init", "-q"]).unwrap();
    let start = commit(&dir, None).unwrap();
    fixture::write_file(&dir.join("side"), "left").unwrap();
    let left = commit(&dir, Some(&start)).unwrap();
    fixture::write_file(&dir.join("side"), "right").unwrap();
    let right = commit(&dir, Some(&start)).unwrap();
    let head = commit_with_parents(&dir, [left.as_str(), right.as_str()]).unwrap();
    let main = commit_with_parents(&dir, [right.as_str(), left.as_str()]).unwrap();
    fixture::git(&dir, &["update-ref", "HEAD", &head]).unwrap();
    fixture::git(&dir, &["update-ref", "refs/heads/origin/main", &right]).unwrap();
    assert_eq!(source::default_base(&dir).unwrap(), right);
    fixture::git(&dir, &["update-ref", "refs/heads/origin/main", &main]).unwrap();
    let base = source::default_base(&dir);
    fixture::remove_dir(&dir).unwrap();
    assert_unverified(base, "--base <rev>");
}

#[test]
fn inventory_default_base_says_what_to_do_without_a_remote_main() {
    let dir = fixture::test_dir("inventory-default-base").unwrap();
    fixture::git(&dir, &["init", "-q"]).unwrap();
    let base = source::default_base(&dir);
    fixture::remove_dir(&dir).unwrap();
    assert_unverified(base, "--base <rev>");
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
    let result = self_test::cases(&dir, &mut output);
    fixture::remove_dir(&dir).unwrap();
    result.unwrap();
    let output = String::from_utf8(output).unwrap();
    assert!(
        output.contains("the empty run ended as planted"),
        "{output}"
    );
}
