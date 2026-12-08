// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Admission fixtures using real quarantine trees and handoff frames.

use std::{cell::Cell, fs, rc::Rc, time::Duration};

use ironafs_test_support::Property;

use super::*;
use crate::{
    intake::{
        Fingerprint, Origin, Role,
        frame::tests::quote,
        tests::{ORIGIN, digest, digest_bytes},
    },
    quarantine::tests::Fixture,
};
use Operation::{Add, Delete, Modify};

const ORIGIN_HANDOFF: Origin<'static> = Origin {
    role: Role::Handoff,
    ..ORIGIN
};
const OLD: &str = "old\n";
const NEW: &str = "new\n";
const TASK: &str = "job-1";

fn attempt(time: Rc<Cell<Duration>>) -> Attempt<'static> {
    Attempt::with_elapsed(&|bytes, _| Ok(digest_bytes(bytes)), time)
}

fn reviewed(data: &str) -> Reviewed<'_> {
    Reviewed {
        data,
        digest: digest(data.as_bytes()),
    }
}

fn frame(
    attempt: &Attempt<'_>,
    base: &Oid,
    diff: &str,
    entries: &[(&str, Operation)],
) -> Handoff<'static> {
    let entries = entries
        .iter()
        .map(|(path, op)| {
            let op = match op {
                Add => "add",
                Delete => "delete",
                Modify => "modify",
            };
            format!(r#"{{"path":"{path}","op":"{op}"}}"#)
        })
        .collect::<Vec<_>>()
        .join(",");
    let base = base.as_str();
    let wire = format!(
        r#"{{"version":1,"task":"{TASK}","base_tree":"{base}","diff":{},"inventory":[{entries}],"departures":[]}}"#,
        quote(diff)
    );
    attempt
        .handoff(
            ORIGIN_HANDOFF,
            ORIGIN_HANDOFF,
            (TASK, base),
            wire.as_bytes(),
            || (),
        )
        .unwrap()
}

fn approved<'a>(base: &'a Oid, paths: &'a [&'a str], revision: Digest) -> Brief<'a> {
    Brief {
        task: TASK,
        base,
        paths,
        revision: Some(revision),
    }
}

fn patch(path: &str, op: Operation, old: &str, new: &str) -> String {
    let hunk = match op {
        Add => format!("new file mode 100644\n--- /dev/null\n+++ b/{path}\n@@ -0,0 +1 @@\n+{new}"),
        Delete => {
            format!("deleted file mode 100644\n--- a/{path}\n+++ /dev/null\n@@ -1 +0,0 @@\n-{old}")
        }
        Modify => format!("--- a/{path}\n+++ b/{path}\n@@ -1 +1 @@\n-{old}+{new}"),
    };
    format!("diff --git a/{path} b/{path}\n{hunk}")
}

fn node(mode: &str, id: &Oid, name: &str) -> String {
    let kind = match mode {
        "040000" => "tree",
        "160000" => "commit",
        _ => "blob",
    };
    let oid = if mode == "160000" {
        "1111111111111111111111111111111111111111"
    } else {
        id.as_str()
    };
    format!("{mode} {kind} {oid}\t{name}\n")
}

fn tree_at(fixture: &Fixture, path: &str, id: &Oid, mode: &str) -> Oid {
    match path.rsplit_once('/') {
        Some((parent, leaf)) => tree_at(
            fixture,
            parent,
            &fixture.mktree(&node(mode, id, leaf)),
            "040000",
        ),
        None => fixture.mktree(&node(mode, id, path)),
    }
}

#[track_caller]
fn refuses(
    fixture: &Fixture,
    expected: impl FnOnce(&Refusal) -> bool,
    run: impl FnOnce() -> Result<Accepted, Refusal>,
) {
    let state = fixture.accepted();
    let result = run();
    assert_eq!(fixture.accepted(), state, "accepted tree and refs");
    let error = result.expect_err("planted input must be refused");
    assert!(expected(&error), "unexpected refusal {error:?}");
}

