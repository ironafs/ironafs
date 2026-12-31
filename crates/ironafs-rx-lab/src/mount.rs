// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Serving and supervision of one isolated read-only mount.

use std::{convert::Infallible, fmt, io, time::Duration};

use ironafs_budget::{Account, PROCESS_BYTES};
use ironafs_client::{Close, Datagram, Owner};
use ironafs_fuse::driver::{Device, DriverError, EndReason, Ended};
#[cfg(any(target_os = "linux", test))]
use ironafs_fuse::driver::{DirectEnded, StopCause};

#[cfg(any(target_os = "linux", test))]
mod adapter;
mod helper;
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
    /// The blocking core stopped serving.
    CoreStopped,
    /// Refusal while selecting idle service.
    #[cfg(target_os = "linux")]
    IdleSetup(ironafs_rx::NotSentCause),
    /// Idle serving failed to end cleanly.
    #[cfg(any(target_os = "linux", test))]
    Idle(DirectEnded),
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
            Self::Driver(DriverError::Receive(error)) => {
                write!(out, "fuse device receive failed: {}", IoDiagnostic(error))
            }
            Self::Driver(DriverError::Send(error)) => {
                write!(out, "fuse device send failed: {}", IoDiagnostic(error))
            }
            Self::Driver(error) => error.fmt(out),
            Self::Setup(error) => error.fmt(out),
            Self::CoreStopped => out.write_str("blocking mount core stopped"),
            #[cfg(target_os = "linux")]
            Self::IdleSetup(reason) => write!(out, "idle service startup refused: {reason:?}"),
            #[cfg(any(target_os = "linux", test))]
            Self::Idle(ended) => write!(
                out,
                "{:?}, closing clean: {}, writes accepted: {}",
                ended.stopped.cause, ended.stopped.closing_clean, ended.writes_accepted
            ),
        }
    }
}

/// Runs startup, serving and shutdown on one thread inside the serving process.
///
/// The serving callback owns startup and any startup deadline. Its temporary
/// borrows of the state end before the final cleanup callback. The device
/// stays armed from helper creation through startup. Cleanup gets a fresh
/// interval after the serving callback returns. This function exits the process.
pub fn serve<S>(
    device: impl Device,
    interval: Duration,
    state: &mut S,
    run: impl FnOnce(&mut S, &dyn Device) -> Result<Ended, ServeError>,
    close: impl FnOnce(&mut S),
) -> ! {
    let account = Account::new(PROCESS_BYTES);
    let watchdog = match WatchdogStorage::new(&account) {
        Ok(watchdog) => watchdog,
        Err(error) => helper::end_process(exit_status(Err(ServeError::Setup(error.into())))),
    };
    serve_prepared(device, interval, &watchdog, state, run, close)
}

fn serve_prepared<S>(
    device: impl Device,
    interval: Duration,
    watchdog: &WatchdogStorage<'_>,
    state: &mut S,
    run: impl FnOnce(&mut S, &dyn Device) -> Result<Ended, ServeError>,
    close: impl FnOnce(&mut S),
) -> ! {
    guarded_device(
        device,
        interval,
        helper::Serving::Blocking,
        watchdog,
        |device| {
            let result = run(state, &device).and_then(|ended| match ended.reason {
                EndReason::CoreStopped => Err(ServeError::CoreStopped),
                _ => Ok(()),
            });
            device.arm();
            close(state);
            device.finish(exit_status(result))
        },
    )
}

#[cfg(any(target_os = "linux", test))]
fn serve_idle(
    device: impl Device,
    interval: Duration,
    watchdog: &WatchdogStorage<'_>,
    run: impl FnOnce(&dyn Device) -> Result<DirectEnded, ServeError>,
) -> ! {
    guarded_device(
        device,
        interval,
        helper::Serving::Idle,
        watchdog,
        |device| {
            let result = run(&device).and_then(idle_exit);
            device.finish(exit_status(result))
        },
    )
}

fn guarded_device<D: Device>(
    device: D,
    interval: Duration,
    serving: helper::Serving,
    watchdog: &WatchdogStorage<'_>,
    run: impl FnOnce(helper::GuardedDevice<'_, D>) -> Infallible,
) -> ! {
    match watchdog.with_device(device, interval, serving, |device| {
        // Initialize the standard error lock during guarded startup.
        drop(io::stderr().lock());
        run(device)
    }) {
        Ok(never) => match never {},
        Err(error) => helper::end_process(exit_status(Err(error.into()))),
    }
}

#[cfg(any(target_os = "linux", test))]
fn idle_exit(ended: DirectEnded) -> Result<(), ServeError> {
    if matches!(
        ended.stopped.cause,
        StopCause::DeviceEnd | StopCause::Destroy
    ) && ended.stopped.closing_clean
        && ended.writes_accepted
    {
        Ok(())
    } else {
        Err(ServeError::Idle(ended))
    }
}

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
