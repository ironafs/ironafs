// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The tracked fuzz seeds, for tests that replay them on the stable
//! toolchain (testing specification, 5.5, point 6).

use std::fs;
use std::path::Path;

#[cfg(test)]
mod tests;

/// Reads the seed `name` of the fuzz target `target` from the tracked
/// corpus, `fuzz/seeds`.
///
/// # Panics
///
/// Panics if the seed cannot be read.
#[must_use]
#[track_caller]
#[expect(
    clippy::panic,
    reason = "a seed that cannot be read must fail the replaying test"
)]
pub fn read_fuzz_seed(target: &str, name: &str) -> Vec<u8> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fuzz/seeds")
        .join(target)
        .join(name);
    fs::read(path).unwrap_or_else(|error| panic!("{target}/{name}: {error}"))
}
