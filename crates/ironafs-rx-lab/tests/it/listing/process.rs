// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The built Linux process and both model servers in one network namespace.

use std::{
    io,
    net::{Ipv4Addr, SocketAddr, UdpSocket},
    process::{Child, Command, Output, Stdio},
    sync::atomic::{AtomicBool, Ordering},
    thread,
    time::{Duration, Instant},
};

use ironafs_proto::{fs, vl};
use ironafs_rx::packet::PACKET_MAX;
use ironafs_test_support::SeededRng;
use ironafs_time::Rng;

use super::model::{CHILD, CHILD_NAMES, FILE, Model, NAMES, Reply, VOLUME, question_packet};

const LOCAL: Ipv4Addr = Ipv4Addr::LOCALHOST;
const LOCATION: Ipv4Addr = Ipv4Addr::new(127, 0, 0, 2);
const FILESERVER: Ipv4Addr = Ipv4Addr::new(127, 0, 0, 3);
const STRANGER: Ipv4Addr = Ipv4Addr::new(127, 0, 0, 4);

/// Kills and reaps the program if a server assertion or receive fails.
struct Program(Option<Child>);

impl Drop for Program {
    fn drop(&mut self) {
        if let Some(child) = &mut self.0 {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

/// The program with its usual arguments, and its error output in a pipe.
#[expect(
    clippy::disallowed_types,
    reason = "rule 7: ignored venue tests run the program against its real clock and random source"
)]
fn program(prefix: &[&str]) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_ironafs-rx-list"));
    command.args(prefix);
    command.args([&LOCAL.to_string(), "test.invalid", VOLUME]);
    command.args([LOCATION, FILESERVER].map(|address| address.to_string()));
    command.stdin(Stdio::null()).stderr(Stdio::piped());
    command
}

#[track_caller]
fn serve(socket: &UdpSocket, local: SocketAddr, model: &mut Model, through: usize) {
    let mut bytes = [0; 2048];
    while model.calls < through || model.awaiting_ack() {
        let (len, source) = socket.recv_from(&mut bytes).unwrap();
        assert_eq!(source, local);
        for reply in model.receive(socket.local_addr().unwrap().port(), &bytes[..len]) {
            assert_eq!(socket.send_to(&reply, source).unwrap(), reply.len());
        }
    }
}

/// Drives the process's expected exchanges and verifies its socket closes.
fn run_process(prefix: &[&str], closed: bool, calls: usize, model: &mut Model) -> Output {
    let location = UdpSocket::bind((LOCATION, vl::PORT)).unwrap();
    let fileserver = UdpSocket::bind((FILESERVER, fs::PORT)).unwrap();
    for socket in [&location, &fileserver] {
        socket
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
    }
    let mut command = program(prefix);
    if closed {
        let (read, write) = io::pipe().unwrap();
        drop(read);
        command.stdout(write);
    } else {
        command.stdout(Stdio::piped());
    }
    let mut child = Program(Some(command.spawn().unwrap()));
    let client = SocketAddr::from((LOCAL, 7001));
    if calls == 1 {
        serve(&location, client, model, 1);
    } else {
        serve(&location, client, model, 2);
        serve(&fileserver, client, model, calls);
        assert_eq!(model.answers, 2);
    }
    let output = child.0.take().unwrap().wait_with_output().unwrap();
    // Rebinding gives direct evidence of process-owned socket teardown.
    let _rebound = UdpSocket::bind(client).unwrap();
    output
}