#[test]
fn patch_refuses_protected_old_side_after_rename() {
    let fixture = Fixture::new("admission-protected-move");
    let git = fixture.store();
    let attempt = attempt(Rc::default());
    let reviewed = reviewed("\n\nsynthetic reviewed inventory");
    let revision = policy_revision(&attempt, reviewed).unwrap();
    let old = git.hash_blob(OLD.as_bytes()).unwrap();
    let destination = "renamed.txt";
    for (source, allow) in [(".GitHub/workflows/ci.yml", false), ("old.txt", true)] {
        let base = tree_at(&fixture, source, &old, "100644");
        let diff = patch(source, Delete, OLD, "") + &patch(destination, Add, "", OLD);
        let entries = [(source, Delete), (destination, Add)];
        let handoff = frame(&attempt, &base, &diff, &entries);
        let paths = [source, destination];
        let brief = approved(&base, &paths, revision);
        let run = || admit(&attempt, &git, &brief, &handoff, Some(reviewed));
        if allow {
            let accepted = run().unwrap();
            assert_eq!(
                accepted.tree,
                tree_at(&fixture, destination, &old, "100644")
            );
            assert_eq!(
                accepted.delta,
                [
                    DeltaEntry {
                        path: source.into(),
                        op: Delete,
                        old: Some((Mode::Regular, old.clone())),
                        new: None
                    },
                    DeltaEntry {
                        path: destination.into(),
                        op: Add,
                        old: None,
                        new: Some((Mode::Regular, old.clone()))
                    },
                ]
            );
        } else {
            let index = fs::read(fixture.index()).unwrap();
            refuses(&fixture, |error| matches!(error, Refusal::Protected), run);
            assert_eq!(fs::read(fixture.index()).unwrap(), index, "before apply");
        }
    }
}

#[test]
fn patch_admits_literal_delta_and_preserves_unchanged_executable() {
    let fixture = Fixture::new("admission-allowed-delta");
    let git = fixture.store();
    let attempt = attempt(Rc::default());
    let reviewed = reviewed("\n\nsynthetic reviewed inventory");
    let old = git.hash_blob(OLD.as_bytes()).unwrap();
    let new = git.hash_blob(NEW.as_bytes()).unwrap();
    let base = fixture.mktree(
        &(node("100755", &old, "exec")
            + &node("100644", &old, "old.txt")
            + &node("100644", &old, "plain.txt")),
    );
    let diff = patch("plain.txt", Modify, OLD, NEW)
        + &patch("old.txt", Delete, OLD, "")
        + &patch(".github-old/readme", Add, "", NEW)
        + &patch("crates/xtask-helper/readme", Add, "", NEW);
    let entries = [
        (".github-old/readme", Add),
        ("crates/xtask-helper/readme", Add),
        ("old.txt", Delete),
        ("plain.txt", Modify),
    ];
    let handoff = frame(&attempt, &base, &diff, &entries);
    let revision = policy_revision(&attempt, reviewed).unwrap();
    let brief = approved(
        &base,
        &[
            ".github-old/readme",
            "crates/xtask-helper/readme",
            "old.txt",
            "plain.txt",
        ],
        revision,
    );
    let state = fixture.accepted();
    let accepted = admit(&attempt, &git, &brief, &handoff, Some(reviewed)).unwrap();
    assert_eq!(fixture.accepted(), state);
    let leaf = fixture.mktree(&node("100644", &new, "readme"));
    let crates = fixture.mktree(&node("040000", &leaf, "xtask-helper"));
    let expected = fixture.mktree(
        &(node("040000", &leaf, ".github-old")
            + &node("040000", &crates, "crates")
            + &node("100755", &old, "exec")
            + &node("100644", &new, "plain.txt")),
    );
    assert_eq!(accepted.tree, expected);
    assert_eq!(accepted.base, base);
    assert_eq!(accepted.policy, revision);
    assert_eq!(
        Fingerprint::Full(accepted.frame),
        handoff.record().1.fingerprint
    );
    assert_eq!(accepted.diff, handoff.diff().1);
    assert_eq!(accepted.delta.len(), 4);
    assert_eq!(
        accepted.delta.last().unwrap(),
        &DeltaEntry {
            path: "plain.txt".into(),
            op: Modify,
            old: Some((Mode::Regular, old)),
            new: Some((Mode::Regular, new))
        }
    );
}

