// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests for judging how one test ended from what nextest printed.

use super::super::record::Plant;
use super::{Ended, Outcome};

const BUILT: &str = "   Compiling a v0.0.0 (/copy/crates/a)\n    Finished `test` profile\n";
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
        judged(Some(0), &format!("{STARTED}\n{OK}\n"), BUILT),
        Outcome::Passed
    );
    assert_eq!(
        judged(Some(100), &format!("{STARTED}\n{PANICKED}\n"), BUILT),
        Outcome::Panicked("crates/a/src/tests.rs:2:20".to_owned())
    );
}

#[test]
fn outcome_of_a_run_that_tested_nothing_is_unproven() {
    for (code, stderr, reason) in [
        (Some(4), BUILT, "no test ran"),
        (
            Some(101),
            "error[E0425]: cannot find value `y`\nerror: could not compile `a`\n",
            "the build failed: error[E0425]: cannot find value `y`",
        ),
        (Some(96), BUILT, "nextest ended with Some(96)"),
        (None, BUILT, "nextest ended with None"),
    ] {
        // The panic shows that the exit code alone decides here.
        assert_eq!(judged(code, PANICKED, stderr), unproven(reason));
    }
}

#[test]
fn outcome_without_a_rebuild_is_unproven() {
    for stderr in ["", "   Compiling a-b v0.0.0 (/copy/crates/a-b)\n"] {
        assert_eq!(
            judged(Some(100), PANICKED, stderr),
            unproven("a was not rebuilt")
        );
    }
}

#[test]
fn outcome_of_a_failure_without_a_panic_is_unproven() {
    let stopped = PANICKED.replace(
        r#""exec_time""#,
        r#""reason":"time limit exceeded","exec_time""#,
    );
    assert_eq!(
        judged(Some(100), &stopped, BUILT),
        unproven("the test was stopped: time limit exceeded")
    );
    let silent = r#"{"type":"test","event":"failed","name":"a::a$tests::red","stdout":""}"#;
    assert_eq!(
        judged(Some(100), silent, BUILT),
        unproven("the test failed without a panic")
    );
}

#[test]
fn outcome_takes_no_quoted_panic_for_a_panic() {
    let quoted = PANICKED.replace(
        "assertion failed",
        "left: thread 't' (1) panicked at b.rs:1:1:",
    );
    assert_eq!(
        judged(Some(100), &quoted, BUILT),
        Outcome::Panicked("crates/a/src/tests.rs:2:20".to_owned())
    );
    let printed = PANICKED.replace("thread 'tests", "saw thread 'tests");
    assert_eq!(
        judged(Some(100), &printed, BUILT),
        unproven("the test failed without a panic")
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
            judged(Some(100), &other, BUILT),
            unproven("no test of this name ran"),
            "{other}"
        );
        assert_eq!(
            judged(Some(100), &format!("{other}\n{OK}"), BUILT),
            Outcome::Passed,
            "{other}"
        );
    }
}

#[test]
fn outcome_of_a_report_that_contradicts_itself_is_unproven() {
    assert_eq!(
        judged(Some(100), &format!("{OK}\n{PANICKED}"), BUILT),
        unproven("2 tests of this name ran")
    );
    assert_eq!(
        judged(Some(0), PANICKED, BUILT),
        unproven("the test failed but the run did not")
    );
    assert_eq!(
        judged(Some(100), &format!("{PANICKED}\nplain text"), BUILT),
        unproven("unreadable test report: expected a value at byte 0")
    );
}
