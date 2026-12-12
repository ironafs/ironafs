// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests for the run directory, the record of created objects, and
//! teardown from that record alone.

use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};

use super::{Kind, Object, RunDir, State, Unknown, down, teardown};
use crate::cell::Failure;
use crate::cell::runtime::Ran;
use crate::cell::runtime::tests::{FakeRun, failed, ok};
use crate::files::Disk;
use crate::files::tests::{Call, Fault, Faults};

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

fn named_absences() -> Vec<(Object, String)> {
    let mut responses = vec![
        (
            Object::Container("box".into()),
            r#"Error: no container with name or ID "box" found: no such container"#.to_owned(),
        ),
        (
            Object::Network("net".into()),
            "Error: unable to find network with name or ID net: network not found".to_owned(),
        ),
        (
            Object::Image("local:tag".into()),
            "Error: local:tag: image not known".to_owned(),
        ),
        (
            Object::Pulled(BASE.to_owned()),
            format!("Error: {BASE}: image not known"),
        ),
    ];
    for prefix in ["Error", "Error response from daemon"] {
        responses.push((
            Object::Container("box".into()),
            format!("{prefix}: No such container: box"),
        ));
        responses.push((
            Object::Image("local:tag".into()),
            format!("{prefix}: No such image: local:tag"),
        ));
        for reference in [BASE, BASE.strip_prefix("docker.io/library/").unwrap()] {
            responses.push((
                Object::Pulled(BASE.to_owned()),
                format!("{prefix}: No such image: {reference}"),
            ));
        }
    }
    responses
}

#[test]
fn teardown_discharges_exact_named_absences_with_or_without_lf() {
    for (object, message) in named_absences() {
        for ending in ["", "\n"] {
            let target = target("named-absence");
            let (dir, state) = recorded(&target, vec![object.clone()]);
            let mut run = FakeRun::strict();
            let step = object.removal().unwrap();
            run.script(
                step.name,
                failed(1, format!("{message}{ending}").as_bytes()),
            );
            assert_eq!(teardown(&mut run, &dir, &state), Ok(()), "{message:?}");
            assert_eq!(run.removals(), [step.args]);
            assert!(!dir.root.exists());
            fs::remove_dir_all(target).unwrap();
        }
    }
}

#[track_caller]
fn assert_retained(case: &str, object: &Object, response: Ran) {
    let target = target(case);
    let other = Object::Image("other".to_owned());
    let (dir, state) = recorded(&target, vec![other, object.clone()]);
    let step = object.removal().unwrap();
    let error = Failure::Teardown(vec![Failure::Step {
        name: step.name,
        code: response.code,
        detail: String::from_utf8_lossy(&response.stderr)
            .lines()
            .collect::<Vec<_>>()
            .join("\n"),
    }]);
    let mut run = FakeRun::strict();
    run.script(step.name, response.clone());
    run.script_ok(&["remove image"]);
    let result = teardown(&mut run, &dir, &state);
    assert_eq!(result, Err(error), "{object:?}: {response:?}");
    assert_eq!(run.removals(), [step.args, os(&["rmi", "other"])]);
    assert_eq!(
        State::load(&dir).unwrap().objects,
        std::slice::from_ref(object)
    );
    run.script(step.name, response);
    assert_eq!(down(&mut run, &target, Unknown::Forget).map(|_| ()), result);
    assert_eq!(
        State::load(&dir).unwrap().objects,
        std::slice::from_ref(object)
    );
    fs::remove_dir_all(target).unwrap();
}

#[test]
fn teardown_retains_ambiguous_messages_and_continues() {
    for (object, message) in named_absences() {
        for text in [
            format!("context: {message}"),
            format!("{message}2"),
            format!("{message}\nwarning\n"),
            format!("{message}\n\n"),
            format!("{message}\r\n"),
            message.to_ascii_uppercase(),
        ] {
            assert_retained("ambiguous", &object, failed(1, text.as_bytes()));
        }
        assert_retained(
            "ambiguous",
            &object,
            failed(1, &[message.as_bytes(), b"\xff"].concat()),
        );
    }
    // Lossy decoding would turn the invalid byte into the recorded character.
    assert_retained(
        "ambiguous",
        &Object::Container("box\u{fffd}".into()),
        failed(1, b"Error: No such container: box\xff"),
    );
}

