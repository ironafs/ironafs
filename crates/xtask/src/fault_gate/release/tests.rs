// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The release stage's judgement of recorded builds: the green, each red,
//! and each refusal; the guard read from the held text; and the commands
//! the stage runs.

use std::path::PathBuf;

use super::{
    Identities, Output, Run, SUBCOMMANDS, green, guard_line, guard_message, outside_configuration,
    red,
};
use crate::fault_gate::held;

const DISK: &str = "path+file:///f/crates/ironafs-disk#0.0.0";
const CLI: &str = "path+file:///f/crates/ironafs-cli#0.0.0";

/// The identities of a fixture written under a temporary directory, with
/// its `entry.rs`, so the span resolves.
fn identities(case: &str) -> Identities {
    let fixture =
        crate::fixture::fresh_dir(&std::env::temp_dir(), &format!("fault-release-{case}")).unwrap();
    let entry = fixture.join(held::DIR).join(held::ENTRY);
    crate::fixture::write_file(&entry, held::ENTRY_RS).unwrap();
    let fixture = std::fs::canonicalize(&fixture).unwrap();
    Identities {
        disk: DISK.to_owned(),
        cli: CLI.to_owned(),
        entry: fixture.join(held::DIR).join(held::ENTRY),
        fixture,
    }
}

fn finish(identities: &Identities) {
    crate::fixture::remove_dir(&identities.fixture).unwrap();
}

fn disk_artifact(features: &str, debug_assertions: bool, fresh: bool) -> String {
    format!(
        r#"{{"reason":"compiler-artifact","package_id":"{DISK}","target":{{"kind":["lib"],"name":"ironafs_disk"}},"profile":{{"debug_assertions":{debug_assertions},"test":false}},"features":{features},"fresh":{fresh}}}"#
    )
}

fn cli_artifact() -> String {
    format!(
        r#"{{"reason":"compiler-artifact","package_id":"{CLI}","target":{{"kind":["bin"],"name":"afs"}},"profile":{{"debug_assertions":false,"test":false}},"features":[],"fresh":false}}"#
    )
}

fn guard_error(package: &str, line: usize, message: &str) -> String {
    format!(
        r#"{{"reason":"compiler-message","package_id":"{package}","target":{{"kind":["lib"],"name":"ironafs_disk"}},"message":{{"level":"error","message":"{}","spans":[{{"is_primary":true,"file_name":"crates/ironafs-disk/src/gate/door/entry.rs","line_start":{line},"column_start":1}}]}}}}"#,
        message.replace('"', "\\\"")
    )
}

fn output(status: i32, lines: &[String]) -> Output {
    let mut stdout = lines.join("\n");
    stdout.push('\n');
    Output {
        status: Some(status),
        stdout: stdout.into_bytes(),
    }
}

const FAILED: &str = r#"{"reason":"build-finished","success":false}"#;
const SUCCEEDED: &str = r#"{"reason":"build-finished","success":true}"#;

#[test]
fn guard_is_read_from_the_held_entry_text() {
    assert_eq!(guard_line(), Some(13));
    assert_eq!(
        guard_message().as_deref(),
        Some(
            "ironafs-disk: the feature `fault` is compiled without debug assertions, as in a \
             release build; no shipped build compiles it (ADR 0004, C4, point 3; test strategy, \
             S4)"
        )
    );
}

#[test]
fn subcommands_generate_no_lock_file() {
    for subcommand in SUBCOMMANDS {
        assert!(
            !matches!(
                subcommand,
                "generate-lockfile" | "update" | "fetch" | "vendor"
            ),
            "{subcommand}"
        );
    }
}

#[test]
fn green_passes_the_recorded_clean_build() {
    let found = identities("green");
    let warning = r#"{"reason":"compiler-message","message":{"level":"warning","message":"w"}}"#;
    let clean = output(
        0,
        &[
            disk_artifact("[]", false, false),
            warning.to_owned(),
            cli_artifact(),
            SUCCEEDED.to_owned(),
        ],
    );
    green(&clean, &found).unwrap();
    finish(&found);
}

