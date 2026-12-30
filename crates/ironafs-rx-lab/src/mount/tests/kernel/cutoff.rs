// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Boot-limit and parent-loss tests using the standalone model mount program.

use std::os::{
    fd::OwnedFd,
    unix::{fs::MetadataExt as _, net::UnixDatagram},
};

use ironafs_fuse::Opcode;

use super::acceptance::launch;
use super::*;
use crate::mount::{
    RunMode,
    tests::{frame_for, init},
};

pub(super) const PROGRAM: &str = "ironafs-rx-mount";
pub(super) const TIMED_WAIT: Duration = Duration::from_secs(26);
pub(super) const INCONCLUSIVE_PARENT_LOSS: i32 = 75;
const PARENT_DEATH: Duration = Duration::from_millis(100);
pub(super) const MARK_FENCE_MARGIN: Duration = Duration::from_secs(1);
// Allow fifty 5 ms collection steps for scheduling and the observation reads.
const MAX_PRE_MARK_GAP: Duration = Duration::from_millis(250);

#[test]
#[ignore = "requires root and fixture-owned private Linux mount and PID namespaces"]
fn late_or_doubtful_detach_finishes_cleanup_and_fails_the_run() {
    use ironafs_test_support::SeededClock;
    use ironafs_time::{BootDeadline, ClockKind};

    use crate::mount::linux::{open_fuse_blocking, timed_detach, with_mount};

    let fixture = Fixture::new();
    for fault in ["late", "doubtful", "failed"] {
        let clock = SeededClock::from_seed(7);
        let end =
            BootDeadline::after(clock.sample().unwrap().boot, Duration::from_secs(1)).unwrap();
        match fault {
            "late" => clock.suspend(Duration::from_secs(2)).unwrap(),
            "doubtful" => clock
                .regress(ClockKind::Boot, Duration::from_nanos(1))
                .unwrap(),
            _ => clock.set_failing(ClockKind::Boot, true),
        }
        let timely = with_mount(
            &fixture.mount,
            &fixture.outside,
            IDS,
            open_fuse_blocking,
            || Ok(()),
            |target, id, device| {
                drop(device);
                timed_detach(target, id, &clock, end, WITNESS_WAIT)
            },
        )
        .unwrap();
        assert!(!timely, "{fault}");
        assert!(!is_mounted(&fixture.mount).unwrap(), "{fault}");
    }
}

fn timed_parent(fixture: &Fixture, action: &str) -> CapturedChild {
    let mut command = Command::new(fixture.root().join(PROGRAM));
    command
        .arg("mount-cutoff-models")
        .arg(&fixture.mount)
        .arg(&fixture.outside)
        .args([UID.to_string(), GID.to_string()])
        .arg(&fixture.signals)
        .arg(action)
        .stdin(Stdio::null());
    fixture.spawn(&mut command, true, true)
}

fn timed_reader(fixture: &Fixture, action: &str) -> CapturedChild {
    match action {
        "release" | "silent" | "drain" => launch(
            fixture,
            UID,
            GID,
            "/usr/bin/cat",
            &[fixture.mount.join("one").as_os_str()],
        ),
        "refusal" => launch(
            fixture,
            UID,
            GID,
            "/usr/bin/stat",
            &[OsStr::new("-f"), fixture.mount.as_os_str()],
        ),
        _ => fixture.stat(),
    }
}

