// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests for `cell smoke`, one or more for each case of section 10 of the
//! test cell specification that is about the flow below the machine check,
//! named by the case's id. The servers' answers are those of the record of
//! the bring-up measurement.

use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use super::{DOCKER, synthetic_pins, workspace};
use crate::args::CellCommand;
use crate::cell::archive::tests::BASE;
use crate::cell::definition::tests::planted;
use crate::cell::definition::{Arch, parse};
use crate::cell::install::InstallViolation;
use crate::cell::install::tests::{KDC, LIBC, OK, clean_engine, line, row, wrong_row};
use crate::cell::machine::MachineError;
use crate::cell::machine::check;
use crate::cell::machine::tests::{FakeHost, OTHER_BOOT};
use crate::cell::owned::tests::{
    BUILDER, CHECK, IMAGE, NETWORK, RUN, absent, config_json, created, name, run_id,
};
use crate::cell::probe::tests::{
    ABSENT, ABSENT_BITS, DATABASE_ADDRESS, FILE_ADDRESS, FOREIGN, MADE, MADE_BITS, measured,
};
use crate::cell::record::DIAGNOSTICS_LIMIT;
use crate::cell::record::tests::host;
use crate::cell::runtime::tests::{FakeRun, SharedRun, failed, ok, os};
use crate::cell::runtime::{CLEAN_UP_LIMIT, Ran, Step, clean_up_share};
use crate::cell::{Failure, SMOKE_LIMIT, smoke_command, time_limit};
use crate::metadata::Workspace;

const DATABASE: &str = "1111111111111111111111111111111111111111111111111111111111111111";
const FILE: &str = "2222222222222222222222222222222222222222222222222222222222222222";
const CLIENT: &str = "3333333333333333333333333333333333333333333333333333333333333333";

