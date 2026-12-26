// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Stable replay of the tracked seeds through the fuzz target's checks.

use std::fs;
use std::path::Path;

use ironafs_fuse::NotDecodedOpcode;
use ironafs_fuse::request::{DecodeError, Malformed, Read, Request, RequestError};

use super::decode_invariants::check_input;

/// Reads a named codec seed and checks its on-disk size before replay.
///
/// # Panics
///
/// Panics if the seed cannot be read or has the wrong size.
#[track_caller]
fn read_seed(name: &str, size: usize) -> Vec<u8> {
    let directory =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fuzz/seeds/ironafs-fuse_codec");
    let input = fs::read(directory.join(name)).unwrap_or_else(|error| panic!("{name}: {error}"));
    assert_eq!(input.len(), size, "{name}");
    input
}

#[test]
fn replay_lookup_preserves_non_utf8_after_init() {
    let input = read_seed("lookup-non-utf8", 45);
    let (before, after) = check_input(&input).expect("LOOKUP is within the harness budget");
    assert!(
        matches!(
            before,
            Err(DecodeError::Request(RequestError {
                malformed: Malformed::BeforeInit,
                ..
            }))
        ),
        "{before:?}"
    );
    let Ok((_, Request::Lookup { name, .. })) = after else {
        panic!("negotiated LOOKUP: {after:?}");
    };
    assert_eq!(name.as_bytes(), b"a\xff\x80z");
}

#[test]
fn replay_batch_forget_at_cap_decodes() {
    let input = read_seed("batch-forget-at-cap", 4096);
    let (_, after) = check_input(&input).expect("4,096 bytes fit the harness budget");
    let Ok((_, Request::BatchForget(batch))) = after else {
        panic!("negotiated BATCH_FORGET: {after:?}");
    };
    assert_eq!(batch.len(), 253);
}

#[test]
fn replay_batch_forget_over_cap_is_skipped() {
    let input = read_seed("batch-forget-over-cap", 4097);
    assert_eq!(check_input(&input), None);
}

#[test]
fn replay_readdir_at_the_size_cap_decodes() {
    let input = read_seed("readdir-at-size-cap", 80);
    let (_, after) = check_input(&input).expect("READDIR is within the harness budget");
    let Ok((_, Request::Readdir { read, .. })) = after else {
        panic!("negotiated READDIR: {after:?}");
    };
    assert_eq!(
        read,
        Read {
            fh: 5,
            offset: 0x8000_0000_0000_0011,
            size: 1_048_576,
            lock_owner: Some(9),
            flags: 0x1_0000,
        }
    );
}

#[test]
fn replay_mkdir_is_not_decoded() {
    let input = read_seed("mkdir-not-decoded", 43);
    let (_, after) = check_input(&input).expect("MKDIR is within the harness budget");
    assert!(
        matches!(
            after,
            Ok((
                _,
                Request::NotDecoded {
                    opcode: NotDecodedOpcode::Mkdir,
                    ..
                }
            ))
        ),
        "{after:?}"
    );
}
