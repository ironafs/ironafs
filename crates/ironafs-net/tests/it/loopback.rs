// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! What one host can show without a network: sizes, sources and refusals.

#[cfg(unix)]
use std::net::UdpSocket;
use std::{
    error::Error,
    io::ErrorKind,
    net::{Ipv4Addr, Ipv6Addr, SocketAddr},
    thread,
    time::Duration,
};

use ironafs_net::{RECEIVE_SIZE, Received, Udp4, Udp4Error, UdpWaitRead};
use ironafs_rx::{Peer, packet::PACKET_MAX};

const READS: usize = 2_000;

pub(crate) fn at(port: u16) -> Peer {
    Peer(SocketAddr::from((Ipv4Addr::LOCALHOST, port)))
}

fn local() -> Udp4 {
    Udp4::bind(Ipv4Addr::LOCALHOST, 0).unwrap()
}

/// A port that is held, so that no other program gets it, but takes nothing:
/// its socket hears only itself.
#[cfg(unix)]
fn closed_port() -> (UdpSocket, Peer) {
    let held = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let address = held.local_addr().unwrap();
    held.connect(address).unwrap();
    (held, Peer(address))
}

pub(crate) fn pair() -> (Udp4, Udp4, Peer, Peer) {
    let (a, b) = (local(), local());
    let (at_a, at_b) = (at(a.port().unwrap()), at(b.port().unwrap()));
    (a, b, at_a, at_b)
}

/// Reads until a datagram is there, up to `READS` times.
#[track_caller]
pub(crate) fn next(socket: &Udp4, bytes: &mut [u8; RECEIVE_SIZE]) -> Received {
    for _ in 0..READS {
        if let Some(read) = socket.receive(bytes).unwrap() {
            return read;
        }
        thread::sleep(Duration::from_millis(1));
    }
    panic!("no datagram arrived");
}

#[test]
fn an_empty_socket_returns_at_once() {
    let socket = local();
    assert_eq!(socket.receive(&mut [0; RECEIVE_SIZE]).unwrap(), None);
}

#[test]
fn a_datagram_keeps_its_octets_its_length_and_its_source() {
    let (a, b, at_a, at_b) = pair();
    let mut bytes = [0xff; RECEIVE_SIZE];
    for sent in [&b""[..], &b"\x01"[..], &[7; PACKET_MAX][..]] {
        assert!(a.send(at_b, sent).unwrap());
        let read = next(&b, &mut bytes);
        assert_eq!((read.len, read.cut, read.peer), (sent.len(), false, at_a));
        assert_eq!(&bytes[..read.len], sent);
    }
}

#[cfg(unix)]
#[test]
fn a_datagram_over_the_limit_shows_and_keeps_its_beginning() {
    let (a, b, at_a, at_b) = pair();
    let long: Vec<u8> = (0..=250).cycle().take(PACKET_MAX + 500).collect();
    let mut bytes = [0; RECEIVE_SIZE];
    for len in [PACKET_MAX + 1, PACKET_MAX + 2, long.len()] {
        assert!(a.send(at_b, &long[..len]).unwrap());
        let read = next(&b, &mut bytes);
        assert_eq!(
            (read.len, read.cut, read.peer),
            (RECEIVE_SIZE, true, at_a),
            "{len} octets"
        );
        assert_eq!(bytes[..], long[..RECEIVE_SIZE]);
    }
    assert!(a.send(at_b, b"next").unwrap());
    let read = next(&b, &mut bytes);
    assert_eq!((read.len, read.cut), (4, false), "the rest was dropped");
}

#[cfg(unix)]
#[test]
fn a_peer_that_is_gone_stops_neither_sends_nor_reads() {
    let (a, b, at_a, at_b) = pair();
    let (_held, gone) = closed_port();
    let mut bytes = [0; RECEIVE_SIZE];
    for round in 0..8_u8 {
        for _ in 0..3 {
            assert!(a.send(gone, b"nobody").unwrap());
        }
        assert!(b.send(at_a, &[round]).unwrap());
        let read = next(&a, &mut bytes);
        assert_eq!((read.len, read.peer, bytes[0]), (1, at_b, round));
        assert!(a.send(at_b, &[round]).unwrap());
        assert_eq!(next(&b, &mut bytes).peer, at_a);
    }
}

#[test]
fn an_ipv6_peer_is_refused_before_the_system_sees_it() {
    let (a, _b, _, at_b) = pair();
    for ip in [Ipv6Addr::LOCALHOST, Ipv4Addr::LOCALHOST.to_ipv6_mapped()] {
        let peer = Peer(SocketAddr::from((ip, at_b.0.port())));
        assert!(matches!(a.send(peer, b"x"), Err(Udp4Error::Family)));
    }
}

