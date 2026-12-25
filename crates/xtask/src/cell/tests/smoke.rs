// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests for `cell smoke`, one or more for each case of section 10 of the
//! test cell specification that is about the flow below the machine check,
//! named by the case's id. R15 and R16 are tested with the install
//! (`install/tests.rs`), and so is every wrong package table of R17 to R21,
//! of which one or two for each case are here, for how the run ends; each
//! wrong answer of R28, R29 and R32 is tested with the questions
//! (`probe/tests.rs`), and here one of each, for how the run ends.
//! The servers' answers are those of the record of the bring-up measurement.

use std::cell::RefCell;
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use super::{DOCKER, rmi, synthetic_pins, workspace};
use crate::args::CellCommand;
use crate::cell::archive::tests::{BASE, stopped_after};
use crate::cell::definition::{Arch, parse};
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
use crate::cell::dispatch;
use crate::cell::install::tests::{
    ADDED, KDC, KDC_ARCH, KDC_STATUS, KDC_VERSION, LIBC, LIBC_VERSION, clean_engine, install_steps,
    libc_changed, repeated_row, table_with, unpinned, wrong_row,
};
use crate::cell::machine::tests::{FakeHost, OTHER_BOOT, checked};
use crate::cell::machine::{Entering, MachineError};
use crate::cell::owned::tests::{
    BUILDER, CHECK, IMAGE, LOOK, NETWORK, RUN, absent, config_json, created, labelled, name,
    rm_with_volumes, run_id, start,
};
use crate::cell::probe::tests::{
    ABSENT, ABSENT_BITS, DATABASE_ADDRESS, FILE_ADDRESS, FOREIGN, MADE, MADE_BITS, changed,
    measured, script_file_server_versions, script_made_volume,
};
use crate::cell::record::tests::{COMMIT, MACHINE, NOW, host, no_revision};
use crate::cell::record::{DIAGNOSTICS_LIMIT, LOGS};
use crate::cell::runtime::tests::{FakeRun, SharedRun, args, both, failed, ok, os, within};
use crate::cell::runtime::{CLEAN_UP_LIMIT, Ran, Run, Step};
use crate::cell::services::{BOSSERVER, NAME_CELL, PARTITION};
use crate::cell::{Failure, SMOKE_LIMIT, smoke_command, time_limit};
use crate::files::tests::entries;
use crate::metadata::Workspace;

const DATABASE: &str = "1111111111111111111111111111111111111111111111111111111111111111";
const FILE: &str = "2222222222222222222222222222222222222222222222222222222222222222";
const CLIENT: &str = "3333333333333333333333333333333333333333333333333333333333333333";

/// The clean-up of a clean run in order: each removal's step, and the id of
/// what it removes.
const REMOVALS: [(&str, &str); 7] = [
    ("remove container", CLIENT),
    ("remove container", FILE),
    ("remove container", DATABASE),
    ("remove container", CHECK),
    ("remove container", BUILDER),
    ("remove network", NETWORK),
    ("remove image", IMAGE),
];

