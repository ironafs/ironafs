// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Native test fixtures for the Linux descriptor waits.

use std::io::{Read, Write};
use std::net::UdpSocket;
use std::os::fd::{AsFd, BorrowedFd};
use std::os::unix::net::UnixStream;

use crate::{OsClock, PollMount, PollMountFlags, PollRead, poll_mount, poll_read, read_clock};

pub(crate) const WAKE_TIMEOUT_MS: i64 = 250;
pub(crate) const WAKE_BOUND_NS: u64 = 200_000_000;

/// Upper bound in nanoseconds for bounded loopback polls under CI load.
pub(crate) const LOOPBACK_DEADLINE_NANOS: u64 = 2_000_000_000;

pub(crate) fn awake_now() -> u64 {
    read_clock(OsClock::Awake).unwrap()
}

/// Waits for the UDP datagram to be queued without consuming it.
#[track_caller]
pub(crate) fn wait_until_readable(socket: &UdpSocket) {
    let deadline = awake_now().saturating_add(LOOPBACK_DEADLINE_NANOS);
    loop {
        match poll_read(socket.as_fd()) {
            Ok(PollRead::Readable) => return,
            Ok(PollRead::TimedOut | PollRead::Interrupted) if awake_now() < deadline => {}
            other => panic!("expected PollRead::Readable within deadline, got {other:?}"),
        }
    }
}

pub(crate) fn loopback_udp() -> UdpSocket {
    let socket = UdpSocket::bind("127.0.0.1:0").unwrap();
    socket.set_nonblocking(true).unwrap();
    socket
}

pub(crate) fn stream_pair() -> (UnixStream, UnixStream) {
    let (reader, writer) = UnixStream::pair().unwrap();
    reader.set_nonblocking(true).unwrap();
    writer.set_nonblocking(true).unwrap();
    (reader, writer)
}

/// A loopback datagram socket and local stop and network-change channels.
pub(crate) struct PollPeers {
    udp: (UdpSocket, UdpSocket),
    stop: (UnixStream, UnixStream),
    network: (UnixStream, UnixStream),
}

impl PollPeers {
    pub(crate) fn new() -> Self {
        let udp = loopback_udp();
        let sender = UdpSocket::bind("127.0.0.1:0").unwrap();
        sender.connect(udp.local_addr().unwrap()).unwrap();
        Self {
            udp: (udp, sender),
            stop: stream_pair(),
            network: stream_pair(),
        }
    }

    pub(crate) fn wait(&self, device: BorrowedFd<'_>, network: bool, timeout: i64) -> PollMount {
        poll_mount(
            device,
            self.udp.0.as_fd(),
            self.stop.0.as_fd(),
            network.then(|| self.network.0.as_fd()),
            timeout,
        )
        .unwrap()
    }

    #[track_caller]
    pub(crate) fn send(&self, [udp, stop, network]: [bool; 3]) {
        for (ready, mut writer, byte) in
            [(stop, &self.stop.1, b's'), (network, &self.network.1, b'n')]
        {
            if ready {
                writer.write_all(&[byte]).unwrap();
            }
        }
        if udp {
            assert_eq!(self.udp.1.send(b"udp").unwrap(), 3);
        }
    }

    #[track_caller]
    pub(crate) fn wait_for_udp(&self) {
        wait_until_readable(&self.udp.0);
    }

    #[track_caller]
    pub(crate) fn assert_payloads(&self, [udp, stop, network]: [bool; 3]) {
        let mut byte = [0];
        for (ready, mut reader, expected) in
            [(stop, &self.stop.0, b's'), (network, &self.network.0, b'n')]
        {
            if ready {
                reader.read_exact(&mut byte).unwrap();
                assert_eq!(byte, [expected]);
            }
        }
        if udp {
            let mut data = [0; 4];
            assert_eq!(self.udp.0.recv(&mut data).unwrap(), 3);
            assert_eq!(&data[..3], b"udp");
        }
    }
}

#[track_caller]
pub(crate) fn assert_mount_wake(peers: &PollPeers, device: BorrowedFd<'_>, expected: [bool; 4]) {
    let start = now();
    let result = peers.wait(device, true, WAKE_TIMEOUT_MS);
    assert_ready_before_bound(result, expected, elapsed(start));
}

#[track_caller]
pub(crate) fn assert_ready_before_bound(
    result: PollMount,
    expected: [bool; 4],
    [boot_ns, awake_ns]: [u64; 2],
) {
    println!(
        "{expected:?}: requested {WAKE_TIMEOUT_MS} ms, boot {boot_ns} ns, awake {awake_ns} ns"
    );
    assert!(
        boot_ns < WAKE_BOUND_NS,
        "wake took {boot_ns} ns for {expected:?}"
    );
    assert_ready(result, expected);
}

#[track_caller]
pub(crate) fn assert_ready(result: PollMount, expected: [bool; 4]) {
    let PollMount::Ready(roles) = result else {
        panic!("expected readiness {expected:?}, got {result:?}");
    };
    let events = [
        roles.device,
        roles.udp,
        roles.stop,
        roles.network_change.unwrap(),
    ];
    assert_eq!(
        events,
        expected.map(|readable| PollMountFlags {
            readable,
            ..PollMountFlags::default()
        })
    );
}

pub(crate) fn now() -> [u64; 2] {
    [
        read_clock(OsClock::Boot).unwrap(),
        read_clock(OsClock::Awake).unwrap(),
    ]
}

pub(crate) fn elapsed([boot_start, awake_start]: [u64; 2]) -> [u64; 2] {
    let [boot, awake] = now();
    [boot - boot_start, awake - awake_start]
}
