// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The nextest commands of the inventory and the planted-defect probe.

use std::ffi::OsString;
use std::path::Path;

use crate::{Command, Error, bans, os, retries};

/// The run finished with at least one failed test.
pub(crate) const TESTS_FAILED: i32 = 100;

/// Uses the workspace's nextest settings. A fixture or a copy builds in
/// its own directory without the caller's compiler wrappers or target.
///
/// # Errors
///
/// Returns an error if Cargo would expand a template in the build path.
pub(crate) fn command(
    root: &Path,
    subcommand: &str,
    build: Option<&Path>,
    inherited: impl Iterator<Item = OsString>,
) -> Result<Command, Error> {
    let mut command = Command::new("cargo");
    command.current_dir(root).args(["nextest", subcommand]);
    for name in inherited {
        if retries::strip_prefix_ignore_case(name.as_encoded_bytes(), b"NEXTEST").is_some() {
            command.env_remove(name);
        }
    }
    if let Some(dir) = build {
        command.env_remove("CARGO_BUILD_TARGET");
        os::pin::without_wrappers(&mut command);
        bans::isolated_build(&mut command, dir)?;
    }
    Ok(command)
}
