// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Stable replay of the tracked seeds through `ironafs-os_poll_read`'s
//! checks, each with its exact result.

use std::fs;
use std::path::Path;

use super::invariants::{Outcome, WIDTH, check_input};
use crate::poll_read::PollFlags;

/// Reads the named seed, checks it is the fixture's width and returns its
/// checked result.
///
/// # Panics
///
/// Panics if the seed cannot be read, is not 6 bytes long or violates an
/// invariant.
#[track_caller]
fn replay_seed(name: &str) -> Outcome {
    let directory =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fuzz/seeds/ironafs-os_poll_read");
    let input = fs::read(directory.join(name)).unwrap_or_else(|error| panic!("{name}: {error}"));
    assert_eq!(input.len(), WIDTH, "{name}");
    check_input(&input)
}

#[test]
fn replay_timed_out() {
    assert_eq!(replay_seed("timed-out"), Outcome::TimedOut);
}

#[test]
fn replay_readable() {
    assert_eq!(replay_seed("readable"), Outcome::Readable);
}

#[test]
fn replay_readable_mixed() {
    assert_eq!(replay_seed("readable-mixed"), Outcome::Readable);
}

#[test]
fn replay_socket_err() {
    assert_eq!(
        replay_seed("socket-err"),
        Outcome::Socket(PollFlags {
            err: true,
            hup: false,
            nval: false,
        })
    );
}

#[test]
fn replay_socket_hup() {
    assert_eq!(
        replay_seed("socket-hup"),
        Outcome::Socket(PollFlags {
            err: false,
            hup: true,
            nval: false,
        })
    );
}

#[test]
fn replay_socket_nval() {
    assert_eq!(
        replay_seed("socket-nval"),
        Outcome::Socket(PollFlags {
            err: false,
            hup: false,
            nval: true,
        })
    );
}

#[test]
fn replay_unexpected_zero_with_pollin() {
    assert_eq!(
        replay_seed("unexpected-zero-with-pollin"),
        Outcome::Unexpected {
            status: 0,
            revents: 0x0001,
        }
    );
}

#[test]
fn replay_unexpected_one_with_zero() {
    assert_eq!(
        replay_seed("unexpected-one-with-zero"),
        Outcome::Unexpected {
            status: 1,
            revents: 0,
        }
    );
}

#[test]
fn replay_unexpected_unknown_flag() {
    assert_eq!(
        replay_seed("unexpected-unknown-flag"),
        Outcome::Unexpected {
            status: 1,
            revents: 0x0004,
        }
    );
}

#[test]
fn replay_unexpected_two() {
    assert_eq!(
        replay_seed("unexpected-two"),
        Outcome::Unexpected {
            status: 2,
            revents: 0x0001,
        }
    );
}

#[test]
fn replay_unexpected_negative() {
    assert_eq!(
        replay_seed("unexpected-negative"),
        Outcome::Unexpected {
            status: i32::from_le_bytes([0x00, 0x00, 0xC2, 0x80]),
            revents: 0,
        }
    );
}

#[test]
fn replay_unexpected_high_bytes() {
    assert_eq!(
        replay_seed("unexpected-high-bytes"),
        Outcome::Unexpected {
            status: i32::from_le_bytes([0x31, 0x32, 0x33, 0x34]),
            revents: i16::from_le_bytes([0xC3, 0x80]),
        }
    );
}
