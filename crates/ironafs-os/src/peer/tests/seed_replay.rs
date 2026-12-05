// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Stable replay of the tracked seeds through the fuzz target's checks,
//! each with its exact result: success, and each refusal of both
//! validators, the type read's first.

use std::fs;
use std::path::Path;

use super::invariants::{Outcome, Refusal, WIDTH, check_input};

/// Reads the named seed, checks it is the fixture's width and returns its
/// checked result.
///
/// # Panics
///
/// Panics if the seed cannot be read, is not 41 bytes long or violates an
/// invariant.
#[track_caller]
fn replay_seed(name: &str) -> Outcome {
    let directory =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fuzz/seeds/ironafs-os_peercred");
    let input = fs::read(directory.join(name)).unwrap_or_else(|error| panic!("{name}: {error}"));
    assert_eq!(input.len(), WIDTH, "{name}");
    check_input(&input)
}

#[test]
fn replay_valid() {
    assert_eq!(replay_seed("valid"), Ok((41, 1000, 100)));
}

#[test]
fn replay_type_failed() {
    assert_eq!(replay_seed("type-failed"), Err(Refusal::Failed(Some(9))));
}

#[test]
fn replay_type_failed_first() {
    // Both reads failed, and the type read also reported a bad length and
    // a datagram's type: its failure comes first.
    assert_eq!(
        replay_seed("type-failed-first"),
        Err(Refusal::Failed(Some(2)))
    );
}

#[test]
fn replay_type_length_short() {
    assert_eq!(
        replay_seed("type-length-short"),
        Err(Refusal::Length {
            returned: 2,
            expected: 4
        })
    );
}

#[test]
fn replay_type_length_long_first() {
    // A bad length comes before a datagram's type.
    assert_eq!(
        replay_seed("type-length-long-first"),
        Err(Refusal::Length {
            returned: 8,
            expected: 4
        })
    );
}

#[test]
fn replay_not_stream_datagram() {
    assert_eq!(
        replay_seed("not-stream-datagram"),
        Err(Refusal::NotStream(2))
    );
}

#[test]
fn replay_not_stream_seqpacket() {
    assert_eq!(
        replay_seed("not-stream-seqpacket"),
        Err(Refusal::NotStream(5))
    );
}

#[test]
fn replay_credentials_failed() {
    // A failed credential read also reported length 0: its failure comes
    // first.
    assert_eq!(
        replay_seed("credentials-failed"),
        Err(Refusal::Failed(Some(9)))
    );
}

#[test]
fn replay_credentials_length_short() {
    assert_eq!(
        replay_seed("credentials-length-short"),
        Err(Refusal::Length {
            returned: 8,
            expected: 12
        })
    );
}

#[test]
fn replay_credentials_length_long() {
    assert_eq!(
        replay_seed("credentials-length-long"),
        Err(Refusal::Length {
            returned: 16,
            expected: 12
        })
    );
}

#[test]
fn replay_no_credentials_uid() {
    assert_eq!(
        replay_seed("no-credentials-uid"),
        Err(Refusal::NoCredentials)
    );
}

#[test]
fn replay_no_credentials_gid() {
    assert_eq!(
        replay_seed("no-credentials-gid"),
        Err(Refusal::NoCredentials)
    );
}
