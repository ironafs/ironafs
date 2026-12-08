// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

#![no_main]

//! Checks the complete diff grammar and its reconciliation with a literal inventory.

use libfuzzer_sys::fuzz_target;

#[path = "../../crates/xtask/src/patch/grammar.rs"]
#[expect(
    dead_code,
    reason = "the target stops at parsing, before blob reconstruction"
)]
mod grammar;
#[path = "../../crates/xtask/src/oid.rs"]
#[expect(
    dead_code,
    reason = "patch parsing validates IDs without displaying them"
)]
mod oid;
#[path = "../../crates/xtask/src/patch_text.rs"]
#[expect(dead_code, reason = "patch parsing has no task identifier")]
mod patch_text;

#[path = "../../crates/xtask/src/patch/tests/fuzz_invariants.rs"]
mod invariants;

fuzz_target!(|input: &[u8]| {
    let _ = invariants::check_input(input);
});
