// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests for the lines written by the dependency self-test.

use std::io::ErrorKind;

use super::report;
use crate::Error;

#[test]
fn report_writes_each_line_with_a_newline() {
    let mut output = Vec::new();
    report(&mut output, "passed: clean").unwrap();
    let case = "build script";
    let finding = "unexpected target";
    report(&mut output, format_args!("caught: {case}: {finding}")).unwrap();
    assert_eq!(
        output,
        b"passed: clean\ncaught: build script: unexpected target\n"
    );
}

#[test]
fn report_fails_when_only_the_newline_does_not_fit() {
    let mut bytes = [0; 4];
    let error = report(&mut bytes.as_mut_slice(), "case").unwrap_err();
    assert_eq!(&bytes, b"case");
    let Error::Io { operation, source } = error else {
        panic!("expected a report write error, got {error:?}");
    };
    assert_eq!(operation, "report check-deps self-test");
    assert_eq!(source.kind(), ErrorKind::WriteZero);
}
