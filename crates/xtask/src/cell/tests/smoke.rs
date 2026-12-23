// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests for `cell smoke`, one or more for each case of section 10 of the
//! test cell specification that is about the flow below the machine check,
//! named by the case's id. R15 and R16 are tested with the install
//! (`install/tests.rs`), and so is each wrong package table of R17 to R21;
//! each wrong answer of R28, R29 and R32 is tested with the questions
//! (`probe/tests.rs`), and here one of each, for how the run ends.
//! The servers' answers are those of the record of the bring-up measurement.

use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use super::{DOCKER, listing, synthetic_pins, workspace};
use crate::args::CellCommand;
use crate::cell::archive::tests::BASE;
use crate::cell::definition::tests::planted;
use crate::cell::definition::{Arch, parse};
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
use crate::cell::dispatch;
use crate::cell::install::tests::{KDC, OK, clean_engine, line, wrong_row};
use crate::cell::machine::tests::{FakeHost, OTHER_BOOT};
use crate::cell::machine::{Entering, MachineError, check};
use crate::cell::owned::tests::{
    BUILDER, CHECK, IMAGE, NETWORK, RUN, absent, config_json, created, name, run_id,
};
use crate::cell::probe::tests::{
    ABSENT, ABSENT_BITS, DATABASE_ADDRESS, FILE_ADDRESS, FOREIGN, MADE, MADE_BITS, measured, text,
};
use crate::cell::record::tests::{COMMIT, host};
use crate::cell::record::{DIAGNOSTICS_LIMIT, LOGS};
use crate::cell::runtime::tests::{FakeRun, SharedRun, args, failed, ok, os};
use crate::cell::runtime::{CLEAN_UP_LIMIT, Ran, Step, clean_up_share};
use crate::cell::{Failure, SMOKE_LIMIT, smoke_command, time_limit};
use crate::metadata::Workspace;

const DATABASE: &str = "1111111111111111111111111111111111111111111111111111111111111111";
const FILE: &str = "2222222222222222222222222222222222222222222222222222222222222222";
const CLIENT: &str = "3333333333333333333333333333333333333333333333333333333333333333";

/// What a look for a container by its name asks for: its id and our label.
const LOOK: &str = r#"{{.Id}} {{index .Config.Labels "org.ironafs.cell.run"}}"#;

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

/// The diagnostics due after a failure at a clean run's step `end`: each
/// container's state, and after a server's its logs; and if the step was to
/// start a container, last the look for it by its name.
fn diagnostics_before(names: &[&str], end: usize) -> Vec<Vec<OsString>> {
    let mut containers = removals_before(names, end);
    containers.retain(|removal| removal[0] == "rm");
    let ids = containers.iter().rev().map(|rm| rm[3].to_str().unwrap());
    let role = match names[end] {
        "start builder" => Some("builder"),
        "start check" => Some("check"),
        "start database container" => Some("db"),
        "start file container" => Some("fs"),
        "start client container" => Some("client"),
        _ => None,
    };
    let look = role.map(|role| os(&["inspect", "-f", LOOK, &name(role)]));
    ids.flat_map(|id| {
        let format = "{{.State.Status}} {{.State.ExitCode}}";
        let state = os(&["inspect", "-f", format, id]);
        let logs = [DATABASE, FILE].contains(&id);
        let logs = logs.then(|| within(id, &["sh", "-c", LOGS]));
        std::iter::once(state).chain(logs)
    })
    .chain(look)
    .collect()
}

/// The arguments with which `command` runs in `container`.
fn within(container: &str, command: &[&str]) -> Vec<OsString> {
    let limited = ["exec", container, "timeout", "-k", "5", "20"];
    os(&[&limited, command].concat())
}

