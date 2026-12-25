// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The reader returns a tracked seed's exact bytes and names a seed it
//! cannot read.

use super::read_fuzz_seed;
use crate::capture::catch_quietly;

#[test]
fn read_fuzz_seed_returns_the_tracked_bytes() {
    assert_eq!(
        read_fuzz_seed("ironafs-cache_root_temp", "name-valid"),
        b"cfggen-t-000102030405060708090a0b0c0d0e0f-0000000000000001"
    );
}

#[test]
fn read_fuzz_seed_names_the_target_and_the_seed_it_cannot_read() {
    let caught = catch_quietly(|| read_fuzz_seed("no-target", "no-seed")).unwrap_err();
    assert!(
        caught.message.starts_with("no-target/no-seed: "),
        "{}",
        caught.message
    );
}