#[test]
fn green_refuses_another_disk_artifact_or_no_afs() {
    let found = identities("green-refused");
    for (lines, problem) in [
        (
            vec![
                disk_artifact("[]", false, false).replace(DISK, "path+file:///x#0.0.0"),
                cli_artifact(),
            ],
            "outside the fixture",
        ),
        (
            vec![disk_artifact("[]", false, true), cli_artifact()],
            "not a fresh lib with features []",
        ),
        (
            vec![disk_artifact(r#"["fault"]"#, false, false), cli_artifact()],
            "not a fresh lib with features []",
        ),
        (
            vec![disk_artifact("[]", false, false)],
            "exactly one disk and one afs artifact",
        ),
    ] {
        let mut lines = lines;
        lines.push(SUCCEEDED.to_owned());
        let problem_found = green(&output(0, &lines), &found).unwrap_err();
        assert!(problem_found.contains(problem), "{problem_found}");
    }
    finish(&found);
}

fn the_guard() -> (usize, String) {
    (guard_line().unwrap(), guard_message().unwrap())
}

#[test]
fn red_passes_the_guard_alone_at_its_line() {
    let found = identities("red");
    let (line, message) = the_guard();
    let recorded = output(101, &[guard_error(DISK, line, &message), FAILED.to_owned()]);
    for run in [Run::Selection, Run::RawCfg] {
        red(&recorded, run, &found, line, &message).unwrap();
    }
    finish(&found);
}

#[test]
fn red_refuses_each_other_failure() {
    let found = identities("red-refused");
    let (line, message) = the_guard();
    let guard = guard_error(DISK, line, &message);
    for (lines, problem) in [
        (
            vec![guard.clone(), guard.clone()],
            "reported 2 errors, not the guard's alone",
        ),
        (
            vec![guard_error(
                "path+file:///f/crates/other#0.0.0",
                line,
                &message,
            )],
            "not in the fixture disk's library",
        ),
        (
            vec![guard.replace(r#""name":"ironafs_disk""#, r#""name":"other""#)],
            "not in the fixture disk's library",
        ),
        (
            vec![guard_error(DISK, line + 1, &message)],
            "is not at entry.rs line 13, column 1",
        ),
        (
            vec![guard_error(DISK, line, "another message")],
            "is not the guard's",
        ),
    ] {
        let mut lines = lines;
        lines.push(FAILED.to_owned());
        let problem_found =
            red(&output(101, &lines), Run::Selection, &found, line, &message).unwrap_err();
        assert!(problem_found.contains(problem), "{problem_found}");
    }
    finish(&found);
}

#[test]
fn red_that_succeeds_reports_the_observed_fields_and_no_cause() {
    let found = identities("red-succeeded");
    let (line, message) = the_guard();
    for (run, features, debug_assertions, report) in [
        (
            Run::Selection,
            r#"["fault"]"#,
            false,
            "the Cargo-selection red succeeded where the guard's error was required; Cargo \
             reported features [\"fault\"] and profile.debug_assertions false for ironafs-disk",
        ),
        (
            Run::Selection,
            r#"["fault"]"#,
            true,
            "the Cargo-selection red succeeded where the guard's error was required; Cargo \
             reported features [\"fault\"] and profile.debug_assertions true for ironafs-disk",
        ),
        (
            Run::Selection,
            "[]",
            false,
            "the Cargo-selection red succeeded where the guard's error was required; Cargo \
             reported no fault feature for ironafs-disk (features: [])",
        ),
        (
            Run::RawCfg,
            "[]",
            false,
            "the raw-cfg red succeeded where the guard's error was required; Cargo reported no \
             fault feature for ironafs-disk (features: [])",
        ),
    ] {
        let recorded = output(
            0,
            &[
                disk_artifact(features, debug_assertions, false),
                cli_artifact(),
                SUCCEEDED.to_owned(),
            ],
        );
        assert_eq!(
            red(&recorded, run, &found, line, &message).unwrap_err(),
            report
        );
    }
    finish(&found);
}

#[test]
fn outside_configuration_finds_an_ancestor_s_file_and_not_the_root_s() {
    let base = crate::fixture::fresh_dir(&std::env::temp_dir(), "fault-ancestors").unwrap();
    let base = {
        std::fs::create_dir_all(&base).unwrap();
        std::fs::canonicalize(&base).unwrap()
    };
    let root = base.join("root");
    let fixture = root.join("target/check-fault/fixture");
    std::fs::create_dir_all(&fixture).unwrap();
    crate::fixture::write_file(&root.join(".cargo/config.toml"), "").unwrap();
    let ancestors_clean = outside_configuration(&fixture, &root)
        .unwrap()
        .into_iter()
        .filter(|path| path.starts_with(&base))
        .collect::<Vec<PathBuf>>();
    assert_eq!(ancestors_clean, Vec::<PathBuf>::new());
    crate::fixture::write_file(&base.join(".cargo/config.toml"), "").unwrap();
    crate::fixture::write_file(&root.join("target/.cargo/config"), "").unwrap();
    let found: Vec<PathBuf> = outside_configuration(&fixture, &root)
        .unwrap()
        .into_iter()
        .filter(|path| path.starts_with(&base))
        .collect();
    assert_eq!(
        found,
        [
            root.join("target/.cargo/config"),
            base.join(".cargo/config.toml")
        ]
    );
    crate::fixture::remove_dir(&base).unwrap();
}

/// `cargo metadata` output for a fixture whose members are `names`, each
/// with one library target.
fn metadata(names: &[&str]) -> String {
    let id = |name: &str| format!("path+file:///f/crates/{name}#0.0.0");
    let packages: Vec<String> = names
        .iter()
        .map(|name| {
            format!(
                r#"{{"name":"{name}","id":"{}","source":null,"features":{{}},"links":null,"manifest_path":"/f/crates/{name}/Cargo.toml","dependencies":[],"targets":[{{"kind":["lib"],"name":"x","src_path":"/f/crates/{name}/src/lib.rs","edition":"2024"}}]}}"#,
                id(name)
            )
        })
        .collect();
    let ids: Vec<String> = names
        .iter()
        .map(|name| format!("\"{}\"", id(name)))
        .collect();
    let nodes: Vec<String> = names
        .iter()
        .map(|name| format!(r#"{{"id":"{}","deps":[]}}"#, id(name)))
        .collect();
    format!(
        r#"{{"packages":[{}],"workspace_members":[{}],"resolve":{{"nodes":[{}]}},"target_directory":"/f/target","workspace_root":"/f"}}"#,
        packages.join(","),
        ids.join(","),
        nodes.join(",")
    )
}

#[test]
fn read_identities_takes_exactly_the_two_members() {
    let fixture = std::path::Path::new("/f");
    let two =
        crate::metadata::parse_workspace(&metadata(&["ironafs-disk", "ironafs-cli"])).unwrap();
    let found = super::read_identities(&two, fixture).unwrap();
    assert_eq!(found.disk, DISK);
    assert_eq!(found.cli, CLI);
    for names in [
        &["ironafs-disk"][..],
        &["ironafs-cli"][..],
        &["ironafs-disk", "ironafs-cli", "third"][..],
    ] {
        let workspace = crate::metadata::parse_workspace(&metadata(names)).unwrap();
        assert!(
            super::read_identities(&workspace, fixture).is_err(),
            "{names:?}"
        );
    }
}

/// The pinned Cargo running these tests, run `--locked` on a two-member
/// fixture whose lock file is `lock`; whether it passed, and the lock's
/// text after.
fn locked_metadata(case: &str, lock: &str) -> (bool, String) {
    let dir =
        crate::fixture::fresh_dir(&std::env::temp_dir(), &format!("fault-lock-{case}")).unwrap();
    std::fs::create_dir_all(&dir).unwrap();
    crate::fixture::write_file(
        &dir.join("Cargo.toml"),
        "[workspace]\nresolver = \"3\"\nmembers = [\"crates/*\"]\n\n[workspace.package]\nversion = \"0.0.0\"\nedition = \"2024\"\n",
    )
    .unwrap();
    for (name, dependencies) in [
        ("ironafs-disk", ""),
        (
            "ironafs-cli",
            "ironafs-disk = { path = \"../ironafs-disk\" }\n",
        ),
    ] {
        let manifest = format!(
            "[package]\nname = \"{name}\"\nversion.workspace = true\nedition.workspace = true\n\n[dependencies]\n{dependencies}"
        );
        crate::fixture::write_file(&dir.join(format!("crates/{name}/Cargo.toml")), &manifest)
            .unwrap();
        crate::fixture::write_file(&dir.join(format!("crates/{name}/src/lib.rs")), "").unwrap();
    }
    let lock_path = dir.join("Cargo.lock");
    crate::fixture::write_file(&lock_path, lock).unwrap();
    let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let status = crate::Command::new(cargo)
        .current_dir(&dir)
        .args(["metadata", "--locked", "--offline", "--format-version", "1"])
        .output()
        .unwrap()
        .status;
    let after = std::fs::read_to_string(&lock_path).unwrap();
    crate::fixture::remove_dir(&dir).unwrap();
    (status.success(), after)
}

#[test]
fn held_lock_text_is_accepted_as_held_and_a_mismatch_is_refused_unwritten() {
    assert_eq!(
        locked_metadata("held", held::FIXTURE_LOCK),
        (true, held::FIXTURE_LOCK.to_owned())
    );
    for (case, lock) in [
        (
            "no-dependency",
            held::FIXTURE_LOCK.replace("dependencies = [\n \"ironafs-disk\",\n]\n", ""),
        ),
        (
            "version",
            held::FIXTURE_LOCK.replace("version = \"0.0.0\"", "version = \"0.0.1\""),
        ),
    ] {
        assert_eq!(
            locked_metadata(case, &lock),
            (false, lock.clone()),
            "{case}"
        );
    }
}

/// The pinned Cargo's `--locked` accepts, and leaves unwritten, a lock
/// text with a third, unused package entry: it is not a resolution Cargo
/// must update. The held text's two packages are not shown by `--locked`
/// alone; they are the held text itself, which the module holds.
#[test]
fn held_lock_text_with_an_unused_third_entry_is_accepted_unwritten() {
    let lock = format!(
        "{}\n[[package]]\nname = \"third\"\nversion = \"0.0.0\"\n",
        held::FIXTURE_LOCK
    );
    assert_eq!(locked_metadata("third", &lock), (true, lock.clone()));
}

#[test]
fn green_refuses_a_bin_artifact_not_named_afs() {
    let found = identities("green-not-afs");
    let other = cli_artifact().replace(r#""name":"afs""#, r#""name":"other""#);
    let lines = [
        disk_artifact("[]", false, false),
        other,
        SUCCEEDED.to_owned(),
    ];
    assert!(
        green(&output(0, &lines), &found)
            .unwrap_err()
            .contains("not a fresh bin named afs")
    );
    finish(&found);
}

#[test]
fn red_refuses_a_malformed_level_an_unknown_record_and_an_ambiguous_span() {
    let found = identities("red-malformed");
    let (line, message) = the_guard();
    let guard = guard_error(DISK, line, &message);
    let no_level = guard.replace(r#""level":"error","#, "");
    let unknown = r#"{"reason":"something-new"}"#.to_owned();
    let two_spans = guard.replace(
        r#""spans":[{"#,
        r#""spans":[{"is_primary":true,"file_name":"crates/ironafs-disk/src/lib.rs","line_start":1,"column_start":1},{"#,
    );
    for (lines, problem) in [
        (vec![no_level], "a compiler message whose level is not"),
        (vec![guard.clone(), unknown], "a message of another reason"),
        (vec![two_spans], "not exactly one primary span"),
    ] {
        let mut lines = lines;
        lines.push(FAILED.to_owned());
        let problem_found =
            red(&output(101, &lines), Run::Selection, &found, line, &message).unwrap_err();
        assert!(problem_found.contains(problem), "{problem_found}");
    }
    finish(&found);
}

#[test]
fn red_that_succeeds_tells_a_missing_features_field_from_an_empty_one() {
    let found = identities("red-features-missing");
    let (line, message) = the_guard();
    let disk = disk_artifact("[]", false, false).replace(r#""features":[],"#, "");
    let recorded = output(0, &[disk, cli_artifact(), SUCCEEDED.to_owned()]);
    assert_eq!(
        red(&recorded, Run::Selection, &found, line, &message).unwrap_err(),
        "the Cargo-selection red succeeded where the guard's error was required; Cargo \
         reported no features field for ironafs-disk"
    );
    finish(&found);
}

#[cfg(unix)]
#[test]
fn outside_configuration_is_an_error_where_an_ancestor_cannot_be_inspected() {
    use std::os::unix::fs::PermissionsExt;
    let base = crate::fixture::fresh_dir(&std::env::temp_dir(), "fault-ancestors-closed").unwrap();
    let closed = base.join("closed");
    std::fs::create_dir_all(&closed).unwrap();
    std::fs::set_permissions(&closed, std::fs::Permissions::from_mode(0o000)).unwrap();
    let found = outside_configuration(&closed.join("root/target/fixture"), &closed.join("root"));
    std::fs::set_permissions(&closed, std::fs::Permissions::from_mode(0o700)).unwrap();
    assert!(found.unwrap_err().contains("cannot be inspected"));
    crate::fixture::remove_dir(&base).unwrap();
}

#[test]
fn red_that_succeeds_tells_a_malformed_features_field_from_a_missing_one() {
    let found = identities("red-features-malformed");
    let (line, message) = the_guard();
    let disk = disk_artifact(r#""fault""#, false, false);
    let recorded = output(0, &[disk, cli_artifact(), SUCCEEDED.to_owned()]);
    assert_eq!(
        red(&recorded, Run::Selection, &found, line, &message).unwrap_err(),
        "the Cargo-selection red succeeded where the guard's error was required; Cargo \
         reported a features field for ironafs-disk that is not an array of strings: \"fault\""
    );
    finish(&found);
}

#[test]
fn outside_configuration_reads_a_file_named_cargo_as_no_configuration() {
    let base = crate::fixture::fresh_dir(&std::env::temp_dir(), "fault-ancestors-file").unwrap();
    let root = base.join("root");
    std::fs::create_dir_all(root.join("target/fixture")).unwrap();
    crate::fixture::write_file(&base.join(".cargo"), "not a directory\n").unwrap();
    let found = outside_configuration(&root.join("target/fixture"), &root)
        .unwrap()
        .into_iter()
        .filter(|path| path.starts_with(&base))
        .count();
    assert_eq!(found, 0);
    crate::fixture::remove_dir(&base).unwrap();
}

#[cfg(unix)]
#[test]
fn fixture_metadata_that_cannot_run_is_missing_and_a_failed_run_is_refused() {
    use std::os::unix::process::ExitStatusExt;
    let fixture = std::path::Path::new("/f");
    let launch = super::read_metadata_output(
        Err(std::io::Error::from(std::io::ErrorKind::NotFound)),
        fixture,
    );
    assert!(launch.is_err_and(|refused| refused.missing));
    let failed = std::process::Output {
        status: std::process::ExitStatus::from_raw(101 << 8),
        stdout: Vec::new(),
        stderr: b"error: cannot update the lock file\n".to_vec(),
    };
    let refused = super::read_metadata_output(Ok(failed), fixture).unwrap_err();
    assert!(!refused.missing);
    assert!(
        refused
            .problems
            .iter()
            .any(|problem| problem.contains("cargo metadata in the fixture failed"))
    );
    let unreadable = std::process::Output {
        status: std::process::ExitStatus::from_raw(0),
        stdout: b"not json".to_vec(),
        stderr: Vec::new(),
    };
    assert!(
        super::read_metadata_output(Ok(unreadable), fixture).is_err_and(|refused| refused.missing)
    );
}

#[cfg(unix)]
#[test]
fn placed_below_refuses_a_fixture_behind_a_linked_target_directory() {
    let base = crate::fixture::fresh_dir(&std::env::temp_dir(), "fault-placed").unwrap();
    std::fs::create_dir_all(&base).unwrap();
    let base = std::fs::canonicalize(&base).unwrap();
    let root = base.join("root");
    let fixture = root.join("target/xtask-self-test/check-fault-release-1/fixture");
    std::fs::create_dir_all(&fixture).unwrap();
    super::placed_below(&fixture, &root).unwrap();
    crate::fixture::remove_dir(&root.join("target")).unwrap();
    let elsewhere = base.join("elsewhere");
    std::fs::create_dir_all(elsewhere.join("xtask-self-test/check-fault-release-1/fixture"))
        .unwrap();
    std::os::unix::fs::symlink(&elsewhere, root.join("target")).unwrap();
    let found = super::placed_below(&fixture, &root).unwrap_err();
    assert!(found.contains("is a link"), "{found}");
    crate::fixture::remove_dir(&base).unwrap();
}

/// A context and a binding for a stage that must stop before it runs a
/// tool or reads a file of the package.
#[cfg(unix)]
fn unused(root: &std::path::Path) -> (crate::fault_gate::Context, crate::fault_gate::Bound) {
    let context = crate::fault_gate::Context {
        tools: crate::wipe::capture::Tools::unused(),
        host: String::new(),
        nextest: PathBuf::new(),
        inherited: Vec::new(),
    };
    let bound = crate::fault_gate::Bound {
        id: String::new(),
        dir: PathBuf::new(),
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

/// The leaf the stage makes for this process, below `target`.
#[cfg(unix)]
fn leaf(target: &std::path::Path) -> PathBuf {
    target
        .join("xtask-self-test")
        .join(format!("check-fault-release-{}", std::process::id()))
}

#[cfg(unix)]
#[test]
fn the_stage_changes_nothing_behind_a_linked_parent() {
    let base = crate::fixture::fresh_dir(&std::env::temp_dir(), "fault-stage-link").unwrap();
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
        let kept = leaf(&elsewhere).join("kept");
        crate::fixture::write_file(&kept, "kept\n").unwrap();
        std::fs::create_dir_all(link.parent().unwrap()).unwrap();
        std::os::unix::fs::symlink(&points, &link).unwrap();
        let (context, bound) = unused(&root);
        let refused = super::stage(&context, &root, &bound, &[]).unwrap_err();
        assert!(refused.missing, "{refused:?}");
        assert!(
            refused
                .problems
                .iter()
                .any(|problem| problem.contains("is a link")),
            "{refused:?}"
        );
        assert_eq!(std::fs::read_to_string(&kept).unwrap(), "kept\n");
        assert_eq!(std::fs::read_dir(leaf(&elsewhere)).unwrap().count(), 1);
        assert_eq!(
            std::fs::read_dir(elsewhere.join("xtask-self-test"))
                .unwrap()
                .count(),
            1
        );
    }
    crate::fixture::remove_dir(&base).unwrap();
}

#[cfg(unix)]
#[test]
fn the_stage_keeps_a_leaf_it_did_not_make() {
    let base = crate::fixture::fresh_dir(&std::env::temp_dir(), "fault-stage-stale").unwrap();
    std::fs::create_dir_all(&base).unwrap();
    let root = std::fs::canonicalize(&base).unwrap();
    let kept = leaf(&root.join("target")).join("kept");
    crate::fixture::write_file(&kept, "kept\n").unwrap();
    let (context, bound) = unused(&root);
    let refused = super::stage(&context, &root, &bound, &[]).unwrap_err();
    assert!(refused.missing, "{refused:?}");
    assert!(
        refused
            .problems
            .iter()
            .any(|problem| problem.contains("already exists")),
        "{refused:?}"
    );
    assert_eq!(std::fs::read_to_string(&kept).unwrap(), "kept\n");
    crate::fixture::remove_dir(&base).unwrap();
}
