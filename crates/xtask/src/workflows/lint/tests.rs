// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Workflow lint must prove completion for each named input.

use super::{Error, completed};

const FILE: &str = ".github/workflows/ci.yml";
const DONE: &str = "verbose: Found total 0 errors in 2 ms for .github/workflows/ci.yml";

#[test]
fn workflow_lint_requires_an_unambiguous_result_per_file() {
    for second in [DONE.to_owned(), DONE.replace("0 errors", "1 error")] {
        assert!(matches!(
            completed(&format!("{DONE}\n{second}"), FILE),
            Err(Error::UnexpectedOutput("actionlint"))
        ));
    }
}

#[test]
fn workflow_lint_refuses_a_silent_skip_or_incomplete_output() {
    for log in [
        String::new(),
        DONE.replace("ci.yml", "other.yml"),
        DONE.replace("0 errors", "2 errors"),
        format!("verbose: Rule \"shellcheck\" was disabled: executable missing\n{DONE}"),
    ] {
        assert!(
            matches!(
                completed(&log, FILE),
                Err(Error::UnexpectedOutput("actionlint"))
            ),
            "{log}"
        );
    }
    assert!(completed(DONE, FILE).is_ok());
}
