// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Serving and supervision of one isolated read-only mount.

use std::{io, time::Duration};

use ironafs_client::{Close, Datagram, Owner};
use ironafs_fuse::driver::{Device, Ended};
#[cfg(any(target_os = "linux", test))]
use ironafs_fuse::driver::{DirectEnded, StopCause};

#[cfg(any(target_os = "linux", test))]
mod adapter;
mod helper;
mod lab;
pub use lab::LabMount;
#[cfg(any(target_os = "linux", test))]
mod limit;
#[cfg(any(target_os = "linux", test))]
pub use limit::{
    RunMode, RunTimes, RunVerdict, finish_mount_result, report_timed_verdict,
    write_final_diagnostic,
};
#[cfg(target_os = "linux")]
pub mod linux;
#[cfg(any(target_os = "linux", test))]
mod nonblocking;
#[cfg(any(target_os = "linux", test))]
mod parent;
pub mod stop;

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
    let device = match helper::GuardedDevice::new(device, interval, helper::Serving::Blocking) {
        Ok(device) => device,
        Err(error) => helper::end_process(exit_status(Err(error))),
    };
    let result = run(state, &device).map(|_| ());
    device.arm();
    close(state);
    device.finish(exit_status(result))
}

#[cfg(any(target_os = "linux", test))]
fn serve_idle(
    device: impl Device,
    interval: Duration,
    run: impl FnOnce(&dyn Device) -> io::Result<DirectEnded>,
) -> ! {
    let device = match helper::GuardedDevice::new(device, interval, helper::Serving::Idle) {
        Ok(device) => device,
        Err(error) => helper::end_process(exit_status(Err(error))),
    };
    let result = run(&device).and_then(idle_exit);
    device.finish(exit_status(result))
}

#[cfg(any(target_os = "linux", test))]
fn idle_exit(ended: DirectEnded) -> io::Result<()> {
    if matches!(
        ended.stopped.cause,
        StopCause::DeviceEnd | StopCause::Destroy
    ) && ended.stopped.closing_clean
        && ended.writes_accepted
    {
        Ok(())
    } else {
        Err(io::Error::other(format!(
            "{:?}, closing clean: {}, writes accepted: {}",
            ended.stopped.cause, ended.stopped.closing_clean, ended.writes_accepted
        )))
    }
}

fn exit_status(result: io::Result<()>) -> i32 {
    use std::io::Write as _;

    if let Err(error) = result {
        let _ = writeln!(io::stderr().lock(), "mount service failed: {error}");
        1
    } else {
        0
    }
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
