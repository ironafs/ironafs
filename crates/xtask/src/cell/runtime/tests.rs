// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests for refusing another container engine, isolating the engine from
//! the host's registry credentials, ending it at its deadline, and
//! reporting a failed step; and the `FakeRun`
//! double and the helpers the other cell modules' tests share.

use std::cell::RefCell;
use std::collections::{BTreeMap, VecDeque};
use std::ffi::{OsStr, OsString};
use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::Duration;

#[cfg(unix)]
use super::collect;
use super::{
    Countdown, EngineRun, OUTPUT_LIMIT, Ran, Run, Step, TICK, after_kill, check_engine,
    checked_output, engine_client, next_wait, read_capped, require_success, run_bytes, run_step,
    with_input, within_limit,
};
use crate::cell::Failure;
use crate::cell::definition::{Definition, parse};
use crate::cell::machine::tests::ENTERING;
#[cfg(all(unix, target_pointer_width = "64"))]
use crate::cell::record::HostRun;
use crate::cell::state::{Object, RunDir, State};
use crate::files::tests::Faults;

/// A [`Run`] that records every step and replays scripted results by step
/// name, in order. A step with no scripted result left is answered by its
/// [responder](FakeRun::respond), if it has one; otherwise it succeeds
/// with no output, unless the fake is [strict](FakeRun::strict). It can
/// also read a file when a named step first runs ([`FakeRun::read_at`]).
#[derive(Debug, Default)]
pub(in crate::cell) struct FakeRun {
    pub(in crate::cell) steps: Vec<Step>,
    /// Each time limit started ([`Run::allow`]), with how many steps had
    /// run before it.
    pub(in crate::cell) limits: Vec<(usize, Duration)>,
    /// The steps at which the time limit ends, each with how many of its
    /// name end before that ([`FakeRun::stall_after`]).
    stalled: BTreeMap<&'static str, usize>,
    scripted: BTreeMap<&'static str, VecDeque<Ran>>,
    responders: BTreeMap<&'static str, fn(&Step) -> Ran>,
    strict: bool,
    reads: BTreeMap<&'static str, PathBuf>,
    read: BTreeMap<&'static str, Option<Vec<u8>>>,
}

impl FakeRun {
    /// A fake in which every step must be scripted: an unscripted step
    /// fails the test, so no step's default success can hide a missing
    /// expectation.
    pub(in crate::cell) fn strict() -> Self {
        Self {
            strict: true,
            ..Self::default()
        }
    }

    /// Queues `ran` as the result of the next step called `name`.
    pub(in crate::cell) fn script(&mut self, name: &'static str, ran: Ran) {
        self.scripted.entry(name).or_default().push_back(ran);
    }

    /// Answers every step called `name` that has no scripted result with
    /// what `respond` makes of the step, such as of its input.
    pub(in crate::cell) fn respond(&mut self, name: &'static str, respond: fn(&Step) -> Ran) {
        self.responders.insert(name, respond);
    }

    /// Queues a successful result with no output for the next step of each
    /// of `names`.
    pub(in crate::cell) fn script_ok(&mut self, names: &[&'static str]) {
        for name in names {
            self.script(name, ok(b""));
        }
    }

    /// Queues, for the next step called `name`, exit code 1 with `detail` as
    /// its error output, and returns the failure that makes.
    pub(in crate::cell) fn script_failure(&mut self, name: &'static str, detail: &str) -> Failure {
        self.script(name, failed(1, format!("{detail}\n").as_bytes()));
        Failure::Step {
            name,
            code: Some(1),
            detail: detail.to_owned(),
        }
    }

    /// Has the time limit end at the next step called `name`, as a hanging
    /// engine makes it.
    pub(in crate::cell) fn stall(&mut self, name: &'static str) {
        self.stall_after(name, 0);
    }

    /// [`FakeRun::stall`], once `ended` steps called `name` have ended.
    pub(in crate::cell) fn stall_after(&mut self, name: &'static str, ended: usize) {
        self.stalled.insert(name, ended);
    }

    /// Queues `ran` as the result of the next step called `name`, in place
    /// of what is scripted for it.
    #[track_caller]
    pub(in crate::cell) fn replace(&mut self, name: &'static str, ran: Ran) {
        let queue = self.scripted.get_mut(name).unwrap();
        *queue.front_mut().unwrap() = ran;
    }

    /// Forgets what is scripted for the steps called `name`.
    pub(in crate::cell) fn drop_scripted(&mut self, name: &str) {
        self.scripted.remove(name);
    }

    /// The names of the steps run, in order.
    pub(in crate::cell) fn names(&self) -> Vec<&'static str> {
        names(&self.steps)
    }

