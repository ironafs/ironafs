// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The index grammar, the opening note and the largest-file report.

use std::collections::BTreeMap;
use std::fs;

use super::{CHECK, check_note, report, scan, staged};
use crate::Error;
use crate::fixture::{git, remove_dir, test_dir, write_file};
use ironafs_test_support::{Property, Source};

#[test]
fn staged_reads_regular_paths_with_spaces_and_both_object_widths() {
    let short = "a".repeat(40);
    let long = "b".repeat(64);
    let index = format!("100644 {short} 0\tone file.rs\x00100755 {long} 0\tfuzz/t.rs\0");
    assert_eq!(
        staged(&index).unwrap(),
        [
            ("one file.rs", short.as_str()),
            ("fuzz/t.rs", long.as_str())
        ]
        .into()
    );
}

#[test]
fn staged_refuses_bad_rows_even_after_a_valid_one() {
    let id = "a".repeat(40);
    let first = format!("100644 {id} 0\tfile.rs\0");
    for row in [
        first.clone(),
        format!("100644 {id} 0\tmore.rs"),
        format!("100644 {id} 0\t\0"),
        format!("100644 {id} 0\t../bad.rs\0"),
        format!("100644 {id} 0\tother.txt\0"),
        format!("120000 {id} 0\tlink.rs\0"),
        format!("100644 {id} 2\tconflict.rs\0"),
        "100644 bad 0\tbad.rs\0".to_owned(),
        "missing tab\0".to_owned(),
        "\0".to_owned(),
    ] {
        let found = staged(&format!("{first}{row}")).unwrap_err();
        assert!(
            matches!(
                found,
                Error::UnexpectedOutput("git path list" | "git ls-files")
                    | Error::Rules { check: CHECK, .. }
            ),
            "{row:?}: {found}"
        );
    }
}

#[test]
fn note_must_start_a_line_comment_and_follow_the_header() {
    for source in [
        "/*\n// Keep whole: inside a block\n*/",
        "//! Try // Keep whole: reason",
        &format!("// Keep whole: early\n{}", super::self_test::HEADER),
    ] {
        assert_eq!(
            check_note("p.rs", source, 3001),
            Err("p.rs: 3001 lines, missing opening // Keep whole: <reason>".into()),
            "{source}"
        );
    }
}

#[test]
fn note_must_follow_a_block_spdx_header() {
    let tag = concat!("SPDX-", "FileCopyrightText: 2026 Example");
    let note = "// Keep whole: The cases share one table.";
    for header in [format!("/* {tag} */"), format!("/*\n * {tag}\n */")] {
        assert_eq!(
            check_note("p.rs", &format!("{note}\n{header}"), 3001),
            Err("p.rs: 3001 lines, missing opening // Keep whole: <reason>".into()),
            "{header}"
        );
        assert_eq!(
            check_note("p.rs", &format!("{header}\n{note}"), 3001),
            Ok(())
        );
    }
}

#[test]
fn note_after_a_nested_comment_survives_blank_lines_and_crlf() {
    Property::new("nested comments before the length note").check(Source::u8, |depth| {
        let n = usize::from(*depth) + 1;
        let source = format!(
            "{}\n{}\r\n\r\n  // Keep whole: é\r\nfn f() {{}}",
            "/*".repeat(n),
            "*/".repeat(n)
        );
        assert_eq!(check_note("p.rs", &source, 3001), Ok(()));
        assert_eq!(
            check_note("p.rs", &source, 3000),
            Err("p.rs: 3000 lines, stale // Keep whole: note".into())
        );
    });
}

#[test]
fn note_refuses_a_broken_opening_even_in_a_short_file() {
    assert_eq!(
        check_note("p.rs", "/*", 0),
        Err("p.rs: line 1: unterminated block comment".into())
    );
}

#[test]
fn scan_lists_an_unreadable_working_copy_after_violations_and_alone_verifies_nothing() {
    let dir = test_dir("length-unread-working-copy")
        .unwrap()
        .canonicalize()
        .unwrap();
    let root = dir.join("repository");
    let scratch = dir.join("scratch");
    let long = format!("{}{}", super::self_test::HEADER, "\n".repeat(3001));
    write_file(&root.join("a.rs"), &long).unwrap();
    write_file(&root.join("b.rs"), "fn b() {}\n").unwrap();
    git(&root, &["init", "-q", "--template="]).unwrap();
    git(&root, &["add", "-f", "--", "a.rs", "b.rs"]).unwrap();
    fs::remove_file(root.join("b.rs")).unwrap();
    let unread = format!("inspect source at {}: ", root.join("b.rs").display());

    let found = scan(&root, &scratch, &mut BTreeMap::new()).unwrap_err();
    assert!(
        matches!(&found, Error::Rules { check: CHECK, violations }
            if matches!(violations.as_slice(), [note, last]
                if note.starts_with("a.rs: 3004 lines, missing opening ")
                    && last.starts_with(&unread))),
        "{found:?}"
    );
    assert_eq!(found.exit_code(), 1);

    write_file(&root.join("a.rs"), "fn a() {}\n").unwrap();
    git(&root, &["add", "--", "a.rs"]).unwrap();
    let found = scan(&root, &scratch, &mut BTreeMap::new()).unwrap_err();
    assert!(
        matches!(&found, Error::Unverified { check: CHECK, reasons }
            if matches!(reasons.as_slice(), [only] if only.starts_with(&unread))),
        "{found:?}"
    );
    assert_eq!(found.exit_code(), 2);
    remove_dir(&dir).unwrap();
}

#[test]
fn report_lists_the_three_largest_counts_breaking_ties_by_path() {
    let mut output = Vec::new();
    report(
        [
            ("z.rs".into(), 8),
            ("a.rs".into(), 5),
            ("b.rs".into(), 5),
            ("c.rs".into(), 5),
        ]
        .into(),
        &mut output,
    )
    .unwrap();
    assert_eq!(
        String::from_utf8(output).unwrap(),
        "check-length: checked 4 Rust files\n8 z.rs\n5 a.rs\n5 b.rs\n"
    );
}
