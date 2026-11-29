// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests for the generated apt source and the archive signature check.

use std::ffi::OsString;
use std::fs;
use std::path::PathBuf;

use super::{check_apt_update, prepare, sources};
use crate::cell::Failure;
use crate::cell::definition::{Arch, parse};
use crate::cell::runtime::Ran;
use crate::cell::runtime::tests::{FakeRun, failed, no_such_image, ok};
use crate::cell::state::{RunDir, State, Unknown, down, teardown};

#[test]
fn sources_has_signed_by_and_no_trusted() {
    let definition = parse(include_str!("../../../cell/pins.txt")).unwrap();

    assert_eq!(
        sources(&definition),
        "Types: deb\n\
         URIs: https://snapshot.debian.org/archive/debian/20261120T023438Z\n\
         Suites: trixie\n\
         Components: main\n\
         Signed-By: /usr/share/keyrings/debian-archive-keyring.gpg\n"
    );
}

#[test]
fn apt_update_output_with_gpg_error_is_refused() {
    let mut ran = ok(b"");
    ran.stderr = include_bytes!("../../../tests/fixtures/cell/apt-update-gpg-error.txt").to_vec();

    assert_eq!(
        check_apt_update(&ran),
        Err(Failure::ArchiveNotVerified(
            "  The following signatures couldn't be verified because the public key is not \
             available: NO_PUBKEY 0000000000000000"
                .to_owned()
        ))
    );
}

#[test]
fn apt_update_warning_on_stdout_is_refused() {
    let ran = ok(b"Hit:1 https://snapshot.invalid trixie InRelease\nW: some warning\n");

    assert_eq!(
        check_apt_update(&ran),
        Err(Failure::ArchiveNotVerified("W: some warning".to_owned()))
    );
}

#[test]
fn apt_update_nonzero_status_is_refused() {
    assert_eq!(
        check_apt_update(&failed(100, b"E: failed to fetch\n")),
        Err(Failure::Step {
            name: "apt-get update",
            code: Some(100),
            detail: "E: failed to fetch".to_owned(),
        })
    );
}

#[test]
fn apt_update_clean_output_is_accepted() {
    let ran =
        ok(b"Get:1 https://snapshot.invalid trixie InRelease [140 kB]\nReading package lists...\n");

    assert_eq!(check_apt_update(&ran), Ok(()));
}

/// The committed amd64 base image, by its platform digest.
const BASE: &str = "docker.io/library/debian@sha256:bfc36aecdece0387418759dba474aa856c026ca8087da3606b41b90ab0509c99";

const BUILDER: &str = "ironafs-cell-r1-builder";

/// What the engine reports for a base image it holds.
fn present() -> Ran {
    ok(b"linux/amd64\n")
}

