// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests for xtask diagnostics and the exit status of each command.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use super::Error::{self, Rules, SelfTest, Unverified};
use super::refusals;
use crate::fixture::{Fixture, git, remove_dir, repository_file, rerun_test, test_dir, write_file};
use crate::fuzz::REPOSITORY_ENV;

#[test]
fn self_test_failure_keeps_fields_and_renders_found_lines() {
    let error = Error::self_test(
        "check-example",
        "a planted case",
        vec!["first finding".to_owned(), "second finding".to_owned()],
    );
    let SelfTest { check, case, found } = &error else {
        panic!("expected a self-test failure, got {error:?}");
    };
    assert_eq!(*check, "check-example");
    assert_eq!(*case, "a planted case");
    assert_eq!(found, &["first finding", "second finding"]);
    assert_eq!(
        error.to_string(),
        "check-example --self-test: case \"a planted case\" did not end as planted; found 2:\n  first finding\n  second finding"
    );
}

#[test]
fn self_test_findings_preserve_display_order() {
    let empty: &[&str] = &[];
    let cases: [(Error, &[&str], &str); 2] = [
        (
            Error::self_test_findings("check-example", "a planted case", empty),
            &[],
            "check-example --self-test: case \"a planted case\" did not end as planted; found 0:",
        ),
        (
            Error::self_test_findings("check-example", "a planted case", &["z", "z", "a\nb"]),
            &["z", "z", "a\nb"],
            "check-example --self-test: case \"a planted case\" did not end as planted; found 3:\n  z\n  z\n  a\nb",
        ),
    ];
    for (error, expected, rendered) in cases {
        let SelfTest { check, case, found } = &error else {
            panic!("expected a self-test failure, got {error:?}");
        };
        assert_eq!(*check, "check-example");
        assert_eq!(*case, "a planted case");
        assert_eq!(found, expected);
        assert_eq!(error.to_string(), rendered);
        assert_eq!(error.exit_code(), 1);
    }
}

#[test]
fn rules_preserve_display_order() {
    let empty: &[u32] = &[];
    let cases: [(Error, &[&str], &str); 3] = [
        (
            Error::rules("check-example", empty),
            &[],
            "check-example found 0 violations:",
        ),
        (
            Error::rules("check-example", &[42_u32]),
            &["42"],
            "check-example found 1 violations:\n  42",
        ),
        (
            Error::rules("check-example", &["z", "z", "a\nb", "m"]),
            &["z", "z", "a\nb", "m"],
            "check-example found 4 violations:\n  z\n  z\n  a\nb\n  m",
        ),
    ];
    for (error, expected, rendered) in cases {
        let Rules { check, violations } = &error else {
            panic!("expected a rule failure, got {error:?}");
        };
        assert_eq!(*check, "check-example");
        assert_eq!(violations, expected);
        assert_eq!(error.to_string(), rendered);
        assert_eq!(error.exit_code(), 1);
    }
}

#[test]
fn unverified_keeps_its_reasons_and_exits_with_status_2() {
    let error = Error::unverified("check-example", &["z", "a\nb"]);
    let Unverified { check, reasons } = &error else {
        panic!("expected a check that verified nothing, got {error:?}");
    };
    assert_eq!(*check, "check-example");
    assert_eq!(reasons, &["z", "a\nb"]);
    assert_eq!(
        error.to_string(),
        "check-example verified nothing, for 2 reasons:\n  z\n  a\nb"
    );
    assert_eq!(error.exit_code(), 2);
}

#[test]
fn refusals_are_the_violations_of_the_named_check_alone() {
    let found = || Err(Error::rules("check-example", &["z", "a"]));
    assert_eq!(refusals("check-example", found()).unwrap(), ["z", "a"]);
    assert_eq!(
        refusals("check-example", Ok(())).unwrap(),
        [] as [String; 0]
    );
    let other = refusals("check-other", found()).unwrap_err();
    assert!(
        matches!(
            other,
            Rules {
                check: "check-example",
                ..
            }
        ),
        "{other:?}"
    );
}