#[test]
fn a_datagram_the_system_cannot_carry_is_an_error() {
    let (a, b, at_a, at_b) = pair();
    let error = a.send(at_b, &vec![0; 70_000]).unwrap_err();
    assert!(matches!(error, Udp4Error::System(inner) if inner.kind() != ErrorKind::WouldBlock));
    assert!(a.send(at_b, b"after").unwrap());
    assert_eq!(next(&b, &mut [0; RECEIVE_SIZE]).peer, at_a);
}

#[test]
fn a_port_in_use_is_refused() {
    let held = local();
    let error = Udp4::bind(Ipv4Addr::LOCALHOST, held.port().unwrap()).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::AddrInUse);
}

#[cfg(unix)]
#[test]
fn the_closed_port_is_reported_to_a_socket_that_asks() {
    let (_held, gone) = closed_port();
    let probe = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    probe
        .set_read_timeout(Some(Duration::from_secs(5)))
        .unwrap();
    probe.connect(gone.0).unwrap();
    probe.send(b"x").unwrap();
    let error = probe.recv(&mut [0; 1]).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::ConnectionRefused);
}

#[test]
fn errors_say_what_failed_and_debug_output_hides_the_peer() {
    let system = Udp4Error::System(ErrorKind::AddrInUse.into());
    for (error, text, kind) in [
        (
            Udp4Error::Family,
            "the peer has no IPv4 address",
            ErrorKind::InvalidInput,
        ),
        (
            Udp4Error::Short,
            "the system took only a part of the datagram",
            ErrorKind::WriteZero,
        ),
        (
            system,
            "the IPv4 socket failed: address in use",
            ErrorKind::AddrInUse,
        ),
    ] {
        assert_eq!((error.to_string().as_str(), error.kind()), (text, kind));
        assert_eq!(
            error.source().is_some(),
            matches!(error, Udp4Error::System(_))
        );
    }
    let read = Received {
        len: 3,
        cut: false,
        peer: at(9),
    };
    assert_eq!(format!("{read:?}"), "Received { len: 3, cut: false, .. }");
}

#[test]
fn checked_socket_refuses_the_wrong_address_or_port_before_the_clock() {
    use ironafs_rx::datagram::{CheckedSend, SendRefusal};

    let (a, b, at_a, at_b) = pair();
    let wrong_port = local();
    let address = Ipv4Addr::new(127, 0, 0, 2);
    #[cfg(target_os = "linux")]
    let wrong_address = Udp4::bind(address, at_b.0.port()).unwrap();
    let forbidden = [
        Peer((address, at_b.0.port()).into()),
        at(wrong_port.port().unwrap()),
    ];
    for peer in forbidden {
        assert!(matches!(
            a.send_checked(peer, b"refused", [at_a, at_b], || panic!(
                "refused destination sampled"
            )),
            CheckedSend::Refused(SendRefusal::Destination)
        ));
    }
    assert_eq!(wrong_port.receive(&mut [0; RECEIVE_SIZE]).unwrap(), None);
    #[cfg(target_os = "linux")]
    assert_eq!(wrong_address.receive(&mut [0; RECEIVE_SIZE]).unwrap(), None);
    assert_eq!(b.receive(&mut [0; RECEIVE_SIZE]).unwrap(), None);
}

#[test]
fn checked_socket_samples_before_and_after_success_and_system_error() {
    use ironafs_rx::datagram::{CheckedSend, SendCutoff, SendRefusal};

    let (a, b, at_a, at_b) = pair();
    let endpoints = [at_a, at_b];
    let mut bytes = [0; RECEIVE_SIZE];
    for reason in [SendCutoff::Mark, SendCutoff::End, SendCutoff::Clock] {
        assert!(matches!(
            a.send_checked(at_b, b"refused", endpoints, || Err(reason)),
            CheckedSend::Refused(SendRefusal::Cutoff(actual)) if actual == reason
        ));
        assert_eq!(b.receive(&mut bytes).unwrap(), None);
    }
    for (data, reason) in [
        (&b"attempted"[..], SendCutoff::Mark),
        (&vec![0; 70_000][..], SendCutoff::End),
    ] {
        let mut samples = [Ok(()), Err(reason)].into_iter();
        let outcome = a.send_checked(at_b, data, endpoints, || samples.next().unwrap());
        assert!(samples.next().is_none());
        if data.len() < PACKET_MAX {
            assert!(
                matches!(outcome, CheckedSend::Attempted { result: Ok(true), cutoff: Some(actual) } if actual == reason)
            );
            let read = next(&b, &mut bytes);
            assert_eq!(read.peer, at_a);
            assert_eq!(&bytes[..read.len], data);
        } else {
            assert!(
                matches!(outcome, CheckedSend::Attempted { result: Err(Udp4Error::System(_)), cutoff: Some(actual) } if actual == reason)
            );
            assert_eq!(b.receive(&mut bytes).unwrap(), None);
        }
    }
}

