// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The Linux network-change monitor's driver
//! (docs/specs/network-generation.md, 5.8): two workers, each a thread that
//! owns one route socket of `ironafs-os`, feeding `ironafs-netgen`'s
//! `Monitor`, which decides every move.
//!
//! - The **notify worker** receives the notifications, and sends each
//!   snapshot's barrier on the same socket. It publishes the snapshot when
//!   it reads the barrier's acknowledgement, which the kernel queues after
//!   every notification before it.
//! - The **request worker** sends each dump and receives its answer.
//!
//! One lock guards the monitor and both sockets. Nothing that enters the
//! kernel for a descriptor, and no join, happens while it is held: a send
//! is committed under the lock and made without it. Each worker has a wake
//! of its own and clears it before it reads the state; whoever changes what
//! a worker must act on does so under the lock and then signals its wake,
//! so no change is missed. Every wait ends by the horizon at the latest.
//!
//! The source stops when either worker ends, when a wake fails, when the
//! monitor gives up, and when the handle is dropped, which joins both
//! workers. A hook may drop the handle: the hook runs under the lock, so
//! that drop only asks for the stop, which the same hold applies before the
//! move it told is published. A thread that unwinds from a hook halts the
//! source, and no hook is called again.

use std::error::Error;
use std::fmt;
use std::io;

use ironafs_os::RouteError;

mod site;
mod startup;
mod state;
mod worker;

#[cfg(test)]
mod tests;

/// Why the monitor did not start.
#[derive(Debug)]
pub(crate) enum MonitorError {
    /// A monitor already runs in this process, or is still ending.
    AlreadyRunning,
    /// A route socket or a wake could not be made.
    Socket(RouteError),
    /// A thread could not be started, or ended before it was ready.
    Thread(io::Error),
}

impl fmt::Display for MonitorError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::AlreadyRunning => {
                formatter.write_str("a network-change monitor already runs in this process")
            }
            Self::Socket(error) => {
                write!(
                    formatter,
                    "the network-change monitor has no socket: {error}"
                )
            }
            Self::Thread(error) => {
                write!(
                    formatter,
                    "the network-change monitor did not start: {error}"
                )
            }
        }
    }
}

impl Error for MonitorError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::AlreadyRunning => None,
            Self::Socket(error) => Some(error),
            Self::Thread(error) => Some(error),
        }
    }
}

/// The driver over the real sockets.
#[cfg(target_os = "linux")]
mod linux {
    use std::fmt;
    use std::sync::Arc;
    use std::sync::atomic::AtomicBool;

    use ironafs_netgen::{Consumers, Reader, Stopped};
    use ironafs_time::Clock;

    use super::MonitorError;
    use super::site::Route;
    use super::startup::{Running, Startup};
    use super::state::{Claim, Shared};

    /// Whether this process has a monitor.
    static RUNNING: AtomicBool = AtomicBool::new(false);

    /// The running monitor. Dropping it stops the source and joins both
    /// workers. Dropped by one of the source's hooks, on whichever thread
    /// runs it, it only asks the source to stop and joins nothing: the
    /// stop happens once the hook's move has been told to every consumer,
    /// before it is published, so the source may still read as live when
    /// the drop returns.
    pub(crate) struct MonitorHandle(Running<Route>);

    impl fmt::Debug for MonitorHandle {
        fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
            formatter
                .debug_struct("MonitorHandle")
                .finish_non_exhaustive()
        }
    }

    impl MonitorHandle {
        /// The machine resumed from suspend: every consumer is told at
        /// once, and the generation is unavailable until a fresh snapshot
        /// completes. Whoever detects a resume (the clock pair) calls it.
        /// The consumers' hooks run in the caller.
        ///
        /// # Errors
        ///
        /// [`Stopped`] once the source has stopped or if called from one of
        /// its hooks. A hook already holds the lock, so its call is refused
        /// without stopping the source.
        pub(crate) fn resumed(&self) -> Result<(), Stopped> {
            self.0.resumed()
        }
    }

    /// Starts the process's one monitor: subscribes, then starts the
    /// workers that take the first snapshot and follow every change.
    /// `clock` times the requests; `make` builds the consumers' hooks. The
    /// reader is unavailable until the first snapshot completes.
    ///
    /// Only this crate's tests may call it until the measurements are in
    /// (docs/specs/network-generation.md, 5.8, point 8).
    ///
    /// # Errors
    ///
    /// [`MonitorError::AlreadyRunning`] while another monitor's state
    /// exists, before `make` is called; otherwise [`MonitorError`] if a
    /// socket or a wake cannot be made or a thread cannot start, and the
    /// consumers are then told the source stopped.
    pub(crate) fn spawn(
        clock: Arc<dyn Clock>,
        make: impl FnOnce(&Reader) -> Consumers,
    ) -> Result<(Reader, MonitorHandle), MonitorError> {
        let claim = Claim::take(&RUNNING)?;
        let (reader, shared) = Shared::new(Route, clock, claim, make)?;
        let running = Startup::begin(&shared)?.start();
        Ok((reader, MonitorHandle(running)))
    }
}
