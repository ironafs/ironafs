// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The dep-info reader on recorded forms: one passing file for each side,
//! and each refusal.

use super::read;

const D: &str = "/t/out/ironafs_disk-1.d";
const EXE: &str = "/t/out/ironafs_disk-1";
const FOUR: [&str; 4] = [
    "crates/ironafs-disk/src/lib.rs",
    "crates/ironafs-disk/src/gate.rs",
    "crates/ironafs-disk/src/gate/door.rs",
    "crates/ironafs-disk/src/gate/tests.rs",
];
const FIVE: [&str; 5] = [
    "crates/ironafs-disk/src/lib.rs",
    "crates/ironafs-disk/src/gate.rs",
    "crates/ironafs-disk/src/gate/door.rs",
    "crates/ironafs-disk/src/gate/door/entry.rs",
    "crates/ironafs-disk/src/gate/tests.rs",
];

/// A dep-info file of the form rustc writes, for `targets` and `listed`.
fn file(targets: [&str; 2], listed: &[&str]) -> String {
    let field = listed.join(" ");
    let mut text = format!("{}: {field}\n\n{}: {field}\n\n", targets[0], targets[1]);
    for prerequisite in listed {
        text.push_str(prerequisite);
        text.push_str(":\n");
    }
    text
}

fn refused(text: &str, expected: &[&str]) -> String {
    read(text, [D, EXE], expected).unwrap_err()
}

#[test]
fn read_passes_the_recorded_form_of_each_side() {
    assert_eq!(read(&file([D, EXE], &FOUR), [D, EXE], &FOUR).unwrap(), FOUR);
    assert_eq!(read(&file([D, EXE], &FIVE), [D, EXE], &FIVE).unwrap(), FIVE);
}

#[test]
fn read_accepts_a_target_path_with_spaces() {
    let d = "/t sp C/out/ironafs_disk-1.d";
    let exe = "/t sp C/out/ironafs_disk-1";
    assert!(read(&file([d, exe], &FOUR), [d, exe], &FOUR).is_ok());
}

#[test]
fn read_refuses_an_unrelated_rule_target() {
    let text = file(["/t/out/other.d", EXE], &FOUR);
    assert!(refused(&text, &FOUR).contains("unexpected line"));
}

#[test]
fn read_refuses_a_third_rule_with_prerequisites() {
    let text = format!(
        "{}/t/out/third: {}\n",
        file([D, EXE], &FOUR),
        FOUR.join(" ")
    );
    assert!(refused(&text, &FOUR).contains("unexpected line"));
}

#[test]
fn read_refuses_a_duplicate_target() {
    let text = format!("{}{EXE}: {}\n", file([D, EXE], &FOUR), FOUR.join(" "));
    assert!(refused(&text, &FOUR).contains("repeats the rule"));
}

#[test]
fn read_refuses_unequal_prerequisite_lists() {
    let mut text = format!(
        "{D}: {}\n\n{EXE}: {}\n\n",
        FOUR.join(" "),
        FOUR[..3].join(" ")
    );
    for prerequisite in FOUR {
        text.push_str(prerequisite);
        text.push_str(":\n");
    }
    assert!(refused(&text, &FOUR).contains("different prerequisites"));
}

#[test]
fn read_refuses_a_missing_empty_rule() {
    let text = file([D, EXE], &FOUR).replace("crates/ironafs-disk/src/gate.rs:\n", "");
    assert!(refused(&text, &FOUR).contains("lacks an empty rule"));
}

#[test]
fn read_refuses_a_comment_line() {
    let text = format!("# a comment\n{}", file([D, EXE], &FOUR));
    assert!(refused(&text, &FOUR).contains("comment line"));
}

#[test]
fn read_refuses_a_backslash() {
    let text = file([D, EXE], &FOUR).replace("src/gate.rs", "src\\gate.rs");
    assert!(refused(&text, &FOUR).contains("backslash"));
}

#[test]
fn read_refuses_entry_in_a_build_without_fault() {
    assert!(refused(&file([D, EXE], &FIVE), &FOUR).contains("entry.rs"));
}

#[test]
fn read_refuses_entry_absent_from_the_fault_build() {
    assert!(refused(&file([D, EXE], &FOUR), &FIVE).contains("prerequisites"));
}

#[test]
fn read_refuses_an_extra_prerequisite() {
    let mut listed = FOUR.to_vec();
    listed.push("crates/ironafs-disk/src/extra.rs");
    assert!(refused(&file([D, EXE], &listed), &FOUR).contains("unexpected line"));
}

#[test]
fn read_refuses_an_empty_file() {
    assert!(refused("", &FOUR).contains("empty"));
}

#[test]
fn read_refuses_a_prerequisite_with_a_drive_prefix_or_an_absolute_path() {
    for bad in [
        "C:crates/ironafs-disk/src/lib.rs",
        "/crates/ironafs-disk/src/lib.rs",
    ] {
        let text = format!("{D}: {bad}\n\n{EXE}: {bad}\n\n{bad}:\n");
        assert!(
            refused(&text, &FOUR).contains("not a relative path"),
            "{bad}"
        );
    }
}

#[test]
fn read_refuses_a_prerequisite_with_a_space() {
    let text = file([D, EXE], &FOUR).replace("src/gate.rs", "src/ga te.rs");
    assert!(read(&text, [D, EXE], &FOUR).is_err());
}
