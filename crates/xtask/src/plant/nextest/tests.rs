// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests for judging how one test ended from what nextest printed.

use std::collections::BTreeMap;
use std::path::Path;

use super::super::record::Plant;
use super::{Ended, Outcome, command};

const FAILED: &str = "    running 1 test\n    test tests::red ... FAILED\n";
const STARTED: &str = r#"{"type":"test","event":"started","name":"a::a$tests::red"}"#;
const OK: &str = r#"{"type":"test","event":"ok","name":"a::a$tests::red","exec_time":0.01}"#;
const PANICKED: &str = r#"{"type":"test","event":"failed","name":"a::a$tests::red","exec_time":0.01,"stdout":"\nthread 'tests::red' (7) panicked at crates/a/src/tests.rs:2:20:\nassertion failed\n"}"#;

fn plant() -> Plant {
    Plant {
        line: 1,
        guard: "guard".to_owned(),
        file: "crates/a/src/lib.rs".to_owned(),
        anchor: "x".to_owned(),
        change: "y".to_owned(),
        package: "a".to_owned(),
        test: "tests::red".to_owned(),
    }
}

fn judged(code: Option<i32>, stdout: &str, stderr: &str) -> Outcome {
    Ended {
        code,
        stdout: stdout.to_owned(),
        stderr: stderr.to_owned(),
    }
    .outcome(&plant())
}

fn unproven(reason: &str) -> Outcome {
    Outcome::Unproven(reason.to_owned())
}

#[test]
fn outcome_is_passed_or_the_place_of_the_panic() {
    assert_eq!(
        judged(Some(0), &format!("{STARTED}\n{OK}\n"), FAILED),
        Outcome::Passed
    );
    assert_eq!(
        judged(Some(100), &format!("{STARTED}\n{PANICKED}\n"), FAILED),
        Outcome::Panicked("crates/a/src/tests.rs:2:20".to_owned())
    );
}

#[test]
fn outcome_of_a_run_that_tested_nothing_is_unproven() {
    for (code, stderr, reason) in [
        (Some(4), FAILED, "no test ran"),
        (
            Some(101),
            "error[E0425]: cannot find value `y`\nerror: could not compile `a`\n",
            "the build failed: error[E0425]: cannot find value `y`",
        ),
        (Some(96), FAILED, "nextest ended with Some(96)"),
        (None, FAILED, "nextest ended with None"),
    ] {
        // The panic shows that the exit code alone decides here.
        assert_eq!(judged(code, PANICKED, stderr), unproven(reason));
    }
}