#[test]
fn patch_refuses_denials_and_protected_copy_sources() {
    let fixture = Fixture::new("admission-denials");
    let git = fixture.store();
    let attempt = attempt(Rc::default());
    let reviewed = reviewed("tools/runner\n\nsynthetic reviewed inventory");
    let revision = policy_revision(&attempt, reviewed).unwrap();
    let blob = git.hash_blob(OLD.as_bytes()).unwrap();
    let empty = fixture.mktree("");
    for path in [
        "crates/XTASK/src/lib.rs",
        "src/.CoNfIg/settings",
        "src/Makefile",
        "src/action.yml",
        "docs/workflow.md",
        "LICENSES/text",
    ] {
        let handoff = frame(&attempt, &empty, &patch(path, Add, "", OLD), &[(path, Add)]);
        let paths = [path];
        let brief = approved(&empty, &paths, revision);
        refuses(
            &fixture,
            |error| matches!(error, Refusal::Protected),
            || admit(&attempt, &git, &brief, &handoff, Some(reviewed)),
        );
    }
    let base = tree_at(&fixture, "tools/runner", &blob, "100644");
    for (path, op) in [("tools", Add), ("tools/runner", Delete)] {
        let handoff = frame(&attempt, &base, &patch(path, op, OLD, NEW), &[(path, op)]);
        let paths = [path];
        let brief = approved(&base, &paths, revision);
        refuses(
            &fixture,
            |error| matches!(error, Refusal::Protected),
            || admit(&attempt, &git, &brief, &handoff, Some(reviewed)),
        );
    }
    let other = git.hash_blob(NEW.as_bytes()).unwrap();
    let base = fixture.mktree(&(node("100644", &blob, "AI.md") + &node("100644", &other, "other")));
    for (path, op) in [("added", Add), ("other", Modify)] {
        let handoff = frame(&attempt, &base, &patch(path, op, NEW, OLD), &[(path, op)]);
        let paths = [path];
        let brief = approved(&base, &paths, revision);
        refuses(
            &fixture,
            |error| matches!(error, Refusal::Copy),
            || admit(&attempt, &git, &brief, &handoff, Some(reviewed)),
        );
    }
}

#[test]
fn patch_refuses_mismatched_policy_brief_and_expired_attempt() {
    let fixture = Fixture::new("admission-pins");
    let git = fixture.store();
    let time = Rc::new(Cell::new(Duration::from_secs(119)));
    let attempt = attempt(Rc::clone(&time));
    let review = reviewed("\n\nsynthetic reviewed inventory");
    let revision = policy_revision(&attempt, review).unwrap();
    let base = fixture.mktree("");
    let diff = patch("notes", Add, "", NEW);
    let handoff = frame(&attempt, &base, &diff, &[("notes", Add)]);
    let brief = approved(&base, &["notes"], revision);
    let substitute = "\n\nsubstituted reviewed inventory";
    for (pin, review, matches_reason) in [
        (Some(revision), None, "unresolved"),
        (Some(revision), Some(reviewed("")), "syntax"),
        (None, Some(review), "revision"),
        (Some(digest(b"other")), Some(review), "revision"),
        (Some(revision), Some(reviewed(substitute)), "revision"),
        (
            Some(revision),
            Some(Reviewed {
                data: substitute,
                ..review
            }),
            "digest",
        ),
    ] {
        let request = Brief {
            revision: pin,
            ..brief
        };
        refuses(
            &fixture,
            |error| {
                matches!(
                    (matches_reason, error),
                    ("unresolved", Refusal::Unresolved)
                        | ("revision", Refusal::Revision)
                        | ("syntax", Refusal::ClosureData)
                        | ("digest", Refusal::ClosureDigest)
                )
            },
            || admit(&attempt, &git, &request, &handoff, review),
        );
    }
    for (request, outside) in [
        (
            Brief {
                paths: &["Notes"],
                ..brief
            },
            true,
        ),
        (
            Brief {
                task: "other",
                ..brief
            },
            false,
        ),
    ] {
        refuses(
            &fixture,
            |error| {
                matches!(
                    (outside, error),
                    (true, Refusal::Scope) | (false, Refusal::Identity)
                )
            },
            || admit(&attempt, &git, &request, &handoff, Some(review)),
        );
    }
    refuses(
        &fixture,
        |error| matches!(error, Refusal::Deadline),
        || {
            admit_with(
                &attempt,
                &git,
                &brief,
                &handoff,
                Some(review),
                |git, patch| {
                    time.set(Duration::from_secs(120));
                    let refused = git.apply_patch(patch);
                    assert!(matches!(&refused, Err(Error::Rules { violations, .. })
                    if violations == &["git operation exceeded its wall time limit"]));
                    refused
                },
            )
        },
    );
    refuses(
        &fixture,
        |error| matches!(error, Refusal::Deadline),
        || admit(&attempt, &git, &brief, &handoff, Some(review)),
    );
}

