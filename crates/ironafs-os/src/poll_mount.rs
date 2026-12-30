// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Owned results of the Linux mount wait (ADR 0005, sheet 31).

use std::error::Error;
use std::{fmt, io};

use crate::poll_read::{POLLERR, POLLHUP, POLLIN, POLLNVAL, PollFlags};

#[cfg(test)]
mod tests;

/// Outcome of one wait on the mount owner's descriptors.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PollMount {
    /// No descriptor reported events.
    TimedOut {
        /// Quiet when a network descriptor was supplied, absent otherwise.
        network_change: Option<PollMountFlags>,
    },
    /// A signal interrupted the wait. The caller retains its original due times.
    Interrupted,
    /// At least one descriptor reported events.
    Ready(PollMountRoles),
}

/// Events reported for each role in a completed wait.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PollMountRoles {
    /// The mount device.
    pub device: PollMountFlags,
    /// The UDP socket.
    pub udp: PollMountFlags,
    /// The stop channel.
    pub stop: PollMountFlags,
    /// The network-change channel, when supplied.
    pub network_change: Option<PollMountFlags>,
}

/// Independent readiness and error bits for a descriptor.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PollMountFlags {
    /// The descriptor reported `POLLIN`.
    pub readable: bool,
    /// Error, hangup and invalid descriptor bits, including alongside readability.
    pub errors: PollFlags,
}

impl PollMountFlags {
    fn from_revents(revents: i16) -> Self {
        Self {
            readable: (revents & POLLIN) != 0,
            errors: PollFlags::from_revents(revents),
        }
    }
}

/// Why the mount wait did not complete normally.
#[derive(Debug)]
pub enum PollMountError {
    /// The requested interval was outside 1 through 250 milliseconds.
    InvalidTimeout {
        /// The supplied signed interval in milliseconds.
        timeout_ms: i64,
    },
    /// The operating system returned an errno other than `EINTR`.
    Failed(io::Error),
    /// The result does not match the contract of sheet 31.
    Unexpected {
        /// The return value of `poll`.
        status: i32,
        /// The number of descriptors passed to `poll`.
        active: u8,
        /// The four local output fields, including the excluded slot.
        revents: [i16; 4],
    },
}

impl fmt::Display for PollMountError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidTimeout { timeout_ms } => {
                write!(
                    formatter,
                    "poll timeout {timeout_ms} ms is outside 1 through 250 ms"
                )
            }
            Self::Failed(error) => write!(formatter, "poll failed: {error}"),
            Self::Unexpected {
                status,
                active,
                revents,
            } => {
                write!(
                    formatter,
                    "poll returned unexpected status {status} for {active} descriptors with revents {revents:#x?}"
                )
            }
        }
    }
}

impl Error for PollMountError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Failed(error) => Some(error),
            Self::InvalidTimeout { .. } | Self::Unexpected { .. } => None,
        }
    }
}

/// Checks the owned status and all four result masks from one mount wait.
///
/// # Errors
///
/// Returns [`PollMountError::Unexpected`] for an invalid active count, a
/// nonzero excluded slot, an unknown bit, or a status inconsistent with
/// the number of descriptors reporting events.
pub(crate) fn checked(
    status: i32,
    active: u8,
    revents: [i16; 4],
) -> Result<PollMount, PollMountError> {
    const KNOWN: i16 = POLLIN | POLLERR | POLLHUP | POLLNVAL;
    let [device, udp, stop, network] = revents;
    let ready = revents
        .map(|mask| i32::from(mask != 0))
        .into_iter()
        .sum::<i32>();
    if !matches!(active, 3 | 4)
        || (active == 3 && network != 0)
        || revents.into_iter().any(|mask| (mask & !KNOWN) != 0)
        || status != ready
    {
        return Err(PollMountError::Unexpected {
            status,
            active,
            revents,
        });
    }

    let network_change = (active == 4).then(|| PollMountFlags::from_revents(network));
    if status == 0 {
        return Ok(PollMount::TimedOut { network_change });
    }
    Ok(PollMount::Ready(PollMountRoles {
        device: PollMountFlags::from_revents(device),
        udp: PollMountFlags::from_revents(udp),
        stop: PollMountFlags::from_revents(stop),
        network_change,
    }))
}
