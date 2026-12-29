// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Poll call boundary checks using scripted kernel results.

use std::os::fd::{AsFd, AsRawFd};
use std::os::unix::net::UnixStream;

use super::super::abi::stand_in::{Observation, Plan, calls, errno_calls, observed, plan};
use super::super::poll_mount;
use crate::poll_mount::{PollMount, PollMountError, PollMountFlags, PollMountRoles};
use crate::poll_read::PollFlags;
use crate::stand_in_errno::EINTR;

#[test]
fn wrapper_passes_matching_descriptors_and_routes_results() {
    let (device, udp) = UnixStream::pair().unwrap();
    let (stop, network) = UnixStream::pair().unwrap();
    let before = calls();
    for (active, network_change, timeout) in [(3_u8, None, 1), (4, Some(network.as_fd()), 250)] {
        plan(Plan::Return(
            i32::from(active),
            [1, 8, 16, if active == 4 { 32 } else { 0 }],
        ));
        let result = poll_mount(
            device.as_fd(),
            udp.as_fd(),
            stop.as_fd(),
            network_change,
            i64::from(timeout),
        );
        assert_eq!(
            observed(),
            Some(Observation {
                fds: [
                    device.as_raw_fd(),
                    udp.as_raw_fd(),
                    stop.as_raw_fd(),
                    network_change.map_or(-1, |fd| fd.as_raw_fd())
                ],
                count: u64::from(active),
                timeout,
            })
        );
        assert_eq!(
            result.unwrap(),
            PollMount::Ready(PollMountRoles {
                device: PollMountFlags {
                    readable: true,
                    ..PollMountFlags::default()
                },
                udp: PollMountFlags {
                    errors: PollFlags {
                        err: true,
                        hup: false,
                        nval: false
                    },
                    ..PollMountFlags::default()
                },
                stop: PollMountFlags {
                    errors: PollFlags {
                        err: false,
                        hup: true,
                        nval: false
                    },
                    ..PollMountFlags::default()
                },
                network_change: network_change.map(|_| PollMountFlags {
                    errors: PollFlags {
                        err: false,
                        hup: false,
                        nval: true
                    },
                    ..PollMountFlags::default()
                }),
            })
        );
    }
    assert_eq!(calls() - before, 2);
}

#[test]
fn invalid_waits_are_refused_before_poll() {
    let (device, udp) = UnixStream::pair().unwrap();
    let (stop, _peer) = UnixStream::pair().unwrap();
    let before = calls();
    for timeout in [
        0,
        -1,
        251,
        i64::from(u32::MAX) + 2,
        i64::from(u32::MAX) + 251,
        i64::MIN,
        i64::MAX,
    ] {
        let result = poll_mount(device.as_fd(), udp.as_fd(), stop.as_fd(), None, timeout);
        assert_eq!(calls(), before, "called poll for {timeout}");
        assert!(
            matches!(result, Err(PollMountError::InvalidTimeout { timeout_ms }) if timeout_ms == timeout),
            "{result:?}"
        );
    }
}

#[test]
fn interruption_uses_errno_once_and_never_retries() {
    let (device, udp) = UnixStream::pair().unwrap();
    let (stop, _peer) = UnixStream::pair().unwrap();
    let before = (calls(), errno_calls());
    plan(Plan::Fail(EINTR));
    let result = poll_mount(device.as_fd(), udp.as_fd(), stop.as_fd(), None, 1);
    assert_eq!((calls() - before.0, errno_calls() - before.1), (1, 1));
    assert_eq!(result.unwrap(), PollMount::Interrupted);
}

#[test]
fn only_minus_one_reads_errno() {
    let (device, udp) = UnixStream::pair().unwrap();
    let (stop, _peer) = UnixStream::pair().unwrap();
    let before = errno_calls();
    plan(Plan::Fail(12));
    let result = poll_mount(device.as_fd(), udp.as_fd(), stop.as_fd(), None, 1);
    assert!(
        matches!(result, Err(PollMountError::Failed(error)) if error.raw_os_error() == Some(12))
    );
    assert_eq!(errno_calls() - before, 1);

    plan(Plan::StaleErrnoReturn(-2, [0; 4], EINTR));
    let result = poll_mount(device.as_fd(), udp.as_fd(), stop.as_fd(), None, 1);
    assert!(matches!(
        result,
        Err(PollMountError::Unexpected {
            status: -2,
            active: 3,
            revents: [0, 0, 0, 0]
        })
    ));
    assert_eq!(errno_calls() - before, 1);
}

#[test]
fn timeout_reports_whether_the_network_descriptor_was_supplied() {
    let (device, udp) = UnixStream::pair().unwrap();
    let (stop, network) = UnixStream::pair().unwrap();
    for (descriptor, expected) in [
        (None, None),
        (Some(network.as_fd()), Some(PollMountFlags::default())),
    ] {
        plan(Plan::Return(0, [0; 4]));
        assert_eq!(
            poll_mount(device.as_fd(), udp.as_fd(), stop.as_fd(), descriptor, 1).unwrap(),
            PollMount::TimedOut {
                network_change: expected
            }
        );
    }
}

#[test]
fn a_nonzero_excluded_mask_is_refused_through_the_wrapper() {
    let (device, udp) = UnixStream::pair().unwrap();
    let (stop, _peer) = UnixStream::pair().unwrap();
    plan(Plan::Return(2, [1, 0, 0, 1]));
    assert!(matches!(
        poll_mount(device.as_fd(), udp.as_fd(), stop.as_fd(), None, 1),
        Err(PollMountError::Unexpected {
            status: 2,
            active: 3,
            revents: [1, 0, 0, 1]
        })
    ));
}
