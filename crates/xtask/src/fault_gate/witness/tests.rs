// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The receipts of builds A, B and C on recorded inputs: one passing form
//! of each, and each refusal.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use super::{
    Build, Compilation, Expect, artifact, compilation, is_probe, outputs, run_receipt,
    same_settings, stream,
};
use crate::json;

const HOST: &str = "aarch64-apple-darwin";
const ID: &str = "path+file:///w/crates/ironafs-disk#0.0.0";

/// A workspace root holding the disk's library source, and its canonical
/// library path.
fn workspace(case: &str) -> (PathBuf, PathBuf) {
    let dir =
        crate::fixture::fresh_dir(&std::env::temp_dir(), &format!("fault-witness-{case}")).unwrap();
    crate::fixture::write_file(&dir.join("crates/ironafs-disk/src/lib.rs"), "").unwrap();
    let dir = std::fs::canonicalize(&dir).unwrap();
    let lib = dir.join("crates/ironafs-disk/src/lib.rs");
    (dir, lib)
}

fn words(text: &str) -> Vec<String> {
    text.split(' ').map(str::to_owned).collect()
}

const PRINT: &str = "- --crate-name ___ --print=file-names --crate-type bin --crate-type rlib \
                     --crate-type dylib --crate-type cdylib --crate-type staticlib --crate-type \
                     proc-macro --print=sysroot --print=split-debuginfo --print=crate-name \
                     --print=cfg -Wwarnings";

fn print_with_target() -> String {
    PRINT.replace(
        "--print=file-names",
        &format!("--print=file-names --target {HOST}"),
    )
}

/// The recorded compilation of build C, as the pinned Cargo writes it,
/// with `cfg` in place of its fault cfg.
fn compiling(cfg: &str) -> String {
    format!(
        "--crate-name ironafs_disk --edition=2024 crates/ironafs-disk/src/lib.rs \
         --error-format=json --json=diagnostic-rendered-ansi,artifacts,future-incompat,unused-externs-silent \
         --emit=dep-info,link -C embed-bitcode=no -C debuginfo=2 -C split-debuginfo=unpacked \
         --forbid=unsafe_code --test {cfg}--check-cfg cfg(docsrs,test) -C metadata=f65dc3c76a1a6594 \
         -C extra-filename=-ab7c4bad48367863 --out-dir /b/aarch64-apple-darwin/debug/build/ironafs-disk/ab7c4bad48367863/out \
         --target {HOST} -L dependency=/b/debug/build/ironafs-disk/ab7c4bad48367863/out \
         --force-warn=unused_crate_dependencies"
    )
}

/// The records of a build: its probes and `compilations`, each after its
/// working directory.
fn records(root: &Path, compilations: &[&str]) -> Vec<Vec<String>> {
    let mut found = Vec::new();
    for argv in ["-vV", PRINT, &print_with_target()]
        .into_iter()
        .map(str::to_owned)
        .chain(compilations.iter().map(|text| (*text).to_owned()))
    {
        let mut record = vec![root.display().to_string()];
        record.extend(if argv == "-vV" {
            vec![argv]
        } else {
            words(&argv)
        });
        found.push(record);
    }
    found
}

fn compiled(case: &str, text: &str) -> Result<Compilation, String> {
    let (root, lib) = workspace(case);
    let found = compilation(&records(&root, &[text]), HOST, &lib);
    crate::fixture::remove_dir(&root).unwrap();
    found
}

#[test]
fn compilation_passes_the_recorded_build_c_and_reads_its_outputs() {
    let found = compiled("pass", &compiling("--cfg feature=\"fault\" ")).unwrap();
    assert_eq!(found.cfgs, ["feature=\"fault\""]);
    assert_eq!(found.extra_filename, "-ab7c4bad48367863");
    let (executable, dep_info) = outputs(&found);
    let out = Path::new("/b/aarch64-apple-darwin/debug/build/ironafs-disk/ab7c4bad48367863/out");
    assert_eq!(
        executable,
        out.join(format!(
            "ironafs_disk-ab7c4bad48367863{}",
            std::env::consts::EXE_SUFFIX
        ))
    );
    assert_eq!(dep_info, out.join("ironafs_disk-ab7c4bad48367863.d"));
}

