// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Root-only cases run separately in fixture-owned mount and PID namespaces.

use std::{
    ffi::{OsStr, OsString},
    fs::{self, File, OpenOptions},
    os::unix::{fs::PermissionsExt as _, process::ExitStatusExt as _},
    path::{Path, PathBuf},
    process::Output,
};

use ironafs_clock::SystemClock;
use ironafs_fuse::driver::serve_direct_blocking;
use ironafs_time::{AwakeInstant, BootDeadline, BootInstant, Clock as _};

use crate::mount::linux::{
    ChildIds, is_mounted, mount_and_wait, run_parent, serving_device, user_command,
};

use super::{
    BINDING, CapturedChild, Command, Core, Device, Duration, GID, Stdio, UID, bounded_output,
    bounded_output_while, env, io, serve_prepared, test_command, thread,
    validate_cut_off_diagnostic, verify_detached_before_end,
};

mod acceptance;
mod crossing;
mod cutoff;
mod idle;
mod lab;
mod lab_shutdown;
mod peers;
mod withdrawal;

const IDS: ChildIds = ChildIds { uid: UID, gid: GID };
const DIR: &str = "IRONAFS_MOUNT_TEST_DIR";
const OUTSIDE: &str = "IRONAFS_MOUNT_TEST_OUTSIDE";
const ACTION: &str = "IRONAFS_MOUNT_TEST_ACTION";
const CHILD_TEST: &str = "mount::tests::kernel::serving_case";

const WITNESS_WAIT: Duration = Duration::from_secs(10);
const MOUNT_WAIT: Duration = Duration::from_secs(20);
const INIT_WAIT: Duration = Duration::from_secs(60);
const REQUEST_WAIT: Duration = Duration::from_secs(50);
// One armed request, a fresh close interval, and two detach attempts.
const PARENT_WAIT: Duration = Duration::from_secs(85);

struct Fixture {
    mount: PathBuf,
    signals: PathBuf,
    outside: OsString,
}

/// A temporary bind held in the fixture's private mount namespace.
struct FixtureBind<'a> {
    fixture: &'a Fixture,
    target: &'a Path,
}

impl<'a> FixtureBind<'a> {
    #[track_caller]
    fn attach(fixture: &'a Fixture, source: &Path, target: &'a Path) -> Self {
        assert!(
            !is_mounted(target).unwrap(),
            "{target:?} is already mounted"
        );
        let bind = Self { fixture, target };
        let mut command = Command::new("/usr/bin/timeout");
        command
            .args([
                "--signal=KILL",
                "5s",
                "/usr/bin/mount",
                "--internal-only",
                "--bind",
                "--",
            ])
            .arg(source)
            .arg(target);
        let mut child = Some(fixture.spawn(&mut command, true, true));
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            retained_output(&mut child, WITNESS_WAIT)
        }));
        match result {
            Ok(output) => assert!(output.status.success(), "bind over {target:?}: {output:?}"),
            Err(failure) => {
                fixture.cleanup([child]);
                std::panic::resume_unwind(failure);
            }
        }
        bind
    }

    #[track_caller]
    fn unbind(&self) {
        if is_mounted(self.target).unwrap() {
            self.fixture.unmount_at(self.target, &["-l"]);
        }
    }
}

impl Drop for FixtureBind<'_> {
    fn drop(&mut self) {
        let result = std::panic::catch_unwind(|| self.unbind());
        if let Err(failure) = result
            && !thread::panicking()
        {
            std::panic::resume_unwind(failure);
        }
    }
}

fn trace(fixture: &Fixture, action: &str, kind: &str) -> String {
    fs::read_to_string(fixture.signals.join(format!("{action}-{kind}.log"))).unwrap()
}

impl Fixture {
    fn paths() -> Self {
        let root = PathBuf::from(env::var_os(DIR).expect("fixture directory"))
            .canonicalize()
            .unwrap();
        Self {
            mount: root.join("mount"),
            signals: root.join("signals"),
            outside: env::var_os(OUTSIDE).expect("outer mount namespace"),
        }
    }

