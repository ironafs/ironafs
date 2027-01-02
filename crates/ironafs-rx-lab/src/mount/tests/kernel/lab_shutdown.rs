// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Exit and detach of the idle-service Lab mount on a real device.

use ironafs_client::Server;

use super::{
    cutoff::{
        MARK_FENCE_MARGIN, assert_cut_off_with, assert_no_detach_complaints,
        observe_detached_before_end, observe_mark_exit, process_ended, remove_witnesses,
        witnessed_pid,
    },
    lab::{
        COMBINED_NOTICES, COMBINED_PROGRAM, ROUTES_PROGRAM, assert_failed_socket_run, lab_program,
        launch_socket, observe_socket_parent_loss, prove_socket_parent_loss, start_socket,
    },
    peers::Peers,
    *,
};

const WATCHER_WITNESSES: &[&str] = &["watcher-tasks", "watcher-status"];
const EXIT_WAIT: Duration = Duration::from_secs(30);
// Allow 1.010 s for the identity allowance and 10 s for the witness before the fence.
const IDLE_PROBE_WINDOW: Duration = Duration::from_secs(13);
const PARENT_LOSS: &str = "mount::tests::kernel::lab_shutdown::parent_loss_inside_namespace";

#[test]
#[ignore = "requires root, loopback UDP, and fixture-owned private Linux mount and PID namespaces"]
fn mount_lab_clean_unmount_reaps_child_and_detaches() {
    let fixture = Fixture::new();
    let peers = Peers::start();
    let parent = start_socket(&fixture, &peers, "lab-parent");
    let pid = witnessed_pid(&fixture, "child-pid");
    fixture.unmount(&[]);
    let output = output_for(parent, EXIT_WAIT);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    observe_detached_before_end(&fixture).unwrap();
    assert!(
        read_proc_status(pid).is_none(),
        "clean parent returned with child {pid} present"
    );
    let diagnostic = String::from_utf8_lossy(&output.stderr);
    assert_no_detach_complaints(&diagnostic, &[], format_args!("{output:?}"));
    peers.assert_quiet(None);
}

#[test]
#[ignore = "requires root, loopback UDP, and fixture-owned private Linux mount and PID namespaces"]
fn mount_lab_watcher_failure_serves_nothing() {
    let fixture = Fixture::new();
    assert_watcher_failures(&fixture, &Peers::start());
    mount_lab_start_failures_serve_nothing(&fixture);
}

fn assert_watcher_failures(fixture: &Fixture, peers: &Peers) {
    for (action, watchers) in [
        ("lab-parent-limit-one", 0),
        ("lab-parent-limit-two", 1),
        ("lab-parent-limit-three", 2),
    ] {
        remove_witnesses(fixture, WATCHER_WITNESSES);
        // No request is launched, and serve_lab (which starts the helper) is
        // never entered. The two successful watchers remain on their waits.
        let mut parent = Some(launch_socket(fixture, peers, action));
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let output = retained_output(&mut parent, PARENT_WAIT);
            assert_eq!(output.status.code(), Some(2), "{action}: {output:?}");
            let diagnostic = String::from_utf8_lossy(&output.stderr);
            let (tasks, status, pid) = watcher_witnesses(fixture, watchers, action, &diagnostic);
            assert!(
                status.lines().any(|line| line
                    .strip_prefix("Uid:")
                    .is_some_and(|ids| ids.split_whitespace().collect::<Vec<_>>()
                        == vec![UID.to_string(); 4])),
                "{action}: watcher-status: {status}; stderr:\n{diagnostic}"
            );
            assert!(
                read_proc_status(pid).is_none(),
                "{action}: watcher parent returned with child {pid} present; stderr:\n{diagnostic}"
            );
            assert_no_detach_complaints(
                &diagnostic,
                &[
                    "watcher observation failed",
                    "clock sample failed during detach",
                    "failed to start:",
                    "wait failed:",
                    "kill failed:",
                ],
                format_args!("{action}: {output:?}"),
            );
            println!("{action}: {tasks}{status}");
            if watchers < 2 {
                assert!(
                    diagnostic.contains("socket fixture child failed:")
                        && diagnostic.contains("(os error 11)"),
                    "{action}: {diagnostic}"
                );
            } else {
                assert!(
                    diagnostic.contains("watcher control: both started"),
                    "{action}: {diagnostic}"
                );
            }
            let child_pid_path = fixture.signals.join("child-pid");
            assert!(!child_pid_path.exists(), "{action}: startup returned");
            assert_eq!(
                peers.packet_count(),
                0,
                "{action}: peer traffic during refused startup"
            );
            assert!(
                !is_mounted(&fixture.mount).unwrap(),
                "{action}: mount still present after failed startup"
            );
        }));
        fixture.cleanup([parent]);
        if let Err(failure) = result {
            eprintln!("{action}: watcher run failed");
            std::panic::resume_unwind(failure);
        }
    }
}