#[test]
fn teardown_retains_bare_and_misnamed_absences() {
    let familiar = BASE.strip_prefix("docker.io/library/").unwrap();
    let other_repo = familiar.replace("debian", "other");
    let other_digest = format!("debian@sha256:{}", "0".repeat(64));
    for (object, message) in [
        (Object::Container("box".into()), "Error: No such container"),
        (
            Object::Container("box".into()),
            "Error: no container with name or ID box found: no such container",
        ),
        (
            Object::Container("box".into()),
            r#"Error: no container with name or ID "other" found: no such container"#,
        ),
        (Object::Network("net".into()), "Error: No such network: net"),
        (Object::Network("net".into()), "network not found"),
        (
            Object::Network("net".into()),
            "Error: unable to find network with name or ID net2: network not found",
        ),
        (Object::Image("local".into()), "Error: No such image"),
        (
            Object::Image("local".into()),
            "Error: local2: image not known",
        ),
        (
            Object::Pulled(BASE.to_owned()),
            "Error response from daemon: No such image",
        ),
        (
            Object::Pulled(BASE.to_owned()),
            &format!("Error: No such image: {other_repo}"),
        ),
        (
            Object::Pulled(BASE.to_owned()),
            &format!("Error: No such image: {other_digest}"),
        ),
        (
            Object::Pulled(BASE.to_owned()),
            &format!("Error: {familiar}: image not known"),
        ),
    ] {
        assert_retained("misnamed", &object, failed(1, message.as_bytes()));
    }
}

#[test]
fn teardown_requires_exit_one_and_empty_stdout_for_absence() {
    for (object, message) in named_absences() {
        let response = failed(1, message.as_bytes());
        for code in [None, Some(0), Some(2)] {
            assert_retained(
                "absence-status",
                &object,
                Ran {
                    code,
                    ..response.clone()
                },
            );
        }
        for stdout in [b"\n".to_vec(), b"unexpected".to_vec()] {
            assert_retained(
                "absence-status",
                &object,
                Ran {
                    stdout,
                    ..response.clone()
                },
            );
        }
    }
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
            objects: vec![Object::Container("c2".to_owned())],
            staging: Disk,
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
            objects: vec![Object::Pulled(BASE.to_owned())],
            staging: Disk,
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
            ],
            staging: Disk,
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
            objects: vec![Object::Container("c".to_owned())],
            staging: Disk,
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
    assert_eq!(
        state,
        State {
            objects,
            staging: Disk
        }
    );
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

/// The state file text the prior records of [`prior_through`] make.
fn prior_text() -> String {
    format!("container c\npulled {BASE}\n")
}

/// A keyed run directory holding a container and a pulled base image,
/// recorded through `faults` as its first two writes.
fn prior_through(target: &Path, faults: &Faults) -> (RunDir, State<Faults>) {
    let dir = RunDir::create(target, "r1".to_owned()).unwrap();
    fs::create_dir(dir.root.join("keys")).unwrap();
    let mut state = State::with_staging(faults.clone());
    state
        .record(&dir, Object::Container("c".to_owned()))
        .unwrap();
    state.record(&dir, Object::Pulled(BASE.to_owned())).unwrap();
    (dir, state)
}

/// The run directory's entries, sorted.
fn entries(dir: &RunDir) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(&dir.root)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

/// The planted failure of a state write, at `path`.
fn planted_at(path: &Path) -> Failure {
    Failure::Io {
        operation: "write the cell state file",
        path: path.to_path_buf(),
        error: "planted staging failure".to_owned(),
    }
}

#[test]
fn record_after_prior_records_publishes_all_of_them_before_returning() {
    let target = target("record-after-prior");
    let (dir, mut state) = prior_through(&target, &Faults::new());

    state.record(&dir, Object::Image("i".to_owned())).unwrap();

    assert_eq!(
        fs::read_to_string(dir.state_file()).unwrap(),
        format!("{}image i\n", prior_text())
    );
    assert_eq!(State::load(&dir).unwrap(), state);
    assert_eq!(
        state,
        State {
            objects: vec![
                Object::Container("c".to_owned()),
                Object::Pulled(BASE.to_owned()),
                Object::Image("i".to_owned()),
            ],
            staging: Disk,
        }
    );
    fs::remove_dir_all(&target).unwrap();
}