#[test]
fn compilation_reads_attached_and_split_forms_alike() {
    let split = compiled("split", &compiling("--cfg feature=\"fault\" ")).unwrap();
    let attached_text = compiling("--cfg=feature=\"fault\" ")
        .replace("-C extra-filename=", "-Cextra-filename=")
        .replace("-C metadata=", "-Cmetadata=");
    let attached = compiled("attached", &attached_text).unwrap();
    assert_eq!(split.cfgs, attached.cfgs);
    assert_eq!(split.extra_filename, attached.extra_filename);
    assert_eq!(split.settings, attached.settings);
}

#[test]
fn compilation_counts_each_probe_form_as_a_probe_and_nothing_more() {
    for probe in ["-vV".to_owned(), PRINT.to_owned(), print_with_target()] {
        let argv = if probe == "-vV" {
            vec![probe]
        } else {
            words(&probe)
        };
        assert!(is_probe(&argv, HOST));
    }
    let longer = format!("{PRINT} --print=target-libdir");
    assert!(!is_probe(&words(&longer), HOST));
    let (root, lib) = workspace("probe-plus");
    let found = compilation(&records(&root, &[&compiling(""), &longer]), HOST, &lib);
    assert_eq!(found.unwrap_err(), "2 compilations were recorded, not one");
    crate::fixture::remove_dir(&root).unwrap();
}

#[test]
fn compilation_counts_a_compilation_that_reads_stdin() {
    let (root, lib) = workspace("stdin");
    let stdin = "--crate-name ___ - --emit=link --crate-type bin";
    let found = compilation(&records(&root, &[&compiling(""), stdin]), HOST, &lib);
    assert_eq!(found.unwrap_err(), "2 compilations were recorded, not one");
    crate::fixture::remove_dir(&root).unwrap();
}

#[test]
fn compilation_refuses_two_compilations() {
    let (root, lib) = workspace("two");
    let found = compilation(
        &records(&root, &[&compiling(""), &compiling("")]),
        HOST,
        &lib,
    );
    assert_eq!(found.unwrap_err(), "2 compilations were recorded, not one");
    crate::fixture::remove_dir(&root).unwrap();
}

#[test]
fn compilation_refuses_a_relative_output_directory() {
    // Its derived artifact and dep-info names would be relative, and so
    // could match relative rule targets that resolve inside the build
    // directory.
    let relative = compiling("").replace(
        "--out-dir /b/aarch64-apple-darwin",
        "--out-dir b/aarch64-apple-darwin",
    );
    assert_ne!(relative, compiling(""));
    assert_eq!(
        compiled("relative", &relative).unwrap_err(),
        "the compilation's --out-dir is not absolute"
    );
    let attached = relative.replace("--out-dir b/", "--out-dir=b/");
    assert_eq!(
        compiled("relative-attached", &attached).unwrap_err(),
        "the compilation's --out-dir is not absolute"
    );
}

#[test]
fn compilation_refuses_each_missing_or_forbidden_option() {
    let clean = compiling("");
    for (text, problem) in [
        (
            clean.replace("--test ", ""),
            "the compilation has no --test",
        ),
        (
            clean.replace(
                "crates/ironafs-disk/src/lib.rs",
                "crates/ironafs-disk/src/gate.rs",
            ),
            "the compilation's source crates/ironafs-disk/src/gate.rs is not the bound member's \
             library source",
        ),
        (
            format!("{clean} @/b/args"),
            "the compilation uses a response file",
        ),
        (
            format!("{clean} -o /b/out"),
            "the compilation names an explicit output",
        ),
        (
            format!("{clean} -C @/b/args"),
            "the compilation uses a response file",
        ),
        // Stricter than check-wipe's reader: a `-o` word consumed as an
        // option's value is refused too.
        (
            format!("{clean} --cfg -o"),
            "the compilation names an explicit output",
        ),
        (
            format!("{clean} -o/b/out"),
            "the compilation names an explicit output",
        ),
        (
            clean.replace("--emit=dep-info,link", "--emit=link"),
            "the compilation does not emit exactly dep-info,link",
        ),
        (
            clean.replace(
                &format!("--target {HOST}"),
                "--target x86_64-unknown-linux-gnu",
            ),
            "the compilation is not for --target aarch64-apple-darwin",
        ),
    ] {
        assert_eq!(compiled("refused", &text).unwrap_err(), problem);
    }
}

const STDOUT_HEAD: &str = r#"{"reason":"compiler-artifact","package_id":"x"}"#;
const FINISHED: &str = r#"{"reason":"build-finished","success":true}"#;

