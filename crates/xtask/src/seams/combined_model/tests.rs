// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The assembled boundary and the verdict for each exact runner outcome.

use super::*;

const CASE: &str = "model::case";
const OTHER: &str = "ordinary::model::case";
const FOUND: &str = "model::case: test\nordinary::model::case: test\n";
const PASSED: &str = "test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 1 filtered out";

fn result(success: bool, stdout: &str) -> Ran {
    Ran {
        success,
        code: Some(if success { 0 } else { 101 }),
        stdout: stdout.as_bytes().to_vec(),
        stderr: Vec::new(),
    }
}

fn check_runner(expected: &[&str], list: &str, ran: &Ran) -> (Result<(), Error>, Vec<Vec<String>>) {
    let mut calls = Vec::new();
    let verdict = run_cases(expected, |args| {
        calls.push(args.iter().map(|arg| (*arg).to_owned()).collect());
        Ok(if args.contains(&"--list") {
            result(true, list)
        } else {
            ran.clone()
        })
    });
    (verdict, calls)
}

fn runner_refuses(list: &str, ran: &Ran, message: &str) {
    let (result, _) = check_runner(&[CASE], list, ran);
    assert_eq!(crate::refusals(CHECK, result).unwrap(), [message]);
}

#[test]
fn assembled_model_shares_module_identity_and_refuses_non_test_builds() {
    let (workspace, packages) = metadata::offline_graph().unwrap();
    let mut output = Vec::new();
    run(&workspace, &packages, &mut output).unwrap();
    let shown = String::from_utf8(output).unwrap();
    assert_eq!(
        shown,
        "check-seams: 95 exact combined directory model case(s) passed; both non-test builds refused\n"
    );
}

#[test]
fn the_qualification_boundary_includes_attributes_and_the_test_child() {
    let tokens = |source: &str| source_tokens(source).unwrap();
    require_qualification(&tokens(QUALIFICATION)).unwrap();
    for changed in [
        QUALIFICATION.replace("#[cfg(test)]", "#[cfg(not(test))]"),
        format!("#![cfg_attr(not(test), allow(dead_code))] {QUALIFICATION}"),
        QUALIFICATION.replace("#[derive(Debug)]", "#[derive(Debug, Default)]"),
    ] {
        assert_eq!(
            crate::refusals(CHECK, require_qualification(&tokens(&changed))).unwrap(),
            ["the promise qualification module changed"]
        );
    }
    for (name, pin) in [
        ("proof", PROOF_MODULE),
        ("qualification", QUALIFICATION_MODULE),
    ] {
        require_module(&tokens(pin), name, pin).unwrap();
        for changed in [
            format!("#[path = \"elsewhere.rs\"] {pin}"),
            format!("#[cfg(test)] {pin}"),
        ] {
            assert_eq!(
                crate::refusals(CHECK, require_module(&tokens(&changed), name, pin)).unwrap(),
                [format!("changed module declaration for {name}")]
            );
        }
    }
}

#[test]
fn source_copy_rejects_an_occupied_destination() {
    with_fresh_dir(&std::env::temp_dir(), "model-copy", |dir| {
        let first = dir.join("first.rs");
        let second = dir.join("second.rs");
        let destination = dir.join("staged.rs");
        write_file(&first, "first")?;
        write_file(&second, "second")?;
        copy_exact(&first, &destination)?;
        assert!(copy_exact(&second, &destination).is_err());
        assert_eq!(fs::read(&destination).unwrap(), b"first");
        Ok(())
    })
    .unwrap();
}

#[test]
fn source_staging_refuses_drift_in_client_module_declarations() {
    with_fresh_dir(&std::env::temp_dir(), "model-root", |dir| {
        let lib = dir.join("crates/ironafs-client/src/lib.rs");
        write_file(&lib, "mod unexpected;")?;
        let result = stage_sources(dir, &dir.join("model"));
        assert_eq!(
            crate::refusals(CHECK, result)?,
            ["client root module declarations changed"]
        );
        Ok(())
    })
    .unwrap();
}

#[test]
fn the_normal_cache_dependency_is_reserved_for_the_dependent_control() {
    let (workspace, packages) = metadata::offline_graph().unwrap();
    let packages = array(&packages, "packages").unwrap();
    let input = |name| {
        packages
            .iter()
            .find(|package| string(package, "name").ok() == Some(name))
            .unwrap()
    };
    let (normal, dev, dependent) =
        dependencies(&workspace.root, input(CLIENT), input(CACHE)).unwrap();
    assert!(!normal.contains(CACHE));
    assert!(!dev.contains(CACHE));
    assert!(dev.starts_with(SUPPORT));
    assert!(dependent.starts_with(CACHE));
}

#[test]
fn only_named_cases_are_run_with_exact_filters() {
    let (verdict, calls) = check_runner(&[CASE, OTHER], FOUND, &result(true, PASSED));
    verdict.unwrap();
    assert_eq!(
        calls,
        [
            vec!["--list", "--format", "terse"],
            vec!["--exact", "--format", "terse", CASE],
            vec!["--exact", "--format", "terse", OTHER],
        ]
    );
}

#[test]
fn an_empty_expected_list_is_refused_before_invocation() {
    let (verdict, calls) = check_runner(&[], FOUND, &result(true, PASSED));
    assert_eq!(
        crate::refusals(CHECK, verdict).unwrap(),
        ["no expected model cases"]
    );
    assert_eq!(calls, Vec::<Vec<String>>::new());
}

#[test]
fn a_missing_name_is_refused_even_when_a_substring_matches() {
    runner_refuses(
        "ordinary::model::case: test\n",
        &result(true, PASSED),
        "missing model case model::case",
    );
}

#[test]
fn a_named_case_with_zero_matches_is_refused() {
    runner_refuses(
        FOUND,
        &result(
            true,
            "test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 2 filtered out",
        ),
        "expected one passing run of model::case",
    );
}

#[test]
fn an_ignored_name_is_refused() {
    runner_refuses(
        FOUND,
        &result(
            true,
            "test result: ok. 0 passed; 0 failed; 1 ignored; 0 measured; 1 filtered out",
        ),
        "ignored model case model::case",
    );
}

#[test]
fn a_failed_name_is_refused() {
    runner_refuses(
        FOUND,
        &result(
            false,
            "test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1 filtered out",
        ),
        "failed model case model::case",
    );
}