/// Records an image after the prior records with `fault` on its write,
/// and checks that the file, what loads from it and the record are as
/// before. Returns the error and the staging log.
#[track_caller]
fn record_unpublished(
    name: &str,
    fault: Fault,
) -> (Failure, Vec<crate::files::tests::Op>, PathBuf) {
    let target = target(name);
    let faults = Faults::new().fail(3, fault);
    let (dir, mut state) = prior_through(&target, &faults);
    let before = state.clone();

    let result = state.record(&dir, Object::Image("i".to_owned()));

    assert_eq!(fs::read_to_string(dir.state_file()).unwrap(), prior_text());
    assert_eq!(State::load(&dir).unwrap(), before);
    assert_eq!(state, before);
    assert_eq!(entries(&dir), ["keys", "state.txt"]);
    assert_eq!(faults.unused(), []);
    let failure = result.unwrap_err();
    let state_file = dir.state_file();
    fs::remove_dir_all(&target).unwrap();
    (failure, faults.log(), state_file)
}

#[test]
fn record_create_failure_leaves_bytes_reload_and_memory_as_before() {
    let (failure, log, _) = record_unpublished("record-create-fails", Fault::Create);

    let create = log.iter().find(|op| op.write == 3).unwrap();
    assert_eq!(failure, planted_at(&create.path));
    assert_eq!(
        log.iter()
            .filter(|op| op.write == 3)
            .map(|op| (op.call, op.done))
            .collect::<Vec<_>>(),
        [(Call::Create, false)]
    );
}

#[test]
fn record_write_failure_leaves_bytes_reload_and_memory_as_before() {
    let (failure, log, _) = record_unpublished("record-write-fails", Fault::Write);

    let create = log.iter().find(|op| op.write == 3).unwrap();
    // The write's own error text is the system's, and differs by platform.
    let Failure::Io {
        operation, path, ..
    } = failure
    else {
        panic!("{failure:?}");
    };
    assert_eq!(
        (operation, path),
        ("write the cell state file", create.path.clone())
    );
    assert_eq!(
        log.iter()
            .filter(|op| op.write == 3)
            .map(|op| (op.call, op.done))
            .collect::<Vec<_>>(),
        [(Call::Create, true), (Call::Remove, true)]
    );
}

#[test]
fn record_rename_failure_leaves_bytes_reload_and_memory_as_before() {
    let (failure, log, state_file) = record_unpublished("record-rename-fails", Fault::Rename);

    assert_eq!(failure, planted_at(&state_file));
    assert_eq!(
        log.iter()
            .filter(|op| op.write == 3)
            .map(|op| (op.call, op.done))
            .collect::<Vec<_>>(),
        [
            (Call::Create, true),
            (Call::Rename, false),
            (Call::Remove, true)
        ]
    );
}

#[test]
fn record_makes_no_cleanup_call_after_publication_and_keeps_the_object() {
    let target = target("published-cleanup");
    let faults = Faults::new().fail(3, Fault::RemoveAfterRename);
    let (dir, mut state) = prior_through(&target, &faults);
    let prior = fs::read_to_string(dir.state_file()).unwrap();

    let result = state.record(&dir, Object::Image("i".to_owned()));

    // The rename took effect: the file names the object.
    assert_eq!(
        fs::read_to_string(dir.state_file()).unwrap(),
        format!("{prior}image i\n")
    );
    assert_eq!(result, Ok(()));
    assert_eq!(State::load(&dir).unwrap(), state);
    assert_eq!(faults.unused(), [(3, Fault::RemoveAfterRename)]);
    assert!(faults.log().iter().all(|op| op.call != Call::Remove));
    fs::remove_dir_all(&target).unwrap();
}

/// Two containers recorded through `faults`, the second of which teardown
/// fails to remove.
fn two_containers(target: &Path, faults: &Faults) -> (RunDir, State<Faults>, FakeRun) {
    let dir = RunDir::create(target, "r1".to_owned()).unwrap();
    fs::create_dir(dir.root.join("keys")).unwrap();
    let mut state = State::with_staging(faults.clone());
    for name in ["c1", "c2"] {
        state
            .record(&dir, Object::Container(name.to_owned()))
            .unwrap();
    }
    let mut run = FakeRun::strict();
    run.script("remove container", failed(1, b"Error: device busy\n"));
    run.script("remove container", ok(b""));
    (dir, state, run)
}

