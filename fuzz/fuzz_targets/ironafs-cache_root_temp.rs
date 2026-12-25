// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

#![no_main]

//! Parses arbitrary bytes, as a directory listing can give them, as the
//! name of one temporary of the state directory's root, and checks the
//! rules of `docs/specs/seams-and-scheduling.md`, sections 5.5 and 10.4.

use libfuzzer_sys::fuzz_target;

#[path = "../../crates/ironafs-cache/tests/it/root_name_invariants.rs"]
mod root_name_invariants;

fuzz_target!(|input: &[u8]| {
    let _ = root_name_invariants::assert_parse(input);
});
