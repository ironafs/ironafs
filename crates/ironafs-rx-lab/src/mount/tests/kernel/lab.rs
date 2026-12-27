// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Kernel mounts against model servers reached only through loopback sockets.

use ironafs_time::BootInstant;

use super::{
    acceptance::{assert_success, client, launch, names},
    cutoff::{PROGRAM, assert_cut_off, assert_parent_loss, process_ended, witnessed_pid},
    peers::{Peers, SOCKET_BYTES},
    *,
};
use crate::{
    model::VOLUME,
    mount::{RunMode, RunVerdict, linux::run_timed_parent},
};

const SOCKET_CHILD: &str = "mount-socket-child";
const CELL: &str = "test.invalid";
const SHORT_PARENT: &str = "mount::tests::kernel::lab::short_parent";
const PARENT_LOSS: &str = "mount::tests::kernel::lab::socket_parent_loss_inside_namespace";

fn lab_parent(fixture: &Fixture, peers: &Peers) -> Child {
    Command::new(fixture.mount.parent().unwrap().join(PROGRAM))
        .arg("mount-lab")
        .arg(&fixture.mount)
        .arg(&fixture.outside)
        .args([UID.to_string(), GID.to_string()])
        .args([CELL, VOLUME])
        .args(peers.endpoints())
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap()
}

fn start_short(fixture: &Fixture, peers: &Peers) -> Child {
    fs::write(fixture.signals.join("peers"), peers.endpoints().join("\n")).unwrap();
    let mut parent = test_command(SHORT_PARENT)
        .env(ACTION, "socket-parent")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    fixture.wait_until_mounted();
    let output = request_output(fixture.stat());
    assert!(output.status.success(), "{output:?}");
    assert_no_device_in_parent(&mut parent, Duration::from_secs(2));
    parent
}

#[test]
fn short_parent() {
    if env::var(ACTION).as_deref() != Ok("socket-parent") {
        return;
    }
    let fixture = Fixture::paths();
    let peers = fs::read_to_string(fixture.signals.join("peers")).unwrap();
    let (location, file) = peers.split_once('\n').unwrap();
    let uid = UID.to_string();
    let gid = GID.to_string();
    let arguments = [
        fixture.signals.as_os_str(),
        OsStr::new(&uid),
        OsStr::new(&gid),
        OsStr::new(CELL),
        OsStr::new(VOLUME),
        OsStr::new(location),
        OsStr::new(file),
    ];
    let verdict = run_timed_parent(
        &fixture.mount,
        &fixture.outside,
        IDS,
        &fixture.mount.parent().unwrap().join(SOCKET_CHILD),
        &arguments,
        RunMode::Models,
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
fn mount_lab_lists_stats_reads_and_discards_idle_calls() {
    let fixture = Fixture::new();
    let peers = Peers::start();
    let parent = lab_parent(&fixture, &peers);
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
        "/usr/bin/stat",
        &[OsStr::new("-c"), OsStr::new("%s %a"), one.as_os_str()],
    );
    assert_success(&stat);
    assert_eq!(
        stat.stdout,
        format!("{} 644\n", SOCKET_BYTES.len()).as_bytes()
    );

    peers.queue_idle();
    let data = client("/usr/bin/cat", &[one.as_os_str()]);
    assert_success(&data);
    assert_eq!(data.stdout, SOCKET_BYTES);
    peers.assert_no_callback_answers();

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
    peers.assert_quiet(None, SystemClock::new(OsTime).awake().unwrap());
}

#[test]
#[ignore = "requires root, loopback UDP, and fixture-owned private Linux mount and PID namespaces"]
fn mark_ends_idle_and_busy_socket_mounts_and_killed_child_detaches() {
    let fixture = Fixture::new();
    let clock = SystemClock::new(OsTime);
    for action in ["idle", "busy", "killed"] {
        let peers = Peers::start();
        let parent = start_short(&fixture, &peers);
        let pid = witnessed_pid(&fixture, "child-pid");
        let nanos = fs::read_to_string(fixture.signals.join("mark"))
            .unwrap()
            .parse()
            .unwrap();
        let mark = BootInstant::from_nanos(nanos);
        let pending = (action != "idle").then(|| {
            let before = peers.silence_file();
            let request = launch(
                UID,
                GID,
                "/usr/bin/cat",
                &[fixture.mount.join("one").as_os_str()],
            );
            peers.wait_for_file_call(before, pid, request)
        });
        if action == "killed" {
            kill_serving_process(&fixture);
            let output = output_for(parent, WITNESS_WAIT);
            assert_eq!(output.status.code(), Some(2), "{output:?}");
        } else {
            assert_cut_off(&output_for(parent, WITNESS_WAIT));
        }
        let exited = clock.awake().unwrap();
        assert!(process_ended(pid));
        assert!(!is_mounted(&fixture.mount).unwrap(), "{action}");
        assert!(clock.boot().unwrap() < mark.checked_add(Duration::from_secs(2)).unwrap());
        if let Some(request) = pending {
            assert_client_failed(&request_output(request));
        }
        peers.assert_quiet(Some(mark), exited);
        for witness in ["child-pid", "mark"] {
            fs::remove_file(fixture.signals.join(witness)).unwrap();
        }
    }
}

#[test]
fn socket_parent_loss_inside_namespace() {
    if env::var(ACTION).as_deref() != Ok("socket-parent-loss") {
        return;
    }
    let fixture = Fixture::new();
    let peers = Peers::start();
    let mut parent = start_short(&fixture, &peers);
    let pid = witnessed_pid(&fixture, "child-pid");
    let before = peers.silence_file();
    let request = launch(
        UID,
        GID,
        "/usr/bin/cat",
        &[fixture.mount.join("one").as_os_str()],
    );
    let request = peers.wait_for_file_call(before, pid, request);
    let child_exit = assert_parent_loss(&mut parent, pid, "busy socket mount");
    assert_client_failed(&request_output(request));
    peers.assert_quiet(None, child_exit);
    assert!(is_mounted(&fixture.mount).unwrap());
}

#[test]
#[ignore = "requires root, loopback UDP, and fixture-owned private Linux mount and PID namespaces"]
fn killed_socket_parent_ends_the_child_and_the_namespace_releases_the_mount() {
    let fixture = Fixture::paths();
    let here = fs::read_link("/proc/self/ns/mnt").unwrap();
    let child = Command::new("/usr/bin/unshare")
        .args(["--mount", "--propagation", "private", "--"])
        .arg(env::current_exe().unwrap())
        .args(["--exact", PARENT_LOSS, "--nocapture"])
        .env(OUTSIDE, here)
        .env(ACTION, "socket-parent-loss")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let output = output_for(child, MOUNT_WAIT);
    print!("{}", String::from_utf8_lossy(&output.stdout));
    assert!(output.status.success(), "{output:?}");
    assert!(!is_mounted(&fixture.mount).unwrap());
}
