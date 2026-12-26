// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

#![no_main]

//! Decodes a frame twice in each session phase and checks that the same
//! input gives the same result and that what was accepted has the values of
//! the wire bytes, within the harness budget of fuse-codec.md 10.4.

use libfuzzer_sys::fuzz_target;

#[path = "../../crates/ironafs-fuse/tests/it/decode_invariants.rs"]
mod decode_invariants;

fuzz_target!(|input: &[u8]| {
    let _ = decode_invariants::check_input(input);
});
