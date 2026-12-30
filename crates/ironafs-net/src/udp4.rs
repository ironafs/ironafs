// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! One unconnected IPv4 UDP socket whose sends and receives never wait,
//! with an optional Linux readability wait. Other systems build it for tests;
//! how their sockets report errors is not measured.

#[cfg(target_os = "linux")]
use std::os::fd::{AsFd, BorrowedFd};
use std::{
    error::Error,
    fmt,
    io::{self, ErrorKind},
    net::{Ipv4Addr, SocketAddr, SocketAddrV4, UdpSocket},
};

#[cfg(target_os = "linux")]
use ironafs_os::{PollMount, PollMountError, PollRead, PollReadError};
use ironafs_rx::{
    Peer,
    datagram::{CheckedSend, SendCutoff, SendRefusal},
    packet::PACKET_MAX,
};

/// One octet more than the largest packet, so that a longer datagram shows.
pub const RECEIVE_SIZE: usize = PACKET_MAX + 1;

/// What one read copied into the caller's buffer.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Received {
    /// Octets copied.
    pub len: usize,
    /// Whether the datagram was longer than a packet may be. What lay past
    /// the buffer is lost.
    pub cut: bool,
    /// Where the system says it came from.
    pub peer: Peer,
}

impl fmt::Debug for Received {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Received")
            .field("len", &self.len)
            .field("cut", &self.cut)
            .finish_non_exhaustive()
    }
}

/// The outcome of one bounded readability wait on the socket.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UdpWaitRead {
    /// The socket reported readable; the caller still receives nonblockingly.
    Ready,
    /// The requested 1 ms wait elapsed with no readiness reported.
    TimedOut,
    /// A signal interrupted the wait; not retried internally.
    Interrupted,
    /// This platform does not support the bounded single-socket read wait.
    Unsupported,
}

/// Why the socket did not do what was asked.
#[derive(Debug)]
pub enum Udp4Error {
    /// The peer is not an IPv4 one; the system was not asked.
    Family,
    /// The system took only a part of the datagram.
    Short,
    /// The system's own error.
    System(io::Error),
    /// The Linux readability wait failed or reported a socket error.
    #[cfg(target_os = "linux")]
    Wait(PollReadError),
}

impl Udp4Error {
    /// The error's kind; the first two have the nearest one.
    #[must_use]
    pub fn kind(&self) -> ErrorKind {
        match self {
            Self::Family => ErrorKind::InvalidInput,
            Self::Short => ErrorKind::WriteZero,
            Self::System(error) => error.kind(),
            #[cfg(target_os = "linux")]
            Self::Wait(error) => match error {
                PollReadError::Failed(inner) => inner.kind(),
                PollReadError::Socket(_) | PollReadError::Unexpected { .. } => ErrorKind::Other,
            },
        }
    }
}

impl fmt::Display for Udp4Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Family => f.write_str("the peer has no IPv4 address"),
            Self::Short => f.write_str("the system took only a part of the datagram"),
            Self::System(error) => write!(f, "the IPv4 socket failed: {error}"),
            #[cfg(target_os = "linux")]
            Self::Wait(error) => write!(f, "the IPv4 socket wait failed: {error}"),
        }
    }
}

impl Error for Udp4Error {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Family | Self::Short => None,
            Self::System(error) => Some(error),
            #[cfg(target_os = "linux")]
            Self::Wait(error) => Some(error),
        }
    }
}

/// An IPv4 UDP socket.
#[derive(Debug)]
pub struct Udp4 {
    socket: UdpSocket,
}

impl Udp4 {
    /// Binds a local address and port. `Ipv4Addr::UNSPECIFIED` stands for
    /// every local address, and port 0 lets the system choose one.
    ///
    /// # Errors
    ///
    /// Returns the system's error if the port cannot be bound, or the socket
    /// cannot be made non-blocking.
    pub fn bind(address: Ipv4Addr, port: u16) -> Result<Self, Udp4Error> {
        let socket =
            UdpSocket::bind(SocketAddrV4::new(address, port)).map_err(Udp4Error::System)?;
        socket.set_nonblocking(true).map_err(Udp4Error::System)?;
        Ok(Self { socket })
    }

    /// The bound port.
    ///
    /// # Errors
    ///
    /// Returns the system's error if it cannot name the socket.
    pub fn port(&self) -> Result<u16, Udp4Error> {
        let address = self.socket.local_addr().map_err(Udp4Error::System)?;
        Ok(address.port())
    }

    /// Reads one datagram if one is ready; `None` says that none is.
    ///
    /// # Errors
    ///
    /// Returns any other error of the system. The caller decides whether to
    /// read again.
    pub fn receive(&self, bytes: &mut [u8; RECEIVE_SIZE]) -> Result<Option<Received>, Udp4Error> {
        // Unix fills the buffer with the beginning of a longer datagram and
        // drops the rest, so the extra octet is what shows it.
        let read = loop {
            match self.socket.recv_from(bytes) {
                Err(error) if error.kind() == ErrorKind::Interrupted => {}
                read => break read,
            }
        };
        match read {
            Ok((len, from)) => Ok(Some(Received {
                len,
                cut: len > PACKET_MAX,
                peer: Peer(from),
            })),
            Err(error) if error.kind() == ErrorKind::WouldBlock => Ok(None),
            Err(error) => Err(Udp4Error::System(error)),
        }
    }

