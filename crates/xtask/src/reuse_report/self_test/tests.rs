// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Regression checks for the planted repository and candidate assertions.

use super::requirement::{self, Group};
use super::{Fixture, commit, fixture, report, synthetic};

#[test]
fn report_reads_sha256_commits_and_blobs() {
    let dir = fixture::test_dir("reuse-sha256").unwrap();
    let mut workspace = Fixture::default();
    workspace.add_crate("alpha", &[]);
    workspace.file("alpha", "src/lib.rs", Some("fn first() {}"));
    let manifest = workspace.write(&dir).unwrap();
    let root = manifest.parent().unwrap();
    fixture::git(root, &["init", "-q", "--object-format=sha256"]).unwrap();
    let base = commit(root, None).unwrap();
    assert_eq!(base.len(), 64);
    fixture::write_file(&root.join(super::LIB), "fn first() {} fn second() {}").unwrap();
    let head = commit(root, Some(&base)).unwrap();
    let result = report(root, &dir.join("snapshots"), &base, Some(&head));
    fixture::remove_dir(&dir).unwrap();
    let text = result.unwrap();
    assert!(text.starts_with(&format!("# {base}..{head}\n")));
    assert!(text.contains("added\tcrates/alpha/src/lib.rs:1 - second\tfn\t"));
}

#[test]
fn synthetic_rejects_a_name_only_score_for_the_equal_static() {
    // Only the RATE pair is present. Both runs lack the same unrelated rows.
    let check = |score| {
        let mut failures = Vec::new();
        synthetic(
            &format!(
                "added\tcrates/alpha/src/new.rs:10 - RATE\tstatic\t0..23\tfloor=40 cap=5 cut=0\n\
                 \x20\x20{score}\tcrates/alpha/src/lib.rs:10 - RATE\tstatic\t0..23\n"
            ),
            &mut failures,
        );
        failures
            .into_iter()
            .filter(|s| s.contains("RATE"))
            .collect::<Vec<_>>()
    };
    assert_eq!(check(100), Vec::<String>::new());
    assert_eq!(
        check(40),
        ["crates/alpha/src/new.rs:10 - RATE expected score 100 for equal name and value"],
        "name-only RATE match was accepted"
    );
}

/// Runs one group of planted verdict cases in a directory of its own.
#[track_caller]
fn check_group(group: Group, cases: &[&str]) {
    let dir = fixture::test_dir(&format!("reuse-verdicts-{group:?}")).unwrap();
    let mut failures = Vec::new();
    let result = requirement::run(group, &dir, &mut failures);
    fixture::remove_dir(&dir).unwrap();
    let checked = result.unwrap();
    assert_eq!(checked, cases.iter().copied().map(str::to_owned).collect());
    assert_eq!(failures, Vec::<String>::new());
}

/// Makes a test for each group and lists the same groups and cases for
/// `verdict_groups_hold_every_case_once`, so no group lacks a test.
macro_rules! verdict_groups {
    ($($test:ident: $group:ident = $cases:expr;)+) => {
        const VERDICT_GROUPS: &[(Group, &[&str])] = &[$((Group::$group, &$cases)),+];
        $(
            #[test]
            fn $test() {
                check_group(Group::$group, &$cases);
            }
        )+
    };
}

verdict_groups! {
    ranges_ask_for_verdicts_on_definitions_only: Ranges = [
        "no record",
        "only removals",
        "no scoped path",
        "only excluded paths",
        "only manual",
        "missing manual path",
        "fuzz constant",
    ];
    an_edited_item_keeps_its_origin: Edits = [
        "substituted origin",
        "edit beside unchanged item",
    ];
    doctored_reports_are_refused: Reports = [
        "detached top",
        "dropped top",
        "swapped tops",
        "malformed score",
        "omitted site",
        "same-count substitution",
        "wrong range",
        "malformed row",
        "excluded path",
    ];
    records_without_a_valid_section_are_refused: Sections = [
        "no section",
        "abbreviated commit",
        "duplicate commit",
        "fenced example",
        "section boundary",
        "unrelated commit",
    ];
    records_without_exact_verdicts_are_refused: Verdicts = [
        "raw report rows",
        "whole pasted report",
        "same name and line",
        "unknown site",
        "duplicate verdict",
        "unknown label",
        "empty explanation",
    ];
    records_must_be_current_at_the_head: Commits = [
        "complete section from head",
        "advanced base",
        "changed merge base",
        "ancestor then record edits",
        "ignore backfill",
        "stale code",
        "stale configuration",
        "two records",
        "second record stale",
    ];
    a_new_verdict_is_refused_from_the_threshold_up: Scores = [
        "lowered score",
        "below threshold",
        "at threshold",
        "above threshold",
        "test constant",
        "sibling methods",
    ];
    other_labels_are_accepted_at_the_threshold: Labels = [
        "reuses",
        "extends",
        "departure",
        "finding",
    ];
}

#[test]
fn verdict_groups_hold_every_case_once() {
    let mut expected = [
        "no record",
        "only removals",
        "no scoped path",
        "only excluded paths",
        "only manual",
        "missing manual path",
        "fuzz constant",
        "substituted origin",
        "edit beside unchanged item",
        "detached top",
        "dropped top",
        "swapped tops",
        "malformed score",
        "lowered score",
        "omitted site",
        "same-count substitution",
        "wrong range",
        "malformed row",
        "excluded path",
        "no section",
        "abbreviated commit",
        "raw report rows",
        "whole pasted report",
        "same name and line",
        "unknown site",
        "duplicate verdict",
        "duplicate commit",
        "unknown label",
        "empty explanation",
        "fenced example",
        "section boundary",
        "unrelated commit",
        "complete section from head",
        "advanced base",
        "changed merge base",
        "ancestor then record edits",
        "ignore backfill",
        "stale code",
        "stale configuration",
        "two records",
        "second record stale",
        "below threshold",
        "at threshold",
        "above threshold",
        "test constant",
        "sibling methods",
        "reuses",
        "extends",
        "departure",
        "finding",
    ];
    let groups: Vec<_> = VERDICT_GROUPS.iter().map(|&(group, _)| group).collect();
    assert_eq!(groups, requirement::GROUPS);
    let mut cases: Vec<_> = VERDICT_GROUPS
        .iter()
        .flat_map(|&(_, cases)| cases)
        .copied()
        .collect();
    cases.sort_unstable();
    expected.sort_unstable();
    assert_eq!(cases, expected);
}

#[test]
fn worktree_reports_strong_matches_and_unchanged_callers() {
    let dir = fixture::test_dir("reuse-worktree").unwrap();
    let mut failures = Vec::new();
    let result = super::planted(&dir, &mut failures);
    fixture::remove_dir(&dir).unwrap();
    result.unwrap();
    assert_eq!(failures, Vec::<String>::new());
}
