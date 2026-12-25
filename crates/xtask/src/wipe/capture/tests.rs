// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Positive and negative evidence from the binary stop and capture records.

use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};

use super::{
    OVERRIDES_PROFILE, SESSION_ENV, Session, Stage, Tools, cargo_messages, config_overrides,
    forward, require_binary_stop,
};
use crate::Error;
use crate::fixture::{command_args_and_envs, remove_dir, test_dir, write_file};
use crate::os::pin::Pinned;

const TARGET: &str = "x86_64-unknown-linux-gnu";
const MARKER: &str = "error: ironafs-wipe-stop-capture-1-0";
const TERMINAL: &str = "error: could not compile `ironafs-cli` (bin \"afs\")\n\nCaused by:\n  process didn't exit successfully: (exit status: 86)\n";

fn test_tools(cargo_home: &Path) -> Tools {
    Tools {
        pinned: Pinned {
            rustc: PathBuf::from("/pinned/bin/rustc"),
        },
        cargo: PathBuf::from("/pinned/bin/cargo"),
        wrapper: PathBuf::from("/xtask"),
        cargo_home: cargo_home.to_path_buf(),
        verified_compiler: true,
    }
}

#[test]
fn binary_marker_must_be_the_sole_cargo_failure() {
    let stderr = format!("{MARKER}\n{TERMINAL}");
    require_binary_stop(Some(101), stderr.as_bytes(), MARKER).unwrap();
    let with_dependency_failure =
        format!("{MARKER}\nerror: could not compile `fixture-dep` (lib)\n{TERMINAL}");
    for (status, stderr, marker) in [
        (Some(0), stderr.as_str(), MARKER),
        (
            Some(101),
            stderr.as_str(),
            "error: ironafs-wipe-stop-capture-1-1",
        ),
        (Some(101), with_dependency_failure.as_str(), MARKER),
        (Some(101), TERMINAL, MARKER),
    ] {
        let Error::Rules { violations, .. } =
            require_binary_stop(status, stderr.as_bytes(), marker).unwrap_err()
        else {
            panic!("expected binary stop refusal")
        };
        assert_eq!(
            violations,
            ["Cargo did not end solely at the expected afs binary marker"]
        );
    }
}

#[test]
fn binary_stop_does_not_hide_a_json_dependency_error() {
    let stdout = br#"{"reason":"compiler-message","message":{"level":"error"}}
{"reason":"build-finished","success":false}
"#;
    let Error::Rules { violations, .. } = cargo_messages(stdout, true, TARGET, &[]).unwrap_err()
    else {
        panic!("expected Cargo diagnostic refusal")
    };
    assert_eq!(
        violations,
        ["Cargo reported a compiler error during wipe capture"]
    );
}

#[test]
fn cargo_completion_must_match_the_stage_and_be_terminal() {
    let stdout = br#"{"reason":"build-finished","success":false}"#;
    assert!(
        cargo_messages(stdout, true, TARGET, &[])
            .unwrap()
            .is_empty()
    );
    assert!(matches!(
        cargo_messages(stdout, false, TARGET, &[]),
        Err(Error::UnexpectedOutput("Cargo build message sequence"))
    ));
    let duplicate = br#"{"reason":"build-finished","success":false}
{"reason":"build-finished","success":false}"#;
    assert!(matches!(
        cargo_messages(duplicate, true, TARGET, &[]),
        Err(Error::UnexpectedOutput("Cargo build message sequence"))
    ));
}

#[test]
fn capture_preserves_argument_boundaries_and_cannot_replace_a_record() {
    let dir = test_dir("wipe-capture-record").unwrap();
    let session = Session::create(
        &dir,
        Path::new("/compiler/bin/rustc"),
        Stage::Library,
        TARGET,
    )
    .unwrap();
    let argv = [
        "a path with spaces",
        "cfg=\"value with spaces\"",
        "line\nbreak",
        "",
    ];
    let arguments = argv.map(OsString::from);
    session.record(&arguments).unwrap();
    assert!(matches!(
        session.record(&[OsString::from("replacement")]),
        Err(Error::PathIo {
            operation: "publish wipe capture",
            ..
        })
    ));
    assert_eq!(session.records().unwrap(), [argv]);
    remove_dir(&dir).unwrap();
}

