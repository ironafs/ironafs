// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Kernel mounts against model servers reached only through loopback sockets.

use super::{
    acceptance::{assert_success, client, launch, names},
    cutoff::{
        INCONCLUSIVE_PARENT_LOSS, PROGRAM, TIMED_WAIT, assert_child_cut_off,
        assert_detached_before_end, assert_no_detach_complaints, assert_parent_loss,
        observe_mark_exit, process_ended, prove_parent_loss, record_mount_namespace,
        run_parent_loss_attempt, witnessed_pid,
    },
    peers::{Peers, SOCKET_BYTES},
    *,
};
use crate::{
    model::{SECOND_VOLUME, VOLUME},
    mount::{RunMode, RunVerdict, linux::run_timed_parent},
};

const SOCKET_CHILD: &str = "mount-socket-child";
const CELL: &str = "test.invalid";
const SHORT_PARENT: &str = "mount::tests::kernel::lab::short_parent";
const PARENT_LOSS: &str = "mount::tests::kernel::lab::socket_parent_loss_inside_namespace";

fn lab_command(fixture: &Fixture, peers: &Peers, ids: ChildIds, second: Option<&str>) -> Command {
    let mut command = Command::new(fixture.mount.parent().unwrap().join(PROGRAM));
    command
        .arg("mount-lab")
        .arg(&fixture.mount)
        .arg(&fixture.outside)
        .args([ids.uid.to_string(), ids.gid.to_string()])
        .args([CELL, VOLUME])
        .args(second)
        .args(peers.endpoints())
        .stdin(Stdio::null());
    command
}

#[test]
#[ignore = "requires root, loopback UDP, and fixture-owned private Linux mount and PID namespaces"]
fn lab_notice_follows_validation() {
    let fixture = Fixture::new();
    let peers = Peers::start();
    fixture.mount_tmpfs();
    for (ids, reason) in [
        (ChildIds { uid: 0, gid: GID }, "root child id"),
        (IDS, "mountpoint is already mounted"),
    ] {
        let output = output_for(
            fixture.spawn(&mut lab_command(&fixture, &peers, ids, None), true, true),
            WITNESS_WAIT,
        );
        assert_eq!(output.status.code(), Some(1), "{output:?}");
        let diagnostic = String::from_utf8_lossy(&output.stderr);
        assert!(diagnostic.contains(reason), "{diagnostic}");
        assert!(!diagnostic.contains("using real servers"), "{diagnostic}");
    }
    assert!(is_mounted(&fixture.mount).unwrap());
    fixture.outside_unmount();

    // When neither startup diagnostic can be written, the mount must fail.
    let full = OpenOptions::new().write(true).open("/dev/full").unwrap();
    let mut command = lab_command(&fixture, &peers, IDS, None);
    command.stderr(Stdio::from(full));
    let parent = fixture.spawn(&mut command, true, false);
    assert_eq!(output_for(parent, WITNESS_WAIT).status.code(), Some(1));
    assert!(!is_mounted(&fixture.mount).unwrap());
}

pub(super) fn start_socket(fixture: &Fixture, peers: &Peers, action: &str) -> CapturedChild {
    let mut parent = launch_socket(fixture, peers, action);
    fixture.wait_until_mounted();
    let output = request_output(fixture.stat());
    assert!(
        output.status.success(),
        "{output:?}, {:?} left to mark",
        fixture.mark_left()
    );
    assert_no_device_in_parent(&mut parent, WITNESS_WAIT);
    parent
}

pub(super) fn launch_socket(fixture: &Fixture, peers: &Peers, action: &str) -> CapturedChild {
    fs::write(fixture.signals.join("peers"), peers.endpoints().join("\n")).unwrap();
    let mut command = test_command(SHORT_PARENT);
    command.env(ACTION, action).stdin(Stdio::null());
    fixture.spawn(&mut command, true, true)
}

#[test]
fn short_parent() {
    let (mode, child_option, second) = match env::var(ACTION).as_deref() {
        Ok("socket-parent") => (RunMode::Models, None, None),
        Ok("lab-parent") => (RunMode::Lab, Some(OsStr::new("--lab")), None),
        Ok("lab-parent-limit-one") => (RunMode::Lab, Some(OsStr::new("--lab-limit-one")), None),
        Ok("lab-parent-limit-three") => (RunMode::Lab, Some(OsStr::new("--lab-limit-three")), None),
        Ok("lab-parent-limit-two") => (RunMode::Lab, Some(OsStr::new("--lab-limit-two")), None),
        Ok("lab-parent-short") => (RunMode::Lab, Some(OsStr::new("--lab-early-mark")), None),
        Ok("lab-parent-crossing-short") => (
            RunMode::Lab,
            Some(OsStr::new("--lab-early-mark")),
            Some(OsStr::new(SECOND_VOLUME)),
        ),
        _ => return,
    };
    let fixture = Fixture::paths();
    let peers = fs::read_to_string(fixture.signals.join("peers")).unwrap();
    let (location, file) = peers.split_once('\n').unwrap();
    let uid = UID.to_string();
    let gid = GID.to_string();
    let mut arguments: Vec<_> = child_option.into_iter().collect();
    arguments.extend([
        fixture.signals.as_os_str(),
        OsStr::new(&uid),
        OsStr::new(&gid),
        OsStr::new(CELL),
        OsStr::new(VOLUME),
    ]);
    arguments.extend(second);
    arguments.extend([OsStr::new(location), OsStr::new(file)]);
    let verdict = run_timed_parent(
        &fixture.mount,
        &fixture.outside,
        IDS,
        &fixture.mount.parent().unwrap().join(SOCKET_CHILD),
        &arguments,
        mode,
        None,
    )
    .unwrap();
    match verdict {
        RunVerdict::Good => std::process::exit(0),
        RunVerdict::CutOff => {
            eprintln!("mount failed: cut off");
            std::process::exit(1);
        }
        RunVerdict::Failed => std::process::exit(2),
    }
}

