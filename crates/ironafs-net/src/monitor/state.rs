// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The state both workers share, its one lock, and the signals that follow
//! a hold of it (docs/specs/network-generation.md, 5.8, points 1 to 4).

use std::cell::Cell;
use std::ops::{Deref, DerefMut};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};

use ironafs_netgen::{Consumers, Instance, Monitor, Reader, Side, StopRequest, Stopped, Work};
use ironafs_time::Clock;

use super::MonitorError;
use super::site::{Site, WakeSignal};

/// One value for each side.
#[derive(Debug, Default)]
pub(crate) struct Pair<T> {
    pub(crate) notify: T,
    pub(crate) request: T,
}

impl<T> Pair<T> {
    pub(crate) const fn of(&self, side: Side) -> &T {
        match side {
            Side::Notify => &self.notify,
            Side::Request => &self.request,
        }
    }

    pub(crate) const fn of_mut(&mut self, side: Side) -> &mut T {
        match side {
            Side::Notify => &mut self.notify,
            Side::Request => &mut self.request,
        }
    }
}

/// The right to run a process's one monitor, given back when dropped.
#[derive(Debug)]
pub(crate) struct Claim(&'static AtomicBool);

impl Claim {
    /// Takes the claim `flag` stands for, unless a monitor holds it.
    pub(crate) fn take(flag: &'static AtomicBool) -> Result<Self, MonitorError> {
        if flag.swap(true, Ordering::AcqRel) {
            Err(MonitorError::AlreadyRunning)
        } else {
            Ok(Self(flag))
        }
    }
}

impl Drop for Claim {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}

/// A socket in place, with the number the monitor gave it.
pub(crate) struct Installed<K> {
    /// `None` only if the source had stopped.
    pub(crate) instance: Option<Instance>,
    pub(crate) socket: Arc<K>,
}

/// What the lock guards.
pub(crate) struct State<S: Site> {
    pub(crate) monitor: Monitor,
    pub(crate) sockets: Pair<Installed<S::Socket>>,
    /// Given back last, once the monitor and the sockets are gone.
    _claim: Claim,
}

impl<S: Site> State<S> {
    fn work(&self) -> Pair<Work> {
        Pair {
            notify: self.monitor.work(Side::Notify),
            request: self.monitor.work(Side::Request),
        }
    }
}

/// The number of the next state.
static NEXT_STATE: AtomicU64 = AtomicU64::new(1);

thread_local! {
    /// The number of the state whose lock this thread holds, or 0.
    static HELD: Cell<u64> = const { Cell::new(0) };
}

/// Whether this thread holds the lock of the state of `number`: nothing
/// may enter the kernel for one of its descriptors then.
#[cfg(test)]
pub(crate) fn is_number_held_here(number: u64) -> bool {
    HELD.get() == number
}

/// What the workers, the handle and the resume input share.
pub(crate) struct Shared<S: Site> {
    pub(crate) site: S,
    pub(crate) clock: Arc<dyn Clock>,
    pub(crate) number: u64,
    state: Mutex<State<S>>,
    /// Each worker's wake, installed before either worker's first turn.
    pub(crate) signals: Pair<OnceLock<WakeSignal<S::Wake>>>,
    stop: StopRequest,
}

impl<S: Site> Shared<S> {
    /// The state of a monitor with both sockets in place, the notify socket
    /// first, so no change falls between the subscription and the first
    /// dump; and the reader of its generation.
    pub(crate) fn new(
        site: S,
        clock: Arc<dyn Clock>,
        claim: Claim,
        make: impl FnOnce(&Reader) -> Consumers,
    ) -> Result<(Reader, Arc<Self>), MonitorError> {
        let (mut monitor, reader) = Monitor::new(make);
        let sockets = site
            .socket(Side::Notify)
            .and_then(|notify| Ok((notify, site.socket(Side::Request)?)));
        let (notify, request) = match sockets {
            Ok(sockets) => sockets,
            Err(error) => {
                monitor.stop();
                return Err(MonitorError::Socket(error));
            }
        };
        let sockets = Pair {
            notify: Installed {
                instance: monitor.installed(Side::Notify).ok(),
                socket: Arc::new(notify),
            },
            request: Installed {
                instance: monitor.installed(Side::Request).ok(),
                socket: Arc::new(request),
            },
        };
        let shared = Self {
            site,
            clock,
            number: NEXT_STATE.fetch_add(1, Ordering::Relaxed),
            stop: monitor.stop_request(),
            state: Mutex::new(State {
                monitor,
                sockets,
                _claim: claim,
            }),
            signals: Pair {
                notify: OnceLock::new(),
                request: OnceLock::new(),
            },
        };
        Ok((reader, Arc::new(shared)))
    }

    /// Takes the lock and marks this thread as its holder. If a hook
    /// panicked while it was held, the source is halted first: its state
    /// can no longer be trusted, and its hooks are not called again.
    fn lock(&self) -> Held<'_, S> {
        let state = self.state.lock().unwrap_or_else(|poisoned| {
            let mut state = poisoned.into_inner();
            state.monitor.halt();
            state
        });
        Held {
            outer: HELD.replace(self.number),
            state,
        }
    }

    /// Whether this thread holds this state's lock: it is running one of
    /// this source's hooks.
    pub(crate) fn is_held_here(&self) -> bool {
        HELD.get() == self.number
    }

    /// Asks the source to stop, for a hook, whose thread holds the lock and
    /// cannot take it again: that hold applies the request before it ends.
    pub(crate) fn ask_to_stop(&self) {
        self.stop.ask();
    }

    /// One hold of the lock by `from`'s worker, or by a caller that is
    /// neither. Any request to stop still pending is applied before the
    /// lock is released. Then each worker whose work changed is signalled,
    /// and by a caller that is neither, both; that happens even if a hook
    /// unwinds.
    fn locked<T>(
        &self,
        from: Option<Side>,
        act: impl FnOnce(&mut State<S>) -> T,
    ) -> Result<T, Stopped> {
        let signals = Signals {
            shared: self,
            from,
            sent: false,
        };
        let mut held = self.lock();
        let before = held.work();
        let out = act(&mut held);
        let settled = held.monitor.settle();
        let after = held.work();
        drop(held);
        signals.send(&before, &after)?;
        settled.map(|()| out)
    }

    /// Does `act` under the lock, as [`Shared::locked`] describes, unless
    /// the source has stopped.
    ///
    /// # Errors
    ///
    /// [`Stopped`] if the source has stopped, including during this hold.
    pub(crate) fn hold<T>(
        &self,
        from: Option<Side>,
        act: impl FnOnce(&mut State<S>) -> Result<T, Stopped>,
    ) -> Result<T, Stopped> {
        self.locked(from, |state| {
            state.monitor.settle()?;
            act(state)
        })?
    }

    /// Stops the source: every consumer is told, reads fail, and the
    /// workers are signalled.
    pub(crate) fn stop(&self, from: Option<Side>) {
        let _ = self.locked(from, |state| state.monitor.stop());
    }

    /// Halts the source without calling a hook, for a thread that is
    /// unwinding, and signals both workers.
    pub(crate) fn halt(&self) {
        self.lock().monitor.halt();
        self.signal_both();
    }

    /// A wake that cannot be signalled or cleared stops the source (ADR
    /// 0005, sheet 23). The wakes that still work are signalled; a worker
    /// the signal does not reach finds the stop when its wait times out.
    pub(crate) fn wake_failed(&self) {
        // Armed before the lock is taken: a hook that unwinds while told of
        // the stop does not skip the signals.
        let _signals = SignalBoth(self);
        self.lock().monitor.stop();
    }

    /// Signals both workers, whatever fails: the source has stopped.
    fn signal_both(&self) {
        let _ = self.signal(Side::Notify);
        let _ = self.signal(Side::Request);
    }

    /// Signals `side`'s worker; nothing before its wake is installed, when
    /// it has not begun a turn.
    fn signal(&self, side: Side) -> Result<(), ironafs_os::RouteError> {
        self.signals
            .of(side)
            .get()
            .map_or(Ok(()), |wake| wake.signal(&self.site))
    }
}

