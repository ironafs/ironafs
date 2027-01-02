// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The built Linux process and both model servers in one network namespace.

use std::{
    ffi::OsStr,
    io,
    net::{Ipv4Addr, SocketAddr, UdpSocket},
    os::unix::ffi::OsStrExt,
    process::{Child, Command, Output, Stdio},
    sync::atomic::{AtomicBool, AtomicU32, Ordering},
    thread,
    time::{Duration, Instant},
};

use ironafs_client::{ListingError, PublishError};
use ironafs_proto::{Procedure, fs, vl};
use ironafs_rx::{
    NoReplyCause, NullClass, Peer,
    packet::{Body, Frame, Header, PACKET_MAX},
};
use ironafs_test_support::SeededRng;
use ironafs_time::Rng;

use super::model::{
    CHILD, CHILD_NAMES, FILE, Model, NAMES, PIECE, RAW_NAME, Reply, VOLUME, question_packet,
};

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
fn program(prefix: impl IntoIterator<Item = impl AsRef<OsStr>>) -> Command {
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
        let replies = model.receive(socket.local_addr().unwrap().port(), &bytes[..len]);
        send_replies(socket, source, replies);
    }
}

/// Sends long replies in batches small enough for the loopback receive queue.
/// The next batch waits for the client to report the contiguous prefix.
fn send_replies(socket: &UdpSocket, client: SocketAddr, mut replies: Vec<Vec<u8>>) {
    let mut batches = replies.chunks_mut(8).peekable();
    while let Some(batch) = batches.next() {
        let boundary = batches.peek().map(|_| {
            let last = batch.last_mut().unwrap();
            last[21] |= 2;
            Header::decode(last.first_chunk().unwrap()).unwrap()
        });
        for reply in batch {
            assert_eq!(socket.send_to(reply, client).unwrap(), reply.len());
        }
        if let Some(boundary) = boundary {
            let mut bytes = [0; PACKET_MAX];
            loop {
                let (len, source) = socket.recv_from(&mut bytes).unwrap();
                assert_eq!(source, client);
                let frame = Frame::decode(&bytes[..len], Peer(source)).unwrap();
                let header = frame.header();
                assert_eq!(
                    (header.epoch, header.connection, header.call, header.service),
                    (
                        boundary.epoch,
                        boundary.connection,
                        boundary.call,
                        boundary.service
                    )
                );
                assert!(header.from_initiator());
                let Body::Ack(ack) = frame.decode_body(NullClass).unwrap() else {
                    panic!("expected a file reply ACK, got {header:?}");
                };
                if ack.first_packet == boundary.sequence + 1 {
                    break;
                }
                assert!(ack.first_packet <= boundary.sequence);
            }
        }
    }
}

/// Drives the process's expected exchanges and verifies its socket closes.
fn run_process(
    prefix: impl IntoIterator<Item = impl AsRef<OsStr>>,
    closed: bool,
    calls: usize,
    model: &mut Model,
) -> Output {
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
        model.assert_acks_sent();
    }
    let output = child.0.take().unwrap().wait_with_output().unwrap();
    // Rebinding gives direct evidence of process-owned socket teardown.
    let _rebound = UdpSocket::bind(client).unwrap();
    output
}