#[test]
fn outcome_of_a_failure_without_a_panic_of_its_own_is_unproven() {
    let stopped = PANICKED.replace(
        r#""exec_time""#,
        r#""reason":"time limit exceeded","exec_time""#,
    );
    assert_eq!(
        judged(Some(100), &stopped, FAILED),
        unproven("the test was stopped: time limit exceeded")
    );
    for stderr in ["", "    test tests::red_too ... FAILED\n"] {
        assert_eq!(
            judged(Some(100), PANICKED, stderr),
            unproven("the test ended its own process")
        );
    }
    for output in [
        PANICKED.replace("thread 'tests::red'", "thread '<unnamed>'"),
        PANICKED.replace("thread 'tests::red'", "saw thread 'tests::red'"),
        PANICKED.replace("assertion failed", r#"caught\nError: \"no\""#),
        PANICKED.replace("panicked", "ran"),
    ] {
        assert_eq!(
            judged(Some(100), &output, FAILED),
            unproven("the test failed without a panic"),
            "{output}"
        );
    }
}

#[test]
fn outcome_names_the_place_of_the_test_s_own_last_panic() {
    for (from, to) in [
        (
            "tests.rs:2:20:\\n",
            "tests.rs:2:20:\\nthread 't' (1) panicked at b.rs:1:1:\\n",
        ),
        (
            "\\nthread",
            "\\nthread 'tests::red' (7) panicked at b.rs:1:1:\\ncaught\\nthread",
        ),
        ("crates/a/src/tests.rs", r"crates\\a\\src\\tests.rs"),
    ] {
        assert_eq!(
            judged(Some(100), &PANICKED.replacen(from, to, 1), FAILED),
            Outcome::Panicked("crates/a/src/tests.rs:2:20".to_owned()),
            "{to}"
        );
    }
    // What the test printed last shares the harness's line.
    assert_eq!(
        judged(Some(100), PANICKED, "    xtest tests::red ... FAILED\n"),
        Outcome::Panicked("crates/a/src/tests.rs:2:20".to_owned())
    );
}

#[test]
fn outcome_ignores_every_other_test() {
    for other in [
        PANICKED.replace("$tests::red", "$tests::red_too"),
        PANICKED.replace("a::a$", "a-b::a$"),
        PANICKED.replace(r#""type":"test""#, r#""type":"suite""#),
        PANICKED.replace(r#""event":"failed""#, r#""event":"ignored""#),
    ] {
        assert_eq!(
            judged(Some(100), &other, FAILED),
            unproven("no test of this name ran"),
            "{other}"
        );
        assert_eq!(
            judged(Some(100), &format!("{other}\n{OK}"), FAILED),
            Outcome::Passed,
            "{other}"
        );
    }
}

#[test]
fn outcome_of_a_report_that_contradicts_itself_is_unproven() {
    assert_eq!(
        judged(Some(100), &format!("{OK}\n{PANICKED}"), FAILED),
        unproven("2 test binaries of a have a test of this name; a plant needs one")
    );
    assert_eq!(
        judged(Some(0), PANICKED, FAILED),
        unproven("the test failed but the run did not")
    );
    assert_eq!(
        judged(Some(100), &format!("{PANICKED}\nplain text"), FAILED),
        unproven("unreadable test report: expected a value at byte 0")
    );
}

#[test]
fn command_fixes_everything_but_the_filter() {
    let other = Plant {
        package: "b".to_owned(),
        ..plant()
    };
    let packages = ["a", "b"].into();
    let built = |plants: &[&Plant]| {
        let inherited = ["PATH", "NEXTEST_PROFILE", "NEXTEST_RUN_IGNORED"];
        let command = command(
            Path::new("/tree"),
            Path::new("/build"),
            &packages,
            plants,
            inherited.into_iter().map(Into::into),
        )
        .unwrap();
        let text = |text: &std::ffi::OsStr| text.to_string_lossy().into_owned();
        let arguments: Vec<_> = command.get_args().map(text).collect();
        let variables: BTreeMap<_, _> = command
            .get_envs()
            .map(|(name, value)| (text(name), value.map(text)))
            .collect();
        (arguments, variables)
    };
    let (mut all, variables) = built(&[&plant(), &other]);
    let (mut one, same) = built(&[&plant()]);
    assert_eq!(variables, same);
    let filter = |arguments: &mut Vec<String>| {
        let at = arguments.iter().position(|text| text == "-E").unwrap() + 1;
        arguments.remove(at)
    };
    assert_eq!(filter(&mut one), "(package(=a) & test(=tests::red))");
    assert_eq!(
        filter(&mut all),
        "(package(=a) & test(=tests::red)) + (package(=b) & test(=tests::red))"
    );
    assert_eq!(all, one);
    for pair in [
        ["--package", "a"],
        ["--package", "b"],
        ["--target-dir", "/build"],
    ] {
        assert!(
            all.windows(2).any(|found| found == pair),
            "{pair:?}: {all:?}"
        );
    }
    assert!(all.iter().any(|text| text == "--ignore-default-filter"));

    assert_eq!(variables.get("PATH"), None, "left as it is");
    for (name, value) in [
        ("NEXTEST_PROFILE", None),
        ("NEXTEST_RUN_IGNORED", None),
        ("CARGO_BUILD_TARGET", None),
        ("RUSTFLAGS", None),
        ("NEXTEST_EXPERIMENTAL_LIBTEST_JSON", Some("1")),
        ("CARGO_ENCODED_RUSTFLAGS", Some("")),
        ("CARGO_BUILD_WARNINGS", Some("warn")),
        ("CARGO_BUILD_BUILD_DIR", Some("/build")),
        ("CARGO_TERM_QUIET", Some("false")),
        ("RUSTC_WRAPPER", Some("")),
        ("RUST_TEST_THREADS", Some("2")),
    ] {
        assert_eq!(
            variables.get(name),
            Some(&value.map(str::to_owned)),
            "{name}"
        );
    }
}
