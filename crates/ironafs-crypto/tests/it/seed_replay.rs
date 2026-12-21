// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Stable replay of the tracked split-property seeds.

use std::{fs, path::Path};

use ironafs_crypto::ipc_schema_sha256::digest;

use super::sha256_split_invariants::check_input;
use super::support::decode_hex;

#[track_caller]
fn replay_seed(name: &str, length: usize, identity: &str) {
    let directory =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fuzz/seeds/ironafs-crypto_sha256_split");
    let input = fs::read(directory.join(name)).unwrap_or_else(|error| panic!("{name}: {error}"));
    assert_eq!(input.len(), length, "{name}");
    assert_eq!(
        digest(&input).unwrap().as_slice(),
        decode_hex(identity).unwrap(),
        "{name}: seed digest"
    );
    let _ = check_input(&input);
}

#[test]
fn replay_split_at_cap() {
    replay_seed(
        "input-at-cap",
        4096,
        "054a23c9d0dc684a0eb82f14f614061506ea9149df93568c4a473592c4a97333",
    );
}

#[test]
fn replay_split_over_cap() {
    replay_seed(
        "input-over-cap",
        4097,
        "e9685afc5b5158a33add40f8cad6893f0517ce5ed8bccc1a81d8a28665b3b206",
    );
}