#[test]
#[ignore = "requires an isolated Linux network namespace with loopback up and UDP ports 7000, 7001 and 7003 available"]
fn process_reads_on_one_socket_and_reports_success_failures_and_closed_stdout() {
    let reported = b"suspect=1 hints=0 refused=0 request_retransmits=0\n".as_slice();
    let listing_pipe =
        b"failed: writing the listing failed: Broken pipe (os error 32)\nsuspect=1 hints=0 refused=0 request_retransmits=0\n"
            .as_slice();
    for (prefix, outcome, closed, calls, stderr, status) in [
        (&[][..], Reply::FirstContact, false, 5, reported, 0),
        (&[], Reply::Directory, false, 5, reported, 0),
        (
            &[],
            Reply::Missing,
            false,
            1,
            b"failed: call aborted (vl.get_entry_by_name, outcome)\nsuspect=0 hints=0 refused=0 request_retransmits=0\n"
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
            b"failed: name absent\nsuspect=1 hints=0 refused=0 request_retransmits=0\n",
            1,
        ),
        (&["--file", FILE], Reply::Directory, false, 9, reported, 0),
        (
            &["--file", FILE],
            Reply::Directory,
            true,
            9,
            b"failed: writing the file failed: Broken pipe (os error 32)\nsuspect=1 hints=0 refused=0 request_retransmits=0\n",
            1,
        ),
        (
            &["--file", FILE],
            Reply::Directory,
            false,
            9,
            b"failed: call aborted (fs.fetch_data64, outcome)\nsuspect=1 hints=0 refused=0 request_retransmits=0\n",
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
    let invalid = program(["--file", "mid.bin/.."]).output().unwrap();
    assert_eq!(invalid.status.code(), Some(1));
    assert_eq!(invalid.stdout, b"");
    assert_eq!(
        invalid.stderr,
        b"failed: missing or bad argument: PATH\nsuspect=0 hints=0 refused=0 request_retransmits=0\n"
    );
    assert_raw_file_after_first_contact(reported);
}

#[track_caller]
fn assert_raw_file_after_first_contact(reported: &[u8]) {
    let mut model = Model::new(FILESERVER, Reply::FirstContact);
    model.child();
    model.rename_in(5, b"small.txt", RAW_NAME);
    let expected = model.file(2 * PIECE + 17);
    let path = [CHILD.as_bytes(), RAW_NAME].join(&b'/');
    let raw = [OsStr::new("--file"), OsStr::from_bytes(&path)];
    let output = run_process(raw, false, 11, &mut model);
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(output.stdout.len(), expected.len());
    let difference = output
        .stdout
        .iter()
        .zip(&expected)
        .position(|(actual, want)| actual != want);
    assert_eq!(difference, None, "first differing file octet");
    assert_eq!(output.stderr, reported);
}

/// What a stranger on the network keeps sending.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Flood {
    /// Random short packets. Missing types and all present types except ACK count.
    Noise,
    /// The same, with a type always present. An oversized ACK is still exempt.
    Oversized,
    /// Initiator DATA carrying procedure 213 always counts.
    Starts,
    /// A prefix ending at the ACK type octet is exempt.
    Acks,
}

/// Sends more datagrams at a time than the program reads in one turn, until
/// `done`, and counts them in `sent`.
fn flood(kind: Flood, socket: &UdpSocket, done: &AtomicBool, sent: &AtomicU32) {
    let random = SeededRng::new(5);
    while !done.load(Ordering::Relaxed) {
        for _ in 0..100 {
            let bytes = match kind {
                Flood::Noise | Flood::Oversized => {
                    let mut size = [0; 1];
                    random.fill(&mut size).unwrap();
                    let more = if kind == Flood::Oversized {
                        PACKET_MAX + 1
                    } else {
                        0
                    };
                    let mut bytes = vec![0; usize::from(size[0]) + more];
                    random.fill(&mut bytes).unwrap();
                    if let Some(packet_type) = bytes.get_mut(20) {
                        *packet_type |= 2; // Rules out DATA and ABORT.
                    }
                    bytes
                }
                Flood::Starts => {
                    question_packet(1 + sent.load(Ordering::Relaxed) % 1_000, "213 question")
                }
                Flood::Acks => {
                    let mut prefix = vec![0; 21];
                    prefix[20] = 2;
                    prefix
                }
            };
            // The program may not listen yet, or no longer.
            let accepted = socket.send_to(&bytes, (LOCAL, 7001)).is_ok();
            sent.fetch_add(u32::from(accepted), Ordering::Relaxed);
        }
        thread::sleep(Duration::from_millis(2));
    }
}

fn serve_flood_replies(socket: &UdpSocket, model: &mut Model, request: &[u8], source: SocketAddr) {
    let port = socket.local_addr().unwrap().port();
    let replies = model.serve(port, request);
    for reply in &replies {
        socket.send_to(reply, source).unwrap();
    }
}

#[expect(
    clippy::disallowed_methods,
    reason = "rule 7: ignored venue test runs the program against its real clock"
)]
fn run_flood_servers(
    child: &mut Program,
    servers: &[UdpSocket; 2],
    model: &mut Model,
    sent: &AtomicU32,
    stop_after_burst: Option<&AtomicBool>,
    begun: Instant,
) {
    let mut bytes = [0; 2048];
    let mut held: Option<(u32, usize, SocketAddr, Vec<u8>)> = None;
    let mut flooded = false;
    while child.0.as_mut().unwrap().try_wait().unwrap().is_none()
        && begun.elapsed() < Duration::from_secs(130)
    {
        // Hold the first fileserver request so the burst overlaps open admission.
        if let Some((baseline, index, source, request)) = &held {
            if sent.load(Ordering::Relaxed).saturating_sub(*baseline) <= 100 {
                thread::sleep(Duration::from_micros(200));
                continue;
            }
            if let Some(stop) = stop_after_burst {
                stop.store(true, Ordering::Relaxed);
            }
            serve_flood_replies(&servers[*index], model, request, *source);
            held = None;
            flooded = true;
        }
        for (index, socket) in servers.iter().enumerate() {
            let Ok((len, source)) = socket.recv_from(&mut bytes) else {
                continue;
            };
            if !flooded && socket.local_addr().unwrap().port() == fs::PORT {
                held = Some((
                    sent.load(Ordering::Relaxed),
                    index,
                    source,
                    bytes[..len].to_vec(),
                ));
                break;
            }
            serve_flood_replies(socket, model, &bytes[..len], source);
        }
        thread::sleep(Duration::from_micros(200));
    }
}