    /// How many steps called `name` ran.
    pub(in crate::cell) fn asked(&self, name: &str) -> usize {
        self.steps.iter().filter(|step| step.name == name).count()
    }

    /// The first step called `name` that ran.
    #[track_caller]
    pub(in crate::cell) fn step(&self, name: &str) -> &Step {
        self.steps.iter().find(|step| step.name == name).unwrap()
    }

    /// Reads `path` when the first step called `name` runs, before the
    /// step's result is answered; [`FakeRun::read`] returns what was read.
    pub(in crate::cell) fn read_at(&mut self, name: &'static str, path: PathBuf) {
        self.reads.insert(name, path);
    }

    /// The bytes read for the step `name` ([`FakeRun::read_at`]), or
    /// `None` if the file was missing then.
    ///
    /// # Panics
    ///
    /// If no step called `name` ran.
    #[track_caller]
    pub(in crate::cell) fn read(&self, name: &str) -> Option<Vec<u8>> {
        self.read
            .get(name)
            .unwrap_or_else(|| panic!("no step {name} ran"))
            .clone()
    }

    /// The arguments of each teardown step that ran, in order: the steps
    /// [`TEARDOWN_STEPS`] names.
    pub(in crate::cell) fn removals(&self) -> Vec<Vec<OsString>> {
        args(
            self.steps
                .iter()
                .filter(|step| TEARDOWN_STEPS.contains(&step.name)),
        )
    }

    /// The names of scripted results no step has taken yet.
    pub(in crate::cell) fn unused(&self) -> Vec<&'static str> {
        self.scripted
            .iter()
            .flat_map(|(name, queue)| queue.iter().map(|_| *name))
            .collect()
    }
}

impl Run for FakeRun {
    fn run(&mut self, step: &Step) -> Result<Ran, Failure> {
        if let Some(path) = self.reads.get(step.name)
            && !self.read.contains_key(step.name)
        {
            self.read.insert(step.name, fs::read(path).ok());
        }
        self.steps.push(step.clone());
        match self.stalled.get_mut(step.name) {
            Some(0) => {
                self.stalled.remove(step.name);
                return Err(Failure::Deadline(step.name));
            }
            Some(before) => *before -= 1,
            None => {}
        }
        let scripted = self
            .scripted
            .get_mut(step.name)
            .and_then(VecDeque::pop_front);
        let answered =
            scripted.or_else(|| self.responders.get(step.name).map(|respond| respond(step)));
        match answered {
            Some(ran) => scripted_within_limit(step, ran),
            None if self.strict => panic!("unscripted step {}: {:?}", step.name, step.args),
            None => Ok(ok(b"")),
        }
    }

    fn allow(&mut self, limit: Duration) {
        self.limits.push((self.steps.len(), limit));
    }
}

/// The names of the steps teardown runs, one per kind of object it
/// removes.
const TEARDOWN_STEPS: [&str; 3] = ["remove container", "remove network", "remove image"];

/// The names of `steps`, in order.
pub(in crate::cell) fn names(steps: &[Step]) -> Vec<&'static str> {
    steps.iter().map(|step| step.name).collect()
}

/// The arguments of each of `steps`, in order.
pub(in crate::cell) fn args<'a>(steps: impl IntoIterator<Item = &'a Step>) -> Vec<Vec<OsString>> {
    steps.into_iter().map(|step| step.args.clone()).collect()
}

/// Scripts the teardown of two builders and the two base images pulled for
/// them.
pub(in crate::cell) fn script_full_teardown(run: &mut FakeRun) {
    run.script_ok(&[
        "remove container",
        "remove container",
        "remove image",
        "remove image",
    ]);
}

/// `args` as a step's arguments.
pub(in crate::cell) fn os(args: &[&str]) -> Vec<OsString> {
    args.iter().map(OsString::from).collect()
}

