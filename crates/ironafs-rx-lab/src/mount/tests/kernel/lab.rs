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
    mount::{LabMount, RunMode, RunVerdict, linux::run_timed_parent},
};

const SOCKET_CHILD: &str = "mount-socket-child";
const CELL: &str = "test.invalid";
const SHORT_PARENT: &str = "mount::tests::kernel::lab::short_parent";
const PARENT_LOSS: &str = "mount::tests::kernel::lab::socket_parent_loss_inside_namespace";

pub(super) const ROUTES_PROGRAM: &str = "ironafs-rx-mount-routes";
pub(super) const COMBINED_PROGRAM: &str = "ironafs-rx-mount-combined";
pub(super) const COMBINED_NOTICES: [&str; 2] = [
    "mount mode: kept directories; production promise supplier returns None",
    "mount mode: kept directories (serving child); production promise supplier returns None",
];

fn lab_command(fixture: &Fixture, peers: &Peers, ids: ChildIds, second: Option<&str>) -> Command {
    lab_program(fixture, peers, ids, second, PROGRAM)
}

pub(super) fn lab_program(
    fixture: &Fixture,
    peers: &Peers,
    ids: ChildIds,
    second: Option<&str>,
    program: &str,
) -> Command {
    let mut command = Command::new(fixture.root().join(program));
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

    lab_device_open_failure_precedes_the_notices(&fixture, &peers);
    lab_lifetime_pipe_failure_precedes_the_notices(&fixture, &peers);
}

#[track_caller]
fn lab_lifetime_pipe_failure_precedes_the_notices(fixture: &Fixture, peers: &Peers) {
    // Descriptors 0 through 2 are open. The remaining slot suffices to load
    // the program, but pipe creation needs two free descriptors.
    let lab = lab_command(fixture, peers, IDS, None);
    let mut command = Command::new("/usr/bin/prlimit");
    command
        .args(["--nofile=4:4", "--"])
        .arg(lab.get_program())
        .args(lab.get_args())
        .stdin(Stdio::null());
    let output = output_for(fixture.spawn(&mut command, true, true), WITNESS_WAIT);
    assert_lab_failed_before_notices(fixture, peers, &output, 24);
}

#[track_caller]
fn lab_device_open_failure_precedes_the_notices(fixture: &Fixture, peers: &Peers) {
    let socket = fixture.root().join("fuse.sock");
    let _listener = std::os::unix::net::UnixListener::bind(&socket).unwrap();
    let _bind = FixtureBind::attach(fixture, &socket, Path::new("/dev/fuse"));
    let mut parent = Some(fixture.spawn(&mut lab_command(fixture, peers, IDS, None), true, true));
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let output = retained_output(&mut parent, WITNESS_WAIT);
        assert_lab_failed_before_notices(fixture, peers, &output, 6);
    }));
    if let Err(failure) = result {
        fixture.cleanup([parent]);
        std::panic::resume_unwind(failure);
    }
}

