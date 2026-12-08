// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Synthetic object fixtures and independent text patch cases.

mod fuzz_invariants;

use std::fmt::Write as _;
use std::fs;

use ironafs_test_support::Property;

use super::*;
use crate::intake::frame::Entry;
use crate::intake::{
    Clock,
    frame::Operation::{Add, Delete, Modify},
};
use crate::quarantine::tests::Fixture;

const MODIFY: &str = "diff --git a/public.txt b/public.txt\n--- a/public.txt\n+++ b/public.txt\n@@ -1 +1 @@\n-public fixture\n+new\n";
fn test_clock() -> Clock {
    Clock::Elapsed(std::rc::Rc::default())
}

const MARKER: &str = "\\ No newline at end of file\n";

fn entry(path: &str, op: Operation) -> Entry {
    Entry {
        path: path.into(),
        op,
    }
}

fn addition(path: &str, body: &str, range: &str) -> String {
    format!(
        "diff --git a/{path} b/{path}\nnew file mode 100644\n--- /dev/null\n+++ b/{path}\n@@ -0,0 +{range} @@\n{body}"
    )
}

fn deletion(path: &str) -> String {
    format!(
        "diff --git a/{path} b/{path}\ndeleted file mode 100644\n--- a/{path}\n+++ /dev/null\n@@ -1 +0,0 @@\n-public fixture\n"
    )
}

#[track_caller]
fn refuses<T: std::fmt::Debug, E: std::fmt::Debug>(
    fixture: &Fixture,
    expected: impl FnOnce(&E) -> bool,
    run: impl FnOnce() -> Result<T, E>,
) {
    let accepted = fixture.accepted();
    let index = fs::read(fixture.index()).unwrap();
    let result = run();
    assert_eq!(fixture.accepted(), accepted, "accepted tree and refs");
    assert_eq!(fs::read(fixture.index()).unwrap(), index, "scratch index");
    let error = result.expect_err("planted input must be refused");
    assert!(expected(&error), "unexpected refusal {error:?}");
}

#[track_caller]
fn grammar(fixture: &Fixture, diff: &str, entries: &[Entry], why: &'static str) {
    refuses(
        fixture,
        |error| matches!(error, GrammarRefusal::Grammar(reason) if *reason == why),
        || Patch::parse(diff.as_bytes(), entries),
    );
}

#[test]
fn patch_refuses_protected_old_side_after_rename() {
    let fixture = Fixture::new("patch-old-side");
    let old = ".github/workflows/ci.yml";
    let new = "notes.yml";
    let diff = format!(
        "diff --git a/{old} b/{new}\nsimilarity index 100%\nrename from {old}\nrename to {new}\n"
    );
    grammar(&fixture, &diff, &[entry(new, Add)], "rename or copy");
    let diff = format!(
        "diff --git a/{new} b/{new}\nsimilarity index 100%\ncopy from {old}\ncopy to {new}\n"
    );
    grammar(&fixture, &diff, &[entry(new, Add)], "rename or copy");
    let hidden = format!("--- a/{old}\n+++ b/{old}\n@@ -1 +1 @@\n-before\n+after\n");
    grammar(
        &fixture,
        &format!("{MODIFY}{hidden}"),
        &[entry("public.txt", Modify)],
        "section start",
    );
}

