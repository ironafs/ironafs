// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests of the credential and socket-type checks every peer-credential
//! site shares (ADR 0005, sheet 13: a short and an over-long length are
//! each an error, and so is a type other than a stream), each with its
//! exact result and no socket.

use std::io;

use super::{KindRead, PeerCredentials, PeerError, Read, checked, stream_checked};

#[cfg(not(miri))]
mod invariants;
// The replay reads files from the checkout. The tests below run under Miri
// isolation with in-memory inputs.
#[cfg(not(miri))]
mod seed_replay;

/// The size of Linux's `struct ucred`.
const UCRED: usize = 12;

/// The size of an `int`, the only length a type read may report.
const INT: usize = 4;

/// `SOCK_STREAM` on Linux.
const STREAM: i32 = 1;

fn read(result: io::Result<()>, returned: usize) -> Read {
    Read {
        result,
        returned,
        expected: UCRED,
        pid: 41,
        uid: 1000,
        gid: 100,
    }
}

#[test]
fn checked_hands_out_the_values_of_a_read_of_exactly_the_structure_s_size() {
    let credentials = checked(read(Ok(()), UCRED)).unwrap();
    assert_eq!(
        credentials,
        PeerCredentials {
            pid: 41,
            uid: 1000,
            gid: 100
        }
    );
    assert_eq!(
        (credentials.pid(), credentials.uid(), credentials.gid()),
        (41, 1000, 100)
    );
}

#[test]
fn checked_refuses_a_short_and_an_over_long_length() {
    for returned in [0, 4, 8, UCRED - 1, UCRED + 1, 16, usize::MAX] {
        match checked(read(Ok(()), returned)) {
            Err(PeerError::Length {
                returned: found,
                expected: UCRED,
            }) => assert_eq!(found, returned),
            other => panic!("{returned}: {other:?}"),
        }
    }
}

#[test]
fn checked_refuses_the_ids_a_socket_with_no_peer_credentials_reports() {
    // The kernel answers -1 for each id of a socket with no peer
    // credentials; -1 is no user's or group's id.
    for (uid, gid) in [(u32::MAX, 100), (1000, u32::MAX), (u32::MAX, u32::MAX)] {
        let found = checked(Read {
            uid,
            gid,
            ..read(Ok(()), UCRED)
        });
        assert!(matches!(found, Err(PeerError::NoCredentials)), "{found:?}");
    }
}

#[test]
fn checked_passes_a_failed_call_on_with_its_errno_whatever_the_length() {
    for returned in [0, UCRED] {
        match checked(read(Err(io::Error::from_raw_os_error(88)), returned)) {
            Err(PeerError::Failed(error)) => assert_eq!(error.raw_os_error(), Some(88)),
            other => panic!("{returned}: {other:?}"),
        }
    }
}

#[test]
fn peer_errors_name_what_failed() {
    let failed = PeerError::Failed(io::Error::from_raw_os_error(88));
    assert!(
        failed
            .to_string()
            .starts_with("reading the peer's credentials failed: "),
        "{failed}"
    );
    assert!(std::error::Error::source(&failed).is_some());
    let length = PeerError::Length {
        returned: 8,
        expected: UCRED,
    };
    assert_eq!(
        length.to_string(),
        "a read of the peer's socket came back 8 bytes long, not 12"
    );
}

fn kind_read(result: io::Result<()>, returned: usize, kind: i32) -> KindRead {
    KindRead {
        result,
        returned,
        expected: INT,
        kind,
    }
}

#[test]
fn stream_checked_accepts_a_read_of_an_int_s_size_naming_a_stream() {
    assert!(matches!(
        stream_checked(kind_read(Ok(()), INT, STREAM), STREAM),
        Ok(())
    ));
}

#[test]
fn stream_checked_passes_a_failed_call_on_with_its_errno_whatever_it_wrote() {
    // The call's failure comes first: before a bad length and a bad type.
    for returned in [0, INT, usize::MAX] {
        for kind in [STREAM, 2] {
            match stream_checked(
                kind_read(Err(io::Error::from_raw_os_error(88)), returned, kind),
                STREAM,
            ) {
                Err(PeerError::Failed(error)) => assert_eq!(error.raw_os_error(), Some(88)),
                other => panic!("{returned}, {kind}: {other:?}"),
            }
        }
    }
}

#[test]
fn stream_checked_refuses_a_short_and_an_over_long_length_whatever_the_type() {
    // A bad length comes before a bad type.
    for returned in [0, 1, INT - 1, INT + 1, 8, usize::MAX] {
        for kind in [STREAM, 2] {
            match stream_checked(kind_read(Ok(()), returned, kind), STREAM) {
                Err(PeerError::Length {
                    returned: found,
                    expected: INT,
                }) => assert_eq!(found, returned),
                other => panic!("{returned}, {kind}: {other:?}"),
            }
        }
    }
}

#[test]
fn stream_checked_refuses_every_type_but_a_stream_with_the_type_read() {
    // `SOCK_DGRAM`, `SOCK_SEQPACKET`, and values no socket has.
    for kind in [2, 5, 0, -1, i32::MIN, i32::MAX] {
        match stream_checked(kind_read(Ok(()), INT, kind), STREAM) {
            Err(PeerError::NotStream(found)) => assert_eq!(found, kind),
            other => panic!("{kind}: {other:?}"),
        }
    }
}

#[test]
fn stream_checked_compares_with_the_type_it_is_given() {
    // The wanted type is the caller's proved constant, not one of its own.
    assert!(matches!(
        stream_checked(kind_read(Ok(()), INT, 5), 5),
        Ok(())
    ));
    assert!(matches!(
        stream_checked(kind_read(Ok(()), INT, STREAM), 5),
        Err(PeerError::NotStream(STREAM))
    ));
}
