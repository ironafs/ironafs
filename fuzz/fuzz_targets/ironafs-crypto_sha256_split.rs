// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

#![no_main]

//! Checks split and one-shot SHA-256 and HMAC-SHA-256 results.

use libfuzzer_sys::fuzz_target;

#[path = "../../crates/ironafs-crypto/tests/it/sha256_split_invariants.rs"]
mod sha256_split_invariants;

fuzz_target!(|input: &[u8]| {
    let _ = sha256_split_invariants::check_input(input);
});
