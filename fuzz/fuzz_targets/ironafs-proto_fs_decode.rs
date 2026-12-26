// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

#![no_main]

//! Fuzzes the same decoder invariants as the offline seed replay.

use libfuzzer_sys::fuzz_target;

#[path = "../../crates/ironafs-proto/tests/it/invariants/fs.rs"]
mod invariants;

#[path = "../../crates/ironafs-proto/tests/it/invariants/wire.rs"]
mod wire;

fuzz_target!(|bytes: &[u8]| {
    invariants::check(bytes);
});
