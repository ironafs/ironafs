// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

#![no_main]

//! Compare outgoing call scripts against the reference model.

use libfuzzer_sys::fuzz_target;

#[path = "../../crates/ironafs-rx/tests/it/machine_invariants.rs"]
mod machine_invariants;

#[path = "../../crates/ironafs-rx/tests/it/support.rs"]
mod support;

fuzz_target!(|bytes: &[u8]| machine_invariants::check_input(bytes));
