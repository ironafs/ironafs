// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Nonblocking datagrams under the connection owner's ordering.

pub use ironafs_rx::datagram::{CheckedSend, SendCutoff, SendRefusal};
use ironafs_rx::{Peer, machine::Local};
use std::{fmt, io::ErrorKind};

/// Outcome of one bounded readability wait on the transport.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WaitRead {
    /// The transport reported readable; the caller still receives nonblockingly.
    Ready,
    /// The requested 1 ms wait elapsed with no readiness reported.
    TimedOut,
    /// A signal interrupted the wait; not retried internally.
    Interrupted,
    /// The transport does not support a bounded single-socket read wait.
    Unsupported,
}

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

/// I/O supplied by the wrapper. Sends and receives return without waiting;
/// [`Datagram::wait_read`] is an optional bounded readability wait.
pub trait Datagram {
    /// Reads one datagram, keeping its prefix even on truncation.
    fn receive(&mut self, bytes: &mut [u8]) -> Io<Received>;

    /// Attempts to hand the entire datagram to one destination.
    fn send(&mut self, local: Local, peer: Peer, bytes: &[u8]) -> Io<()>;

    /// Checks both fixed endpoints and samples `time` before and after one
    /// socket attempt. Returns interruption to the owner like any OS error.
    /// A transport without checked sends refuses without using the socket.
    fn send_checked(
        &mut self,
        _local: Local,
        _peer: Peer,
        _bytes: &[u8],
        _endpoints: [Peer; 2],
        _time: &mut dyn FnMut() -> Result<(), SendCutoff>,
    ) -> CheckedSend<Io<()>> {
        CheckedSend::Refused(SendRefusal::Destination)
    }

    /// Reports without sampling time or waiting whether this transport opts
    /// into bounded single-socket readability waits. Default: `false`.
    fn can_wait_read(&self) -> bool {
        false
    }

    /// Requests one 1 ms readability wait without changing socket mode or
    /// consuming any payload; kernel rounding and scheduling can delay the
    /// return. Default: `Ok(WaitRead::Unsupported)`.
    ///
    /// # Errors
    ///
    /// Returns a non-interruption [`ErrorKind`] on a wait or socket error.
    fn wait_read(&mut self) -> Result<WaitRead, ErrorKind> {
        Ok(WaitRead::Unsupported)
    }
}