#[test]
fn stream_passes_one_artifact_and_a_last_success() {
    let text = format!(
        "{STDOUT_HEAD}\n{}\n{FINISHED}\n",
        r#"{"reason":"compiler-message","message":{"level":"warning","message":"w"}}"#
    );
    assert!(stream(text.as_bytes()).is_ok());
}

#[test]
fn stream_refuses_each_other_form() {
    let error = r#"{"reason":"compiler-message","message":{"level":"error","message":"module `entry` is private","code":{"code":"E0603"},"spans":[{"is_primary":true,"file_name":"crates/ironafs-disk/src/gate/tests.rs","line_start":27,"text":[{"text":"    super::door::entry::fire(x);","highlight_start":18,"highlight_end":23}]}]}}"#;
    for (text, problem) in [
        (
            format!("{STDOUT_HEAD}\n"),
            "Cargo's stream ended without build-finished",
        ),
        (
            format!("{error}\n{FINISHED}\n"),
            "an error-level compiler message: E0603 module `entry` is private at \
             crates/ironafs-disk/src/gate/tests.rs:27 (`entry`)",
        ),
        (
            format!("{STDOUT_HEAD}\nnot json\n{FINISHED}\n"),
            "unexpected output from Cargo build messages",
        ),
        (
            format!(
                "{}\n{STDOUT_HEAD}\n{FINISHED}\n",
                r#"{"reason":"build-script-executed"}"#
            ),
            "Cargo reported a build-script-executed record",
        ),
        (
            format!("{FINISHED}\n{STDOUT_HEAD}\n"),
            "Cargo reported a message after build-finished",
        ),
        (
            format!("{STDOUT_HEAD}\n{STDOUT_HEAD}\n{FINISHED}\n"),
            "Cargo reported 2 compiler artifacts, not one",
        ),
    ] {
        assert_eq!(stream(text.as_bytes()).unwrap_err(), problem);
    }
}

/// The recorded artifact of a build, with `fields` replacing its own.
fn artifact_json(features: &str, executable: &str, fields: &[(&str, &str)]) -> json::Value {
    let mut text = format!(
        r#"{{"reason":"compiler-artifact","package_id":"{ID}","target":{{"kind":["lib"],"name":"ironafs_disk"}},"profile":{{"opt_level":"0","debuginfo":2,"debug_assertions":true,"overflow_checks":true,"test":true}},"features":{features},"executable":"{executable}","fresh":false}}"#
    );
    for (from, to) in fields {
        text = text.replace(from, to);
    }
    json::parse(&text).unwrap()
}

fn expect(dir: &Path) -> Expect<'_> {
    Expect {
        package_id: ID,
        member_dir: dir,
        build_dir: dir,
    }
}

