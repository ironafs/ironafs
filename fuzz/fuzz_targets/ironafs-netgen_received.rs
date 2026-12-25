// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

#![no_main]

//! Hands arbitrary bytes to the network-change monitor as one route
//! datagram, in each state it can arrive in, and checks the rules of
//! `docs/specs/network-generation.md`, sections 7 and 10.

use libfuzzer_sys::fuzz_target;

#[path = "../../crates/ironafs-netgen/tests/it/decode_invariants.rs"]
mod decode_invariants;

fuzz_target!(|input: &[u8]| {
    let _ = decode_invariants::check_input(input);
});