#[track_caller]
fn watcher_witnesses(
    fixture: &Fixture,
    watchers: usize,
    action: &str,
    diagnostic: &str,
) -> (String, String, u32) {
    let read = |name| {
        fs::read_to_string(fixture.signals.join(name))
            .unwrap_or_else(|error| panic!("{action}: {name}: {error}; stderr:\n{diagnostic}"))
    };
    let tasks = read("watcher-tasks");
    let details = format!("{action}: watcher-tasks: {tasks}; stderr:\n{diagnostic}");
    assert_eq!(tasks.lines().count(), watchers + 1, "{details}");
    let has = |name| tasks.lines().any(|task| task == name);
    assert_eq!(has("mount-parent"), watchers >= 1, "{details}");
    assert_eq!(has("mount-mark"), watchers == 2, "{details}");
    let status = read("watcher-status");
    let pid = status
        .lines()
        .find_map(|line| line.strip_prefix("Pid:"))
        .and_then(|pid| pid.trim().parse().ok())
        .filter(|pid| *pid != 0)
        .unwrap_or_else(|| {
            panic!("{action}: malformed watcher PID: {status}; stderr:\n{diagnostic}")
        });
    (tasks, status, pid)
}

fn mount_lab_start_failures_serve_nothing(fixture: &Fixture) {
    use std::net::{Ipv4Addr, UdpSocket};

    fs::write(fixture.root().join("file-target"), b"regular file").unwrap();
    for (action, target, status, diagnostic, child, notice) in [
        (
            "lab-missing-target",
            "missing-target",
            1,
            "(os error 2)",
            false,
            false,
        ),
        (
            "lab-file-target",
            "file-target",
            1,
            "(os error 20)",
            false,
            true,
        ),
        (
            "lab-missing-child",
            "mount",
            2,
            "failed to execute",
            false,
            true,
        ),
        ("lab-port-taken", "mount", 2, "(os error 98)", true, false),
        (
            "lab-helper-limit",
            "mount",
            2,
            "mount service failed:",
            true,
            false,
        ),
        (
            "lab-peer-refused",
            "mount",
            2,
            "mount service failed: the server's reply cannot be carried",
            true,
            false,
        ),
        ("lab-spawn-error", "mount", 1, "(os error 2)", false, true),
    ] {
        let peers = Peers::start();
        let occupied = (action == "lab-port-taken")
            .then(|| UdpSocket::bind((Ipv4Addr::LOCALHOST, crate::CALLBACK_PORT)).unwrap());
        let peer_refuses = action == "lab-peer-refused";
        if peer_refuses {
            peers.refuse_start(Server::Location);
        }

        let row = Fixture {
            mount: fixture.root().join(target),
            signals: fixture.signals.clone(),
            outside: fixture.outside.clone(),
        };
        if action == "lab-helper-limit" {
            remove_witnesses(&row, WATCHER_WITNESSES);
        }
        observe_failed_start(&row, &peers, action, |output| {
            assert_failed_start(&row.mount, &peers, output, status, peer_refuses);
            let stderr = String::from_utf8_lossy(&output.stderr);
            assert!(stderr.contains(diagnostic), "{action}: {stderr}");
            assert_eq!(
                stderr.contains("using real servers"),
                notice,
                "{action}: {stderr}"
            );
            assert_eq!(
                stderr.contains("not authenticated"),
                action != "lab-missing-target",
                "{action}: {stderr}"
            );
            let witnessed = row.signals.join("child-pid");
            assert_eq!(witnessed.exists(), child, "{action}: {stderr}");
            if child {
                let pid = witnessed_pid(&row, "child-pid");
                assert!(
                    read_proc_status(pid).is_none(),
                    "{action}: child {pid} is still present"
                );
                observe_detached_before_end(&row).unwrap();
                if action == "lab-helper-limit" {
                    assert_helper_failed(&row, pid, &stderr);
                }
                for name in ["child-pid", "mark", "end"] {
                    fs::remove_file(row.signals.join(name)).unwrap();
                }
            }
        });
        drop(occupied);
    }
}

