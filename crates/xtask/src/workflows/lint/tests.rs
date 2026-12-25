// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Workflow lint must prove completion for each named input.

use std::path::Path;

use super::self_test::CLEAN;
use super::{Command, DIRECTORY, Error, completed, fixture, invoke};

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

/// Stands in for actionlint and for `ShellCheck`. Beside `.github` it
/// appends the files of each lint call to `calls`, and answers with the
/// `status`, `stdout` and `stderr` files planted for the one file given. It
/// refuses any other number of files.
const STAND_IN: &str = r#"
use std::io::Write;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() == 1 {
        println!("stand-in");
        return;
    }
    let files: Vec<&String> = args.iter().skip_while(|arg| *arg != "-shellcheck").skip(2).collect();
    let mut calls = std::fs::OpenOptions::new().create(true).append(true).open("calls").unwrap();
    writeln!(calls, "{files:?}").unwrap();
    let [file] = files[..] else {
        eprintln!("not one file");
        std::process::exit(3);
    };
    let name = std::path::Path::new(file).file_name().unwrap().to_str().unwrap();
    let answer = |kind: &str| std::fs::read_to_string(format!("{name}.{kind}")).unwrap();
    print!("{}", answer("stdout"));
    eprint!("{}", answer("stderr"));
    std::process::exit(answer("status").parse().unwrap());
}
"#;

/// What the stand-in answers for one workflow file.
struct Answer {
    name: &'static str,
    status: i32,
    stdout: String,
    stderr: String,
}

fn path_of(name: &str) -> String {
    let path = Path::new(DIRECTORY).join(name);
    path.to_str().unwrap().to_owned()
}

fn clean(name: &'static str) -> Answer {
    Answer {
        name,
        status: 0,
        stdout: String::new(),
        stderr: DONE.replace(FILE, &path_of(name)) + "\n",
    }
}

fn finding(name: &'static str) -> Answer {
    Answer {
        status: 1,
        stdout: format!("{name}: planted finding\n"),
        ..clean(name)
    }
}

/// Lints the answers' files with the stand-in, requires one call for each
/// file in order, and returns the result and what was written after the
/// tools' versions.
#[track_caller]
fn lint(case: &str, answers: &[Answer]) -> (Result<(), Error>, String) {
    let root = fixture::test_dir(case).unwrap();
    let source = root.join("stand-in.rs");
    fixture::write_file(&source, STAND_IN).unwrap();
    let tool = root.join(format!("stand-in{}", std::env::consts::EXE_SUFFIX));
    let built = Command::new("rustc")
        .args(["--edition", "2024", "-o"])
        .arg(&tool)
        .arg(&source)
        .output()
        .unwrap();
    assert!(
        built.status.success(),
        "{}",
        String::from_utf8_lossy(&built.stderr)
    );
    for answer in answers {
        fixture::write_file(&root.join(path_of(answer.name)), CLEAN).unwrap();
        for (kind, text) in [
            ("status", &answer.status.to_string()),
            ("stdout", &answer.stdout),
            ("stderr", &answer.stderr),
        ] {
            fixture::write_file(&root.join(format!("{}.{kind}", answer.name)), text).unwrap();
        }
    }

    let mut output = Vec::new();
    let result = invoke(&root, &tool, &tool, Path::new("unread.yaml"), &mut output);

    let calls = std::fs::read_to_string(root.join("calls")).unwrap();
    let expected: Vec<_> = answers
        .iter()
        .map(|answer| format!("{:?}", [path_of(answer.name)]))
        .collect();
    assert_eq!(calls.lines().collect::<Vec<_>>(), expected);
    fixture::remove_dir(&root).unwrap();
    let output = String::from_utf8(output).unwrap();
    let written = output.strip_prefix("actionlint stand-in\nstand-in\n");
    (result, written.unwrap().to_owned())
}

#[test]
fn workflow_lint_checks_each_file_once_in_a_process_of_its_own() {
    let names = ["first.yml", "second.yaml", "third.yml"];
    let (result, written) = lint("lint-each-file-once", &names.map(clean));

    assert!(matches!(result, Ok(())), "{result:?}");
    let expected = names.map(|name| format!("lint-workflows: {}: zero findings\n", path_of(name)));
    assert_eq!(written, expected.concat());
}

