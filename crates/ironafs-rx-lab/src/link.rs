// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The IPv4 socket as the connection owner's transport.

#[cfg(any(unix, test))]
use std::io;
#[cfg(unix)]
use std::os::fd::BorrowedFd;
use std::{io::ErrorKind, net::Ipv4Addr};

#[cfg(any(target_os = "linux", test))]
use ironafs_client::MountEvents;
#[cfg(any(unix, test))]
use ironafs_client::WaitMount;
use ironafs_client::{CheckedSend, Datagram, Io, Received, SendCutoff, SendRefusal, WaitRead};
use ironafs_net::{RECEIVE_SIZE, Udp4, Udp4Error, UdpWaitRead};
use ironafs_rx::{AddrFamily, EndpointGeneration, Peer, machine::Local};

#[cfg(any(target_os = "linux", test))]
use crate::mount::stop::StopRead;
#[cfg(unix)]
use crate::mount::stop::StopReader;

#[cfg(test)]
mod tests;

/// The callback port convention of callbacks.md, 5.1.1, point 2.
pub const CALLBACK_PORT: u16 = 7001;

/// The one local endpoint of a run. It is never opened again.
pub const LINK_ENDPOINT: Local = (AddrFamily::V4, EndpointGeneration(1));

/// One bound socket.
#[derive(Debug)]
pub struct Link {
    socket: Option<Udp4>,
}

impl Link {
    /// Binds a local address and port, as [`Udp4::bind`] does.
    ///
    /// # Errors
    ///
    /// Returns the system's error.
    pub fn bind(address: Ipv4Addr, port: u16) -> Result<Self, Udp4Error> {
        Ok(Self {
            socket: Some(Udp4::bind(address, port)?),
        })
    }

    /// The bound port.
    ///
    /// # Errors
    ///
    /// Returns the system's error.
    pub fn port(&self) -> Result<u16, Udp4Error> {
        self.socket()?.port()
    }

    fn socket(&self) -> Result<&Udp4, Udp4Error> {
        self.socket
            .as_ref()
            .ok_or_else(|| Udp4Error::System(ErrorKind::NotConnected.into()))
    }

    #[cfg(any(target_os = "linux", test))]
    pub(crate) fn close(&mut self) {
        self.socket = None;
    }
}