/// The steps of a clean run that create an object, with the removal each
/// object then needs.
fn creations() -> [(&'static str, Vec<OsString>); 7] {
    [
        ("start builder", rm_with_volumes(BUILDER)),
        ("commit image", rmi(IMAGE.to_owned())),
        ("start check", rm_with_volumes(CHECK)),
        ("create network", os(&["network", "rm", NETWORK])),
        ("start database container", rm_with_volumes(DATABASE)),
        ("start file container", rm_with_volumes(FILE)),
        ("start client container", rm_with_volumes(CLIENT)),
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

/// The diagnostics of the container `id`: its state, and a server's logs.
fn diagnostics_of(id: &str) -> Vec<Vec<OsString>> {
    let format = "{{.State.Status}} {{.State.ExitCode}}";
    let mut asked = vec![os(&["inspect", "-f", format, id])];
    if [DATABASE, FILE].contains(&id) {
        asked.push(within(id, &["sh", "-c", LOGS]));
    }
    asked
}

/// The diagnostics due after a failure at a clean run's step `end`: those
/// of each container made ([`diagnostics_of`]), and if the step was to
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
    ids.flat_map(diagnostics_of).chain(look).collect()
}

/// The engine's answer to the removal `step`: the id, the step's last
/// argument, which it prints for an image after `Deleted: `.
fn removed(step: &Step) -> Ran {
    let id = step.args.last().unwrap().to_str().unwrap();
    if step.name == "remove image" {
        created(&format!("Deleted: {id}"))
    } else {
        created(id)
    }
}

/// An engine on which everything goes right.
fn right_engine() -> FakeRun {
    let mut engine = clean_engine(&parse(&synthetic_pins()).unwrap());
    for (step, ran) in [
        ("machine", ok(MACHINE)),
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
        ("fileserver's registration", measured(89)),
        ("a volume never made", measured(93)),
    ] {
        engine.script(step, ran);
    }
    script_file_server_versions(&mut engine);
    script_made_volume(&mut engine);
    for pause in [
        "wait for ptserver",
        "wait for vlserver",
        "wait for ptserver's coordinator",
        "wait for vlserver's coordinator",
        "wait for fileserver",
        "wait for volserver",
        "wait for the registration",
    ] {
        engine.respond(pause, |_| ok(b""));
    }
    for removal in ["remove container", "remove network", "remove image"] {
        engine.respond(removal, removed);
    }
    engine.respond("look for removed id", absent);
    engine.respond("look for name", absent);
    engine.respond("container's state", |_| ok(b"running 0\n"));
    engine.respond("servers' logs", |_| {
        ok(b"at most the last 16 KiB of /var/log/openafs/BosLog:\nstarted\n\n")
    });
    engine
}

/// An engine that does `during` before each step.
struct Watched<F> {
    engine: SharedRun,
    during: F,
}

impl<F: Fn()> Run for Watched<F> {
    fn run(&mut self, step: &Step) -> Result<Ran, Failure> {
        (self.during)();
        self.engine.run(step)
    }

    fn allow(&mut self, limit: Duration) {
        self.engine.allow(limit);
    }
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
        Self::run_while(case, |engine, _, _| change(engine), |_, _| ())
    }

    /// As [`Smoke::run`], where `change` may also change the host's tools
    /// and the workspace's root, and does `during` as the engine starts and
    /// before each of its steps, the clean-up's included, on the machine the
    /// run has locked and with its run directory.
    fn run_while(
        case: &str,
        change: impl FnOnce(&mut FakeRun, &mut FakeRun, &Path),
        during: impl Fn(&FakeHost, &Path),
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
            checked(&machine).unwrap(),
            |_: &Entering, dir: &Path| {
                during(&machine, dir);
                let (dir, machine) = (dir.to_path_buf(), &machine);
                Ok(Watched {
                    engine: started,
                    during: move || during(machine, &dir),
                })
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
        self.engine.0.borrow().asked(step)
    }

    /// Requires the step `last` to be the last before the diagnostics.
    #[track_caller]
    fn stopped_at(&self, last: &str) {
        let engine = self.engine.0.borrow();
        stopped_after(&engine.steps[..engine.limits[0].0], last);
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
            assert_eq!(diagnosed(&engine), diagnostics_before(names, end));
            limits.remove(0);
        }
        let begun = creations().map(|(step, _)| names[..=end].contains(&step));
        let begun = begun.into_iter().filter(|begun| *begun).count();
        let (starts, shares): (Vec<usize>, Vec<Duration>) = limits.into_iter().unzip();
        assert_eq!(
            shares,
            vec![CLEAN_UP_LIMIT / u32::try_from(begun).unwrap(); begun]
        );
        for (at, name) in engine.names().iter().enumerate() {
            assert!(
                !name.starts_with("remove ") || name == &"remove sources" || starts.contains(&at)
            );
        }
        drop(engine);
        self.gone();
    }

    /// Does what [`ended`] does.
    #[track_caller]
    fn gone(self) {
        let target_dir = &self.workspace.target_dir;
        ended(&self.log, &self.result, target_dir, &self.scratch);
    }
}

/// Requires `log`'s last entry, and no other, to say how a run that
/// returned `result` ended, and no run directory to be left in
/// `target_dir`; then removes `scratch`, which holds the run's workspace.
#[track_caller]
fn ended(log: &str, result: &Result<(), Failure>, target_dir: &Path, scratch: &Path) {
    let end = match result {
        Ok(()) => "passed: every answer was right and everything made is gone\n".to_owned(),
        Err(failure) => format!("failed: {failure}\n"),
    };
    assert!(log.ends_with(&format!("\n{end}")), "{log}");
    let ends = |line: &&str| line.starts_with("passed") || line.starts_with("failed");
    assert_eq!(log.lines().filter(ends).count(), 1, "{log}");
    assert_eq!(
        entries(&target_dir.join("xtask-cell")),
        Vec::<String>::new()
    );
    fs::remove_dir_all(scratch).unwrap();
}

/// The arguments of the steps `engine` ran in the diagnostics' own time.
/// Requires the diagnostics to have started: they do not for a failure
/// first found in the clean-up.
#[track_caller]
fn diagnosed(engine: &FakeRun) -> Vec<Vec<OsString>> {
    let (from, limit) = engine.limits[0];
    assert_eq!(limit, DIAGNOSTICS_LIMIT);
    args(&engine.steps[from..engine.limits[1].0])
}

/// The steps of a clean run before its clean-up, in order.
fn clean_names() -> Vec<&'static str> {
    let clean = Smoke::run(&format!("clean-{:?}", std::thread::current().id()), |_| {});
    assert_eq!(clean.result, Ok(()));
    let mut names = clean.names();
    let end = names.iter().position(|name| *name == "remove container");
    names.truncate(end.unwrap_or(names.len()));
    clean.gone();
    names
}