    /// Hands one whole datagram to the system. `false` says that it had no
    /// room and took nothing.
    ///
    /// # Errors
    ///
    /// Refuses an IPv6 peer before the system sees it. Returns any other error
    /// of the system, and an error if it took only a part.
    pub fn send(&self, peer: Peer, bytes: &[u8]) -> Result<bool, Udp4Error> {
        let SocketAddr::V4(to) = peer.0 else {
            return Err(Udp4Error::Family);
        };
        let sent = loop {
            match self.socket.send_to(bytes, to) {
                Err(error) if error.kind() == ErrorKind::Interrupted => {}
                sent => break sent,
            }
        };
        send_result(sent, bytes.len())
    }

    /// Checks the fixed destinations and the clock around one system call.
    /// An interruption is returned to the caller for a fresh arbitration.
    #[must_use]
    pub fn send_checked(
        &self,
        peer: Peer,
        bytes: &[u8],
        endpoints: [Peer; 2],
        time: impl FnMut() -> Result<(), SendCutoff>,
    ) -> CheckedSend<Result<bool, Udp4Error>> {
        checked_send(peer, bytes.len(), endpoints, time, |to| {
            self.socket.send_to(bytes, to)
        })
    }

    /// Requests one 1 ms readability wait on Linux without changing the
    /// socket mode or consuming any payload; kernel rounding and scheduling
    /// can delay the return. Non-Linux builds return
    /// [`UdpWaitRead::Unsupported`].
    ///
    /// # Errors
    ///
    /// On Linux, returns [`Udp4Error::Wait`] if `poll(2)` reports a socket
    /// error without `POLLIN`, fails with an errno other than `EINTR`, or
    /// returns an unexpected `(status, revents)` pair.
    #[cfg(target_os = "linux")]
    pub fn wait_read(&self) -> Result<UdpWaitRead, Udp4Error> {
        wait_result(ironafs_os::poll_read(self.socket.as_fd()))
    }

    /// Requests one 1 ms readability wait on Linux without changing the
    /// socket mode or consuming any payload; kernel rounding and scheduling
    /// can delay the return. Non-Linux builds return
    /// [`UdpWaitRead::Unsupported`].
    ///
    /// # Errors
    ///
    /// Never returns an error on non-Linux targets.
    #[cfg(not(target_os = "linux"))]
    pub fn wait_read(&self) -> Result<UdpWaitRead, Udp4Error> {
        let _ = &self.socket;
        Ok(UdpWaitRead::Unsupported)
    }

    /// Requests one bounded wait of 1 to 250 milliseconds on Linux over
    /// `device`, this socket and `stop`, with no network-change descriptor
    /// (ADR 0005, sheet 31; seams and scheduling §5.7a, points 1 and 7).
    ///
    /// Descriptors remain borrowed and their modes and contents are preserved.
    ///
    /// # Errors
    ///
    /// Returns [`PollMountError::InvalidTimeout`] before polling if
    /// `timeout_ms` is outside 1 through 250 ms, [`PollMountError::Failed`]
    /// for a system error other than interruption, or
    /// [`PollMountError::Unexpected`] for a malformed poll result.
    #[cfg(target_os = "linux")]
    pub fn wait_mount(
        &self,
        device: BorrowedFd<'_>,
        stop: BorrowedFd<'_>,
        timeout_ms: i64,
    ) -> Result<PollMount, PollMountError> {
        wait_mount_with(
            device,
            self.socket.as_fd(),
            stop,
            timeout_ms,
            ironafs_os::poll_mount,
        )
    }
}

/// Forwards the three mount roles in exact sheet-31 order with no fourth
/// network-change descriptor.
#[cfg(any(target_os = "linux", test))]
fn wait_mount_with<F, R>(
    device: F,
    udp: F,
    stop: F,
    timeout_ms: i64,
    poll: impl FnOnce(F, F, F, Option<F>, i64) -> R,
) -> R {
    poll(device, udp, stop, None, timeout_ms)
}

#[cfg(target_os = "linux")]
fn wait_result(result: Result<PollRead, PollReadError>) -> Result<UdpWaitRead, Udp4Error> {
    match result {
        Ok(PollRead::Readable) => Ok(UdpWaitRead::Ready),
        Ok(PollRead::TimedOut) => Ok(UdpWaitRead::TimedOut),
        Ok(PollRead::Interrupted) => Ok(UdpWaitRead::Interrupted),
        Err(error) => Err(Udp4Error::Wait(error)),
    }
}

/// Arbitrates one system call. In particular, interruption returns through
/// this bracket before the owner can decide whether to repeat.
fn checked_send(
    peer: Peer,
    length: usize,
    endpoints: [Peer; 2],
    mut time: impl FnMut() -> Result<(), SendCutoff>,
    attempt: impl FnOnce(SocketAddrV4) -> io::Result<usize>,
) -> CheckedSend<Result<bool, Udp4Error>> {
    let SocketAddr::V4(to) = peer.0 else {
        return CheckedSend::Refused(SendRefusal::Destination);
    };
    if !endpoints.contains(&peer) {
        return CheckedSend::Refused(SendRefusal::Destination);
    }
    if let Err(reason) = time() {
        return CheckedSend::Refused(SendRefusal::Cutoff(reason));
    }
    let sent = attempt(to);
    let cutoff = time().err();
    CheckedSend::Attempted {
        result: send_result(sent, length),
        cutoff,
    }
}

fn send_result(sent: io::Result<usize>, length: usize) -> Result<bool, Udp4Error> {
    match sent {
        Ok(sent) if sent == length => Ok(true),
        Ok(_) => Err(Udp4Error::Short),
        Err(error) if error.kind() == ErrorKind::WouldBlock => Ok(false),
        Err(error) => Err(Udp4Error::System(error)),
    }
}

#[cfg(test)]
mod tests;