impl Datagram for Link {
    fn receive(&mut self, bytes: &mut [u8]) -> Io<Received> {
        let Some(bytes) = bytes.first_chunk_mut::<RECEIVE_SIZE>() else {
            return Io::Error(ErrorKind::InvalidInput);
        };
        match self.socket().and_then(|socket| socket.receive(bytes)) {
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
        send_result(self.socket().and_then(|socket| socket.send(peer, bytes)))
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
        let Ok(socket) = self.socket() else {
            return CheckedSend::Refused(SendRefusal::Destination);
        };
        match socket.send_checked(peer, bytes, endpoints, time) {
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
        match self.socket().and_then(Udp4::wait_read) {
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

/// One bound IPv4 UDP socket paired with borrowed mount device and
/// stop-channel descriptors (seams and scheduling §5.7a, points 1, 6 and 7).
///
/// On Linux, [`Datagram::wait_mount`] delegates to [`Udp4::wait_mount`] over
/// three entries (device, UDP, stop) with no network-change descriptor, and
/// performs one nonblocking byte read when the stop channel is readable. On
/// non-Linux Unix targets it returns [`WaitMount::Unsupported`].
#[cfg(unix)]
#[derive(Debug)]
pub struct MountLink<'a> {
    link: Option<Link>,
    device: BorrowedFd<'a>,
    stop: &'a StopReader,
}

#[cfg(unix)]
impl<'a> MountLink<'a> {
    /// Pairs a bound [`Link`] with borrowed mount device and stop descriptors.
    ///
    /// On Linux, verifies that `O_NONBLOCK` is set on `device`'s open file
    /// description via [`crate::mount::linux::fd_has_nonblocking`], because
    /// the mount driver reads the same open file description. On non-Linux
    /// Unix targets, performs no descriptor check and returns `Ok(Self)`
    /// because [`Datagram::wait_mount`] always returns
    /// [`WaitMount::Unsupported`] there.
    ///
    /// # Errors
    ///
    /// On Linux, returns [`ErrorKind::InvalidInput`] if `O_NONBLOCK` is clear
    /// on `device`, or the operating system's error if
    /// `/proc/self/fdinfo/<fd>` cannot be read or parsed. Never returns an
    /// error on non-Linux Unix targets.
    pub fn new(link: Link, device: BorrowedFd<'a>, stop: &'a StopReader) -> io::Result<Self> {
        #[cfg(target_os = "linux")]
        {
            require_nonblocking_device(crate::mount::linux::fd_has_nonblocking(device))?;
        }
        Ok(Self {
            link: Some(link),
            device,
            stop,
        })
    }

    /// The bound UDP port.
    ///
    /// # Errors
    ///
    /// Returns the system's error.
    pub fn port(&self) -> Result<u16, Udp4Error> {
        self.link
            .as_ref()
            .ok_or_else(|| Udp4Error::System(ErrorKind::NotConnected.into()))?
            .port()
    }

    /// Reports whether optional fourth-descriptor network-change observation
    /// is available (seams and scheduling §5.7a, point 7). Always `false`
    /// without a network-change source.
    #[must_use]
    pub const fn network_change_available(&self) -> bool {
        false
    }

    /// Closes the socket after the owner revokes and purges its work.
    pub fn close(&mut self) {
        self.link = None;
    }

    /// Releases the borrows and returns the underlying [`Link`], if open.
    #[must_use]
    pub fn into_link(self) -> Option<Link> {
        self.link
    }
}

#[cfg(unix)]
impl Datagram for MountLink<'_> {
    fn receive(&mut self, bytes: &mut [u8]) -> Io<Received> {
        self.link
            .as_mut()
            .map_or(Io::Error(ErrorKind::NotConnected), |link| {
                link.receive(bytes)
            })
    }

    fn send(&mut self, local: Local, peer: Peer, bytes: &[u8]) -> Io<()> {
        self.link
            .as_mut()
            .map_or(Io::Error(ErrorKind::NotConnected), |link| {
                link.send(local, peer, bytes)
            })
    }

    fn send_checked(
        &mut self,
        local: Local,
        peer: Peer,
        bytes: &[u8],
        endpoints: [Peer; 2],
        time: &mut dyn FnMut() -> Result<(), SendCutoff>,
    ) -> CheckedSend<Io<()>> {
        self.link
            .as_mut()
            .map_or(CheckedSend::Refused(SendRefusal::Destination), |link| {
                link.send_checked(local, peer, bytes, endpoints, time)
            })
    }

    fn can_wait_read(&self) -> bool {
        self.link.as_ref().is_some_and(Link::can_wait_read)
    }

    fn wait_read(&mut self) -> Result<WaitRead, ErrorKind> {
        self.link
            .as_mut()
            .ok_or(ErrorKind::NotConnected)?
            .wait_read()
    }

    fn wait_mount(&mut self, timeout_ms: i64) -> Result<WaitMount, ErrorKind> {
        let link = self.link.as_mut().ok_or(ErrorKind::NotConnected)?;
        #[cfg(target_os = "linux")]
        {
            map_mount_wait(
                link.socket().map_err(|error| error.kind())?.wait_mount(
                    self.device,
                    self.stop.as_fd(),
                    timeout_ms,
                ),
                || self.stop.try_read_byte(),
            )
        }
        #[cfg(not(target_os = "linux"))]
        {
            let _ = (self.device, self.stop);
            link.wait_mount(timeout_ms)
        }
    }
}

#[cfg(any(target_os = "linux", test))]
fn require_nonblocking_device(checked: io::Result<bool>) -> io::Result<()> {
    if checked? {
        Ok(())
    } else {
        Err(io::Error::new(
            ErrorKind::InvalidInput,
            "mount device must have O_NONBLOCK set",
        ))
    }
}

/// Maps an I/O error's kind while keeping `ErrorKind::Interrupted` distinct
/// from normal signal-interruption returns.
#[cfg(any(target_os = "linux", test))]
fn non_interrupted_kind(error: &io::Error) -> ErrorKind {
    match error.kind() {
        ErrorKind::Interrupted => ErrorKind::Other,
        kind => kind,
    }
}

/// Resolves stop-channel poll hints and performs at most one nonblocking byte
/// read when readable (seams and scheduling §5.7a, points 1 and 6).
#[cfg(any(target_os = "linux", test))]
fn resolve_stop(
    stop: MountEvents,
    read_stop: impl FnOnce() -> io::Result<StopRead>,
) -> Result<bool, ErrorKind> {
    if stop.invalid {
        return Err(ErrorKind::InvalidInput);
    }
    if stop.error {
        return Err(ErrorKind::Other);
    }
    if stop.readable {
        match read_stop() {
            Ok(StopRead::Byte) => Ok(true),
            Ok(StopRead::Eof) => Err(ErrorKind::UnexpectedEof),
            Ok(StopRead::Empty | StopRead::Interrupted) => {
                if stop.hangup {
                    Err(ErrorKind::BrokenPipe)
                } else {
                    Ok(false)
                }
            }
            Err(error) => Err(non_interrupted_kind(&error)),
        }
    } else if stop.hangup {
        Err(ErrorKind::BrokenPipe)
    } else {
        Ok(false)
    }
}

#[cfg(any(target_os = "linux", test))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum MountPoll {
    TimedOut {
        has_network: bool,
    },
    Interrupted,
    Ready {
        device: MountEvents,
        udp: MountEvents,
        stop: MountEvents,
        has_network: bool,
    },
}

#[cfg(any(target_os = "linux", test))]
fn map_mount_poll(
    poll: MountPoll,
    read_stop: impl FnOnce() -> io::Result<StopRead>,
) -> Result<WaitMount, ErrorKind> {
    match poll {
        MountPoll::TimedOut { has_network: false } => Ok(WaitMount::TimedOut),
        MountPoll::TimedOut { has_network: true } => Err(ErrorKind::InvalidData),
        MountPoll::Interrupted => Ok(WaitMount::Interrupted),
        MountPoll::Ready {
            device,
            udp,
            stop,
            has_network,
        } => {
            if has_network {
                return Err(ErrorKind::InvalidData);
            }
            let stop_byte = resolve_stop(stop, read_stop)?;
            Ok(WaitMount::Ready {
                device,
                udp,
                stop_byte,
            })
        }
    }
}

#[cfg(target_os = "linux")]
fn map_mount_wait(
    waited: Result<ironafs_os::PollMount, ironafs_os::PollMountError>,
    read_stop: impl FnOnce() -> io::Result<StopRead>,
) -> Result<WaitMount, ErrorKind> {
    use ironafs_os::{PollMount, PollMountError, PollMountFlags};

    let map_events = |flags: PollMountFlags| MountEvents {
        readable: flags.readable,
        error: flags.errors.err,
        hangup: flags.errors.hup,
        invalid: flags.errors.nval,
    };

    match waited {
        Ok(PollMount::TimedOut { network_change }) => map_mount_poll(
            MountPoll::TimedOut {
                has_network: network_change.is_some(),
            },
            read_stop,
        ),
        Ok(PollMount::Interrupted) => map_mount_poll(MountPoll::Interrupted, read_stop),
        Ok(PollMount::Ready(roles)) => map_mount_poll(
            MountPoll::Ready {
                device: map_events(roles.device),
                udp: map_events(roles.udp),
                stop: map_events(roles.stop),
                has_network: roles.network_change.is_some(),
            },
            read_stop,
        ),
        Err(PollMountError::InvalidTimeout { .. }) => Err(ErrorKind::InvalidInput),
        Err(PollMountError::Failed(error)) => Err(non_interrupted_kind(&error)),
        Err(PollMountError::Unexpected { .. }) => Err(ErrorKind::Other),
    }
}