#[track_caller]
fn assert_helper_failed(fixture: &Fixture, pid: u32, stderr: &str) {
    assert!(stderr.contains("(os error 11)"), "{stderr}");
    let (_, status, recorded_pid) = watcher_witnesses(fixture, 2, "lab-helper-limit", stderr);
    assert_eq!(recorded_pid, pid, "{status}");
}

#[test]
#[ignore = "requires root, loopback UDP, and fixture-owned private Linux mount and PID namespaces"]
fn mount_lab_descriptor_limits_refuse_start_before_service() {
    let fixture = Fixture::new();
    for (action, limit) in [("lab-device-dup-limit", 6), ("lab-stop-channel-limit", 7)] {
        remove_witnesses(&fixture, &["child-pid", "mark", "end", "fd-limit"]);
        let peers = Peers::start();
        observe_failed_start(&fixture, &peers, action, |output| {
            let diagnostic = String::from_utf8_lossy(&output.stderr);
            let layout =
                fs::read_to_string(fixture.signals.join("fd-limit")).unwrap_or_else(|error| {
                    panic!(
                        "{action}: fd-limit: {error}; status: {}; stderr:\n{diagnostic}",
                        output.status
                    )
                });
            let (limits, descriptors) = layout.split_once('\n').unwrap();
            assert_eq!(
                limits.split_whitespace().collect::<Vec<_>>(),
                [limit.to_string(), limit.to_string(), "files".to_string()]
            );
            assert_eq!(descriptors, "0 1 2 3 4\n", "{action}");
            assert_eq!(
                output.status.code(),
                Some(2),
                "{action}: startup failure must fail the run"
            );
            assert!(
                diagnostic.contains("socket fixture child failed:")
                    && diagnostic.contains("(os error 24)"),
                "{action}: {diagnostic}"
            );
            assert_failed_start(&fixture.mount, &peers, output, 2, false);
            let pid = witnessed_pid(&fixture, "child-pid");
            assert!(
                read_proc_status(pid).is_none(),
                "{action}: child {pid} still present"
            );
            observe_detached_before_end(&fixture).unwrap();
        });
    }
}

#[test]
#[ignore = "requires root, loopback UDP, and fixture-owned private Linux mount and PID namespaces"]
fn mount_lab_root_refusal_after_location_fails_and_detaches() {
    let fixture = Fixture::new();
    let peers = Peers::start();
    peers.refuse_start(Server::File);
    observe_failed_start(&fixture, &peers, "lab-parent", |output| {
        let status = output.status;
        let diagnostic = String::from_utf8_lossy(&output.stderr);
        assert_eq!(
            status.code(),
            Some(2),
            "root refusal must fail the run\nstatus: {status}; stderr:\n{diagnostic}"
        );
        assert!(
            diagnostic.contains("mount service failed: the server's reply cannot be carried"),
            "status: {status}; stderr:\n{diagnostic}"
        );
        peers.assert_startup_refusal_exchange(Server::File);
        assert_no_detach_complaints(&diagnostic, &[], format_args!("{output:?}"));
        let pid = witnessed_pid(&fixture, "child-pid");
        assert!(read_proc_status(pid).is_none(), "child {pid} still present");
        observe_detached_before_end(&fixture).unwrap();
    });
}

