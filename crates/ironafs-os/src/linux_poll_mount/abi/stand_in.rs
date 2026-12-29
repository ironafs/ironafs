// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Miri's poll stand-in checks the array even when the last slot is excluded.

use core::ffi::c_int;
use std::io;

use crate::linux_poll_stand_in::PollStandIn;
use crate::stand_in_errno::refused;

use super::{POLLIN, nfds_t, pollfd};

use std::cell::Cell;

pub(in crate::linux_poll_mount) use crate::linux_poll_stand_in::Reply as Plan;

thread_local! {
    static POLL: PollStandIn<4> = const { PollStandIn::new() };
    static OBSERVED: Cell<Option<Observation>> = const { Cell::new(None) };
}

/// Call arguments captured before refusing an incorrect shape.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::linux_poll_mount) struct Observation {
    pub fds: [c_int; 4],
    pub count: nfds_t,
    pub timeout: c_int,
}

pub(in crate::linux_poll_mount) fn plan(reply: Plan<4>) {
    POLL.with(|poll| poll.plan(reply));
}

pub(in crate::linux_poll_mount) fn calls() -> usize {
    POLL.with(PollStandIn::calls)
}

pub(in crate::linux_poll_mount) fn errno_calls() -> usize {
    POLL.with(PollStandIn::errno_calls)
}

pub(in crate::linux_poll_mount) fn observed() -> Option<Observation> {
    OBSERVED.with(Cell::get)
}

pub(in crate::linux_poll_mount) fn last_error() -> io::Error {
    POLL.with(PollStandIn::last_error)
}

/// Models the row 31 call. A scripted result can inject a malformed
/// fourth mask to exercise the validator with three active entries.
///
/// # Safety
///
/// The pointer must refer to the wrapper's initialized, exclusive array
/// of four entries, including the excluded fourth entry.
#[expect(unsafe_code, reason = "linux-poll-mount: Miri stand-in")]
pub(in crate::linux_poll_mount) unsafe fn poll(
    fds: *mut pollfd,
    nfds: nfds_t,
    timeout: c_int,
) -> c_int {
    POLL.with(PollStandIn::enter);
    if fds.is_null() {
        return refused();
    }

    let length = 4;
    #[expect(unsafe_code, reason = "linux-poll-mount: Miri stand-in")]
    // SAFETY: the caller supplies four aligned, initialized entries under
    // an exclusive borrow. The view lasts only for this call.
    let entries = unsafe { core::slice::from_raw_parts_mut(fds, length) };
    let [device, udp, stop, network] = entries else {
        return refused();
    };
    OBSERVED.with(|observed| {
        observed.set(Some(Observation {
            fds: [device.fd, udp.fd, stop.fd, network.fd],
            count: nfds,
            timeout,
        }))
    });
    let network_valid = match nfds {
        3 => network.fd == -1,
        4 => network.fd >= 0,
        _ => false,
    };
    if !network_valid
        || !(1..=250).contains(&timeout)
        || device.fd < 0
        || udp.fd < 0
        || stop.fd < 0
        || entries
            .iter()
            .any(|entry| entry.events != POLLIN || entry.revents != 0)
    {
        return refused();
    }
    let (status, revents) = POLL.with(PollStandIn::answer);
    if let Some(revents) = revents {
        for (entry, mask) in entries.iter_mut().zip(revents) {
            entry.revents = mask;
        }
    }
    status
}