#[test]
fn patch_reconstructs_add_modify_delete_and_unprotected_move() {
    let fixture = Fixture::new("patch-reconstruction");
    let git = fixture.store();
    let base = git.hash_blob(b"public fixture\n").unwrap();
    let tree = fixture.mktree(&format!(
        "100644 blob {0}\told.txt\n100644 blob {0}\tpublic.txt\n",
        base.as_str()
    ));
    let base_entries = git.tree_entries(&tree, 4096).unwrap();
    let fresh = git.hash_blob(b"new\n").unwrap();
    let zero = "0".repeat(40);
    let add = addition("moved.txt", "+public fixture\n", "1").replace(
        "--- /dev/null",
        &format!("index {zero}..{}\n--- /dev/null", base.as_str()),
    );
    let change = MODIFY.replace(
        "--- a/public.txt",
        &format!(
            "index {}..{} 100644\n--- a/public.txt",
            base.as_str(),
            fresh.as_str()
        ),
    );
    let delete = deletion("old.txt").replace(
        "--- a/old.txt",
        &format!("index {}..{zero}\n--- a/old.txt", base.as_str()),
    );
    let diff = format!("{delete}{add}{change}");
    let entries = [
        entry("moved.txt", Add),
        entry("old.txt", Delete),
        entry("public.txt", Modify),
    ];
    let patch = Patch::parse(diff.as_bytes(), &entries).unwrap();
    assert_eq!(patch.diff, diff.as_bytes());
    let changes = patch
        .reconstruct(&git, &test_clock(), |path| {
            base_entries
                .iter()
                .find(|entry| entry.path == path.as_bytes())
                .map(|entry| (entry.mode, &entry.id))
        })
        .unwrap();
    let [added, deleted, modified] = changes.changes() else {
        panic!("expected exactly three changed paths")
    };
    assert_eq!(
        (added.path, added.op, added.old.as_ref()),
        ("moved.txt", Add, None)
    );
    assert_eq!(
        added.new.as_ref().unwrap(),
        &(base.clone(), b"public fixture\n".to_vec())
    );
    assert_eq!(
        (
            deleted.path,
            deleted.op,
            deleted.old.as_ref(),
            deleted.new.as_ref()
        ),
        ("old.txt", Delete, Some(&base), None)
    );
    assert_eq!(
        (modified.path, modified.op, modified.old.as_ref()),
        ("public.txt", Modify, Some(&base))
    );
    assert_eq!(modified.new.as_ref().unwrap(), &(fresh, b"new\n".to_vec()));
}

#[test]
fn patch_grammar_refuses_every_unconsumed_line_and_wrong_shape() {
    let fixture = Fixture::new("patch-grammar");
    let entries = [entry("public.txt", Modify)];
    assert_eq!(
        Patch::parse(MODIFY.as_bytes(), &entries).unwrap().diff,
        MODIFY.as_bytes()
    );
    for (diff, reason) in [
        (format!("preamble\n{MODIFY}"), "section start"),
        (format!("{MODIFY}trailing\n"), "section start"),
        (
            format!("{MODIFY}junk\n{}", addition("more.txt", "+one\n", "1")),
            "section start",
        ),
        (format!("{MODIFY}{MODIFY}"), "duplicate section"),
        (
            format!("{MODIFY}{}", MODIFY.split_once('\n').unwrap().1),
            "section start",
        ),
        (MODIFY.trim_end_matches('\n').into(), "final lf"),
        (
            MODIFY.replace("--- a/public.txt\n", "--- a/public.txt\tdate\n"),
            "section headers",
        ),
        (
            MODIFY.replace("--- a/public.txt\n", "GIT binary patch\n"),
            "section headers",
        ),
        (
            MODIFY.replace("--- a/public.txt\n", "old mode 100644\nnew mode 100755\n"),
            "section headers",
        ),
        (
            addition("public.txt", "+new\n", "1").replace("100644", "100755"),
            "section headers",
        ),
        (MODIFY.replace("@@ -1 +1 @@", "@@ -1,1 +1 @@"), "hunk range"),
        (MODIFY.replace("@@ -1 +1 @@", "@@ -01 +1 @@"), "hunk range"),
        (MODIFY.replace("@@ -1 +1 @@", "@@ -0 +1 @@"), "hunk range"),
        (
            MODIFY.replace("@@ -1 +1 @@", "@@ -1 +2 @@"),
            "hunk coordinates",
        ),
        (MODIFY.replace("@@ -1 +1 @@", "@@ -1,2 +1 @@"), "hunk body"),
        (MODIFY.replace("@@ -1 +1 @@", "@@ -1 +1 @@ "), "hunk header"),
        (
            MODIFY.replace("-public fixture\n+new\n", " public fixture\n"),
            "empty hunk",
        ),
        (MODIFY.replace("+new", "+new\x7f"), "diff characters"),
        (MODIFY.replace("+new", "+new\u{202e}"), "diff characters"),
        (MODIFY.replace("+new", "+new\u{2028}"), "diff characters"),
        (MODIFY.replace("+new", "+new\u{2029}"), "diff characters"),
        (
            MODIFY
                .replace("a/public.txt", "a/con/sub")
                .replace("b/public.txt", "b/con/sub"),
            "section path",
        ),
        (
            MODIFY.replace(
                "--- a/public.txt",
                &format!(
                    "index {}..{} 100644\n--- a/public.txt",
                    "0".repeat(40),
                    "1".repeat(40)
                ),
            ),
            "index line",
        ),
    ] {
        grammar(&fixture, &diff, &entries, reason);
    }
    let header = MODIFY.split_once("@@").unwrap().0;
    for hunks in [
        format!("@@ -1,2 +1,2 @@\n-old\n+new\n{MARKER} end\n"),
        format!(
            "@@ -1,2 +1,2 @@\n end\n-old\n{MARKER}+new\n@@ -3,2 +3,2 @@\n-other\n+changed\n end\n"
        ),
        format!("@@ -1 +1 @@\n-old\n+\n{MARKER}"),
    ] {
        grammar(
            &fixture,
            &format!("{header}{hunks}"),
            &entries,
            "newline marker",
        );
    }

    for entries in [
        vec![entry("public.txt", Delete)],
        vec![entry("other.txt", Modify)],
    ] {
        refuses(
            &fixture,
            |error| matches!(error, GrammarRefusal::Inventory),
            || Patch::parse(MODIFY.as_bytes(), &entries),
        );
    }
}

