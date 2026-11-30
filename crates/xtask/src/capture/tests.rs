// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The shared transport's typing of Cargo's lines and rustc's option forms.

use super::{Message, explicit_output, messages, response_file, split_option};
use crate::Error;

#[test]
fn messages_types_each_reason_and_reads_no_build_script_payload() {
    let stdout = br#"{"reason":"compiler-artifact","fresh":false}
{"reason":"compiler-message","message":{"level":"warning"}}
{"reason":"build-script-executed","payload":"not read"}
{"reason":"something-new"}
{"reason":"build-finished","success":true}
"#;
    let found = messages(stdout).unwrap();
    assert!(matches!(found.as_slice(), [
        Message::Artifact(_),
        Message::Compiler { level: Some(level), .. },
        Message::BuildScriptExecuted,
        Message::Other,
        Message::Finished(Some(true)),
    ] if level == "warning"));
}

#[test]
fn messages_refuses_a_line_that_is_not_json() {
    assert!(matches!(
        messages(b"{\"reason\":\"build-finished\"}\nnot json\n"),
        Err(Error::UnexpectedOutput("Cargo build messages"))
    ));
}

#[test]
fn split_option_reads_attached_and_split_forms_alike() {
    assert_eq!(
        split_option("--cfg=feature=\"x\""),
        ("--cfg", Some("feature=\"x\""))
    );
    assert_eq!(split_option("--cfg"), ("--cfg", None));
    assert_eq!(
        split_option("-Cextra-filename=-1"),
        ("-C", Some("extra-filename=-1"))
    );
    assert_eq!(split_option("-C"), ("-C", None));
    assert_eq!(
        split_option("-Ldependency=/d"),
        ("-L", Some("dependency=/d"))
    );
    assert_eq!(split_option("src/lib.rs"), ("src/lib.rs", None));
}

#[test]
fn forbidden_words_are_read_alike_by_both_readers() {
    for word in ["-o", "-o/b/out"] {
        assert!(explicit_output(word));
    }
    for word in ["--out-dir", "--out-dir=/b", "-C", "/b/-o"] {
        assert!(!explicit_output(word));
    }
    assert!(response_file("@/b/args"));
    assert!(!response_file("-C"));
}

#[test]
fn a_session_s_policy_matches_its_place_by_value() {
    use std::path::Path;
    let fault_place = Path::new("/p/A/build/capture-1-0");
    let wipe_place = Path::new("/p/library/build/capture-1-0");
    assert!(super::policy_fits_place(super::EVERY, fault_place));
    assert!(super::policy_fits_place("library", wipe_place));
    assert!(!super::policy_fits_place(super::EVERY, wipe_place));
    assert!(!super::policy_fits_place("library", fault_place));
}
