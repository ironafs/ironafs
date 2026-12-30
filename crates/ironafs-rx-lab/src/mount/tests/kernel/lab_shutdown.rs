// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Exit and detach of the idle-service Lab mount on a real device.

use super::{
    cutoff::{
        INCONCLUSIVE_PARENT_LOSS, assert_cut_off_with, assert_parent_loss,
        observe_detached_before_end, process_ended, witnessed_pid,
    },
    lab::{assert_failed_socket_run, prove_socket_parent_loss, start_socket},
    peers::Peers,
    *,
};

const EXIT_WAIT: Duration = Duration::from_secs(30);
const MARK_FENCE_MARGIN: Duration = Duration::from_secs(1);
// Allow 1.010 s for the identity allowance and 10 s for the witness before the fence.
const IDLE_PROBE_WINDOW: Duration = Duration::from_secs(13);
const PARENT_LOSS: &str = "mount::tests::kernel::lab_shutdown::parent_loss_inside_namespace";

#[test]
#[ignore = "requires root, loopback UDP, and fixture-owned private Linux mount and PID namespaces"]
fn mount_lab_sigterm_is_a_failed_run_and_detaches() {
    let fixture = Fixture::new();
    let peers = Peers::start();
    let parent = start_socket(&fixture, &peers, "lab-parent");
    let pid = witnessed_pid(&fixture, "child-pid");
    let mut command = Command::new("/usr/bin/kill");
    command.args(["-TERM", &pid.to_string()]);
    assert!(
        !process_ended(pid),
        "serving child {pid} exited before SIGTERM"
    );
    let signal = fixture.spawn(&mut command, false, true);
    assert!(bounded_output(signal).status.success());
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
    let mut parent = start_socket(&fixture, &peers, "lab-parent-short");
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
    peers.fence_before_mark(mark, MARK_FENCE_MARGIN);
    assert!(
        !process_ended(pid),
        "serving child {pid} exited by the post-fence check"
    );
    let parent_status = parent.child.try_wait().unwrap();
    assert!(
        parent_status.is_none(),
        "parent exited by the post-fence check: {parent_status:?}"
    );
    let before = clock.sample().unwrap();
    assert!(
        before.boot < mark && before.doubt.boot == 0,
        "could not prove child and parent liveness after the fence and before the mark"
    );
    let until = before
        .awake
        .checked_add(deadline.remaining(before.boot) + EXIT_WAIT)
        .unwrap();

    let output = bounded_output_while(parent, || {
        // An early serving exit can be hidden by the parent's detach wait.
        if !deadline.has_passed(clock.boot().unwrap()) && process_ended(pid) {
            assert!(
                deadline.has_passed(clock.boot().unwrap()),
                "serving child {pid} exited before the mark"
            );
        }
        clock.awake().unwrap() < until
    });
    assert!(
        clock.boot().unwrap() >= mark,
        "parent exited before the mark"
    );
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
        before.awake.as_nanos(),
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
    let mut parent = start_socket(&fixture, &peers, "lab-parent");
    let pid = witnessed_pid(&fixture, "child-pid");
    let idle = after_answer.then(|| peers.witness_idle_callback_answer(None));
    let (timely, kill_started, parent_exit, child_exit) =
        assert_parent_loss(&fixture, &mut parent, pid, "Lab mount");
    let last_packet = peers.assert_quiet(None);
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
    // The supervisor is now the only remaining process in the inner mount
    // namespace. The mount is still present there until the supervisor exits.
    assert!(is_mounted(&fixture.mount).unwrap());
    if !timely {
        std::process::exit(INCONCLUSIVE_PARENT_LOSS);
    }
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