#[test]
fn could_not_run_keeps_what_a_check_found_and_wraps_the_rest() {
    for (error, status) in [
        (Error::rule("check-example", "found"), 1),
        (Error::self_test("check-example", "a case", Vec::new()), 1),
        (Error::unverified("check-example", &["no fixture"]), 2),
    ] {
        let text = error.to_string();
        let kept = Error::could_not_run("check-other")(error);
        assert_eq!((kept.exit_code(), kept.to_string()), (status, text));
    }
    let wrapped = Error::could_not_run("check-example")(Error::UnexpectedOutput("git"));
    assert_eq!(wrapped.exit_code(), 2);
    assert_eq!(
        wrapped.to_string(),
        "check-example verified nothing, for 1 reasons:\n  unexpected output from git"
    );
}

#[test]
fn verdict_lists_what_was_unread_after_the_violations_and_alone_verifies_nothing() {
    let none: &[&str] = &[];
    assert!(Error::verdict("check-example", none, none).is_ok());

    let unread = Error::verdict("check-example", none, &["a.rs: gone"]).unwrap_err();
    assert!(
        matches!(&unread, Unverified { check: "check-example", reasons }
            if *reasons == ["a.rs: gone"]),
        "{unread:?}"
    );
    assert_eq!(unread.exit_code(), 2);

    let mixed = Error::verdict("check-example", &["b.rs: refused"], &["a.rs: gone"]).unwrap_err();
    assert!(
        matches!(&mixed, Rules { check: "check-example", violations }
            if *violations == ["b.rs: refused", "a.rs: gone"]),
        "{mixed:?}"
    );
    assert_eq!(mixed.exit_code(), 1);
}

#[test]
fn cut_short_keeps_the_violations_found_before_an_error() {
    const CHECK: &str = "check-example";
    let stopped = || Error::UnexpectedOutput("git");
    let none: &[&str] = &[];
    let alone = Error::cut_short(CHECK, none, Vec::new(), stopped()).unwrap_err();
    assert_eq!(alone.exit_code(), 2);
    for (error, more) in [
        (stopped(), "unexpected output from git"),
        (Error::unverified(CHECK, &["a.rs: gone"]), "a.rs: gone"),
        (Error::rule(CHECK, "c.rs: refused"), "c.rs: refused"),
    ] {
        let mixed = Error::cut_short(CHECK, &["b.rs: refused"], Vec::new(), error).unwrap_err();
        assert!(
            matches!(&mixed, Rules { violations, .. }
                if *violations == ["b.rs: refused", more]),
            "{mixed:?}"
        );
    }
    let unread = vec!["a.rs: gone".to_owned()];
    let both = Error::cut_short(CHECK, none, unread, stopped()).unwrap_err();
    assert!(
        matches!(&both, Unverified { reasons, .. }
            if *reasons == ["a.rs: gone", "unexpected output from git"]),
        "{both:?}"
    );
}

/// Set in the process [`expect_exit`] starts: the arguments to run there,
/// one per line, the exit status they must end with, and text the
/// diagnostics must hold.
const ARGUMENTS: &str = "XTASK_TEST_ARGUMENTS";
const STATUS: &str = "XTASK_TEST_STATUS";
const SAYS: &str = "XTASK_TEST_SAYS";

/// In the process [`expect_exit`] starts, runs xtask there with the
/// arguments it was given, as `cargo xtask` would, checks how it ended and
/// returns true. Anywhere else it returns false.
fn dispatched() -> bool {
    let Some(arguments) = std::env::var_os(ARGUMENTS) else {
        return false;
    };
    let arguments = arguments.into_string().unwrap();
    let status: i32 = std::env::var(STATUS).unwrap().parse().unwrap();
    let says = std::env::var(SAYS).unwrap();
    let mut output = Vec::new();
    let mut diagnostics = Vec::new();
    let ended = super::run(
        arguments.lines().map(OsString::from),
        &mut output,
        &mut diagnostics,
    );
    let diagnostics = String::from_utf8_lossy(&diagnostics);
    assert_eq!(ended, status, "{diagnostics}");
    assert!(diagnostics.contains(&says), "{diagnostics}");
    true
}

