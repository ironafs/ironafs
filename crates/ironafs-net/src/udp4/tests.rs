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