    fn new() -> Self {
        let fixture = Self::paths();
        super::super::linux::check_namespace(&fixture.outside).unwrap();
        fs::create_dir(&fixture.mount).unwrap();
        fs::create_dir(&fixture.signals).unwrap();
        fs::set_permissions(&fixture.signals, fs::Permissions::from_mode(0o733)).unwrap();
        fixture
    }

    fn mark(&self, name: &str) {
        fs::write(self.signals.join(name), b"").unwrap();
    }

    fn signal_instant(&self, name: &str) -> Option<BootInstant> {
        fs::read_to_string(self.signals.join(name))
            .ok()?
            .parse()
            .ok()
            .map(BootInstant::from_nanos)
    }

    fn sending_mark(&self) -> Option<BootInstant> {
        self.signal_instant("mark")
    }

    fn run_end(&self) -> Option<BootInstant> {
        self.signal_instant("end")
    }

    fn mark_left(&self) -> Option<Duration> {
        let now = SystemClock::polling().boot().unwrap();
        self.sending_mark()
            .map(|mark| BootDeadline::at(mark).remaining(now))
    }

    #[track_caller]
    fn wait_for(&self, name: &str) {
        self.wait_for_signal(name, WITNESS_WAIT);
    }

    #[track_caller]
    fn wait_for_signal(&self, name: &str, bound: Duration) {
        let path = self.signals.join(name);
        assert!(
            poll_awake(bound, || path.exists()),
            "missing fixture signal {name}, {:?} left to mark",
            self.mark_left(),
        );
    }

    #[track_caller]
    fn wait_for_server(&self, server: &mut Option<CapturedChild>, name: &str, bound: Duration) {
        let child = server.as_mut().unwrap();
        if poll_awake(bound, || {
            child.child.try_wait().unwrap().is_some() || self.signals.join(name).exists()
        }) && child.child.try_wait().unwrap().is_none()
        {
            return;
        }
        let status = child.child.try_wait().unwrap();
        if status.is_none()
            && let Err(error) = child.child.kill()
        {
            eprintln!("server kill after timeout: {error}");
        }
        let ended = child.child.wait().unwrap();
        let output = server.take().unwrap().finish(ended);
        panic!(
            "server ended or timed out before {name} (status before cleanup: {status:?}): {}\nstdout:\n{}\nstderr:\n{}",
            output.status,
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr),
        );
    }

    fn cleanup(&self, children: impl IntoIterator<Item = Option<CapturedChild>>) {
        let mut children: Vec<_> = children.into_iter().flatten().collect();
        for child in &mut children {
            if let Err(error) = child.child.kill()
                && error.kind() != io::ErrorKind::InvalidInput
            {
                eprintln!("cleanup kill: {error}");
            }
        }
        for mut child in children {
            match child.child.wait() {
                Ok(status) => {
                    if std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                        let output = child.finish(status);
                        eprintln!(
                            "cleanup child status: {}\nstdout:\n{}\nstderr:\n{}",
                            output.status,
                            String::from_utf8_lossy(&output.stdout),
                            String::from_utf8_lossy(&output.stderr),
                        );
                    }))
                    .is_err()
                    {
                        eprintln!("cleanup output collection failed");
                    }
                }
                Err(error) => eprintln!("cleanup wait: {error}"),
            }
        }
        if std::panic::catch_unwind(|| {
            if is_mounted(&self.mount).unwrap() {
                self.outside_unmount();
            }
        })
        .is_err()
        {
            eprintln!("fixture cleanup failed");
        }
    }

    #[track_caller]
    fn wait_until_mounted(&self) {
        assert!(
            poll_awake(MOUNT_WAIT, || is_mounted(&self.mount).unwrap()),
            "parent did not mount the fixture, {:?} left to mark",
            self.mark_left(),
        );
    }

    fn root(&self) -> &Path {
        self.mount.parent().unwrap()
    }

    fn spawn(
        &self,
        command: &mut Command,
        capture_stdout: bool,
        capture_stderr: bool,
    ) -> CapturedChild {
        CapturedChild::spawn_in(self.root(), command, capture_stdout, capture_stderr)
    }

    fn parent(&self, action: &str) -> CapturedChild {
        let mut command = test_command("mount::tests::kernel::parent_case");
        command.env(ACTION, action).stdin(Stdio::null());
        if action == "warning-unwritable" {
            command.stdout(Stdio::null()).stderr(Stdio::from(
                OpenOptions::new().write(true).open("/dev/full").unwrap(),
            ));
            self.spawn(&mut command, false, false)
        } else {
            self.spawn(&mut command, true, true)
        }
    }

    fn stat(&self) -> CapturedChild {
        let mut command = user_command(UID, GID);
        command
            .arg("/usr/bin/stat")
            .arg(&self.mount)
            .stdin(Stdio::null())
            .stdout(Stdio::null());
        self.spawn(&mut command, false, true)
    }

    fn outside_unmount(&self) {
        self.unmount(&["-f", "-l"]);
    }

    #[track_caller]
    fn unmount(&self, flags: &[&str]) {
        self.unmount_at(&self.mount, flags);
    }

    #[track_caller]
    fn unmount_at(&self, target: &Path, flags: &[&str]) {
        let unmount = || {
            let mut command = Command::new("/usr/bin/timeout");
            command
                .args([
                    "--signal=KILL",
                    "5s",
                    "/usr/bin/umount",
                    "--internal-only",
                    "--no-canonicalize",
                ])
                .args(flags)
                .arg("--")
                .arg(target)
                .env("LC_ALL", "C");
            bounded_output(self.spawn(&mut command, false, true))
        };
        let mut output = unmount();
        if flags.is_empty() {
            // Kernel references can outlive the client's last operation briefly.
            poll_awake(WITNESS_WAIT, || {
                if output.status.code() == Some(32)
                    && output.stderr.ends_with(b": target is busy.\n")
                {
                    output = unmount();
                    output.status.success()
                } else {
                    true
                }
            });
        }
        assert!(output.status.success(), "{output:?}");
        assert!(!is_mounted(target).unwrap());
    }

    fn mount_tmpfs(&self) {
        let mut command = Command::new("/usr/bin/mount");
        command
            .args(["--internal-only", "-t", "tmpfs", "tmpfs"])
            .arg(&self.mount);
        assert!(
            bounded_output(self.spawn(&mut command, false, false))
                .status
                .success()
        );
        assert!(is_mounted(&self.mount).unwrap());
    }
}