/// Runs the unit test `test`, whose body starts by returning if
/// [`dispatched`], again in a process of its own, with `dir` as its working
/// directory and without the variables that name a repository or a hosted
/// run, and requires xtask run there with `arguments` to exit with `status`
/// and to say `says`.
#[track_caller]
fn expect_exit(test: &str, dir: &Path, arguments: &[&str], status: i32, says: &str) {
    rerun_test(test, |child| {
        child
            .current_dir(dir)
            .env(ARGUMENTS, arguments.join("\n"))
            .env(STATUS, status.to_string())
            .env(SAYS, says)
            .env_remove("GITHUB_ACTIONS");
        for name in REPOSITORY_ENV {
            child.env_remove(name);
        }
    });
}

/// A new directory in which git finds no repository and cargo no
/// workspace: git stops at a `.git` file that leads nowhere, and cargo at a
/// manifest it cannot read, before either reaches the repository around it.
fn outside(test: &str) -> PathBuf {
    let dir = test_dir(test).unwrap();
    write_file(&dir.join(".git"), "gitdir: missing\n").unwrap();
    write_file(&dir.join("Cargo.toml"), "[\n").unwrap();
    dir
}

#[test]
fn run_check_length_outside_a_repository_verifies_nothing() {
    if dispatched() {
        return;
    }
    let dir = outside("run-length-outside");
    for arguments in [&["check-length"][..], &["check-length", "--self-test"]] {
        expect_exit(
            "tests::run_check_length_outside_a_repository_verifies_nothing",
            &dir,
            arguments,
            2,
            "xtask: check-length verified nothing, for 1 reasons:\n  git failed with ",
        );
    }
    remove_dir(&dir).unwrap();
}

#[test]
fn run_check_length_with_no_rust_file_staged_verifies_nothing() {
    if dispatched() {
        return;
    }
    let dir = test_dir("run-length-empty-index").unwrap();
    write_file(&dir.join("other.txt"), "not Rust\n").unwrap();
    git(&dir, &["init", "-q", "--template="]).unwrap();
    git(&dir, &["add", "-f", "--", "other.txt"]).unwrap();
    expect_exit(
        "tests::run_check_length_with_no_rust_file_staged_verifies_nothing",
        &dir,
        &["check-length"],
        2,
        "check-length verified nothing, for 1 reasons:\n  no Rust files in the git index",
    );
    remove_dir(&dir).unwrap();
}

#[test]
fn run_lint_workflows_without_its_tools_verifies_nothing() {
    if dispatched() {
        return;
    }
    let dir = test_dir("run-lint-without-tools").unwrap();
    write_file(&dir.join(".github/workflows/ci.yml"), "on: push\n").unwrap();
    let tools = ["lint-workflows", "missing-actionlint", "missing-shellcheck"];
    let self_test = [tools[0], tools[1], tools[2], "--self-test"];
    for arguments in [&tools[..], &self_test[..]] {
        expect_exit(
            "tests::run_lint_workflows_without_its_tools_verifies_nothing",
            &dir,
            arguments,
            2,
            "xtask: lint-workflows verified nothing, for 1 reasons:\n  run shellcheck --version: ",
        );
    }
    // A tool that starts and then fails: rustc refuses actionlint's flags.
    expect_exit(
        "tests::run_lint_workflows_without_its_tools_verifies_nothing",
        &dir,
        &["lint-workflows", "rustc", "rustc"],
        2,
        " failed with exit ",
    );
    remove_dir(&dir).unwrap();
}