/// The removal failure [`two_containers`] scripts.
fn busy() -> Failure {
    Failure::Step {
        name: "remove container",
        code: Some(1),
        detail: "Error: device busy".to_owned(),
    }
}

#[test]
fn teardown_rewrite_that_is_not_published_keeps_the_old_record_and_reports_it() {
    let target = target("rewrite-unpublished");
    let faults = Faults::new().fail(3, Fault::Rename);
    let (dir, state, mut run) = two_containers(&target, &faults);

    let result = teardown(&mut run, &dir, &state);

    assert_eq!(
        result,
        Err(Failure::Teardown(vec![
            busy(),
            planted_at(&dir.state_file())
        ]))
    );
    // The rewrite was not published: the old record, naming both, stays.
    assert_eq!(
        fs::read_to_string(dir.state_file()).unwrap(),
        "container c1\ncontainer c2\n"
    );
    assert!(!dir.root.join("keys").exists());
    assert_eq!(faults.unused(), []);

    // A later teardown finds c1 already gone and removes c2.
    run.script("remove container", ok(b""));
    run.script(
        "remove container",
        failed(1, b"Error: No such container: c1\n"),
    );
    assert_eq!(
        down(&mut run, &target, Unknown::Keep),
        Ok(Some("r1".to_owned()))
    );
    assert!(!dir.root.exists());
    fs::remove_dir_all(&target).unwrap();
}

#[test]
fn teardown_rewrite_attempts_no_cleanup_after_publication() {
    let target = target("rewrite-published");
    let faults = Faults::new().fail(3, Fault::RemoveAfterRename);
    let (dir, state, mut run) = two_containers(&target, &faults);

    let result = teardown(&mut run, &dir, &state);

    assert_eq!(result, Err(Failure::Teardown(vec![busy()])));
    assert_eq!(
        fs::read_to_string(dir.state_file()).unwrap(),
        "container c2\n"
    );
    assert_eq!(faults.unused(), [(3, Fault::RemoveAfterRename)]);
    assert!(faults.log().iter().all(|op| op.call != Call::Remove));
    fs::remove_dir_all(&target).unwrap();
}

#[test]
fn record_with_an_unreadable_staged_file_leaves_bytes_reload_and_memory_as_before() {
    let (failure, log, _) = record_unpublished("record-unreadable", Fault::Unreadable);

    let create = log.iter().find(|op| op.write == 3).unwrap();
    let Failure::Io {
        operation, path, ..
    } = failure
    else {
        panic!("{failure:?}");
    };
    assert_eq!(
        (operation, path),
        ("write the cell state file", create.path.clone())
    );
    assert_eq!(
        log.iter()
            .filter(|op| op.write == 3)
            .map(|op| (op.call, op.done))
            .collect::<Vec<_>>(),
        [(Call::Create, true), (Call::Remove, true)]
    );
}

#[test]
fn record_write_failure_after_a_prefix_leaves_bytes_reload_memory_and_teardown_as_before() {
    let target = target("record-partial-write");
    let faults = Faults::new().fail(3, Fault::PartialWrite);
    let (dir, mut state) = prior_through(&target, &faults);
    let before = state.clone();

    let result = state.record(&dir, Object::Image("i".to_owned()));

    let create = faults.log().into_iter().find(|op| op.write == 3).unwrap();
    assert_eq!(result, Err(planted_at(&create.path)));
    assert_eq!(fs::read_to_string(dir.state_file()).unwrap(), prior_text());
    assert_eq!(State::load(&dir).unwrap(), before);
    assert_eq!(state, before);
    // The partly written staged file was removed.
    assert_eq!(
        faults
            .log()
            .iter()
            .filter(|op| op.write == 3)
            .map(|op| (op.call, op.path.clone(), op.done))
            .collect::<Vec<_>>(),
        [
            (Call::Create, create.path.clone(), true),
            (Call::Remove, create.path.clone(), true)
        ]
    );
    assert_eq!(entries(&dir), ["keys", "state.txt"]);
    // Teardown removes the earlier objects alone.
    let mut run = FakeRun::strict();
    run.script_ok(&["remove container", "remove image"]);
    assert_eq!(teardown(&mut run, &dir, &state), Ok(()));
    assert_eq!(args(&run), [os(&["rm", "-f", "c"]), os(&["rmi", BASE])]);
    assert!(!dir.root.exists());
    fs::remove_dir_all(&target).unwrap();
}