#[test]
fn parent_case() {
    let Ok(action) = env::var(ACTION) else { return };
    let fixture = Fixture::paths();
    if matches!(action.as_str(), "spawn-failure" | "warning-unwritable") {
        let error = mount_and_wait(
            &fixture.mount,
            &fixture.outside,
            IDS,
            Command::new(fixture.signals.join("missing-child")),
        )
        .unwrap_err();
        let errno = if action == "spawn-failure" { 2 } else { 28 };
        assert_eq!(error.raw_os_error(), Some(errno), "{error}");
        assert!(!is_mounted(&fixture.mount).unwrap());
        return;
    }
    let result = if action == "privileged" {
        mount_and_wait(
            &fixture.mount,
            &fixture.outside,
            IDS,
            test_command(CHILD_TEST),
        )
    } else {
        run_parent(
            &fixture.mount,
            &fixture.outside,
            IDS,
            &env::current_exe().unwrap(),
            &[
                OsStr::new("--exact"),
                OsStr::new(if action.starts_with("model-") {
                    acceptance::MODEL_CHILD_TEST
                } else {
                    CHILD_TEST
                }),
                OsStr::new("--nocapture"),
            ],
        )
    };
    if action == "replaced" {
        let error = result.unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::AlreadyExists);
        let diagnostic = error.to_string();
        assert!(
            matches!(
                diagnostic.as_str(),
                "mountpoint is occupied by another mount"
                    | concat!(
                        "mount serving process ended with exit status: 1, ",
                        "mountpoint is occupied by another mount"
                    )
            ),
            "{diagnostic}"
        );
        assert!(is_mounted(&fixture.mount).unwrap());
        return;
    }
    assert!(!is_mounted(&fixture.mount).unwrap());
    let status = result.unwrap();
    std::process::exit(
        status
            .code()
            .unwrap_or_else(|| 128 + status.signal().unwrap()),
    );
}

/// The request reply can be held independently of INIT's reply.
struct KernelDevice {
    file: File,
    fixture: Fixture,
    hold_write: bool,
}