/// The steps of a clean run that create an object, with the removal each
/// object then needs.
fn creations() -> [(&'static str, Vec<OsString>); 7] {
    let container = |id| os(&["rm", "-f", "-v", id]);
    [
        ("start builder", container(BUILDER)),
        ("commit image", os(&["rmi", IMAGE])),
        ("start check", container(CHECK)),
        ("create network", os(&["network", "rm", NETWORK])),
        ("start database container", container(DATABASE)),
        ("start file container", container(FILE)),
        ("start client container", container(CLIENT)),
    ]
}

/// The removals of everything a clean run creates before its step `end`,
/// in the order the removal takes: containers, network, image.
fn removals_before(names: &[&str], end: usize) -> Vec<Vec<OsString>> {
    let mut made: Vec<Vec<OsString>> = creations()
        .into_iter()
        .filter(|(step, _)| names.iter().position(|name| name == step).unwrap() < end)
        .map(|(_, removal)| removal)
        .rev()
        .collect();
    made.sort_by_key(|removal| {
        ["rm", "network", "rmi"]
            .iter()
            .position(|word| *word == removal[0])
    });
    made
}

/// One run of the command in a workspace of its own.
struct Smoke {
    scratch: PathBuf,
    workspace: Workspace,
    engine: SharedRun,
    result: Result<(), Failure>,
    /// What was printed to the job log.
    log: String,
}

impl Smoke {
    /// Runs the command as `case` on a scripted engine on which everything
    /// goes right, after `change` has changed what it answers.
    fn run(case: &str, change: impl FnOnce(&mut FakeRun)) -> Self {
        Self::run_while(case, change, |_| ())
    }

    /// As [`Smoke::run`], and does `during` as the engine starts, on the
    /// machine the run has locked.
    fn run_while(
        case: &str,
        change: impl FnOnce(&mut FakeRun),
        during: impl FnOnce(&FakeHost),
    ) -> Self {
        let case = case.replace([' ', '\'', '(', ')'], "-");
        let scratch = crate::fixture::test_dir(&format!("cell-smoke-{case}")).unwrap();
        let pins = synthetic_pins();
        let workspace = workspace(&scratch, Some(&pins));
        let mut engine = clean_engine(&parse(&pins).unwrap());
        for (step, ran) in [
            (
                "machine",
                ok(b"Ubuntu 24.04.5 LTS, kernel 6.8.0-155-generic, x86_64\n"),
            ),
            ("engine version", ok(DOCKER)),
            ("create network", created(NETWORK)),
            ("start database container", created(DATABASE)),
            ("start file container", created(FILE)),
            ("start client container", created(CLIENT)),
            (
                "database container's address",
                created(&DATABASE_ADDRESS.to_string()),
            ),
            (
                "file container's address",
                created(&FILE_ADDRESS.to_string()),
            ),
            ("name the cell in the database container", measured(60)),
            ("name the cell in the file container", measured(61)),
            ("name the cell in the client container", measured(62)),
            ("start the databases' bosserver", measured(71)),
            ("create ptserver", measured(72)),
            ("create vlserver", measured(73)),
            ("version of ptserver", measured(74)),
            ("version of vlserver", measured(75)),
            ("ptserver's coordinator", measured(76)),
            ("ptserver's coordinator", measured(77)),
            ("ptserver's coordinator", measured(78)),
            ("vlserver's coordinator", measured(79)),
            ("prepare partition", measured(70)),
            ("start the file servers' bosserver", measured(80)),
            ("create fileserver", measured(81)),
            ("version of fileserver", measured(86)),
            ("version of volserver", measured(87)),
            ("fileserver's registration", measured(89)),
            ("create volume", measured(90)),
            ("database's answer for the volume", measured(91)),
            ("fileserver's answer for the volume", measured(92)),
            ("a volume never made", measured(93)),
        ] {
            engine.script(step, ran);
        }
        for pause in [
            "wait for ptserver",
            "wait for vlserver",
            "wait for ptserver's coordinator",
            "wait for vlserver's coordinator",
            "wait for fileserver",
            "wait for volserver",
            "wait for the registration",
            "remove container",
            "remove network",
            "remove image",
        ] {
            engine.respond(pause, |_| ok(b""));
        }
        engine.respond("look for removed id", absent);
        engine.respond("look for name", absent);
        engine.respond("container's state", |_| ok(b"running 0\n"));
        engine.respond("servers' logs", |_| {
            ok(b"/var/log/openafs/BosLog:\nstarted\n")
        });
        change(&mut engine);
        let machine = FakeHost::marked(&scratch);
        let shared = SharedRun::default();
        *shared.0.borrow_mut() = engine;
        let mut host = host();
        let digest = "5".repeat(64) + "  -\n";
        host.script("pin file's digest", ok(digest.as_bytes()));
        let mut drawn = [u128::from_be_bytes([0x5a; 16]), MADE_BITS, ABSENT_BITS].into_iter();
        let mut log = Vec::new();

        let started = shared.clone();
        let result = smoke_command(
            &workspace,
            check(&machine, |_| None, |_| true).unwrap(),
            |_: &Path| {
                during(&machine);
                Ok(started)
            },
            host,
            Arch::Amd64,
            || Ok(run_id(drawn.next().unwrap())),
            &mut log,
        );

        Self {
            scratch,
            workspace,
            engine: shared,
            result,
            log: String::from_utf8(log).unwrap(),
        }
    }

    fn names(&self) -> Vec<&'static str> {
        self.engine.0.borrow().names()
    }

    fn removals(&self) -> Vec<Vec<OsString>> {
        self.engine.0.borrow().removals()
    }

    fn asked(&self, step: &str) -> usize {
        self.names().iter().filter(|name| **name == step).count()
    }

    /// Requires what every run must leave: every object made before the
    /// clean run's step `end` was removed and no other, the time limits
    /// were the ones set, and the run directory is gone. After a failure
    /// each container's state was printed before the first removal.
    #[track_caller]
    fn cleaned_up(self, end: &str) {
        let names = clean_names();
        let end = names.iter().position(|name| *name == end).unwrap();
        self.cleaned_up_before(&names, end);
    }

    #[track_caller]
    fn cleaned_up_before(self, names: &[&str], end: usize) {
        let removals = removals_before(names, end);
        assert_eq!(self.removals(), removals);
        let engine = self.engine.0.borrow();
        let limits: Vec<Duration> = engine.limits.iter().map(|(_, limit)| *limit).collect();
        if self.result.is_err() {
            assert_eq!(limits[0], DIAGNOSTICS_LIMIT);
        }
        let shown = engine.names();
        let state = shown.iter().rposition(|name| *name == "container's state");
        let removal = shown
            .iter()
            .position(|name| name.starts_with("remove container"));
        if let (Some(state), Some(removal)) = (state, removal) {
            assert!(state < removal, "{shown:?}");
        }
        drop(engine);
        self.gone();
    }

    /// Requires the run directory to be gone, and removes the workspace.
    #[track_caller]
    fn gone(self) {
        let runs = self.workspace.target_dir.join("xtask-cell");
        let left: Vec<_> = fs::read_dir(runs)
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect();
        assert_eq!(left, ["latest"]);
        fs::remove_dir_all(&self.scratch).unwrap();
    }
}

