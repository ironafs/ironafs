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

/// The `curl` options without an argument the install step may write.
/// Any other option, `--url` among them, is not the supported form.
const CURL_FLAGS: &[&str] = &[
    "-f",
    "--fail",
    "-s",
    "--silent",
    "-S",
    "--show-error",
    "-L",
    "--location",
];

/// The commands of the supported install step, in order, each by its
/// head: the program it runs, or the variable it assigns.
const INSTALL_STEP: &[&str] = &[
    "download_dir=",
    "cd",
    "archive=",
    "curl",
    "printf",
    "tar",
    "cargo_bin=",
    "install",
    "install",
];

/// A shell word without the quotes and command-substitution marks around
/// it.
fn unquoted(word: &str) -> &str {
    word.trim_start_matches(['$', '(', '`', '"', '\''])
        .trim_end_matches([')', '`', '"', '\'', ';'])
}

/// Whether a shell word runs a downloader: `curl` or `wget`, by name or
/// path, quoted or not, also as the start of a command substitution.
fn downloader(word: &str) -> bool {
    let word = unquoted(word);
    ["curl", "wget"]
        .iter()
        .any(|name| word == *name || word.ends_with(&format!("/{name}")))
}

/// A command's head: `name=` for an assignment, otherwise its first word
/// unquoted.
fn head(command: &[&str]) -> String {
    let Some(first) = command.first() else {
        return String::new();
    };
    match first.split_once('=') {
        Some((name, _))
            if !name.is_empty() && name.chars().all(|c| c == '_' || c.is_ascii_alphanumeric()) =>
        {
            format!("{name}=")
        }
        _ => unquoted(first).to_owned(),
    }
}

/// Why `ci.yml`'s nextest install step is not in its supported form, if
/// it is not: the commands of [`INSTALL_STEP`], in order, and no other,
/// each on a line the shell runs; so exactly one archive assignment,
/// naming `NEXTEST_RELEASE`, and exactly one download command, a `curl`
/// with known options only, its one output `"$archive"`, and the pinned
/// URL as its one positional operand. A missing step is a problem too.
fn ci_pin_problem(workflow: &str) -> Option<String> {
    let mut lines = workflow.lines();
    if lines
        .find(|line| line.trim() == "- name: Install cargo-nextest")
        .is_none()
    {
        return Some("ci.yml has no Install cargo-nextest step".to_owned());
    }
    // The step's script: the lines of its `run: |` block, up to the next
    // step.
    if lines
        .by_ref()
        .take_while(|line| !line.trim_start().starts_with("- name:"))
        .all(|line| line.trim() != "run: |")
    {
        return Some("ci.yml's Install cargo-nextest has no run: | block".to_owned());
    }
    let step: Vec<&str> = lines
        .take_while(|line| !line.trim_start().starts_with("- name:"))
        .map(str::trim_start)
        .filter(|line| !line.starts_with('#'))
        .collect();
    // Each command the shell runs: its line, and the lines it continues
    // onto with a trailing backslash, read as words up to an inline
    // comment.
    let mut commands: Vec<Vec<&str>> = Vec::new();
    let mut continues = false;
    for line in step {
        let words = line
            .split_whitespace()
            .take_while(|word| !word.starts_with('#'))
            .filter(|word| *word != "\\");
        if continues && let Some(command) = commands.last_mut() {
            command.extend(words);
        } else {
            commands.push(words.collect());
        }
        continues = line.trim_end().ends_with('\\');
    }
    let archive = format!("archive=cargo-nextest-{NEXTEST_RELEASE}-");
    // Every word that assigns the archive, whatever runs it.
    let assignments: Vec<&str> = commands
        .iter()
        .flatten()
        .map(|word| unquoted(word))
        .filter(|word| word.starts_with("archive="))
        .collect();
    match assignments.as_slice() {
        [word] if word.starts_with(&archive) => {}
        [_] => {
            return Some(format!(
                "ci.yml's Install cargo-nextest archive does not name {NEXTEST_RELEASE}"
            ));
        }
        found => {
            return Some(format!(
                "ci.yml's Install cargo-nextest has {} archive assignments, not one",
                found.len()
            ));
        }
    }
    let downloads: Vec<&Vec<&str>> = commands
        .iter()
        .filter(|command| command.iter().any(|word| downloader(word)))
        .collect();
    let [download] = downloads.as_slice() else {
        return Some(format!(
            "ci.yml's Install cargo-nextest has {} download URL commands, not one",
            downloads.len()
        ));
    };
    let heads: Vec<String> = commands.iter().map(|command| head(command)).collect();
    if heads != INSTALL_STEP {
        return Some(format!(
            "ci.yml's Install cargo-nextest runs {heads:?}, not the supported commands \
             {INSTALL_STEP:?}"
        ));
    }
    curl_problem(download)
}