impl Device for KernelDevice {
    fn receive(&self, out: &mut [u8]) -> io::Result<usize> {
        self.file.receive(out)
    }

    fn send(&self, reply: &[u8]) -> io::Result<usize> {
        let stale = reply.get(4..8) == Some(&(-116_i32).to_le_bytes());
        if stale {
            assert!(self.fixture.signals.join("closed").exists());
        }
        if self.hold_write && reply.len() == 16 {
            self.fixture.mark("writing");
            self.fixture.wait_for("write-released");
        }
        let written = self.file.send(reply)?;
        if stale && written == reply.len() {
            self.fixture.mark("stale");
        }
        Ok(written)
    }
}

#[test]
fn serving_case() {
    let Ok(action) = env::var(ACTION) else { return };
    let fixture = Fixture::paths();
    let expected_uid = if action == "wrong-id" { UID + 1 } else { UID };
    let Ok(file) = serving_device(ChildIds {
        uid: expected_uid,
        gid: GID,
    }) else {
        std::process::exit(77);
    };
    let mut core = Core::new();
    let target = fixture.mount.clone();
    let signals = fixture.signals.clone();
    core.before_answer = Box::new(move || match action.as_str() {
        "self-open" => {
            fs::write(signals.join("answering"), b"").unwrap();
            let _opened = File::open(target.join("missing"));
        }
        "busy" | "killed" | "replaced" => {
            let fixture = Fixture::paths();
            fixture.mark("answering");
            fixture.wait_for("request-released");
        }
        _ => {}
    });
    let action = env::var(ACTION).unwrap();
    core.stop_at_check = (action == "owner-refusal").then_some(super::StopCause::OwnerRefusal);
    core.on_stop = |_| Fixture::paths().mark("closed");
    let hold_write = action == "held-write";
    let interval = if matches!(action.as_str(), "self-open" | "held-write") {
        Duration::from_secs(2)
    } else {
        Duration::from_secs(8)
    };
    let device = KernelDevice {
        file,
        fixture: Fixture::paths(),
        hold_write,
    };
    let account = ironafs_budget::Account::new(ironafs_budget::PROCESS_BYTES);
    let watchdog = super::WatchdogStorage::new(&account).unwrap();
    serve_prepared(
        device,
        interval,
        &watchdog,
        super::Serving::Blocking,
        |device| {
            fs::write(
                fixture.signals.join("child-pid"),
                std::process::id().to_string(),
            )
            .unwrap();
            fixture.mark("starting");
            if action == "failed-start" {
                fixture.wait_for("refuse-start");
                return Err(io::Error::from(io::ErrorKind::TimedOut).into());
            }
            Ok(serve_direct_blocking(device, &mut core, BINDING)?)
        },
    );
}

fn poll_awake(bound: Duration, ready: impl FnMut() -> bool) -> bool {
    let clock = SystemClock::polling();
    poll_until(
        &clock,
        awake_until(&clock, bound),
        Duration::from_millis(5),
        ready,
    )
}

fn poll_until(
    clock: &SystemClock,
    until: AwakeInstant,
    step: Duration,
    mut ready: impl FnMut() -> bool,
) -> bool {
    while clock.awake().unwrap() < until {
        if ready() {
            return true;
        }
        thread::sleep(step);
    }
    false
}

#[track_caller]
fn awake_until(clock: &SystemClock, bound: Duration) -> AwakeInstant {
    clock.awake().unwrap().checked_add(bound).unwrap()
}

#[track_caller]
fn output_until(child: CapturedChild, clock: &SystemClock, until: AwakeInstant) -> Output {
    bounded_output_while(child, || clock.awake().unwrap() < until)
}

#[track_caller]
fn output_for(child: CapturedChild, bound: Duration) -> Output {
    let clock = SystemClock::polling();
    output_until(child, &clock, awake_until(&clock, bound))
}

#[track_caller]
fn retained_output(child: &mut Option<CapturedChild>, bound: Duration) -> Output {
    assert!(poll_awake(bound, || child
        .as_mut()
        .unwrap()
        .child
        .try_wait()
        .unwrap()
        .is_some()));
    output_for(child.take().unwrap(), bound)
}