/// The steps of a clean run before its clean-up, in order.
fn clean_names() -> Vec<&'static str> {
    let clean = Smoke::run(&format!("clean-{:?}", std::thread::current().id()), |_| {});
    let mut names = clean.names();
    let end = names.iter().position(|name| *name == "remove container");
    names.truncate(end.unwrap_or(names.len()));
    fs::remove_dir_all(&clean.scratch).unwrap();
    names
}

const SERVICES: [&str; 4] = [
    "create network",
    "start database container",
    "start the databases' bosserver",
    "start the file servers' bosserver",
];

#[test]
fn p1_clean_run_passes_with_a_full_record_and_leaves_nothing() {
    let smoke = Smoke::run("p1", |_| {});

    assert_eq!(smoke.result, Ok(()));
    assert_eq!(smoke.engine.0.borrow().unused(), Vec::<&str>::new());
    let mut rest = smoke.log.as_str();
    for entry in [
        "date: 2026-12-22T07:59:34.000Z\n",
        "source revision: none can be read here\n",
        "pin file's sha256: 5555",
        &format!("base image: {BASE}\n"),
        "snapshot: 20261120T023438Z\n",
        "machine: Ubuntu 24.04.5 LTS, kernel 6.8.0-155-generic, x86_64\n",
        "engine version: 29.1.3\n",
        "step commit image\n",
        "package: krb5-kdc 1.21.3-5+deb13u1 amd64 sha256:5533f05f8d20cee3e5441b5934f131a3b5b0487c7c1818680f175cbe8c7ea7c1\n",
        "package: openafs-fileserver 1.8.13.2-1 amd64 sha256:",
        &format!("image: {IMAGE}\n"),
        "step version of ptserver\n",
        "exit 0\n  output:\n  | Trying 172.18.0.3 (port 7002):\n  | AFS version: OpenAFS 1.8.13.2-1-debian 2025-01-30\n",
        "step fileserver's registration\n",
        "step a volume never made\n",
        "exit 255\n  output: empty\n  error output:\n  | VLDB: no such entry\n",
        "step remove container\n",
        "step remove network\n",
        "step remove image\n",
        "step look for removed id\n",
        "passed: ",
    ] {
        rest = match rest.split_once(entry) {
            Some((_, rest)) => rest,
            None => panic!("no {entry:?} in {rest}"),
        };
    }
    let limits: Vec<Duration> = smoke
        .engine
        .0
        .borrow()
        .limits
        .iter()
        .map(|(_, limit)| *limit)
        .collect();
    assert_eq!(limits, [clean_up_share(7); 7]);
    let all = clean_names().len();
    smoke.cleaned_up_before(&clean_names(), all);
}

#[test]
fn p1_containers_start_from_the_runs_own_image_on_its_own_network() {
    let smoke = Smoke::run("p1-containers", |_| {});
    let engine = smoke.engine.0.borrow();
    let label = format!("org.ironafs.cell.run={RUN}");
    for (step, role) in [
        ("start database container", "db"),
        ("start file container", "fs"),
        ("start client container", "client"),
    ] {
        assert_eq!(
            engine.step(step).args,
            os(&[
                "run",
                "-d",
                "--pull=never",
                "--name",
                &name(role),
                "--label",
                &label,
                "--network",
                NETWORK,
                IMAGE,
                "sleep",
                "1800",
            ])
        );
    }
    for step in ["database", "file", "client"] {
        let step = format!("name the cell in the {step} container");
        let args = &engine.step(&step).args;
        assert_eq!(
            args[args.len() - 2..],
            ["test.ironafs.invalid", "172.18.0.3"]
        );
    }
    drop(engine);
    fs::remove_dir_all(&smoke.scratch).unwrap();
}

