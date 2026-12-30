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

/// The client crate's sampling and mount-pause modules as a fixture pair.
pub(super) fn client_pause(
    time: &str,
    idle_wait: Result<String, Violation>,
) -> [Result<SourceFile, Violation>; 2] {
    [
        core_at("ironafs-client", "src/time.rs", time),
        idle_wait.and_then(|source| core_at("ironafs-client", "src/owner/idle_wait.rs", &source)),
    ]
}
