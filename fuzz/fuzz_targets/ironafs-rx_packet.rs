// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

#![no_main]

//! Checks arbitrary datagrams against rx.md, 10.4, within Q1.

use libfuzzer_sys::fuzz_target;

#[path = "../../crates/ironafs-rx/tests/it/decode_invariants.rs"]
mod decode_invariants;

fuzz_target!(|input: &[u8]| {
    let _ = decode_invariants::check_input(input);
});
