// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! What Linux does under pressure and without a route (rx.md, Q6). These
//! need a network namespace of their own, prepared as root with
//!
//! ```text
//! ip link set lo up
//! tc qdisc add dev lo root tbf rate 2mbit burst 4kb latency 10s
//! ip route add unreachable 192.0.2.0/24
//! ip route add prohibit 198.51.100.0/24
//! ```

use std::{
    io::ErrorKind,
    net::{Ipv4Addr, SocketAddr},
    thread,
    time::Duration,
};

use ironafs_net::{RECEIVE_SIZE, Udp4, Udp4Error};
use ironafs_rx::{Peer, packet::PACKET_MAX};

use crate::loopback::{at, local, next, pair};

/// Empty reads, a millisecond apart, that end the reading. It is longer than
/// a full send buffer needs to drain at the slowed rate.
const QUIET: u32 = 5_000;

fn numbered(number: u32) -> [u8; PACKET_MAX] {
    let mut bytes = [0; PACKET_MAX];
    bytes[..4].copy_from_slice(&number.to_be_bytes());
    bytes
}

/// The numbers of all datagrams that arrive until none does for a while.
fn arrivals(socket: &Udp4) -> Vec<u32> {
    let mut bytes = [0; RECEIVE_SIZE];
    let mut numbers = Vec::new();
    let mut empty = 0;
    while empty < QUIET {
        if let Some(read) = socket.receive(&mut bytes).unwrap() {
            assert_eq!((read.len, read.cut), (PACKET_MAX, false));
            numbers.push(u32::from_be_bytes(*bytes.first_chunk().unwrap()));
            empty = 0;
        } else {
            empty += 1;
            thread::sleep(Duration::from_millis(1));
        }
    }
    numbers
}

#[ignore = "needs a namespace with a slowed loopback"]
#[test]
fn a_datagram_refused_for_room_never_arrives() {
    let (a, b, _, at_b) = pair();
    let reader = thread::spawn(move || arrivals(&b));
    let (mut taken, mut refused) = (Vec::new(), Vec::new());
    for number in 0..3_000 {
        if a.send(at_b, &numbered(number)).unwrap() {
            taken.push(number);
        } else {
            refused.push(number);
            thread::sleep(Duration::from_micros(500));
        }
    }
    println!("taken {}, refused {}", taken.len(), refused.len());
    assert!(refused.len() > 100, "the send buffer was never full");
    let after = refused.first().unwrap();
    assert!(taken.last().unwrap() > after, "no send was taken again");
    assert_eq!(reader.join().unwrap(), taken);
}

#[ignore = "needs a namespace with two refusing routes"]
#[test]
fn a_send_without_a_route_is_an_error_and_the_next_one_leaves() {
    let (_, b, _, at_b) = pair();
    // No chosen source: the routes alone decide the error.
    let a = Udp4::bind(Ipv4Addr::UNSPECIFIED, 0).unwrap();
    let port = a.port().unwrap();
    let mut bytes = [0; RECEIVE_SIZE];
    for (ip, kind) in [
        (Ipv4Addr::new(192, 0, 2, 1), ErrorKind::HostUnreachable),
        (Ipv4Addr::new(198, 51, 100, 1), ErrorKind::PermissionDenied),
    ] {
        for number in 0..3 {
            let error = a
                .send(Peer(SocketAddr::from((ip, 7001))), b"x")
                .unwrap_err();
            assert!(
                matches!(&error, Udp4Error::System(inner) if inner.kind() == kind),
                "{ip}: {error}"
            );
            assert_eq!(a.receive(&mut bytes).unwrap(), None);
            assert!(a.send(at_b, &numbered(number)).unwrap());
            let read = next(&b, &mut bytes);
            assert_eq!(read.peer, at(port));
            assert_eq!(bytes[..4], number.to_be_bytes());
        }
    }
}

fn quiet_mount_descriptors() -> (
    Udp4,
    (
        std::os::unix::net::UnixStream,
        std::os::unix::net::UnixStream,
    ),
    (
        std::os::unix::net::UnixStream,
        std::os::unix::net::UnixStream,
    ),
) {
    use std::os::unix::net::UnixStream;

    (
        local(),
        UnixStream::pair().unwrap(),
        UnixStream::pair().unwrap(),
    )
}