#[test]
fn p1_clean_run_passes_with_a_full_record_and_leaves_nothing() {
    let smoke = Smoke::run("p1", |_| {});

    assert_eq!(smoke.result, Ok(()));
    assert_eq!(smoke.engine.0.borrow().unused(), Vec::<&str>::new());
    records_everything(&smoke.log);
    records_every_answer(&smoke.log);
    records_every_removal(&smoke.log);
    starts_every_container_from_the_runs_own_image(&smoke.engine.0.borrow());
    starts_the_measured_services(&smoke.engine.0.borrow());
    asks_the_measured_commands(&smoke.engine.0.borrow());
    takes_each_step_in_order(&smoke.engine.0.borrow());
    smoke.cleaned_up("a volume never made");
}

/// The entries for the amd64 packages, in order, made from the lines of
/// the pin file's text.
fn package_entries() -> String {
    let pins = synthetic_pins();
    let pins = pins
        .lines()
        .filter_map(|line| line.strip_prefix("package amd64 "));
    pins.fold(String::new(), |entries, pin| {
        let fields: Vec<&str> = pin.split(' ').collect();
        let [name, version, sha256, file] = fields[..] else {
            panic!("{pin}");
        };
        // The package's own architecture ends its file's name.
        let (_, arch) = file.strip_suffix(".deb").unwrap().rsplit_once('_').unwrap();
        entries + &format!("package: {name} {version} {arch} sha256:{sha256}\n")
    })
}