#[test]
fn patch_accepts_exact_diff_byte_line_and_hunk_caps() {
    let fixture = Fixture::new("patch-caps");
    let entries = [entry("public.txt", Add)];
    // Five header lines and 32,763 body lines.
    let at_lines = addition("public.txt", &"+\n".repeat(32_763), "1,32763");
    let more_lines = addition("public.txt", &"+\n".repeat(32_764), "1,32764");
    // 63 maximum-length body lines leave one shorter line.
    let mut body = format!("+{}\n", "x".repeat(8191)).repeat(63);
    let header = addition("public.txt", "", "1,64");
    let tail = 512 * 1024 - header.len() - body.len() - 2;
    writeln!(body, "+{}", "x".repeat(tail)).unwrap();
    let at_bytes = header + &body;
    let more_bytes = at_bytes.replacen("+x", "+é", 1);
    assert_eq!(at_bytes.len(), 512 * 1024);
    assert_eq!(more_bytes.len(), at_bytes.len() + 1);

    for (at, over, reason) in [
        (at_lines, more_lines, "diff lines"),
        (at_bytes, more_bytes, "diff bytes"),
    ] {
        assert_eq!(
            Patch::parse(at.as_bytes(), &entries).unwrap().diff,
            at.as_bytes()
        );
        grammar(&fixture, &over, &entries, reason);
    }
    let entries = [entry("public.txt", Modify)];
    let at_hunks = (0..1024).fold(
        "diff --git a/public.txt b/public.txt\n--- a/public.txt\n+++ b/public.txt\n".into(),
        |mut diff: String, index| {
            let start = index * 3 + 1;
            writeln!(diff, "@@ -{start},3 +{start},3 @@\n x\n-a\n+b\n z").unwrap();
            diff
        },
    );
    assert_eq!(
        Patch::parse(at_hunks.as_bytes(), &entries).unwrap().diff,
        at_hunks.as_bytes()
    );
    grammar(
        &fixture,
        &(at_hunks + "@@ -3073,3 +3073,3 @@\n x\n-a\n+b\n z\n"),
        &entries,
        "diff hunks",
    );
}

#[test]
fn patch_reconstructs_exact_final_newline_and_untouched_bytes() {
    let fixture = Fixture::new("patch-newline");
    let git = fixture.store();
    let entries = [entry("public.txt", Modify)];
    let header = MODIFY.split_once("@@").unwrap().0;
    for (old, hunk, expected) in [
        (
            "head\n\nold\nend\ntail",
            "@@ -2,3 +2,4 @@ label\n \n-old\n+new\n+more\n end\n".into(),
            "head\n\nnew\nmore\nend\ntail",
        ),
        (
            "old\nlast",
            format!("@@ -1,2 +1,2 @@\n-old\n+new\n last\n{MARKER}"),
            "new\nlast",
        ),
        ("old", format!("@@ -1 +1 @@\n-old\n{MARKER}+new\n"), "new\n"),
        ("old\n", format!("@@ -1 +1 @@\n-old\n+new\n{MARKER}"), "new"),
    ] {
        let base = git.hash_blob(old.as_bytes()).unwrap();
        let diff = format!("{header}{hunk}");
        let patch = Patch::parse(diff.as_bytes(), &entries).unwrap();
        let changes = patch
            .reconstruct(&git, &test_clock(), |_| Some((Mode::Regular, &base)))
            .unwrap();
        assert_eq!(
            changes.changes()[0].new.as_ref().unwrap().1,
            expected.as_bytes()
        );
    }
    let add = addition("public.txt", &format!("+new\n{MARKER}"), "1");
    let patch = Patch::parse(add.as_bytes(), &[entry("public.txt", Add)]).unwrap();
    assert_eq!(
        patch
            .reconstruct(&git, &test_clock(), |_| None)
            .unwrap()
            .changes()[0]
            .new
            .as_ref()
            .unwrap()
            .1,
        b"new"
    );
    let delete = deletion("public.txt") + MARKER;
    let base = git.hash_blob(b"public fixture").unwrap();
    let patch = Patch::parse(delete.as_bytes(), &[entry("public.txt", Delete)]).unwrap();
    assert!(
        patch
            .reconstruct(&git, &test_clock(), |_| Some((Mode::Regular, &base)))
            .unwrap()
            .changes()[0]
            .new
            .is_none()
    );
}

