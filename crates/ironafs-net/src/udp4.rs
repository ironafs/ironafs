// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! One unconnected IPv4 UDP socket that never waits, for Linux. Other
//! systems build it for tests; how their sockets report errors is not measured.

use std::{
    io::{self, ErrorKind},
    net::{Ipv4Addr, SocketAddr, SocketAddrV4, UdpSocket},
};

use ironafs_rx::{Peer, packet::PACKET_MAX};

/// One octet more than the largest packet, so that a longer datagram shows.
pub const RECEIVE_SIZE: usize = PACKET_MAX + 1;

/// What one read copied into the caller's buffer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Received {
    /// Octets copied.
    pub len: usize,
    /// Whether the datagram was longer than a packet may be. The copied
    /// octets are then only its beginning.
    pub cut: bool,
    /// Where the system says it came from.
    pub peer: Peer,
}

/// An IPv4 UDP socket on every local address.
#[derive(Debug)]
pub struct Udp4 {
    socket: UdpSocket,
}

impl Udp4 {
    /// Binds the port on every local IPv4 address; port 0 lets the system
    /// choose one.
    ///
    /// # Errors
    ///
    /// Returns the system's error if the port cannot be bound, or the socket
    /// cannot be made non-blocking.
    pub fn bind(port: u16) -> io::Result<Self> {
        let socket = UdpSocket::bind(SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, port))?;
        socket.set_nonblocking(true)?;
        Ok(Self { socket })
    }

    /// The bound port.
    ///
    /// # Errors
    ///
    /// Returns the system's error if it cannot name the socket.
    pub fn port(&self) -> io::Result<u16> {
        Ok(self.socket.local_addr()?.port())
    }

    /// Reads one datagram if one is ready; `None` says that none is.
    ///
    /// # Errors
    ///
    /// Returns any other error of the system. The socket stays usable, and
    /// the caller decides whether to read again.
    pub fn receive(&self, bytes: &mut [u8; RECEIVE_SIZE]) -> io::Result<Option<Received>> {
        // Unix fills the buffer with the beginning of a longer datagram and
        // drops the rest, so the extra octet is what shows it.
        match self.socket.recv_from(bytes) {
            Ok((len, from)) => Ok(Some(Received {
                len,
                cut: len > PACKET_MAX,
                peer: Peer(from),
            })),
            Err(error) if error.kind() == ErrorKind::WouldBlock => Ok(None),
            Err(error) => Err(error),
        }
    }

    /// Hands one whole datagram to the system. `false` says that it had no
    /// room and took nothing.
    ///
    /// # Errors
    ///
    /// Refuses an IPv6 peer before the system sees it. Returns any other error
    /// of the system, and an error if it took only a part.
    pub fn send(&self, peer: Peer, bytes: &[u8]) -> io::Result<bool> {
        let SocketAddr::V4(to) = peer.0 else {
            return Err(ErrorKind::InvalidInput.into());
        };
        match self.socket.send_to(bytes, to) {
            Ok(sent) if sent == bytes.len() => Ok(true),
            Ok(_) => Err(ErrorKind::WriteZero.into()),
            Err(error) if error.kind() == ErrorKind::WouldBlock => Ok(false),
            Err(error) => Err(error),
        }
    }
}