#[track_caller]
fn observe_failed_start(
    fixture: &Fixture,
    peers: &Peers,
    action: &str,
    assert_parent: impl FnOnce(&Output),
) {
    let missing_launcher = action == "lab-spawn-error";
    let mut launcher_bind = None;
    let (mut parent, mut request) = (None, None);
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        if missing_launcher {
            // A missing payload fails inside setpriv. A missing interpreter on
            // setpriv itself makes the timed parent's Command::spawn fail.
            let launcher = fixture.root().join("missing-interpreter-script");
            let missing = fixture.root().join("missing-interpreter");
            fs::write(&launcher, format!("#!{}\n", missing.display())).unwrap();
            fs::set_permissions(&launcher, fs::Permissions::from_mode(0o755)).unwrap();
            launcher_bind = Some(FixtureBind::attach(
                fixture,
                &launcher,
                Path::new("/usr/bin/setpriv"),
            ));
        }

        let parent_wait = if matches!(action, "lab-missing-target" | "lab-file-target") {
            WITNESS_WAIT
        } else {
            EXIT_WAIT
        };
        let clock = SystemClock::polling();
        let deadline = awake_until(&clock, parent_wait);
        parent = Some(launch_socket(
            fixture,
            peers,
            match action {
                "lab-port-taken" | "lab-peer-refused" => "lab-parent",
                _ => action,
            },
        ));
        let launch_probe = || {
            let one = fixture.mount.join("one");
            super::acceptance::launch(fixture, UID, GID, "/usr/bin/cat", &[one.as_os_str()])
        };
        // child-pid precedes helper creation, so defer the same-UID probe until
        // parent exit to leave the three RLIMIT_NPROC slots to the child and watchers.
        if !missing_launcher && action != "lab-helper-limit" {
            assert!(
                poll_until(
                    &clock,
                    deadline.min(awake_until(&clock, WITNESS_WAIT)),
                    Duration::from_millis(5),
                    || is_mounted(&fixture.mount).unwrap()
                        || parent.as_mut().unwrap().child.try_wait().unwrap().is_some()
                ),
                "{action}: neither mounted nor exited"
            );
            request = Some(launch_probe());
        }
        let remaining = deadline
            .checked_duration_since(clock.awake().unwrap())
            .unwrap_or_default();
        let output = retained_output(&mut parent, remaining);
        if let Some(bind) = &launcher_bind {
            bind.unbind();
            launcher_bind = None;
        }
        if request.is_none() {
            request = Some(launch_probe());
        }

        // The client's exit can be observed while the peer fence is running.
        let request_deadline = awake_until(&clock, WITNESS_WAIT);
        assert_parent(&output);
        let mut ended = || {
            request
                .as_mut()
                .unwrap()
                .child
                .try_wait()
                .unwrap()
                .is_some()
        };
        assert!(
            ended() || poll_until(&clock, request_deadline, Duration::from_millis(5), ended),
            "{action}: request did not end; parent: {output:?}"
        );
        assert_client_failed(&output_for(request.take().unwrap(), WITNESS_WAIT));
    }));
    if let Err(failure) = result {
        fixture.cleanup([parent, request]);
        std::panic::resume_unwind(failure);
    }
}

#[track_caller]
fn assert_failed_start(
    target: &Path,
    peers: &Peers,
    output: &Output,
    status: i32,
    peer_refuses: bool,
) {
    assert_eq!(output.status.code(), Some(status), "{target:?}: {output:?}");
    assert!(!is_mounted(target).unwrap(), "{target:?}: {output:?}");
    let diagnostic = String::from_utf8_lossy(&output.stderr);
    assert_no_detach_complaints(
        &diagnostic,
        &[
            "clock sample failed during detach",
            "failed to start:",
            "wait failed:",
            "kill failed:",
        ],
        format_args!("{target:?}: {output:?}"),
    );
    if peer_refuses {
        peers.assert_startup_refusal_exchange(Server::Location);
    } else {
        assert_eq!(peers.packet_count(), 0, "{target:?}: {output:?}");
    }
}

#[test]
#[ignore = "requires root, loopback UDP, and fixture-owned private Linux mount and PID namespaces"]
fn mount_lab_sigterm_is_a_failed_run_and_detaches() {
    let fixture = Fixture::new();
    let peers = Peers::start();
    let parent = start_socket(&fixture, &peers, "lab-parent");
    let pid = witnessed_pid(&fixture, "child-pid");
    assert!(
        !process_ended(pid),
        "serving child {pid} exited before SIGTERM"
    );
    assert!(send_signal(&fixture, pid, "-TERM", true).status.success());
    assert_failed_socket_run(&fixture, &output_for(parent, EXIT_WAIT), pid);
    peers.assert_quiet(None);
}