#[test]
fn patch_refuses_bad_base_bytes_modes_sizes_and_context() {
    let fixture = Fixture::new("patch-base");
    let git = fixture.store();
    let entries = [entry("public.txt", Modify)];
    let header = MODIFY.split_once("@@").unwrap().0;
    let patch = Patch::parse(MODIFY.as_bytes(), &entries).unwrap();
    refuses(
        &fixture,
        |error| matches!(error, Refusal::BaseEntry),
        || patch.reconstruct(&git, &test_clock(), |_| None),
    );
    let absent = Oid::parse(&"1".repeat(40)).unwrap();
    let present = git.hash_blob(b"public fixture\n").unwrap();
    refuses(
        &fixture,
        |error| matches!(error, Refusal::Quarantine(Error::Rules { violations, .. }) if violations == &["object is missing"]),
        || patch.reconstruct(&git, &test_clock(), |_| Some((Mode::Regular, &absent))),
    );
    for mode in [
        Mode::Executable,
        Mode::Symlink,
        Mode::Directory,
        Mode::Gitlink,
    ] {
        refuses(
            &fixture,
            |error| matches!(error, Refusal::BaseEntry),
            || patch.reconstruct(&git, &test_clock(), |_| Some((mode, &present))),
        );
    }
    let oversized = git.hash_blob(&vec![b'x'; 512 * 1024 + 1]).unwrap();
    refuses(
        &fixture,
        |error| matches!(error, Refusal::BlobLimit),
        || patch.reconstruct(&git, &test_clock(), |_| Some((Mode::Regular, &oversized))),
    );
    for suffix in [
        b"\x7f".as_slice(),
        "\u{202e}".as_bytes(),
        "\u{2029}".as_bytes(),
        b"\xff",
    ] {
        let base = git
            .hash_blob(&[b"public fixture\n", suffix].concat())
            .unwrap();
        refuses(
            &fixture,
            |error| matches!(error, Refusal::BlobText),
            || patch.reconstruct(&git, &test_clock(), |_| Some((Mode::Regular, &base))),
        );
    }

    for (base, hunk) in [
        (
            "public fixture\nextra\n",
            "@@ -1 +1 @@\n-public fixture\n+new\n".into(),
        ),
        ("other\n", "@@ -1 +1 @@\n-public fixture\n+new\n".into()),
        ("old\n", format!("@@ -1 +1 @@\n-old\n{MARKER}+new\n")),
        ("old", "@@ -1 +1 @@\n-old\n+new\n".into()),
        (
            "old\nend\ntail\n",
            format!("@@ -1,2 +1,2 @@\n-old\n+new\n end\n{MARKER}"),
        ),
    ] {
        let diff = format!("{header}{hunk}");
        let patch = Patch::parse(diff.as_bytes(), &entries).unwrap();
        let base = git.hash_blob(base.as_bytes()).unwrap();
        refuses(
            &fixture,
            |error| matches!(error, Refusal::Hunk),
            || patch.reconstruct(&git, &test_clock(), |_| Some((Mode::Regular, &base))),
        );
    }
    let bad_index = MODIFY.replace(
        "--- a/public.txt",
        &format!(
            "index {}..{} 100644\n--- a/public.txt",
            present.as_str(),
            "1".repeat(40)
        ),
    );
    let patch = Patch::parse(bad_index.as_bytes(), &entries).unwrap();
    refuses(
        &fixture,
        |error| matches!(error, Refusal::Index),
        || patch.reconstruct(&git, &test_clock(), |_| Some((Mode::Regular, &present))),
    );
    let same = MODIFY.replace("+new", "+public fixture");
    let patch = Patch::parse(same.as_bytes(), &entries).unwrap();
    refuses(
        &fixture,
        |error| matches!(error, Refusal::NoChange),
        || patch.reconstruct(&git, &test_clock(), |_| Some((Mode::Regular, &present))),
    );
}