#[track_caller]
fn request_output(child: CapturedChild) -> Output {
    output_for(child, REQUEST_WAIT)
}

#[track_caller]
fn assert_client_failed(output: &Output) {
    assert!(
        output.status.code().is_some_and(|code| code != 0),
        "{output:?}"
    );
    assert!(output.stdout.is_empty(), "{output:?}");
}

fn parent_status(parent: CapturedChild) -> i32 {
    let out = output_for(parent, PARENT_WAIT);
    out.status.code().unwrap_or_else(|| {
        panic!(
            "parent terminated: {}",
            String::from_utf8_lossy(&out.stderr)
        )
    })
}

/// Reads a process or thread's status. It can be reaped after the open.
#[track_caller]
fn read_proc_status(task: impl std::fmt::Display) -> Option<String> {
    let path = format!("/proc/{task}/status");
    match fs::read_to_string(&path) {
        Ok(status) => Some(status),
        Err(error) if proc_entry_gone(&error) => None,
        Err(error) => panic!("{path}: {error}"),
    }
}

fn proc_entry_gone(error: &io::Error) -> bool {
    const ESRCH: i32 = 3;
    error.kind() == io::ErrorKind::NotFound || error.raw_os_error() == Some(ESRCH)
}

#[track_caller]
fn assert_no_device_in_parent(parent: &mut CapturedChild, bound: Duration) {
    let directory = format!("/proc/{}/fd", parent.child.id());
    assert!(
        poll_awake(bound, || {
            assert!(
                parent.child.try_wait().unwrap().is_none(),
                "mount parent already exited"
            );
            let mut targets = fs::read_dir(&directory)
                .unwrap()
                .map(|fd| fs::read_link(fd.unwrap().path()))
                .peekable();
            targets.peek().is_some()
                && targets.all(|target| target.is_ok_and(|path| path != Path::new("/dev/fuse")))
                && parent.child.try_wait().unwrap().is_none()
        }),
        "mount parent retained /dev/fuse"
    );
}

/// Observes the fixture's stat sleeping while startup still withholds INIT.
#[track_caller]
fn wait_for_blocked_stat(reader: &mut CapturedChild) {
    let executable = fs::canonicalize("/usr/bin/stat").unwrap();
    let basename = executable.file_name().unwrap().to_str().unwrap();
    let mut seen = 0;
    assert!(
        poll_awake(WITNESS_WAIT, || {
            assert!(
                reader.child.try_wait().unwrap().is_none(),
                "stat left before mount startup"
            );
            // The task name can be that of the multicall binary.
            let asleep = read_proc_status(reader.child.id()).is_some_and(|status| {
                status.lines().any(|line| {
                    line.strip_prefix("Name:\t")
                        .is_some_and(|name| name == "stat" || name == basename)
                }) && status
                    .lines()
                    .any(|line| line.starts_with("State:\tS") || line.starts_with("State:\tD"))
            });
            // Loading the program also sleeps, but only for a moment.
            seen = if asleep { seen + 1 } else { 0 };
            seen == 40
        }),
        "stat did not block while the service was starting"
    );
}

fn send_signal(fixture: &Fixture, pid: u32, signal: &str, capture_stderr: bool) -> Output {
    let mut command = Command::new("/usr/bin/kill");
    command.args([signal, &pid.to_string()]);
    bounded_output(fixture.spawn(&mut command, false, capture_stderr))
}

#[track_caller]
fn kill_serving_process(fixture: &Fixture) {
    let pid = fs::read_to_string(fixture.signals.join("child-pid"))
        .unwrap()
        .parse::<u32>()
        .unwrap();
    assert!(send_signal(fixture, pid, "-KILL", false).status.success());
}

#[test]
#[ignore = "requires root and fixture-owned private Linux mount and PID namespaces"]
fn helper_ends_self_open() {
    let fixture = Fixture::new();
    let parent = fixture.parent("self-open");
    fixture.wait_for("starting");
    let pid = cutoff::witnessed_pid(&fixture, "child-pid");
    let reader = fixture.stat();
    fixture.wait_for("answering");
    assert!(
        poll_awake(WITNESS_WAIT, || cutoff::process_ended(pid)),
        "self-open outlasted the helper witness bound"
    );
    assert_eq!(parent_status(parent), 124);
    assert_client_failed(&request_output(reader));
}

