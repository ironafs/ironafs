// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The supervisor's own cases, against a program every test machine has:
//! the test binary itself.

use std::io::{self, Read, Write};
use std::time::Duration;

use super::{Command, Ended, run, supervise};

const CHILD_READY: &[u8] = b"supervised child ready\n";

#[test]
fn a_child_past_the_limit_is_killed_and_reported() {
    let program = std::env::current_exe().unwrap();
    let args = [
        "--ignored",
        "--exact",
        "supervisor::tests::child_waits_for_supervisor_kill",
    ]
    .map(str::to_owned);
    let supervised = run(&program, &args, b"", Duration::from_secs(1)).unwrap();
    assert_eq!(supervised.ended, Ended::OverLimit);
    assert!(
        supervised
            .trace
            .windows(CHILD_READY.len())
            .any(|bytes| bytes == CHILD_READY),
        "child did not report readiness: {:?}",
        String::from_utf8_lossy(&supervised.trace)
    );
}

#[test]
#[ignore = "subprocess fixture for the supervisor's outer limit"]
fn child_waits_for_supervisor_kill() {
    let mut stdout = io::stdout().lock();
    stdout.write_all(CHILD_READY).unwrap();
    stdout.flush().unwrap();
    loop {
        std::thread::park();
    }
}

#[test]
fn an_exit_status_the_child_never_gives_is_unknown() {
    let program = std::env::current_exe().unwrap();
    let args = vec!["--no-such-option".to_owned()];
    let supervised = run(&program, &args, b"", Duration::from_secs(30)).unwrap();
    assert!(
        matches!(supervised.ended, Ended::Unknown(Some(code)) if code != 0),
        "{:?}",
        supervised.ended
    );
}

struct BrokenTrace;

impl Read for BrokenTrace {
    fn read(&mut self, _bytes: &mut [u8]) -> io::Result<usize> {
        Err(io::ErrorKind::BrokenPipe.into())
    }
}

#[test]
fn a_child_stdout_read_error_is_a_simulator_error() {
    let child = Command::new(std::env::current_exe().unwrap())
        .arg("--list")
        .stdout(std::process::Stdio::null())
        .spawn()
        .unwrap();
    let prefix = b"trace prefix\n";
    let out = prefix.as_slice().chain(BrokenTrace);
    let supervised = supervise(child, Some(out), b"", Duration::from_secs(30)).unwrap();
    assert_eq!(
        supervised.ended,
        Ended::TraceReadError(io::ErrorKind::BrokenPipe)
    );
    assert_eq!(supervised.trace, prefix);
}
