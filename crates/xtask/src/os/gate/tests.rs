// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests for the reading and judging of the target gate.

use super::{
    ACCEPTED, Expected, GATE_ERROR, Run, cargo_refusal, judge, list_problems, listed,
    script_executed,
};

const SCRIPT: &str = "//! Docs.\nconst TARGETS: [&str; 2] = [\n    \"x86_64-unknown-linux-gnu\",\n    \
                      \"aarch64-apple-darwin\",\n];\nfn main() {}\n";

#[test]
fn listed_reads_the_targets_constant() {
    assert_eq!(
        listed(SCRIPT).unwrap(),
        ["x86_64-unknown-linux-gnu", "aarch64-apple-darwin"]
    );
}

#[test]
fn listed_refuses_a_script_without_a_plain_list() {
    assert_eq!(
        listed("fn main() {}\n"),
        Err("the build script has no `const TARGETS`".to_owned())
    );
    let non_triple =
        "line 4: `const TARGETS` holds something other than plain target triples".to_owned();
    assert_eq!(
        listed(&SCRIPT.replace("\"aarch64-apple-darwin\"", "OTHER")),
        Err(non_triple.clone())
    );
    assert_eq!(
        listed(&SCRIPT.replace("aarch64-apple-darwin", "aarch64-apple-darwin\\n")),
        Err(non_triple)
    );
    assert_eq!(
        listed(&SCRIPT.replace("= [", "= &[")),
        Err("`const TARGETS` is not an array literal".to_owned())
    );
}

#[test]
fn list_problems_names_each_missing_extra_and_repeated_triple() {
    let reference = ["a-b-c", "d-e-f"];
    let owned = |items: &[&str]| {
        items
            .iter()
            .map(|item| (*item).to_owned())
            .collect::<Vec<_>>()
    };
    assert_eq!(
        list_problems(&owned(&["d-e-f", "a-b-c"]), &reference),
        Vec::<String>::new()
    );
    let found = list_problems(&owned(&["a-b-c", "x-y-z", "a-b-c"]), &reference);
    assert_eq!(found.len(), 3, "{found:?}");
    assert!(
        found
            .iter()
            .any(|problem| problem.starts_with("d-e-f: in ADR"))
    );
    assert!(
        found
            .iter()
            .any(|problem| problem.starts_with("x-y-z: in the build"))
    );
    assert!(found.iter().any(|problem| problem.contains("named twice")));
}

fn refused(line: &str) -> Run {
    let mut stdout = ACCEPTED.to_vec();
    stdout.extend_from_slice(line.as_bytes());
    Run {
        success: false,
        stdout,
    }
}

#[test]
fn judge_accepts_only_success_with_the_rerun_rule_alone() {
    let ok = Run {
        success: true,
        stdout: ACCEPTED.to_vec(),
    };
    assert_eq!(judge(&ok, &Expected::Accept), None);
    let more = Run {
        success: true,
        stdout: b"cargo::rerun-if-changed=build.rs\ncargo::rerun-if-changed=src\n".to_vec(),
    };
    assert_eq!(
        judge(&more, &Expected::Accept),
        Some(
            "the gate did not accept it with only its rerun rule (success: true, output: \
             \"cargo::rerun-if-changed=build.rs\\ncargo::rerun-if-changed=src\\n\")"
                .to_owned()
        )
    );
    let none = Run {
        success: true,
        stdout: Vec::new(),
    };
    assert_eq!(
        judge(&none, &Expected::Accept),
        Some(
            "the gate did not accept it with only its rerun rule (success: true, output: \"\")"
                .to_owned()
        )
    );
    let failed = Run {
        success: false,
        stdout: ACCEPTED.to_vec(),
    };
    assert_eq!(
        judge(&failed, &Expected::Accept),
        Some(
            "the gate did not accept it with only its rerun rule (success: false, output: \
             \"cargo::rerun-if-changed=build.rs\\n\")"
                .to_owned()
        )
    );
}

#[test]
fn judge_refusal_needs_one_escaped_line_naming_the_value_and_the_point() {
    let shown = "\"x\\ny\"";
    let expected = Expected::Refuse {
        shown,
        hidden: b"\ny",
    };
    let wrong_refusal = |run: &Run| {
        Some(format!(
            "the gate did not refuse it with one {GATE_ERROR} line naming {shown} and \
             point 5.3, after only its rerun rule (output: {:?})",
            String::from_utf8_lossy(&run.stdout)
        ))
    };
    let good = format!("cargo::error={GATE_ERROR} {shown}: ADR 0005, point 5.3\n");
    assert_eq!(judge(&refused(&good), &expected), None);
    // Printed raw, the hidden bytes leak; even without hidden bytes, the
    // line break splits the refusal.
    let raw = format!("cargo::error={GATE_ERROR} \"x\ny\": ADR 0005, point 5.3\n");
    let raw = refused(&raw);
    assert_eq!(
        judge(&raw, &expected),
        Some("the gate's output holds the value's raw bytes".to_owned())
    );
    assert_eq!(
        judge(&raw, &Expected::Refuse { shown, hidden: &[] }),
        wrong_refusal(&raw)
    );
    // Two refusal lines, or none.
    let twice = refused(&format!("{good}{good}"));
    assert_eq!(judge(&twice, &expected), wrong_refusal(&twice));
    let none = refused("");
    assert_eq!(judge(&none, &expected), wrong_refusal(&none));
    // Another message, or no point named.
    let other = refused(&format!("cargo::error=no {shown} point 5.3\n"));
    assert_eq!(judge(&other, &expected), wrong_refusal(&other));
    let no_point = refused(&format!("cargo::error={GATE_ERROR} {shown}\n"));
    assert_eq!(judge(&no_point, &expected), wrong_refusal(&no_point));
    // A refusal with a successful exit is an acceptance.
    let mut accepted = refused(&good);
    accepted.success = true;
    assert_eq!(
        judge(&accepted, &expected),
        Some("the gate accepted it".to_owned())
    );
}

