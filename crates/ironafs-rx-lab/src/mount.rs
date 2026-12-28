// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Serving and supervision of one isolated read-only mount.

use std::{io, time::Duration};

use ironafs_client::{Close, Datagram, Owner};
use ironafs_fuse::driver::{Device, Ended};

#[cfg(any(target_os = "linux", test))]
mod adapter;
mod helper;
mod lab;
pub use lab::LabMount;
#[cfg(any(target_os = "linux", test))]
mod limit;
#[cfg(any(target_os = "linux", test))]
pub use limit::{RunMode, RunTimes, RunVerdict};
#[cfg(target_os = "linux")]
pub mod linux;

#[cfg(test)]
mod tests;

/// The maximum running time for an armed helper.
pub const HELPER_INTERVAL: Duration = Duration::from_secs(30);

/// The ordinary bound for each detach attempt.
#[cfg(any(target_os = "linux", test))]
const DETACH_WAIT: Duration = Duration::from_secs(10);

/// Runs startup, serving and shutdown on one thread inside the serving process.
///
/// The serving callback owns startup and any startup deadline. Its temporary
/// borrows of the state end before closing. The device stays armed from helper
/// creation through startup, and closing gets a fresh interval after every
/// return from the serving callback. This function exits the process.
pub fn serve<S>(
    device: impl Device,
    interval: Duration,
    state: &mut S,
    run: impl FnOnce(&mut S, &dyn Device) -> io::Result<Ended>,
    close: impl FnOnce(&mut S),
) -> ! {
    let device = match helper::GuardedDevice::new(device, interval) {
        Ok(device) => device,
        Err(error) => finish(Err(error)),
    };
    let result = run(state, &device);
    device.arm();
    close(state);
    if std::env::var("IRONAFS_MOUNT_TEST_ACTION").as_deref() == Ok("idle") {
        finish(Err(io::Error::other("planted failure on clean outside unmount")));
    }
    finish(result)
}

fn finish(result: io::Result<Ended>) -> ! {
    use std::io::Write as _;

    let status = if let Err(error) = result {
        let _ = writeln!(io::stderr().lock(), "mount service failed: {error}");
        1
    } else {
        0
    };
    helper::end_process(status)
}

/// Closes the owner's admission and finishes its bounded shutdown.
pub fn close_owner(owner: &mut Owner<'_, impl Datagram>) {
    owner.close(Close::Shutdown);
    owner.finish_close();
}

#[cfg(any(target_os = "linux", test))]
fn number<T: std::str::FromStr>(word: &std::ffi::OsStr) -> io::Result<T> {
    word.to_str()
        .and_then(|word| word.parse().ok())
        .ok_or(io::ErrorKind::InvalidInput.into())
}
