// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The nextest pin, its binding to CI, the text stage's comparison and the
//! member binding, and how a stop becomes an exit status.

use std::path::Path;

use super::{NEXTEST_RELEASE, Refused, Stage, WINDOWS_MISSING, held, nextest_release_problem};
use crate::Error;
use crate::bans::canary::differences;

/// Why `ci.yml`'s nextest install step does not name `NEXTEST_RELEASE`
/// in both its archive and its download URL, if it does not.
fn ci_pin_problem(workflow: &str) -> Option<String> {
    let mut lines = workflow.lines();
    lines.find(|line| line.trim() == "- name: Install cargo-nextest")?;
    let step: Vec<&str> = lines
        .take_while(|line| !line.trim_start().starts_with("- name:"))
        .collect();
    let archive = format!("archive=cargo-nextest-{NEXTEST_RELEASE}-");
    let url = format!("/releases/download/cargo-nextest-{NEXTEST_RELEASE}/");
    let has = |needle: &str| step.iter().any(|line| line.contains(needle));
    match (has(&archive), has(&url)) {
        (true, true) => None,
        (false, _) => Some(format!(
            "ci.yml's Install cargo-nextest archive does not name {NEXTEST_RELEASE}"
        )),
        (_, false) => Some(format!(
            "ci.yml's Install cargo-nextest download URL does not name {NEXTEST_RELEASE}"
        )),
    }
}

#[test]
fn nextest_release_passes_the_pin_and_is_missing_otherwise() {
    let path = Path::new("/bin/cargo-nextest");
    let pinned = format!("cargo-nextest {NEXTEST_RELEASE} (x)\nrelease: {NEXTEST_RELEASE}\n");
    assert_eq!(nextest_release_problem(&pinned, path), None);
    let other = "cargo-nextest 0.9.143 (x)\nrelease: 0.9.143\n";
    assert!(
        nextest_release_problem(other, path)
            .unwrap()
            .contains("reports release 0.9.143")
    );
    assert!(
        nextest_release_problem("cargo-nextest\n", path)
            .unwrap()
            .contains("reports no release")
    );
}

#[test]
fn ci_installs_the_pinned_nextest_in_its_archive_and_its_url() {
    let workflow = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.github/workflows/ci.yml"),
    )
    .unwrap();
    assert_eq!(ci_pin_problem(&workflow), None);
}

#[test]
fn ci_pin_fails_when_either_side_names_another_release() {
    let step = format!(
        "      - name: Install cargo-nextest\n        run: |\n          \
         archive=cargo-nextest-{NEXTEST_RELEASE}-x86_64-unknown-linux-gnu.tar.gz\n          curl \
         \"https://github.com/nextest-rs/nextest/releases/download/cargo-nextest-{NEXTEST_RELEASE}/$archive\"\n      \
         - name: Next\n"
    );
    assert_eq!(ci_pin_problem(&step), None);
    let archive = step.replacen(
        &format!("archive=cargo-nextest-{NEXTEST_RELEASE}"),
        "archive=cargo-nextest-0.9.1",
        1,
    );
    assert!(ci_pin_problem(&archive).unwrap().contains("archive"));
    let url = step.replacen(
        &format!("download/cargo-nextest-{NEXTEST_RELEASE}/"),
        "download/cargo-nextest-0.9.1/",
        1,
    );
    assert!(ci_pin_problem(&url).unwrap().contains("download URL"));
}

fn package() -> Vec<(String, Vec<u8>)> {
    held::FILES
        .iter()
        .map(|(file, text)| ((*file).to_owned(), text.as_bytes().to_vec()))
        .collect()
}

fn text_problems(files: &[(String, Vec<u8>)]) -> Vec<String> {
    differences(held::DIR, "check-fault", "hold", &held::FILES, files)
}

#[test]
fn text_check_passes_the_held_files_and_refuses_each_change() {
    assert_eq!(text_problems(&package()), Vec::<String>::new());
    let mut extra = package();
    extra.push(("build.rs".to_owned(), b"fn main() {}\n".to_vec()));
    let mut missing = package();
    missing.retain(|(file, _)| file != "src/gate/tests.rs");
    let mut link = package();
    link.push((
        "src/gate/door/entry.rs (not a regular file)".to_owned(),
        Vec::new(),
    ));
    link.retain(|(file, _)| file != "src/gate/door/entry.rs");
    let mut changed = package();
    if let Some((_, bytes)) = changed
        .iter_mut()
        .find(|(file, _)| file == "src/gate/door.rs")
    {
        bytes.extend_from_slice(b"// a second caller\n");
    }
    for (files, problem) in [
        (
            extra,
            "crates/ironafs-disk holds build.rs, which check-fault does not hold: remove it",
        ),
        (
            missing,
            "crates/ironafs-disk/src/gate/tests.rs is missing: restore it",
        ),
        (
            link,
            "crates/ironafs-disk holds src/gate/door/entry.rs (not a regular file), which \
             check-fault does not hold: remove it",
        ),
        (
            changed,
            "crates/ironafs-disk/src/gate/door.rs is not the text check-fault holds: restore it",
        ),
    ] {
        assert!(
            text_problems(&files).iter().any(|found| found == problem),
            "{problem}"
        );
    }
}

