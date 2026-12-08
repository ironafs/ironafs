// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

#![no_main]

//! Checks the handoff schema and Handoff JSON budgets with a fixed request identity.

use libfuzzer_sys::fuzz_target;

#[path = "../../crates/xtask/src/intake/display.rs"]
#[expect(
    dead_code,
    reason = "frame parsing uses the character rules, while acquisition renders excerpts"
)]
mod display;
#[path = "../../crates/xtask/src/intake/handoff.rs"]
mod handoff;
#[path = "../../crates/xtask/src/json.rs"]
#[rustfmt::skip]
#[expect(dead_code, reason = "this target exercises bounded Handoff JSON only")]
mod json;
#[path = "../../crates/xtask/src/oid.rs"]
#[expect(
    dead_code,
    reason = "the frame checks literal spelling and keeps the base identity as text"
)]
mod oid;
#[path = "../../crates/xtask/src/patch_text.rs"]
mod patch_text;

#[path = "../../crates/xtask/src/intake/tests/fuzz_invariants.rs"]
mod invariants;

fuzz_target!(|input: &[u8]| {
    invariants::check_input(input);
});