#[test]
#[ignore = "requires an isolated Linux network namespace with loopback up and UDP ports 7000, 7001 and 7003 available"]
fn process_reads_on_one_socket_and_reports_success_failures_and_closed_stdout() {
    let reported = b"suspect=1 hints=0 refused=0\n".as_slice();
    let listing_pipe =
        b"failed: writing the listing failed: Broken pipe (os error 32)\nsuspect=1 hints=0 refused=0\n"
            .as_slice();
    for (prefix, outcome, closed, calls, stderr, status) in [
        (&[][..], Reply::FirstContact, false, 5, reported, 0),
        (&[], Reply::Directory, false, 5, reported, 0),
        (
            &[],
            Reply::Missing,
            false,
            1,
            b"failed: call aborted (vl.get_entry_by_name, outcome)\nsuspect=0 hints=0 refused=0\n"
                .as_slice(),
            1,
        ),
        (&[], Reply::Directory, true, 5, listing_pipe, 1),
        (
            &["--directory", CHILD],
            Reply::Directory,
            false,
            7,
            reported,
            0,
        ),
        (
            &["--directory", CHILD],
            Reply::Directory,
            true,
            7,
            listing_pipe,
            1,
        ),
        (
            &["--directory", "missing"],
            Reply::Directory,
            false,
            5,
            b"failed: name absent\nsuspect=1 hints=0 refused=0\n",
            1,
        ),
        (&["--file", FILE], Reply::Directory, false, 9, reported, 0),
        (
            &["--file", FILE],
            Reply::Directory,
            true,
            9,
            b"failed: writing the file failed: Broken pipe (os error 32)\nsuspect=1 hints=0 refused=0\n",
            1,
        ),
        (
            &["--file", FILE],
            Reply::Directory,
            false,
            9,
            b"failed: call aborted (fs.fetch_data64, outcome)\nsuspect=1 hints=0 refused=0\n",
            1,
        ),
    ] {
        let mut model = Model::new(FILESERVER, outcome);
        let file;
        let expected = match prefix.first() {
            Some(&"--directory") => {
                model.child();
                CHILD_NAMES
            }
            Some(&"--file") => {
                model.child();
                file = model.file(1_800);
                if status == 1 && !closed {
                    model.interrupt(7, Reply::Abort);
                }
                file.as_slice()
            }
            _ => NAMES,
        };
        let output = run_process(prefix, closed, calls, &mut model);
        assert_eq!(output.status.code(), Some(status));
        assert_eq!(output.stdout, if status == 0 { expected } else { b"" });
        assert_eq!(output.stderr, stderr);
    }
    let invalid = program(&["--file", "mid.bin/.."]).output().unwrap();
    assert_eq!(invalid.status.code(), Some(1));
    assert_eq!(invalid.stdout, b"");
    assert_eq!(
        invalid.stderr,
        b"failed: missing or bad argument: PATH\nsuspect=0 hints=0 refused=0\n"
    );
}

/// What a stranger on the network keeps sending.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Flood {
    /// Any octets that are no possible start of a call.
    Noise,
    /// The same, longer than any packet of the protocol.
    Oversized,
    /// Well-formed first packets of the servers' own calls.
    Starts,
}

/// Sends more datagrams at a time than the program reads in one turn, until
/// `done`, and returns how many it sent.
fn flood(kind: Flood, socket: &UdpSocket, done: &AtomicBool) -> u32 {
    let random = SeededRng::new(5);
    let mut sent = 0;
    while !done.load(Ordering::Relaxed) {
        for _ in 0..100 {
            let mut bytes = match kind {
                Flood::Noise | Flood::Oversized => {
                    let mut size = [0; 1];
                    random.fill(&mut size).unwrap();
                    let more = if kind == Flood::Oversized {
                        PACKET_MAX + 1
                    } else {
                        0
                    };
                    vec![0; usize::from(size[0]) + more]
                }
                Flood::Starts => question_packet(1 + sent % 1_000, "213 question"),
            };
            if kind != Flood::Starts {
                random.fill(&mut bytes).unwrap();
                if let Some(packet_type) = bytes.get_mut(20) {
                    *packet_type |= 2; // Never DATA.
                }
            }
            // The program may not listen yet, or no longer.
            sent += u32::from(socket.send_to(&bytes, (LOCAL, 7001)).is_ok());
        }
        thread::sleep(Duration::from_millis(2));
    }
    sent
}