#[test]
#[ignore = "requires root, loopback UDP, and fixture-owned private Linux mount and PID namespaces"]
fn mount_lab_answers_a_fileserver_call_while_idle() {
    let fixture = Fixture::new();
    let peers = Peers::start();
    let parent = fixture.spawn(&mut lab_command(&fixture, &peers, IDS, None), true, true);
    fixture.wait_until_mounted();
    let actual = names(&fixture, &fixture.mount);
    assert_eq!(
        actual,
        [
            "empty",
            "many",
            "zero",
            "one",
            "piece",
            "pieces",
            "max",
            "oversized",
            "set-id",
            "large"
        ]
    );

    let one = fixture.mount.join("one");
    let stat = client(
        &fixture,
        "/usr/bin/stat",
        &[OsStr::new("-c"), OsStr::new("%s %a"), one.as_os_str()],
    );
    assert_success(&stat);
    assert_eq!(
        stat.stdout,
        format!("{} 644\n", SOCKET_BYTES.len()).as_bytes()
    );

    let idle = peers.witness_idle_callback_answer(None);
    let data = client(&fixture, "/usr/bin/cat", &[one.as_os_str()]);
    assert_success(&data);
    assert_eq!(data.stdout, SOCKET_BYTES);

    fixture.unmount(&[]);
    let output = output_for(parent, WITNESS_WAIT);
    assert!(output.status.success(), "{output:?}");
    let diagnostic = String::from_utf8_lossy(&output.stderr);
    let [location, file] = peers.endpoints();
    assert!(diagnostic.contains(&format!(
        "using real servers: location {location}, file {file}"
    )));
    assert!(diagnostic.contains("not authenticated"));
    assert!(!is_mounted(&fixture.mount).unwrap());
    peers.assert_quiet(None);
    peers.assert_callback_exchange(idle);
}

#[test]
#[ignore = "requires root, loopback UDP, and fixture-owned private Linux mount and PID namespaces"]
fn mark_ends_idle_and_busy_socket_mounts_and_killed_child_detaches() {
    let fixture = Fixture::new();
    for action in ["idle", "busy", "killed"] {
        let mut peers = Peers::start();
        let mode = if action == "killed" {
            "socket-parent"
        } else {
            "lab-parent-short"
        };
        let parent = start_socket(&fixture, &peers, mode);
        let pid = witnessed_pid(&fixture, "child-pid");
        let mark = fixture.sending_mark().unwrap();
        let mut pending = (action != "idle").then(|| peers.hold_file_read(&fixture, pid));
        if action == "killed" {
            kill_serving_process(&fixture);
            assert_failed_socket_run(&fixture, &output_for(parent, WITNESS_WAIT), pid);
        } else {
            let (output, ..) =
                observe_mark_exit(parent, pid, mark, pending.as_mut(), TIMED_WAIT, || {
                    peers.fence_before_mark(mark);
                });
            assert_child_cut_off(&fixture, &output, pid, RunMode::Lab);
        }
        assert!(!is_mounted(&fixture.mount).unwrap(), "{action}");
        if let Some(request) = pending {
            assert_client_failed(&request_output(request));
        }
        peers.assert_quiet(Some(mark));
        for witness in ["child-pid", "mark", "end"] {
            fs::remove_file(fixture.signals.join(witness)).unwrap();
        }
    }
}

#[track_caller]
pub(super) fn assert_failed_socket_run(fixture: &Fixture, output: &Output, pid: u32) {
    assert_eq!(output.status.code(), Some(2), "{output:?}");
    assert_detached_before_end(fixture);
    let diagnostic = String::from_utf8_lossy(&output.stderr);
    assert_no_detach_complaints(
        &diagnostic,
        &[
            "clock sample failed during detach",
            "failed to start:",
            "wait failed:",
            "kill failed:",
        ],
        format_args!("{output:?}"),
    );
    assert!(process_ended(pid), "serving child {pid} is still running");
}