#[track_caller]
pub(super) fn observe_mark_exit(
    mut parent: CapturedChild,
    pid: u32,
    mark: BootInstant,
    mut request: Option<&mut CapturedChild>,
    wait: Duration,
    fence: impl FnOnce(),
) -> (Output, AwakeInstant, AwakeInstant) {
    let clock = SystemClock::polling();
    let deadline = BootDeadline::at(mark);
    assert!(
        poll_awake(wait, || {
            deadline.remaining(clock.boot().unwrap()) <= MARK_FENCE_MARGIN
        }),
        "did not reach the pre-mark observation window"
    );
    fence();
    let mut request_status = || {
        request
            .as_mut()
            .and_then(|request| request.child.try_wait().unwrap())
    };
    let mut last_live = clock.sample().unwrap();
    assert!(
        !process_ended(pid),
        "serving child {pid} exited by the post-fence check"
    );
    let parent_status = parent.child.try_wait().unwrap();
    assert!(
        parent_status.is_none(),
        "parent exited by the post-fence check: {parent_status:?}"
    );
    let pending = request_status();
    assert!(
        pending.is_none(),
        "request exited by the post-fence check: {pending:?}"
    );
    let before = clock.sample().unwrap();
    assert!(
        before.boot < mark && before.doubt.boot == 0,
        "could not prove liveness after the fence and before the mark"
    );
    let until = before
        .awake
        .checked_add(deadline.remaining(before.boot) + wait)
        .unwrap();
    let output = bounded_output_while(parent, || {
        // An early child or request exit can be hidden by the parent's detach wait.
        let started = clock.sample().unwrap();
        if started.boot < mark {
            let ended = process_ended(pid);
            let pending = request_status();
            if clock.boot().unwrap() < mark {
                assert_eq!(started.doubt.boot, 0, "doubtful pre-mark observation");
                assert!(!ended, "serving child {pid} exited before the mark");
                assert!(
                    pending.is_none(),
                    "request exited before the mark: {pending:?}"
                );
                last_live = started;
            }
        }
        clock.awake().unwrap() < until
    });
    assert!(
        clock.boot().unwrap() >= mark,
        "parent exited before the mark"
    );
    // Polling cannot distinguish an early exit in the final gap from one at the mark.
    let gap = mark.checked_duration_since(last_live.boot).unwrap();
    assert!(
        gap <= MAX_PRE_MARK_GAP,
        "last live observation was {gap:?} before the mark, limit {MAX_PRE_MARK_GAP:?}"
    );
    (output, last_live.awake, until)
}

pub(super) fn observe_detached_before_end(fixture: &Fixture) -> Result<(), String> {
    let end = BootDeadline::at(fixture.run_end().expect("missing fixture run end"));
    let clock = SystemClock::polling();
    verify_detached_before_end(|| is_mounted(&fixture.mount), &clock, end)
}

/// Proves timely detach by the fixture's own observation: observes the mount
/// absent first, then reads the boot clock afterwards and requires it to still
/// be clean and before the run's absolute end.
#[track_caller]
pub(super) fn assert_detached_before_end(fixture: &Fixture) {
    observe_detached_before_end(fixture).unwrap_or_else(|reason| panic!("{reason}"));
}

/// Proves timely detach by the fixture's own observation, checks the cut-off
/// parent's exit status and diagnostics as a second check, then verifies
/// within the fixture's own bound that the serving child `pid` is gone.
///
/// When the parent did not name the serving child as unreaped (the normal case)
/// or when this test is not PID 1 of the PID namespace, `/proc/<pid>/status`
/// must disappear (`NotFound` or `ESRCH`, not a zombie). If the parent named the
/// child as unreaped and `unshare --pid --fork` made this test process PID 1, safe Rust
/// holds no `Child` handle for the parent's grandchild and `unsafe` `waitpid`
/// is forbidden, so this test cannot reap the reparented orphan before process
/// exit; in that case it checks that `/proc/<pid>/status` is either gone
/// (`NotFound` or `ESRCH`) or an exited zombie reparented to PID 1 (`State:\tZ` and
/// `PPid:\t1`).
#[track_caller]
pub(super) fn assert_cut_off(fixture: &Fixture, output: &Output, pid: u32) {
    assert_cut_off_with(observe_detached_before_end(fixture), output, pid);
}

#[track_caller]
pub(super) fn assert_child_cut_off(fixture: &Fixture, output: &Output, pid: u32, mode: RunMode) {
    let child_mark = fixture.sending_mark().unwrap();
    let end = fixture.run_end().unwrap();
    let now = SystemClock::polling().sample().unwrap();
    // Before the parent's mark a clean cutoff can only come from child abort and ordinary detach.
    assert!(
        child_mark <= now.boot
            && end
                .checked_duration_since(now.boot)
                .is_some_and(|left| left > mode.bounds().1)
            && now.doubt.boot == 0,
        "did not collect the parent between the child's and parent's marks: {output:?}"
    );
    assert_cut_off(fixture, output, pid);
    let diagnostic = String::from_utf8_lossy(&output.stderr);
    assert_no_detach_complaints(&diagnostic, &[], format_args!("{diagnostic}"));
}

