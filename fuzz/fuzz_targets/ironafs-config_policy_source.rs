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

fuzz_target!(|input: &[u8]| {
    let _ = schema_invariants::check_policy(input);
});
