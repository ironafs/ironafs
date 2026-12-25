// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! How the workers start and end (docs/specs/network-generation.md, 5.8,
//! points 1 and 3): the handoff of each wake, the one start decision, and
//! the joins.

use std::io;
use std::sync::mpsc::{Receiver, SyncSender, sync_channel};
use std::sync::{Arc, OnceLock};
use std::thread::{self, JoinHandle};

use ironafs_netgen::{Side, Stopped};
use ironafs_os::RouteError;

use super::MonitorError;
use super::site::{Site, WakeSignal, split};
use super::state::{Pair, Shared};
use super::worker::Worker;

/// Whether the workers take turns: decided once, for both.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Decision {
    Start,
    Abort,
}

/// What a worker hands to `spawn`, once: the side of its wake that others
/// signal, or why it has none.
pub(crate) type Handoff<S> = Result<WakeSignal<<S as Site>::Wake>, RouteError>;

/// Where one worker sends its handoff, and where it arrives.
pub(crate) type HandoffChannel<S> = (SyncSender<Handoff<S>>, Receiver<Handoff<S>>);

/// The channel of one worker's handoff, with room for its one message, so
/// the worker's send never waits.
pub(crate) fn handoff<S: Site>() -> HandoffChannel<S> {
    sync_channel(1)
}

/// Workers that have started and wait for the decision. Until "start" it,
/// and no handle, owns their threads: dropped before that, it decides
/// "abort", which every worker reaches, only then joins them, and stops the
/// source.
pub(crate) struct Startup<S: Site> {
    shared: Arc<Shared<S>>,
    decision: Arc<OnceLock<Decision>>,
    workers: Pair<Option<JoinHandle<()>>>,
}

impl<S: Site> Startup<S> {
    /// Starts both workers and installs both wakes' signal sides.
    ///
    /// # Errors
    ///
    /// [`MonitorError`] if a thread does not start, or a worker has no
    /// wake or ends without its handoff. The source has then stopped and
    /// every thread that started has ended.
    pub(crate) fn begin(shared: &Arc<Shared<S>>) -> Result<Self, MonitorError> {
        let mut startup = Self {
            shared: Arc::clone(shared),
            decision: Arc::new(OnceLock::new()),
            workers: Pair::default(),
        };
        startup.workers()?;
        Ok(startup)
    }

    fn workers(&mut self) -> Result<(), MonitorError> {
        let notify = self.worker(Side::Notify)?;
        let request = self.worker(Side::Request)?;
        self.install(Side::Notify, &notify)?;
        self.install(Side::Request, &request)
    }

    /// Starts `side`'s worker: where its handoff arrives.
    fn worker(&mut self, side: Side) -> Result<Receiver<Handoff<S>>, MonitorError> {
        let (handoff, arrival) = handoff::<S>();
        let shared = Arc::clone(&self.shared);
        let decision = Arc::clone(&self.decision);
        let body = Box::new(move || enter(side, shared, &handoff, &decision));
        let thread = self
            .shared
            .site
            .thread(side, body)
            .map_err(MonitorError::Thread)?;
        *self.workers.of_mut(side) = Some(thread);
        Ok(arrival)
    }

    fn install(&self, side: Side, arrival: &Receiver<Handoff<S>>) -> Result<(), MonitorError> {
        let signal = arrival
            .recv()
            .map_err(|_| {
                MonitorError::Thread(io::Error::other("a worker ended before it was ready"))
            })?
            .map_err(MonitorError::Socket)?;
        // Set once: each side has one worker.
        let _ = self.shared.signals.of(side).set(signal);
        Ok(())
    }

    /// Lets both workers take turns, and hands their threads to what now
    /// owns them. Nothing here can fail or unwind.
    pub(crate) fn start(mut self) -> Running<S> {
        let _ = self.decision.set(Decision::Start);
        Running {
            shared: Arc::clone(&self.shared),
            workers: Pair {
                notify: self.workers.notify.take(),
                request: self.workers.request.take(),
            },
        }
    }
}

impl<S: Site> Drop for Startup<S> {
    fn drop(&mut self) {
        // Refused after "start": the threads and the source are then the
        // running monitor's.
        if self.decision.set(Decision::Abort).is_err() {
            return;
        }
        join(&mut self.workers);
        // A worker that took its first step has stopped it already.
        if thread::panicking() {
            self.shared.halt();
        } else {
            self.shared.stop(None);
        }
    }
}

fn join(workers: &mut Pair<Option<JoinHandle<()>>>) {
    for worker in [workers.notify.take(), workers.request.take()] {
        // A worker that unwound has halted the source itself.
        let _ = worker.map(JoinHandle::join);
    }
}

/// Joins the workers when dropped.
struct Join<'a>(&'a mut Pair<Option<JoinHandle<()>>>);

impl Drop for Join<'_> {
    fn drop(&mut self) {
        join(self.0);
    }
}

/// A worker's thread, from its wake to its end.
pub(crate) fn enter<S: Site>(
    side: Side,
    shared: Arc<Shared<S>>,
    handoff: &SyncSender<Handoff<S>>,
    decision: &OnceLock<Decision>,
) {
    let exit = Exit { side, shared };
    let (owner, signal) = match exit.shared.site.wake(side) {
        Ok(wake) => split(wake),
        Err(error) => {
            let _ = handoff.send(Err(error));
            return;
        }
    };
    if handoff.send(Ok(signal)).is_err() {
        return;
    }
    if *decision.wait() == Decision::Start {
        Worker::new(side, Arc::clone(&exit.shared), owner).run();
    }
}

/// Stops the source when a worker ends, however it ends, so no reader
/// keeps a generation nobody moves.
struct Exit<S: Site> {
    side: Side,
    shared: Arc<Shared<S>>,
}

impl<S: Site> Drop for Exit<S> {
    fn drop(&mut self) {
        if thread::panicking() {
            self.shared.halt();
        } else {
            self.shared.stop(Some(self.side));
        }
    }
}

/// A running monitor: what its handle owns.
pub(crate) struct Running<S: Site> {
    pub(super) shared: Arc<Shared<S>>,
    pub(super) workers: Pair<Option<JoinHandle<()>>>,
}

impl<S: Site> Running<S> {
    pub(crate) fn resumed(&self) -> Result<(), Stopped> {
        if self.shared.is_held_here() {
            return Err(Stopped);
        }
        self.shared.hold(None, |state| state.monitor.resumed())
    }
}

impl<S: Site> Drop for Running<S> {
    /// Stops the source and joins the workers. A hook that drops it runs
    /// under this state's lock, on whichever thread, and those threads need
    /// that lock to end: it only asks for the stop, and the hold it runs in
    /// applies it.
    fn drop(&mut self) {
        if self.shared.is_held_here() {
            self.shared.ask_to_stop();
            return;
        }
        // Even if a hook unwinds while told of the stop.
        let _join = Join(&mut self.workers);
        self.shared.stop(None);
    }
}
