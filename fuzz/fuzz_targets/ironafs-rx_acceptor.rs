// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

#![no_main]

//! Compare first-read scripts against the slot and quota oracle.

use libfuzzer_sys::fuzz_target;

#[path = "../../crates/ironafs-rx/tests/it/acceptor_script.rs"]
mod acceptor_script;

#[path = "../../crates/ironafs-rx/tests/it/support.rs"]
mod support;

fuzz_target!(|bytes: &[u8]| acceptor_script::check_input(bytes));
