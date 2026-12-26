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

use crate::loopback::{at, next, pair};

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
