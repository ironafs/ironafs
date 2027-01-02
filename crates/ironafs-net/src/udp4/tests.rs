// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Socket arbitration with scripted system call results.

use std::cell::Cell;

use super::*;

#[test]
fn a_checked_send_refuses_wrong_address_wrong_port_and_late_time() {
    let a = Peer((Ipv4Addr::LOCALHOST, 7000).into());
    let b = Peer((Ipv4Addr::LOCALHOST, 7001).into());
    for peer in [
        Peer((Ipv4Addr::new(127, 0, 0, 2), 7000).into()),
        Peer((Ipv4Addr::LOCALHOST, 7002).into()),
    ] {
        assert!(matches!(
            checked_send(
                peer,
                0,
                [a, b],
                || panic!("clock sampled"),
                |_| panic!("socket called")
            ),
            CheckedSend::Refused(SendRefusal::Destination)
        ));
    }
    for cutoff in [SendCutoff::Mark, SendCutoff::End, SendCutoff::Clock] {
        assert!(matches!(
            checked_send(a, 0, [a, b], || Err(cutoff), |_| panic!("socket called")),
            CheckedSend::Refused(SendRefusal::Cutoff(reason)) if reason == cutoff
        ));
    }
}

#[test]
fn a_checked_send_samples_around_one_attempt_even_on_interruption() {
    let a = Peer((Ipv4Addr::LOCALHOST, 7000).into());
    let b = Peer((Ipv4Addr::LOCALHOST, 7001).into());
    for code in [
        None,
        Some(ErrorKind::Interrupted),
        Some(ErrorKind::WouldBlock),
        Some(ErrorKind::Other),
    ] {
        let samples = Cell::new(0);
        let attempts = Cell::new(0);
        let outcome = checked_send(
            a,
            1,
            [a, b],
            || {
                samples.set(samples.get() + 1);
                if samples.get() == 1 {
                    Ok(())
                } else {
                    Err(SendCutoff::End)
                }
            },
            |to| {
                assert_eq!(attempts.replace(1), 0);
                assert_eq!(samples.get(), 1);
                assert_eq!(SocketAddr::V4(to), a.0);
                code.map_or(Ok(1), |kind| Err(kind.into()))
            },
        );
        let CheckedSend::Attempted { result, cutoff } = outcome else {
            panic!("socket not attempted");
        };
        assert_eq!(samples.get(), 2);
        assert_eq!(attempts.get(), 1);
        assert_eq!(cutoff, Some(SendCutoff::End));
        match code {
            None => assert!(result.unwrap()),
            Some(ErrorKind::WouldBlock) => assert!(!result.unwrap()),
            Some(kind) => assert_eq!(result.unwrap_err().kind(), kind),
        }
    }
}

#[cfg(target_os = "linux")]
#[test]
fn wait_result_maps_poll_read_outcomes_and_error_kinds() {
    assert_eq!(
        wait_result(Ok(PollRead::Readable)).unwrap(),
        UdpWaitRead::Ready
    );
    assert_eq!(
        wait_result(Ok(PollRead::TimedOut)).unwrap(),
        UdpWaitRead::TimedOut
    );
    assert_eq!(
        wait_result(Ok(PollRead::Interrupted)).unwrap(),
        UdpWaitRead::Interrupted
    );

    let failed = wait_result(Err(PollReadError::Failed(io::Error::from(
        ErrorKind::InvalidInput,
    ))))
    .unwrap_err();
    assert_eq!(failed.kind(), ErrorKind::InvalidInput);
    assert!(failed.source().is_some());
    assert_ne!(failed.to_string(), "");

    for error in [
        PollReadError::Socket(ironafs_os::PollFlags {
            err: true,
            hup: false,
            nval: false,
        }),
        PollReadError::Unexpected {
            status: 0,
            revents: 1,
        },
    ] {
        let mapped = wait_result(Err(error)).unwrap_err();
        assert_eq!(mapped.kind(), ErrorKind::Other);
        assert_ne!(mapped.kind(), ErrorKind::Interrupted);
        assert!(mapped.source().is_some());
        assert_ne!(mapped.to_string(), "");
    }
}

#[test]
fn udp_wait_read_reexport_and_variants_are_accessible() {
    let variants = [
        crate::UdpWaitRead::Ready,
        crate::UdpWaitRead::TimedOut,
        crate::UdpWaitRead::Interrupted,
        crate::UdpWaitRead::Unsupported,
    ];
    assert_eq!(variants.len(), 4);
}

#[test]
fn wait_mount_forwards_three_roles_in_order_without_network_change() {
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum Outcome {
        TimedOut,
        Interrupted,
        Ready,
    }

    for expected in [Outcome::TimedOut, Outcome::Interrupted, Outcome::Ready] {
        let mut seen = None;
        let result = wait_mount_with(10_u8, 20_u8, 30_u8, 125, |device, udp, stop, net, ms| {
            seen = Some((device, udp, stop, net, ms));
            expected
        });
        assert_eq!(seen, Some((10, 20, 30, None, 125)));
        assert_eq!(result, expected);
    }

    #[cfg(target_os = "linux")]
    {
        assert_eq!(
            wait_mount_with(1_u8, 2_u8, 3_u8, 1, |_, _, _, _, _| {
                Ok::<_, PollMountError>(PollMount::TimedOut {
                    network_change: None,
                })
            })
            .unwrap(),
            PollMount::TimedOut {
                network_change: None
            }
        );
        assert_eq!(
            wait_mount_with(1_u8, 2_u8, 3_u8, 1, |_, _, _, _, _| {
                Ok::<_, PollMountError>(PollMount::Interrupted)
            })
            .unwrap(),
            PollMount::Interrupted
        );
        assert!(matches!(
            wait_mount_with(1_u8, 2_u8, 3_u8, 0, |_, _, _, _, timeout_ms| {
                Err::<PollMount, _>(PollMountError::InvalidTimeout { timeout_ms })
            }),
            Err(PollMountError::InvalidTimeout { timeout_ms: 0 })
        ));
    }
}

#[test]
fn checked_repeat_after_interruption_still_refuses_at_mark() {
    let peer = Peer((Ipv4Addr::LOCALHOST, 7000).into());
    let endpoints = [peer, Peer((Ipv4Addr::LOCALHOST, 7001).into())];
    let attempts = Cell::new(0);
    let first = checked_send(
        peer,
        1,
        endpoints,
        || Ok(()),
        |_| {
            attempts.set(attempts.get() + 1);
            Err(ErrorKind::Interrupted.into())
        },
    );
    assert!(matches!(
        first,
        CheckedSend::Attempted { result: Err(error), cutoff: None }
            if error.kind() == ErrorKind::Interrupted
    ));
    let repeated = checked_send(
        peer,
        1,
        endpoints,
        || Err(SendCutoff::Mark),
        |_| {
            attempts.set(attempts.get() + 1);
            Ok(1)
        },
    );
    assert!(matches!(
        repeated,
        CheckedSend::Refused(SendRefusal::Cutoff(SendCutoff::Mark))
    ));
    assert_eq!(attempts.get(), 1);
}