#[test]
#[ignore = "requires root, loopback UDP, and fixture-owned private Linux mount and PID namespaces"]
fn mount_lab_rejected_device_write_fails_after_outside_unmount() {
    let fixture = Fixture::new();
    let peers = Peers::start();
    let parent = start_socket(&fixture, &peers, "lab-parent");
    let pid = witnessed_pid(&fixture, "child-pid");
    let request = peers.hold_file_read(&fixture, pid);

    // The peer holds the RPC reply until the forced unmount has aborted the
    // kernel request. The Lab child then attempts the real device write.
    fixture.outside_unmount();
    assert_client_failed(&output_for(request, WITNESS_WAIT));
    assert!(
        !process_ended(pid),
        "serving process ended before the peer replied"
    );
    peers.resume_file();

    let output = output_for(parent, EXIT_WAIT);
    assert_failed_socket_run(&fixture, &output, pid);
    let diagnostic = String::from_utf8_lossy(&output.stderr);
    assert!(
        diagnostic.contains("UnacceptedWrite, closing clean: true, writes accepted: false"),
        "{diagnostic}"
    );
    peers.assert_quiet(None);
}

fn check_mark(after_answer: bool) {
    let fixture = Fixture::new();
    let mut peers = Peers::start();
    let parent = start_socket(&fixture, &peers, "lab-parent-short");
    let pid = witnessed_pid(&fixture, "child-pid");
    let mark = fixture.sending_mark().unwrap();
    let deadline = BootDeadline::at(mark);
    let clock = SystemClock::polling();
    let idle = after_answer.then(|| {
        assert!(poll_awake(EXIT_WAIT, || deadline
            .remaining(clock.boot().unwrap())
            <= IDLE_PROBE_WINDOW));
        let idle = peers.witness_idle_callback_answer(Some(deadline));
        let left = deadline.remaining(clock.boot().unwrap());
        assert!(
            left > MARK_FENCE_MARGIN,
            "idle answer was not witnessed before the mark fence: {left:?} left to the mark"
        );
        println!("idle callback answer witnessed with {left:?} left to the mark");
        idle
    });
    let (output, before, until) = observe_mark_exit(parent, pid, mark, None, EXIT_WAIT, || {
        peers.fence_before_mark(mark);
    });
    let detach_proof = observe_detached_before_end(&fixture);
    let detached = clock.awake().unwrap();
    assert!(detached < until, "detach proof exceeded the fixture budget");
    assert_cut_off_with(detach_proof, &output, pid);
    let last_packet = peers.assert_quiet(Some(mark));
    if let Some(idle) = idle {
        peers.assert_callback_exchange(idle, false);
    }
    println!(
        "mark boot ns {}, last live observation awake ns {}, detach proved awake ns {}, last peer packet awake ns {}",
        mark.as_nanos(),
        before.as_nanos(),
        detached.as_nanos(),
        last_packet.as_nanos()
    );
}

#[test]
#[ignore = "requires root, loopback UDP, and fixture-owned private Linux mount and PID namespaces"]
fn mount_lab_mark_ends_idle_child_and_detaches() {
    check_mark(false);
}

#[test]
#[ignore = "requires root, loopback UDP, and fixture-owned private Linux mount and PID namespaces"]
fn mount_lab_mark_ends_child_after_idle_answer_and_detaches() {
    check_mark(true);
}

