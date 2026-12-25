// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests for the coverage command around the tool.

use std::ffi::OsStr;
use std::fs;
use std::path::Path;

use super::scope::Scope;
use super::{EXPORT_LIMIT, check_job, read_export, run, tool};
use crate::fixture;

/// Continuous integration runs the self-test and the check of the
/// repository's own crates and list through this test.
#[test]
fn self_test_accepts_the_repository_and_catches_every_planted_case() {
    let mut output = Vec::new();
    run(true, &mut output).unwrap();
    let output = String::from_utf8(output).unwrap();
    assert!(
        output.ends_with("coverage --self-test: 25 planted cases failed as planted\n"),
        "{output}"
    );
}

#[test]
fn job_check_accepts_only_the_jobs_value() {
    check_job(Some(OsStr::new("1"))).unwrap();
    for value in [None, Some(OsStr::new("")), Some(OsStr::new("true"))] {
        let error = check_job(value).unwrap_err();
        assert_eq!(
            error.to_string(),
            "coverage found 1 violations:\n  the tool runs only in the nightly coverage job, \
             which sets IRONAFS_COVERAGE_JOB=1"
        );
    }
}

#[test]
fn tool_command_runs_nextest_without_retries_branches_or_doc_tests() {
    let mut scope = Scope {
        packages: Vec::new(),
        libraries: Vec::new(),
        excluded: [
            "crates/a/src/b.rs".to_owned(),
            "crates/c/src/d.rs".to_owned(),
        ]
        .into(),
        generated: &[],
    };
    let arguments = |scope: &Scope| {
        let command = tool(Path::new("root"), scope, Path::new("out.json"));
        assert_eq!(command.get_program(), "cargo");
        assert_eq!(command.get_current_dir(), Some(Path::new("root")));
        let arguments: Vec<_> = command.get_args().map(|it| it.to_str().unwrap()).collect();
        arguments.join(" ")
    };
    let measure = "llvm-cov nextest --workspace --locked --no-cfg-coverage --json \
                   --summary-only --output-path out.json";
    let nextest = "--profile ci --retries 0 --no-tests fail";
    assert_eq!(
        arguments(&scope),
        format!(
            "{measure} --ignore-filename-regex \
             /(crates/a/src/b[.]rs|crates/c/src/d[.]rs)$ {nextest}"
        )
    );
    scope.excluded.clear();
    assert_eq!(arguments(&scope), format!("{measure} {nextest}"));
}

#[test]
fn read_export_refuses_an_oversized_or_non_text_file() {
    let dir = fixture::test_dir("coverage-read-export").unwrap();
    let path = dir.join("export.json");
    let read = |bytes: &[u8]| {
        fs::write(&path, bytes).unwrap();
        read_export(&path).map_err(|error| error.to_string())
    };
    let full = vec![b' '; EXPORT_LIMIT];
    assert_eq!(read(&full).unwrap().len(), EXPORT_LIMIT);
    assert_eq!(
        read(&[full.as_slice(), b" "].concat()).unwrap_err(),
        "coverage found 1 violations:\n  the export is larger than 4194304 bytes"
    );
    assert_eq!(
        read(b"\xff").unwrap_err(),
        "coverage found 1 violations:\n  the export is not UTF-8"
    );
    fixture::remove_dir(&dir).unwrap();
}