#[track_caller]
pub(super) fn assert_cut_off_with(detached: Result<(), String>, output: &Output, pid: u32) {
    detached.unwrap_or_else(|reason| panic!("{reason}"));
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    let diagnostic = String::from_utf8_lossy(&output.stderr);
    validate_cut_off_diagnostic(&diagnostic).unwrap_or_else(|reason| panic!("{reason}"));
    let named_unreaped = diagnostic.contains("unreaped process left for fixture: ");
    if named_unreaped {
        assert!(
            diagnostic.contains(&format!(
                "unreaped process left for fixture: serving child (pid {pid})\n"
            )),
            "unreaped serving child PID did not match {pid}: {diagnostic}"
        );
    }
    assert!(
        poll_awake(WITNESS_WAIT, || {
            match read_proc_status(pid) {
                None => true,
                Some(status) if named_unreaped && std::process::id() == 1 => {
                    status.lines().any(|line| line.starts_with("State:\tZ"))
                        && status.lines().any(|line| line == "PPid:\t1")
                }
                Some(_) => false,
            }
        }),
        "serving child {pid} did not settle after cutoff (named_unreaped={named_unreaped}, self_pid={})",
        std::process::id(),
    );
}

#[track_caller]
pub(super) fn remove_witnesses(fixture: &Fixture, names: &[&str]) {
    for name in names {
        if let Err(error) = fs::remove_file(fixture.signals.join(name)) {
            assert_eq!(error.kind(), io::ErrorKind::NotFound, "{name}: {error}");
        }
    }
}

fn timed_child(
    fixture: &Fixture,
    action: &str,
    times: [String; 3],
    device: Stdio,
    parent_pipe: Stdio,
) -> CapturedChild {
    let mut command = user_command(UID, GID);
    command
        .arg(fixture.mount.parent().unwrap().join(PROGRAM))
        .arg("serve-cutoff-models")
        .args([UID.to_string(), GID.to_string()])
        .arg(&fixture.signals)
        .arg(action)
        .args(times)
        .stdin(device)
        .stdout(parent_pipe);
    fixture.spawn(&mut command, false, true)
}

#[test]
#[ignore = "requires root and fixture-owned private Linux mount and PID namespaces"]
fn refuses_invalid_handoffs_before_start_and_aborts_without_a_core() {
    let fixture = Fixture::new();
    let clock = SystemClock::polling();
    let times = crate::mount::RunTimes::new(&clock, crate::mount::RunMode::Models).unwrap();
    let output = output_for(
        timed_child(
            &fixture,
            "startup",
            times.arguments(),
            Stdio::null(),
            Stdio::null(),
        ),
        WITNESS_WAIT,
    );
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    assert!(String::from_utf8_lossy(&output.stderr).contains("missing parent pipe"));
    assert!(!fixture.signals.join("child-pid").exists());

    for (start, mark, end, valid) in [
        (20, 23, 25, false), // Child boot time is earlier than start.
        (-2, -1, 3, false),  // Mark already passed.
        (0, 4, 3, false),    // Mark follows end.
        (0, 15, 17, false),  // Total duration alone is too large.
        (0, 5, 6, false),    // Reserve alone is too small.
        (0, 12, 15, true),
    ] {
        let now = i128::from(clock.boot().unwrap().as_nanos());
        let (reader, writer) = io::pipe().unwrap();
        let child = timed_child(
            &fixture,
            "startup",
            [start, mark, end].map(|offset| (now + offset * 1_000_000_000).to_string()),
            Stdio::null(),
            Stdio::from(reader),
        );
        if valid {
            fixture.wait_for("held");
            let pid = witnessed_pid(&fixture, "child-pid");
            // A non-dumpable process's proc files are owned by root even
            // when the core-file limit in the surrounding fixture is zero.
            let status = fs::metadata(format!("/proc/{pid}/status")).unwrap();
            assert_eq!(status.uid(), 0, "serving child is dumpable");
        }
        let output = output_for(child, TIMED_WAIT);
        drop(writer);
        if valid {
            assert_eq!(output.status.signal(), Some(6), "{output:?}");
            assert!(!output.status.core_dumped());
        } else {
            assert_eq!(output.status.code(), Some(1), "{output:?}");
            assert!(
                String::from_utf8_lossy(&output.stderr).contains("invalid mount time handoff"),
                "{output:?}"
            );
            assert!(!fixture.signals.join("child-pid").exists());
        }
    }
}