#[test]
fn judge_refusal_refuses_output_holding_the_hidden_bytes() {
    let expected = Expected::Refuse {
        shown: "not UTF-8",
        hidden: b"\xff",
    };
    let good = format!("cargo::error={GATE_ERROR} not UTF-8: ADR 0005, point 5.3\n");
    assert_eq!(judge(&refused(&good), &expected), None);
    let mut leaked = refused(&good);
    leaked.stdout.insert(ACCEPTED.len() + 3, 0xff);
    assert_eq!(
        judge(&leaked, &expected),
        Some("the gate's output holds the value's raw bytes".to_owned())
    );
}

fn refusal(target: &str) -> String {
    format!(
        "   Compiling ironafs-os v0.0.0 (/w/crates/ironafs-os)\n\
         error: failed to run custom build command for `ironafs-os v0.0.0 (/w/crates/ironafs-os)`\n\
         \nCaused by:\n  process didn't exit successfully: `build-script-build` (exit status: 1)\n\
         \x20 --- stdout\n  cargo::rerun-if-changed=build.rs\n\
         \x20 cargo::error={GATE_ERROR} \"{target}\": ADR 0005, point 5.3\n"
    )
}

fn cargo_refusal_error(first: &str) -> Result<(), String> {
    Err(format!(
        "Cargo's build did not fail in the build script with the gate's message in its \
         output: {first}"
    ))
}

#[test]
fn cargo_refusal_needs_the_gate_s_message_in_the_failed_script_s_output() {
    let target = "arm64e-apple-darwin";
    let refused = refusal(target);
    let build_error =
        "error: failed to run custom build command for `ironafs-os v0.0.0 (/w/crates/ironafs-os)`";
    assert_eq!(cargo_refusal(&refused, target), Ok(()));
    assert_eq!(
        cargo_refusal(&refused, "aarch64-oe-linux-gnu"),
        cargo_refusal_error(build_error)
    );
    let later = "error[E0463]: can't find crate for `core`\n";
    assert_eq!(
        cargo_refusal(later, target),
        cargo_refusal_error("error[E0463]: can't find crate for `core`")
    );
    assert_eq!(
        cargo_refusal(&format!("{refused}{later}"), target),
        cargo_refusal_error(build_error)
    );
    let guard = "error: ironafs-os builds only for the targets of ADR 0005, point 5.3\n";
    assert_eq!(
        cargo_refusal(guard, target),
        cargo_refusal_error(guard.trim_end())
    );
}

#[test]
fn cargo_refusal_refuses_the_message_outside_the_script_s_standard_output() {
    let target = "arm64e-apple-darwin";
    let directive = format!("cargo::error={GATE_ERROR} \"{target}\": ADR 0005, point 5.3");
    let build_error =
        "error: failed to run custom build command for `ironafs-os v0.0.0 (/w/crates/ironafs-os)`";
    // Printed by the script on its standard error.
    let on_stderr = refusal(target)
        .replace(&format!("  {directive}\n"), "")
        .replace(
            "  cargo::rerun-if-changed=build.rs\n",
            &format!("  cargo::rerun-if-changed=build.rs\n  --- stderr\n  {directive}\n"),
        );
    assert_eq!(
        cargo_refusal(&on_stderr, target),
        cargo_refusal_error(build_error)
    );
    // The right text, but in another package's failed script.
    let other = refusal(target).replace("`ironafs-os v0.0.0", "`other v0.0.0");
    let other_error =
        "error: failed to run custom build command for `other v0.0.0 (/w/crates/ironafs-os)`";
    assert_eq!(
        cargo_refusal(&other, target),
        cargo_refusal_error(other_error)
    );
    // The right text outside any build-script diagnostic, beside the
    // crate's failure for another reason.
    let unrelated = format!(
        "warning: {directive}\nerror: failed to run custom build command for `ironafs-os v0.0.0 \
         (/w)`\n\nCaused by:\n  could not execute process `build-script-build`\n"
    );
    let unrelated_error = "error: failed to run custom build command for `ironafs-os v0.0.0 (/w)`";
    assert_eq!(
        cargo_refusal(&unrelated, target),
        cargo_refusal_error(unrelated_error)
    );
    // A script that writes only to its standard error, a stdout marker
    // among what it writes.
    let marker = refusal(target).replace(
        "  --- stdout\n  cargo::rerun-if-changed=build.rs\n",
        "  --- stderr\n  --- stdout\n",
    );
    assert_eq!(
        cargo_refusal(&marker, target),
        cargo_refusal_error(build_error)
    );
}

#[test]
fn script_executed_reads_cargo_s_report_of_the_crate_s_script() {
    const ID: &str = "path+file:///w/crates/ironafs-os#0.0.0";
    let executed =
        format!("{{\"reason\":\"build-script-executed\",\"package_id\":\"{ID}\",\"env\":[]}}\n");
    assert!(script_executed(&executed, ID));
    assert!(!script_executed(
        &executed.replace("ironafs-os", "other"),
        ID
    ));
    // Another package, under a path that holds the crate's name.
    let unrelated = executed.replace(ID, "path+file:///w/crates/ironafs-os/vendor/other#0.1.0");
    assert!(!script_executed(&unrelated, ID));
    assert!(!script_executed(
        "{\"reason\":\"build-finished\",\"success\":false}\n",
        ID
    ));
}
