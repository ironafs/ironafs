// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Mount-wait mapping and stop-channel failure classification tests.

use std::io::{self, ErrorKind};

use ironafs_client::{Datagram, MountEvents, WaitMount};

use super::*;
use crate::model::{ModelLink, Models};

#[test]
fn model_link_wait_mount_reports_unsupported() {
    let mut model = ModelLink::new(Models::new().unwrap());
    assert_eq!(model.wait_mount(1), Ok(WaitMount::Unsupported));
    assert_eq!(model.wait_mount(250), Ok(WaitMount::Unsupported));
}

#[cfg(all(unix, not(target_os = "linux")))]
#[test]
fn non_linux_mount_wait_reports_unsupported() {
    for timeout in [0, 1, 250, 251] {
        assert_eq!(unsupported_mount_wait(timeout), WaitMount::Unsupported);
    }
}

#[test]
fn resolve_stop_reads_byte_and_keeps_quiet_without_reading() {
    let quiet = MountEvents::default();
    assert_eq!(
        resolve_stop(quiet, || panic!("quiet stop must not read")),
        Ok(false)
    );

    let readable = MountEvents {
        readable: true,
        ..MountEvents::default()
    };
    assert_eq!(resolve_stop(readable, || Ok(StopRead::Byte)), Ok(true));

    // A writer that wrote one wake byte and then closed reports POLLIN|POLLHUP.
    let readable_and_hup = MountEvents {
        readable: true,
        hangup: true,
        ..MountEvents::default()
    };
    assert_eq!(
        resolve_stop(readable_and_hup, || Ok(StopRead::Byte)),
        Ok(true)
    );
}

#[test]
fn resolve_stop_allows_empty_and_interrupted_without_hangup() {
    let readable = MountEvents {
        readable: true,
        ..MountEvents::default()
    };
    assert_eq!(resolve_stop(readable, || Ok(StopRead::Empty)), Ok(false));
    assert_eq!(
        resolve_stop(readable, || Ok(StopRead::Interrupted)),
        Ok(false)
    );
}

#[test]
fn resolve_stop_rejects_eof_hangup_error_invalid_and_read_errors() {
    let readable = MountEvents {
        readable: true,
        ..MountEvents::default()
    };
    assert_eq!(
        resolve_stop(readable, || Ok(StopRead::Eof)),
        Err(ErrorKind::UnexpectedEof)
    );
    assert_eq!(
        resolve_stop(readable, || Err(io::Error::from(
            ErrorKind::ConnectionReset
        ))),
        Err(ErrorKind::ConnectionReset)
    );
    assert_eq!(
        resolve_stop(readable, || Err(io::Error::from(ErrorKind::Interrupted))),
        Err(ErrorKind::Other)
    );

    let readable_and_hup = MountEvents {
        readable: true,
        hangup: true,
        ..MountEvents::default()
    };
    assert_eq!(
        resolve_stop(readable_and_hup, || Ok(StopRead::Empty)),
        Err(ErrorKind::BrokenPipe)
    );
    assert_eq!(
        resolve_stop(readable_and_hup, || Ok(StopRead::Interrupted)),
        Err(ErrorKind::BrokenPipe)
    );

    for (flags, expected) in [
        (
            MountEvents {
                hangup: true,
                ..MountEvents::default()
            },
            ErrorKind::BrokenPipe,
        ),
        (
            MountEvents {
                error: true,
                ..MountEvents::default()
            },
            ErrorKind::Other,
        ),
        (
            MountEvents {
                readable: true,
                error: true,
                ..MountEvents::default()
            },
            ErrorKind::Other,
        ),
        (
            MountEvents {
                invalid: true,
                ..MountEvents::default()
            },
            ErrorKind::InvalidInput,
        ),
        (
            MountEvents {
                readable: true,
                invalid: true,
                ..MountEvents::default()
            },
            ErrorKind::InvalidInput,
        ),
    ] {
        assert_eq!(
            resolve_stop(flags, || panic!("error/hup/invalid stop must not read")),
            Err(expected),
            "{flags:?}"
        );
    }
}

#[cfg(target_os = "linux")]
#[test]
fn map_mount_wait_translates_ready_timeout_and_interrupted() {
    use ironafs_os::{PollFlags, PollMount, PollMountFlags, PollMountRoles};

    assert_eq!(
        map_mount_wait(
            Ok(PollMount::TimedOut {
                network_change: None
            }),
            || panic!("timeout must not read stop")
        ),
        Ok(WaitMount::TimedOut)
    );
    assert_eq!(
        map_mount_wait(Ok(PollMount::Interrupted), || panic!(
            "interrupted must not read stop"
        )),
        Ok(WaitMount::Interrupted)
    );

    let ready = PollMountRoles {
        device: PollMountFlags {
            readable: true,
            errors: PollFlags {
                err: false,
                hup: true,
                nval: false,
            },
        },
        udp: PollMountFlags {
            readable: false,
            errors: PollFlags {
                err: true,
                hup: false,
                nval: true,
            },
        },
        stop: PollMountFlags {
            readable: true,
            errors: PollFlags::default(),
        },
        network_change: None,
    };
    assert_eq!(
        map_mount_wait(Ok(PollMount::Ready(ready)), || Ok(StopRead::Byte)),
        Ok(WaitMount::Ready {
            device: MountEvents {
                readable: true,
                error: false,
                hangup: true,
                invalid: false,
            },
            udp: MountEvents {
                readable: false,
                error: true,
                hangup: false,
                invalid: true,
            },
            stop_byte: true,
        })
    );
}

#[cfg(target_os = "linux")]
#[test]
fn map_mount_wait_translates_errors_and_refuses_unexpected_network() {
    use ironafs_os::{PollMount, PollMountError, PollMountFlags, PollMountRoles};

    assert_eq!(
        map_mount_wait(
            Ok(PollMount::TimedOut {
                network_change: Some(PollMountFlags::default())
            }),
            || panic!("unexpected network must not read stop")
        ),
        Err(ErrorKind::InvalidData)
    );
    let with_network = PollMountRoles {
        device: PollMountFlags::default(),
        udp: PollMountFlags::default(),
        stop: PollMountFlags::default(),
        network_change: Some(PollMountFlags::default()),
    };
    assert_eq!(
        map_mount_wait(Ok(PollMount::Ready(with_network)), || panic!(
            "unexpected network must not read stop"
        )),
        Err(ErrorKind::InvalidData)
    );
    assert_eq!(
        map_mount_wait(
            Err(PollMountError::InvalidTimeout { timeout_ms: 251 }),
            || panic!("error must not read stop")
        ),
        Err(ErrorKind::InvalidInput)
    );
    assert_eq!(
        map_mount_wait(
            Err(PollMountError::Failed(io::Error::from(
                ErrorKind::Interrupted
            ))),
            || panic!("error must not read stop")
        ),
        Err(ErrorKind::Other)
    );
    assert_eq!(
        map_mount_wait(
            Err(PollMountError::Failed(io::Error::from(
                ErrorKind::OutOfMemory
            ))),
            || panic!("error must not read stop")
        ),
        Err(ErrorKind::OutOfMemory)
    );
    assert_eq!(
        map_mount_wait(
            Err(PollMountError::Unexpected {
                status: 9,
                active: 3,
                revents: [0; 4],
            }),
            || panic!("error must not read stop")
        ),
        Err(ErrorKind::Other)
    );
}