#[test]
fn patch_parser_seeded_cases_require_the_complete_section() {
    let fixture = Fixture::new("patch-seeded");
    let accepted = fixture.accepted();
    let index = fs::read(fixture.index()).unwrap();
    Property::new("patch parser consumes every declared body line").check(
        |source| (source.usize_in(2..=64), source.usize_in(0..=999)),
        |(count, number)| {
            let path = format!("notes-{number}.txt");
            let body = format!("+é {number}\t\n").repeat(*count);
            let diff = addition(&path, &body, &format!("1,{count}"));
            let entries = [entry(&path, Add)];
            assert_eq!(
                Patch::parse(diff.as_bytes(), &entries).unwrap().diff,
                diff.as_bytes()
            );
            let wrong = addition(&path, &body, &format!("1,{}", count + 1));
            assert!(matches!(
                Patch::parse(wrong.as_bytes(), &entries),
                Err(GrammarRefusal::Grammar("hunk body"))
            ));
            let wrong = diff + "trailing\n";
            assert!(matches!(
                Patch::parse(wrong.as_bytes(), &entries),
                Err(GrammarRefusal::Grammar("section start"))
            ));
            assert_eq!(fixture.accepted(), accepted);
            assert_eq!(fs::read(fixture.index()).unwrap(), index);
        },
    );
}

#[test]
fn patch_bounds_each_blob_and_the_total_reconstruction() {
    let fixture = Fixture::new("patch-blob-budget");
    let git = fixture.store();
    let old = format!("old\nctx\n{}", "x".repeat(512 * 1024 - 8));
    let base = git.hash_blob(old.as_bytes()).unwrap();
    let larger = MODIFY.replace(
        "@@ -1 +1 @@\n-public fixture\n+new\n",
        "@@ -1,2 +1,2 @@\n-old\n+more\n ctx\n",
    );
    let entries = [entry("public.txt", Modify)];
    let patch = Patch::parse(larger.as_bytes(), &entries).unwrap();
    refuses(
        &fixture,
        |error| matches!(error, Refusal::BlobLimit),
        || patch.reconstruct(&git, &test_clock(), |_| Some((Mode::Regular, &base))),
    );

    let mut diff = String::new();
    let mut entries = Vec::new();
    for index in 0..8 {
        let name = format!("p{index}.txt");
        diff.push_str(&larger.replace("public.txt", &name).replace("+more", "+new"));
        entries.push(entry(&name, Modify));
    }
    let patch = Patch::parse(diff.as_bytes(), &entries).unwrap();
    let changes = patch
        .reconstruct(&git, &test_clock(), |_| Some((Mode::Regular, &base)))
        .unwrap();
    assert_eq!(changes.changes().len(), 8);
    assert!(
        changes
            .changes()
            .iter()
            .all(|change| change.new.as_ref().unwrap().1.len() == 512 * 1024)
    );

    diff.push_str(&addition("z.txt", "+\n", "1"));
    entries.push(entry("z.txt", Add));
    let patch = Patch::parse(diff.as_bytes(), &entries).unwrap();
    refuses(
        &fixture,
        |error| matches!(error, Refusal::BlobLimit),
        || {
            patch.reconstruct(&git, &test_clock(), |path| {
                (path != "z.txt").then_some((Mode::Regular, &base))
            })
        },
    );
}

#[test]
fn review_trailing_context_guards_git_eof_anchor() {
    let fixture = Fixture::new("patch-eof-anchor");
    let git = fixture.store();
    let old = git.hash_blob(b"1\n2\n3\n2\n3\n").unwrap();
    let root = fixture.mktree(&format!("100644 blob {}\tpublic.txt\n", old.as_str()));
    let header = MODIFY.split_once("@@").unwrap().0;
    let diff = format!("{header}@@ -2,2 +2,2 @@\n 2\n-3\n+X\n");
    let patch = Patch::parse(diff.as_bytes(), &[entry("public.txt", Modify)]).unwrap();

    // Git can apply the bytes but relocates this hunk to EOF.
    git.read_tree(&root, 1).unwrap();
    fixture.apply_bytes(diff.as_bytes());
    let applied = git.write_tree().unwrap();
    let files = git.tree_entries(&applied, 4096).unwrap();
    assert_eq!(
        git.read_object(&files[0].id, 4096).unwrap().bytes,
        b"1\n2\n3\n2\nX\n"
    );
    refuses(
        &fixture,
        |reason| matches!(reason, Refusal::Hunk),
        || patch.reconstruct(&git, &test_clock(), |_| Some((Mode::Regular, &old))),
    );
}

