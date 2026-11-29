// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The nextest pin, its binding to CI, the text stage's comparison and the
//! member binding, and how a stop becomes an exit status.

use std::path::Path;

use super::{
    NEXTEST_RELEASE, Refused, Stage, WINDOWS_MISSING, checkout_root, held, nextest_release_problem,
    tools_missing,
};
use crate::Error;
use crate::bans::canary::differences;

/// The `curl` options that take an argument, as the install step may
/// write them: each is consumed with its argument, so neither can stand for
/// the download URL.
const CURL_ARGUMENTS: &[&str] = &[
    "-o",
    "--output",
    "-e",
    "--referer",
    "-H",
    "--header",
    "-A",
    "--user-agent",
    "--proto",
    "-d",
    "--data",
    "-u",
    "--user",
    "-x",
    "--proxy",
    "-w",
    "--write-out",
    "--retry",
    "-m",
    "--max-time",
    "--connect-timeout",
    "-r",
    "--range",
];

/// Why `ci.yml`'s nextest install step does not name `NEXTEST_RELEASE`
/// in both its archive assignment and its download URL, each on a line the
/// shell runs, if it does not; a missing step is a problem too.
fn ci_pin_problem(workflow: &str) -> Option<String> {
    let mut lines = workflow.lines();
    if lines
        .find(|line| line.trim() == "- name: Install cargo-nextest")
        .is_none()
    {
        return Some("ci.yml has no Install cargo-nextest step".to_owned());
    }
    let step: Vec<&str> = lines
        .take_while(|line| !line.trim_start().starts_with("- name:"))
        .map(str::trim_start)
        .filter(|line| !line.starts_with('#'))
        .collect();
    let archive = format!("archive=cargo-nextest-{NEXTEST_RELEASE}-");
    let url = format!("/releases/download/cargo-nextest-{NEXTEST_RELEASE}/");
    let assigned = step.iter().any(|line| line.starts_with(&archive));
    // The download URL is the one positional operand of an active `curl`
    // command: its line, and the lines it continues onto with a trailing
    // backslash, read as words up to an inline comment, with the options
    // and their arguments consumed.
    let expected = format!("https://github.com/nextest-rs/nextest{url}$archive");
    let fetched = step.iter().enumerate().any(|(at, line)| {
        if !line.starts_with("curl ") {
            return false;
        }
        let words: Vec<&str> = step
            .iter()
            .skip(at)
            .scan(true, |continues, line| {
                let this = (*continues).then_some(*line);
                *continues = line.trim_end().ends_with('\\');
                this
            })
            .flat_map(|line| {
                line.split_whitespace()
                    .take_while(|word| !word.starts_with('#'))
            })
            .skip(1)
            .filter(|word| *word != "\\")
            .collect();
        let mut positional = Vec::new();
        let mut words = words.into_iter();
        while let Some(word) = words.next() {
            if CURL_ARGUMENTS.contains(&word) {
                words.next();
            } else if !word.starts_with('-') {
                positional.push(word.trim_matches('"'));
            }
        }
        positional == [expected.as_str()]
    });
    match (assigned, fetched) {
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
fn a_tool_that_cannot_be_resolved_is_this_check_s_missing() {
    let pin = Error::Rules {
        check: "check-wipe",
        violations: vec!["the canonical Cargo and rustc releases differ".to_owned()],
    };
    let Error::Missing(line) = tools_missing(pin) else {
        panic!("a pin mismatch is not MISSING");
    };
    assert_eq!(
        line,
        "MISSING: check-fault: the pinned tools cannot be used: the canonical Cargo and rustc \
         releases differ"
    );
    let unreadable = Error::UnexpectedOutput("pinned rustc release");
    assert!(matches!(
        tools_missing(unreadable),
        Error::Missing(line) if line.starts_with("MISSING: check-fault: the pinned tools cannot be resolved")
    ));
    let nextest = Error::Missing("MISSING: check-fault: no cargo-nextest on PATH".to_owned());
    assert!(matches!(
        tools_missing(nextest),
        Error::Missing(line) if line == "MISSING: check-fault: no cargo-nextest on PATH"
    ));
}

#[test]
fn the_checkout_root_is_the_workspace_s_found_without_cargo() {
    let root = checkout_root().unwrap();
    let manifest = std::fs::read_to_string(root.join("Cargo.toml")).unwrap();
    assert!(manifest.lines().any(|line| line == "[workspace]"));
    let own = std::fs::canonicalize(env!("CARGO_MANIFEST_DIR")).unwrap();
    assert_eq!(own, root.join("crates").join("xtask"));
}

#[test]
fn nextest_release_passes_the_pin_and_is_missing_otherwise() {
    let path = Path::new("/bin/cargo-nextest");
    let pinned = format!("cargo-nextest {NEXTEST_RELEASE} (x)\nrelease: {NEXTEST_RELEASE}\n");
    assert_eq!(nextest_release_problem(true, pinned.as_bytes(), path), None);
    let other = "cargo-nextest 0.9.143 (x)\nrelease: 0.9.143\n";
    assert!(
        nextest_release_problem(true, other.as_bytes(), path)
            .unwrap()
            .contains("reports release 0.9.143")
    );
    assert!(
        nextest_release_problem(true, b"cargo-nextest\n", path)
            .unwrap()
            .contains("reports no release")
    );
    assert!(
        nextest_release_problem(false, pinned.as_bytes(), path)
            .unwrap()
            .contains("failed")
    );
    let mut not_utf8 = pinned.as_bytes().to_vec();
    not_utf8.push(0xff);
    assert!(
        nextest_release_problem(true, &not_utf8, path)
            .unwrap()
            .contains("not UTF-8")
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
    let missing = step.replace("Install cargo-nextest", "Install a test runner");
    assert!(
        ci_pin_problem(&missing)
            .unwrap()
            .contains("no Install cargo-nextest step")
    );
    let commented = step.replacen("          archive=", "          # archive=", 1);
    assert!(ci_pin_problem(&commented).unwrap().contains("archive"));
    let commented_url = step.replacen("          curl ", "          # curl ", 1);
    let continued = step.replacen("curl \"https", "curl \\\n          \"https", 1);
    assert_ne!(continued, step);
    assert_eq!(ci_pin_problem(&continued), None);
    let drifted = step.replacen(
        &format!("download/cargo-nextest-{NEXTEST_RELEASE}/$archive\""),
        &format!("download/cargo-nextest-0.9.1/$archive\" # /releases/download/cargo-nextest-{NEXTEST_RELEASE}/"),
        1,
    );
    assert_ne!(drifted, step);
    assert!(ci_pin_problem(&drifted).unwrap().contains("download URL"));
    let pinned = format!(
        "\"https://github.com/nextest-rs/nextest/releases/download/cargo-nextest-{NEXTEST_RELEASE}/$archive\""
    );
    let referer = step
        .replacen(
            &format!("download/cargo-nextest-{NEXTEST_RELEASE}/$archive\""),
            "download/cargo-nextest-0.9.1/$archive\"",
            1,
        )
        .replacen("curl ", &format!("curl --referer {pinned} "), 1);
    assert!(referer.contains("--referer"));
    assert!(ci_pin_problem(&referer).unwrap().contains("download URL"));
    let continued_commented = continued.replacen("          curl ", "          # curl ", 1);
    assert!(ci_pin_problem(&continued_commented).is_some());
    assert!(
        ci_pin_problem(&commented_url)
            .unwrap()
            .contains("download URL")
    );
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
         receipt (#243)"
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
        super::outputs_in_build_dir(&outside, &compilation)
            .unwrap_err()
            .unwrap(),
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
        super::outputs_in_build_dir(&inside, &compilation)
            .unwrap_err()
            .unwrap(),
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
    // An empty rule alone, in neither prerequisite list: the closed reader
    // refuses it, and no entry.rs diagnostic is drawn from it.
    std::fs::write(&dep_info, format!("{text}{entry}:\n")).unwrap();
    let found = super::dep_info(&expect, &compilation, super::Build::A)
        .unwrap_err()
        .unwrap();
    assert!(found.contains("unexpected line"), "{found}");
    // In both lists, as rustc writes a build that compiled it: build A's
    // diagnostic, from the validated lists.
    let listed = text.replacen(".rs\n", &format!(".rs {entry}\n"), 2);
    std::fs::write(&dep_info, format!("{listed}{entry}:\n")).unwrap();
    assert_eq!(
        super::dep_info(&expect, &compilation, super::Build::A)
            .unwrap_err()
            .unwrap(),
        "entry.rs is a source input of build A"
    );
    std::fs::remove_file(&dep_info).unwrap();
    assert_eq!(
        super::dep_info(&expect, &compilation, super::Build::A)
            .unwrap_err()
            .unwrap(),
        "the dep-info file does not exist"
    );
    crate::fixture::remove_dir(&base).unwrap();
}

#[test]
fn outputs_refuse_an_executable_that_is_not_a_regular_file() {
    let (base, compilation) = build_dir("not-a-file");
    let (build, member) = expect(&base);
    let (executable, _) = super::witness::outputs(&compilation);
    std::fs::remove_file(&executable).unwrap();
    std::fs::create_dir_all(&executable).unwrap();
    let expect = super::Expect {
        package_id: "x",
        member_dir: &member,
        build_dir: &build,
    };
    assert_eq!(
        super::outputs_in_build_dir(&expect, &compilation)
            .unwrap_err()
            .unwrap(),
        "the executable is not a regular file"
    );
    crate::fixture::remove_dir(&base).unwrap();
}

#[cfg(unix)]
#[test]
fn outputs_refuse_a_build_directory_they_cannot_inventory() {
    use std::os::unix::fs::PermissionsExt;
    let (base, compilation) = build_dir("unreadable");
    let (build, member) = expect(&base);
    let hidden = build.join("hidden");
    std::fs::create_dir_all(&hidden).unwrap();
    std::fs::set_permissions(&hidden, std::fs::Permissions::from_mode(0o000)).unwrap();
    let expect = super::Expect {
        package_id: "x",
        member_dir: &member,
        build_dir: &build,
    };
    let found = super::outputs_in_build_dir(&expect, &compilation);
    std::fs::set_permissions(&hidden, std::fs::Permissions::from_mode(0o700)).unwrap();
    // Unable to inspect: MISSING, not a refusal.
    assert!(matches!(
        found,
        Err(Err(Error::Missing(line))) if line.contains("the build directory cannot be inventoried")
    ));
    crate::fixture::remove_dir(&base).unwrap();
}

#[test]
fn the_cli_writes_a_missing_line_as_specified_and_other_errors_after_its_prefix() {
    assert_eq!(
        crate::diagnostic(&Error::Missing(WINDOWS_MISSING.to_owned())),
        WINDOWS_MISSING
    );
    assert_eq!(
        crate::diagnostic(&Error::UnexpectedOutput("x")),
        "xtask: unexpected output from x"
    );
}

#[test]
fn a_tool_that_cannot_run_inside_a_stage_is_missing() {
    let launch = Error::Io {
        operation: "run cargo-nextest",
        source: std::io::Error::from(std::io::ErrorKind::NotFound),
    };
    assert!(Refused::error(Stage::Witness(super::Build::A), &launch).missing);
    let refused = Error::Rules {
        check: "check-fault",
        violations: vec!["x".to_owned()],
    };
    assert!(!Refused::error(Stage::Witness(super::Build::A), &refused).missing);
}

#[test]
fn bind_refuses_a_manifest_other_than_the_inventoried_directory_s() {
    let base = crate::fixture::fresh_dir(&std::env::temp_dir(), "fault-bind").unwrap();
    let dir = base.join(held::DIR);
    for (file, text) in held::FILES {
        crate::fixture::write_file(&dir.join(file), text).unwrap();
    }
    crate::fixture::write_file(&base.join("elsewhere/Cargo.toml"), held::CARGO_TOML).unwrap();
    let dir = std::fs::canonicalize(&dir).unwrap();
    let member = |manifest_path: std::path::PathBuf| crate::metadata::Member {
        name: "ironafs-disk".to_owned(),
        id: "disk".to_owned(),
        dir: dir.clone(),
        manifest_path,
        lib_root: Some(dir.join(held::LIB)),
        build_script: None,
        targets: vec![crate::metadata::Target {
            name: "ironafs_disk".to_owned(),
            kinds: vec!["lib".to_owned()],
            root: dir.join(held::LIB),
            required_features: Vec::new(),
        }],
        target_kinds: vec!["lib".to_owned()],
        editions: vec!["2024".to_owned()],
        renamed: Vec::new(),
    };
    let workspace = |manifest_path| crate::metadata::Workspace {
        root: base.clone(),
        target_dir: base.join("target"),
        members: vec![member(manifest_path)],
        packages: Vec::new(),
    };
    assert_eq!(
        super::bind(&workspace(dir.join("Cargo.toml")), &dir).unwrap(),
        "disk"
    );
    assert!(
        super::bind(&workspace(base.join("elsewhere/Cargo.toml")), &dir)
            .unwrap_err()
            .contains("not the inventoried directory's Cargo.toml")
    );
    crate::fixture::remove_dir(&base).unwrap();
}

#[cfg(unix)]
#[test]
fn dep_info_that_cannot_be_read_is_missing_and_one_absent_is_refused() {
    use std::os::unix::fs::PermissionsExt;
    let (base, compilation) = build_dir("dep-info-closed");
    let (build, member) = expect(&base);
    let expect = super::Expect {
        package_id: "x",
        member_dir: &member,
        build_dir: &build,
    };
    let (_, dep_info) = super::witness::outputs(&compilation);
    std::fs::set_permissions(&dep_info, std::fs::Permissions::from_mode(0o000)).unwrap();
    let found = super::dep_info(&expect, &compilation, super::Build::A);
    std::fs::set_permissions(&dep_info, std::fs::Permissions::from_mode(0o600)).unwrap();
    assert!(matches!(found, Err(Err(Error::Missing(_)))), "{found:?}");
    std::fs::remove_file(&dep_info).unwrap();
    assert!(matches!(
        super::dep_info(&expect, &compilation, super::Build::A),
        Err(Ok(problem)) if problem == "the dep-info file does not exist"
    ));
    crate::fixture::remove_dir(&base).unwrap();
}
