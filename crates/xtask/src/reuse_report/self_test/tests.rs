// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Regression checks for the planted repository and candidate assertions.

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

#[test]
fn reuse_report_plants_enforce_verdicts() {
    let dir = fixture::test_dir("reuse-verdicts").unwrap();
    let mut failures = Vec::new();
    let result = super::requirement::run(&dir, &mut failures);
    fixture::remove_dir(&dir).unwrap();
    let checked = result.unwrap();
    let expected = [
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
    assert_eq!(checked, expected.into_iter().map(str::to_owned).collect());
    assert_eq!(failures, Vec::<String>::new());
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