#[track_caller]
fn assert_lab_failed_before_notices(fixture: &Fixture, peers: &Peers, output: &Output, errno: i32) {
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("mount failed:") && stderr.contains(&format!("(os error {errno})")),
        "{stderr}"
    );
    assert!(
        !stderr.contains("using real servers"),
        "{errno}: unexpected lab startup notice: {stderr}"
    );
    assert!(!stderr.contains("not authenticated"), "{stderr}");
    assert!(!is_mounted(&fixture.mount).unwrap());
    assert_eq!(peers.packet_count(), 0);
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
        Ok("lab-missing-target" | "lab-file-target" | "lab-missing-child" | "lab-spawn-error") => {
            (RunMode::Lab, Some(OsStr::new("--lab")), None)
        }
        Ok("lab-helper-limit") => (RunMode::Lab, Some(OsStr::new("--lab-limit-helper")), None),
        Ok("lab-device-dup-limit" | "lab-stop-channel-limit") => {
            (RunMode::Lab, Some(OsStr::new("--lab-check-fd-limit")), None)
        }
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
    let action = env::var(ACTION).unwrap();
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
    let target = match action.as_str() {
        "lab-missing-target" => fixture.root().join("missing-target"),
        "lab-file-target" => fixture.root().join("file-target"),
        _ => fixture.mount.clone(),
    };
    let executable = fixture.root().join(
        if matches!(action.as_str(), "lab-missing-child" | "lab-spawn-error") {
            "missing-child"
        } else {
            SOCKET_CHILD
        },
    );
    let launcher = if let Some(limit) = match action.as_str() {
        "lab-device-dup-limit" => Some("--nofile=6:6"),
        "lab-stop-channel-limit" => Some("--nofile=7:7"),
        _ => None,
    } {
        arguments.splice(
            0..0,
            [OsStr::new(limit), OsStr::new("--"), executable.as_os_str()],
        );
        Path::new("/usr/bin/prlimit")
    } else {
        executable.as_path()
    };
    let words = [CELL, VOLUME, location, file];
    let lab = matches!(
        action.as_str(),
        "lab-missing-target" | "lab-file-target" | "lab-missing-child" | "lab-spawn-error"
    )
    .then(|| LabMount::parse(&words).unwrap());
    let result = run_timed_parent(
        &target,
        &fixture.outside,
        IDS,
        launcher,
        &arguments,
        mode,
        lab.as_ref(),
    );
    match result {
        Err(error) => {
            eprintln!("timed mount failed: {error}");
            std::process::exit(1);
        }
        Ok(verdict) => match verdict {
            RunVerdict::Good => std::process::exit(0),
            RunVerdict::CutOff => {
                eprintln!("mount failed: cut off");
                std::process::exit(1);
            }
            RunVerdict::Failed => std::process::exit(2),
        },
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
    peers.witness_idle_reset_answer();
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
    peers.assert_callback_exchange(idle, true);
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

#[test]
#[ignore = "requires root, loopback UDP, and fixture-owned private Linux mount and PID namespaces"]
fn cold_and_repeat_listing_count_calls_through_both_programs() {
    let fixture = Fixture::new();
    let mut ordinary = None;
    for program in [PROGRAM, ROUTES_PROGRAM, COMBINED_PROGRAM] {
        let peers = Peers::start();
        let mut parent = Some(fixture.spawn(
            &mut lab_program(&fixture, &peers, IDS, None, program),
            true,
            true,
        ));
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            fixture.wait_until_mounted();
            // Startup calls are outside the listing measurements.
            let startup = peers.wait_for_root_start();
            let cold_names = names(&fixture, &fixture.mount);
            let (cold, after_cold) = peers.calls_since(startup);
            let repeat_names = names(&fixture, &fixture.mount);
            let (repeat, _) = peers.calls_since(after_cold);
            assert_eq!(cold_names, repeat_names);
            assert_eq!(cold_names.len(), 10);
            eprintln!("{program} cold {cold:?}, repeat {repeat:?}");
            // The page and EOF use two fetches and one fitted kind batch.
            // The system's ls can add status-only requests. All listings
            // must match the ordinary cold status count, with a minimum of five.
            let (status_calls, cold_pairs, repeat_pairs) = if program == PROGRAM {
                let status_calls = cold.get(&132).copied().unwrap_or_default();
                assert!(
                    status_calls >= 5,
                    "{program} cold listing has only {status_calls} status calls"
                );
                ordinary = Some((cold_names, status_calls));
                (status_calls, status_calls, status_calls)
            } else {
                let (ordinary_names, status_calls) =
                    ordinary.as_ref().expect("ordinary program runs first");
                assert_eq!(ordinary_names, &cold_names);
                (*status_calls, 1, 0)
            };
            let expected = |pairs| {
                let mut calls = std::collections::BTreeMap::from([
                    (132, status_calls),
                    (65_536, 1),
                    (65_537, 2),
                ]);
                if pairs != 0 {
                    calls.extend([(527, pairs), (533, pairs)]);
                }
                calls
            };
            assert_eq!(
                cold,
                expected(cold_pairs),
                "{program} cold listing procedure counts"
            );
            assert_eq!(
                repeat,
                expected(repeat_pairs),
                "{program} repeat listing procedure counts"
            );
            fixture.unmount(&[]);
            let output = retained_output(&mut parent, WITNESS_WAIT);
            assert!(output.status.success(), "{output:?}");
            let stderr = String::from_utf8(output.stderr).unwrap();
            let lines = stderr.lines().collect::<Vec<_>>();
            if program == ROUTES_PROGRAM {
                assert_eq!(lines.first(), Some(&"mount mode: kept volume routes"));
                assert!(lines.contains(&"mount mode: kept volume routes (serving child)"));
            } else if program == COMBINED_PROGRAM {
                assert_eq!(lines.first(), Some(&COMBINED_NOTICES[0]));
                assert!(lines.contains(&COMBINED_NOTICES[1]));
            } else {
                assert!(!stderr.contains("mount mode:"));
            }
            assert!(!is_mounted(&fixture.mount).unwrap());
        }));
        fixture.cleanup([parent]);
        if let Err(failure) = result {
            std::panic::resume_unwind(failure);
        }
    }
}