#[test]
fn wait_read_reports_readiness_without_consuming_and_unsupported_off_linux() {
    let (a, b, at_a, at_b) = pair();
    let mut bytes = [0; RECEIVE_SIZE];
    if !cfg!(target_os = "linux") {
        assert_eq!(b.wait_read().unwrap(), UdpWaitRead::Unsupported);
        return;
    }

    assert!(matches!(
        b.wait_read().unwrap(),
        UdpWaitRead::TimedOut | UdpWaitRead::Interrupted
    ));
    let long = vec![0x5a; PACKET_MAX + 50];
    for sent in [&b""[..], &b"ok"[..], &long[..]] {
        assert!(a.send(at_b, sent).unwrap());
        let mut ready = false;
        for _ in 0..READS {
            if b.wait_read().unwrap() == UdpWaitRead::Ready {
                ready = true;
                break;
            }
        }
        assert!(ready, "wait_read did not wake for {} bytes", sent.len());
        let read = b
            .receive(&mut bytes)
            .unwrap()
            .expect("payload was consumed");
        let expected_len = sent.len().min(RECEIVE_SIZE);
        assert_eq!(
            (read.len, read.cut, read.peer),
            (expected_len, sent.len() > PACKET_MAX, at_a)
        );
        assert_eq!(&bytes[..read.len], &sent[..expected_len]);
    }
}

#[cfg(target_os = "linux")]
fn is_socket_err(error: &Udp4Error) -> bool {
    matches!(
        error,
        Udp4Error::Wait(ironafs_os::PollReadError::Socket(flags)) if flags.err
    )
}

#[cfg(all(unix, not(target_os = "linux")))]
fn is_socket_err(_error: &Udp4Error) -> bool {
    false
}

#[cfg(unix)]
fn record_unconnected_closed_port_observation(
    waited: &Result<UdpWaitRead, Udp4Error>,
    first_recv: &Result<Option<Received>, Udp4Error>,
) {
    if !cfg!(target_os = "linux") {
        assert_eq!(waited.as_ref().unwrap(), &UdpWaitRead::Unsupported);
        assert_eq!(first_recv.as_ref().unwrap(), &None);
        return;
    }
    match (waited, first_recv) {
        (Err(wait_err), Err(recv_err))
            if is_socket_err(wait_err) && recv_err.kind() == ErrorKind::ConnectionRefused =>
        {
            eprintln!(
                "unconnected Q6: pending ConnectionRefused preserved across wait \
                 (wait={wait_err:?}, first_recv={recv_err:?})"
            );
        }
        (Err(wait_err), Ok(None)) if is_socket_err(wait_err) => {
            eprintln!(
                "unconnected Q6: wait reported POLLERR, first ordinary receive saw none \
                 (wait={wait_err:?}, first_recv={first_recv:?})"
            );
        }
        (Ok(UdpWaitRead::TimedOut | UdpWaitRead::Interrupted), Err(recv_err))
            if recv_err.kind() == ErrorKind::ConnectionRefused =>
        {
            eprintln!(
                "unconnected Q6: late ConnectionRefused arrived after {waited:?} \
                 (first_recv={recv_err:?})"
            );
        }
        (Ok(UdpWaitRead::TimedOut | UdpWaitRead::Interrupted), Ok(None)) => {
            eprintln!(
                "unconnected Q6: no pending error seen \
                 (wait={waited:?}, first_recv={first_recv:?}); \
                 pending-error preservation UNVERIFIED on unconnected socket \
                 (connected OS-site test is the positive control)"
            );
        }
        (Ok(UdpWaitRead::Ready), Err(recv_err))
            if recv_err.kind() == ErrorKind::ConnectionRefused =>
        {
            eprintln!(
                "unconnected Q6: Ready followed by ConnectionRefused \
                 (wait={waited:?}, first_recv={recv_err:?})"
            );
        }
        other => {
            panic!("unexpected unconnected wait/receive pair before good traffic: {other:?}");
        }
    }
}