/// The arguments with which `command` runs in `container`, where `timeout`
/// signals it to end after 20 seconds and kills it if it still runs 5
/// seconds later.
pub(in crate::cell) fn within(container: &str, command: &[&str]) -> Vec<OsString> {
    let limited = ["exec", container, "timeout", "-k", "5", "20"];
    os(&[&limited, command].concat())
}

/// A [`FakeRun`] a test can still read after handing it to code that
/// consumes its engine.
#[derive(Clone, Debug, Default)]
pub(in crate::cell) struct SharedRun(pub(in crate::cell) Rc<RefCell<FakeRun>>);

impl Run for SharedRun {
    fn run(&mut self, step: &Step) -> Result<Ran, Failure> {
        self.0.borrow_mut().run(step)
    }

    fn allow(&mut self, limit: Duration) {
        self.0.borrow_mut().allow(limit);
    }
}

/// Refuses a scripted result whose output on either stream is longer than
/// the step's limit, as the real engine does ([`Run::run`]): each scripted
/// stream, and nothing else, is read with [`read_capped`] at the step's
/// limit and judged by [`within_limit`], as the engine runner's are.
fn scripted_within_limit(step: &Step, ran: Ran) -> Result<Ran, Failure> {
    for stream in [&ran.stdout, &ran.stderr] {
        let read = read_capped(Some(stream.as_slice()), step.limit, || {})
            .expect("reading scripted bytes cannot fail");
        within_limit(step, read)?;
    }
    Ok(ran)
}

/// A successful result with `stdout`.
pub(in crate::cell) fn ok(stdout: &[u8]) -> Ran {
    Ran {
        success: true,
        code: Some(0),
        stdout: stdout.to_vec(),
        stderr: Vec::new(),
    }
}

/// The engine's answer for an image it does not hold.
pub(in crate::cell) fn no_such_image() -> Ran {
    failed(1, b"Error response from daemon: No such image\n")
}

/// A failed result with exit code `code` and `stderr`.
pub(in crate::cell) fn failed(code: i32, stderr: &[u8]) -> Ran {
    Ran {
        success: false,
        code: Some(code),
        stdout: Vec::new(),
        stderr: stderr.to_vec(),
    }
}

/// What a run returns that ended with `failure` and whose clean-up then
/// failed with `teardown`, written out here rather than made with the
/// function under test.
pub(in crate::cell) fn both(failure: Failure, teardown: Failure) -> Failure {
    Failure::AndTeardown {
        failure: Box::new(failure),
        teardown: Box::new(teardown),
    }
}

/// The committed pin file's text, the one compile-time read of it the
/// cell's tests share.
pub(in crate::cell) fn committed() -> String {
    include_str!("../../../cell/pins.txt").to_owned()
}

/// The committed pin file's entries with only the required packages, the
/// ones the index, print-URIs and dpkg-query fixtures list
/// (`short_pins_are_the_committed_pins_with_fewer_packages`).
pub(in crate::cell) fn short_pins() -> String {
    include_str!("../../../tests/fixtures/cell/pins-short.txt").to_owned()
}

/// The committed pin file, parsed.
pub(in crate::cell) fn committed_definition() -> Definition {
    parse(&committed()).unwrap()
}

/// `text` without the lines starting with `prefix`.
pub(in crate::cell) fn without_lines(text: &str, prefix: &str) -> String {
    text.lines()
        .filter(|line| !line.starts_with(prefix))
        .fold(String::new(), |kept, line| kept + line + "\n")
}

/// A run directory `r1` under `target`, marked the latest run as `cell pin`
/// marks its own.
pub(in crate::cell) fn marked_dir(target: &Path) -> RunDir {
    let dir = RunDir::create(target, "r1".to_owned()).unwrap();
    dir.mark_latest().unwrap();
    dir
}

/// Makes the directory for keys in the run directory `dir`.
pub(in crate::cell) fn add_keys(dir: &RunDir) {
    fs::create_dir(dir.root.join("keys")).unwrap();
}

/// Writes a key file into the directory for keys in the run directory `dir`.
pub(in crate::cell) fn add_key_file(dir: &RunDir) {
    fs::write(dir.root.join("keys").join("rxkad.keytab"), b"key").unwrap();
}

