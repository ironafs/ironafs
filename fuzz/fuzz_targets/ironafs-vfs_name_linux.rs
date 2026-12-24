// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

#![no_main]

//! Decodes arbitrary bytes as one Linux name and checks the rules of
//! `docs/specs/vfs-contract.md`, sections 5.2 and 10.4.

use libfuzzer_sys::fuzz_target;

#[path = "../../crates/ironafs-vfs/tests/it/name_invariants.rs"]
mod name_invariants;

fuzz_target!(|input: &[u8]| {
    let _ = name_invariants::assert_codec(input);
});