#[test]
fn parent_loss_inside_namespace() {
    let after_answer = match env::var(ACTION).as_deref() {
        Ok("lab-parent-loss-idle") => false,
        Ok("lab-parent-loss-after-answer") => true,
        _ => return,
    };
    let fixture = Fixture::new();
    let peers = Peers::start();
    let parent = start_socket(&fixture, &peers, "lab-parent");
    let pid = witnessed_pid(&fixture, "child-pid");
    let idle = after_answer.then(|| peers.witness_idle_callback_answer(None));
    observe_socket_parent_loss(
        &fixture,
        &peers,
        parent,
        pid,
        "Lab mount",
        None,
        |kill_started, parent_exit, child_exit, last_packet| {
            if let Some(idle) = idle {
                peers.assert_callback_exchange(idle, false);
            }
            println!(
                "awake ns: SIGKILL {}, parent exit {}, child exit {}, last peer packet {}; both peers quiet after exit",
                kill_started.as_nanos(),
                parent_exit.as_nanos(),
                child_exit.as_nanos(),
                last_packet.as_nanos()
            );
        },
    );
}

#[test]
#[ignore = "requires root, loopback UDP, and fixture-owned private Linux mount and PID namespaces"]
fn mount_lab_parent_death_ends_idle_child_and_releases_namespace() {
    prove_socket_parent_loss("idle Lab mount", PARENT_LOSS, "lab-parent-loss-idle");
}

#[test]
#[ignore = "requires root, loopback UDP, and fixture-owned private Linux mount and PID namespaces"]
fn mount_lab_parent_death_ends_child_after_idle_answer_and_releases_namespace() {
    prove_socket_parent_loss(
        "Lab mount after idle answer",
        PARENT_LOSS,
        "lab-parent-loss-after-answer",
    );
}

#[test]
#[ignore = "requires root, loopback UDP, and fixture-owned private Linux mount and PID namespaces"]
fn kept_routes_outside_unmount_succeeds_and_signal_fails() {
    fixed_trial_shutdown(
        ROUTES_PROGRAM,
        [
            "mount mode: kept volume routes",
            "mount mode: kept volume routes (serving child)",
        ],
    );
}

#[test]
#[ignore = "requires root, loopback UDP, and fixture-owned private Linux mount and PID namespaces"]
fn combined_outside_unmount_succeeds_and_signal_fails() {
    fixed_trial_shutdown(COMBINED_PROGRAM, COMBINED_NOTICES);
}

fn fixed_trial_shutdown(program: &str, [parent_notice, child_notice]: [&str; 2]) {
    let fixture = Fixture::new();
    for signal in [false, true] {
        let peers = Peers::start();
        let mut parent = Some(fixture.spawn(
            &mut lab_program(&fixture, &peers, IDS, None, program),
            true,
            true,
        ));
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            fixture.wait_until_mounted();
            let parent_pid = parent.as_ref().unwrap().child.id();
            let mut pid = None;
            assert!(
                poll_awake(WITNESS_WAIT, || {
                    pid = fs::read_to_string(format!(
                        "/proc/{parent_pid}/task/{parent_pid}/children"
                    ))
                    .ok()
                    .and_then(|children| children.trim().parse::<u32>().ok());
                    pid.is_some()
                }),
                "serving child was not started"
            );
            let pid = pid.unwrap();
            let output = request_output(fixture.stat());
            assert!(output.status.success(), "{output:?}");
            if signal {
                let sent = send_signal(&fixture, pid, "-TERM", false);
                assert!(sent.status.success(), "{sent:?}");
            } else {
                fixture.unmount(&[]);
            }
            let output = retained_output(&mut parent, EXIT_WAIT);
            assert_eq!(output.status.code(), Some(i32::from(signal)), "{output:?}");
            assert!(!is_mounted(&fixture.mount).unwrap());
            assert!(
                read_proc_status(pid).is_none(),
                "serving child remained present"
            );
            let diagnostic = String::from_utf8_lossy(&output.stderr);
            let mut lines = diagnostic.lines();
            assert_eq!(
                lines.next(),
                Some(parent_notice),
                "missing parent mode notice: {output:?}"
            );
            assert!(
                lines.any(|line| line == child_notice),
                "missing serving child mode notice: {output:?}"
            );
            assert_no_detach_complaints(
                &diagnostic,
                &[
                    "cut off",
                    "clock sample failed during detach",
                    "failed to start:",
                    "wait failed:",
                    "kill failed:",
                ],
                format_args!("detach complaint or cutoff: {output:?}"),
            );
            peers.assert_quiet(None);
        }));
        fixture.cleanup([parent]);
        if let Err(failure) = result {
            std::panic::resume_unwind(failure);
        }
    }
}
