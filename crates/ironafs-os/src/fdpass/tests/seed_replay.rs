// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Stable replay of the tracked seeds through the fuzz target's checks.

use std::fs;
use std::path::Path;

use super::invariants::{Outcome, check, check_input};

/// Reads the named receive model seed from the tracked corpus.
///
/// # Panics
///
/// Panics if the seed cannot be read.
#[track_caller]
fn read_seed(name: &str) -> Vec<u8> {
    let directory =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fuzz/seeds/ironafs-os_fdpass");
    fs::read(directory.join(name)).unwrap_or_else(|error| panic!("{name}: {error}"))
}

/// Reads the named receive model seed from the tracked corpus and checks it.
///
/// # Panics
///
/// Panics if the seed cannot be read or the model violates an invariant.
#[track_caller]
fn replay_seed(name: &str) {
    check_input(&read_seed(name));
}

/// The longest prefix the receive model reads: the picked rules' selector,
/// three `i32`s and five bytes (18), then `Received`'s three lengths of
/// 8 bytes, five `i32`s and one byte (45). ADR 0008 states it as `cap 63`.
const CAP: usize = 63;

/// Reads a boundary seed, checks it is `size` bytes long and checks it
/// through the fuzz target's assertions.
///
/// # Panics
///
/// Panics if the seed is not `size` bytes long or the model violates an
/// invariant.
#[track_caller]
fn replay_boundary(name: &str, size: usize) -> Vec<u8> {
    let input = read_seed(name);
    assert_eq!(input.len(), size, "{name}");
    check_input(&input);
    input
}

#[test]
fn replay_control_past_buffer() {
    replay_seed("control-past-buffer");
}

#[test]
fn replay_control_short() {
    replay_seed("control-short");
}

#[test]
fn replay_empty() {
    replay_seed("empty");
}

#[test]
fn replay_end_of_stream() {
    replay_seed("end-of-stream");
}

#[test]
fn replay_header_past_control() {
    replay_seed("header-past-control");
}

#[test]
fn replay_negative_descriptor() {
    replay_seed("negative-descriptor");
}

#[test]
fn replay_one_descriptor() {
    replay_seed("one-descriptor");
}

#[test]
fn replay_peer_pidfd() {
    replay_seed("peer-pidfd");
}

/// The descriptor `picked-rules` delivers: its rules accept one
/// `SCM_RIGHTS` descriptor with their data byte, the 63rd byte.
const PICKED_DESCRIPTOR: i32 = 5;

/// The trailing byte of `picked-rules-sentinel`: not zero, so it differs
/// from the zero the reader supplies past an input's end.
const SENTINEL: u8 = 0xA5;

#[test]
fn replay_picked_rules() {
    let input = replay_boundary("picked-rules", CAP);
    assert!(
        check(&input).0 == Ok(PICKED_DESCRIPTOR),
        "picked-rules did not hand out its descriptor"
    );
}

/// The 63-byte seed with one sentinel byte after it: the model reads the
/// same prefix and gives the same outcome, so the byte past the cap is
/// never consumed.
#[test]
fn replay_picked_rules_sentinel() {
    let at_cap = replay_boundary("picked-rules", CAP);
    let past_cap = replay_boundary("picked-rules-sentinel", CAP + 1);
    assert!(
        past_cap.starts_with(&at_cap) && past_cap.last() == Some(&SENTINEL),
        "the sentinel seed is not picked-rules with the sentinel byte after it"
    );
    let at_cap: Outcome = check(&at_cap);
    assert!(
        at_cap.0 == Ok(PICKED_DESCRIPTOR),
        "picked-rules did not hand out its descriptor"
    );
    assert!(
        check(&past_cap) == at_cap,
        "the byte past the cap changed the outcome"
    );
}

#[test]
fn replay_truncated() {
    replay_seed("truncated");
}

#[test]
fn replay_two_descriptors() {
    replay_seed("two-descriptors");
}

#[test]
fn replay_wrong_data() {
    replay_seed("wrong-data");
}

#[test]
fn replay_wrong_level() {
    replay_seed("wrong-level");
}

#[test]
fn replay_wrong_type() {
    replay_seed("wrong-type");
}