#[test]
fn held_texts_hash_as_the_package_s_files() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    for (file, text) in held::FILES {
        let on_disk = std::fs::read(root.join(held::DIR).join(file)).unwrap();
        assert_eq!(on_disk, text.as_bytes(), "{file}");
    }
}

#[test]
fn a_stop_is_missing_with_exit_2_or_refused_with_exit_1() {
    let windows = Error::Missing(WINDOWS_MISSING.to_owned());
    assert_eq!(windows.exit_code(), 2);
    assert_eq!(
        windows.to_string(),
        "MISSING: check-fault is not supported on Windows: no native control of the dep-info \
         receipt (Q20)"
    );
    let missing = Refused::missing(Stage::Host, "MISSING: a host path").into_error();
    assert_eq!(missing.exit_code(), 2);
    assert_eq!(missing.to_string(), "MISSING: a host path");
    let refused = Refused::new(Stage::Text, "changed").into_error();
    assert_eq!(refused.exit_code(), 1);
    assert_eq!(
        refused.to_string(),
        "check-fault found 1 violations:\n  text stage: changed"
    );
}

/// A build directory holding a test executable and its dep-info file at
/// the compilation's outputs, and the compilation; a workspace root holds
/// the disk's four source files of build A.
fn build_dir(case: &str) -> (std::path::PathBuf, super::witness::Compilation) {
    let base =
        crate::fixture::fresh_dir(&std::env::temp_dir(), &format!("fault-outputs-{case}")).unwrap();
    std::fs::create_dir_all(&base).unwrap();
    let base = std::fs::canonicalize(&base).unwrap();
    let out = base.join("build/out");
    let compilation = super::witness::Compilation {
        cwd: base.join("root"),
        out_dir: out.clone(),
        extra_filename: "-1".to_owned(),
        cfgs: Vec::new(),
        settings: Vec::new(),
    };
    let (executable, dep_info) = super::witness::outputs(&compilation);
    let sources = super::Build::A.sources();
    let listed: Vec<String> = sources
        .iter()
        .map(|file| format!("{}/{file}", held::DIR))
        .collect();
    for file in &listed {
        crate::fixture::write_file(&base.join("root").join(file), "").unwrap();
    }
    let field = listed.join(" ");
    let mut text = format!(
        "{}: {field}\n\n{}: {field}\n\n",
        dep_info.display(),
        executable.display()
    );
    for file in &listed {
        text.push_str(file);
        text.push_str(":\n");
    }
    crate::fixture::write_file(&executable, "").unwrap();
    crate::fixture::write_file(&dep_info, &text).unwrap();
    (base, compilation)
}

fn expect(base: &Path) -> (std::path::PathBuf, std::path::PathBuf) {
    (base.join("build"), base.join("root").join(held::DIR))
}

#[test]
fn outputs_and_dep_info_pass_in_the_build_directory() {
    let (base, compilation) = build_dir("pass");
    let (build, member) = expect(&base);
    let expect = super::Expect {
        package_id: "x",
        member_dir: &member,
        build_dir: &build,
    };
    super::outputs_in_build_dir(&expect, &compilation).unwrap();
    super::dep_info(&expect, &compilation, super::Build::A).unwrap();
    crate::fixture::remove_dir(&base).unwrap();
}

#[test]
fn outputs_refuse_an_executable_outside_the_build_directory_or_a_second_dep_info() {
    let (base, compilation) = build_dir("outside");
    let (_, member) = expect(&base);
    let elsewhere = base.join("elsewhere");
    std::fs::create_dir_all(&elsewhere).unwrap();
    let outside = super::Expect {
        package_id: "x",
        member_dir: &member,
        build_dir: &elsewhere,
    };
    assert_eq!(
        super::outputs_in_build_dir(&outside, &compilation).unwrap_err(),
        "the executable is outside this build's build directory"
    );
    let (build, _) = expect(&base);
    let (_, dep_info) = super::witness::outputs(&compilation);
    crate::fixture::write_file(&build.join("again").join(dep_info.file_name().unwrap()), "")
        .unwrap();
    let inside = super::Expect {
        package_id: "x",
        member_dir: &member,
        build_dir: &build,
    };
    assert_eq!(
        super::outputs_in_build_dir(&inside, &compilation).unwrap_err(),
        "2 files in this build's build directory are named as the dep-info file"
    );
    crate::fixture::remove_dir(&base).unwrap();
}

#[test]
fn dep_info_refuses_a_missing_file_and_entry_in_build_a() {
    let (base, compilation) = build_dir("missing");
    let (build, member) = expect(&base);
    let expect = super::Expect {
        package_id: "x",
        member_dir: &member,
        build_dir: &build,
    };
    let (_, dep_info) = super::witness::outputs(&compilation);
    let text = std::fs::read_to_string(&dep_info).unwrap();
    let entry = format!("{}/{}", held::DIR, held::ENTRY);
    std::fs::write(&dep_info, format!("{text}{entry}:\n")).unwrap();
    assert_eq!(
        super::dep_info(&expect, &compilation, super::Build::A).unwrap_err(),
        "entry.rs is a source input of build A"
    );
    std::fs::remove_file(&dep_info).unwrap();
    assert_eq!(
        super::dep_info(&expect, &compilation, super::Build::A).unwrap_err(),
        "the dep-info file cannot be read"
    );
    crate::fixture::remove_dir(&base).unwrap();
}
