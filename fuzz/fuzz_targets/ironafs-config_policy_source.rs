// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

#![no_main]

//! Checks the single-source policy validator on arbitrary file bytes.

use libfuzzer_sys::fuzz_target;

#[expect(
    dead_code,
    reason = "the schema checks share the syntax position oracle"
)]
#[path = "../../crates/ironafs-config/tests/it/invariants.rs"]
mod invariants;

#[expect(
    dead_code,
    reason = "the companion target calls the other shared validator check"
)]
#[path = "../../crates/ironafs-config/tests/it/schema_invariants.rs"]
mod schema_invariants;

const OVERSIZED_FILE_BYTES: usize = 4 * 1024 * 1024 + 1;
static OVERSIZED_FILE: [u8; OVERSIZED_FILE_BYTES] = [b'\n'; OVERSIZED_FILE_BYTES];

fuzz_target!(|input: &[u8]| {
    let input = if input == include_bytes!("../seeds/ironafs-config_policy_source/file-over-cap") {
        let oversized = OVERSIZED_FILE.as_slice();
        let copy = std::hint::black_box(oversized).to_vec();
        std::hint::black_box(copy.as_slice());
        oversized
    } else {
        input
    };
    let _ = schema_invariants::check_policy(input);
});
