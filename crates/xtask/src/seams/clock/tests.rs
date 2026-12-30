// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Unit tests for the clock implementation source rules and their self-test.

use super::self_test::clean_clock_workspace;
use crate::seams::CHECK;
use crate::seams::census::self_test::census_output;

fn run_fixture(
    case: &'static str,
    fixture: &crate::fixture::Fixture,
) -> Result<String, crate::Error> {
    let dir = crate::fixture::test_dir(case).unwrap();
    let result = fixture
        .load(&dir, CHECK, case)
        .and_then(|workspace| census_output(&workspace));
    crate::fixture::remove_dir(&dir).unwrap();
    result
}

#[test]
fn clock_self_test_catches_every_planted_case() {
    let dir = crate::fixture::test_dir("seams-clock-self-test").unwrap();
    let mut output = Vec::new();
    let result = super::self_test::run(&dir, &mut output);
    crate::fixture::remove_dir(&dir).unwrap();
    result.unwrap();
    let report = String::from_utf8(output).unwrap();
    assert!(
        report.contains("clock rules controls passed and 33 planted cases failed as planted"),
        "{report}"
    );
}

#[test]
fn rule_a_does_not_treat_cfg_any_test_as_cfg_test_module() {
    let mut fixture = clean_clock_workspace();
    fixture.file(
        "ironafs-rx-lab",
        "src/lib.rs",
        Some(
            "#[cfg(any(test, all()))]\n\
             mod not_test_only {\n\
                 use ironafs_time::Clock;\n\
                 struct Sneaky;\n\
                 impl Clock for Sneaky {}\n\
             }\n",
        ),
    );
    let error = run_fixture("seams-clock-cfg-any-test", &fixture).unwrap_err();
    assert!(
        error
            .to_string()
            .contains("ironafs-rx-lab implements Clock outside the allowed roles"),
        "{error}"
    );
}

#[test]
fn rule_c_refuses_allow_form_and_duplicate_on_listed_place() {
    let mut allow_fixture = clean_clock_workspace();
    allow_fixture.file(
        "ironafs-client",
        "src/time.rs",
        Some(
            "#[allow(clippy::disallowed_methods)]\n\
             pub fn deadline_after(clock: &dyn Clock, from: &Stamp, d: Duration) -> Result<Deadline, DeadlineError> {\n\
                 let now = clock.sample().map_err(DeadlineError::Clock)?;\n\
                 Deadline::boot_after(&now, from, d)\n\
             }\n",
        ),
    );
    let error = run_fixture("seams-clock-allow-form", &allow_fixture).unwrap_err();
    assert!(
        error
            .to_string()
            .contains("`allow` form is not on the exact list"),
        "{error}"
    );

    let mut dup_fixture = clean_clock_workspace();
    dup_fixture.file(
        "ironafs-xdr",
        "src/encode.rs",
        Some(
            "pub trait Encode {}\n\
             pub fn encode() {}\n\
             fn write() {\n\
                 #[expect(clippy::disallowed_methods, reason = \"first\")]\n\
                 let _ = 0;\n\
                 #[expect(clippy::disallowed_methods, reason = \"second\")]\n\
                 let _ = 1;\n\
             }\n",
        ),
    );
    let error = run_fixture("seams-clock-dup-stmt", &dup_fixture).unwrap_err();
    assert!(
        error
            .to_string()
            .contains("duplicate allowance at `fn write` (statement)"),
        "{error}"
    );
}

#[test]
fn rule_c_refuses_build_script_allowance() {
    let mut fixture = clean_clock_workspace();
    fixture.file(
        "ironafs-rx-lab",
        "build.rs",
        Some(
            "#[expect(clippy::disallowed_methods, reason = \"build script\")]\n\
             fn main() {}\n",
        ),
    );
    let error = run_fixture("seams-clock-build-script", &fixture).unwrap_err();
    assert!(
        error
            .to_string()
            .contains("`fn main` (item) is not on the exact list"),
        "{error}"
    );
}