#[test]
fn internal_wrapper_requires_a_scoped_capture_session() {
    let mut diagnostics = Vec::new();
    assert!(matches!(
        forward(
            Path::new("outside-session"),
            [OsString::from("rustc")].into_iter(),
            &mut diagnostics
        ),
        Err(Error::UnexpectedOutput("internal wipe capture session"))
    ));
    assert_eq!(diagnostics, [] as [u8; 0]);
}

#[test]
fn build_command_removes_inherited_release_settings_and_keeps_its_own() {
    let dir = test_dir("wipe-capture-command").unwrap();
    let rustc = Path::new("/pinned/bin/rustc");
    let tools = test_tools(Path::new("/resolved/cargo"));
    let session = Session::create(&dir, rustc, Stage::Binary, TARGET).unwrap();
    let target_dir = dir.join("target");
    let inherited = [
        "PATH",
        "CARGO_PROFILE_RELEASE_OPT_LEVEL",
        "cargo_profile_release_lto",
        "CARGO_ENCODED_RUSTFLAGS",
        "CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUSTFLAGS",
        "CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUNNER",
        "CARGO_INCREMENTAL",
        "CARGO_BUILD_INCREMENTAL",
        "RUSTC_WRAPPER",
        "CARGO_HOME",
    ];
    let built = |flags: Option<&str>| {
        let command = tools
            .command(
                Path::new("/workspace"),
                &session,
                &target_dir,
                &dir,
                inherited.into_iter().map(OsString::from),
                |command| {
                    if let Some(flags) = flags {
                        command.env("CARGO_ENCODED_RUSTFLAGS", flags);
                    }
                },
            )
            .unwrap();
        command_args_and_envs(&command)
    };
    let build_dir = dir.display().to_string();
    let session_dir = session.dir.display().to_string();
    // A fixture's own flags, set by `configure`, are kept; with none, the
    // inherited flags are removed rather than set empty.
    for (flags, encoded) in [(None, None), (Some("-Cplanted"), Some("-Cplanted"))] {
        let (arguments, variables) = built(flags);
        assert!(
            arguments
                .windows(2)
                .any(|pair| pair == ["--target", TARGET]),
            "{arguments:?}"
        );
        for name in ["PATH", "CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUNNER"] {
            assert_eq!(variables.get(name), None, "{name} is left as it is");
        }
        for (name, value) in [
            ("CARGO_PROFILE_RELEASE_OPT_LEVEL", None),
            ("cargo_profile_release_lto", None),
            ("CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUSTFLAGS", None),
            ("CARGO_INCREMENTAL", None),
            ("CARGO_BUILD_INCREMENTAL", None),
            ("CARGO_ENCODED_RUSTFLAGS", encoded),
            ("RUSTC", Some("/pinned/bin/rustc")),
            ("RUSTC_WRAPPER", Some("/xtask")),
            ("RUSTC_WORKSPACE_WRAPPER", Some("")),
            ("CARGO_HOME", Some("/resolved/cargo")),
            ("CARGO_BUILD_BUILD_DIR", Some(build_dir.as_str())),
            (SESSION_ENV, Some(session_dir.as_str())),
        ] {
            assert_eq!(
                variables.get(name),
                Some(&value.map(str::to_owned)),
                "{name}"
            );
        }
    }
    remove_dir(&dir).unwrap();
}

#[test]
fn config_overrides_refuses_release_settings_in_every_spelling_and_nothing_else() {
    for (text, line, key) in [
        ("[profile.release]\nopt-level = 1\n", 1, "profile"),
        (
            "[build]\nrustflags = [\"-C\", \"opt-level=1\"]\n",
            2,
            "rustflags",
        ),
        (
            "[target.x86_64-unknown-linux-gnu]\nrustflags = []\n",
            2,
            "rustflags",
        ),
        ("build.incremental = true\n", 1, "incremental"),
        ("profile = { release = { lto = 1 } }\n", 1, "profile"),
        ("[\"profil\\u0065\" . release]\n", 1, "profile"),
        ("[PROFILE.release]\n", 1, "PROFILE"),
        ("include = [\"more.toml\"]\n", 1, "include"),
        ("profile = { include = \"more.toml\" }\n", 1, "include"),
    ] {
        assert_eq!(
            config_overrides(text),
            [format!("{line}: names `{key}`, {OVERRIDES_PROFILE}")],
            "{text:?}"
        );
    }
    assert_eq!(
        config_overrides("x = \"open\n"),
        ["1: cannot be read as TOML keys, so what it sets for the release builds is unknown"]
    );
    // Settings that leave the release builds alone pass.
    for text in [
        include_str!("../../../../../.cargo/config.toml"),
        "[build]\njobs = 4\nrustc-wrapper = \"sccache\"\n[target.x86_64-unknown-linux-gnu]\n\
         runner = \"true\"\n[net]\noffline = true\n",
    ] {
        assert_eq!(config_overrides(text), [] as [String; 0], "{text:?}");
    }
}