#[test]
fn run_each_check_outside_a_repository_and_a_workspace_verifies_nothing() {
    if dispatched() {
        return;
    }
    let dir = outside("run-checks-outside");
    let missing = dir.join("missing.json");
    let missing = missing.to_str().unwrap();
    for arguments in [
        &["check-workflows"][..],
        &["check-workflows", "--manifest", missing],
        &["reuse-report", "--worktree"],
        &["reuse-report", "HEAD..HEAD"],
        &["reuse-report", "--require", "HEAD", "HEAD"],
        &["reuse-report", "--self-test"],
        &["check-seams"],
        &["check-seams", "--self-test"],
        &["fuzz"],
        &["fuzz", "--self-test"],
        &["check-fuzz-deny"],
        &["check-fuzz-deny", "--self-test"],
        &["check-fuzz-manifest"],
        &["check-fuzz-manifest", "--self-test"],
        &["check-os"],
        &["check-os", "--self-test"],
        &["check-abi"],
        &["check-abi", "--self-test"],
        &["check-wipe"],
        &["check-wipe", "--self-test"],
    ] {
        expect_exit(
            "tests::run_each_check_outside_a_repository_and_a_workspace_verifies_nothing",
            &dir,
            arguments,
            2,
            &format!(
                "xtask: {} verified nothing, for 1 reasons:\n  ",
                arguments[0]
            ),
        );
    }
    remove_dir(&dir).unwrap();
}

/// Each command starts in a workspace whose metadata cargo reads, so what
/// stops it comes later.
#[test]
fn run_in_a_workspace_tells_a_violation_from_an_input_it_cannot_read() {
    if dispatched() {
        return;
    }
    let dir = test_dir("run-checks-in-workspace").unwrap();
    let mut fixture = Fixture::default();
    fixture.add_crate("ironafs-os", &[]);
    fixture.file("ironafs-os", "build.rs", Some("fn main() {}\n"));
    // Loaded once here, which writes the lock file the commands need.
    let workspace = fixture.load(&dir, "check-example", "loads").unwrap();
    let root = workspace.root.as_path();
    write_file(&root.join(".git"), "gitdir: missing\n").unwrap();
    let expect = |arguments: &[&str], status, says: &str| {
        expect_exit(
            "tests::run_in_a_workspace_tells_a_violation_from_an_input_it_cannot_read",
            root,
            arguments,
            status,
            says,
        );
    };
    expect(&["fuzz"], 2, "read fuzz manifest at ");
    expect(&["check-fuzz-deny"], 2, "fuzz/deny.toml: cannot read: ");
    expect(
        &["check-fuzz-manifest"],
        2,
        "fuzz/decoders.tsv: cannot read: ",
    );
    // The registry has no row for the member, and git cannot list the
    // decoder's source.
    write_file(
        &root.join("fuzz/decoders.tsv"),
        "decoder\tironafs-os\tcrates/ironafs-os/src/lib.rs\tparse\tironafs-os_parse\n",
    )
    .unwrap();
    // It goes on to the fuzz manifest, which it refuses.
    write_file(&root.join("fuzz/Cargo.toml"), "[package]\n").unwrap();
    expect(
        &["check-fuzz-manifest"],
        1,
        "fuzz/Cargo.toml names no fuzz target",
    );
    expect(&["check-fuzz-manifest"], 1, ": git ls-files failed with ");
    write_file(&root.join("rust-toolchain.toml"), "[toolchain]\n").unwrap();
    for check in ["check-os", "check-wipe"] {
        expect(&[check], 2, "rust-toolchain.toml: no channel");
    }
    // A file it cannot read hides neither the next one nor what stops it.
    std::fs::write(root.join("a.rs"), [0xff]).unwrap();
    write_file(&root.join("b.rs"), "fn f() { unsafe { g() } }\n").unwrap();
    for says in ["b.rs", "a.rs", "rust-toolchain.toml: no channel"] {
        expect(&["check-os"], 1, says);
    }
    write_file(
        &root.join("rust-toolchain.toml"),
        &repository_file("rust-toolchain.toml"),
    )
    .unwrap();
    expect(&["check-wipe"], 2, "Cargo.toml: no [profile.release] table");
    remove_dir(&dir).unwrap();
}
