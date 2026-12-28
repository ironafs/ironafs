// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

#![no_main]

//! Compares directory decoding and lookup with a test reference.

use libfuzzer_sys::fuzz_target;

#[path = "../../crates/ironafs-proto/tests/it/directory/invariants.rs"]
mod directory_invariants;

fuzz_target!(|input: &[u8]| directory_invariants::check_input(input));
