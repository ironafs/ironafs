// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Per-input checks of the two peer-credential validators, the socket-type
//! read's and the credential read's, shared with the fuzz target.

use core::ffi::c_int;
use std::io;

use crate::peer::{KindRead, PeerError, Read, checked, stream_checked};

/// The fixture's width (ADR 0008, `fixed_width 41`): a selector byte; the
/// credential read's returned and expected lengths, each a little-endian
/// `u64`, and its `pid`, `uid` and `gid`, each 4 bytes; the type read's
/// returned length, a `u64`, and its type, an `i32`.
pub(super) const WIDTH: usize = 41;

/// The size of the type read's value, an `int`, which the site passes as
/// the expected length: a precondition, not fixture input.
const INT_SIZE: usize = size_of::<c_int>();

/// `SOCK_STREAM` on Linux, the type the site wants. The site passes its
/// proved constant; the fixture fixes the same value.
const SOCK_STREAM: i32 = 1;

/// Why a validator refused, in a form two runs can be compared in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Refusal {
    /// The call failed, with this errno.
    Failed(Option<i32>),
    /// The call reported this length, not the value's size.
    Length { returned: usize, expected: usize },
    /// The socket's type, not a stream's.
    NotStream(i32),
    /// The kernel reported no peer credentials.
    NoCredentials,
    /// A refusal neither validator makes, which fails the checks below.
    Other,
}

/// What the site returns: the `pid`, `uid` and `gid`, or the first refusal.
pub(super) type Outcome = Result<(i32, u32, u32), Refusal>;

/// The two reads the fixture states.
struct Fixture {
    kind: KindRead,
    credentials: Read,
}

/// Reads the fixture. Bytes past its end read as zero; bytes past the width
/// are not read. A failed read carries an errno, taken from the type for
/// the type read and from the `pid` for the credential read.
fn fixture(input: &[u8]) -> Fixture {
    let mut bytes = [0; WIDTH];
    for (slot, byte) in bytes.iter_mut().zip(input) {
        *slot = *byte;
    }
    let [selector, rest @ ..] = bytes;
    let (credential_returned, rest) = u64_at(&rest);
    let (credential_expected, rest) = u64_at(rest);
    let (pid, rest) = u32_at(rest);
    let (uid, rest) = u32_at(rest);
    let (gid, rest) = u32_at(rest);
    let (kind_returned, rest) = u64_at(rest);
    let (kind, _) = u32_at(rest);
    let pid = i32::from_ne_bytes(pid.to_ne_bytes());
    let kind = i32::from_ne_bytes(kind.to_ne_bytes());
    let result = |failed: bool, errno: i32| {
        if failed {
            Err(io::Error::from_raw_os_error(errno))
        } else {
            Ok(())
        }
    };
    Fixture {
        kind: KindRead {
            result: result(selector & 1 != 0, kind),
            returned: length(kind_returned),
            expected: INT_SIZE,
            kind,
        },
        credentials: Read {
            result: result(selector & 2 != 0, pid),
            returned: length(credential_returned),
            expected: length(credential_expected),
            pid,
            uid,
            gid,
        },
    }
}

/// A little-endian `u64` from the front of `bytes`, and the rest.
fn u64_at(bytes: &[u8]) -> (u64, &[u8]) {
    let (head, rest) = bytes.split_at(8);
    let mut value = [0; 8];
    value.copy_from_slice(head);
    (u64::from_le_bytes(value), rest)
}

/// A little-endian `u32` from the front of `bytes`, and the rest.
fn u32_at(bytes: &[u8]) -> (u32, &[u8]) {
    let (head, rest) = bytes.split_at(4);
    let mut value = [0; 4];
    value.copy_from_slice(head);
    (u32::from_le_bytes(value), rest)
}

/// A fixture length as the site converts a reported one.
fn length(value: u64) -> usize {
    usize::try_from(value).unwrap_or(usize::MAX)
}

/// The errno a refusal carries, as two runs can compare it.
fn errno(error: &io::Error) -> Option<i32> {
    error.raw_os_error()
}

/// A validator's refusal in comparable form.
fn refusal(error: &PeerError) -> Refusal {
    match error {
        PeerError::Failed(error) => Refusal::Failed(errno(error)),
        PeerError::Length { returned, expected } => Refusal::Length {
            returned: *returned,
            expected: *expected,
        },
        PeerError::NotStream(kind) => Refusal::NotStream(*kind),
        PeerError::NoCredentials => Refusal::NoCredentials,
        PeerError::NotConnected(_) => Refusal::Other,
    }
}

/// What the type read's checks must return, stated afresh.
fn kind_wanted(read: &KindRead) -> Result<(), Refusal> {
    if let Err(error) = &read.result {
        return Err(Refusal::Failed(errno(error)));
    }
    if read.returned != INT_SIZE {
        return Err(Refusal::Length {
            returned: read.returned,
            expected: INT_SIZE,
        });
    }
    if read.kind != SOCK_STREAM {
        return Err(Refusal::NotStream(read.kind));
    }
    Ok(())
}

/// What the credential read's checks must return, stated afresh: -1 is no
/// user's or group's id.
fn credentials_wanted(read: &Read) -> Outcome {
    if let Err(error) = &read.result {
        return Err(Refusal::Failed(errno(error)));
    }
    if read.returned != read.expected {
        return Err(Refusal::Length {
            returned: read.returned,
            expected: read.expected,
        });
    }
    if read.uid == u32::MAX || read.gid == u32::MAX {
        return Err(Refusal::NoCredentials);
    }
    Ok((read.pid, read.uid, read.gid))
}

/// Runs both validators on the fixture once, each whatever the other
/// returns, checks each against its result stated afresh, and returns what
/// the site returns: the type read's refusal first, as the site reads the
/// type before the credentials.
#[track_caller]
fn check(input: &[u8]) -> Outcome {
    let Fixture { kind, credentials } = fixture(input);
    let kind_expected = kind_wanted(&kind);
    let credentials_expected = credentials_wanted(&credentials);
    let kind_got = stream_checked(kind, SOCK_STREAM).map_err(|error| refusal(&error));
    let credentials_got = checked(credentials)
        .map(|found| (found.pid(), found.uid(), found.gid()))
        .map_err(|error| refusal(&error));
    assert!(
        kind_got == kind_expected,
        "the type checks returned {kind_got:?} where they give {kind_expected:?}"
    );
    assert!(
        credentials_got == credentials_expected,
        "the credential checks returned {credentials_got:?} where they give \
         {credentials_expected:?}"
    );
    kind_got.and(credentials_got)
}

/// Runs both validators on the fixture twice, checking each result, and
/// returns what the site returns.
///
/// # Panics
///
/// Panics if a validator's result differs from the one stated afresh, or
/// the two runs differ.
#[track_caller]
pub(super) fn check_input(input: &[u8]) -> Outcome {
    let first = check(input);
    let second = check(input);
    assert!(first == second, "the same input gave another result");
    first
}
