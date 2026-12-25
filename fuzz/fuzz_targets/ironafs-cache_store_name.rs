// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

#![no_main]

//! Gives arbitrary bytes, as a directory listing can give them, to the
//! constructor of a name in a store's directory, and checks the rules of
//! `docs/specs/seams-and-scheduling.md`, sections 5.5 and 10.4.

use libfuzzer_sys::fuzz_target;

#[path = "../../crates/ironafs-cache/tests/it/store_name_invariants.rs"]
mod store_name_invariants;

fuzz_target!(|input: &[u8]| {
    let _ = store_name_invariants::assert_name(input);
});