#[cfg(unix)]
fn recover_datagram(
    bytes: &mut [u8; RECEIVE_SIZE],
    mut wait: impl FnMut() -> Result<UdpWaitRead, Udp4Error>,
    mut receive: impl FnMut(&mut [u8; RECEIVE_SIZE]) -> Result<Option<Received>, Udp4Error>,
    mut sleep: impl FnMut(),
) -> Received {
    for _ in 0..READS {
        let waited = wait();
        let should_receive = match waited {
            Ok(UdpWaitRead::Ready) => true,
            Ok(UdpWaitRead::TimedOut | UdpWaitRead::Interrupted) => false,
            #[cfg(target_os = "linux")]
            Ok(UdpWaitRead::Unsupported) => panic!("Linux wait_read returned Unsupported"),
            #[cfg(not(target_os = "linux"))]
            Ok(UdpWaitRead::Unsupported) => true,
            Err(ref error) => {
                assert_eq!(error.kind(), ErrorKind::Other);
                true
            }
        };
        if should_receive {
            match receive(bytes) {
                Ok(Some(read)) => return read,
                Ok(None) => {
                    if matches!(waited, Ok(UdpWaitRead::Unsupported)) {
                        sleep();
                    }
                }
                Err(error) => assert_eq!(error.kind(), ErrorKind::ConnectionRefused),
            }
        }
    }
    panic!("good datagram did not arrive after closed-port sends");
}

#[cfg(unix)]
#[test]
fn recover_datagram_keeps_datagram_after_wait_error_hint_and_rejects_other_errors() {
    let mut bytes = [0; RECEIVE_SIZE];
    let peer = at(7000);
    let mut waits = 0;
    let mut receives = 0;
    let read = recover_datagram(
        &mut bytes,
        || {
            waits += 1;
            if waits == 1 {
                Err(Udp4Error::System(ErrorKind::Other.into()))
            } else {
                Ok(UdpWaitRead::TimedOut)
            }
        },
        |buf| {
            receives += 1;
            if receives == 1 {
                buf[..5].copy_from_slice(b"alive");
                Ok(Some(Received {
                    len: 5,
                    cut: false,
                    peer,
                }))
            } else {
                Ok(None)
            }
        },
        || {},
    );
    assert_eq!((waits, receives), (1, 1));
    assert_eq!(
        (read.len, read.peer, &bytes[..read.len]),
        (5, peer, &b"alive"[..])
    );

    // Late ConnectionRefused retries; any other receive error fails the test.
    let mut step = 0;
    let recovered = recover_datagram(
        &mut bytes,
        || Err(Udp4Error::System(ErrorKind::Other.into())),
        |buf| {
            step += 1;
            if step == 1 {
                Err(Udp4Error::System(ErrorKind::ConnectionRefused.into()))
            } else {
                buf[..5].copy_from_slice(b"alive");
                Ok(Some(Received {
                    len: 5,
                    cut: false,
                    peer,
                }))
            }
        },
        || {},
    );
    assert_eq!((step, recovered.len), (2, 5));

    let mut bad_receives = 0;
    let bad = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let _ = recover_datagram(
            &mut bytes,
            || Err(Udp4Error::System(ErrorKind::Other.into())),
            |buf| {
                bad_receives += 1;
                if bad_receives == 1 {
                    Err(Udp4Error::System(ErrorKind::InvalidInput.into()))
                } else {
                    buf[..5].copy_from_slice(b"alive");
                    Ok(Some(Received {
                        len: 5,
                        cut: false,
                        peer,
                    }))
                }
            },
            || {},
        );
    }));
    assert!(bad.is_err());
    assert_eq!(bad_receives, 1);
}

#[cfg(unix)]
#[test]
fn unconnected_wait_read_after_closed_port_keeps_receiving_and_sending() {
    let (a, b, at_a, at_b) = pair();
    let (_held, gone) = closed_port();
    let mut bytes = [0; RECEIVE_SIZE];

    // Send only the closed-port burst here; no further sends to `gone` happen
    // after this point so no fresh error can be introduced before recovery.
    for _ in 0..3 {
        assert!(a.send(gone, b"nobody").unwrap());
    }

    // Record the exact wait outcome and the first ordinary receive BEFORE any
    // good traffic arrives.
    let waited = a.wait_read();
    let first_recv = a.receive(&mut bytes);
    record_unconnected_closed_port_observation(&waited, &first_recv);

    // Introduce good traffic and assert recovery in one bounded wait+receive
    // loop so a datagram taken after a wait error hint is kept and verified.
    assert!(b.send(at_a, b"alive").unwrap());
    let read = recover_datagram(
        &mut bytes,
        || a.wait_read(),
        |buf| a.receive(buf),
        || thread::sleep(Duration::from_millis(1)),
    );
    assert_eq!(
        (read.len, read.peer, &bytes[..read.len]),
        (5, at_b, &b"alive"[..])
    );
    let mut sent = false;
    for _ in 0..8 {
        match a.send(at_b, b"reply") {
            Ok(true) => {
                sent = true;
                break;
            }
            Ok(false) => thread::sleep(Duration::from_millis(1)),
            Err(error) => assert_eq!(error.kind(), ErrorKind::ConnectionRefused),
        }
    }
    assert!(sent, "good reply did not send after closed-port sends");
    let back = next(&b, &mut bytes);
    assert_eq!(
        (back.len, back.peer, &bytes[..back.len]),
        (5, at_a, &b"reply"[..])
    );
}
