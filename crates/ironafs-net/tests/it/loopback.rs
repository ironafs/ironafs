// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! What one host can show without a network: sizes, order and refusals.

use std::{
    io::ErrorKind,
    net::{Ipv4Addr, Ipv6Addr, SocketAddr},
    thread,
    time::Duration,
};

use ironafs_net::{RECEIVE_SIZE, Received, Udp4};
use ironafs_rx::{Peer, packet::PACKET_MAX};

const READS: usize = 2_000;

fn at(port: u16) -> Peer {
    Peer(SocketAddr::from((Ipv4Addr::LOCALHOST, port)))
}

pub(crate) fn pair() -> (Udp4, Udp4, Peer, Peer) {
    let (a, b) = (Udp4::bind(0).unwrap(), Udp4::bind(0).unwrap());
    let (at_a, at_b) = (at(a.port().unwrap()), at(b.port().unwrap()));
    (a, b, at_a, at_b)
}

/// Reads until a datagram is there, for two seconds at most.
pub(crate) fn next(socket: &Udp4, bytes: &mut [u8; RECEIVE_SIZE]) -> Received {
    for _ in 0..READS {
        if let Some(read) = socket.receive(bytes).unwrap() {
            return read;
        }
        thread::sleep(Duration::from_millis(1));
    }
    panic!("no datagram arrived");
}

#[test]
fn an_empty_socket_returns_at_once() {
    let socket = Udp4::bind(0).unwrap();
    assert_eq!(socket.receive(&mut [0; RECEIVE_SIZE]).unwrap(), None);
}

#[test]
fn a_datagram_keeps_its_octets_its_length_and_its_source() {
    let (a, b, at_a, at_b) = pair();
    let mut bytes = [0xff; RECEIVE_SIZE];
    for sent in [&b""[..], &b"\x01"[..], &[7; PACKET_MAX][..]] {
        assert!(a.send(at_b, sent).unwrap());
        let read = next(&b, &mut bytes);
        assert_eq!((read.len, read.cut, read.peer), (sent.len(), false, at_a));
        assert_eq!(&bytes[..read.len], sent);
    }
}

#[cfg(unix)]
#[test]
fn a_datagram_over_the_limit_shows_and_keeps_its_beginning() {
    let (a, b, at_a, at_b) = pair();
    let long: Vec<u8> = (0..=250).cycle().take(PACKET_MAX + 500).collect();
    let mut bytes = [0; RECEIVE_SIZE];
    for len in [PACKET_MAX + 1, PACKET_MAX + 2, long.len()] {
        assert!(a.send(at_b, &long[..len]).unwrap());
        let read = next(&b, &mut bytes);
        assert_eq!(
            (read.len, read.cut, read.peer),
            (RECEIVE_SIZE, true, at_a),
            "{len} octets"
        );
        assert_eq!(bytes[..], long[..RECEIVE_SIZE]);
    }
    assert!(a.send(at_b, b"next").unwrap());
    let read = next(&b, &mut bytes);
    assert_eq!((read.len, read.cut), (4, false), "the rest was dropped");
}

#[cfg(unix)]
#[test]
fn a_peer_that_is_gone_stops_neither_sends_nor_reads() {
    let (a, b, at_a, at_b) = pair();
    let gone = {
        let socket = Udp4::bind(0).unwrap();
        at(socket.port().unwrap())
    };
    let mut bytes = [0; RECEIVE_SIZE];
    for round in 0..8_u8 {
        for _ in 0..3 {
            assert!(a.send(gone, b"nobody").unwrap());
        }
        assert!(b.send(at_a, &[round]).unwrap());
        let read = next(&a, &mut bytes);
        assert_eq!((read.len, read.peer, bytes[0]), (1, at_b, round));
        assert!(a.send(at_b, &[round]).unwrap());
        assert_eq!(next(&b, &mut bytes).peer, at_a);
    }
}

#[test]
fn an_ipv6_peer_is_refused_before_the_system_sees_it() {
    let (a, _b, _, at_b) = pair();
    for ip in [Ipv6Addr::LOCALHOST, Ipv4Addr::LOCALHOST.to_ipv6_mapped()] {
        let peer = Peer(SocketAddr::from((ip, at_b.0.port())));
        assert_eq!(
            a.send(peer, b"x").unwrap_err().kind(),
            ErrorKind::InvalidInput
        );
    }
}

#[test]
fn a_datagram_the_system_cannot_carry_is_an_error() {
    let (a, b, at_a, at_b) = pair();
    let error = a.send(at_b, &vec![0; 70_000]).unwrap_err();
    assert_ne!(error.kind(), ErrorKind::WouldBlock);
    assert!(a.send(at_b, b"after").unwrap());
    assert_eq!(next(&b, &mut [0; RECEIVE_SIZE]).peer, at_a);
}

#[test]
fn a_port_in_use_is_refused() {
    let held = Udp4::bind(0).unwrap();
    assert!(Udp4::bind(held.port().unwrap()).is_err());
}
