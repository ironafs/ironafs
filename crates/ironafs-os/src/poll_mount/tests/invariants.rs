// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Fixed-width fixture checks shared with the poll mount fuzz target.

use crate::poll_mount::{PollMount, PollMountError, PollMountFlags, checked};

pub(super) const WIDTH: usize = 13;

#[track_caller]
fn check(input: &[u8]) -> Option<PollMount> {
    let [s0, s1, s2, s3, active, d0, d1, u0, u1, t0, t1, n0, n1] =
        crate::fixed_bytes::fixed_bytes::<WIDTH>(input);
    let status = i32::from_le_bytes([s0, s1, s2, s3]);
    let masks = [[d0, d1], [u0, u1], [t0, t1], [n0, n1]].map(i16::from_le_bytes);
    let [device, udp, stop, network] = masks;
    let required = [device, udp, stop];
    let expected_count = match active {
        3 if network == 0 => Some(required.as_slice()),
        4 => Some(masks.as_slice()),
        _ => None,
    }
    .map(|slots| slots.iter().filter(|&&mask| mask != 0).count());
    let valid = expected_count.is_some()
        && expected_count == usize::try_from(status).ok()
        && masks.iter().all(|mask| (mask & 0x39) == *mask);
    let result = checked(status, active, masks);
    if !valid {
        assert!(
            matches!(
                result,
                Err(PollMountError::Unexpected { status: s, active: a, revents })
                    if (s, a, revents) == (status, active, masks)
            ),
            "{status}, {active}, {masks:x?}: {result:?}"
        );
        return None;
    }

    let expected_network = (active == 4).then_some(network);
    if status == 0 {
        assert!(
            matches!(
                result,
                Ok(PollMount::TimedOut { network_change })
                    if network_change.map(encode) == expected_network
            ),
            "{status}, {active}, {masks:x?}: {result:?}"
        );
    } else {
        assert!(
            matches!(
                result,
                Ok(PollMount::Ready(roles))
                    if [roles.device, roles.udp, roles.stop].map(encode) == required
                        && roles.network_change.map(encode) == expected_network
            ),
            "{status}, {active}, {masks:x?}: {result:?}"
        );
    }
    result.ok()
}

fn encode(flags: PollMountFlags) -> i16 {
    i16::from(flags.readable)
        | (i16::from(flags.errors.err) << 3)
        | (i16::from(flags.errors.hup) << 4)
        | (i16::from(flags.errors.nval) << 5)
}

/// Checks the classification twice and returns the comparable outcome.
#[track_caller]
pub(super) fn check_input(input: &[u8]) -> Option<PollMount> {
    crate::determinism::check_twice(input, check)
}
