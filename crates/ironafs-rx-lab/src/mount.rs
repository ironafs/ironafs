// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Serving and supervision of one isolated read-only mount.

use std::{fmt, io, time::Duration};

use ironafs_client::{Close, Datagram, Owner};
#[cfg(any(target_os = "linux", test))]
use ironafs_fuse::driver::{Device, StopCause};
use ironafs_fuse::driver::{DirectEnded, DriverError};

#[cfg(any(target_os = "linux", test))]
mod adapter;
#[cfg(any(target_os = "linux", test))]
mod helper;
#[cfg(any(target_os = "linux", test))]
use helper::WatchdogStorage;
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
mod mode;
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

/// Carries a serving failure through owner and device shutdown.
#[derive(Debug)]
pub enum ServeError {
    /// Operating-system or process setup failure.
    Io(io::Error),
    /// Failure from the device driver.
    Driver(DriverError),
    /// Refusal while starting the mount owner.
    Setup(ironafs_vfs::VfsError),
    /// Refusal while selecting idle service.
    #[cfg(target_os = "linux")]
    IdleSetup(ironafs_rx::NotSentCause),
    /// A direct mount failed to end cleanly.
    Stopped(DirectEnded),
}

impl From<io::Error> for ServeError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

impl From<DriverError> for ServeError {
    fn from(error: DriverError) -> Self {
        Self::Driver(error)
    }
}

// Formatting a raw OS error through std::io can allocate the system message.
// Keep its error category and number in the diagnostic.
struct IoDiagnostic<'a>(&'a io::Error);

impl fmt::Display for IoDiagnostic<'_> {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(code) = self.0.raw_os_error() {
            write!(out, "{} (os error {code})", self.0.kind())
        } else {
            self.0.fmt(out)
        }
    }
}

impl fmt::Display for ServeError {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(error) => IoDiagnostic(error).fmt(out),
            Self::Driver(error) => driver_diagnostic(error, out),
            Self::Setup(error) => error.fmt(out),
            #[cfg(target_os = "linux")]
            Self::IdleSetup(reason) => write!(out, "idle service startup refused: {reason:?}"),
            Self::Stopped(ended) => {
                write!(
                    out,
                    "{:?}, closing clean: {}, writes accepted: {}",
                    ended.stopped.cause, ended.stopped.closing_clean, ended.writes_accepted
                )?;
                if let Some(error) = &ended.error {
                    out.write_str(", ")?;
                    driver_diagnostic(error, out)?;
                }
                Ok(())
            }
        }
    }
}

fn driver_diagnostic(error: &DriverError, out: &mut fmt::Formatter<'_>) -> fmt::Result {
    match error {
        DriverError::Receive(error) => {
            write!(out, "fuse device receive failed: {}", IoDiagnostic(error))
        }
        DriverError::Send(error) => write!(out, "fuse device send failed: {}", IoDiagnostic(error)),
        error => fmt::Display::fmt(error, out),
    }
}

#[cfg(any(target_os = "linux", test))]
fn serve_prepared(
    device: impl Device,
    interval: Duration,
    watchdog: &WatchdogStorage<'_>,
    serving: helper::Serving,
    run: impl FnOnce(&dyn Device) -> Result<DirectEnded, ServeError>,
) -> ! {
    match watchdog.with_device(device, interval, serving, |device| {
        // Initialize the standard error lock during guarded startup.
        drop(io::stderr().lock());
        let result = run(&device).and_then(direct_exit);
        device.finish(exit_status(result))
    }) {
        Ok(never) => match never {},
        Err(error) => helper::end_process(exit_status(Err(error.into()))),
    }
}

#[cfg(any(target_os = "linux", test))]
fn serve_idle(
    device: impl Device,
    interval: Duration,
    watchdog: &WatchdogStorage<'_>,
    run: impl FnOnce(&dyn Device) -> Result<DirectEnded, ServeError>,
) -> ! {
    serve_prepared(device, interval, watchdog, helper::Serving::Idle, run)
}

#[cfg(any(target_os = "linux", test))]
fn direct_exit(ended: DirectEnded) -> Result<(), ServeError> {
    if matches!(
        ended.stopped.cause,
        StopCause::DeviceEnd | StopCause::Destroy
    ) && ended.stopped.closing_clean
        && ended.writes_accepted
        && ended.error.is_none()
    {
        Ok(())
    } else {
        Err(ServeError::Stopped(ended))
    }
}

#[cfg(any(target_os = "linux", test))]
fn exit_status(result: Result<(), ServeError>) -> i32 {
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