#[test]
fn workflow_lint_reports_the_findings_of_every_file() {
    let answers = [
        finding("first.yml"),
        clean("second.yaml"),
        finding("third.yml"),
    ];
    let (result, written) = lint("lint-all-findings", &answers);

    let Err(Error::Rules { violations, .. }) = result else {
        panic!("expected findings: {result:?}");
    };
    assert_eq!(
        violations,
        ["first.yml: planted finding", "third.yml: planted finding"]
    );
    assert_eq!(written, "");
}

#[test]
fn workflow_lint_names_no_file_clean_when_a_later_one_is_not_proved_clean() {
    let (result, written) = lint(
        "lint-later-finding",
        &[clean("first.yml"), finding("second.yaml")],
    );
    assert!(
        matches!(&result, Err(Error::Rules { violations, .. })
            if *violations == ["second.yaml: planted finding"]),
        "{result:?}"
    );
    assert_eq!(written, "");

    let silent = Answer {
        stderr: String::new(),
        ..clean("second.yaml")
    };
    let (result, written) = lint("lint-later-silence", &[clean("first.yml"), silent]);
    assert!(
        matches!(result, Err(Error::UnexpectedOutput("actionlint"))),
        "{result:?}"
    );
    assert_eq!(
        written,
        format!(
            "lint-workflows: {}: unexpected output from actionlint\n",
            path_of("second.yaml")
        )
    );
}

#[test]
fn workflow_lint_reports_a_finding_and_a_tool_failure_in_either_order() {
    let failure = |name| Answer {
        status: 2,
        stderr: "planted failure\n".to_owned(),
        ..clean(name)
    };
    for (case, answers, failed, found) in [
        (
            "lint-finding-first",
            [finding("first.yml"), failure("second.yaml")],
            "second.yaml",
            "first.yml",
        ),
        (
            "lint-failure-first",
            [failure("first.yml"), finding("second.yaml")],
            "first.yml",
            "second.yaml",
        ),
    ] {
        let (result, written) = lint(case, &answers);

        let Err(error) = result else {
            panic!("{case}: expected the finding: {result:?}");
        };
        assert_eq!(error.exit_code(), 1, "{case}");
        let failed = format!("{}: actionlint failed with ", path_of(failed));
        let found = format!("{found}: planted finding");
        let Error::Rules { violations, .. } = error else {
            panic!("{case}: expected the finding: {error:?}");
        };
        assert!(
            matches!(violations.as_slice(), [finding, failure]
                if *finding == found && failure.starts_with(&failed)),
            "{case}: {violations:?}"
        );
        assert!(
            written.starts_with(&format!("planted failure\n\nlint-workflows: {failed}")),
            "{case}: {written}"
        );
        assert!(!written.contains("planted finding"), "{case}: {written}");
    }
}

#[test]
fn workflow_lint_verifies_nothing_without_a_workflow() {
    let root = fixture::test_dir("lint-no-workflow").unwrap();
    std::fs::create_dir_all(root.join(DIRECTORY)).unwrap();
    let missing = root.join("missing");

    let error = invoke(&root, &missing, &missing, &missing, &mut Vec::new()).unwrap_err();

    let empty = "empty workflow inventory";
    assert!(
        matches!(&error, Error::Unverified { reasons, .. } if *reasons == [empty]),
        "{error:?}"
    );
    assert_eq!(error.exit_code(), 2);
    fixture::remove_dir(&root).unwrap();
}

#[test]
fn workflow_lint_refuses_a_mixed_summary_line_from_a_successful_run() {
    let summary = clean("ci.yml").stderr;
    for (case, stderr) in [
        ("lint-doubled-prefix", format!("verbose: {summary}")),
        ("lint-missing-prefix", summary.replace("verbose: ", "")),
    ] {
        let mixed = Answer {
            stderr,
            ..clean("ci.yml")
        };
        let (result, written) = lint(case, &[mixed]);
        assert!(
            matches!(result, Err(Error::UnexpectedOutput("actionlint"))),
            "{case}: {result:?}"
        );
        assert!(!written.contains("zero findings"), "{case}: {written}");
    }

    let (result, written) = lint("lint-clean-summary", &[clean("ci.yml")]);
    assert!(matches!(result, Ok(())), "{result:?}");
    assert_eq!(
        written,
        format!("lint-workflows: {}: zero findings\n", path_of("ci.yml"))
    );
}