#[test]
fn artifact_passes_the_recorded_form_and_refuses_each_difference() {
    let c = compiled("artifact-c", &compiling("--cfg feature=\"fault\" ")).unwrap();
    let a = compiled("artifact-a", &compiling("")).unwrap();
    let (executable, _) = outputs(&c);
    let executable = executable.display().to_string();
    let dir = Path::new("/b");
    let fault = r#"["fault"]"#;
    artifact(
        &artifact_json(fault, &executable, &[]),
        Build::C,
        &expect(dir),
        &c,
    )
    .unwrap();
    artifact(
        &artifact_json("[]", &executable, &[]),
        Build::A,
        &expect(dir),
        &a,
    )
    .unwrap();
    for (build, features, fields, problem) in [
        (
            Build::A,
            fault,
            &[][..],
            "the artifact's features are [\"fault\"], not []",
        ),
        (
            Build::C,
            fault,
            &[(r#""fresh":false"#, r#""fresh":true"#)][..],
            "the artifact is not fresh: false",
        ),
        (
            Build::C,
            fault,
            &[(r#""test":true"#, r#""test":false"#)][..],
            "the artifact's profile.test is not true",
        ),
        (
            Build::C,
            fault,
            &[(r#""debug_assertions":true"#, r#""debug_assertions":false"#)][..],
            "the artifact's profile.debug_assertions is not true",
        ),
        (
            Build::C,
            r#""fault""#,
            &[][..],
            "the artifact's features is not an array of strings",
        ),
        (
            Build::C,
            fault,
            &[("ab7c4bad48367863\"", "other\"")][..],
            "the artifact's executable is not <out-dir>/ironafs_disk<extra-filename><EXE_SUFFIX>",
        ),
    ] {
        let compilation = if build == Build::A { &a } else { &c };
        let value = artifact_json(features, &executable, fields);
        assert_eq!(
            artifact(&value, build, &expect(dir), compilation).unwrap_err(),
            problem
        );
    }
}

#[test]
fn artifact_refuses_a_cfg_beyond_the_features() {
    let a = compiled(
        "cfg-extra",
        &compiling("--cfg feature=\"fault\" --cfg other "),
    )
    .unwrap();
    let (executable, _) = outputs(&a);
    let value = artifact_json(r#"["fault"]"#, &executable.display().to_string(), &[]);
    assert!(
        artifact(&value, Build::C, &expect(Path::new("/b")), &a)
            .unwrap_err()
            .starts_with("the compilation's --cfg arguments are")
    );
}

#[test]
fn same_settings_passes_the_fault_cfg_alone_and_refuses_another_difference() {
    let a = compiled("settings-a", &compiling("")).unwrap().settings;
    let c = compiled("settings-c", &compiling("--cfg feature=\"fault\" "))
        .unwrap()
        .settings;
    same_settings(&a, &a, &c).unwrap();
    let other = compiled(
        "settings-other",
        &compiling("--cfg feature=\"fault\" ").replace("debuginfo=2", "debuginfo=1"),
    )
    .unwrap()
    .settings;
    assert_eq!(
        same_settings(&a, &a, &other).unwrap_err(),
        "build C differs from build A in a setting other than the fault cfg"
    );
    assert_eq!(
        same_settings(&a, &c, &c).unwrap_err(),
        "builds A and B differ in a setting"
    );
}

const RUNNER: &str = "/p/runner.sh";

/// Nextest's report of a run, as 0.9.151 writes it, with `lines` in place
/// of its runner lines and its result.
fn report(runner_lines: &[&str], test: &str, block: &[&str], summary: &str) -> String {
    let mut out = String::from("   Compiling ironafs-disk v0.0.0 (/w/crates/ironafs-disk)\n");
    for line in runner_lines {
        out.push_str(line);
        out.push('\n');
    }
    out.push_str("────────────\n Nextest run ID x with nextest profile: default\n");
    out.push_str("    Starting 1 test across 1 binary\n");
    let _ = writeln!(
        out,
        "        PASS [   0.011s] (1/1) ironafs-disk gate::tests::{test}"
    );
    for line in block {
        out.push_str("    ");
        out.push_str(line);
        out.push('\n');
    }
    out.push_str("────────────\n");
    let _ = writeln!(out, "     Summary [   0.011s] {summary}");
    out
}

fn held_runner(platform: &str) -> String {
    format!(
        "info: for the {platform} platform, using target runner `{RUNNER}` defined by \
         `target.{HOST}.runner` specified by `--config`"
    )
}

const SUMMARY: &str = "1 test run: 1 passed, 0 skipped";
const RESULT: &str =
    "test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s";

fn block(test: &str) -> Vec<String> {
    vec![
        "stdout ───".to_owned(),
        String::new(),
        "running 1 test".to_owned(),
        format!("test gate::tests::{test} ... ok"),
        String::new(),
        RESULT.to_owned(),
    ]
}

fn receipt(stderr: &str, status: Option<i32>) -> Result<(), String> {
    run_receipt(stderr, status, Build::C, Path::new(RUNNER), HOST)
}

#[test]
fn run_receipt_passes_the_held_runner_and_libtest_s_own_lines() {
    let test = Build::C.test();
    let runners = [held_runner("target"), held_runner("host")];
    let runners: Vec<&str> = runners.iter().map(String::as_str).collect();
    let block = block(test);
    let block: Vec<&str> = block.iter().map(String::as_str).collect();
    receipt(&report(&runners, test, &block, SUMMARY), Some(0)).unwrap();
}

#[test]
fn run_receipt_refuses_each_other_report() {
    let test = Build::C.test();
    let target = held_runner("target");
    let host = held_runner("host");
    let held = [target.as_str(), host.as_str()];
    let lines = block(test);
    let full: Vec<&str> = lines.iter().map(String::as_str).collect();
    let other_runner = target.replace(RUNNER, "/p/pass.sh");
    let by_file = target.replace("specified by `--config`", "within `/w/.cargo/config.toml`");
    let other_count = RESULT.replace("1 passed; 0 failed", "2 passed; 0 failed");
    let filtered = RESULT.replace("0 filtered out", "1 filtered out");
    let with = |line: String| {
        let mut found: Vec<String> = lines.clone();
        if let Some(last) = found.last_mut() {
            *last = line;
        }
        found
    };
    let other_count = with(other_count);
    let filtered = with(filtered);
    let other_count: Vec<&str> = other_count.iter().map(String::as_str).collect();
    let filtered: Vec<&str> = filtered.iter().map(String::as_str).collect();
    for (stderr, problem) in [
        (
            report(&held, test, &[], SUMMARY),
            "nextest showed no captured libtest result",
        ),
        (report(&[], test, &full, SUMMARY), "exactly the held runner"),
        (
            report(&[&other_runner, &host], test, &full, SUMMARY),
            "exactly the held runner",
        ),
        (
            report(&[&by_file, &host], test, &full, SUMMARY),
            "exactly the held runner",
        ),
        (
            report(&[&target], test, &full, SUMMARY),
            "exactly the held runner",
        ),
        (
            report(&held, "check_without_fault_fires_nothing", &full, SUMMARY),
            "PASS line is not",
        ),
        (
            report(&held, test, &other_count, SUMMARY),
            "libtest's result line",
        ),
        (
            report(&held, test, &filtered, SUMMARY),
            "libtest's result line",
        ),
        (
            report(&held, test, &full, "2 tests run: 2 passed, 0 skipped"),
            "one summary of 1 passed",
        ),
        (
            report(&held, test, &full, "1 test run: 1 passed, 1 skipped"),
            "one summary of 1 passed",
        ),
    ] {
        let found = receipt(&stderr, Some(0)).unwrap_err();
        assert!(found.contains(problem), "{found}");
    }
}

#[test]
fn run_receipt_refuses_a_timeout_and_a_run_of_no_test() {
    let timeout = "    Starting 1 test across 1 binary\n     TIMEOUT [  60.004s] ironafs-disk \
                   gate::tests::check_with_fault_reaches_the_probe_entry_point\n     Summary [  \
                   60.010s] 1 test run: 0 passed, 1 timed out, 0 skipped\n";
    assert_eq!(
        receipt(timeout, Some(100)).unwrap_err(),
        "build C's witness timed out"
    );
    let target = held_runner("target");
    let host = held_runner("host");
    let none = format!("{target}\n{host}\n    Starting 0 tests across 1 binary\n");
    assert!(
        receipt(&none, Some(0))
            .unwrap_err()
            .contains("0 PASS lines")
    );
}

#[test]
fn run_receipt_refuses_a_nonzero_exit() {
    let test = Build::C.test();
    let runners = [held_runner("target"), held_runner("host")];
    let runners: Vec<&str> = runners.iter().map(String::as_str).collect();
    let block = block(test);
    let block: Vec<&str> = block.iter().map(String::as_str).collect();
    assert!(
        receipt(&report(&runners, test, &block, SUMMARY), Some(100))
            .unwrap_err()
            .contains("not 0")
    );
}

#[test]
fn run_receipt_refuses_contradictory_or_malformed_reporter_lines() {
    let test = Build::C.test();
    let target = held_runner("target");
    let host = held_runner("host");
    let held = [target.as_str(), host.as_str()];
    let lines = block(test);
    let full: Vec<&str> = lines.iter().map(String::as_str).collect();
    let clean = report(&held, test, &full, SUMMARY);
    for (stderr, problem) in [
        (
            clean.replace(
                "    Starting 1 test across 1 binary\n",
                "    Starting 1 test across 1 binary\n    Starting 2 tests across 1 binary\n",
            ),
            "starting 1 test across 1 binary and",
        ),
        (
            format!("{clean}     Summary [   0.011s] 2 tests run: 1 passed, 1 failed\n"),
            "one summary of 1 passed",
        ),
        (
            clean.replace("stdout ───", "stdoutx"),
            "no captured libtest result",
        ),
        (
            clean.replace("(1/1) ironafs-disk", "(1/2) ironafs-disk"),
            "PASS line is not",
        ),
        (
            clean.replace("PASS [   0.011s]", "PASS [ soon ]"),
            "PASS line is not",
        ),
        (
            clean.replace("Summary [   0.011s]", "Summary [garbage]"),
            "one summary of 1 passed",
        ),
    ] {
        let found = receipt(&stderr, Some(0)).unwrap_err();
        assert!(found.contains(problem), "{problem}: {found}");
    }
}