#[test]
#[ignore = "requires root and fixture-owned private Linux mount and PID namespaces"]
fn mark_cuts_off_startup_idle_calls_and_owed_replies() {
    let fixture = Fixture::new();
    for action in [
        "startup",
        "silent-start",
        "silent",
        "drain",
        "clean",
        "idle",
        "init",
        "reply",
        "refusal",
        "release",
        "direct",
        "killed",
    ] {
        remove_witnesses(&fixture, &["child-pid", "mounted", "held", "mark", "end"]);
        // The held reply keeps a common mark for the parent's cutoff path.
        let early = !matches!(action, "reply" | "clean" | "killed");
        let fixture_action = if early {
            format!("early-{action}")
        } else {
            action.to_owned()
        };
        let mut parent = timed_parent(&fixture, &fixture_action);
        fixture.wait_until_mounted();
        let pid = witnessed_pid(&fixture, "child-pid");
        assert_no_device_in_parent(&mut parent, WITNESS_WAIT);
        let mut reader = timed_reader(&fixture, action);
        if matches!(action, "idle" | "clean") {
            let output = request_output(reader);
            assert!(output.status.success(), "{action}: {output:?}");
            fixture.wait_for("mounted");
            if action == "clean" {
                fixture.unmount(&[]);
                let output = output_for(parent, WITNESS_WAIT);
                assert!(output.status.success(), "{output:?}");
            } else {
                let (output, ..) = observe_mark_exit(
                    parent,
                    pid,
                    fixture.sending_mark().unwrap(),
                    None,
                    TIMED_WAIT,
                    || {},
                );
                assert_child_cut_off(&fixture, &output, pid, RunMode::Models);
            }
        } else {
            if action != "silent-start" {
                fixture.wait_for("held");
            }
            if action == "reply" {
                // Stop the child's mark watcher so the parent must perform cutoff.
                let stopped = send_signal(&fixture, pid, "-STOP", true);
                assert!(stopped.status.success(), "{stopped:?}");
            }
            if action == "killed" {
                assert!(
                    reader.child.try_wait().unwrap().is_none(),
                    "{action}: reader already ended"
                );
                kill_serving_process(&fixture);
                let output = output_for(parent, WITNESS_WAIT);
                assert_detached_before_end(&fixture);
                assert_eq!(output.status.code(), Some(1), "{output:?}");
                let diagnostic = String::from_utf8_lossy(&output.stderr);
                assert!(
                    diagnostic.ends_with(
                        "mount failed: child exit or detach did not satisfy the run limit\n"
                    ),
                    "{diagnostic}"
                );
                assert_no_detach_complaints(&diagnostic, &[], format_args!("{diagnostic}"));
            } else {
                // RELEASE can remain owed even after close has returned.
                let (output, ..) = observe_mark_exit(
                    parent,
                    pid,
                    fixture.sending_mark().unwrap(),
                    (action != "release").then_some(&mut reader),
                    TIMED_WAIT,
                    || {
                        if action == "reply" {
                            assert_serving_stopped(pid);
                        }
                    },
                );
                if early {
                    assert_child_cut_off(&fixture, &output, pid, RunMode::Models);
                } else {
                    assert_cut_off(&fixture, &output, pid);
                }
            }
            assert!(!is_mounted(&fixture.mount).unwrap(), "{action}");
            let output = request_output(reader);
            if action != "release" {
                assert_client_failed(&output);
            }
        }
        assert!(!is_mounted(&fixture.mount).unwrap(), "{action}");
    }
}

