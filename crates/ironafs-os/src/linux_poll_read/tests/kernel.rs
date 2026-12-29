// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests of `linux-poll-read` (ADR 0005, sheet 30) that need the running
//! Linux kernel, so Miri does not build them: timeout on a quiet loopback
//! UDP socket, a waiting datagram left unconsumed, an empty datagram left
//! unconsumed, and a closed descriptor returning `POLLNVAL`.

use std::net::UdpSocket;
use std::os::fd::{AsFd, AsRawFd};

use super::super::{poll_fd, poll_read};
use crate::descriptors::open_descriptors;
use crate::poll_read::{PollFlags, PollRead, PollReadError};

fn loopback_udp() -> UdpSocket {
    let socket = UdpSocket::bind("127.0.0.1:0").unwrap();
    socket.set_nonblocking(true).unwrap();
    socket
}

#[test]
fn a_quiet_udp_socket_times_out() {
    let socket = loopback_udp();
    let before = open_descriptors();
    assert_eq!(poll_read(socket.as_fd(), 1).unwrap(), PollRead::TimedOut);
    assert_eq!(open_descriptors(), before);
}

#[test]
fn a_waiting_datagram_reports_readable_without_consuming_it() {
    let receiver = loopback_udp();
    let sender = loopback_udp();
    let sent = sender
        .send_to(b"hello", receiver.local_addr().unwrap())
        .unwrap();
    assert_eq!(sent, 5);
    let before = open_descriptors();
    assert_eq!(poll_read(receiver.as_fd(), 10).unwrap(), PollRead::Readable);
    assert_eq!(open_descriptors(), before);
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
fn a_bad_descriptor_returns_pollnval() {
    let socket = loopback_udp();
    let closed = socket.as_raw_fd();
    drop(socket);
    assert!(matches!(
        poll_fd(closed, 1),
        Err(PollReadError::Socket(PollFlags {
            err: false,
            hup: false,
            nval: true
        }))
    ));
}
