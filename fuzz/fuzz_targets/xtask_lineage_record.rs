// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

#![no_main]

//! Checks the lineage record reader at its 262,144-byte cap and at cap plus one.

use libfuzzer_sys::fuzz_target;

#[path = "../../crates/xtask/src/hex.rs"]
mod hex;
#[path = "../../crates/xtask/src/json.rs"]
#[rustfmt::skip]
#[expect(dead_code, reason = "this target exercises bounded Lineage JSON only")]
mod json;
#[path = "../../crates/xtask/src/oid.rs"]
#[expect(
    dead_code,
    reason = "lineage parsing validates IDs without displaying them"
)]
mod oid;
#[path = "../../crates/xtask/src/patch_text.rs"]
#[expect(
    dead_code,
    reason = "lineage records use task and path rules without patch text"
)]
mod patch_text;
#[path = "../../crates/xtask/src/lineage/record.rs"]
#[expect(
    dead_code,
    reason = "lineage replay can also refuse for reasons outside parsing"
)]
mod record;
#[path = "../../crates/xtask/src/tree_delta.rs"]
#[expect(
    dead_code,
    reason = "lineage records admit only regular and executable files"
)]
mod tree_delta;

#[path = "../../crates/xtask/src/lineage/tests/fuzz_invariants.rs"]
mod invariants;

fuzz_target!(|input: &[u8]| {
    invariants::check_input(input);
});