#[test]
fn check_config_refuses_cargo_home_override_and_unreadable_config() {
    let dir = test_dir("wipe-capture-check-config").unwrap();
    let workspace = dir.join("workspace");
    fs::create_dir_all(&workspace).unwrap();
    let home = dir.join("home");
    let home_config = home.join("config.toml");
    write_file(&home_config, "[profile.release]\nopt-level = 1\n").unwrap();

    let Error::Rules { violations, .. } = test_tools(&home).check_config([&workspace]).unwrap_err()
    else {
        panic!("expected cargo home configuration refusal");
    };
    assert_eq!(
        violations,
        [format!(
            "{}:1: names `profile`, {OVERRIDES_PROFILE}",
            home_config.display()
        )]
    );

    let unreadable = workspace.join(".cargo").join("config.toml");
    fs::create_dir_all(&unreadable).unwrap();
    let read_error = fs::read(&unreadable).unwrap_err();
    let empty_home = dir.join("empty-home");
    let Error::Rules { violations, .. } = test_tools(&empty_home)
        .check_config([&workspace])
        .unwrap_err()
    else {
        panic!("expected unreadable configuration refusal");
    };
    assert_eq!(
        violations,
        [format!(
            "{}: cannot be read ({read_error}), so what it sets for the release builds is \
             unknown",
            unreadable.display()
        )]
    );
    remove_dir(&dir).unwrap();
}

#[cfg(unix)]
#[test]
fn check_config_reads_from_where_a_symbolic_link_leads() {
    let dir = test_dir("wipe-capture-config-symlink").unwrap();
    let real_parent = dir.join("real");
    let real_target = real_parent.join("target");
    let written_parent = dir.join("written");
    let link_target = written_parent.join("target");
    fs::create_dir_all(&real_target).unwrap();
    fs::create_dir_all(&written_parent).unwrap();
    std::os::unix::fs::symlink(&real_target, &link_target).unwrap();

    // One configuration above the physical target, which the written path
    // does not pass, and one in the target itself.
    let physical_config = real_parent.join(".cargo").join("config.toml");
    let shared_config = real_target.join(".cargo").join("config.toml");
    write_file(&physical_config, "[profile.release]\nopt-level = 1\n").unwrap();
    write_file(&shared_config, "[build]\nrustflags = []\n").unwrap();
    let tools = test_tools(&dir.join("home"));
    let expected = [
        (physical_config, "1: names `profile`"),
        (shared_config, "2: names `rustflags`"),
    ]
    .map(|(path, problem)| {
        let path = fs::canonicalize(path).unwrap();
        format!("{}:{problem}, {OVERRIDES_PROFILE}", path.display())
    });

    let future = link_target.join("future").join("stage");
    for candidate in [link_target, future] {
        let Error::Rules { violations, .. } = tools.check_config([&candidate]).unwrap_err() else {
            panic!("expected symlink ancestor configuration refusal");
        };
        assert_eq!(violations, expected);
    }
    remove_dir(&dir).unwrap();
}

#[cfg(unix)]
#[test]
fn check_config_returns_the_paths_it_read_and_refuses_one_it_cannot_resolve() {
    let dir = test_dir("wipe-capture-config-resolve").unwrap();
    let real = dir.join("real");
    fs::create_dir_all(&real).unwrap();
    let link = dir.join("link");
    std::os::unix::fs::symlink(&real, &link).unwrap();
    let looped = dir.join("looped");
    std::os::unix::fs::symlink(&looped, &looped).unwrap();
    let tools = test_tools(&dir.join("home"));

    let physical = fs::canonicalize(&real).unwrap();
    assert_eq!(
        tools
            .check_config([&link, &link.join("future").join("stage")])
            .unwrap(),
        [physical.clone(), physical.join("future").join("stage")]
    );
    let error = tools.check_config([&looped.join("target")]).unwrap_err();
    assert!(!matches!(error, Error::Rules { .. }), "{error}");
    remove_dir(&dir).unwrap();
}
