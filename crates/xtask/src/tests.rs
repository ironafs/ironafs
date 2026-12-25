// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests for xtask diagnostics.

use super::Error::{self, Rules, SelfTest, Unverified};
use super::refusals;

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
fn output_limit_names_command_and_limit_and_exits_with_status_1() {
    let error = Error::OutputLimit {
        command: "cargo metadata",
        limit: 16,
    };
    assert_eq!(
        error.to_string(),
        "cargo metadata printed more than 16 bytes"
    );
    assert_eq!(error.exit_code(), 1);
    let wrapped = Error::could_not_run("check-deps")(error);
    assert_eq!(wrapped.exit_code(), 2);
    assert_eq!(
        wrapped.to_string(),
        "check-deps verified nothing, for 1 reasons:\n  cargo metadata printed more than 16 bytes"
    );
}
