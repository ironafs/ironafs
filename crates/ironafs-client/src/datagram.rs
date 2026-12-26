// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Nonblocking datagrams under the connection owner's ordering.

use ironafs_rx::{Peer, machine::Local};
use std::{fmt, io::ErrorKind};

/// One transport operation's result.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Io<T> {
    /// The transport accepted the operation.
    Accepted(T),
    /// The transport took no datagram.
    WouldBlock,
    /// A hard transport error.
    Error(ErrorKind),
}

/// Metadata of the prefix copied into the receive buffer.
#[derive(Clone, Copy)]
pub struct Received {
    /// End of the copied prefix.
    pub len: usize,
    /// Whether the original datagram was longer.
    pub cut: bool,
    /// Local receiving family and generation.
    pub local: Local,
    /// Reported source endpoint.
    pub peer: Peer,
}

impl fmt::Debug for Received {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Received")
            .field("len", &self.len)
            .field("cut", &self.cut)
            .field("local", &self.local)
            .finish_non_exhaustive()
    }
}

/// I/O supplied by the wrapper. Both operations return without waiting.
pub trait Datagram {
    /// Reads one datagram, keeping its prefix even on truncation.
    fn receive(&mut self, bytes: &mut [u8]) -> Io<Received>;

    /// Attempts to hand the entire datagram to one destination.
    fn send(&mut self, local: Local, peer: Peer, bytes: &[u8]) -> Io<()>;
}
