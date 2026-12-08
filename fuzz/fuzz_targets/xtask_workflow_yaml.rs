// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

#![no_main]

//! Checks the workflow YAML parser at its 131,072-byte cap and at cap plus one.

use libfuzzer_sys::fuzz_target;

#[path = "../../crates/xtask/src/json.rs"]
#[rustfmt::skip]
#[expect(dead_code, reason = "YAML uses JSON to read only double-quoted scalars")]
mod json;

#[path = "../../crates/xtask/src/workflows/yaml.rs"]
#[rustfmt::skip]
#[expect(dead_code, reason = "the workflow checker also inspects the document's nodes and trigger range")]
mod yaml;

#[path = "../../crates/xtask/src/workflows/tests/fuzz_invariants.rs"]
mod invariants;

fuzz_target!(|input: &[u8]| {
    invariants::check_input(input);
});