#[test]
fn patch_refuses_base_modes_and_tree_aliases() {
    let fixture = Fixture::new("admission-trees");
    let git = fixture.store();
    let attempt = attempt(Rc::default());
    let review = reviewed("\n\nsynthetic reviewed inventory");
    let revision = policy_revision(&attempt, review).unwrap();
    let old = git.hash_blob(OLD.as_bytes()).unwrap();
    let diff = patch("notes", Add, "", NEW);
    for mode in ["120000", "160000"] {
        let base = fixture.mktree(&node(mode, &old, "untouched"));
        let handoff = frame(&attempt, &base, &diff, &[("notes", Add)]);
        let brief = approved(&base, &["notes"], revision);
        refuses(
            &fixture,
            |error| matches!(error, Refusal::TreeMode),
            || admit(&attempt, &git, &brief, &handoff, Some(review)),
        );
    }
    let base = tree_at(&fixture, "exec", &old, "100755");
    let handoff = frame(
        &attempt,
        &base,
        &patch("exec", Modify, OLD, NEW),
        &[("exec", Modify)],
    );
    let brief = approved(&base, &["exec"], revision);
    refuses(
        &fixture,
        |error| matches!(error, Refusal::Executable),
        || admit(&attempt, &git, &brief, &handoff, Some(review)),
    );
    for invalid in ["€", "con/sub", "dir./sub", "-x/sub"] {
        let base = tree_at(&fixture, invalid, &old, "100644");
        let handoff = frame(&attempt, &base, &diff, &[("notes", Add)]);
        let brief = approved(&base, &["notes"], revision);
        refuses(
            &fixture,
            |error| matches!(error, Refusal::TreePath),
            || admit(&attempt, &git, &brief, &handoff, Some(review)),
        );
    }
    let base = tree_at(&fixture, "Name", &old, "100644");
    let rename = patch("Name", Delete, OLD, "") + &patch("name", Add, "", OLD);
    let handoff = frame(&attempt, &base, &rename, &[("Name", Delete), ("name", Add)]);
    let brief = approved(&base, &["Name", "name"], revision);
    refuses(
        &fixture,
        |error| matches!(error, Refusal::Alias),
        || admit(&attempt, &git, &brief, &handoff, Some(review)),
    );
}

#[test]
fn patch_refuses_divergent_result() {
    let fixture = Fixture::new("admission-result");
    let git = fixture.store();
    let attempt = attempt(Rc::default());
    let review = reviewed("\n\nsynthetic reviewed inventory");
    let revision = policy_revision(&attempt, review).unwrap();
    let old = git.hash_blob(OLD.as_bytes()).unwrap();
    let new = git.hash_blob(NEW.as_bytes()).unwrap();
    let diff = patch("notes", Add, "", NEW);
    let base = fixture.mktree("");
    let handoff = frame(&attempt, &base, &diff, &[("notes", Add)]);
    let brief = approved(&base, &["notes"], revision);
    for (result, reason) in [
        (tree_at(&fixture, "notes", &old, "100644"), "delta"),
        (tree_at(&fixture, "notes", &new, "100755"), "executable"),
        (
            fixture.mktree(&(node("100644", &new, "notes") + &node("120000", &old, "extra"))),
            "mode",
        ),
        (
            fixture.mktree(&(node("100644", &new, "notes") + &node("160000", &old, "extra"))),
            "mode",
        ),
        (
            fixture.mktree(&(node("100644", &new, "notes") + &node("100644", &old, "extra"))),
            "scope",
        ),
    ] {
        refuses(
            &fixture,
            |error| {
                matches!(
                    (reason, error),
                    ("delta", Refusal::Delta)
                        | ("mode", Refusal::TreeMode)
                        | ("executable", Refusal::Executable)
                        | ("scope", Refusal::Scope)
                )
            },
            || {
                admit_with(&attempt, &git, &brief, &handoff, Some(review), |_, _| {
                    Ok(result)
                })
            },
        );
    }
}

#[test]
fn policy_matches_whole_folded_components() {
    let attempt = attempt(Rc::default());
    let policy = Policy::load(
        &attempt,
        Some(reviewed("tools/runner\n\nsynthetic reviewed inventory")),
    )
    .unwrap();
    Property::new("protected components fold and reject prefix lookalikes").check(
        |source| (source.usize_in(0..=999), source.usize_in(0..=1) == 0),
        |(n, upper)| {
            let component = if *upper { "AgEnTs.MD" } else { "agents.md" };
            assert!(policy.denies(&format!("src-{n}/{component}/child")));
            assert!(!policy.denies(&format!("src-{n}/{component}-old/child")));
            assert!(policy.denies(&format!(".GitHub/item-{n}")));
            assert!(!policy.denies(&format!(".GitHub-old/item-{n}")));
            assert!(policy.denies("TOOLS/runner"));
            assert!(!policy.denies("TOOLS/runner/child"));
        },
    );
}
