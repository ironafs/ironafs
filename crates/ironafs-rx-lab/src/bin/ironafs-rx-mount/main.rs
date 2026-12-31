// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Launches a single mount inside the root test fixture.

use std::process::ExitCode;

#[cfg(target_os = "linux")]
fn main() -> ExitCode {
    const KEEP_ROUTES: bool = false;
    ironafs_rx_lab::mount::linux::run_mount_program::<KEEP_ROUTES>()
}

#[cfg(not(target_os = "linux"))]
fn main() -> ExitCode {
    eprintln!("ironafs-rx-mount runs on Linux only");
    ExitCode::FAILURE
}