#[test]
#[ignore = "requires root and fixture-owned private Linux mount and PID namespaces"]
fn outside_unmount() {
    let fixture = Fixture::new();
    for action in ["idle", "busy", "owner-refusal"] {
        for name in ["starting", "answering", "closed", "stale"] {
            let _ = fs::remove_file(fixture.signals.join(name));
        }
        let parent = fixture.parent(action);
        fixture.wait_for("starting");
        let reader = fixture.stat();
        if action == "owner-refusal" {
            fixture.wait_for("stale");
            assert_client_failed(&request_output(reader));
            assert_eq!(parent_status(parent), 1);
            continue;
        }
        if action == "busy" {
            fixture.wait_for("answering");
        } else {
            assert_client_failed(&request_output(reader));
            fixture.unmount(&[]);
            assert_eq!(parent_status(parent), 0);
            continue;
        }
        fixture.outside_unmount();
        fixture.mark("request-released");
        assert!(matches!(parent_status(parent), 0 | 1));
        assert_client_failed(&request_output(reader));
        fixture.wait_for("closed");
    }
}

#[test]
#[ignore = "requires root and fixture-owned private Linux mount and PID namespaces"]
fn dead_child_leaves_no_mount() {
    let fixture = Fixture::new();
    for (action, witness, code) in [
        ("killed", "answering", 137),
        ("held-write", "writing", 124),
        ("failed-start", "starting", 1),
    ] {
        for name in ["starting", "answering", "writing"] {
            let _ = fs::remove_file(fixture.signals.join(name));
        }
        let mut parent = fixture.parent(action);
        fixture.wait_for("starting");
        let mut reader = fixture.stat();
        fixture.wait_for(witness);
        assert_no_device_in_parent(&mut parent, WITNESS_WAIT);
        match action {
            "killed" => kill_serving_process(&fixture),
            "failed-start" => {
                wait_for_blocked_stat(&mut reader);
                fixture.mark("refuse-start");
            }
            _ => {}
        }
        assert_eq!(parent_status(parent), code, "{action}");
        assert_client_failed(&request_output(reader));
        assert!(!is_mounted(&fixture.mount).unwrap());
    }
}

#[test]
#[ignore = "requires root and fixture-owned private Linux mount and PID namespaces"]
fn isolation_is_checked() {
    let fixture = Fixture::new();
    let program = env::current_exe().unwrap();
    let here = fs::read_link("/proc/self/ns/mnt").unwrap();
    let refused = run_parent(&fixture.mount, here.as_os_str(), IDS, &program, &[]);
    assert_eq!(refused.unwrap_err().kind(), io::ErrorKind::PermissionDenied);
    let mut make_shared = Command::new("/usr/bin/mount");
    make_shared.args(["--make-shared", "/"]);
    assert!(
        bounded_output(fixture.spawn(&mut make_shared, false, false))
            .status
            .success()
    );
    let refused = run_parent(&fixture.mount, &fixture.outside, IDS, &program, &[]);
    let mut make_private = Command::new("/usr/bin/mount");
    make_private.args(["--make-private", "/"]);
    assert!(
        bounded_output(fixture.spawn(&mut make_private, false, false))
            .status
            .success()
    );
    assert_eq!(refused.unwrap_err().kind(), io::ErrorKind::PermissionDenied);
    assert!(!is_mounted(&fixture.mount).unwrap());
    assert_eq!(parent_status(fixture.parent("privileged")), 77);
    assert_eq!(parent_status(fixture.parent("wrong-id")), 77);
    assert!(!fixture.signals.join("starting").exists());
    let parent = fixture.parent("idle");
    fixture.wait_for("starting");
    assert_client_failed(&request_output(fixture.stat()));
    fixture.unmount(&[]);
    assert_eq!(parent_status(parent), 0);
}

#[test]
fn session_case() {
    if env::var(ACTION).as_deref() != Ok("session") {
        return;
    }
    let fixture = Fixture::paths();
    fixture.mark("session-live");
    fixture.wait_for_signal("end-session", PARENT_WAIT + 2 * WITNESS_WAIT);
    assert!(!is_mounted(&fixture.mount).unwrap());
    fixture.mark("session-ended");
}

