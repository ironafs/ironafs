// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Stable replay of the tracked split-property seeds.

use std::{fs, path::Path};

use super::sha256_split_invariants::check_input;

#[track_caller]
fn replay_seed(name: &str, length: usize) {
    let directory =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fuzz/seeds/ironafs-crypto_sha256_split");
    let input = fs::read(directory.join(name)).unwrap_or_else(|error| panic!("{name}: {error}"));
    assert_eq!(input.len(), length, "{name}");
    let _ = check_input(&input);
}

#[test]
fn replay_split_at_cap() {
    replay_seed("input-at-cap", 4096);
}

#[test]
fn replay_split_over_cap() {
    replay_seed("input-over-cap", 4097);
}
