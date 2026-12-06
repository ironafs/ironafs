// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests for the run directory, the record of created objects, and
//! teardown from that record alone.

use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};

use super::{Kind, Object, RunDir, State, Unknown, down, teardown};
use crate::cell::Failure;
use crate::cell::runtime::tests::{FakeRun, failed, ok};

/// A fresh target directory for one test, private to its process.
fn target(name: &str) -> PathBuf {
    crate::fixture::test_dir(&format!("cell-state-{name}")).unwrap()
}

/// A run directory holding a key file and these recorded objects.
fn recorded(target: &Path, objects: Vec<Object>) -> (RunDir, State) {
    let dir = RunDir::create(target, "r1".to_owned()).unwrap();
    fs::create_dir(dir.root.join("keys")).unwrap();
    fs::write(dir.root.join("keys").join("rxkad.keytab"), b"key").unwrap();
    let mut state = State::default();
    for object in objects {
        state.record(&dir, object).unwrap();
    }
    (dir, state)
}

fn args(run: &FakeRun) -> Vec<Vec<OsString>> {
    run.steps.iter().map(|step| step.args.clone()).collect()
}

fn os(args: &[&str]) -> Vec<OsString> {
    args.iter().map(OsString::from).collect()
}

fn four_objects() -> Vec<Object> {
    vec![
        Object::Image("i".to_owned()),
        Object::Network("n".to_owned()),
        Object::Container("c1".to_owned()),
        Object::Container("c2".to_owned()),
    ]
}

#[test]
fn teardown_removes_in_reverse_order() {
    let target = target("reverse");
    let (dir, state) = recorded(&target, four_objects());
    let mut run = FakeRun::default();

    teardown(&mut run, &dir, &state).unwrap();

    assert_eq!(
        args(&run),
        vec![
            os(&["rm", "-f", "c2"]),
            os(&["rm", "-f", "c1"]),
            os(&["network", "rm", "n"]),
            os(&["rmi", "i"]),
        ]
    );
    fs::remove_dir_all(&target).unwrap();
}

#[test]
fn teardown_missing_object_is_not_an_error() {
    let target = target("missing");
    let (dir, state) = recorded(&target, four_objects());
    let mut run = FakeRun::default();
    run.script(
        "remove container",
        failed(1, b"Error response from daemon: No such container: c2\n"),
    );
    run.script(
        "remove network",
        failed(
            1,
            b"Error: unable to find network with name or ID n: network not found\n",
        ),
    );
    run.script("remove image", failed(1, b"Error: i: image not known\n"));

    assert_eq!(teardown(&mut run, &dir, &state), Ok(()));
    assert!(!dir.root.exists());
    fs::remove_dir_all(&target).unwrap();
}

#[test]
fn teardown_other_failure_is_reported_and_rest_still_run() {
    let target = target("other-failure");
    let (dir, state) = recorded(&target, four_objects());
    let mut run = FakeRun::default();
    run.script(
        "remove container",
        failed(1, b"Error: cannot remove container c2: device busy\n"),
    );

    let result = teardown(&mut run, &dir, &state);

    assert_eq!(
        result,
        Err(Failure::Teardown(vec![Failure::Step {
            name: "remove container",
            code: Some(1),
            detail: "Error: cannot remove container c2: device busy".to_owned(),
        }]))
    );
    assert_eq!(run.steps.len(), 4);
    // What was not removed stays recorded for the next `down`; the keys go.
    assert_eq!(
        State::load(&dir).unwrap(),
        State {
            objects: vec![Object::Container("c2".to_owned())]
        }
    );
    assert!(!dir.root.join("keys").exists());
    fs::remove_dir_all(&target).unwrap();
}

#[test]
fn teardown_deletes_run_dir() {
    let target = target("deletes");
    let (dir, state) = recorded(&target, four_objects());

    teardown(&mut FakeRun::default(), &dir, &state).unwrap();

    assert!(!dir.root.exists());
    fs::remove_dir_all(&target).unwrap();
}

#[test]
fn down_twice_second_is_noop() {
    let target = target("down-twice");
    let _ = recorded(&target, four_objects());
    let mut run = FakeRun::default();

    assert_eq!(
        down(&mut run, &target, Unknown::Keep),
        Ok(Some("r1".to_owned()))
    );
    assert_eq!(run.steps.len(), 4);
    assert_eq!(down(&mut run, &target, Unknown::Keep), Ok(None));
    assert_eq!(run.steps.len(), 4);
    fs::remove_dir_all(&target).unwrap();
}

