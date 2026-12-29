// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests of `linux-poll-read` (ADR 0005, sheet 30) that need the running
//! Linux kernel, so Miri does not build them: timeout on a quiet loopback
//! UDP socket, a waiting datagram left unconsumed, an empty datagram left
//! unconsumed, and a datagram arriving between an empty non-blocking
//! receive and the wait still reaching ordinary receive whole.

use std::io::ErrorKind;
use std::net::UdpSocket;
use std::os::fd::AsFd;

use super::super::poll_read;
use crate::poll_read::PollRead;

fn loopback_udp() -> UdpSocket {
    let socket = UdpSocket::bind("127.0.0.1:0").unwrap();
    socket.set_nonblocking(true).unwrap();
    socket
}

#[test]
fn a_quiet_udp_socket_times_out() {
    let socket = loopback_udp();
    assert_eq!(poll_read(socket.as_fd(), 1).unwrap(), PollRead::TimedOut);
}

#[test]
fn a_waiting_datagram_reports_readable_without_consuming_it() {
    let receiver = loopback_udp();
    let sender = loopback_udp();
    let sent = sender
        .send_to(b"hello", receiver.local_addr().unwrap())
        .unwrap();
    assert_eq!(sent, 5);
    assert_eq!(poll_read(receiver.as_fd(), 10).unwrap(), PollRead::Readable);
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
    assert_eq!(poll_read(receiver.as_fd(), 10).unwrap(), PollRead::Readable);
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

    assert_eq!(poll_read(receiver.as_fd(), 10).unwrap(), PollRead::Readable);
    let length = receiver.recv(&mut buffer).unwrap();
    assert_eq!(&buffer[..length], payload);
}