#[test]
fn p1_servers_start_and_are_asked_with_the_measured_commands() {
    let smoke = Smoke::run("p1-commands", |_| {});
    let engine = smoke.engine.0.borrow();
    let within = |container, command: &[&str]| {
        os(&[
            &["exec", container, "timeout", "-k", "5", "20"][..],
            command,
        ]
        .concat())
    };
    let cell = ["-cell", "test.ironafs.invalid", "-noauth"];
    let vos = |command: &[&str]| {
        within(
            CLIENT,
            &[&["/usr/bin/vos"], command, &cell, &["-noresolve"]].concat(),
        )
    };
    let bos = |container, address, rest: &[&str]| {
        let create = ["/usr/bin/bos", "create", "-server", address, "-instance"];
        within(container, &[&create, rest, &cell].concat())
    };
    let (db, fs) = ("172.18.0.3", "172.18.0.2");
    let lib = "/usr/lib/openafs";
    let bosserver = |container| {
        let script = "exec \"$0\" -noauth -nofork >/tmp/bosserver.console 2>&1";
        os(&[
            "exec",
            "-d",
            container,
            "sh",
            "-c",
            script,
            "/usr/sbin/bosserver",
        ])
    };
    for (step, args) in [
        ("start the databases' bosserver", bosserver(DATABASE)),
        ("start the file servers' bosserver", bosserver(FILE)),
        (
            "create vlserver",
            bos(
                DATABASE,
                db,
                &[
                    "vlserver",
                    "-type",
                    "simple",
                    "-cmd",
                    &format!("{lib}/vlserver"),
                ],
            ),
        ),
        (
            "create fileserver",
            bos(
                FILE,
                fs,
                &[
                    "fs",
                    "-type",
                    "fs",
                    "-cmd",
                    &format!("{lib}/fileserver"),
                    &format!("{lib}/volserver"),
                    &format!("{lib}/salvager"),
                ],
            ),
        ),
        (
            "version of volserver",
            within(CLIENT, &["/usr/bin/rxdebug", fs, "7005", "-version"]),
        ),
        (
            "vlserver's coordinator",
            within(CLIENT, &["/usr/bin/udebug", db, "7003"]),
        ),
        ("fileserver's registration", vos(&["listaddrs"])),
        ("create volume", vos(&["create", fs, "a", MADE])),
        ("database's answer for the volume", vos(&["examine", MADE])),
        (
            "fileserver's answer for the volume",
            vos(&["listvol", fs, "a"]),
        ),
        ("a volume never made", vos(&["examine", ABSENT])),
    ] {
        assert_eq!(engine.step(step).args, args, "{step}");
    }
    drop(engine);
    fs::remove_dir_all(&smoke.scratch).unwrap();
}

#[test]
fn r13_builder_with_another_boot_id_is_removed_before_any_fetch() {
    let step = "builder's boot id";
    for (shown, expected) in [
        (OTHER_BOOT, MachineError::OtherKernel),
        ("none\n", MachineError::NotAnId("the builder")),
    ] {
        let smoke = Smoke::run("r13", |engine| {
            engine.replace(step, ok(shown.as_bytes()));
        });

        assert_eq!(smoke.result, Err(Failure::Machine(expected)));
        let names = smoke.names();
        let at = names.iter().position(|name| *name == step).unwrap();
        // Only the diagnostics and the clean-up follow.
        assert_eq!(
            names[at + 1..],
            [
                "container's state",
                "remove container",
                "look for removed id"
            ]
        );
        smoke.cleaned_up(step);
    }
}

