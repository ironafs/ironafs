// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The transport over real sockets of this host.

use std::{
    io::ErrorKind,
    net::{Ipv4Addr, SocketAddr},
    thread,
    time::Duration,
};

use ironafs_client::{Datagram, Io, Received};
use ironafs_rx::{AddrFamily, EndpointGeneration, Peer, machine::Local, packet::PACKET_MAX};
use ironafs_rx_lab::Link;

const LOCAL: Local = (AddrFamily::V4, EndpointGeneration(1));

fn at(link: &Link) -> Peer {
    Peer(SocketAddr::from((
        Ipv4Addr::LOCALHOST,
        link.port().unwrap(),
    )))
}

fn next(link: &mut Link, bytes: &mut [u8]) -> Received {
    for _ in 0..2_000 {
        match link.receive(bytes) {
            Io::Accepted(read) => return read,
            Io::WouldBlock => thread::sleep(Duration::from_millis(1)),
            Io::Error(kind) => panic!("{kind}"),
        }
    }
    panic!("no datagram arrived");
}

#[test]
fn a_datagram_arrives_with_the_endpoint_and_its_source() {
    let (mut a, mut b) = (
        Link::bind(Ipv4Addr::LOCALHOST, 0).unwrap(),
        Link::bind(Ipv4Addr::LOCALHOST, 0).unwrap(),
    );
    let (at_a, at_b) = (at(&a), at(&b));
    let mut bytes = [0; PACKET_MAX + 1];
    assert_eq!(b.receive(&mut bytes).map_len(), Io::WouldBlock);
    assert_eq!(a.send(LOCAL, at_b, b"question"), Io::Accepted(()));
    let read = next(&mut b, &mut bytes);
    assert_eq!(
        (read.len, read.cut, read.local, read.peer),
        (8, false, LOCAL, at_a)
    );
    assert_eq!(&bytes[..8], b"question");
    assert_eq!(a.send(LOCAL, at_b, &[1; PACKET_MAX + 1]), Io::Accepted(()));
    assert!(next(&mut b, &mut bytes).cut);
}

#[test]
fn another_generation_and_a_small_buffer_are_refused() {
    let mut a = Link::bind(Ipv4Addr::LOCALHOST, 0).unwrap();
    let to = at(&a);
    let other = (AddrFamily::V4, EndpointGeneration(2));
    let refused = Io::Error(ErrorKind::InvalidInput);
    assert_eq!(a.send(other, to, b"x"), refused);
    assert_eq!(
        a.receive(&mut [0; PACKET_MAX]).map_len(),
        Io::Error(ErrorKind::InvalidInput)
    );
}

trait MapLen {
    fn map_len(self) -> Io<usize>;
}

impl MapLen for Io<Received> {
    fn map_len(self) -> Io<usize> {
        match self {
            Io::Accepted(read) => Io::Accepted(read.len),
            Io::WouldBlock => Io::WouldBlock,
            Io::Error(kind) => Io::Error(kind),
        }
    }
}
