// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Lists a directory or reads a whole regular file in one read/write volume
//! in a closed lab network, for the evidence runs of ADR 0015.
//!
//! `ironafs-rx-list [--directory PATH | --file PATH] LOCAL-ADDRESS CELL VOLUME LOCATION-SERVER FILESERVER...`
//!
//! The bare invocation lists the root. An explicit path is relative to the
//! volume root and uses raw octets separated by `/`. Empty paths, empty
//! components, `.` and `..` are refused. File reads accept up to 4,194,304
//! octets and write the accepted file verbatim.

use std::process::ExitCode;

#[cfg(any(target_os = "linux", test))]
use ironafs_rx_lab::Counts;
#[cfg(target_os = "linux")]
use std::io;
#[cfg(any(target_os = "linux", test))]
use std::{error::Error, io::Write};

/// The callback port convention of callbacks.md, 5.1.1, point 2.
#[cfg(any(target_os = "linux", test))]
const PORT: u16 = 7001;

/// Reports why a run failed, if it did, and what it counted. A cause is in
/// the client's or the system's own words, with nothing that a peer sent.
/// Success requires writing the result and its report.
#[cfg(any(target_os = "linux", test))]
fn finish(counts: Counts, listed: &Result<(), Box<dyn Error>>, err: &mut dyn Write) -> ExitCode {
    let cause = match listed {
        Ok(()) => String::new(),
        Err(error) => format!("failed: {error}\n"),
    };
    let reported = writeln!(err, "{cause}{counts}").and_then(|()| err.flush());
    if listed.is_ok() && reported.is_ok() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

#[cfg(target_os = "linux")]
fn main() -> ExitCode {
    let mut counts = Counts::default();
    let listed = linux::list(&mut counts);
    finish(counts, &listed, &mut io::stderr().lock())
}

#[cfg(not(target_os = "linux"))]
fn main() -> ExitCode {
    eprintln!("ironafs-rx-list runs on Linux only");
    ExitCode::FAILURE
}

#[cfg(target_os = "linux")]
mod linux {
    use std::{error::Error, fs::File, io, os::fd::AsFd};

    use ironafs_rx_lab::{Counts, Link, OsTime, Plan, SystemClock, run};
    use ironafs_time::{Rng, RngError};

    /// Bytes drawn directly from the operating system for this run.
    struct SystemRandom;

    impl Rng for SystemRandom {
        fn fill(&self, bytes: &mut [u8]) -> Result<(), RngError> {
            ironafs_os::fill_random(bytes).map_err(|_| RngError::new())
        }
    }

    pub(super) fn list(counts: &mut Counts) -> Result<(), Box<dyn Error>> {
        let plan = Plan::parse(std::env::args_os().skip(1))?;
        let link = Link::bind(plan.local, super::PORT)?;
        let clock = SystemClock::new(OsTime);
        // Use a file handle so errors on the descriptor reach the caller.
        let mut out = File::from(io::stdout().as_fd().try_clone_to_owned()?);
        let result;
        (*counts, result) = run(&plan, link, &clock, &SystemRandom, &mut out);
        Ok(result?)
    }
}

#[cfg(test)]
mod tests;