#[test]
#[ignore = "requires root and fixture-owned private Linux mount and PID namespaces"]
fn destroy_reply_is_subject_to_the_mark() {
    let fixture = Fixture::new();
    let clock = SystemClock::polling();
    let now = clock.boot().unwrap().as_nanos();
    let (test, device) = UnixDatagram::pair().unwrap();
    test.set_read_timeout(Some(WITNESS_WAIT)).unwrap();
    let (reader, writer) = io::pipe().unwrap();
    let child = timed_child(
        &fixture,
        "destroy",
        [0, 14, 16].map(|seconds| (now + seconds * 1_000_000_000).to_string()),
        Stdio::from(OwnedFd::from(device)),
        Stdio::from(reader),
    );
    test.send(&init(7, 23)).unwrap();
    let mut reply = [0; 128];
    let length = test.recv(&mut reply).unwrap();
    assert!(length > 16, "missing INIT payload");
    assert_eq!(&reply[4..16], &[0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0]);
    let destroy = frame_for(Opcode::Destroy as u32, 2, 0, UID, &[]);
    test.send(&destroy).unwrap();
    fixture.wait_for("held");
    let output = output_for(child, TIMED_WAIT);
    drop(writer);
    assert_eq!(output.status.signal(), Some(6), "{output:?}");
    assert!(!output.status.core_dumped());
    test.set_nonblocking(true).unwrap();
    assert_eq!(
        test.recv(&mut reply).unwrap_err().kind(),
        io::ErrorKind::WouldBlock
    );
}

#[test]
#[ignore = "requires root and fixture-owned private Linux mount and PID namespaces"]
fn outside_unmount_observes_the_last_request_and_run_verdict() {
    let fixture = Fixture::new();
    let parent = timed_parent(&fixture, "destroy");
    fixture.wait_until_mounted();
    let pid = witnessed_pid(&fixture, "child-pid");
    let read = request_output(fixture.stat());
    assert!(read.status.success(), "{read:?}");
    fixture.wait_for("mounted");
    let mut unmount_cmd = Command::new("/usr/bin/umount");
    unmount_cmd
        .args(["--internal-only", "--no-canonicalize", "--"])
        .arg(&fixture.mount);
    let unmount = fixture.spawn(&mut unmount_cmd, false, false);
    let output = output_for(parent, TIMED_WAIT);
    let detached = observe_detached_before_end(&fixture);
    let unmount = output_for(unmount, TIMED_WAIT);
    let last = fs::read_to_string(fixture.signals.join("last-opcode")).unwrap();
    let opcode = last.parse().ok().and_then(Opcode::from_u32);
    let held = fixture.signals.join("held").exists();
    println!("outside unmount: last request {last} ({opcode:?}), held reply {held}, {unmount:?}");
    if held {
        assert_eq!(opcode, Some(Opcode::Destroy));
        assert_cut_off_with(detached, &output, pid);
    } else {
        assert!(unmount.status.success(), "{unmount:?}");
        assert!(output.status.success(), "{output:?}");
    }
    assert!(!is_mounted(&fixture.mount).unwrap());
}

/// An orphan can be observed as a zombie before the namespace init reaps it.
pub(super) fn process_ended(pid: impl std::fmt::Display) -> bool {
    read_proc_status(pid)
        .is_none_or(|status| status.lines().any(|line| line.starts_with("State:\tZ")))
}

#[track_caller]
fn assert_serving_stopped(pid: u32) {
    let status = read_proc_status(pid);
    assert!(
        status
            .as_deref()
            .is_some_and(|status| { status.lines().any(|line| line.starts_with("State:\tT")) }),
        "serving child {pid} was not stopped before the mark: {status:?}"
    );
}

pub(super) fn witnessed_pid(fixture: &Fixture, name: &str) -> u32 {
    let path = fixture.signals.join(name);
    let mut pid = None;
    assert!(
        poll_awake(WITNESS_WAIT, || {
            pid = fs::read_to_string(&path)
                .ok()
                .and_then(|value| value.parse().ok());
            pid.is_some()
        }),
        "missing fixture PID {name}, {:?} left to mark",
        fixture.mark_left()
    );
    pid.unwrap()
}

