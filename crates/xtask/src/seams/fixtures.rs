// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! In-memory source fixtures for the seam checker.

use super::{SourceFile, Violation, source_file};

/// Reads the core crate's default sampling module.
///
/// The checker recognizes the sampling function only when the file's crate
/// matches its `SAMPLING` entry. The unit tests keep `core-crate`
/// (`core_crate::time::deadline_after`) and the self-test keeps `planted-core`
/// (`planted_core::time::deadline_after`) to match their respective entries.
pub(super) fn core(krate: &str, source: &str) -> Result<SourceFile, Violation> {
    core_at(krate, "src/time.rs", source)
}

/// Reads a core source at a path chosen by the plant.
pub(super) fn core_at(krate: &str, path: &str, source: &str) -> Result<SourceFile, Violation> {
    source_file(krate, path, false, false, source)
}

/// Reads a pure crate's library source, marking its root where appropriate.
pub(super) fn pure(krate: &str, path: &str, source: &str) -> Result<SourceFile, Violation> {
    source_file(krate, path, true, path == "src/lib.rs", source)
}

/// The time crate's error enum, as a pure crate's plants see it.
pub(super) fn time_error_enum() -> Result<SourceFile, Violation> {
    pure(
        "ironafs-time",
        "src/wait.rs",
        "pub enum DeadlineError { Clock(u8), Overflow }\n",
    )
}

/// A test item that builds a deadline, written on one line.
pub(super) const TEST_ITEM: &str = "#[cfg(test)] fn hidden(now: &Stamp) { let _ = Deadline::boot_after(now, now, Duration::ZERO); }";

/// [`TEST_ITEM`] with an allowance before its gate, then a production
/// module: an allowance left behind would stand on the module.
pub(super) fn test_allowance() -> String {
    format!(
        "#[expect(clippy::disallowed_methods, reason = \"a test helper\")]\n{TEST_ITEM}\nmod production {{}}\n"
    )
}
