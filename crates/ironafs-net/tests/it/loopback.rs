// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! What one host can show without a network: sizes, sources and refusals.

#[cfg(unix)]
use std::net::UdpSocket;
use std::{
    error::Error,
    io::ErrorKind,
    net::{Ipv4Addr, Ipv6Addr, SocketAddr},
    thread,
    time::Duration,
};

use ironafs_net::{RECEIVE_SIZE, Received, Udp4, Udp4Error};
use ironafs_rx::{Peer, packet::PACKET_MAX};

const READS: usize = 2_000;

pub(crate) fn at(port: u16) -> Peer {
    Peer(SocketAddr::from((Ipv4Addr::LOCALHOST, port)))
}

fn local() -> Udp4 {
    Udp4::bind(Ipv4Addr::LOCALHOST, 0).unwrap()
}

/// A port that is held, so that no other program gets it, but takes nothing:
/// its socket hears only itself.
#[cfg(unix)]
fn closed_port() -> (UdpSocket, Peer) {
    let held = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let address = held.local_addr().unwrap();
    held.connect(address).unwrap();
    (held, Peer(address))
}

pub(crate) fn pair() -> (Udp4, Udp4, Peer, Peer) {
    let (a, b) = (local(), local());
    let (at_a, at_b) = (at(a.port().unwrap()), at(b.port().unwrap()));
    (a, b, at_a, at_b)
}

/// Reads until a datagram is there, up to `READS` times.
#[track_caller]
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
    let socket = local();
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
    let (_held, gone) = closed_port();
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
        assert!(matches!(a.send(peer, b"x"), Err(Udp4Error::Family)));
    }
}

#[test]
fn a_datagram_the_system_cannot_carry_is_an_error() {
    let (a, b, at_a, at_b) = pair();
    let error = a.send(at_b, &vec![0; 70_000]).unwrap_err();
    assert!(matches!(error, Udp4Error::System(inner) if inner.kind() != ErrorKind::WouldBlock));
    assert!(a.send(at_b, b"after").unwrap());
    assert_eq!(next(&b, &mut [0; RECEIVE_SIZE]).peer, at_a);
}

#[test]
fn a_port_in_use_is_refused() {
    let held = local();
    let error = Udp4::bind(Ipv4Addr::LOCALHOST, held.port().unwrap()).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::AddrInUse);
}

#[cfg(unix)]
#[test]
fn the_closed_port_is_reported_to_a_socket_that_asks() {
    let (_held, gone) = closed_port();
    let probe = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    probe
        .set_read_timeout(Some(Duration::from_secs(5)))
        .unwrap();
    probe.connect(gone.0).unwrap();
    probe.send(b"x").unwrap();
    let error = probe.recv(&mut [0; 1]).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::ConnectionRefused);
}

#[test]
fn errors_say_what_failed_and_debug_output_hides_the_peer() {
    let system = Udp4Error::System(ErrorKind::AddrInUse.into());
    for (error, text, kind) in [
        (
            Udp4Error::Family,
            "the peer has no IPv4 address",
            ErrorKind::InvalidInput,
        ),
        (
            Udp4Error::Short,
            "the system took only a part of the datagram",
            ErrorKind::WriteZero,
        ),
        (
            system,
            "the IPv4 socket failed: address in use",
            ErrorKind::AddrInUse,
        ),
    ] {
        assert_eq!((error.to_string().as_str(), error.kind()), (text, kind));
        assert_eq!(
            error.source().is_some(),
            matches!(error, Udp4Error::System(_))
        );
    }
    let read = Received {
        len: 3,
        cut: false,
        peer: at(9),
    };
    assert_eq!(format!("{read:?}"), "Received { len: 3, cut: false, .. }");
}