/// Only on Unix, as for the same case of `cell pin`.
#[cfg(unix)]
#[test]
fn r14_second_run_is_refused_at_once_and_the_first_finishes() {
    let smoke = Smoke::run_while("r14", |_| {}, super::second_is_refused);

    assert_eq!(smoke.result, Ok(()));
    smoke.gone();
}

/// Requires a run whose image shows `shown` in place of the row `was` to
/// stop with `expected`, before it makes a network or starts a service.
#[track_caller]
fn stops_before_services(case: &str, was: &str, shown: &[&str], expected: &[InstallViolation]) {
    let rows: String = shown.iter().map(|row| line(row)).collect();
    let table = planted(OK, &line(was), &rows);

    let smoke = Smoke::run(case, |engine| {
        engine.replace("list installed packages", ok(table.as_bytes()));
    });

    let Err(Failure::Install(found)) = &smoke.result else {
        panic!("{:?}", smoke.result);
    };
    assert_eq!(found, expected);
    for service in SERVICES {
        assert_eq!(smoke.asked(service), 0, "{service}");
    }
    smoke.cleaned_up("create network");
}

#[test]
fn r17_pin_at_the_wrong_version_starts_no_service() {
    let found = "krb5-kdc 1.21.3-6 amd64 install ok installed";
    stops_before_services("r17", KDC, &[found], &[wrong_row(found)]);
}

#[test]
fn r18_pin_of_the_wrong_architecture_starts_no_service() {
    let found = "krb5-kdc 1.21.3-5+deb13u1 arm64 install ok installed";
    stops_before_services("r18", KDC, &[found], &[wrong_row(found)]);
}

#[test]
fn r19_second_row_for_a_pin_starts_no_service() {
    let repeated = InstallViolation::RepeatedRow {
        package: "krb5-kdc".to_owned(),
    };
    stops_before_services("r19", KDC, &[KDC, KDC], &[repeated]);
}

#[test]
fn r20_half_installed_pin_starts_no_service() {
    let found = "krb5-kdc 1.21.3-5+deb13u1 amd64 install ok half-installed";
    stops_before_services("r20", KDC, &[found], &[wrong_row(found)]);
}

#[test]
fn r21_added_package_starts_no_service() {
    let added = "libkrb5-3 1.21.3-5+deb13u1 amd64 install ok installed";
    let expected = [InstallViolation::Unpinned(row(added))];
    stops_before_services("r21-added", LIBC, &[LIBC, added], &expected);
}

#[test]
fn r21_changed_base_package_starts_no_service() {
    let changed = "libc6 2.41-13 amd64 install ok installed";
    let gone = || InstallViolation::BaseChanged(row(LIBC));
    let expected = [InstallViolation::Unpinned(row(changed)), gone()];
    stops_before_services("r21-changed", LIBC, &[changed], &expected);
    stops_before_services("r21-removed", LIBC, &[], &[gone()]);
}

#[test]
fn r22_older_image_under_any_name_is_never_started() {
    // The clean run never asks which images there are, and starts only the
    // base image by its digest and the id its own commit returned.
    let smoke = Smoke::run("r22", |_| {});
    let started: Vec<OsString> = smoke
        .engine
        .0
        .borrow()
        .steps
        .iter()
        .filter(|step| step.args[0] == "run")
        .map(|step| step.args[step.args.len() - 3].clone())
        .collect();
    assert_eq!(started, os(&[BASE, IMAGE, IMAGE, IMAGE, IMAGE]));
    assert_eq!(smoke.result, Ok(()));
    smoke.gone();

    // An older image, labelled by another run, in the commit's answer.
    let older = format!("sha256:{}", "0".repeat(64));
    let smoke = Smoke::run("r22-older", |engine| {
        engine.replace("commit image", created(&older));
        engine.replace(
            "image's label",
            config_json(&older, "00000000000000000000000000000000"),
        );
    });
    assert_eq!(
        smoke.result,
        Err(Failure::AndTeardown {
            failure: Box::new(Failure::NotOwned(older)),
            teardown: Box::new(Failure::CleanUp(vec![Failure::ImageLost])),
        })
    );
    assert_eq!(smoke.asked("start check"), 0);
    assert_eq!(smoke.removals(), [os(&["rm", "-f", "-v", BUILDER])]);
    smoke.gone();
}

