// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Default mount-wait support and event shapes on `Datagram`.

use std::io::ErrorKind;

use super::{Datagram, MountEvents, WaitMount};
use crate::owner::Socket;

#[test]
fn default_wait_mount_reports_unsupported() {
    let mut transport = Socket::default();
    for timeout_ms in [0, 1, 250, 251] {
        assert_eq!(
            transport.wait_mount(timeout_ms),
            Ok(WaitMount::Unsupported),
            "timeout {timeout_ms}"
        );
    }
}

#[test]
fn mount_events_defaults_clear_and_wait_mount_preserves_all_fields() {
    assert_eq!(
        MountEvents::default(),
        MountEvents {
            readable: false,
            error: false,
            hangup: false,
            invalid: false,
        }
    );
    let device = MountEvents {
        readable: true,
        error: false,
        hangup: true,
        invalid: false,
    };
    let udp = MountEvents {
        readable: false,
        error: true,
        hangup: false,
        invalid: true,
    };
    let ready = WaitMount::Ready {
        device,
        udp,
        stop_byte: true,
    };
    assert_ne!(
        ready,
        WaitMount::Ready {
            device: MountEvents {
                readable: false,
                ..device
            },
            udp,
            stop_byte: true,
        }
    );
    assert_ne!(
        ready,
        WaitMount::Ready {
            device,
            udp: MountEvents {
                error: false,
                ..udp
            },
            stop_byte: true,
        }
    );
    assert_ne!(
        ready,
        WaitMount::Ready {
            device,
            udp,
            stop_byte: false,
        }
    );
    assert_ne!(ready, WaitMount::TimedOut);
    assert_ne!(ready, WaitMount::Interrupted);
    assert_ne!(ready, WaitMount::Unsupported);
    let _: Result<WaitMount, ErrorKind> = Ok(ready);
}