/// Why the one download command is not the supported `curl`, if it is
/// not: known options only, its one output `"$archive"`, and the pinned
/// URL as its one positional operand.
fn curl_problem(download: &[&str]) -> Option<String> {
    let Some((&"curl", words)) = download.split_first() else {
        return Some(
            "ci.yml's Install cargo-nextest download URL command is not a curl command".to_owned(),
        );
    };
    let mut positional = Vec::new();
    let mut outputs = Vec::new();
    let mut words = words.iter();
    while let Some(word) = words.next() {
        if CURL_ARGUMENTS.contains(word) {
            let argument = words.next();
            if ["-o", "--output"].contains(word) {
                outputs.push(argument.copied().unwrap_or_default());
            }
        } else if word.starts_with('-') && !CURL_FLAGS.contains(word) {
            return Some(format!(
                "ci.yml's Install cargo-nextest download URL command has the unknown curl \
                 option {word}"
            ));
        } else if !word.starts_with('-') {
            positional.push(word.trim_matches('"'));
        }
    }
    if outputs != ["\"$archive\""] {
        return Some(format!(
            "ci.yml's Install cargo-nextest download writes {outputs:?}, not one \"$archive\""
        ));
    }
    let url = format!("/releases/download/cargo-nextest-{NEXTEST_RELEASE}/");
    let expected = format!("https://github.com/nextest-rs/nextest{url}$archive");
    (positional != [expected.as_str()]).then(|| {
        format!("ci.yml's Install cargo-nextest download URL does not name {NEXTEST_RELEASE}")
    })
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

/// The supported install step, as `ci.yml` writes it, then the next
/// step's name.
fn install_step() -> String {
    format!(
        "      - name: Install cargo-nextest\n        run: |\n          \
         download_dir=$(mktemp -d)\n          cd \"$download_dir\" || exit\n          \
         archive=cargo-nextest-{NEXTEST_RELEASE}-x86_64-unknown-linux-gnu.tar.gz\n          curl \
         --fail --silent --show-error --location --output \"$archive\" \\\n            \
         \"https://github.com/nextest-rs/nextest/releases/download/cargo-nextest-{NEXTEST_RELEASE}/$archive\"\n          \
         printf '%s  %s\\n' 00 \"$archive\" | sha256sum -c -\n          \
         tar -xzf \"$archive\"\n          cargo_bin=\"${{CARGO_HOME:-$HOME/.cargo}}/bin\"\n          \
         install -d \"$cargo_bin\"\n          \
         install -m 0755 cargo-nextest \"$cargo_bin/cargo-nextest\"\n      - name: Next\n"
    )
}

#[test]
fn ci_pin_fails_when_either_side_names_another_release() {
    let step = install_step();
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
    let unrun = step.replace("run: |", "run: echo");
    assert!(ci_pin_problem(&unrun).unwrap().contains("no run: | block"));
    let missing = step.replace("Install cargo-nextest", "Install a test runner");
    assert!(
        ci_pin_problem(&missing)
            .unwrap()
            .contains("no Install cargo-nextest step")
    );
    let commented = step.replacen("          archive=", "          # archive=", 1);
    assert!(ci_pin_problem(&commented).unwrap().contains("archive"));
    let commented_url = step.replacen("          curl ", "          # curl ", 1);
    let continued = step.replacen(" \\\n            \"https", " \"https", 1);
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
    let mut overwritten = step.clone();
    overwritten.insert_str(
        overwritten.find("      - name: Next").unwrap(),
        "          curl --output \"$archive\" \"https://example.invalid/$archive\"\n",
    );
    assert!(
        ci_pin_problem(&overwritten)
            .unwrap()
            .contains("2 download URL commands, not one")
    );
    let mut fetched = step.clone();
    fetched.insert_str(
        fetched.find("      - name: Next").unwrap(),
        "          wget -O \"$archive\" \"https://example.invalid/$archive\"\n",
    );
    assert!(
        ci_pin_problem(&fetched)
            .unwrap()
            .contains("2 download URL commands, not one")
    );
    let by_url = step.replacen("curl ", "curl --url https://example.invalid/x ", 1);
    assert!(
        ci_pin_problem(&by_url)
            .unwrap()
            .contains("unknown curl option --url")
    );
    let unknown = step.replacen("curl ", "curl --config /tmp/x ", 1);
    assert!(
        ci_pin_problem(&unknown)
            .unwrap()
            .contains("unknown curl option --config")
    );
    let reassigned = step.replacen(
        "          curl ",
        "          archive=cargo-nextest-0.9.1-x86_64-unknown-linux-gnu.tar.gz\n          curl ",
        1,
    );
    assert!(
        ci_pin_problem(&reassigned)
            .unwrap()
            .contains("2 archive assignments, not one")
    );
    let continued_commented = continued.replacen("          curl ", "          # curl ", 1);
    assert!(ci_pin_problem(&continued_commented).is_some());
    assert!(
        ci_pin_problem(&commented_url)
            .unwrap()
            .contains("download URL")
    );
}

#[test]
fn ci_pin_requires_the_supported_commands_and_one_download_to_the_archive() {
    let step = install_step();
    let before = |text: &str, line: &str| {
        let mut planted = step.clone();
        planted.insert_str(planted.find(text).unwrap(), line);
        planted
    };
    let quoted = before(
        "          printf ",
        "          \"/usr/bin/curl\" --output \"$archive\" \"https://example.invalid/$archive\"\n",
    );
    assert!(
        ci_pin_problem(&quoted)
            .unwrap()
            .contains("2 download URL commands, not one")
    );
    let exported = before(
        "          curl ",
        "          export archive=cargo-nextest-0.9.1-x86_64-unknown-linux-gnu.tar.gz\n",
    );
    assert!(
        ci_pin_problem(&exported)
            .unwrap()
            .contains("2 archive assignments, not one")
    );
    let only_exported = step.replacen("          archive=", "          export archive=", 1);
    assert!(
        ci_pin_problem(&only_exported)
            .unwrap()
            .contains("not the supported commands")
    );
    for line in [
        "          rm -f \"$archive\"\n",
        "          url=https://example.invalid\n",
    ] {
        assert!(
            ci_pin_problem(&before("          printf ", line))
                .unwrap()
                .contains("not the supported commands"),
            "{line}"
        );
    }
    let elsewhere = step.replacen("--output \"$archive\"", "--output \"other\"", 1);
    assert!(
        ci_pin_problem(&elsewhere)
            .unwrap()
            .contains("download writes")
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

/// A context and a binding for a stage that must stop before it runs a
/// tool or reads a file of the package.
#[cfg(unix)]
pub(super) fn unused(
    root: &std::path::Path,
) -> (crate::fault_gate::Context, crate::fault_gate::Bound) {
    let context = crate::fault_gate::Context {
        tools: crate::wipe::capture::Tools::unused(),
        host: String::new(),
        nextest: std::path::PathBuf::new(),
        inherited: Vec::new(),
    };
    let bound = crate::fault_gate::Bound {
        id: String::new(),
        dir: std::path::PathBuf::new(),
        files: Vec::new(),
        workspace: crate::metadata::Workspace {
            root: root.to_path_buf(),
            target_dir: root.join("target"),
            members: Vec::new(),
            packages: Vec::new(),
        },
    };
    (context, bound)
}

/// The leaf the witness stage makes for this process, below `target`.
#[cfg(unix)]
fn witness_leaf(target: &Path) -> std::path::PathBuf {
    target
        .join("xtask-self-test")
        .join(format!("check-fault-witness-{}", std::process::id()))
}

#[cfg(unix)]
#[test]
fn the_witness_stage_changes_nothing_behind_a_linked_parent() {
    let base = crate::fixture::fresh_dir(&std::env::temp_dir(), "fault-witness-link").unwrap();
    std::fs::create_dir_all(&base).unwrap();
    let base = std::fs::canonicalize(&base).unwrap();
    let root = base.join("root");
    let elsewhere = base.join("elsewhere");
    // A link at `target`, then a real `target` with a link at
    // `target/xtask-self-test`: the external tree holds the leaf's name.
    for (link, points) in [
        (root.join("target"), elsewhere.clone()),
        (
            root.join("target").join("xtask-self-test"),
            elsewhere.join("xtask-self-test"),
        ),
    ] {
        crate::fixture::remove_dir(&root).unwrap();
        crate::fixture::remove_dir(&elsewhere).unwrap();
        let kept = witness_leaf(&elsewhere).join("kept");
        crate::fixture::write_file(&kept, "kept\n").unwrap();
        std::fs::create_dir_all(link.parent().unwrap()).unwrap();
        std::os::unix::fs::symlink(&points, &link).unwrap();
        let (context, bound) = unused(&root);
        let refused =
            super::witness_stage(&context, &root, &bound, &super::Options::production(), &[])
                .unwrap_err();
        assert!(refused.missing, "{refused:?}");
        assert!(
            refused
                .problems
                .iter()
                .any(|problem| problem.contains("is a link")),
            "{refused:?}"
        );
        assert_eq!(std::fs::read_to_string(&kept).unwrap(), "kept\n");
        assert_eq!(
            std::fs::read_dir(witness_leaf(&elsewhere)).unwrap().count(),
            1
        );
        assert_eq!(
            std::fs::read_dir(elsewhere.join("xtask-self-test"))
                .unwrap()
                .count(),
            1
        );
    }
    crate::fixture::remove_dir(&base).unwrap();
}

/// A directory that looks like a checkout of its own: a workspace manifest
/// beside `.git`.
fn other_checkout(case: &str) -> std::path::PathBuf {
    let base = crate::fixture::fresh_dir(&std::env::temp_dir(), case).unwrap();
    crate::fixture::write_file(&base.join("Cargo.toml"), "[workspace]\n").unwrap();
    std::fs::create_dir_all(base.join(".git")).unwrap();
    std::fs::create_dir_all(base.join("crates")).unwrap();
    std::fs::canonicalize(base).unwrap()
}

#[test]
fn an_invocation_in_another_checkout_is_missing_naming_both() {
    let other = other_checkout("fault-other-checkout");
    let built = checkout_root().unwrap();
    for (self_test, here) in [(false, other.clone()), (true, other.join("crates"))] {
        let mut output = Vec::new();
        let found = super::run_in(self_test, &here, &mut output).unwrap_err();
        assert_eq!(found.exit_code(), 2, "{found}");
        let line = found.to_string();
        assert!(line.starts_with("MISSING: check-fault: "), "{line}");
        assert!(line.contains(&other.display().to_string()), "{line}");
        assert!(line.contains(&built.display().to_string()), "{line}");
        assert_eq!(output, Vec::<u8>::new());
    }
    crate::fixture::remove_dir(&other).unwrap();
}

#[test]
fn the_invoked_checkout_is_found_from_the_working_directory_up() {
    let built = checkout_root().unwrap();
    for here in [
        built.clone(),
        built.join("crates").join("xtask").join("src"),
    ] {
        assert_eq!(super::invoked_checkout(&here).unwrap(), built);
    }
    let other = other_checkout("fault-checkout-up");
    assert_eq!(
        super::invoked_checkout(&other.join("crates")).unwrap(),
        other
    );
    // A manifest without a workspace table, or without `.git` beside it,
    // is passed over for the one above.
    let member = other.join("crates").join("member");
    crate::fixture::write_file(&member.join("Cargo.toml"), "[package]\n").unwrap();
    std::fs::create_dir_all(member.join(".git")).unwrap();
    let nested = other.join("crates").join("nested");
    crate::fixture::write_file(&nested.join("Cargo.toml"), "[workspace]\n").unwrap();
    for here in [member, nested] {
        assert_eq!(super::invoked_checkout(&here).unwrap(), other);
    }
    crate::fixture::remove_dir(&other).unwrap();
}
