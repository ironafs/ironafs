// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests of the owned Linux mount wait result.

use super::{PollMount, PollMountError, PollMountFlags, PollMountRoles, checked};
use crate::poll_read::PollFlags;

#[cfg(not(miri))]
mod invariants;

const QUIET: PollMountFlags = flags(false, false, false, false);

#[expect(
    clippy::fn_params_excessive_bools,
    reason = "rule 15: spell out the four independent expected bits"
)]
const fn flags(readable: bool, err: bool, hup: bool, nval: bool) -> PollMountFlags {
    PollMountFlags {
        readable,
        errors: PollFlags { err, hup, nval },
    }
}

const KNOWN_MASKS: &[(i16, PollMountFlags)] = &[
    (0x01, flags(true, false, false, false)),
    (0x08, flags(false, true, false, false)),
    (0x09, flags(true, true, false, false)),
    (0x10, flags(false, false, true, false)),
    (0x11, flags(true, false, true, false)),
    (0x18, flags(false, true, true, false)),
    (0x19, flags(true, true, true, false)),
    (0x20, flags(false, false, false, true)),
    (0x21, flags(true, false, false, true)),
    (0x28, flags(false, true, false, true)),
    (0x29, flags(true, true, false, true)),
    (0x30, flags(false, false, true, true)),
    (0x31, flags(true, false, true, true)),
    (0x38, flags(false, true, true, true)),
    (0x39, flags(true, true, true, true)),
];

#[test]
fn each_role_preserves_each_known_mask_in_isolation() {
    for active in [3, 4] {
        for role in 0..usize::from(active) {
            for &(mask, expected) in KNOWN_MASKS {
                let mut revents = [0; 4];
                revents[role] = mask;
                let mut roles = [QUIET; 4];
                roles[role] = expected;
                let [device, udp, stop, network_change] = roles;
                assert_eq!(
                    checked(1, active, revents).unwrap(),
                    PollMount::Ready(PollMountRoles {
                        device,
                        udp,
                        stop,
                        network_change: (active == 4).then_some(network_change),
                    }),
                    "active {active}, role {role}, mask {mask:#x}"
                );
            }
        }
    }
}

#[test]
fn all_roles_preserve_simultaneous_flags() {
    for (active, without_network) in [(3, true), (4, false)] {
        for &(mask, expected) in KNOWN_MASKS {
            let fourth = if without_network { 0 } else { mask };
            assert_eq!(
                checked(i32::from(active), active, [mask, mask, mask, fourth]).unwrap(),
                PollMount::Ready(PollMountRoles {
                    device: expected,
                    udp: expected,
                    stop: expected,
                    network_change: (!without_network).then_some(expected),
                }),
            );
        }
    }

    let device = flags(true, true, false, false);
    let udp = flags(false, false, true, true);
    let stop = flags(true, false, true, false);
    for (active, fourth, network_change) in [
        (3, 0, None),
        (4, 0x29, Some(flags(true, true, false, true))),
    ] {
        assert_eq!(
            checked(i32::from(active), active, [0x09, 0x30, 0x11, fourth]).unwrap(),
            PollMount::Ready(PollMountRoles {
                device,
                udp,
                stop,
                network_change,
            })
        );
    }
}

#[test]
fn timeout_and_readiness_preserve_network_availability() {
    for (active, network_change) in [(3, None), (4, Some(QUIET))] {
        assert_eq!(
            checked(0, active, [0; 4]).unwrap(),
            PollMount::TimedOut { network_change }
        );
        assert_eq!(
            checked(1, active, [0, 0, 1, 0]).unwrap(),
            PollMount::Ready(PollMountRoles {
                device: QUIET,
                udp: QUIET,
                stop: flags(true, false, false, false),
                network_change,
            })
        );
    }
}

#[track_caller]
fn assert_unexpected(status: i32, active: u8, revents: [i16; 4]) {
    assert!(
        matches!(
            checked(status, active, revents),
            Err(PollMountError::Unexpected {
                status: got_status, active: got_active, revents: got_revents,
            }) if (got_status, got_active, got_revents) == (status, active, revents)
        ),
        "status {status}, active {active}, revents {revents:x?}"
    );
}

#[test]
fn status_counts_only_active_descriptors_with_events() {
    for active in [3, 4] {
        for (status, revents) in [
            (-2, [0; 4]),
            (-1, [0; 4]),
            (0, [1, 0, 0, 0]),
            (1, [0; 4]),
            (3, [0x39, 0, 0, 0]),
            (5, [1, 1, 1, 0]),
        ] {
            assert_unexpected(status, active, revents);
        }
    }
}

#[test]
fn impossible_slots_and_unknown_bits_are_refused() {
    for active in [0, 1, 2, 5, u8::MAX] {
        assert_unexpected(0, active, [0; 4]);
    }
    assert_unexpected(2, 3, [1, 0, 0, 1]);
    assert_unexpected(0, 3, [0, 0, 0, 0x10]);
    for active in [3, 4] {
        for role in 0..usize::from(active) {
            for mask in [0x04, 0x05, i16::MIN] {
                let mut revents = [0; 4];
                revents[role] = mask;
                assert_unexpected(1, active, revents);
            }
        }
    }
}

#[cfg(not(miri))]
#[test]
fn tracked_mount_poll_fixtures_replay() {
    for (name, valid) in [
        ("timeout-three", true),
        ("timeout-four", true),
        ("ready-three", true),
        ("ready-four", true),
        ("network-ready", true),
        ("count-mismatch", false),
        ("invalid-active", false),
        ("excluded-network", false),
        ("unknown-with-pollin", false),
        ("sign-bit", false),
        ("negative-status", false),
    ] {
        let input = crate::tests::read_fixed_seed("ironafs-os_poll_mount", name, invariants::WIDTH);
        assert_eq!(invariants::check_input(&input).is_some(), valid, "{name}");
    }
}

#[test]
fn errors_report_their_details_and_system_source() {
    use std::error::Error;
    use std::io;

    let input = PollMountError::InvalidTimeout { timeout_ms: 251 };
    assert_eq!(
        input.to_string(),
        "poll timeout 251 ms is outside 1 through 250 ms"
    );
    assert!(input.source().is_none());

    let system = PollMountError::Failed(io::Error::from(io::ErrorKind::PermissionDenied));
    let source = system
        .source()
        .unwrap()
        .downcast_ref::<io::Error>()
        .unwrap();
    assert_eq!(source.kind(), io::ErrorKind::PermissionDenied);
    assert_eq!(system.to_string(), format!("poll failed: {source}"));

    let unexpected = PollMountError::Unexpected {
        status: 2,
        active: 3,
        revents: [1, 0, 0, 0],
    };
    assert_eq!(
        unexpected.to_string(),
        "poll returned unexpected status 2 for 3 descriptors with revents [\n    0x1,\n    0x0,\n    0x0,\n    0x0,\n]"
    );
    assert!(unexpected.source().is_none());
}
