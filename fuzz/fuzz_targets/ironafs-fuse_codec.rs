// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

#![no_main]

//! Decodes a frame in both session phases and checks that LOOKUP keeps
//! the wire name bytes, within the harness budget of fuse-codec.md 10.4.

use libfuzzer_sys::fuzz_target;

#[path = "../../crates/ironafs-fuse/tests/it/decode_invariants.rs"]
mod decode_invariants;

fuzz_target!(|input: &[u8]| {
    let _ = decode_invariants::check_input(input);
});
