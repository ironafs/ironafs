// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests of `linux-poll-read` (ADR 0005, sheet 30) that need the running
//! Linux kernel, so Miri does not build them: timeout on a quiet loopback
//! UDP socket, a waiting datagram left unconsumed, an empty datagram left
//! unconsumed, a datagram arriving between an empty non-blocking receive
//! and the wait still reaching ordinary receive whole, and a pending
//! connected loopback UDP error classification, preservation and recovery
//! test against a reserved destination socket.

use std::io::ErrorKind;
use std::net::UdpSocket;
use std::os::fd::AsFd;

use super::super::poll_read;
use crate::clock::OsClock;
use crate::linux_clock::read_clock;
use crate::poll_read::{PollRead, PollReadError};

/// Upper bound (2 seconds in nanoseconds) for bounded loopback polls under
/// CI load.
const LOOPBACK_DEADLINE_NANOS: u64 = 2_000_000_000;

fn loopback_udp() -> UdpSocket {
    let socket = UdpSocket::bind("127.0.0.1:0").unwrap();
    socket.set_nonblocking(true).unwrap();
    socket
}

fn awake_now() -> u64 {
    read_clock(OsClock::Awake).unwrap()
}

fn wait_until_readable(socket: &UdpSocket) {
    let deadline = awake_now().saturating_add(LOOPBACK_DEADLINE_NANOS);
    loop {
        match poll_read(socket.as_fd()) {
            Ok(PollRead::Readable) => return,
            Ok(PollRead::TimedOut | PollRead::Interrupted) if awake_now() < deadline => {}
            other => panic!("expected PollRead::Readable within deadline, got {other:?}"),
        }
    }
}

#[test]
fn a_quiet_udp_socket_times_out() {
    let socket = loopback_udp();
    assert_eq!(poll_read(socket.as_fd()).unwrap(), PollRead::TimedOut);
}

#[test]
fn a_waiting_datagram_reports_readable_without_consuming_it() {
    let receiver = loopback_udp();
    let sender = loopback_udp();
    let sent = sender
        .send_to(b"hello", receiver.local_addr().unwrap())
        .unwrap();
    assert_eq!(sent, 5);
    wait_until_readable(&receiver);
    let mut buffer = [0_u8; 16];
    let length = receiver.recv(&mut buffer).unwrap();
    assert_eq!(&buffer[..length], b"hello");
}

#[test]
fn an_empty_datagram_reports_readable_without_consuming_it() {
    let receiver = loopback_udp();
    let sender = loopback_udp();
    let sent = sender.send_to(&[], receiver.local_addr().unwrap()).unwrap();
    assert_eq!(sent, 0);
    wait_until_readable(&receiver);
    let mut buffer = [0_u8; 16];
    let length = receiver.recv(&mut buffer).unwrap();
    assert_eq!(length, 0);
}

#[test]
fn a_datagram_arriving_between_empty_receive_and_wait_is_still_read_whole() {
    let receiver = loopback_udp();
    let sender = loopback_udp();
    let mut buffer = [0_u8; 32];
    let empty = receiver.recv(&mut buffer).unwrap_err();
    assert_eq!(empty.kind(), ErrorKind::WouldBlock);

    let payload = b"drain-to-wait-payload";
    let sent = sender
        .send_to(payload, receiver.local_addr().unwrap())
        .unwrap();
    assert_eq!(sent, payload.len());

    wait_until_readable(&receiver);
    let length = receiver.recv(&mut buffer).unwrap();
    assert_eq!(&buffer[..length], payload);
}

/// Pending-error classification, preservation and recovery test.
///
/// Keeps the destination port reserved by a UDP socket connected to a
/// distinct, held source so no parallel binder can reuse it; probes from
/// another bound socket connected to that destination, checks that
/// `poll_read` classifies the pending error as `Socket` without clearing
/// it, verifies `ConnectionRefused` on ordinary `recv`, and proves later
/// send/receive traffic works on the same socket. Unconnected wake
/// behavior remains with Q6 (`docs/specs/rx.md`).
#[test]
fn a_pending_udp_error_is_classified_kept_and_survived() {
    let held_source = loopback_udp();
    let reserved_dest = loopback_udp();
    reserved_dest
        .connect(held_source.local_addr().unwrap())
        .unwrap();

    let socket = loopback_udp();
    let dest_addr = reserved_dest.local_addr().unwrap();
    assert_ne!(
        socket.local_addr().unwrap(),
        held_source.local_addr().unwrap()
    );
    assert_ne!(socket.local_addr().unwrap(), dest_addr);
    socket.connect(dest_addr).unwrap();
    let sent = socket.send(b"probe").unwrap();
    assert_eq!(sent, 5);

    let deadline = awake_now().saturating_add(LOOPBACK_DEADLINE_NANOS);
    let flags = loop {
        match poll_read(socket.as_fd()) {
            Err(PollReadError::Socket(flags)) => break flags,
            Ok(PollRead::TimedOut | PollRead::Interrupted) if awake_now() < deadline => {}
            other => {
                panic!(
                    "expected PollReadError::Socket for unmatched-tuple refusal within deadline, got {other:?}"
                )
            }
        }
    };
    assert!(flags.err, "expected POLLERR on refused peer: {flags:?}");
    assert!(!flags.nval, "live descriptor must not report POLLNVAL");

    // Verify the pending asynchronous error was preserved by poll_read and
    // is observed and cleared through normal non-blocking I/O.
    let mut buffer = [0_u8; 32];
    let pending = socket.recv(&mut buffer).unwrap_err();
    assert_eq!(pending.kind(), ErrorKind::ConnectionRefused);

    // Keep the reserved pair bound until after the refusal is observed.
    drop(reserved_dest);
    drop(held_source);

    // Prove subsequent ordinary send and receive still work on the same
    // socket once reconnected to a live loopback peer.
    let live_peer = loopback_udp();
    socket.connect(live_peer.local_addr().unwrap()).unwrap();
    assert_eq!(socket.send(b"ping").unwrap(), 4);
    wait_until_readable(&live_peer);
    let (request_len, from) = live_peer.recv_from(&mut buffer).unwrap();
    assert_eq!(&buffer[..request_len], b"ping");

    assert_eq!(live_peer.send_to(b"pong", from).unwrap(), 4);
    wait_until_readable(&socket);
    let reply_len = socket.recv(&mut buffer).unwrap();
    assert_eq!(&buffer[..reply_len], b"pong");
}
