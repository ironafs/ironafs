// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests for reading the record and applying a plant to its file's text.

use std::path::Path;

use super::super::RECORD;
use super::{Plant, guarded_source, parse};

const ENTRY: &str = "\
guard: add refuses overflow
file: crates/a/src/lib.rs
anchor: a.checked_add(b)
change: Some(a.wrapping_add(b))
package: a-b
test: tests::add_overflow_is_none
";

fn plant() -> Plant {
    Plant {
        line: 3,
        guard: "add refuses overflow".to_owned(),
        file: "crates/a/src/lib.rs".to_owned(),
        anchor: "a.checked_add(b)".to_owned(),
        change: "Some(a.wrapping_add(b))".to_owned(),
        package: "a-b".to_owned(),
        test: "tests::add_overflow_is_none".to_owned(),
    }
}

#[test]
fn parse_reads_each_entry_with_its_line() {
    let second = ENTRY.replace("add refuses overflow", "another guard");
    let other = Plant {
        line: 10,
        guard: "another guard".to_owned(),
        ..plant()
    };
    assert_eq!(
        parse(&format!("# comment\n\n{ENTRY}# comment\n{second}")),
        Ok(vec![plant(), other])
    );
}

#[test]
fn parse_refuses_what_it_cannot_read_exactly() {
    for (text, reason) in [
        (String::new(), "the record holds no plant"),
        ("# comment\n".to_owned(), "the record holds no plant"),
        (
            ENTRY.replace("test: tests::add_overflow_is_none\n", ""),
            "line 1: the entry has no test",
        ),
        (
            ENTRY.replace("anchor: a.checked_add(b)\n", ""),
            "line 3: expected `anchor: <text>`",
        ),
        (
            ENTRY.replace("a.checked_add(b)", ""),
            "line 3: expected `anchor: <text>`",
        ),
        (
            ENTRY.replace("change: ", "change:  "),
            "line 4: expected `change: <text>`",
        ),
        (
            format!("{ENTRY}count: 1\n"),
            "line 7: more lines than an entry has",
        ),
        (
            ENTRY.replace("crates/a", "../a"),
            "line 1: unsupported repository path \"../a/src/lib.rs\"",
        ),
        (
            ENTRY.replace("crates/a/src/lib.rs", "crates/a/src/x/tests.rs"),
            "line 1: \"crates/a/src/x/tests.rs\" is no Rust source of a crate, or is test code",
        ),
        (
            ENTRY.replace("Some(a.wrapping_add(b))", "a.checked_add(b)"),
            "line 1: the change is the anchor itself",
        ),
        (
            ENTRY.replace("tests::add", "tests::a) + test(add"),
            "line 1: \"tests::a) + test(add_overflow_is_none\" is no test name",
        ),
        (
            ENTRY.replace("package: a-b", "package: --workspace"),
            "line 1: \"--workspace\" is no package name",
        ),
        (
            ENTRY.replace("package: a-b", "package: a::b"),
            "line 1: \"a::b\" is no package name",
        ),
        (
            format!("{ENTRY}\n{ENTRY}"),
            "line 8: guard \"add refuses overflow\" is recorded twice",
        ),
    ] {
        assert_eq!(parse(&text), Err(vec![reason.to_owned()]), "{text}");
    }
}

#[test]
fn guarded_source_is_a_crate_s_rust_source_without_its_tests() {
    for file in ["crates/a/src/lib.rs", "crates/a/src/x/testing.rs"] {
        assert!(guarded_source(file), "{file}");
    }
    for file in [
        "Cargo.toml",
        ".cargo/config.toml",
        "crates/a/Cargo.toml",
        "crates/a/build.rs",
        "crates/a/src/table.txt",
        "crates/a/src/tests.rs",
        "crates/a/src/x/tests.rs",
        "crates/a/src/tests/x.rs",
        "crates/a/tests/it/main.rs",
        "fuzz/a/src/lib.rs",
    ] {
        assert!(!guarded_source(file), "{file}");
    }
}

#[test]
fn apply_replaces_an_anchor_that_occurs_once() {
    assert_eq!(
        plant().apply("let c = a.checked_add(b);\n"),
        Ok("let c = Some(a.wrapping_add(b));\n".to_owned())
    );
}

#[test]
fn apply_refuses_an_anchor_that_is_gone_or_repeated() {
    for (text, count) in [("", 0), ("a.checked_add(b) a.checked_add(b)", 2)] {
        assert_eq!(
            plant().apply(text),
            Err(format!(
                "no result: line 3: add refuses overflow (a-b tests::add_overflow_is_none): \
                 the anchor occurs {count} times in crates/a/src/lib.rs, not once"
            ))
        );
    }
    let overlapping = Plant {
        anchor: "aba".to_owned(),
        ..plant()
    };
    let refused = overlapping.apply("ababa").unwrap_err();
    assert!(refused.contains("occurs 2 times"), "{refused}");
}

/// Without a build: an edit to a guard that leaves its plant behind turns
/// this red in the ordinary test run.
#[test]
fn every_recorded_plant_applies_to_the_repository() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let read = |path: &str| std::fs::read_to_string(root.join(path)).unwrap();
    let plants = parse(&read(RECORD)).unwrap();
    let refused: Vec<String> = plants
        .iter()
        .filter_map(|plant| plant.apply(&read(&plant.file)).err())
        .collect();
    assert_eq!(refused, [] as [String; 0]);
}