/// The lock, held, and its mark on this thread.
struct Held<'a, S: Site> {
    /// The mark to put back: another state's, or none.
    outer: u64,
    state: MutexGuard<'a, State<S>>,
}

impl<S: Site> Deref for Held<'_, S> {
    type Target = State<S>;

    fn deref(&self) -> &State<S> {
        &self.state
    }
}

impl<S: Site> DerefMut for Held<'_, S> {
    fn deref_mut(&mut self) -> &mut State<S> {
        &mut self.state
    }
}

impl<S: Site> Drop for Held<'_, S> {
    fn drop(&mut self) {
        HELD.set(self.outer);
    }
}

/// Signals both workers when dropped: made before the lock is taken, so
/// that is after it is released.
struct SignalBoth<'a, S: Site>(&'a Shared<S>);

impl<S: Site> Drop for SignalBoth<'_, S> {
    fn drop(&mut self) {
        self.0.signal_both();
    }
}

/// The signals that follow one hold. Made before the lock is taken, so it
/// is dropped after the lock is released.
struct Signals<'a, S: Site> {
    shared: &'a Shared<S>,
    from: Option<Side>,
    sent: bool,
}

impl<S: Site> Signals<'_, S> {
    fn send(mut self, before: &Pair<Work>, after: &Pair<Work>) -> Result<(), Stopped> {
        self.sent = true;
        let mut failed = false;
        for side in [Side::Notify, Side::Request] {
            let concerned = match self.from {
                Some(from) => from != side && before.of(side) != after.of(side),
                None => true,
            };
            failed |= concerned && self.shared.signal(side).is_err();
        }
        if failed {
            self.shared.wake_failed();
            return Err(Stopped);
        }
        Ok(())
    }
}

impl<S: Site> Drop for Signals<'_, S> {
    /// A hook unwound during the hold: no hook is called again.
    fn drop(&mut self) {
        if !self.sent {
            self.shared.halt();
        }
    }
}