#[test]
#[ignore = "requires root and fixture-owned private Linux mount and PID namespaces"]
fn mount_ends_before_accounts() {
    let fixture = Fixture::new();
    for action in ["idle", "killed"] {
        for name in ["starting", "session-live", "session-ended", "end-session"] {
            let _ = fs::remove_file(fixture.signals.join(name));
        }
        let parent = fixture.parent(action);
        fixture.wait_for("starting");
        if action == "idle" {
            assert_client_failed(&request_output(fixture.stat()));
        }
        let mut session_cmd = user_command(UID + 1, GID + 1);
        session_cmd
            .arg(env::current_exe().unwrap())
            .args(["--exact", "mount::tests::kernel::session_case"])
            .env(ACTION, "session");
        let mut session = fixture.spawn(&mut session_cmd, false, false);
        fixture.wait_for("session-live");
        assert!(is_mounted(&fixture.mount).unwrap());
        assert!(session.child.try_wait().unwrap().is_none());
        if action == "killed" {
            kill_serving_process(&fixture);
            assert_eq!(parent_status(parent), 137);
        } else {
            fixture.unmount(&[]);
            assert_eq!(parent_status(parent), 0);
        }
        assert!(!is_mounted(&fixture.mount).unwrap());
        fixture.mark("end-session");
        let output = bounded_output(session);
        assert!(
            output.status.success(),
            "session ended before detach: {output:?}"
        );
        fixture.wait_for("session-ended");
    }
}

#[test]
#[ignore = "requires root and fixture-owned private Linux mount and PID namespaces"]
fn mount_warning_is_required() {
    let fixture = Fixture::new();
    let parent = fixture.parent("idle");
    fixture.wait_for("starting");
    assert_client_failed(&request_output(fixture.stat()));
    fixture.unmount(&[]);
    let output = output_for(parent, PARENT_WAIT);
    assert!(output.status.success(), "{output:?}");
    let warning = "warning: the contents shown by this lab mount are not authenticated";
    assert!(
        String::from_utf8_lossy(&output.stderr)
            .lines()
            .any(|line| line == warning)
    );

    assert_eq!(parent_status(fixture.parent("warning-unwritable")), 0);
    assert!(!is_mounted(&fixture.mount).unwrap());
}

#[test]
#[ignore = "requires root and fixture-owned private Linux mount and PID namespaces"]
fn child_spawn_failure_detaches_mount() {
    let fixture = Fixture::new();
    let output = output_for(fixture.parent("spawn-failure"), PARENT_WAIT);
    assert!(output.status.success(), "{output:?}");
    assert!(String::from_utf8_lossy(&output.stderr).contains("not authenticated"));
    assert!(!is_mounted(&fixture.mount).unwrap());
}

#[test]
#[ignore = "requires root and fixture-owned private Linux mount and PID namespaces"]
fn already_mounted_target_is_refused() {
    let fixture = Fixture::new();
    fixture.mount_tmpfs();
    let result = mount_and_wait(
        &fixture.mount,
        &fixture.outside,
        IDS,
        Command::new(fixture.signals.join("missing-child")),
    );
    assert_eq!(result.unwrap_err().kind(), io::ErrorKind::AlreadyExists);
    assert!(is_mounted(&fixture.mount).unwrap());
    fixture.outside_unmount();
}

#[test]
#[ignore = "requires root and fixture-owned private Linux mount and PID namespaces"]
fn replacement_mount_is_left_alone() {
    let fixture = Fixture::new();
    let parent = fixture.parent("replaced");
    fixture.wait_for("starting");
    let reader = fixture.stat();
    fixture.wait_for("answering");
    fixture.outside_unmount();
    fixture.mount_tmpfs();
    let marker = fixture.mount.join("replacement");
    fs::write(&marker, b"tmpfs").unwrap();
    fixture.mark("request-released");
    assert_eq!(parent_status(parent), 0);
    assert_client_failed(&request_output(reader));
    assert_eq!(fs::read(marker).unwrap(), b"tmpfs");
    fixture.outside_unmount();
}