#[test]
fn wait_mount_quiet_times_out_with_no_network_change_and_rejects_bad_timeouts() {
    use std::os::fd::AsFd as _;

    use ironafs_os::{PollMount, PollMountError};

    let (socket, (device, _device_peer), (stop, _stop_peer)) = quiet_mount_descriptors();

    for bad in [0, -1, 251, i64::MAX] {
        assert!(
            matches!(
                socket.wait_mount(device.as_fd(), stop.as_fd(), bad),
                Err(PollMountError::InvalidTimeout { timeout_ms }) if timeout_ms == bad
            ),
            "timeout {bad}"
        );
    }

    let mut saw_timeout = false;
    for _ in 0..16 {
        match socket.wait_mount(device.as_fd(), stop.as_fd(), 1).unwrap() {
            PollMount::TimedOut {
                network_change: None,
            } => {
                saw_timeout = true;
                break;
            }
            PollMount::Interrupted => {}
            other => panic!("unexpected quiet mount wait outcome: {other:?}"),
        }
    }
    assert!(
        saw_timeout,
        "quiet wait_mount did not observe TimedOut within 16 tries"
    );
}

#[test]
fn wait_mount_wakes_for_each_role_and_all_three_without_consuming() {
    use std::{
        io::{Read as _, Write as _},
        os::{fd::AsFd as _, unix::net::UnixStream},
    };

    use ironafs_os::{PollMount, PollMountFlags};

    let (sender, receiver, at_sender, at_receiver) = pair();
    let (mut device, mut device_peer) = UnixStream::pair().unwrap();
    let (mut stop, mut stop_peer) = UnixStream::pair().unwrap();
    device.set_nonblocking(true).unwrap();
    stop.set_nonblocking(true).unwrap();

    for [want_device, want_udp, want_stop] in [
        [true, false, false],
        [false, true, false],
        [false, false, true],
        [true, true, true],
    ] {
        if want_device {
            device_peer.write_all(b"d").unwrap();
        }
        if want_udp {
            assert!(sender.send(at_receiver, b"u").unwrap());
        }
        if want_stop {
            stop_peer.write_all(b"s").unwrap();
        }

        let mut observed = None;
        for _ in 0..2_000 {
            match receiver
                .wait_mount(device.as_fd(), stop.as_fd(), 25)
                .unwrap()
            {
                PollMount::Ready(roles)
                    if roles.device.readable == want_device
                        && roles.udp.readable == want_udp
                        && roles.stop.readable == want_stop =>
                {
                    observed = Some(roles);
                    break;
                }
                PollMount::Ready(_) | PollMount::TimedOut { .. } | PollMount::Interrupted => {}
            }
        }
        let roles = observed.expect("mount wait did not report expected readiness");
        let expected_flag = |readable| PollMountFlags {
            readable,
            errors: ironafs_os::PollFlags::default(),
        };
        assert_eq!(roles.device, expected_flag(want_device));
        assert_eq!(roles.udp, expected_flag(want_udp));
        assert_eq!(roles.stop, expected_flag(want_stop));
        assert_eq!(roles.network_change, None);

        if want_device {
            let mut byte = [0];
            assert_eq!(device.read(&mut byte).unwrap(), 1);
            assert_eq!(byte, *b"d");
        }
        if want_udp {
            let mut buf = [0; RECEIVE_SIZE];
            let read = receiver
                .receive(&mut buf)
                .unwrap()
                .expect("udp payload was consumed");
            assert_eq!(
                (read.len, read.peer, &buf[..read.len]),
                (1, at_sender, &b"u"[..])
            );
        }
        if want_stop {
            let mut byte = [0];
            assert_eq!(stop.read(&mut byte).unwrap(), 1);
            assert_eq!(byte, *b"s");
        }
    }
}

#[test]
fn wait_mount_reports_stop_hangup_when_peer_closes() {
    use std::os::fd::AsFd as _;

    use ironafs_os::{PollMount, PollMountFlags};

    let (socket, (device, _device_peer), (stop, stop_peer)) = quiet_mount_descriptors();
    drop(stop_peer);

    let result = socket
        .wait_mount(device.as_fd(), stop.as_fd(), 250)
        .unwrap();
    let PollMount::Ready(roles) = result else {
        panic!("expected stop hangup, got {result:?}");
    };
    assert!(roles.stop.errors.hup, "{roles:?}");
    assert!(!roles.stop.errors.err, "{roles:?}");
    assert!(!roles.stop.errors.nval, "{roles:?}");
    assert_eq!(roles.device, PollMountFlags::default());
    assert_eq!(roles.udp, PollMountFlags::default());
    assert_eq!(roles.network_change, None);
}
