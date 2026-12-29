// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The IPv4 socket as the connection owner's transport.

use std::{io::ErrorKind, net::Ipv4Addr};

use ironafs_client::{CheckedSend, Datagram, Io, Received, SendCutoff, SendRefusal, WaitRead};
use ironafs_net::{RECEIVE_SIZE, Udp4, Udp4Error, UdpWaitRead};
use ironafs_rx::{AddrFamily, EndpointGeneration, Peer, machine::Local};

/// The callback port convention of callbacks.md, 5.1.1, point 2.
pub const CALLBACK_PORT: u16 = 7001;

/// The one local endpoint of a run. It is never opened again.
pub const LINK_ENDPOINT: Local = (AddrFamily::V4, EndpointGeneration(1));

/// One bound socket.
#[derive(Debug)]
pub struct Link {
    socket: Udp4,
}

impl Link {
    /// Binds a local address and port, as [`Udp4::bind`] does.
    ///
    /// # Errors
    ///
    /// Returns the system's error.
    pub fn bind(address: Ipv4Addr, port: u16) -> Result<Self, Udp4Error> {
        Ok(Self {
            socket: Udp4::bind(address, port)?,
        })
    }

    /// The bound port.
    ///
    /// # Errors
    ///
    /// Returns the system's error.
    pub fn port(&self) -> Result<u16, Udp4Error> {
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
        send_result(self.socket.send(peer, bytes))
    }

    fn send_checked(
        &mut self,
        local: Local,
        peer: Peer,
        bytes: &[u8],
        endpoints: [Peer; 2],
        time: &mut dyn FnMut() -> Result<(), SendCutoff>,
    ) -> CheckedSend<Io<()>> {
        if local != LINK_ENDPOINT {
            return CheckedSend::Refused(SendRefusal::Destination);
        }
        match self.socket.send_checked(peer, bytes, endpoints, time) {
            CheckedSend::Refused(refusal) => CheckedSend::Refused(refusal),
            CheckedSend::Attempted { result, cutoff } => CheckedSend::Attempted {
                result: send_result(result),
                cutoff,
            },
        }
    }

    fn can_wait_read(&self) -> bool {
        cfg!(target_os = "linux")
    }

    fn wait_read(&mut self) -> Result<WaitRead, ErrorKind> {
        match self.socket.wait_read() {
            Ok(UdpWaitRead::Ready) => Ok(WaitRead::Ready),
            Ok(UdpWaitRead::TimedOut) => Ok(WaitRead::TimedOut),
            Ok(UdpWaitRead::Interrupted) => Ok(WaitRead::Interrupted),
            Ok(UdpWaitRead::Unsupported) => Ok(WaitRead::Unsupported),
            Err(error) => Err(error.kind()),
        }
    }
}

fn send_result(result: Result<bool, Udp4Error>) -> Io<()> {
    match result {
        Ok(true) => Io::Accepted(()),
        Ok(false) => Io::WouldBlock,
        Err(error) => Io::Error(error.kind()),
    }
}
