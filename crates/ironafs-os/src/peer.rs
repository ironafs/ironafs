// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! A local socket peer's credentials, as the operating system attests
//! them (ADR 0005, sheet 13; ADR 0004, C43, point 4), and the checks every
//! read of them passes, whatever operating system made it.
//!
//! The credentials are those the kernel recorded when the connection was
//! made ("those that were in effect at the time of the call to connect(2),
//! listen(2), or socketpair(2)", unix(7)), not the peer's current ones: a
//! process that changes identity after connecting still shows its old one,
//! and a connection handed to another process still carries its opener's.
//! The ids are as the reading process's user namespace sees them; an id
//! with no mapping there reads as the overflow id (`nobody`, 65534 by
//! default). Which peer may do what is the caller's policy.

use std::error::Error;
use std::fmt;
use std::io;

#[cfg(test)]
mod tests;

/// A socket peer's process id, user id and group id, as the kernel
/// recorded them when the connection was made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PeerCredentials {
    pid: i32,
    uid: u32,
    gid: u32,
}

impl PeerCredentials {
    /// The peer's process id, as this process's pid namespace sees it.
    #[must_use]
    pub fn pid(&self) -> i32 {
        self.pid
    }

    /// The peer's effective user id at connection time.
    #[must_use]
    pub fn uid(&self) -> u32 {
        self.uid
    }

    /// The peer's effective group id at connection time.
    #[must_use]
    pub fn gid(&self) -> u32 {
        self.gid
    }
}

/// Why a peer's credentials could not be read.
#[derive(Debug)]
pub enum PeerError {
    /// The socket is not connected to a peer (a listener, or an unconnected
    /// socket, wrapped as a stream); the error carries the errno.
    NotConnected(io::Error),
    /// The socket is not a stream socket (a datagram socket wrapped as a
    /// stream, a pair's included); the value is the type it reported.
    NotStream(i32),
    /// The call failed; the error carries its errno.
    Failed(io::Error),
    /// A call reported a length other than its value's size, so the
    /// value cannot be trusted.
    Length {
        /// The length the call reported.
        returned: usize,
        /// The structure's size.
        expected: usize,
    },
    /// The kernel reported no peer credentials (each id -1): the socket
    /// is not a Unix stream or a socket pair.
    NoCredentials,
}

impl fmt::Display for PeerError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotConnected(error) => {
                write!(formatter, "the socket has no connected peer: {error}")
            }
            Self::NotStream(kind) => {
                write!(formatter, "the socket is not a Unix stream (type {kind})")
            }
            Self::Failed(error) => {
                write!(formatter, "reading the peer's credentials failed: {error}")
            }
            Self::NoCredentials => {
                formatter.write_str("the kernel holds no credentials for the socket's peer")
            }
            Self::Length { returned, expected } => write!(
                formatter,
                "a read of the peer's socket came back {returned} bytes long, not {expected}"
            ),
        }
    }
}

impl Error for PeerError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::NotConnected(error) | Self::Failed(error) => Some(error),
            Self::Length { .. } | Self::NotStream(_) | Self::NoCredentials => None,
        }
    }
}

/// What one credential read returned: the call's result, the length it
/// reported back, the structure's size, and the values it wrote.
#[derive(Debug)]
#[cfg_attr(
    all(not(target_os = "linux"), not(test)),
    expect(
        dead_code,
        reason = "used by the Linux site; the macOS part joins with its own"
    )
)]
pub(crate) struct Read {
    pub(crate) result: io::Result<()>,
    pub(crate) returned: usize,
    pub(crate) expected: usize,
    pub(crate) pid: i32,
    pub(crate) uid: u32,
    pub(crate) gid: u32,
}

/// The credentials of one read, only if the call succeeded, reported
/// exactly the structure's size, and named real ids: the kernel answers -1
/// for each id of a socket with no peer credentials (a datagram socket that
/// is not one of a pair, or one that is not a Unix socket), and -1 is no
/// user's or group's id.
///
/// # Errors
///
/// [`PeerError::Failed`] with the call's error, [`PeerError::Length`], or
/// [`PeerError::NoCredentials`].
#[cfg_attr(
    all(not(target_os = "linux"), not(test)),
    expect(
        dead_code,
        reason = "used by the Linux site; the macOS part joins with its own"
    )
)]
pub(crate) fn checked(read: Read) -> Result<PeerCredentials, PeerError> {
    read.result.map_err(PeerError::Failed)?;
    if read.returned != read.expected {
        return Err(PeerError::Length {
            returned: read.returned,
            expected: read.expected,
        });
    }
    if read.uid == u32::MAX || read.gid == u32::MAX {
        return Err(PeerError::NoCredentials);
    }
    Ok(PeerCredentials {
        pid: read.pid,
        uid: read.uid,
        gid: read.gid,
    })
}

/// What one socket-type read returned: the call's result, the length it
/// reported back, the size of the value it was given, and the type it
/// wrote.
#[derive(Debug)]
#[cfg_attr(
    all(not(target_os = "linux"), not(test)),
    expect(
        dead_code,
        reason = "used by the Linux site; the macOS part joins with its own"
    )
)]
pub(crate) struct KindRead {
    pub(crate) result: io::Result<()>,
    pub(crate) returned: usize,
    /// The site's proved size of the option's value (an `int`'s for
    /// `SO_TYPE`), which the caller supplies: not input to check. A wrong
    /// value can admit a short read.
    pub(crate) expected: usize,
    pub(crate) kind: i32,
}

/// Nothing, only if the type read succeeded, reported exactly the value's
/// size, and named `stream`, the site's proved constant for a stream
/// socket. A datagram socket, a pair's included, is refused: a datagram
/// socket of a pair can be connected to another peer without the kernel
/// replacing the pair's credentials.
///
/// The caller supplies the read's `expected` size and `stream` as the
/// site's proved constants: a wrong one admits a short read or another
/// type, so neither may come from the socket or its peer.
///
/// # Errors
///
/// In this order: [`PeerError::Failed`] with the call's error,
/// [`PeerError::Length`], or [`PeerError::NotStream`] with the type read.
#[cfg_attr(
    all(not(target_os = "linux"), not(test)),
    expect(
        dead_code,
        reason = "used by the Linux site; the macOS part joins with its own"
    )
)]
pub(crate) fn stream_checked(read: KindRead, stream: i32) -> Result<(), PeerError> {
    read.result.map_err(PeerError::Failed)?;
    if read.returned != read.expected {
        return Err(PeerError::Length {
            returned: read.returned,
            expected: read.expected,
        });
    }
    if read.kind != stream {
        return Err(PeerError::NotStream(read.kind));
    }
    Ok(())
}
