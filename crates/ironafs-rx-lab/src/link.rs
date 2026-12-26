// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The IPv4 socket as the connection owner's transport.

use std::io::{self, ErrorKind};

use ironafs_client::{Datagram, Io, Received};
use ironafs_net::{RECEIVE_SIZE, Udp4};
use ironafs_rx::{AddrFamily, EndpointGeneration, Peer, machine::Local};

/// The one local endpoint of a run. It is never opened again.
pub const LINK_ENDPOINT: Local = (AddrFamily::V4, EndpointGeneration(1));

/// One bound socket.
#[derive(Debug)]
pub struct Link {
    socket: Udp4,
}

impl Link {
    /// Binds the port; 0 lets the system choose.
    ///
    /// # Errors
    ///
    /// Returns the system's error.
    pub fn bind(port: u16) -> io::Result<Self> {
        Ok(Self {
            socket: Udp4::bind(port)?,
        })
    }

    /// The bound port.
    ///
    /// # Errors
    ///
    /// Returns the system's error.
    pub fn port(&self) -> io::Result<u16> {
        self.socket.port()
    }
}

impl Datagram for Link {
    fn receive(&mut self, bytes: &mut [u8]) -> Io<Received> {
        let Some(bytes) = bytes.first_chunk_mut::<RECEIVE_SIZE>() else {
            return Io::Error(ErrorKind::InvalidInput);
        };
        match self.socket.receive(bytes) {
            Ok(Some(read)) => Io::Accepted(Received {
                len: read.len,
                cut: read.cut,
                local: LINK_ENDPOINT,
                peer: read.peer,
            }),
            Ok(None) => Io::WouldBlock,
            Err(error) => Io::Error(error.kind()),
        }
    }

    fn send(&mut self, local: Local, peer: Peer, bytes: &[u8]) -> Io<()> {
        if local != LINK_ENDPOINT {
            return Io::Error(ErrorKind::InvalidInput);
        }
        match self.socket.send(peer, bytes) {
            Ok(true) => Io::Accepted(()),
            Ok(false) => Io::WouldBlock,
            Err(error) => Io::Error(error.kind()),
        }
    }
}
