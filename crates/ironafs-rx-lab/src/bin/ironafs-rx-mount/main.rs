// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Launches a single mount inside the root test fixture.

use std::process::ExitCode;

#[cfg(target_os = "linux")]
mod linux;

#[cfg(target_os = "linux")]
fn main() -> ExitCode {
    use std::io;

    ironafs_rx_lab::mount::finish_mount_result(linux::run(), &mut io::stderr().lock())
}

#[cfg(not(target_os = "linux"))]
fn main() -> ExitCode {
    eprintln!("ironafs-rx-mount runs on Linux only");
    ExitCode::FAILURE
}
