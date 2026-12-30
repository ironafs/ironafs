// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Linux adapter checks for nonblocking process control and null detach stdio.

use super::*;

const SIGKILL: i32 = 9;

#[test]
fn os_process_observes_live_process_kills_and_redirects_detach_stdio() {
    let mut command = Command::new("/usr/bin/bash");
    command.args(["-c", "exec sleep 30", "ignored"]);
    let child = detach_command(&mut command, Path::new("/tmp/ignored"), &[])
        .spawn()
        .unwrap();
    let pid = child.id();
    let mut process = OsProcess {
        label: DetachKind::ForcedLazy.label(),
        child,
    };
    assert_eq!(process.name(), format!("umount --force --lazy (pid {pid})"));
    assert_eq!(
        fs::read_link(format!("/proc/{pid}/fd/1")).unwrap(),
        Path::new("/dev/null")
    );
    assert_eq!(
        fs::read_link(format!("/proc/{pid}/fd/2")).unwrap(),
        Path::new("/dev/null")
    );
    assert!(
        process.try_wait().unwrap().is_none(),
        "live process must be observed unfinished without blocking"
    );

    process.kill().unwrap();
    let mut ended = None;
    for _ in 0..500 {
        ended = process.try_wait().unwrap();
        if ended.is_some() {
            break;
        }
        pause(Duration::from_millis(1));
    }
    assert!(
        matches!(ended, Some(ChildEnd::Failure)),
        "killed process must be observed finished: {ended:?}"
    );
    let status = process.child.try_wait().unwrap().unwrap();
    assert_eq!(
        status.signal(),
        Some(SIGKILL),
        "killed process must end with SIGKILL: {status:?}"
    );
}