/// The record in `dir` of the container `container` and the pulled image
/// `image`, made through `faults` as its first two writes.
pub(in crate::cell) fn prior_state(
    dir: &RunDir,
    faults: &Faults,
    container: &str,
    image: &str,
) -> State<Faults> {
    let mut state = State::with_staging(faults.clone());
    state
        .record(dir, Object::Container(container.to_owned()))
        .unwrap();
    state.record(dir, Object::Pulled(image.to_owned())).unwrap();
    state
}

/// [`marked_dir`] under a fresh target directory for one test: the scratch
/// directory is `cell-<subject>-<name>`, so each test module's runs keep
/// their own. The target directory is returned first.
pub(in crate::cell) fn run_dir(subject: &str, name: &str) -> (PathBuf, RunDir) {
    let target = crate::fixture::test_dir(&format!("cell-{subject}-{name}")).unwrap();
    let dir = marked_dir(&target);
    (target, dir)
}

#[test]
fn fake_run_replays_scripted_results_in_order() {
    let mut run = FakeRun::strict();
    run.script("pull", ok(b"first"));
    run.script("pull", failed(1, b"second"));

    assert_eq!(run.unused(), ["pull", "pull"]);
    assert_eq!(run.run(&Step::new("pull", ["pull"])), Ok(ok(b"first")));
    assert_eq!(
        run.run(&Step::new("pull", ["pull"])),
        Ok(failed(1, b"second"))
    );
    assert_eq!(run.unused(), Vec::<&str>::new());
}

#[test]
#[should_panic(expected = "unscripted step pull")]
fn strict_fake_run_refuses_an_unscripted_step() {
    let mut run = FakeRun::strict();
    run.script("pull", ok(b""));
    let _ = run.run(&Step::new("pull", ["pull"]));

    let _ = run.run(&Step::new("pull", ["pull"]));
}

#[test]
fn fake_run_responds_once_the_script_is_used() {
    let mut run = FakeRun::strict();
    run.script("hash", ok(b"scripted"));
    run.respond("hash", |step| ok(step.stdin.as_deref().unwrap_or_default()));
    let step = Step {
        stdin: Some(b"input".to_vec()),
        ..Step::new("hash", ["exec"])
    };

    assert_eq!(run.run(&step), Ok(ok(b"scripted")));
    assert_eq!(run.run(&step), Ok(ok(b"input")));
}

#[test]
fn lenient_fake_run_lets_an_unscripted_step_succeed() {
    assert_eq!(
        FakeRun::default().run(&Step::new("pull", ["pull"])),
        Ok(ok(b""))
    );
}

#[test]
fn check_engine_docker_absent_reports_not_found() {
    assert_eq!(
        check_engine(|_| false, |name| name == "podman"),
        Err(Failure::EngineNotFound("docker on PATH"))
    );
    assert_eq!(check_engine(|_| false, |name| name == "docker"), Ok(()));
}

/// The variables that check 4 of the test cell specification lists.
pub(in crate::cell) const SPECIFIED_VARIABLES: [&str; 6] = [
    "DOCKER_HOST",
    "DOCKER_CONTEXT",
    "DOCKER_CONFIG",
    "DOCKER_TLS_VERIFY",
    "DOCKER_CERT_PATH",
    "IRONAFS_CELL_ENGINE",
];

/// For the refusals that come before the engine is looked for.
pub(in crate::cell) fn never_looked_for(_: &str) -> bool {
    panic!("looked for an engine")
}

#[test]
fn check_engine_names_every_variable_set() {
    assert_eq!(
        check_engine(|_| true, never_looked_for),
        Err(Failure::EngineVariables(SPECIFIED_VARIABLES.to_vec()))
    );
}