/// A run directory under a fresh target, holding a key file.
fn keyed_run_dir(name: &str) -> (PathBuf, RunDir) {
    let target = std::env::temp_dir().join(format!(
        "ironafs-xtask-cell-archive-{name}-{}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&target);
    let dir = RunDir::create(&target, "r1".to_owned()).unwrap();
    fs::create_dir(dir.root.join("keys")).unwrap();
    fs::write(dir.root.join("keys").join("rxkad.keytab"), b"key").unwrap();
    (target, dir)
}

/// Prepares the amd64 builder, then tears down from the state reloaded
/// from disk, as a later `cell down` after an interruption would.
fn prepare_then_teardown_from_disk(
    run: &mut FakeRun,
    dir: &RunDir,
) -> (Result<(), Failure>, Result<(), Failure>) {
    let definition = parse(include_str!("../../../cell/pins.txt")).unwrap();
    let prepared = prepare(
        run,
        &definition,
        Arch::Amd64,
        dir,
        &mut State::default(),
        BUILDER,
    );
    let recorded = State::load(dir).unwrap();
    (prepared, teardown(run, dir, &recorded))
}

fn removals(run: &FakeRun) -> Vec<Vec<OsString>> {
    run.steps
        .iter()
        .filter(|step| step.name.starts_with("remove "))
        .map(|step| step.args.clone())
        .collect()
}

fn os(args: &[&str]) -> Vec<OsString> {
    args.iter().map(OsString::from).collect()
}

#[test]
fn prepare_inspects_the_exact_base_reference_first() {
    let (target, dir) = keyed_run_dir("inspect-args");
    let mut run = FakeRun::strict();
    run.script("inspect base image", present());
    run.script("start builder", ok(b""));
    run.script("write sources", ok(b""));
    run.script("apt-get update", ok(b""));
    run.script("remove container", ok(b""));

    let _ = prepare_then_teardown_from_disk(&mut run, &dir);

    assert_eq!(
        run.steps[0].args,
        os(&[
            "image",
            "inspect",
            "--format",
            "{{.Os}}/{{.Architecture}}",
            BASE
        ])
    );
    fs::remove_dir_all(&target).unwrap();
}

#[test]
fn warm_base_image_survives_a_successful_run() {
    let (target, dir) = keyed_run_dir("warm-ok");
    let mut run = FakeRun::strict();
    run.script("inspect base image", present());
    run.script("start builder", ok(b""));
    run.script("write sources", ok(b""));
    run.script("apt-get update", ok(b""));
    run.script("remove container", ok(b""));

    let (prepared, torn_down) = prepare_then_teardown_from_disk(&mut run, &dir);

    assert_eq!(prepared, Ok(()));
    assert_eq!(torn_down, Ok(()));
    // The image was already there, so it is neither pulled nor removed.
    assert_eq!(
        run.names(),
        [
            "inspect base image",
            "start builder",
            "write sources",
            "apt-get update",
            "remove container",
        ]
    );
    assert_eq!(removals(&run), [os(&["rm", "-f", BUILDER])]);
    assert_eq!(run.unused(), Vec::<&str>::new());
    assert!(!dir.root.exists());
    fs::remove_dir_all(&target).unwrap();
}

#[test]
fn warm_base_image_survives_a_builder_failure() {
    for failing in ["start builder", "write sources", "apt-get update"] {
        let (target, dir) = keyed_run_dir("warm-fail");
        let mut run = FakeRun::strict();
        run.script("inspect base image", present());
        for step in ["start builder", "write sources", "apt-get update"] {
            if step == failing {
                run.script(step, failed(100, b"E: failed\n"));
                break;
            }
            run.script(step, ok(b""));
        }
        run.script("remove container", ok(b""));

        let (prepared, torn_down) = prepare_then_teardown_from_disk(&mut run, &dir);

        assert!(
            matches!(prepared, Err(Failure::Step { name, .. }) if name == failing),
            "{failing}: {prepared:?}"
        );
        assert_eq!(torn_down, Ok(()));
        assert_eq!(removals(&run), [os(&["rm", "-f", BUILDER])], "{failing}");
        assert_eq!(run.unused(), Vec::<&str>::new());
        assert!(!dir.root.exists());
        fs::remove_dir_all(&target).unwrap();
    }
}

#[test]
fn cold_base_image_pulled_by_the_run_is_removed_once() {
    let (target, dir) = keyed_run_dir("cold-ok");
    let mut run = FakeRun::strict();
    run.script("inspect base image", no_such_image());
    run.script("pull image", ok(b""));
    run.script("start builder", ok(b""));
    run.script("write sources", ok(b""));
    run.script("apt-get update", ok(b""));
    run.script("remove container", ok(b""));
    run.script("remove image", ok(b""));

    let (prepared, torn_down) = prepare_then_teardown_from_disk(&mut run, &dir);

    assert_eq!(prepared, Ok(()));
    assert_eq!(torn_down, Ok(()));
    assert_eq!(
        run.names(),
        [
            "inspect base image",
            "pull image",
            "start builder",
            "write sources",
            "apt-get update",
            "remove container",
            "remove image",
        ]
    );
    assert_eq!(
        removals(&run),
        [os(&["rm", "-f", BUILDER]), os(&["rmi", BASE])]
    );
    assert_eq!(run.unused(), Vec::<&str>::new());
    assert!(!dir.root.exists());
    fs::remove_dir_all(&target).unwrap();
}

#[test]
fn cold_pull_failing_before_the_reference_appears_is_torn_down() {
    let (target, dir) = keyed_run_dir("cold-before");
    let mut run = FakeRun::strict();
    run.script("inspect base image", no_such_image());
    run.script("pull image", failed(1, b"Error: network is unreachable\n"));
    // Nothing was pulled, so the engine reports the image already gone.
    run.script("remove image", no_such_image());

    let definition = parse(include_str!("../../../cell/pins.txt")).unwrap();
    let prepared = prepare(
        &mut run,
        &definition,
        Arch::Amd64,
        &dir,
        &mut State::default(),
        BUILDER,
    );
    // Ownership was written before the pull, so an interruption here is
    // recovered from the file alone.
    assert_eq!(
        fs::read_to_string(dir.root.join("state.txt")).unwrap(),
        format!("pulled {BASE}\n")
    );
    let torn_down = teardown(&mut run, &dir, &State::load(&dir).unwrap());

    assert!(matches!(
        prepared,
        Err(Failure::Step {
            name: "pull image",
            ..
        })
    ));
    assert_eq!(torn_down, Ok(()));
    assert_eq!(removals(&run), [os(&["rmi", BASE])]);
    assert_eq!(run.unused(), Vec::<&str>::new());
    assert!(!dir.root.exists());
    fs::remove_dir_all(&target).unwrap();
}

#[test]
fn cold_pull_interrupted_after_the_reference_appears_is_removed() {
    let (target, dir) = keyed_run_dir("cold-after");
    let mut run = FakeRun::strict();
    run.script("inspect base image", no_such_image());
    run.script("pull image", failed(130, b"interrupted\n"));
    run.script("remove image", ok(b""));

    let (prepared, torn_down) = prepare_then_teardown_from_disk(&mut run, &dir);

    assert!(matches!(
        prepared,
        Err(Failure::Step {
            name: "pull image",
            ..
        })
    ));
    assert_eq!(torn_down, Ok(()));
    assert_eq!(removals(&run), [os(&["rmi", BASE])]);
    assert_eq!(run.unused(), Vec::<&str>::new());
    assert!(!dir.root.exists());
    fs::remove_dir_all(&target).unwrap();
}

#[test]
fn base_image_probe_failure_takes_no_ownership_and_pulls_nothing() {
    let (target, dir) = keyed_run_dir("probe-fails");
    let mut run = FakeRun::strict();
    run.script(
        "inspect base image",
        failed(
            1,
            b"Cannot connect to the Docker daemon at unix:///var/run/docker.sock\n",
        ),
    );

    let (prepared, torn_down) = prepare_then_teardown_from_disk(&mut run, &dir);

    assert_eq!(
        prepared,
        Err(Failure::Step {
            name: "inspect base image",
            code: Some(1),
            detail: "Cannot connect to the Docker daemon at unix:///var/run/docker.sock".to_owned(),
        })
    );
    assert_eq!(torn_down, Ok(()));
    assert_eq!(run.names(), ["inspect base image"]);
    assert_eq!(run.unused(), Vec::<&str>::new());
    fs::remove_dir_all(&target).unwrap();
}

#[test]
fn base_image_of_another_platform_stops_before_any_builder() {
    let (target, dir) = keyed_run_dir("wrong-platform");
    let mut run = FakeRun::strict();
    run.script("inspect base image", ok(b"linux/arm64\n"));

    let (prepared, torn_down) = prepare_then_teardown_from_disk(&mut run, &dir);

    assert_eq!(
        prepared,
        Err(Failure::WrongPlatform {
            image: BASE.to_owned(),
            wanted: "linux/amd64".to_owned(),
            found: "linux/arm64".to_owned(),
        })
    );
    assert_eq!(torn_down, Ok(()));
    assert_eq!(run.names(), ["inspect base image"]);
    fs::remove_dir_all(&target).unwrap();
}

#[test]
fn ownership_not_written_means_nothing_is_pulled() {
    let (target, dir) = keyed_run_dir("unwritten");
    // The state file cannot be written once the run directory is gone.
    fs::remove_dir_all(&dir.root).unwrap();
    let definition = parse(include_str!("../../../cell/pins.txt")).unwrap();
    let mut run = FakeRun::strict();
    run.script("inspect base image", no_such_image());
    let mut state = State::default();

    let prepared = prepare(
        &mut run,
        &definition,
        Arch::Amd64,
        &dir,
        &mut state,
        BUILDER,
    );

    assert!(matches!(prepared, Err(Failure::Io { .. })), "{prepared:?}");
    assert_eq!(run.names(), ["inspect base image"]);
    // Nothing unwritten is torn down later either.
    assert_eq!(state, State::default());
    fs::remove_dir_all(&target).unwrap();
}

#[test]
fn failed_base_removal_is_reported_after_the_rest_and_retried() {
    let (target, dir) = keyed_run_dir("removal-fails");
    let mut run = FakeRun::strict();
    run.script("inspect base image", no_such_image());
    run.script("pull image", ok(b""));
    run.script("start builder", ok(b""));
    run.script("write sources", ok(b""));
    run.script("apt-get update", ok(b""));
    run.script("remove container", ok(b""));
    run.script(
        "remove image",
        failed(1, b"Error: image is in use by a container\n"),
    );

    let (prepared, torn_down) = prepare_then_teardown_from_disk(&mut run, &dir);

    assert_eq!(prepared, Ok(()));
    assert_eq!(
        torn_down,
        Err(Failure::Teardown(vec![Failure::Step {
            name: "remove image",
            code: Some(1),
            detail: "Error: image is in use by a container".to_owned(),
        }]))
    );
    assert_eq!(
        removals(&run),
        [os(&["rm", "-f", BUILDER]), os(&["rmi", BASE])]
    );
    assert!(!dir.root.join("keys").exists());
    assert_eq!(
        fs::read_to_string(dir.root.join("state.txt")).unwrap(),
        format!("pulled {BASE}\n")
    );

    // A retry removes only what remains, then the run directory.
    run.script("remove image", ok(b""));
    assert_eq!(
        teardown(&mut run, &dir, &State::load(&dir).unwrap()),
        Ok(())
    );
    assert_eq!(
        removals(&run),
        [
            os(&["rm", "-f", BUILDER]),
            os(&["rmi", BASE]),
            os(&["rmi", BASE])
        ]
    );
    assert!(!dir.root.exists());
    assert_eq!(down(&mut run, &target, Unknown::Keep), Ok(None));
    assert_eq!(run.unused(), Vec::<&str>::new());
    fs::remove_dir_all(&target).unwrap();
}

#[test]
fn base_image_answer_other_than_one_platform_line_is_refused() {
    for answer in [
        "",
        "\n",
        "linux/amd64\n\n",
        "linux/amd64\r\n",
        "linux/amd64\nlinux/amd64\n",
        "linux",
        "linux/",
        "/amd64",
        "linux/amd64/v8",
        "Linux/AMD64",
        " linux/amd64",
    ] {
        let (target, dir) = keyed_run_dir("answer-shape");
        let mut run = FakeRun::strict();
        run.script("inspect base image", ok(answer.as_bytes()));

        let (prepared, torn_down) = prepare_then_teardown_from_disk(&mut run, &dir);

        assert_eq!(
            prepared,
            Err(Failure::UnexpectedOutput {
                step: "inspect base image",
                line: 1,
            }),
            "{answer:?}"
        );
        assert_eq!(torn_down, Ok(()));
        assert_eq!(run.names(), ["inspect base image"], "{answer:?}");
        fs::remove_dir_all(&target).unwrap();
    }
}

#[test]
fn base_image_answer_without_a_final_newline_is_read() {
    let (target, dir) = keyed_run_dir("no-newline");
    let mut run = FakeRun::strict();
    run.script("inspect base image", ok(b"linux/amd64"));
    run.script("start builder", ok(b""));
    run.script("write sources", ok(b""));
    run.script("apt-get update", ok(b""));
    run.script("remove container", ok(b""));

    let (prepared, torn_down) = prepare_then_teardown_from_disk(&mut run, &dir);

    assert_eq!(prepared, Ok(()));
    assert_eq!(torn_down, Ok(()));
    assert_eq!(run.unused(), Vec::<&str>::new());
    fs::remove_dir_all(&target).unwrap();
}