#[test]
fn parent_loss_inside_namespace() {
    let Ok(action) = env::var(ACTION) else { return };
    if !matches!(
        action.as_str(),
        "idle" | "reply" | "startup" | "drain" | "helper"
    ) {
        return;
    }
    let fixture = Fixture::new();
    record_mount_namespace(&fixture);
    let mut parent = timed_parent(&fixture, &action);
    fixture.wait_until_mounted();
    let pid = witnessed_pid(&fixture, "child-pid");
    let reader = timed_reader(&fixture, &action);
    let mut pending = if matches!(action.as_str(), "idle" | "helper") {
        let output = request_output(reader);
        assert!(output.status.success(), "{output:?}");
        fixture.wait_for("mounted");
        None
    } else {
        fixture.wait_for("held");
        Some(reader)
    };
    let helper = (action == "helper").then(|| witnessed_pid(&fixture, "helper-pid"));
    if let Some(reader) = &mut pending {
        assert!(
            reader.child.try_wait().unwrap().is_none(),
            "{action}: reader already ended"
        );
    }
    if let Some(pid) = helper {
        assert!(!process_ended(pid), "{action}: helper already ended");
    }
    let (timely, ..) = assert_parent_loss(&fixture, &mut parent, pid, &action);
    if let Some(pid) = helper {
        assert!(!process_ended(pid));
        assert!(send_signal(&fixture, pid, "-KILL", false).status.success());
        assert!(poll_awake(WITNESS_WAIT, || process_ended(pid)));
    }
    if let Some(reader) = pending {
        assert_client_failed(&request_output(reader));
    }
    assert!(is_mounted(&fixture.mount).unwrap());
    if !timely {
        std::process::exit(INCONCLUSIVE_PARENT_LOSS);
    }
}

/// Observes parent and child exit on one awake clock after sending SIGKILL.
pub(super) fn assert_parent_loss(
    fixture: &Fixture,
    parent: &mut CapturedChild,
    pid: u32,
    action: &str,
) -> (bool, AwakeInstant, AwakeInstant, AwakeInstant) {
    let clock = SystemClock::polling();
    assert!(!process_ended(pid));
    let kill_started = clock.awake().unwrap();
    parent.child.kill().unwrap();
    let until = awake_until(&clock, WITNESS_WAIT);
    let mut parent_exit = None;
    let mut child_exit = None;
    let mut child_alive = kill_started;
    assert!(
        poll_until(&clock, until, Duration::from_millis(1), || {
            if parent_exit.is_none()
                && let Some(status) = parent.child.try_wait().unwrap()
            {
                assert_eq!(status.signal(), Some(9));
                parent_exit = Some(clock.awake().unwrap());
            }
            if child_exit.is_none() {
                let before = clock.awake().unwrap();
                if process_ended(pid) {
                    child_exit = Some(clock.awake().unwrap());
                } else {
                    child_alive = before;
                }
            }
            parent_exit.is_some() && child_exit.is_some()
        }),
        "{action}: parent or child exit was not observed"
    );
    let parent_exit = parent_exit.unwrap();
    let child_exit = child_exit.unwrap();
    let minimum = child_alive
        .checked_duration_since(parent_exit)
        .unwrap_or(Duration::ZERO);
    let maximum = child_exit.checked_duration_since(kill_started).unwrap();
    println!("{action}: child exited between {minimum:?} and {maximum:?} after parent death");
    assert!(
        minimum <= PARENT_DEATH,
        "{action}: child exceeded the parent-loss bound"
    );
    let before_mark = clock.boot().unwrap() < fixture.sending_mark().unwrap();
    if !before_mark {
        println!("{action}: child exit could not be attributed to parent loss before the mark");
    }
    (
        before_mark && maximum <= PARENT_DEATH,
        kill_started,
        parent_exit,
        child_exit,
    )
}

/// Repeats only an observation whose bounds straddled the required interval.
#[track_caller]
pub(super) fn prove_parent_loss(action: &str, mut run: impl FnMut(u32) -> Output) {
    for attempt in 0..3 {
        let output = run(attempt);
        print!("{}", String::from_utf8_lossy(&output.stdout));
        if output.status.code() != Some(INCONCLUSIVE_PARENT_LOSS) {
            assert!(output.status.success(), "{action}: {output:?}");
            return;
        }
    }
    panic!("{action}: parent loss inconclusive after three observations");
}