#[test]
fn review_git_hunk_shape_controls() {
    let fixture = Fixture::new("patch-git-shapes");
    let git = fixture.store();
    let header = MODIFY.split_once("@@").unwrap().0;
    for (base, ranges, result) in [
        (
            "2\n3\n1\n2\n3\n",
            "@@ -4,2 +4,2 @@\n-2\n+X\n 3\n",
            "2\n3\n1\nX\n3\n",
        ),
        (
            "a\nb\na\nb\n",
            "@@ -1,2 +1,2 @@\n-a\n+X\n b\n",
            "X\nb\na\nb\n",
        ),
        ("", "@@ -0,0 +1 @@\n+X\n", "X\n"),
        ("a\n", "@@ -1 +0,0 @@\n-a\n", ""),
        ("a\nb\n", "@@ -1 +1,2 @@\n+X\n a\n", "X\na\nb\n"),
        (
            "a\nb\nu\nc\nd\nz\n",
            "@@ -1,2 +1,2 @@\n-a\n+A\n b\n@@ -4,2 +4,2 @@\n-c\n+C\n d\n",
            "A\nb\nu\nC\nd\nz\n",
        ),
        (
            "a\nb\nu\nc\nd\nz\n",
            "@@ -1,2 +1,3 @@\n-a\n+A\n+extra\n b\n@@ -4,2 +5,2 @@\n-c\n+C\n d\n",
            "A\nextra\nb\nu\nC\nd\nz\n",
        ),
        (
            "a\nb\nu\nc\nd\n",
            "@@ -1,2 +1,3 @@\n-a\n+A\n+extra\n b\n@@ -4,2 +5,2 @@\n c\n-d\n+D\n",
            "A\nextra\nb\nu\nc\nD\n",
        ),
    ] {
        let old = git.hash_blob(base.as_bytes()).unwrap();
        let root = fixture.mktree(&format!("100644 blob {}\tpublic.txt\n", old.as_str()));
        let diff = format!("{header}{ranges}");
        let patch = Patch::parse(diff.as_bytes(), &[entry("public.txt", Modify)]).unwrap();
        let changes = patch
            .reconstruct(&git, &test_clock(), |_| Some((Mode::Regular, &old)))
            .unwrap();
        git.read_tree(&root, 1).unwrap();
        let applied = git.apply_patch(&changes).unwrap();
        let files = git.tree_entries(&applied, 4096).unwrap();
        let blob = git.read_object(&files[0].id, 4096).unwrap();
        assert_eq!(blob.bytes, result.as_bytes());
        assert_eq!(blob.bytes, changes.changes()[0].new.as_ref().unwrap().1);
    }
    for (base, hunk, relocated) in [
        (
            "2\n3\n1\n2\n3\n",
            "@@ -3,2 +3,2 @@\n-2\n+X\n 3\n",
            "2\n3\n1\nX\n3\n",
        ),
        (
            "a\nb\nu\nc\nd\nz\n",
            "@@ -1,2 +1,2 @@\n-a\n+A\n b\n@@ -3,2 +3,2 @@\n-c\n+C\n d\n",
            "A\nb\nu\nC\nd\nz\n",
        ),
    ] {
        let old = git.hash_blob(base.as_bytes()).unwrap();
        let diff = format!("{header}{hunk}");
        let patch = Patch::parse(diff.as_bytes(), &[entry("public.txt", Modify)]).unwrap();
        refuses(
            &fixture,
            |reason| matches!(reason, Refusal::Hunk),
            || patch.reconstruct(&git, &test_clock(), |_| Some((Mode::Regular, &old))),
        );
        let root = fixture.mktree(&format!("100644 blob {}\tpublic.txt\n", old.as_str()));
        git.read_tree(&root, 1).unwrap();
        fixture.apply_bytes(diff.as_bytes());
        let tree = git.write_tree().unwrap();
        let files = git.tree_entries(&tree, 4096).unwrap();
        assert_eq!(
            git.read_object(&files[0].id, 4096).unwrap().bytes,
            relocated.as_bytes()
        );
    }
}