#[test]
fn r23_object_with_our_name_and_another_label_is_reported_and_kept() {
    let smoke = Smoke::run("r23", |engine| {
        engine.replace("start database container", failed(125, b"name in use\n"));
        engine.script(
            "look for name",
            config_json(DATABASE, "00000000000000000000000000000000"),
        );
    });

    assert_eq!(
        smoke.result,
        Err(Failure::AndTeardown {
            failure: Box::new(Failure::Step {
                name: "start database container",
                code: Some(125),
                detail: "name in use".to_owned(),
            }),
            teardown: Box::new(Failure::CleanUp(vec![Failure::NotOwned(name("db"))])),
        })
    );
    smoke.cleaned_up("start database container");
}

/// What a run must return whose step `step` failed with `failure`: a
/// commit cut short leaves an image that cannot be found.
fn reported(step: &str, failure: Failure) -> Failure {
    if step == "commit image" {
        Failure::AndTeardown {
            failure: Box::new(failure),
            teardown: Box::new(Failure::CleanUp(vec![Failure::ImageLost])),
        }
    } else {
        failure
    }
}

/// Has each step of a clean run after the first object's creation go wrong,
/// one by one, as `spoil` makes it, and requires `expected`, by the step's
/// name, and everything made before it to be removed.
#[track_caller]
fn each_step_goes_wrong(
    case: &str,
    skip: impl Fn(&str) -> bool,
    spoil: impl Fn(&mut FakeRun, &'static str),
    expected: impl Fn(&'static str) -> Failure,
) {
    let names = clean_names();
    let first = names.iter().position(|name| *name == "start builder");
    let mut tried = 0;
    for (at, step) in names.iter().enumerate().skip(first.unwrap()) {
        // A step asked more than once goes wrong the first time.
        if names[..at].contains(step) || skip(step) {
            continue;
        }
        let smoke = Smoke::run(&format!("{case}-{at}"), |engine| spoil(engine, step));
        assert_eq!(smoke.result, Err(reported(step, expected(step))), "{step}");
        assert!(
            smoke.log.contains("stopped, before the clean-up: "),
            "{step}"
        );
        smoke.cleaned_up_before(&names, at);
        tried += 1;
    }
    assert!(tried > 35, "{tried}");
}

#[test]
fn r24_call_that_hangs_ends_at_the_deadline_and_everything_is_removed() {
    // `runtime::tests` ends a real process that hangs, and one that keeps
    // its output open; here the time ends at each step.
    each_step_goes_wrong("r24", |_| false, FakeRun::stall, Failure::Deadline);
}

#[test]
fn r25_failure_at_each_step_removes_everything_made_so_far() {
    // A question asked until its answer is right goes on after a failure
    // (R26 to R28), and the step that reads these answers has its own
    // failure.
    let again = |step: &str| {
        step.starts_with("version of")
            || step.starts_with("wait for")
            || step.ends_with("coordinator")
            || step == "fileserver's registration"
            || step == "a volume never made"
    };
    each_step_goes_wrong(
        "r25",
        again,
        |engine, step| {
            engine.respond(step, |_| failed(9, b"planted\n"));
            engine.drop_scripted(step);
        },
        |step| Failure::Step {
            name: step,
            code: Some(9),
            detail: "planted".to_owned(),
        },
    );
}

#[test]
fn r25_failed_removal_is_reported_beside_the_first_failure() {
    let smoke = Smoke::run("r25-removal", |engine| {
        engine.stall("create volume");
        engine.script("remove container", failed(1, b"device busy\n"));
        // An error in the diagnostics hides neither.
        engine.script("container's state", failed(1, b"no state\n"));
        engine.stall("servers' logs");
    });

    assert_eq!(
        smoke.result,
        Err(Failure::AndTeardown {
            failure: Box::new(Failure::Deadline("create volume")),
            teardown: Box::new(Failure::CleanUp(vec![Failure::Step {
                name: "remove container",
                code: Some(1),
                detail: "device busy".to_owned(),
            }])),
        })
    );
    assert_eq!(smoke.asked("container's state"), 5);
    assert_eq!(smoke.asked("servers' logs"), 2);
    assert!(smoke.log.contains("  | started\n"), "{}", smoke.log);
    smoke.cleaned_up("create volume");
}

#[test]
fn r26_server_that_never_answers_fails_at_the_deadline() {
    for (step, pause) in [
        ("version of ptserver", "wait for ptserver"),
        ("version of vlserver", "wait for vlserver"),
        ("version of fileserver", "wait for fileserver"),
        ("version of volserver", "wait for volserver"),
    ] {
        let smoke = Smoke::run(&format!("r26-{step}"), |engine| {
            engine.drop_scripted(step);
            // As step 111 shows it.
            engine.respond(step, |_| measured(111));
            engine.stall_after(pause, 3);
        });

        assert_eq!(smoke.result, Err(Failure::Deadline(pause)));
        assert_eq!(smoke.asked(step), 4);
        if step == "version of vlserver" {
            assert_eq!(smoke.asked("start the file servers' bosserver"), 0);
        }
        smoke.cleaned_up(step);
    }
}

#[test]
fn r27_coordinator_that_never_reaches_state_1f_fails_at_the_deadline() {
    for (step, pause) in [
        ("ptserver's coordinator", "wait for ptserver's coordinator"),
        ("vlserver's coordinator", "wait for vlserver's coordinator"),
    ] {
        let smoke = Smoke::run(&format!("r27-{step}"), |engine| {
            engine.drop_scripted(step);
            // It says already that it is the sync site.
            engine.respond(step, |_| measured(76));
            engine.stall_after(pause, 5);
            if step == "vlserver's coordinator" {
                engine.drop_scripted("ptserver's coordinator");
                engine.script("ptserver's coordinator", measured(78));
            }
        });

        assert_eq!(smoke.result, Err(Failure::Deadline(pause)));
        assert_eq!(smoke.asked(step), 6);
        assert_eq!(smoke.asked("start the file servers' bosserver"), 0);
        smoke.cleaned_up(step);
    }
}

#[test]
fn r28_registration_that_stays_empty_fails_at_the_deadline() {
    let step = "fileserver's registration";
    let smoke = Smoke::run("r28", |engine| {
        engine.drop_scripted(step);
        engine.respond(step, |_| ok(b""));
        engine.stall_after("wait for the registration", 5);
    });

    assert_eq!(
        smoke.result,
        Err(Failure::Deadline("wait for the registration"))
    );
    assert_eq!(smoke.asked(step), 6);
    assert_eq!(smoke.asked("create volume"), 0);
    smoke.cleaned_up(step);
}

/// Requires a run whose step `step` answers `ran` to fail for that answer.
#[track_caller]
fn refuses_answer(case: &str, step: &'static str, ran: Ran) {
    let smoke = Smoke::run(case, |engine| engine.replace(step, ran));

    assert_eq!(smoke.result, Err(Failure::WrongAnswer(step)));
    smoke.cleaned_up(step);
}

#[test]
fn r29_registration_of_another_address_fails() {
    let step = "fileserver's registration";
    refuses_answer("r29", step, created(&FOREIGN.to_string()));
    let both = format!("{FILE_ADDRESS}\n{FOREIGN}");
    refuses_answer("r29-both", step, created(&both));
}

#[test]
fn r30_server_that_answers_without_a_version_fails() {
    for (step, number) in [
        ("version of ptserver", 74),
        ("version of vlserver", 75),
        ("version of fileserver", 86),
        ("version of volserver", 87),
    ] {
        let answer = String::from_utf8(measured(number).stdout).unwrap();
        let (asked, version) = answer.split_once('\n').unwrap();
        assert!(version.starts_with("AFS version: OpenAFS"));
        for (kind, text) in [("blank", "AFS version:\n"), ("absent", "")] {
            let answer = ok(format!("{asked}\n{text}").as_bytes());
            refuses_answer(&format!("r30-{number}-{kind}"), step, answer);
        }
    }
}

/// The measured answer `number` with `was` replaced by `is`.
#[track_caller]
fn changed(number: u32, was: &str, is: &str) -> Ran {
    let answer = String::from_utf8(measured(number).stdout).unwrap();
    assert!(answer.contains(was));
    ok(answer.replace(was, is).as_bytes())
}

#[test]
fn r31_answer_without_the_new_volume_fails() {
    let other = "t.0123456789abcdef";
    let step = "database's answer for the volume";
    refuses_answer("r31-database", step, changed(91, MADE, other));
    let step = "fileserver's answer for the volume";
    refuses_answer("r31-fileserver", step, changed(92, MADE, other));
}

#[test]
fn r32_answer_that_the_absent_volume_exists_fails() {
    refuses_answer("r32", "a volume never made", changed(91, MADE, ABSENT));
}

#[test]
fn r33_empty_or_malformed_address_fails_even_if_the_answer_is_the_same() {
    for (at, wrong) in ["", "172.18.0"].into_iter().enumerate() {
        for step in ["database container's address", "file container's address"] {
            let smoke = Smoke::run(&format!("r33-{at}-{step}"), |engine| {
                engine.replace(step, created(wrong));
                engine.replace("fileserver's registration", created(wrong));
            });

            assert_eq!(
                smoke.result,
                Err(Failure::UnexpectedOutput { step, line: 1 })
            );
            assert_eq!(smoke.asked("start the databases' bosserver"), 0);
            smoke.cleaned_up(step);
        }
    }
}

#[test]
fn r33_empty_or_malformed_id_fails() {
    for (at, wrong) in ["", "2222"].into_iter().enumerate() {
        for step in ["commit image", "create network", "start file container"] {
            let smoke = Smoke::run(&format!("r33-id-{at}-{step}"), |engine| {
                engine.replace(step, created(wrong));
            });

            let unread = Failure::UnexpectedOutput { step, line: 1 };
            assert_eq!(smoke.result, Err(reported(step, unread)));
            smoke.cleaned_up(step);
        }
    }
}

#[test]
fn r34_removal_that_fails_fails_a_run_whose_answers_were_right() {
    let still_known = |step: &Step| {
        let id = step.args.last().unwrap().to_str().unwrap();
        if id == IMAGE {
            created(id)
        } else {
            absent(step)
        }
    };
    let busy = |step| Failure::Step {
        name: step,
        code: Some(1),
        detail: "busy".to_owned(),
    };
    for step in ["remove container", "remove network", "remove image"] {
        let smoke = Smoke::run(&format!("r34-{step}"), |engine| {
            engine.script(step, failed(1, b"busy\n"));
        });
        assert_eq!(smoke.result, Err(Failure::CleanUp(vec![busy(step)])));
        // Nothing failed before the clean-up, so nothing is diagnosed.
        assert_eq!(smoke.asked("container's state"), 0);
        assert_eq!(smoke.removals().len(), 7);
        assert!(smoke.log.contains("failed: "), "{}", smoke.log);
        assert!(!smoke.log.contains("passed: "), "{}", smoke.log);
        smoke.gone();
    }
    // The removal says it worked, but the engine still knows the image.
    let smoke = Smoke::run("r34-known", |engine| {
        engine.respond("look for removed id", still_known);
    });
    assert_eq!(
        smoke.result,
        Err(Failure::CleanUp(vec![Failure::NotRemoved(
            IMAGE.to_owned()
        )]))
    );
    smoke.gone();
}

#[test]
fn time_limits_together_end_before_the_containers_do() {
    let smoke = Smoke::run("limits", |_| {});
    let engine = smoke.engine.0.borrow();
    let sleep = &engine.step("start builder").args;
    let life: u64 = sleep.last().unwrap().to_str().unwrap().parse().unwrap();
    assert_eq!(sleep[sleep.len() - 2], "sleep");

    let all = SMOKE_LIMIT + DIAGNOSTICS_LIMIT + CLEAN_UP_LIMIT;

    assert_eq!(time_limit(CellCommand::Smoke), Duration::from_mins(20));
    assert_eq!(time_limit(CellCommand::Smoke), SMOKE_LIMIT);
    assert!(all < Duration::from_secs(life), "{all:?}");
    drop(engine);
    fs::remove_dir_all(&smoke.scratch).unwrap();
}