#[test]
fn engine_command_sets_empty_docker_config() {
    let dir = crate::fixture::test_dir("cell-engine").unwrap();

    let engine = EngineRun::new(&ENTERING, &dir, LONG).unwrap();
    let step = Step::new("version", ["version"]);
    let command = engine.command(&step);

    let envs: BTreeMap<&OsStr, Option<&OsStr>> = command.get_envs().collect();
    let config = dir.join("engine").join("docker-config");
    let auth = dir.join("engine").join("registry-auth.json");
    assert_eq!(command.get_program(), "docker");
    assert_eq!(
        command.get_args().collect::<Vec<_>>(),
        [OsStr::new("version")]
    );
    assert_eq!(
        envs.get(OsStr::new("DOCKER_CONFIG")),
        Some(&Some(config.as_os_str()))
    );
    assert_eq!(
        envs.get(OsStr::new("REGISTRY_AUTH_FILE")),
        Some(&Some(auth.as_os_str()))
    );
    assert_eq!(envs.get(OsStr::new("DOCKER_AUTH_CONFIG")), Some(&None));
    assert_eq!(fs::read_dir(&config).unwrap().count(), 0);
    assert_eq!(fs::read(&auth).unwrap(), b"{}");
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn require_success_passes_a_successful_step() {
    let step = Step::new("pull", ["pull"]);

    assert_eq!(require_success(&step, &ok(b"")), Ok(()));
}

#[test]
fn require_success_secret_step_withholds_output() {
    let step = Step {
        secret: true,
        ..Step::new("ktadd", ["exec"])
    };

    assert_eq!(
        require_success(&step, &failed(1, b"KEY=abcd\n")),
        Err(Failure::Step {
            name: "ktadd",
            code: Some(1),
            detail: "(output withheld: secret step)".to_owned(),
        })
    );
}

#[test]
fn require_success_public_step_keeps_last_20_lines_and_says_so() {
    let lines = |from: usize, to: usize| {
        let lines: Vec<String> = (from..=to).map(|line| format!("line {line}")).collect();
        lines.join("\n")
    };
    let step = Step::new("apt-get update", ["exec"]);
    for (printed, detail) in [
        (20, lines(1, 20)),
        (25, format!("(the last 20 of 25 lines)\n{}", lines(6, 25))),
    ] {
        for end in ["", "\n"] {
            let stderr = lines(1, printed) + end;
            assert_eq!(
                require_success(&step, &failed(100, stderr.as_bytes())),
                Err(Failure::Step {
                    name: "apt-get update",
                    code: Some(100),
                    detail: detail.clone(),
                }),
                "{printed} lines ending {end:?}"
            );
        }
    }
}

#[test]
fn step_new_takes_its_arguments_in_order() {
    let step = Step::new("run", ["run", "--rm"]);

    assert_eq!(step.args, [OsString::from("run"), OsString::from("--rm")]);
    assert_eq!(step.stdin, None);
    assert!(!step.secret);
}

#[test]
fn failed_input_write_keeps_the_childs_status_and_output() {
    let ran = Ran {
        stdout: b"partial\n".to_vec(),
        ..failed(1, b"Error: container c is not running\n")
    };

    assert_eq!(
        with_input(ran, Err("Broken pipe".to_owned())),
        Ran {
            success: false,
            code: Some(1),
            stdout: b"partial\n".to_vec(),
            stderr: b"Error: container c is not running\n\
                      write the step's input: Broken pipe\n"
                .to_vec(),
        }
    );
}

#[test]
fn failed_input_write_fails_a_step_that_exited_zero() {
    assert_eq!(
        with_input(ok(b"done\n"), Err("Broken pipe".to_owned())),
        Ran {
            success: false,
            code: Some(0),
            stdout: b"done\n".to_vec(),
            stderr: b"write the step's input: Broken pipe\n".to_vec(),
        }
    );
}

#[test]
fn written_input_leaves_the_result_unchanged() {
    assert_eq!(with_input(ok(b"done\n"), Ok(())), ok(b"done\n"));
}

#[test]
fn run_bytes_returns_the_output_as_printed() {
    let mut run = FakeRun::strict();
    run.script("read", ok(b"\xff\xfe not text\n"));

    assert_eq!(
        run_bytes(&mut run, &Step::new("read", ["exec"])),
        Ok(b"\xff\xfe not text\n".to_vec())
    );
}

#[test]
fn run_step_is_run_bytes_read_as_text() {
    let mut run = FakeRun::strict();
    run.script("read", ok(b"line\n"));
    run.script("read", failed(2, b"E: broken\n"));
    let step = Step::new("read", ["exec"]);

    assert_eq!(run_step(&mut run, &step), Ok("line\n".to_owned()));
    assert_eq!(
        run_step(&mut run, &step),
        Err(Failure::Step {
            name: "read",
            code: Some(2),
            detail: "E: broken".to_owned(),
        })
    );
}

#[test]
fn checked_output_refuses_error_output_with_a_zero_exit() {
    let mut run = FakeRun::strict();
    run.script(
        "probe",
        Ran {
            stderr: b"W: first\nsecond\n".to_vec(),
            ..ok(b"Dir \"/\";\n")
        },
    );

    assert_eq!(
        checked_output(&mut run, &Step::new("probe", ["exec"])),
        Err(Failure::Stderr {
            step: "probe",
            line: "W: first".to_owned(),
        })
    );
}

#[test]
fn checked_output_secret_step_withholds_its_error_output() {
    let mut run = FakeRun::strict();
    run.script(
        "ktadd",
        Ran {
            stderr: b"KEY=abcd\n".to_vec(),
            ..ok(b"")
        },
    );
    let step = Step {
        secret: true,
        ..Step::new("ktadd", ["exec"])
    };

    assert_eq!(
        checked_output(&mut run, &step),
        Err(Failure::Stderr {
            step: "ktadd",
            line: "(output withheld: secret step)".to_owned(),
        })
    );
}

#[test]
fn output_over_the_step_limit_is_refused() {
    let step = Step {
        limit: 4,
        ..Step::new("read", ["exec"])
    };
    for ran in [
        ok(b"12345"),
        Ran {
            stderr: b"12345".to_vec(),
            ..ok(b"")
        },
    ] {
        let mut run = FakeRun::strict();
        run.script("read", ran);

        assert_eq!(
            run.run(&step),
            Err(Failure::OutputLimit {
                step: "read",
                limit: 4
            })
        );
    }
    let mut run = FakeRun::strict();
    run.script("read", ok(b"1234"));
    assert_eq!(run.run(&step), Ok(ok(b"1234")));
}

/// A time limit no step here reaches.
const LONG: Duration = Duration::from_secs(600);

/// Runs `script` under the host's `sh` as a started engine would be, and
/// collects it for a step whose output limit is 16 bytes.
#[cfg(unix)]
fn collect_sh(script: &str) -> Result<Ran, Failure> {
    let stdin = std::process::Stdio::null();
    collect_sh_within(|| Countdown::new(LONG).unwrap(), script, stdin)
}

/// [`collect_sh`] until the countdown is over that `start` returns once the
/// script's process runs, with `stdin` as the script's input.
#[cfg(unix)]
fn collect_sh_within(
    start: impl FnOnce() -> Countdown,
    script: &str,
    stdin: std::process::Stdio,
) -> Result<Ran, Failure> {
    let child = crate::Command::new("sh")
        .args(["-c", script])
        .stdin(stdin)
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let step = Step {
        limit: 16,
        ..Step::new("print", ["exec"])
    };
    collect(child, &engine_client(), &step, &start())
}

#[cfg(unix)]
#[test]
fn collect_output_over_the_limit_on_either_stream_is_refused() {
    for script in ["printf '%040d' 0", "printf '%040d' 0 >&2"] {
        assert_eq!(
            collect_sh(script),
            Err(Failure::OutputLimit {
                step: "print",
                limit: 16
            }),
            "{script}"
        );
    }
}

#[cfg(unix)]
#[test]
fn collect_output_up_to_the_limit_on_both_streams_is_kept() {
    assert_eq!(
        collect_sh("printf '%016d' 1; printf '%016d' 2 >&2"),
        Ok(Ran {
            success: true,
            code: Some(0),
            stdout: b"0000000000000001".to_vec(),
            stderr: b"0000000000000002".to_vec(),
        })
    );
}

/// A time limit a step that hangs reaches soon. No test needs a step to
/// end before it.
#[cfg(unix)]
const SHORT: Duration = Duration::from_millis(100);

/// Requires the process that runs `script`, which writes an empty line to
/// its input, a socket, and then reads it to the end, to be ended at a
/// deadline that starts to run only once that line is there.
#[cfg(unix)]
#[track_caller]
fn ended_at_the_deadline(script: &str) {
    let start = |held: &mut std::os::unix::net::UnixStream| {
        std::io::Read::read_exact(held, &mut [0]).unwrap();
        Countdown::new(SHORT).unwrap()
    };
    ended_with(&Failure::Deadline("print"), start, script);
}

/// Requires the step that runs `script`, which reads its input to the end,
/// to fail with `expected` under the countdown that `start` returns, given
/// the other end of that input, and its process to be ended.
#[cfg(unix)]
#[track_caller]
fn ended_with(
    expected: &Failure,
    start: impl FnOnce(&mut std::os::unix::net::UnixStream) -> Countdown,
    script: &str,
) {
    // The process reads until `held` is closed, which it is not while the
    // process is waited for.
    let (mut held, input) = std::os::unix::net::UnixStream::pair().unwrap();
    let input = std::os::fd::OwnedFd::from(input);

    let result = collect_sh_within(|| start(&mut held), script, input.into());

    assert_eq!(result.as_ref(), Err(expected));
    // Only the process holds the other end: this read ends once the
    // process is gone, and never if it was left running.
    assert_eq!(std::io::Read::read(&mut held, &mut [0]).unwrap(), 0);
}

#[cfg(unix)]
#[test]
fn collect_hanging_engine_is_ended_at_the_deadline() {
    ended_at_the_deadline("echo >&0; exec cat");
}

#[cfg(unix)]
#[test]
fn collect_stops_waiting_for_a_process_that_keeps_the_output_open() {
    // The shell ends at once. What it leaves holds both streams until the
    // test ends its input.
    let (input, hold) = std::io::pipe().unwrap();
    let script = "exec 3<&0; read line <&3 & exit 0";
    let result = collect_sh_within(|| Countdown::new(SHORT).unwrap(), script, input.into());

    assert_eq!(result, Err(Failure::Deadline("print")));
    drop(hold);
}

#[cfg(unix)]
#[test]
fn collect_process_that_closed_its_output_and_stays_is_ended_at_the_deadline() {
    // Both streams are closed before the time starts to run, so it is spent
    // in the wait for the process, unless this test itself stalls before that.
    ended_at_the_deadline("exec >&- 2>&-; echo >&0; read line");
}

#[cfg(unix)]
#[test]
fn collect_waits_no_further_for_an_open_pipe_once_its_time_is_over() {
    // Only the error stream stays open, and it would end by itself.
    let result = collect_sh_within(
        || Countdown::new(Duration::ZERO).unwrap(),
        "exec sleep 5 >&-",
        std::process::Stdio::null(),
    );

    assert_eq!(result, Err(Failure::Deadline("print")));
}

#[test]
fn next_wait_is_nothing_once_the_time_is_over() {
    let wait = |limit| next_wait(&Countdown::new(limit).unwrap());
    assert_eq!(wait(LONG), TICK);
    assert_eq!(wait(Duration::ZERO), Duration::ZERO);
}

/// Runs the test `name` alone, in a process of its own that `configure`
/// sets up, and requires it to have run and passed.
#[track_caller]
pub(in crate::cell) fn passes_alone(name: &str, configure: impl FnOnce(&mut crate::Command)) {
    let mut child = crate::Command::new(std::env::current_exe().unwrap());
    child.args(["--exact", name]);
    configure(&mut child);
    let ran = child.output().unwrap();

    let shown = String::from_utf8_lossy(&ran.stdout);
    assert!(ran.status.success(), "{shown}");
    assert!(shown.contains("1 passed"), "{shown}");
}

/// The test runs itself again as a process of its own, in which no thread
/// can start: each would need a stack larger than the address space of a
/// process.
#[cfg(all(unix, target_pointer_width = "64"))]
#[test]
fn refused_thread_fails_the_step_and_ends_its_process() {
    const CHILD: &str = "IRONAFS_CELL_TEST_NO_THREADS";
    if std::env::var_os(CHILD).is_none() {
        let name = "cell::runtime::tests::refused_thread_fails_the_step_and_ends_its_process";
        passes_alone(name, |child| {
            child
                .arg("--test-threads=1")
                .env(CHILD, "1")
                .env("RUST_MIN_STACK", (1_u64 << 60).to_string());
        });
        return;
    }

    let refused = std::thread::Builder::new().spawn(|| ()).unwrap_err();
    // No step runs without its limit: the engine is not looked for.
    let dir = crate::fixture::test_dir("cell-no-threads").unwrap();
    let mut engine = EngineRun::new(&ENTERING, &dir, LONG).unwrap();
    for _ in 0..2 {
        let no_limit = Failure::Io {
            operation: "start the steps' time limit",
            path: "docker".into(),
            error: refused.to_string(),
        };
        let step = Step::new("start builder", ["--version"]);
        assert_eq!(engine.run(&step), Err(no_limit));
        engine.allow(LONG);
    }
    fs::remove_dir_all(&dir).unwrap();

    let unread = |operation, path: &str| Failure::Io {
        operation,
        path: path.into(),
        error: format!("a thread for one of its pipes did not start: {refused}"),
    };
    let engine = unread("read the container engine's output", "docker");
    ended_with(&engine, |_| Countdown::never(), "exec cat");
    // A tool of the host's gets as far: it needs no thread for a limit.
    let host = unread("read the host tool's output", "printf");
    let step = Step::new("tool", ["printf", "1"]);
    assert_eq!(HostRun.run(&step), Err(host));
}

#[test]
fn after_kill_reports_a_client_that_is_not_shown_to_have_ended() {
    let error = || std::io::Error::other("denied");
    let ended = || Ok(Some(std::process::ExitStatus::default()));
    let original = || Failure::Deadline("start builder");
    let both = "the time limit expired at step start builder\nthis also failed: end the \
                engine client, which may still run, at docker: denied";
    for seen in [Ok(None), Err(std::io::Error::other("unknown"))] {
        let failure = after_kill(original(), &engine_client(), Err(error()), &seen);
        assert!(
            matches!(&failure, Failure::AndTeardown { failure, .. } if **failure == original())
        );
        assert_eq!(failure.to_string(), both);
    }
    assert_eq!(
        after_kill(original(), &engine_client(), Err(error()), &ended()),
        original()
    );
    for seen in [Ok(None), ended()] {
        assert_eq!(
            after_kill(original(), &engine_client(), Ok(()), &seen),
            original()
        );
    }
}

#[test]
fn engine_run_starts_no_step_once_its_time_is_over() {
    let dir = crate::fixture::test_dir("cell-engine-over").unwrap();
    let mut engine = EngineRun::new(&ENTERING, &dir, Duration::ZERO).unwrap();
    let step = Step::new("start builder", ["--version"]);

    // No engine is looked for: a missing one would be reported.
    let over = |engine: &EngineRun| engine.countdown.as_ref().unwrap().over();
    assert!(over(&engine));
    assert_eq!(engine.run(&step), Err(Failure::Deadline("start builder")));
    engine.allow(LONG);
    assert!(!over(&engine));
    engine.allow(Duration::ZERO);
    assert!(over(&engine));
    assert_eq!(engine.run(&step), Err(Failure::Deadline("start builder")));
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn step_new_has_the_default_output_limit() {
    assert_eq!(Step::new("run", ["run"]).limit, OUTPUT_LIMIT);
}

/// A reader that never ends, as a hostile step's output.
struct Endless;

impl std::io::Read for Endless {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        buf.fill(b'x');
        Ok(buf.len())
    }
}

#[test]
fn read_capped_stops_an_endless_stream_past_the_limit() {
    let stopped = std::cell::Cell::new(false);

    let read = read_capped(Some(Endless), 1000, || stopped.set(true)).unwrap();

    assert_eq!(read, None);
    assert!(stopped.get());
}

#[test]
fn read_capped_keeps_output_up_to_the_limit() {
    let stopped = std::cell::Cell::new(false);

    let read = read_capped(Some(&b"0123456789"[..]), 10, || stopped.set(true)).unwrap();

    assert_eq!(read, Some(b"0123456789".to_vec()));
    assert!(!stopped.get());
    assert_eq!(
        read_capped(None::<&[u8]>, 10, || {}).unwrap(),
        Some(Vec::new())
    );
}

#[test]
fn fake_run_reads_a_file_when_a_named_step_first_runs() {
    let (target, dir) = run_dir("runtime", "read-at");
    let path = dir.root.join("seen.txt");
    let mut run = FakeRun::default();
    run.read_at("first", path.clone());
    run.read_at("missing", dir.root.join("absent.txt"));
    fs::write(&path, b"before").unwrap();

    run.run(&Step::new("first", ["a"])).unwrap();
    fs::write(&path, b"after").unwrap();
    run.run(&Step::new("first", ["b"])).unwrap();
    run.run(&Step::new("missing", ["c"])).unwrap();

    assert_eq!(run.read("first"), Some(b"before".to_vec()));
    assert_eq!(run.read("missing"), None);
    fs::remove_dir_all(&target).unwrap();
}