#[test]
fn review_section_and_line_boundaries() {
    let fixture = Fixture::new("patch-section-and-line-caps");
    let names: Vec<_> = (0..65).map(|index| format!("p{index:02}")).collect();
    let entries: Vec<_> = names.iter().map(|name| entry(name, Add)).collect();
    let mut exact: String = names[..64]
        .iter()
        .map(|name| addition(name, "+a\n", "1"))
        .collect();
    assert_eq!(
        Patch::parse(exact.as_bytes(), &entries[..64])
            .unwrap()
            .declarations()
            .count(),
        64
    );
    exact.push_str(&addition(&names[64], "+a\n", "1"));
    grammar(&fixture, &exact, &entries, "section count");
    let at_line = addition("public.txt", &format!("+{}\n", "x".repeat(8191)), "1");
    assert!(Patch::parse(at_line.as_bytes(), &[entry("public.txt", Add)]).is_ok());
    let over_line = addition("public.txt", &format!("+{}\n", "x".repeat(8192)), "1");
    grammar(
        &fixture,
        &over_line,
        &[entry("public.txt", Add)],
        "diff line bytes",
    );
    refuses(
        &fixture,
        |reason| matches!(reason, GrammarRefusal::Grammar("diff utf-8")),
        || Patch::parse(b"\xff\n", &[entry("public.txt", Add)]),
    );
}

#[test]
fn review_negative_reconstruction_and_index_cases() {
    let fixture = Fixture::new("patch-review-negatives");
    let git = fixture.store();
    let id = git.hash_blob(b"old\nend\ntail\n").unwrap();
    let directory = fixture.mktree("");
    let add = addition("public.txt", "+new\n", "1");
    let delete = deletion("public.txt");
    let header = MODIFY.split_once("@@").unwrap().0;
    let entries = [entry("public.txt", Modify)];
    for (diff, op, base) in [(&add, Add, Some(&id)), (&delete, Delete, None)] {
        let parsed = Patch::parse(diff.as_bytes(), &[entry("public.txt", op)]).unwrap();
        refuses(
            &fixture,
            |reason| matches!(reason, Refusal::BaseEntry),
            || parsed.reconstruct(&git, &test_clock(), |_| base.map(|id| (Mode::Regular, id))),
        );
    }
    let parsed = Patch::parse(MODIFY.as_bytes(), &entries).unwrap();
    refuses(
        &fixture,
        |reason| matches!(reason, Refusal::BaseEntry),
        || parsed.reconstruct(&git, &test_clock(), |_| Some((Mode::Regular, &directory))),
    );
    let diff = format!("{header}@@ -1,2 +1,2 @@\n old\n-end\n+new\n{MARKER}");
    let parsed = Patch::parse(diff.as_bytes(), &entries).unwrap();
    refuses(
        &fixture,
        |reason| matches!(reason, Refusal::Hunk),
        || parsed.reconstruct(&git, &test_clock(), |_| Some((Mode::Regular, &id))),
    );

    for (hunks, diagnostic) in [
        ("@@ -2 +2 @@\n-old\n+new\n", "partial zero-context hunk"),
        (
            "@@ -1 +1 @@\n-old\n+new\n@@ -2,2 +2,2 @@\n keep\n-end\n+new\n",
            "partial zero-context hunk",
        ),
        (
            "@@ -1,2 +1,2 @@\n-old\n+new\n keep\n@@ -2,2 +2,2 @@\n keep\n-end\n+new\n",
            "hunk coordinates",
        ),
        (
            "@@ -3,2 +3,2 @@\n-old\n+new\n keep\n@@ -1,2 +1,2 @@\n keep\n-end\n+new\n",
            "hunk coordinates",
        ),
    ] {
        grammar(&fixture, &format!("{header}{hunks}"), &entries, diagnostic);
    }
    let zero = "0".repeat(40);
    let one = "1".repeat(40);
    for (diff, op, before, index) in [
        (MODIFY, Modify, "--- a", format!("{one}..{one}")),
        (MODIFY, Modify, "--- a", format!("{one}..{zero} 100644")),
        (&add, Add, "--- /dev/null", format!("{one}..{one}")),
        (&add, Add, "--- /dev/null", format!("{zero}..{one} 100644")),
        (&delete, Delete, "--- a", format!("{one}..{one}")),
        (&delete, Delete, "--- a", format!("{zero}..{zero}")),
    ] {
        grammar(
            &fixture,
            &diff.replacen(before, &format!("index {index}\n{before}"), 1),
            &[entry("public.txt", op)],
            "index line",
        );
    }
}

