// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The Linux name codec against an independent statement of what one path
//! component is: every short name exhaustively, and random names around
//! the length cap, with replay of the tracked boundary seeds.

use std::fs;
use std::path::Path;

use ironafs_test_support::{Exhaustive, Property, Source};
use ironafs_vfs::NameError;

use super::name_invariants::assert_codec;

/// Reads a Linux name seed from the tracked corpus.
///
/// # Panics
///
/// Panics if the seed cannot be read.
#[track_caller]
fn read_seed(name: &str) -> Vec<u8> {
    let directory =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fuzz/seeds/ironafs-vfs_name_linux");
    fs::read(directory.join(name)).unwrap_or_else(|error| panic!("{name}: {error}"))
}

#[test]
fn linux_decode_seed_at_cap_preserves_non_utf8_bytes() {
    let input = read_seed("name-at-cap");
    assert_eq!(input.len(), 255);
    assert_eq!(input.last(), Some(&0xff));
    assert_eq!(assert_codec(&input), Ok(()));
}

#[test]
fn linux_decode_seed_over_cap_returns_too_long() {
    let input = read_seed("name-over-cap");
    assert_eq!(input.len(), 256);
    assert_eq!(assert_codec(&input), Err(NameError::TooLong));
}

#[test]
fn linux_codec_accepts_exactly_the_components_of_up_to_two_bytes() {
    Exhaustive::new("every name of up to two bytes", 1 + 256 + 256 * 256).check(
        |source: &mut Source| source.bytes(0..=2),
        |bytes| {
            let _ = assert_codec(bytes);
        },
    );
}

#[test]
fn linux_codec_accepts_exactly_the_components_around_the_cap() {
    Property::new("names around the length cap").check(
        |source: &mut Source| {
            // Lengths at and next to the cap, or any length up to past it.
            let near = [1, 254, 255, 256];
            let length = if source.bool() {
                *source.pick(&near)
            } else {
                source.usize_in(0..=264)
            };
            // Bytes a component allows, then at most one that it does not.
            let mut bytes: Vec<u8> = source
                .bytes(length..=length)
                .into_iter()
                .map(|byte| {
                    if byte == b'/' || byte == 0 {
                        b'x'
                    } else {
                        byte
                    }
                })
                .collect();
            if !bytes.is_empty() && source.bool() {
                let at = source.usize_in(0..=bytes.len() - 1);
                bytes[at] = *source.pick(&[b'/', 0]);
            }
            bytes
        },
        |bytes| {
            let _ = assert_codec(bytes);
        },
    );
}