#[track_caller]
fn records_everything(log: &str) {
    let packages = package_entries();
    let kdc = "package: krb5-kdc 1.21.3-5+deb13u1 amd64 sha256:5533f05f8d20cee3e5441b5934f131a3b5b0487c7c1818680f175cbe8c7ea7c1\n";
    assert!(packages.contains(kdc), "{packages}");
    let shown = log.split_inclusive('\n');
    let shown: String = shown.filter(|line| line.starts_with("package: ")).collect();
    assert_eq!(shown, packages);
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
        &packages,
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

/// Requires `log` to hold every question of a clean run, in order, each with
/// its time, its exit status and all it printed.
#[track_caller]
fn records_every_answer(log: &str) {
    let expected = [
        ("version of ptserver", 74),
        ("version of vlserver", 75),
        ("ptserver's coordinator", 76),
        ("ptserver's coordinator", 77),
        ("ptserver's coordinator", 78),
        ("vlserver's coordinator", 79),
        ("version of fileserver", 86),
        ("version of volserver", 87),
        ("fileserver's registration", 89),
        ("create volume", 90),
        ("database's answer for the volume", 91),
        ("fileserver's answer for the volume", 92),
        ("a volume never made", 93),
    ]
    .map(|(question, number)| {
        let answer = measured(number);
        let shown = |stream: Vec<u8>| {
            let text = String::from_utf8(stream).unwrap();
            if text.is_empty() {
                return " empty".to_owned();
            }
            // The one character of these answers that is not shown as it is.
            let text = text.replace('\t', r"\t");
            let lines = text.split_terminator('\n');
            lines.fold(String::new(), |shown, line| shown + "\n  | " + line)
        };
        let (code, output) = (answer.code.unwrap(), shown(answer.stdout));
        let errors = shown(answer.stderr);
        let entry =
            format!("  {NOW} to {NOW}: exit {code}\n  output:{output}\n  error output:{errors}");
        (question, entry)
    });

    let questions = expected.each_ref().map(|(question, _)| *question);
    let recorded: Vec<(&str, String)> = log
        .split("\nstep ")
        .filter_map(|entry| entry.split_once('\n'))
        .filter(|(step, _)| questions.contains(step))
        .map(|(step, entry)| {
            // The command comes first ([`asks_the_measured_commands`]).
            let (command, rest) = entry.split_once('\n').unwrap();
            assert!(command.starts_with("  docker \"exec\" "), "{entry}");
            (step, rest.to_owned())
        })
        .collect();
    assert_eq!(recorded, expected);
}

/// Requires `log` to end with every removal of a clean run, in order, each
/// with the look for its id after it, and each of these with its command,
/// its time, its exit status and all it printed.
#[track_caller]
fn records_every_removal(log: &str) {
    let look = r#""inspect" "-f" "{{.Id}}""#;
    let expected = REMOVALS.map(|(step, id)| {
        let (removal, deleted) = match step {
            "remove network" => (r#""network" "rm""#, ""),
            "remove image" => (r#""rmi""#, "Deleted: "),
            _ => (r#""rm" "-f" "-v""#, ""),
        };
        format!(
            "step {step}\n  docker {removal} \"{id}\"\n  {NOW} to {NOW}: exit 0\n  \
             output:\n  | {deleted}{id}\n  error output: empty\n\
             step look for removed id\n  docker {look} \"{id}\"\n  {NOW} to {NOW}: exit 1\n  \
             output:\n  | \n  error output:\n  | error: no such object: {id}\n"
        )
    });
    let end = "passed: every answer was right and everything made is gone\n";
    let (_, recorded) = log.split_at(log.find("step remove container\n").unwrap());
    assert_eq!(recorded, expected.concat() + end);
}

/// R22 too: a run never asks which images there are, and starts only the
/// base image by its digest and the id its own commit returned.
#[track_caller]
fn starts_every_container_from_the_runs_own_image(engine: &FakeRun) {
    let run = engine.steps.iter().filter(|step| step.args[0] == "run");
    let images: Vec<&OsString> = run.map(|step| &step.args[step.args.len() - 3]).collect();
    assert_eq!(images, [BASE, IMAGE, IMAGE, IMAGE, IMAGE]);
    for (step, role) in [
        ("start database container", "db"),
        ("start file container", "fs"),
        ("start client container", "client"),
    ] {
        let expected = start(role, &["--network", NETWORK], IMAGE);
        assert_eq!(engine.step(step).args, expected, "{step}");
    }
    // The run's time, all together, ends before its containers do.
    assert_eq!(time_limit(CellCommand::Smoke), Duration::from_mins(20));
    let all = SMOKE_LIMIT + DIAGNOSTICS_LIMIT + CLEAN_UP_LIMIT;
    assert!(all < Duration::from_mins(30), "{all:?}");
}

/// Requires `engine` to have taken the step `step`, each time with the
/// arguments `expected`.
#[track_caller]
fn takes(engine: &FakeRun, step: &str, expected: &[OsString]) {
    let taken = args(engine.steps.iter().filter(|taken| taken.name == step));
    assert!(!taken.is_empty(), "{step}");
    assert_eq!(taken, vec![expected; taken.len()], "{step}");
}

#[track_caller]
fn starts_the_measured_services(engine: &FakeRun) {
    let (db, fs) = (&DATABASE_ADDRESS.to_string(), &FILE_ADDRESS.to_string());
    let address = "{{range .NetworkSettings.Networks}}{{.IPAddress}}{{end}}";
    for (role, container) in [("database", DATABASE), ("file", FILE)] {
        let step = format!("{role} container's address");
        takes(engine, &step, &os(&["inspect", "-f", address, container]));
    }
    for (role, container) in [("database", DATABASE), ("file", FILE), ("client", CLIENT)] {
        let step = format!("name the cell in the {role} container");
        let settings = ["sh", "-c", NAME_CELL, "sh", "test.ironafs.invalid", db];
        takes(engine, &step, &within(container, &settings));
    }
    let partition = within(FILE, &["sh", "-c", PARTITION]);
    takes(engine, "prepare partition", &partition);
    for (servers, container) in [("databases'", DATABASE), ("file servers'", FILE)] {
        let step = format!("start the {servers} bosserver");
        let program = "/usr/sbin/bosserver";
        let bosserver = ["exec", "-d", container, "sh", "-c", BOSSERVER, program];
        takes(engine, &step, &os(&bosserver));
    }
    let create = |step, container, address, instance: &[&str], programs: &[&str]| {
        let create = ["/usr/bin/bos", "create", "-server", address, "-instance"];
        let cell = ["-cell", "test.ironafs.invalid", "-noauth"];
        let create = [&create, instance, &["-cmd"], programs, &cell].concat();
        takes(engine, step, &within(container, &create));
    };
    for (step, server, program) in [
        ("create ptserver", "ptserver", "/usr/lib/openafs/ptserver"),
        ("create vlserver", "vlserver", "/usr/lib/openafs/vlserver"),
    ] {
        create(step, DATABASE, db, &[server, "-type", "simple"], &[program]);
    }
    let programs = [
        "/usr/lib/openafs/fileserver",
        "/usr/lib/openafs/volserver",
        "/usr/lib/openafs/salvager",
    ];
    let instance = ["fs", "-type", "fs"];
    create("create fileserver", FILE, fs, &instance, &programs);
}

#[track_caller]
fn asks_the_measured_commands(engine: &FakeRun) {
    let vos = |command: &[&str]| {
        let cell = ["-cell", "test.ironafs.invalid", "-noauth", "-noresolve"];
        within(CLIENT, &[&["/usr/bin/vos"], command, &cell].concat())
    };
    let (db, fs) = (&DATABASE_ADDRESS.to_string(), &FILE_ADDRESS.to_string());
    let machine = "{{.OperatingSystem}}, kernel {{.KernelVersion}}, {{.Architecture}}";
    for (step, args) in [
        ("machine", os(&["info", "--format", machine])),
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
        takes(engine, step, &args);
    }
    for (server, address, port) in [
        ("ptserver", db, "7002"),
        ("vlserver", db, "7003"),
        ("fileserver", fs, "7000"),
        ("volserver", fs, "7005"),
    ] {
        let version = within(CLIENT, &["/usr/bin/rxdebug", address, port, "-version"]);
        takes(engine, &format!("version of {server}"), &version);
    }
    for (server, port) in [("ptserver", "7002"), ("vlserver", "7003")] {
        let coordinator = within(CLIENT, &["/usr/bin/udebug", db, port]);
        takes(engine, &format!("{server}'s coordinator"), &coordinator);
    }
}

/// The run takes these steps and no other, so it looks for nothing by a name
/// and never asks which images there are. The databases answer before a file
/// server starts, and both of those before the registration is asked; and
/// every id is asked for again.
#[track_caller]
fn takes_each_step_in_order(engine: &FakeRun) {
    let services = [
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
    ];
    let clean_up = REMOVALS.map(|(step, _)| [step, "look for removed id"]);
    let steps = [
        vec!["engine version", "machine"],
        install_steps(),
        services.to_vec(),
        clean_up.concat(),
    ];
    assert_eq!(engine.names(), steps.concat());
    let looks = engine
        .steps
        .iter()
        .filter(|step| step.name == "look for removed id");
    let asked: Vec<&OsString> = looks.map(|step| step.args.last().unwrap()).collect();
    assert_eq!(asked, REMOVALS.map(|(_, id)| id));
}

/// Only on Linux, whose tools give the time and the digest, and where the
/// fixtures' packages are the host's. The run draws its id and the
/// volumes' names itself, so the answers repeat what it asked.
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
#[test]
fn p1_dispatch_smoke_on_a_marked_machine_runs_to_its_end() {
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
    let target_dir = workspace.target_dir.clone();
    let mut log = Vec::new();

    let result = dispatch(
        CellCommand::Smoke,
        || checked(&FakeHost::marked(&scratch)),
        || Ok(workspace),
        |_: &Entering, _: &Path| Ok(engine),
        &mut log,
    );

    let log = String::from_utf8(log).unwrap();
    assert!(result.is_ok(), "{result:?}\n{log}");
    assert!(log.starts_with("date: 20"), "{log}");
    ended(&log, &Ok(()), &target_dir, &scratch);
}

#[test]
fn r13_builder_with_another_boot_id_is_removed_before_any_fetch() {
    let step = "builder's boot id";
    let smoke = Smoke::run("r13", |engine| {
        engine.replace(step, ok(OTHER_BOOT.as_bytes()));
    });

    let other = Failure::Machine(MachineError::OtherKernel);
    assert_eq!(smoke.result, Err(other));
    assert!(smoke.log.contains("  output:\n  | running 0\n"));
    assert!(smoke.log.contains(&format!("  output:\n  | {BUILDER}\n")));
    smoke.stopped_at(step);
    smoke.cleaned_up(step);
}

#[test]
fn r13_refused_builder_that_cannot_be_removed_is_reported_beside_the_refusal() {
    let step = "builder's boot id";
    let mut busy = Vec::new();
    let smoke = Smoke::run("r13-removal", |engine| {
        engine.replace(step, ok(OTHER_BOOT.as_bytes()));
        busy.push(engine.script_failure("remove container", "device busy"));
    });

    let other = Failure::Machine(MachineError::OtherKernel);
    assert_eq!(smoke.result, Err(both(other, Failure::CleanUp(busy))));
    smoke.stopped_at(step);
    smoke.cleaned_up(step);
}

/// Only on Unix, as for the same case of `cell pin`.
#[cfg(unix)]
#[test]
fn r14_second_run_is_refused_at_once_and_the_first_finishes() {
    let refused = RefCell::new(0);
    let smoke = Smoke::run_while(
        "r14",
        |_, _, _| {},
        |host, dir| {
            super::refused_in_use(host, dir);
            *refused.borrow_mut() += 1;
        },
    );

    assert_eq!(smoke.result, Ok(()));
    // As the engine started, and before every step up to the last removal's.
    assert_eq!(refused.into_inner(), 1 + smoke.names().len());
    smoke.gone();
}

/// The install's own tests show every wrong table of these cases; here, one
/// or two for each, to show that the refusal ends the run before any service
/// starts.
#[test]
fn r17_to_r21_image_with_a_wrong_package_starts_no_service() {
    let step = "list installed packages";
    for (case, row, shown, expected) in [
        ("r17", KDC, &[KDC_VERSION][..], vec![wrong_row(KDC_VERSION)]),
        ("r18", KDC, &[KDC_ARCH], vec![wrong_row(KDC_ARCH)]),
        ("r19", KDC, &[KDC, KDC], vec![repeated_row()]),
        ("r20", KDC, &[KDC_STATUS], vec![wrong_row(KDC_STATUS)]),
        ("r21-added", LIBC, &[LIBC, ADDED], vec![unpinned(ADDED)]),
        (
            "r21-changed",
            LIBC,
            &[LIBC_VERSION],
            vec![unpinned(LIBC_VERSION), libc_changed()],
        ),
    ] {
        let smoke = Smoke::run(case, |engine| engine.replace(step, table_with(row, shown)));

        assert_eq!(smoke.result, Err(Failure::Install(expected)), "{case}");
        smoke.stopped_at(step);
        smoke.cleaned_up(step);
    }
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
    let refused = reported("commit image", Failure::NotOwned(older));
    assert_eq!(smoke.result, Err(refused));
    assert_eq!(smoke.asked("start check"), 0);
    assert_eq!(smoke.removals(), [rm_with_volumes(BUILDER)]);
    smoke.gone();
}

#[test]
fn r23_object_with_our_name_and_another_label_is_reported_and_kept() {
    let smoke = Smoke::run("r23", |engine| {
        engine.replace("start database container", failed(125, b"name in use\n"));
        // Looked for before the clean-up and in it.
        engine.respond("look for name", |_| {
            labelled(DATABASE, "00000000000000000000000000000000")
        });
    });

    let refused = Failure::Step {
        name: "start database container",
        code: Some(125),
        detail: "name in use".to_owned(),
    };
    let kept = Failure::CleanUp(vec![Failure::NotOwned(name("db"))]);
    assert_eq!(smoke.result, Err(both(refused, kept)));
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
        engine.respond("look for name", |_| labelled(FILE, RUN));
    });

    assert_eq!(smoke.result, Err(Failure::Deadline(step)));
    let engine = smoke.engine.0.borrow();
    let names = clean_names();
    let end = names.iter().position(|name| *name == step).unwrap();
    let mut expected = diagnostics_before(&names, end);
    expected.extend(diagnostics_of(FILE));
    assert_eq!(diagnosed(&engine), expected);
    assert_eq!(engine.removals()[0], rm_with_volumes(FILE));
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
        |_, _| (),
    );

    let unread = no_revision(&git, "it gives no commit".to_owned());
    assert_eq!(smoke.result, Err(unread));
    assert_eq!(smoke.names(), ["engine version"]);
    smoke.gone();
}

#[test]
fn record_lost_before_the_clean_up_is_diagnosed_and_one_lost_in_it_is_not() {
    let clean = Smoke::run("clock", |_| {});
    let (before, _) = clean.log.split_once("step remove container\n").unwrap();
    let readings = before.matches(NOW).count();
    assert_eq!(clean.result, Ok(()));
    let names = clean.names();
    clean.gone();
    for (ended, diagnosed) in [(0, 5), (readings - 1, 5), (readings, 0)] {
        let smoke = Smoke::run_while(
            &format!("clock-{ended}"),
            |_, host, _| host.stall_after("time", ended),
            |_, _| (),
        );

        // Once, whenever it was lost.
        assert_eq!(smoke.result, Err(Failure::Deadline("time")));
        assert_eq!(smoke.asked("container's state"), diagnosed);
        assert_eq!(smoke.removals(), removals_before(&names, names.len()));
        smoke.gone();
    }
}

/// What a run must return whose step `step` ended it with `failure`: a
/// commit cut short, or one whose answer is not the run's own image, leaves
/// an image that cannot be found.
fn reported(step: &str, failure: Failure) -> Failure {
    if step == "commit image" {
        both(failure, Failure::CleanUp(vec![Failure::ImageLost]))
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
    // `runtime::tests` ends a real process that hangs, one that keeps its
    // output open and one that closes it and stays; here the time ends at
    // each step.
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
fn r25_failed_pause_between_two_tries_ends_the_run_and_everything_is_removed() {
    for (step, pause) in [
        ("version of ptserver", "wait for ptserver"),
        ("version of vlserver", "wait for vlserver"),
        ("ptserver's coordinator", "wait for ptserver's coordinator"),
        ("vlserver's coordinator", "wait for vlserver's coordinator"),
        ("version of fileserver", "wait for fileserver"),
        ("version of volserver", "wait for volserver"),
        ("fileserver's registration", "wait for the registration"),
    ] {
        let mut stopped = Vec::new();
        let smoke = Smoke::run(&format!("r25-{pause}"), |engine| {
            engine.replace(step, failed(1, b"no answer\n"));
            stopped.push(engine.script_failure(pause, "container is not running"));
        });

        assert_eq!(smoke.result, Err(stopped.remove(0)));
        assert_eq!(smoke.asked(step), 1);
        smoke.stopped_at(pause);
        smoke.cleaned_up(step);
    }
}

#[test]
fn r25_failed_removal_is_reported_beside_the_first_failure() {
    let mut busy = Vec::new();
    let smoke = Smoke::run("r25-removal", |engine| {
        engine.stall("create volume");
        busy.push(engine.script_failure("remove container", "device busy"));
        // An error in the diagnostics hides neither.
        engine.script("container's state", failed(1, b"no state\n"));
        engine.stall("servers' logs");
    });

    let deadline = Failure::Deadline("create volume");
    assert_eq!(smoke.result, Err(both(deadline, Failure::CleanUp(busy))));
    let state = r#"container's state
  docker "inspect" "-f" "{{.State.Status}} {{.State.ExitCode}}" ""#;
    let logs = "servers' logs\n  docker \"exec\" \"";
    let script = format!(r#"" "timeout" "-k" "5" "20" "sh" "-c" {LOGS:?}"#);
    let running = "exit 0\n  output:\n  | running 0\n  error output: empty";
    let refused = "exit 1\n  output: empty\n  error output:\n  | no state";
    let late = "the time limit expired at step servers' logs";
    let started = "exit 0\n  output:\n  | at most the last 16 KiB of \
        /var/log/openafs/BosLog:\n  | started\n  | \n  error output: empty";
    let expected = [
        (state, BUILDER, "\"", refused),
        (state, CHECK, "\"", running),
        (state, DATABASE, "\"", running),
        (logs, DATABASE, &script, late),
        (state, FILE, "\"", running),
        (logs, FILE, &script, started),
        (state, CLIENT, "\"", running),
    ]
    .map(|(step, id, rest, result)| format!("step {step}{id}{rest}\n  {NOW} to {NOW}: {result}\n"));
    let before = "\nstopped, before the clean-up: the time limit expired at step create volume\n";
    let (_, shown) = smoke.log.split_once(before).unwrap();
    let (shown, _) = shown.split_once("step remove container\n").unwrap();
    assert_eq!(shown, expected.concat());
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
    for step in ["remove container", "remove network", "remove image"] {
        let mut busy = Vec::new();
        let smoke = Smoke::run(&format!("r34-{step}"), |engine| {
            busy.push(engine.script_failure(step, "busy"));
        });
        assert_eq!(smoke.result, Err(Failure::CleanUp(busy)));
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

#[test]
fn r34_run_directory_that_cannot_be_removed_fails_a_run_whose_answers_were_right() {
    let blocked = RefCell::new(PathBuf::new());
    let smoke = Smoke::run_while(
        "r34-directory",
        |_, _, _| {},
        |_, dir| {
            if dir.is_dir() {
                super::put_a_file_in_place_of(dir);
                *blocked.borrow_mut() = dir.to_path_buf();
            }
        },
    );

    let dir = blocked.into_inner();
    let kept = Failure::Io {
        operation: "remove the run directory",
        path: dir.clone(),
        error: fs::remove_dir_all(&dir).unwrap_err().to_string(),
    };
    assert_eq!(smoke.result, Err(kept));
    assert_eq!(smoke.asked("container's state"), 0);
    assert_eq!(smoke.removals().len(), 7);
    fs::remove_file(&dir).unwrap();
    smoke.gone();
}