#[track_caller]
fn check_flood_output(output: &Output, report: &str, kind: Flood, silent: bool, expected: &[u8]) {
    let suspect: u64 = report
        .lines()
        .last()
        .unwrap()
        .strip_prefix("suspect=")
        .unwrap()
        .split_once(' ')
        .unwrap()
        .0
        .parse()
        .unwrap();
    // A complete model exchange contributes one reset. Require additional
    // suspect packets in each of the floods that can cross a read.
    if kind == Flood::Acks {
        assert_eq!(suspect, 1, "{report}");
        assert_eq!(output.status.code(), Some(0), "{report}");
    } else {
        assert!(suspect > 1, "{kind:?}: {report}");
    }
    if output.status.code() == Some(0) {
        assert_eq!(output.stdout, expected);
        assert!(!silent);
    } else {
        assert_eq!(output.status.code(), Some(1), "{kind:?}: {report}");
        assert_eq!(output.stdout, b"");
        let refusal = report
            .lines()
            .next()
            .unwrap()
            .strip_prefix("failed: ")
            .unwrap();
        if silent {
            let peer_lost = ListingError::NoReply(Procedure::FetchStatus, NoReplyCause::PeerLost);
            assert_eq!(refusal, peer_lost.to_string(), "{kind:?}: {report}");
        } else {
            let crossed = [
                ListingError::Stale(Procedure::FetchStatus),
                ListingError::Stale(Procedure::FetchData64),
                ListingError::Publish(PublishError::Stale),
            ];
            assert!(
                crossed.iter().any(|err| refusal == err.to_string()),
                "{kind:?}: {report}"
            );
        }
    }
}

#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "rule 7: ignored venue test runs the program against its real clock and random source"
)]
#[ignore = "requires an isolated Linux network namespace with loopback up and UDP ports 7000, 7001 and 7003 available; takes two minutes"]
fn process_under_a_strangers_flood_reads_rightly_or_refuses_and_never_answers_it() {
    for (prefix, kind, silent) in [
        (&[][..], Flood::Acks, false),
        (&[], Flood::Noise, false),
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
        let sent = AtomicU32::new(0);
        let mut model = Model::new(FILESERVER, Reply::Directory);
        if silent {
            // The first FetchStatus has no planning ticket or earlier fileserver result.
            model.interrupt(2, Reply::Silent);
        }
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
        let output = thread::scope(|scope| {
            scope.spawn(|| flood(kind, &stranger, &done, &sent));
            let spawned = program(prefix).stdout(Stdio::piped()).spawn().unwrap();
            let mut child = Program(Some(spawned));
            let stop_after_burst = (kind == Flood::Acks).then_some(&done);
            run_flood_servers(
                &mut child,
                &servers,
                &mut model,
                &sent,
                stop_after_burst,
                begun,
            );
            done.store(true, Ordering::Relaxed);
            let mut child = child.0.take().unwrap();
            let _ = child.kill(); // Without effect on a program that ended.
            child.wait_with_output().unwrap()
        });
        let elapsed = begun.elapsed();
        let sent = sent.into_inner();
        let report = std::str::from_utf8(&output.stderr).unwrap();
        println!("{kind:?} silent={silent}: {elapsed:?}, {sent} sent, {report}");
        assert!(sent > 100, "{kind:?}");
        check_flood_output(&output, report, kind, silent, expected);
        if silent {
            assert!(
                (Duration::from_secs(60)..Duration::from_secs(65)).contains(&elapsed),
                "{kind:?}: silence ended after {elapsed:?}"
            );
        } else {
            assert!(elapsed < Duration::from_secs(20), "{kind:?}: {elapsed:?}");
        }
        let answered = stranger.recv_from(&mut [0; 64]).map(|(len, _)| len);
        assert_eq!(answered.unwrap_err().kind(), io::ErrorKind::WouldBlock);
    }
}
