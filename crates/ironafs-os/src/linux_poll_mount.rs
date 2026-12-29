// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The bounded Linux mount descriptor wait of ADR 0005, sheet 31.

mod abi;

use core::ffi::c_int;
use std::io;
use std::os::fd::{AsRawFd, BorrowedFd};

use crate::linux_poll_layout::poll_layout_matches;
use crate::poll_mount::{PollMount, PollMountError, checked};
use abi::{POLLERR, POLLHUP, POLLIN, POLLNVAL, nfds_t, pollfd};

#[cfg(test)]
mod tests;

const _: () = assert!(poll_layout_matches(
    [
        size_of::<pollfd>(),
        align_of::<pollfd>(),
        core::mem::offset_of!(pollfd, fd),
        core::mem::offset_of!(pollfd, events),
        core::mem::offset_of!(pollfd, revents),
    ],
    [POLLIN, POLLERR, POLLHUP, POLLNVAL],
));

/// Waits once for read readiness on the device, UDP socket, stop channel
/// and optional network-change descriptor.
///
/// The caller supplies an integer interval of 1 to 250 milliseconds. Kernel
/// rounding and scheduling can delay the return. Returned flags are hints.
/// The caller re-samples its clocks and handles stop and due work before
/// acting on readiness, as specified in seams and scheduling §5.7a.
/// Descriptors remain borrowed and their mode and contents are preserved.
///
/// # Errors
///
/// Returns [`PollMountError::InvalidTimeout`] before polling if the interval
/// is outside the allowed range, [`PollMountError::Failed`] for a system
/// error other than interruption, or [`PollMountError::Unexpected`] for
/// a malformed result.
///
/// ```no_run
/// use std::os::fd::AsFd;
/// use std::os::unix::net::UnixStream;
///
/// let (device, _device_peer) = UnixStream::pair()?;
/// let udp = std::net::UdpSocket::bind("127.0.0.1:0")?;
/// let (stop, _stop_peer) = UnixStream::pair()?;
/// let result = ironafs_os::poll_mount(device.as_fd(), udp.as_fd(), stop.as_fd(), None, 1)?;
/// assert_eq!(result, ironafs_os::PollMount::TimedOut { network_change: None });
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub fn poll_mount(
    device: BorrowedFd<'_>,
    udp: BorrowedFd<'_>,
    stop: BorrowedFd<'_>,
    network_change: Option<BorrowedFd<'_>>,
    timeout_ms: i64,
) -> Result<PollMount, PollMountError> {
    let active = if network_change.is_some() {
        Active::WithNetwork
    } else {
        Active::Required
    };
    poll_fds(device, udp, stop, network_change, active, timeout_ms)
}

#[derive(Clone, Copy)]
enum Active {
    Required = 3,
    WithNetwork = 4,
}

fn poll_fds(
    device: BorrowedFd<'_>,
    udp: BorrowedFd<'_>,
    stop: BorrowedFd<'_>,
    network_change: Option<BorrowedFd<'_>>,
    active: Active,
    timeout_ms: i64,
) -> Result<PollMount, PollMountError> {
    let mut entries = [
        pollfd {
            fd: device.as_raw_fd(),
            events: POLLIN,
            revents: 0,
        },
        pollfd {
            fd: udp.as_raw_fd(),
            events: POLLIN,
            revents: 0,
        },
        pollfd {
            fd: stop.as_raw_fd(),
            events: POLLIN,
            revents: 0,
        },
        pollfd {
            fd: network_change.map_or(-1, |fd| fd.as_raw_fd()),
            events: POLLIN,
            revents: 0,
        },
    ];
    let pointer: *mut pollfd = (&raw mut entries).cast();
    let count: nfds_t = match active {
        Active::Required => 3,
        Active::WithNetwork => 4,
    };
    let timeout: c_int =
        c_int::try_from(timeout_ms).map_err(|_| PollMountError::InvalidTimeout { timeout_ms })?;
    #[expect(
        clippy::manual_range_contains,
        reason = "rule 5: check-os proves the two explicit refusal bounds"
    )]
    if timeout < 1 || timeout > 250 {
        return Err(PollMountError::InvalidTimeout { timeout_ms });
    }

    #[expect(unsafe_code, reason = "linux-poll-mount")]
    // SAFETY: `pointer` points to a local, initialized, unaliased array of
    // four writable pollfd entries. Only its first count (3 or 4) entries
    // are passed. They name the corresponding live descriptor borrows for
    // this synchronous call, with POLLIN interest and zeroed revents. The
    // excluded slot has fd -1. The finite timeout is 1 through 250 ms.
    // poll(2) writes revents and retains no address. The poll.h declaration
    // is checked on each target. On -1 errno is read immediately here.
    let status = unsafe { abi::poll(pointer, count, timeout) };
    if status == -1 {
        let error = abi::last_error();
        if error.kind() == io::ErrorKind::Interrupted {
            return Ok(PollMount::Interrupted);
        }
        return Err(PollMountError::Failed(error));
    }
    checked(status, active as u8, entries.map(|entry| entry.revents))
}
