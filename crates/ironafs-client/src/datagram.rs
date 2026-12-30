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

/// Independent readiness and error hints reported for one mount role.
#[expect(
    clippy::struct_excessive_bools,
    reason = "seams spec 5.7a, point 1 fixes these four independent poll event flags"
)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MountEvents {
    /// The descriptor reported readable (`POLLIN`).
    pub readable: bool,
    /// The descriptor reported an error (`POLLERR`).
    pub error: bool,
    /// The descriptor reported hangup (`POLLHUP`).
    pub hangup: bool,
    /// The descriptor was reported invalid (`POLLNVAL`).
    pub invalid: bool,
}

/// Outcome of one bounded multi-role mount wait on the transport.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WaitMount {
    /// The transport does not support the bounded multi-role mount wait.
    Unsupported,
    /// The requested interval elapsed with no role reporting events.
    TimedOut,
    /// A signal interrupted the wait; not retried internally.
    Interrupted,
    /// At least one role reported events.
    Ready {
        /// Hints reported for the mount device.
        device: MountEvents,
        /// Hints reported for the UDP socket.
        udp: MountEvents,
        /// Whether a nonblocking stop-channel read obtained a wake byte.
        stop_byte: bool,
    },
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

    /// Requests one bounded wait of 1 to 250 milliseconds over the mount
    /// device, UDP socket and stop channel without changing descriptor modes
    /// or consuming device or UDP payloads. Default: `Ok(WaitMount::Unsupported)`.
    ///
    /// # Errors
    ///
    /// Returns an [`ErrorKind`] if the interval is out of range, the wait
    /// fails, or the stop channel reports EOF, hangup, error, invalidity or a
    /// read error other than `WouldBlock` or `Interrupted`.
    fn wait_mount(&mut self, timeout_ms: i64) -> Result<WaitMount, ErrorKind> {
        let _ = timeout_ms;
        Ok(WaitMount::Unsupported)
    }
}

#[cfg(test)]
mod tests;
