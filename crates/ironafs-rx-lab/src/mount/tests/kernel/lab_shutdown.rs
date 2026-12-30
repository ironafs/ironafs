// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Exit and detach of the idle-service Lab mount on a real device.

use super::{
    cutoff::{
        MARK_FENCE_MARGIN, assert_cut_off_with, assert_no_detach_complaints,
        observe_detached_before_end, observe_mark_exit, process_ended, witnessed_pid,
    },
    lab::{
        assert_failed_socket_run, launch_socket, observe_socket_parent_loss,
        prove_socket_parent_loss, start_socket,
    },
    peers::Peers,
    *,
};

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
    let peers = Peers::start();
    for (action, watchers) in [
        ("lab-parent-limit-one", 0),
        ("lab-parent-limit-two", 1),
        ("lab-parent-limit-three", 2),
    ] {
        for name in ["watcher-tasks", "watcher-status"] {
            if let Err(error) = fs::remove_file(fixture.signals.join(name)) {
                assert_eq!(error.kind(), io::ErrorKind::NotFound, "{action}");
            }
        }
        // No request is launched, and serve_lab (which starts the helper) is
        // never entered. The two successful watchers remain on their waits.
        let mut parent = Some(launch_socket(&fixture, &peers, action));
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let output = retained_output(&mut parent, PARENT_WAIT);
            assert_eq!(output.status.code(), Some(2), "{action}: {output:?}");
            let diagnostic = String::from_utf8_lossy(&output.stderr);
            let tasks =
                fs::read_to_string(fixture.signals.join("watcher-tasks")).unwrap_or_else(|error| {
                    panic!("{action}: watcher-tasks: {error}; stderr:\n{diagnostic}")
                });
            assert_eq!(
                tasks.lines().count(),
                watchers + 1,
                "{action}: watcher-tasks: {tasks}; stderr:\n{diagnostic}"
            );
            assert_eq!(
                tasks.lines().any(|s| s == "mount-parent"),
                watchers >= 1,
                "{action}: watcher-tasks: {tasks}; stderr:\n{diagnostic}"
            );
            assert_eq!(
                tasks.lines().any(|s| s == "mount-mark"),
                watchers == 2,
                "{action}: watcher-tasks: {tasks}; stderr:\n{diagnostic}"
            );
            let status = fs::read_to_string(fixture.signals.join("watcher-status")).unwrap_or_else(
                |error| panic!("{action}: watcher-status: {error}; stderr:\n{diagnostic}"),
            );
            assert!(
                status.lines().any(|line| line
                    .strip_prefix("Uid:")
                    .is_some_and(|ids| ids.split_whitespace().collect::<Vec<_>>()
                        == vec![UID.to_string(); 4])),
                "{action}: watcher-status: {status}; stderr:\n{diagnostic}"
            );
            let pid: u32 = status
                .lines()
                .find_map(|line| line.strip_prefix("Pid:"))
                .and_then(|pid| pid.trim().parse().ok())
                .filter(|pid| *pid != 0)
                .unwrap_or_else(|| {
                    panic!("{action}: malformed watcher PID: {status}; stderr:\n{diagnostic}")
                });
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
        peers.assert_callback_exchange(idle);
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
                peers.assert_callback_exchange(idle);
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
