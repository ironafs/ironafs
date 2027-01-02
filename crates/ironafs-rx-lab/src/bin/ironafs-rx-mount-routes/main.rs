// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Launches the fixed kept-route lab trial.

use std::process::ExitCode;

#[cfg(target_os = "linux")]
fn main() -> ExitCode {
    ironafs_rx_lab::mount::linux::run_routes_program()
}

#[cfg(not(target_os = "linux"))]
fn main() -> ExitCode {
    eprintln!("ironafs-rx-mount-routes runs on Linux only");
    ExitCode::FAILURE
}
