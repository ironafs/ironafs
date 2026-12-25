// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests for judging how one test ended from what nextest printed.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::time::Duration;

use super::super::record::Plant;
use super::{Ended, Outcome, command, write_config};
use crate::fixture::{remove_dir, test_dir, write_file};

const ENDED: &str = "        FAIL [   0.010s] (1/1) a tests::red\n  stdout ───\n\n";
const FAILED: &str = "        FAIL [   0.010s] (1/1) a tests::red\n  stdout ───\n\n    \
    running 1 test\n    test tests::red ... FAILED\n";
const STARTED: &str = r#"{"type":"test","event":"started","name":"a::a$tests::red"}"#;
const OK: &str = r#"{"type":"test","event":"ok","name":"a::a$tests::red","exec_time":0.01}"#;
const RED: &str =
    r#"{"type":"test","event":"failed","name":"a::a$tests::red","exec_time":0.01,"stdout":"no\n"}"#;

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
        stdout: stdout.into(),
        stderr: stderr.to_owned(),
    }
    .outcome(&plant())
}

fn unproven(reason: &str) -> Outcome {
    Outcome::Unproven(reason.to_owned())
}

/// The output of a failed test that printed `line` before the harness's own.
fn after_printed(line: &str) -> String {
    format!("{ENDED}    {line}\n    test tests::red ... FAILED\n")
}

#[test]
fn outcome_is_what_the_report_and_the_harness_agree_on() {
    assert_eq!(
        judged(Some(0), &format!("{STARTED}\n{OK}\n"), FAILED),
        Outcome::Passed
    );
    for stderr in [
        FAILED.to_owned(),
        // Without nextest's count, in a binary with a name of its own.
        FAILED.replace("(1/1) a ", "a::it "),
        format!("{ENDED}    test tests::red - should panic ... FAILED\n"),
        // What the test printed last shares the harness's line.
        format!("{ENDED}    xtest tests::red ... FAILED\n"),
        format!("{ENDED}    WARN [0] b test tests::red ... FAILED\n"),
        // Lines the test printed that only resemble nextest's own.
        after_printed("info [   0.010s] b tests::red"),
        after_printed("INFO [12] b tests::red"),
        after_printed("INFO [days] b tests::red"),
        after_printed("INFO [   0.010s] b tests::red again"),
    ] {
        assert_eq!(
            judged(Some(100), &format!("{STARTED}\n{RED}\n"), &stderr),
            Outcome::Failed,
            "{stderr}"
        );
    }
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
        // The failed test shows that the exit code alone decides here.
        assert_eq!(judged(code, RED, stderr), unproven(reason));
    }
}

#[test]
fn outcome_of_a_failure_the_harness_did_not_report_is_unproven() {
    let stopped = RED.replace(
        r#""exec_time""#,
        r#""reason":"time limit exceeded","exec_time""#,
    );
    assert_eq!(
        judged(Some(100), &stopped, FAILED),
        unproven("the test was stopped: time limit exceeded")
    );
    // The test of the same name in package `b` failed as it should.
    let other = FAILED.replace(" a tests", " b tests");
    for stderr in [
        ENDED.to_owned(),
        format!("{ENDED}    test tests::red ... ok\n"),
        format!("{ENDED}    test tests::red_too ... FAILED\n"),
        format!("{ENDED}{other}"),
        format!("{other}{ENDED}"),
        // No line of nextest's, or not one on a failure, stands above it.
        "    test tests::red ... FAILED\n".to_owned(),
        FAILED.replace("FAIL [", "PASS ["),
    ] {
        assert_eq!(
            judged(Some(100), RED, &stderr),
            unproven("the harness did not report its failure on one line"),
            "{stderr}"
        );
    }
}

#[test]
fn outcome_ignores_every_other_test() {
    for other in [
        RED.replace("$tests::red", "$tests::red_too"),
        RED.replace("a::a$", "a-b::a$"),
        RED.replace(r#""type":"test""#, r#""type":"suite""#),
        RED.replace(r#""event":"failed""#, r#""event":"ignored""#),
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
        judged(Some(100), &format!("{OK}\n{RED}"), FAILED),
        unproven("2 test binaries of a have a test of this name; a plant needs one")
    );
    assert_eq!(
        judged(Some(0), RED, FAILED),
        unproven("the test failed but the run did not")
    );
    assert_eq!(
        judged(Some(100), &format!("{RED}\nplain text"), FAILED),
        unproven("unreadable test report: expected a value at byte 0")
    );
}

#[test]
fn outcome_of_a_report_that_is_not_utf_8_is_unproven() {
    // Inside a string that is not looked at, where a replacement character
    // would leave readable JSON.
    let (start, end) = RED.split_once("no").unwrap();
    let ended = Ended {
        code: Some(100),
        stdout: [start.as_bytes(), b"\xff", end.as_bytes()].concat(),
        stderr: FAILED.to_owned(),
    };
    let Outcome::Unproven(reason) = ended.outcome(&plant()) else {
        panic!("expected no result, got {ended:?}");
    };
    assert!(
        reason.starts_with("the test report is not UTF-8: "),
        "{reason}"
    );
}

#[test]
fn write_config_replaces_the_settings_of_the_workspace() {
    let tree = test_dir("plant-config").unwrap();
    let own = tree.join(".config/nextest.toml");
    write_file(&own, "[profile.default]\nretries = 1\n").unwrap();
    write_config(&tree, Duration::from_secs(60)).unwrap();
    assert_eq!(
        fs::read_to_string(&own).unwrap(),
        "[profile.default]\nretries = 0\n\
         slow-timeout = { period = \"60s\", terminate-after = 1 }\n"
    );
    remove_dir(&tree).unwrap();
}

#[test]
fn command_fixes_everything_but_the_filter() {
    let other = Plant {
        package: "b".to_owned(),
        ..plant()
    };
    let packages = ["a", "b"].into();
    let built = |plants: &[&Plant]| {
        let inherited = ["PATH", "NEXTEST", "NEXTEST_PROFILE", "nextest_Run_Ignored"];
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
        ["--test-threads", "1"],
        ["--retries", "0"],
        ["--no-tests", "fail"],
        ["--failure-output", "immediate"],
        ["--message-format", "libtest-json"],
        ["--message-format-version", "0.1"],
    ] {
        assert!(
            all.windows(2).any(|found| found == pair),
            "{pair:?}: {all:?}"
        );
    }
    for option in ["--locked", "--no-fail-fast"] {
        assert!(all.iter().any(|text| text == option), "{option}: {all:?}");
    }

    assert_eq!(variables.get("PATH"), None, "left as it is");
    for (name, value) in [
        ("NEXTEST", None),
        ("NEXTEST_PROFILE", None),
        ("nextest_Run_Ignored", None),
        ("CARGO_BUILD_TARGET", None),
        ("RUSTFLAGS", None),
        ("NEXTEST_EXPERIMENTAL_LIBTEST_JSON", Some("1")),
        ("CARGO_ENCODED_RUSTFLAGS", Some("")),
        ("CARGO_BUILD_WARNINGS", Some("warn")),
        ("CARGO_BUILD_BUILD_DIR", Some("/build")),
        ("CARGO_TERM_QUIET", Some("false")),
        ("CARGO_TERM_COLOR", Some("never")),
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
