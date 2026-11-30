// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests for xtask diagnostics.

use super::Error::{self, SelfTest};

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