#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "rule 7: ignored venue test runs the program against its real clock and random source"
)]
#[ignore = "requires an isolated Linux network namespace with loopback up and UDP ports 7000, 7001 and 7003 available; takes two minutes"]
fn process_under_a_strangers_flood_reads_rightly_or_refuses_and_never_answers_it() {
    for (prefix, kind, silent) in [
        (&[][..], Flood::Noise, false),
        (&[], Flood::Oversized, false),
        (&[], Flood::Starts, false),
        (&[], Flood::Noise, true),
        (&[], Flood::Starts, true),
        (&["--directory", CHILD], Flood::Noise, false),
        (&["--directory", CHILD], Flood::Oversized, false),
        (&["--directory", CHILD], Flood::Starts, false),
        (&["--file", FILE], Flood::Noise, false),
        (&["--file", FILE], Flood::Oversized, false),
        (&["--file", FILE], Flood::Starts, false),
    ] {
        let servers = [(LOCATION, vl::PORT), (FILESERVER, fs::PORT)]
            .map(|address| UdpSocket::bind(address).unwrap());
        let stranger = UdpSocket::bind((STRANGER, 7001)).unwrap();
        for socket in servers.iter().chain([&stranger]) {
            socket.set_nonblocking(true).unwrap();
        }
        let done = AtomicBool::new(false);
        let mut model = Model::new(FILESERVER, Reply::Directory);
        let file;
        let expected = match prefix.first() {
            Some(&"--directory") => {
                model.child();
                CHILD_NAMES
            }
            Some(&"--file") => {
                model.child();
                file = model.file(1_800);
                file.as_slice()
            }
            _ => NAMES,
        };
        let begun = Instant::now();
        let (output, sent) = thread::scope(|scope| {
            let sender = scope.spawn(|| flood(kind, &stranger, &done));
            let spawned = program(prefix).stdout(Stdio::piped()).spawn().unwrap();
            let mut child = Program(Some(spawned));
            let mut bytes = [0; 2048];
            while child.0.as_mut().unwrap().try_wait().unwrap().is_none()
                && begun.elapsed() < Duration::from_secs(130)
            {
                for socket in &servers {
                    let Ok((len, source)) = socket.recv_from(&mut bytes) else {
                        continue;
                    };
                    let port = socket.local_addr().unwrap().port();
                    let replies = model.serve(port, &bytes[..len]);
                    for reply in replies.iter().filter(|_| !silent) {
                        socket.send_to(reply, source).unwrap();
                    }
                }
                thread::sleep(Duration::from_micros(200));
            }
            done.store(true, Ordering::Relaxed);
            let mut child = child.0.take().unwrap();
            let _ = child.kill(); // Without effect on a program that ended.
            (child.wait_with_output().unwrap(), sender.join().unwrap())
        });
        let elapsed = begun.elapsed();
        let report = String::from_utf8(output.stderr).unwrap();
        println!("{kind:?} silent={silent}: {elapsed:?}, {sent} sent, {report}");
        assert!(sent > 100, "{kind:?}");
        if output.status.code() == Some(0) {
            assert_eq!(output.stdout, expected);
            assert!(!silent);
        } else {
            assert_eq!(output.status.code(), Some(1), "{kind:?}: ended by itself");
            assert_eq!(output.stdout, b"");
            assert!(report.starts_with("failed: "), "{report}");
            assert!(silent || kind == Flood::Starts, "{kind:?}: {report}");
        }
        // Silence ends the call after a minute, and the deadline after two.
        assert!(elapsed < Duration::from_secs(if silent { 65 } else { 20 }));
        let answered = stranger.recv_from(&mut [0; 64]).map(|(len, _)| len);
        assert_eq!(answered.unwrap_err().kind(), io::ErrorKind::WouldBlock);
    }
}