#[track_caller]
pub(super) fn assert_no_detach_complaints(
    diagnostic: &str,
    extra: &[&str],
    details: std::fmt::Arguments<'_>,
) {
    for complaint in [
        "detach was not proved",
        "unconfirmed",
        "detach timed out",
        "unreaped process",
    ]
    .into_iter()
    .chain(extra.iter().copied())
    {
        assert!(!diagnostic.contains(complaint), "{details}");
    }
}

pub(super) fn run_parent_loss_attempt(
    root: &Path,
    directory: &Path,
    program: &str,
    test: &str,
    action: &str,
    namespace_args: &[&str],
) -> Output {
    let here = fs::read_link("/proc/self/ns/mnt").unwrap();
    fs::create_dir(directory).unwrap();
    fs::copy(root.join(program), directory.join(program)).unwrap();
    let mut command = Command::new("/usr/bin/unshare");
    command
        .args(["--mount", "--propagation", "private"])
        .args(namespace_args)
        .arg("--")
        .arg(env::current_exe().unwrap())
        .args(["--exact", test, "--nocapture"])
        .env(DIR, directory)
        .env(OUTSIDE, &here)
        .env(ACTION, action);
    let output = output_for(
        CapturedChild::spawn_in(root, &mut command, true, true),
        TIMED_WAIT,
    );
    if output.status.success() || output.status.code() == Some(INCONCLUSIVE_PARENT_LOSS) {
        assert_mount_namespace_released(directory);
    }
    output
}

pub(super) fn record_mount_namespace(fixture: &Fixture) {
    let namespace = fs::read_link("/proc/self/ns/mnt").unwrap();
    fs::write(
        fixture.root().join("mount-namespace"),
        namespace.as_os_str().as_encoded_bytes(),
    )
    .unwrap();
}

fn assert_mount_namespace_released(directory: &Path) {
    let namespace = fs::read(directory.join("mount-namespace")).unwrap();
    for entry in fs::read_dir("/proc").unwrap() {
        let entry = entry.unwrap();
        if !entry
            .file_name()
            .as_encoded_bytes()
            .iter()
            .all(u8::is_ascii_digit)
        {
            continue;
        }
        let pid = entry.file_name();
        let pid = pid.to_string_lossy();
        let directory = entry.path().join("task");
        let tasks = match fs::read_dir(&directory) {
            Ok(tasks) => tasks,
            // A dead leader alone cannot prove that the group's other tasks are gone.
            Err(error)
                if proc_entry_gone(&error)
                    && read_proc_status(&pid).is_none_or(|status| {
                        status.lines().any(|line| line.starts_with("State:\tZ"))
                            && status.lines().any(|line| line == "Threads:\t1")
                    }) =>
            {
                continue;
            }
            Err(error) => panic!("{}: {error}", directory.display()),
        };
        for task in tasks {
            let task = task.unwrap();
            let link = task.path().join("ns/mnt");
            match fs::read_link(&link) {
                Ok(other) => assert_ne!(
                    other.as_os_str().as_encoded_bytes(),
                    namespace,
                    "{} still holds mount namespace {}",
                    link.display(),
                    String::from_utf8_lossy(&namespace)
                ),
                Err(error) if proc_entry_gone(&error) => (),
                Err(_)
                    if process_ended(format!(
                        "{pid}/task/{}",
                        task.file_name().to_string_lossy()
                    )) => {}
                Err(error) => panic!("{}: {error}", link.display()),
            }
        }
    }
}

#[test]
#[ignore = "requires root and fixture-owned private Linux mount and PID namespaces"]
fn parent_death_ends_idle_busy_and_blocked_child_with_helper_alive() {
    let fixture = Fixture::paths();
    let root = fixture.root();
    for action in ["idle", "reply", "startup", "drain", "helper"] {
        prove_parent_loss(action, |attempt| {
            let directory = root.join(format!("{action}-{attempt}"));
            run_parent_loss_attempt(
                root,
                &directory,
                PROGRAM,
                "mount::tests::kernel::cutoff::parent_loss_inside_namespace",
                action,
                &["--pid", "--fork", "--kill-child", "--mount-proc"],
            )
        });
    }
}
