// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

#![no_main]

//! Passes arbitrary bytes to `CellName::new` and checks that it returns
//! deterministically, that accepted names are canonical fixed points with
//! equivalent case and final-dot spellings, and that refusal offsets are
//! in bounds. The raw cap is 254 bytes (a 253-byte name and one final dot).
//! `-max_len=255` lets the engine exercise the first length above the cap.

use libfuzzer_sys::fuzz_target;

#[path = "../../crates/ironafs-config/tests/it/cell_name_invariants.rs"]
mod cell_name_invariants;

fuzz_target!(|input: &[u8]| {
    let checked = cell_name_invariants::check_input(input);
    assert!(checked.is_ok(), "{checked:?}");
});