#[test]
fn down_with_no_run_is_noop() {
    let target = target("down-none");
    let mut run = FakeRun::default();

    assert_eq!(down(&mut run, &target, Unknown::Keep), Ok(None));
    assert_eq!(run.steps.len(), 0);
    fs::remove_dir_all(&target).unwrap();
}

#[test]
fn record_writes_state_before_returning() {
    let target = target("record");
    let dir = RunDir::create(&target, "r1".to_owned()).unwrap();
    let mut state = State::default();

    state
        .record(&dir, Object::Network("ironafs-cell-r1".to_owned()))
        .unwrap();

    assert_eq!(
        fs::read_to_string(dir.root.join("state.txt")).unwrap(),
        "network ironafs-cell-r1\n"
    );
    assert_eq!(State::load(&dir).unwrap(), state);
    fs::remove_dir_all(&target).unwrap();
}

#[test]
fn state_load_refuses_unknown_line() {
    let target = target("unknown-line");
    let dir = RunDir::create(&target, "r1".to_owned()).unwrap();
    fs::write(dir.root.join("state.txt"), "volume v\n").unwrap();

    assert_eq!(
        State::load(&dir),
        Err(Failure::Io {
            operation: "read the cell state file",
            path: dir.root.join("state.txt"),
            error: "line 1 names no container, network or image".to_owned(),
        })
    );
    fs::remove_dir_all(&target).unwrap();
}

#[test]
fn run_dir_create_existing_reports_in_use() {
    let target = target("in-use");
    let first = RunDir::create(&target, "r1".to_owned()).unwrap();

    assert_eq!(
        RunDir::create(&target, "r1".to_owned()),
        Err(Failure::RunDirInUse(first.root))
    );
    fs::remove_dir_all(&target).unwrap();
}

#[test]
fn run_dir_create_new_skips_taken_ids() {
    let target = target("new-id");
    RunDir::create(&target, "2a-0".to_owned()).unwrap();

    let dir = RunDir::create_new(&target, 42).unwrap();

    assert_eq!(dir.id, "2a-1");
    assert_eq!(dir.root, target.join("xtask-cell").join("2a-1"));
    fs::remove_dir_all(&target).unwrap();
}

#[test]
fn run_dir_latest_is_the_last_created() {
    let target = target("latest");
    assert_eq!(RunDir::latest(&target), Ok(None));
    RunDir::create(&target, "r1".to_owned()).unwrap();
    let second = RunDir::create(&target, "r2".to_owned()).unwrap();

    assert_eq!(RunDir::latest(&target), Ok(Some(second)));
    fs::remove_dir_all(&target).unwrap();
}

#[cfg(unix)]
#[test]
fn run_dir_is_private_to_its_owner() {
    use std::os::unix::fs::PermissionsExt;

    let target = target("mode");
    let dir = RunDir::create(&target, "r1".to_owned()).unwrap();

    let mode = fs::metadata(&dir.root).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o700);
    fs::remove_dir_all(&target).unwrap();
}