/// An engine on which everything goes right.
fn right_engine() -> FakeRun {
    let mut engine = clean_engine(&parse(&synthetic_pins()).unwrap());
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
    engine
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
        Self::run_while(case, |engine, _, _| change(engine), |_| ())
    }

    /// As [`Smoke::run`], where `change` may also change the host's tools
    /// and the workspace's root, and does `during` as the engine starts, on
    /// the machine the run has locked.
    fn run_while(
        case: &str,
        change: impl FnOnce(&mut FakeRun, &mut FakeRun, &Path),
        during: impl FnOnce(&FakeHost),
    ) -> Self {
        let case = case.replace([' ', '\'', '(', ')'], "-");
        let scratch = crate::fixture::test_dir(&format!("cell-smoke-{case}")).unwrap();
        let workspace = workspace(&scratch, Some(&synthetic_pins()));
        let mut engine = right_engine();
        let mut host = host();
        host.respond("pin file's digest", |step| {
            assert_eq!(step.stdin, Some(synthetic_pins().into_bytes()));
            ok(("5".repeat(64) + "  -\n").as_bytes())
        });
        change(&mut engine, &mut host, &workspace.root);
        let machine = FakeHost::marked(&scratch);
        let shared = SharedRun::default();
        *shared.0.borrow_mut() = engine;
        let mut drawn = [u128::from_be_bytes([0x5a; 16]), MADE_BITS, ABSENT_BITS].into_iter();
        let mut log = Vec::new();

        let started = shared.clone();
        let result = smoke_command(
            &workspace,
            check(&machine, |_| false, |_| true).unwrap(),
            |_: &Entering, _: &Path| {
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
    /// clean run's step `end`, where it went wrong, was removed and no
    /// other, each in its own share of the clean-up's time, and the run
    /// directory is gone; and, after a failure, first the diagnostics of
    /// each container made, in their own time.
    #[track_caller]
    fn cleaned_up(self, end: &str) {
        let names = clean_names();
        let end = names.iter().position(|name| *name == end).unwrap();
        self.cleaned_up_before(&names, end);
    }

    #[track_caller]
    fn cleaned_up_before(self, names: &[&str], end: usize) {
        assert_eq!(self.removals(), removals_before(names, end));
        let engine = self.engine.0.borrow();
        let mut limits = engine.limits.clone();
        if self.result.is_err() {
            let (from, limit) = limits.remove(0);
            assert_eq!(limit, DIAGNOSTICS_LIMIT);
            let diagnosed = args(&engine.steps[from..limits[0].0]);
            assert_eq!(diagnosed, diagnostics_before(names, end));
        }
        let begun = creations().map(|(step, _)| names[..=end].contains(&step));
        let begun = begun.into_iter().filter(|begun| *begun).count();
        let (starts, shares): (Vec<usize>, Vec<Duration>) = limits.into_iter().unzip();
        assert_eq!(shares, vec![clean_up_share(begun); begun]);
        for (at, name) in engine.names().iter().enumerate() {
            assert!(
                !name.starts_with("remove ") || name == &"remove sources" || starts.contains(&at)
            );
        }
        drop(engine);
        self.gone();
    }

    /// Requires the run directory to be gone and the log's last entry, and
    /// no other, to say how the run ended, and removes the workspace.
    #[track_caller]
    fn gone(self) {
        let end = match &self.result {
            Ok(()) => "passed: every answer was right and everything made is gone\n".to_owned(),
            Err(failure) => format!("failed: {failure}\n"),
        };
        assert!(self.log.ends_with(&format!("\n{end}")), "{}", self.log);
        let ends = |line: &&str| line.starts_with("passed") || line.starts_with("failed");
        assert_eq!(self.log.lines().filter(ends).count(), 1, "{}", self.log);
        let runs = self.workspace.target_dir.join("xtask-cell");
        assert_eq!(listing(&runs), Vec::<OsString>::new());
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

#[test]
fn p1_clean_run_passes_with_a_full_record_and_leaves_nothing() {
    let smoke = Smoke::run("p1", |_| {});

    assert_eq!(smoke.result, Ok(()));
    assert_eq!(smoke.engine.0.borrow().unused(), Vec::<&str>::new());
    records_everything(&smoke.log);
    starts_every_container_from_the_runs_own_image(&smoke.engine.0.borrow());
    asks_the_measured_commands(&smoke.engine.0.borrow());
    takes_each_step_in_order(&smoke.engine.0.borrow());
    let names = clean_names();
    smoke.cleaned_up_before(&names, names.len() - 1);
}

#[track_caller]
fn records_everything(log: &str) {
    let mut rest = log;
    for entry in [
        "date: 2026-12-22T07:59:34.000Z\n",
        &format!("source revision: {COMMIT}\n"),
        &format!("pin file's sha256: {}\n", "5".repeat(64)),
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
}

/// R22 too: a run never asks which images there are, and starts only the
/// base image by its digest and the id its own commit returned.
#[track_caller]
fn starts_every_container_from_the_runs_own_image(engine: &FakeRun) {
    let run = engine.steps.iter().filter(|step| step.args[0] == "run");
    let images: Vec<&OsString> = run.map(|step| &step.args[step.args.len() - 3]).collect();
    assert_eq!(images, [BASE, IMAGE, IMAGE, IMAGE, IMAGE]);
    let label = format!("org.ironafs.cell.run={RUN}");
    for (step, role) in [
        ("start database container", "db"),
        ("start file container", "fs"),
        ("start client container", "client"),
    ] {
        let start = [
            "run",
            "-d",
            "--pull=never",
            "--name",
            &name(role),
            "--label",
            &label,
        ];
        let rest = ["--network", NETWORK, IMAGE, "sleep", "1800"];
        assert_eq!(engine.step(step).args, os(&[&start[..], &rest].concat()));
    }
    // The run's time, all together, ends before its containers do.
    assert_eq!(time_limit(CellCommand::Smoke), Duration::from_mins(20));
    let all = SMOKE_LIMIT + DIAGNOSTICS_LIMIT + CLEAN_UP_LIMIT;
    assert!(all < Duration::from_mins(30), "{all:?}");
}

#[track_caller]
fn asks_the_measured_commands(engine: &FakeRun) {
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
        ("fileserver's registration", vos(&["listaddrs"])),
        ("create volume", vos(&["create", fs, "a", MADE])),
        ("database's answer for the volume", vos(&["examine", MADE])),
        (
            "fileserver's answer for the volume",
            vos(&["listvol", fs, "a"]),
        ),
        ("a volume never made", vos(&["examine", ABSENT])),
        (
            "wait for ptserver's coordinator",
            within(CLIENT, &["sleep", "2"]),
        ),
    ] {
        assert_eq!(engine.step(step).args, args, "{step}");
    }
    for container in ["database", "file", "client"] {
        let step = format!("name the cell in the {container} container");
        let args = &engine.step(&step).args;
        let settings = ["test.ironafs.invalid", "172.18.0.3"];
        assert_eq!(args[args.len() - 2..], settings, "{step}");
    }
    for (server, address, port) in [
        ("ptserver", db, "7002"),
        ("vlserver", db, "7003"),
        ("fileserver", fs, "7000"),
        ("volserver", fs, "7005"),
    ] {
        let version = within(CLIENT, &["/usr/bin/rxdebug", address, port, "-version"]);
        let asked = &engine.step(&format!("version of {server}")).args;
        assert_eq!(*asked, version, "{server}");
    }
    for (server, port) in [("ptserver", "7002"), ("vlserver", "7003")] {
        let coordinator = within(CLIENT, &["/usr/bin/udebug", db, port]);
        let asked = &engine.step(&format!("{server}'s coordinator")).args;
        assert_eq!(*asked, coordinator, "{server}");
    }
}

/// The databases answer before a file server starts, and both of those
/// before the registration is asked; and every id is asked for again.
#[track_caller]
fn takes_each_step_in_order(engine: &FakeRun) {
    let names = engine.names();
    let network = names.iter().position(|name| *name == "create network");
    let clean_up = names.iter().position(|name| *name == "remove container");
    assert_eq!(
        names[network.unwrap()..clean_up.unwrap()],
        [
            "create network",
            "start database container",
            "start file container",
            "start client container",
            "database container's address",
            "file container's address",
            "name the cell in the database container",
            "name the cell in the file container",
            "name the cell in the client container",
            "start the databases' bosserver",
            "create ptserver",
            "create vlserver",
            "version of ptserver",
            "version of vlserver",
            "ptserver's coordinator",
            "wait for ptserver's coordinator",
            "ptserver's coordinator",
            "wait for ptserver's coordinator",
            "ptserver's coordinator",
            "vlserver's coordinator",
            "prepare partition",
            "start the file servers' bosserver",
            "create fileserver",
            "version of fileserver",
            "version of volserver",
            "fileserver's registration",
            "create volume",
            "database's answer for the volume",
            "fileserver's answer for the volume",
            "a volume never made",
        ]
    );
    let looks = engine
        .steps
        .iter()
        .filter(|step| step.name == "look for removed id");
    let asked: Vec<&OsString> = looks.map(|step| step.args.last().unwrap()).collect();
    assert_eq!(
        asked,
        [CLIENT, FILE, DATABASE, CHECK, BUILDER, NETWORK, IMAGE]
    );
}

/// Only on Linux, whose tools give the time and the digest, and where the
/// fixtures' packages are the host's. The run draws its id and the
/// volumes' names itself, so the answers repeat what it asked.
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
#[test]
fn p1_dispatch_smoke_on_a_marked_machine_runs_to_its_end() {
    use std::cell::RefCell;

    thread_local! {
        static DRAWN: RefCell<[String; 2]> = RefCell::default();
    }
    fn keep(at: usize, arg: &std::ffi::OsStr) {
        DRAWN.with_borrow_mut(|drawn| drawn[at] = arg.to_str().unwrap().to_owned());
    }
    let mut engine = right_engine();
    for (step, respond) in [
        (
            "commit image",
            (|step| {
                keep(0, &step.args[2]);
                created(IMAGE)
            }) as fn(&Step) -> Ran,
        ),
        ("image's label", |_| {
            DRAWN.with_borrow(|[label, _]| config_json(IMAGE, label.split_once('=').unwrap().1))
        }),
        ("create volume", |step| {
            keep(1, &step.args[10]);
            measured(90)
        }),
        ("database's answer for the volume", |_| {
            DRAWN.with_borrow(|[_, volume]| changed(91, MADE, volume))
        }),
        ("fileserver's answer for the volume", |_| {
            DRAWN.with_borrow(|[_, volume]| changed(92, MADE, volume))
        }),
    ] {
        engine.drop_scripted(step);
        engine.respond(step, respond);
    }
    let scratch = crate::fixture::test_dir("cell-smoke-dispatch").unwrap();
    let workspace = workspace(&scratch, Some(&synthetic_pins()));
    let mut log = Vec::new();

    let result = dispatch(
        CellCommand::Smoke,
        || check(&FakeHost::marked(&scratch), |_| false, |_| true),
        || Ok(workspace),
        |_: &Entering, _: &Path| Ok(engine),
        &mut log,
    );

    let log = String::from_utf8(log).unwrap();
    assert!(result.is_ok(), "{result:?}\n{log}");
    assert!(log.starts_with("date: 20"), "{log}");
    assert!(log.ends_with("\npassed: every answer was right and everything made is gone\n"));
    fs::remove_dir_all(&scratch).unwrap();
}

#[test]
fn r13_builder_with_another_boot_id_is_removed_before_any_fetch() {
    let step = "builder's boot id";
    let smoke = Smoke::run("r13", |engine| {
        engine.replace(step, ok(OTHER_BOOT.as_bytes()));
    });

    let other = Failure::Machine(MachineError::OtherKernel);
    assert_eq!(smoke.result, Err(other));
    smoke.cleaned_up(step);
}

/// Only on Unix, as for the same case of `cell pin`.
#[cfg(unix)]
#[test]
fn r14_second_run_is_refused_at_once_and_the_first_finishes() {
    let smoke = Smoke::run_while("r14", |_, _, _| {}, super::second_is_refused);

    assert_eq!(smoke.result, Ok(()));
    smoke.gone();
}

/// Which package table is refused, and with what, the install's own tests
/// show; here, that the refusal ends the run before any service starts.
#[test]
fn r17_to_r21_image_with_a_wrong_package_starts_no_service() {
    let found = "krb5-kdc 1.21.3-6 amd64 install ok installed";
    let table = planted(OK, &line(KDC), &line(found));
    let step = "list installed packages";

    let smoke = Smoke::run("r17", |engine| engine.replace(step, ok(table.as_bytes())));

    assert_eq!(smoke.result, Err(Failure::Install(vec![wrong_row(found)])));
    smoke.cleaned_up(step);
}

#[test]
fn r22_older_image_in_the_commits_answer_is_never_started() {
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
        // Looked for before the clean-up and in it.
        engine.respond("look for name", |_| {
            created(&format!("{DATABASE} 00000000000000000000000000000000"))
        });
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
    let unread = format!(
        "no diagnostics of the db container: {}\n",
        Failure::NotOwned(name("db"))
    );
    assert!(smoke.log.contains(&unread), "{}", smoke.log);
    smoke.cleaned_up("start database container");
}

/// The engine made the container, but its client ended before it said so.
#[test]
fn container_that_returned_no_id_is_diagnosed_once_its_label_is_ours() {
    let step = "start file container";
    let smoke = Smoke::run("late-id", |engine| {
        engine.stall(step);
        engine.respond("look for name", |_| created(&format!("{FILE} {RUN}")));
    });

    assert_eq!(smoke.result, Err(Failure::Deadline(step)));
    let engine = smoke.engine.0.borrow();
    let (from, limit) = engine.limits[0];
    assert_eq!(limit, DIAGNOSTICS_LIMIT);
    let diagnosed = args(&engine.steps[from..engine.limits[1].0]);
    let state = "{{.State.Status}} {{.State.ExitCode}}";
    assert_eq!(
        diagnosed[diagnosed.len() - 3..],
        [
            os(&["inspect", "-f", LOOK, &name("fs")]),
            os(&["inspect", "-f", state, FILE]),
            within(FILE, &["sh", "-c", LOGS]),
        ]
    );
    assert_eq!(engine.removals()[0], os(&["rm", "-f", "-v", FILE]));
    drop(engine);
    smoke.gone();
}

#[test]
fn record_without_a_source_revision_fails_before_anything_is_made() {
    let mut git = PathBuf::new();
    let smoke = Smoke::run_while(
        "revision",
        |_, _, root| {
            git = root.join(".git");
            fs::remove_dir_all(&git).unwrap();
        },
        |_| (),
    );

    let unread = Failure::Io {
        operation: "read the source revision",
        path: git,
        error: "it gives no commit".to_owned(),
    };
    assert_eq!(smoke.result, Err(unread));
    assert_eq!(smoke.names(), ["engine version"]);
    smoke.gone();
}

#[test]
fn record_lost_before_the_clean_up_is_diagnosed_and_one_lost_in_it_is_not() {
    let clean = Smoke::run("clock", |_| {});
    let (before, _) = clean.log.split_once("step remove container\n").unwrap();
    let readings = before.matches("2026-12-22T07:59:34.000Z").count();
    clean.gone();
    let names = clean_names();
    for (ended, diagnosed) in [(0, 5), (readings - 1, 5), (readings, 0)] {
        let smoke = Smoke::run_while(
            &format!("clock-{ended}"),
            |_, host, _| host.stall_after("time", ended),
            |_| (),
        );

        // Once, whenever it was lost.
        assert_eq!(smoke.result, Err(Failure::Deadline("time")));
        assert_eq!(smoke.asked("container's state"), diagnosed);
        assert_eq!(smoke.removals(), removals_before(&names, names.len()));
        smoke.gone();
    }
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

    let deadline = Failure::Deadline("wait for the registration");
    assert_eq!(smoke.result, Err(deadline));
    smoke.cleaned_up(step);
}

#[test]
fn r29_registration_of_another_fileserver_fails() {
    let foreign = created(&FOREIGN.to_string());
    refuses_answer("r29", "fileserver's registration", foreign);
}

/// Requires a run whose step `step` answers `ran` to fail for that answer.
#[track_caller]
fn refuses_answer(case: &str, step: &'static str, ran: Ran) {
    let smoke = Smoke::run(case, |engine| engine.replace(step, ran));

    assert_eq!(smoke.result, Err(Failure::WrongAnswer(step)));
    smoke.cleaned_up(step);
}

#[test]
fn r30_server_that_answers_without_a_version_fails() {
    for (step, number) in [
        ("version of ptserver", 74),
        ("version of vlserver", 75),
        ("version of fileserver", 86),
        ("version of volserver", 87),
    ] {
        let version = " OpenAFS 1.8.13.2-1-debian 2025-01-30";
        refuses_answer(&format!("r30-{number}"), step, changed(number, version, ""));
    }
}

/// The measured answer `number` with `was` replaced by `is`.
#[track_caller]
fn changed(number: u32, was: &str, is: &str) -> Ran {
    let answer = text(number);
    assert!(answer.contains(was));
    ok(answer.replace(was, is).as_bytes())
}

#[test]
fn r31_answer_without_the_new_volume_fails() {
    let foreign = changed(90, &FILE_ADDRESS.to_string(), &FOREIGN.to_string());
    refuses_answer("r31-create", "create volume", foreign);
    let other = "t.0123456789abcdef";
    let step = "database's answer for the volume";
    refuses_answer("r31-database", step, changed(91, MADE, other));
    let step = "fileserver's answer for the volume";
    refuses_answer("r31-fileserver", step, changed(92, MADE, other));
}

#[test]
fn r32_never_made_volume_that_is_found_fails() {
    let found = changed(91, MADE, ABSENT);
    refuses_answer("r32", "a volume never made", found);
}

#[test]
fn r33_empty_address_or_id_fails_even_if_the_answer_is_the_same() {
    for step in [
        "commit image",
        "create network",
        "start file container",
        "database container's address",
        "file container's address",
    ] {
        let smoke = Smoke::run(&format!("r33-{step}"), |engine| {
            engine.replace(step, created(""));
            engine.replace("fileserver's registration", created(""));
        });

        let unread = Failure::UnexpectedOutput { step, line: 1 };
        assert_eq!(smoke.result, Err(reported(step, unread)));
        smoke.cleaned_up(step);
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