#[test]
fn socket_parent_loss_inside_namespace() {
    if env::var(ACTION).as_deref() != Ok("socket-parent-loss") {
        return;
    }
    let fixture = Fixture::new();
    let peers = Peers::start();
    let parent = start_socket(&fixture, &peers, "socket-parent");
    let pid = witnessed_pid(&fixture, "child-pid");
    let request = peers.hold_file_read(&fixture, pid);
    observe_socket_parent_loss(
        &fixture,
        &peers,
        parent,
        pid,
        "busy socket mount",
        Some(request),
        |kill_started, parent_exit, child_exit, last_packet| {
            fs::write(
                fixture.signals.join("parent-loss.log"),
                format!(
            "F60 awake ns: SIGKILL {}, parent exit {} ({} since SIGKILL), child exit {} ({} since SIGKILL), last peer packet {}; both peers quiet after exit fences\n",
            kill_started.as_nanos(),
            parent_exit.as_nanos(),
            parent_exit.checked_duration_since(kill_started).unwrap().as_nanos(),
            child_exit.as_nanos(),
            child_exit.checked_duration_since(kill_started).unwrap().as_nanos(),
            last_packet.as_nanos(),
                ),
            )
            .unwrap();
        },
    );
}

pub(super) fn observe_socket_parent_loss(
    fixture: &Fixture,
    peers: &Peers,
    mut parent: CapturedChild,
    pid: u32,
    label: &str,
    pending: Option<CapturedChild>,
    report: impl FnOnce(AwakeInstant, AwakeInstant, AwakeInstant, AwakeInstant),
) {
    record_mount_namespace(fixture);
    let (timely, kill_started, parent_exit, child_exit) =
        assert_parent_loss(fixture, &mut parent, pid, label);
    if let Some(request) = pending {
        assert_client_failed(&request_output(request));
    }
    let last_packet = peers.assert_quiet(None);
    report(kill_started, parent_exit, child_exit, last_packet);
    assert!(is_mounted(&fixture.mount).unwrap());
    if !timely {
        std::process::exit(INCONCLUSIVE_PARENT_LOSS);
    }
}

#[test]
#[ignore = "requires root, loopback UDP, and fixture-owned private Linux mount and PID namespaces"]
fn killed_socket_parent_ends_the_child_and_the_namespace_releases_the_mount() {
    prove_socket_parent_loss("busy socket mount", PARENT_LOSS, "socket-parent-loss");
}

pub(super) fn prove_socket_parent_loss(label: &str, test: &str, action: &str) {
    let fixture = Fixture::paths();
    let root = fixture.root();
    prove_parent_loss(label, |attempt| {
        let directory = root.join(attempt.to_string());
        run_parent_loss_attempt(root, &directory, SOCKET_CHILD, test, action, &[])
    });
}

#[test]
#[ignore = "requires root, loopback UDP, and fixture-owned private Linux mount and PID namespaces"]
fn mount_lab_crosses_to_the_second_model_over_loopback() {
    let fixture = Fixture::new();
    let peers = Peers::start_crossing();
    let parent = fixture.spawn(
        &mut lab_command(&fixture, &peers, IDS, Some(SECOND_VOLUME)),
        true,
        true,
    );
    fixture.wait_until_mounted();
    let crossed = fixture.mount.join("left/enter");
    assert_eq!(
        names(&fixture, &crossed),
        ["one", "sub", "back", "empty", "many"],
        "loopback did not list the second root"
    );
    let output = client(&fixture, "/usr/bin/cat", &[crossed.join("one").as_os_str()]);
    assert_success(&output);
    assert_eq!(
        output.stdout, b"second-volume\n",
        "loopback did not read the second volume"
    );
    fixture.unmount(&[]);
    let output = output_for(parent, WITNESS_WAIT);
    assert!(output.status.success(), "{output:?}");
    assert!(!is_mounted(&fixture.mount).unwrap());
    peers.assert_quiet(None);
}

#[test]
#[ignore = "requires root, loopback UDP, and fixture-owned private Linux mount and PID namespaces"]
fn sending_mark_ends_a_pending_crossing_and_detaches() {
    let fixture = Fixture::new();
    let mut peers = Peers::start_crossing();
    let parent = start_socket(&fixture, &peers, "lab-parent-crossing-short");
    let crossed = fixture.mount.join("left/enter/one");
    let output = client(&fixture, "/usr/bin/cat", &[crossed.as_os_str()]);
    assert_success(&output);
    assert_eq!(
        output.stdout, b"second-volume\n",
        "initial crossing did not complete"
    );

    let pid = witnessed_pid(&fixture, "child-pid");
    let mark = fixture.sending_mark().unwrap();
    let before = peers.silence_second_entry();
    let request = launch(&fixture, UID, GID, "/usr/bin/cat", &[crossed.as_os_str()]);
    let mut request = peers.wait_for_second_entry(&fixture, before, pid, request);
    let (output, ..) = observe_mark_exit(parent, pid, mark, Some(&mut request), TIMED_WAIT, || {
        peers.fence_before_mark(mark);
    });
    assert_child_cut_off(&fixture, &output, pid, RunMode::Lab);
    assert!(!is_mounted(&fixture.mount).unwrap());
    assert_client_failed(&request_output(request));
    peers.assert_quiet(Some(mark));
}