#[test]
fn run_dir_create_ignores_another_runs_staging_file() {
    let target = target("staging");
    // Another process's marker staged under the old fixed name.
    fs::create_dir_all(target.join("xtask-cell").join("latest.new")).unwrap();

    let dir = RunDir::create(&target, "r1".to_owned()).unwrap();

    assert_eq!(RunDir::latest(&target), Ok(Some(dir)));
    let staged: Vec<_> = fs::read_dir(target.join("xtask-cell"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .filter(|name| name.to_string_lossy().starts_with(".ironafs-"))
        .collect();
    assert_eq!(staged, Vec::<std::ffi::OsString>::new());
    fs::remove_dir_all(&target).unwrap();
}

#[test]
fn run_dir_create_removes_its_directory_when_the_marker_fails() {
    let target = target("marker-fails");
    // A non-empty directory where the marker goes: the rename fails.
    fs::create_dir_all(target.join("xtask-cell").join("latest").join("x")).unwrap();

    let result = RunDir::create(&target, "r1".to_owned());

    assert!(matches!(result, Err(Failure::Io { .. })));
    assert!(!target.join("xtask-cell").join("r1").exists());
    fs::remove_dir_all(&target).unwrap();
}

const BASE: &str = "docker.io/library/debian@sha256:\
                    bfc36aecdece0387418759dba474aa856c026ca8087da3606b41b90ab0509c99";

#[test]
fn state_load_reads_a_pulled_base_image_as_owned() {
    let target = target("pulled-row");
    let dir = RunDir::create(&target, "r1".to_owned()).unwrap();
    fs::write(dir.root.join("state.txt"), format!("pulled {BASE}\n")).unwrap();

    assert_eq!(
        State::load(&dir).unwrap(),
        State {
            objects: vec![Object::Pulled(BASE.to_owned())]
        }
    );
    fs::remove_dir_all(&target).unwrap();
}

#[test]
fn state_load_reads_an_older_digest_image_row_as_owner_unknown() {
    let target = target("legacy-rows");
    let dir = RunDir::create(&target, "r1".to_owned()).unwrap();
    // A state file from before ownership was recorded: the base image's
    // row cannot say whether the run pulled it; the derived image's
    // run-specific tag can.
    fs::write(
        dir.root.join("state.txt"),
        format!("image {BASE}\ncontainer ironafs-cell-r1-builder\nimage ironafs-cell:r1\n"),
    )
    .unwrap();

    assert_eq!(
        State::load(&dir).unwrap(),
        State {
            objects: vec![
                Object::OwnerUnknown(BASE.to_owned()),
                Object::Container("ironafs-cell-r1-builder".to_owned()),
                Object::Image("ironafs-cell:r1".to_owned()),
            ]
        }
    );
    fs::remove_dir_all(&target).unwrap();
}

#[test]
fn teardown_keeps_and_reports_an_image_whose_owner_is_unknown() {
    let target = target("legacy-teardown");
    let (dir, _) = recorded(&target, Vec::new());
    fs::write(
        dir.root.join("state.txt"),
        format!("image {BASE}\ncontainer c\nimage ironafs-cell:r1\n"),
    )
    .unwrap();
    let mut run = FakeRun::strict();
    run.script("remove container", ok(b""));
    run.script("remove image", ok(b""));

    let result = teardown(&mut run, &dir, &State::load(&dir).unwrap());

    assert_eq!(
        result,
        Err(Failure::Teardown(vec![Failure::OwnerUnknown(
            BASE.to_owned()
        )]))
    );
    // Everything else is removed and the keys go; the base image is never
    // named to the engine, and stays recorded as it was.
    assert_eq!(
        args(&run),
        vec![os(&["rm", "-f", "c"]), os(&["rmi", "ironafs-cell:r1"])]
    );
    assert!(!dir.root.join("keys").exists());
    assert_eq!(
        fs::read_to_string(dir.root.join("state.txt")).unwrap(),
        format!("image {BASE}\n")
    );
    assert_eq!(run.unused(), Vec::<&str>::new());
    fs::remove_dir_all(&target).unwrap();
}

#[test]
fn teardown_removes_a_derived_image_before_the_base_it_was_made_from() {
    let target = target("image-order");
    let mut run = FakeRun::default();
    let (dir, state) = recorded(
        &target,
        vec![
            Object::Pulled(BASE.to_owned()),
            Object::Container("c".to_owned()),
            Object::Image("ironafs-cell:r1".to_owned()),
        ],
    );

    teardown(&mut run, &dir, &state).unwrap();

    assert_eq!(
        args(&run),
        vec![
            os(&["rm", "-f", "c"]),
            os(&["rmi", "ironafs-cell:r1"]),
            os(&["rmi", BASE]),
        ]
    );
    fs::remove_dir_all(&target).unwrap();
}

#[test]
fn record_that_cannot_be_written_records_nothing() {
    let target = target("record-fails");
    let dir = RunDir::create(&target, "r1".to_owned()).unwrap();
    let mut state = State::default();
    state
        .record(&dir, Object::Container("c".to_owned()))
        .unwrap();
    fs::remove_dir_all(&dir.root).unwrap();

    let result = state.record(&dir, Object::Pulled(BASE.to_owned()));

    assert!(matches!(result, Err(Failure::Io { .. })), "{result:?}");
    assert_eq!(
        state,
        State {
            objects: vec![Object::Container("c".to_owned())]
        }
    );
    fs::remove_dir_all(&target).unwrap();
}

#[test]
fn down_forgets_an_image_of_unknown_owner_only_when_told() {
    let target = target("legacy-forget");
    let (dir, _) = recorded(&target, Vec::new());
    fs::write(
        dir.root.join("state.txt"),
        format!("image {BASE}\ncontainer c\n"),
    )
    .unwrap();
    let mut run = FakeRun::strict();
    run.script("remove container", ok(b""));

    assert_eq!(
        down(&mut run, &target, Unknown::Keep),
        Err(Failure::Teardown(vec![Failure::OwnerUnknown(
            BASE.to_owned()
        )]))
    );
    assert!(dir.root.exists());
    // Kept, the row is reported again, and the directory still stays.
    assert_eq!(
        down(&mut run, &target, Unknown::Keep),
        Err(Failure::Teardown(vec![Failure::OwnerUnknown(
            BASE.to_owned()
        )]))
    );
    assert!(dir.root.exists());

    // Once the operator says it is dealt with, the run directory goes,
    // and the digest is never named to the engine.
    assert_eq!(
        down(&mut run, &target, Unknown::Forget),
        Ok(Some("r1".to_owned()))
    );
    assert!(!dir.root.exists());
    assert_eq!(args(&run), vec![os(&["rm", "-f", "c"])]);
    assert_eq!(down(&mut run, &target, Unknown::Forget), Ok(None));
    assert_eq!(run.unused(), Vec::<&str>::new());
    fs::remove_dir_all(&target).unwrap();
}

#[test]
fn kind_words_are_the_state_file_spellings() {
    let words: Vec<&str> = Kind::ALL.iter().map(|kind| kind.word()).collect();

    assert_eq!(words, ["container", "network", "image", "pulled"]);
    for kind in Kind::ALL {
        assert_eq!(Kind::from_word(kind.word()), Some(*kind));
    }
}

#[test]
fn state_round_trips_every_kind_through_the_state_file() {
    let target = target("round-trip");
    let objects = vec![
        Object::Container("c".to_owned()),
        Object::Network("n".to_owned()),
        Object::Image("ironafs-cell:r1".to_owned()),
        Object::Pulled(BASE.to_owned()),
        Object::OwnerUnknown(BASE.to_owned()),
    ];
    let (dir, state) = recorded(&target, objects.clone());

    assert_eq!(
        fs::read_to_string(dir.root.join("state.txt")).unwrap(),
        format!("container c\nnetwork n\nimage ironafs-cell:r1\npulled {BASE}\nimage {BASE}\n")
    );
    assert_eq!(State::load(&dir).unwrap(), state);
    assert_eq!(state, State { objects });
    fs::remove_dir_all(&target).unwrap();
}

#[test]
fn state_load_refuses_a_line_with_no_known_kind() {
    let target = target("unknown-kinds");
    let dir = RunDir::create(&target, "r1".to_owned()).unwrap();
    // A word no kind has, a kind's word in another case, and a kind's word
    // with no name after it.
    for line in ["volume v", "Container c", "container"] {
        fs::write(dir.root.join("state.txt"), format!("container c\n{line}\n")).unwrap();

        assert_eq!(
            State::load(&dir),
            Err(Failure::Io {
                operation: "read the cell state file",
                path: dir.root.join("state.txt"),
                error: "line 2 names no container, network or image".to_owned(),
            }),
            "{line}"
        );
    }
    fs::remove_dir_all(&target).unwrap();
}

#[test]
fn teardown_removes_containers_then_networks_then_images_each_in_reverse() {
    let target = target("passes");
    let (dir, state) = recorded(
        &target,
        vec![
            Object::Image("i1".to_owned()),
            Object::Container("c1".to_owned()),
            Object::Network("n1".to_owned()),
            Object::Pulled("p1".to_owned()),
            Object::Container("c2".to_owned()),
            Object::Network("n2".to_owned()),
            Object::Image("i2".to_owned()),
        ],
    );
    let mut run = FakeRun::default();

    teardown(&mut run, &dir, &state).unwrap();

    assert_eq!(
        args(&run),
        vec![
            os(&["rm", "-f", "c2"]),
            os(&["rm", "-f", "c1"]),
            os(&["network", "rm", "n2"]),
            os(&["network", "rm", "n1"]),
            os(&["rmi", "i2"]),
            os(&["rmi", "p1"]),
            os(&["rmi", "i1"]),
        ]
    );
    fs::remove_dir_all(&target).unwrap();
}
