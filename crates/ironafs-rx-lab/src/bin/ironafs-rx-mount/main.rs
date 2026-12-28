// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Launches a single mount inside the root test fixture.

use std::process::ExitCode;

#[cfg(target_os = "linux")]
mod linux;

#[cfg(target_os = "linux")]
fn main() -> ExitCode {
    use std::io::{self, Write as _};

    use ironafs_rx_lab::mount::RunVerdict;

    match linux::run() {
        Ok(RunVerdict::Good) => ExitCode::SUCCESS,
        Ok(RunVerdict::CutOff) => {
            eprintln!("mount failed: cut off");
            ExitCode::FAILURE
        }
        Ok(RunVerdict::Failed) => ExitCode::FAILURE,
        Err(error) => {
            let _ = writeln!(io::stderr().lock(), "mount failed: {error}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(not(target_os = "linux"))]
fn main() -> ExitCode {
    eprintln!("ironafs-rx-mount runs on Linux only");
    ExitCode::FAILURE
}