#[test]
fn review_reconstructs_seeded_multi_hunk_edits() {
    let fixture = Fixture::new("patch-seeded-multi");
    let git = fixture.store();
    let header = MODIFY.split_once("@@").unwrap().0;
    let entries = [entry("public.txt", Modify)];
    Property::new("two exact edits preserve gaps, shifted coordinates and final lf").cases(48).check(
        |source| (source.usize_in(0..=999), source.usize_in(1..=6), source.usize_in(0..=1) == 0),
        |&(number, gap, final_lf)| {
            let untouched = "untouched\n".repeat(gap);
            let lf = if final_lf { "\n" } else { "" };
            let old = format!("head\n{number}\nctx\n{untouched}tail-{number}");
            let old = old + lf;
            let insertion = format!("new-{number}\nextra\n");
            let expected = format!("head\n{insertion}ctx\n{untouched}end-{number}");
            let old_line = 4 + gap;
            let new_line = old_line + 1;
            let tail_marker = if final_lf { "" } else { MARKER };
            let diff = format!("{header}@@ -1,3 +1,4 @@\n head\n-{number}\n+new-{number}\n+extra\n ctx\n@@ -{old_line} +{new_line} @@\n-tail-{number}\n{tail_marker}+end-{number}\n{MARKER}");
            // A final context line in the first hunk anchors the unchanged gap.
            let diff = diff.replace(&format!("@@ -{old_line} +{new_line} @@"), &format!("@@ -{},2 +{},2 @@\n untouched", old_line - 1, new_line - 1));
            let oid = git.hash_blob(old.as_bytes()).unwrap();
            let patch = Patch::parse(diff.as_bytes(), &entries).unwrap();
            let rebuilt = patch.reconstruct(&git, &test_clock(), |_| Some((Mode::Regular, &oid))).unwrap();
            assert_eq!(rebuilt.changes()[0].new.as_ref().unwrap().1, expected.as_bytes());
            let mismatch = diff.replacen(&format!("-{number}\n"), "-wrong\n", 1);
            let patch = Patch::parse(mismatch.as_bytes(), &entries).unwrap();
            refuses(&fixture, |reason| matches!(reason, Refusal::Hunk),
                || patch.reconstruct(&git, &test_clock(), |_| Some((Mode::Regular, &oid))));
        },
    );
}

#[test]
fn review_reconstruction_deadline_before_during_and_after_git() {
    use std::{cell::Cell, rc::Rc, time::Duration};

    let fixture = Fixture::new("patch-attempt-deadline");
    let git = fixture.store();
    let oid = git.hash_blob(b"public fixture\n").unwrap();
    let patch = Patch::parse(MODIFY.as_bytes(), &[entry("public.txt", Modify)]).unwrap();
    for live_samples in [0, 2] {
        let samples = Cell::new(0);
        let clock = Clock::Sampled(Rc::new(move || {
            let count = samples.get();
            samples.set(count + 1);
            Duration::from_secs(if count < live_samples { 119 } else { 120 })
        }));
        refuses(
            &fixture,
            |reason| matches!(reason, Refusal::Deadline),
            || patch.reconstruct(&git, &clock, |_| Some((Mode::Regular, &oid))),
        );
    }
    let elapsed = Rc::new(Cell::new(Duration::from_secs(119)));
    let clock = Clock::Elapsed(Rc::clone(&elapsed));
    let changes = patch
        .reconstruct(&git, &clock, |_| Some((Mode::Regular, &oid)))
        .unwrap();
    assert_eq!(changes.changes()[0].new.as_ref().unwrap().1, b"new\n");
    elapsed.set(Duration::from_secs(120));
    refuses(
        &fixture,
        |reason| matches!(reason, Refusal::Deadline),
        || patch.reconstruct(&git, &clock, |_| Some((Mode::Regular, &oid))),
    );
}

#[test]
fn replay_tracked_fuzz_seeds() {
    crate::fuzz::replay_seeds("xtask_patch", |input| {
        let _ = fuzz_invariants::check_input(input);
    });
}

#[test]
fn patch_fuzz_seed_accepts_modification() {
    let input = include_bytes!("../../../../fuzz/seeds/xtask_patch/modification");
    let patch = fuzz_invariants::check_input(input).expect("modification seed should decode");
    assert!(patch.declarations().eq([("note.txt", Modify)]));
}

#[test]
fn patch_fuzz_seed_accepts_deletion() {
    let input = include_bytes!("../../../../fuzz/seeds/xtask_patch/deletion");
    let patch = fuzz_invariants::check_input(input).expect("deletion seed should decode");
    assert!(patch.declarations().eq([("old.txt", Delete)]));
}

#[test]
fn patch_fuzz_seed_accepts_multiple_sections() {
    let input = include_bytes!("../../../../fuzz/seeds/xtask_patch/multiple-sections");
    let patch = fuzz_invariants::check_input(input).expect("multi-file seed should decode");
    assert!(
        patch
            .declarations()
            .eq([("fixture.txt", Add), ("old.txt", Delete)])
    );
}
