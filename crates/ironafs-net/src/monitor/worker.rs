// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! One worker's turn (docs/specs/network-generation.md, 5.8, points 4 to
//! 7). Each step is a method of its own, so a test can put any event
//! between two of them.

use std::mem;
use std::sync::Arc;
use std::time::Duration;

use ironafs_netgen::{Dispatch, Due, Instance, Received, Sample, Side, Stopped};
use ironafs_os::{Receipt, RouteError, Sent, Waited};
use ironafs_time::AwakeDeadline;

use super::site::{Site, WakeOwner};
use super::state::Shared;

/// The receive buffer, in bytes (docs/specs/network-generation.md, 5.5,
/// point 1).
pub(crate) const BUFFER: usize = 65_536;

/// The longest wait on a route socket and its wake (ADR 0005, sheet 23).
/// With nothing to do, a worker looks again once per horizon.
pub(crate) const ROUTE_WAIT_HORIZON: Duration = Duration::from_secs(1);

/// The most receives in one turn: enough to drain an ordinary burst, few
/// enough that a socket that never empties holds off neither a barrier nor
/// an expiry.
pub(crate) const RECEIVE_BATCH: usize = 16;

/// A worker: the only sender, receiver and maker of its side's socket.
pub(crate) struct Worker<S: Site> {
    side: Side,
    shared: Arc<Shared<S>>,
    wake: WakeOwner<S::Wake>,
    buffer: Vec<u8>,
    /// Until when a barrier whose send failed is not sent again, cleared by
    /// the look that finds it over. The worker receives meanwhile.
    held: Option<AwakeDeadline>,
}

/// What a worker reads at the start of its turn.
pub(crate) struct Look<S: Site> {
    pub(crate) socket: Arc<S::Socket>,
    pub(crate) instance: Instance,
    /// The socket must be made again before anything is sent on it.
    pub(crate) renew: bool,
    /// The send its new attempt is committed to.
    pub(crate) send: Option<Dispatch>,
    /// A horizon after that commit: until then no other follows a failed
    /// one.
    pub(crate) next_send: Option<AwakeDeadline>,
    /// When its live attempt ends unanswered.
    pub(crate) due: Option<Due>,
}

/// What became of the send a look committed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Dispatched {
    /// Made, or there was none to make: when the worker's live attempt ends
    /// unanswered, if one is left.
    Made(Option<Due>),
    /// It was not made, and its attempt had ended already.
    Ended,
    /// It failed, which ended its attempt.
    Failed,
}

/// What a worker does after its last look at the clock before its wait.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Checked {
    /// Make the socket again.
    Renew,
    /// Wait, for at most this long.
    Wait(Duration),
    /// Wait on the wake alone, then make the socket again.
    Pause,
}

/// Whether the failure before a wait on the wake alone was counted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Counted {
    Yes,
    No,
}

impl<S: Site> Worker<S> {
    pub(crate) fn new(side: Side, shared: Arc<Shared<S>>, wake: WakeOwner<S::Wake>) -> Self {
        Self {
            side,
            shared,
            wake,
            buffer: vec![0; BUFFER],
            held: None,
        }
    }

    /// Takes turns until the source stops.
    pub(crate) fn run(&mut self) {
        while self.turn().is_ok() {}
    }

    /// One turn.
    ///
    /// # Errors
    ///
    /// [`Stopped`] once the source has stopped.
    pub(crate) fn turn(&mut self) -> Result<(), Stopped> {
        self.clear()?;
        let look = self.look()?;
        let checked = if look.renew {
            Checked::Renew
        } else {
            match self.dispatch(&look)? {
                Dispatched::Made(due) => self.check(due)?,
                Dispatched::Ended => self.next(&self.shared.clock.sample())?,
                Dispatched::Failed => self.after_failed_send(look.next_send),
            }
        };
        match checked {
            Checked::Renew => {
                if !self.renew()? {
                    self.pause(Counted::Yes)?;
                }
                Ok(())
            }
            Checked::Pause => self.pause(Counted::Yes),
            Checked::Wait(timeout) => {
                let waited = self.wait(&look, timeout);
                if let Some(flagged) = self.act(&waited)?
                    && self.receive(&look, flagged)?
                {
                    self.pause(Counted::No)?;
                }
                Ok(())
            }
        }
    }

    /// The next try is a horizon away. The request socket is to be made
    /// again, so nothing on it may end that wait. The notify socket stays and
    /// is still read, so its next barrier is held off instead: the request
    /// worker answers the restarted snapshot's dumps, and asks for it, at once.
    fn after_failed_send(&mut self, next_send: Option<AwakeDeadline>) -> Checked {
        match self.side {
            Side::Notify => {
                self.held = next_send;
                Checked::Wait(ROUTE_WAIT_HORIZON)
            }
            Side::Request => Checked::Pause,
        }
    }

    /// Waits a horizon on the wake alone, before the socket is made again.
    /// A signal made before it ends nothing: it is cleared, and the state then
    /// read for a stop. An interrupted wait is made again for the time left,
    /// unless the source has stopped meanwhile; without a clock to tell that
    /// time, it ends.
    ///
    /// The generation is unavailable already, and what made it so may have
    /// been counted: a failure of this wait then adds nothing. Otherwise it
    /// is a failed wait, so a wake that ends each of these waits at once
    /// still stops the source.
    pub(crate) fn pause(&self, counted: Counted) -> Result<(), Stopped> {
        self.clear()?;
        self.shared.hold(Some(self.side), |_| Ok(()))?;
        let sample = self.shared.clock.sample();
        let end = sample
            .ok()
            .and_then(|now| AwakeDeadline::after(now.awake, ROUTE_WAIT_HORIZON));
        let mut timeout = ROUTE_WAIT_HORIZON;
        loop {
            match self.wake.pause(&self.shared.site, timeout) {
                Ok(Waited::Interrupted) => {
                    self.shared.hold(Some(self.side), |_| Ok(()))?;
                    let left = end
                        .zip(self.shared.clock.sample().ok())
                        .map(|(end, now)| end.remaining(now.awake));
                    match left {
                        Some(left) if !left.is_zero() && left <= timeout => timeout = left,
                        _ => return Ok(()),
                    }
                }
                Err(_) if counted == Counted::No => {
                    return self.shared.hold(Some(self.side), |state| {
                        state.monitor.wait_failed(self.side)
                    });
                }
                Ok(Waited::Ready(_) | Waited::TimedOut) | Err(_) => return Ok(()),
            }
        }
    }

    /// Clears the wake, before the state is read: a signal made after that
    /// read then ends the wait.
    pub(crate) fn clear(&self) -> Result<(), Stopped> {
        if self.wake.clear(&self.shared.site).is_err() {
            self.shared.wake_failed();
            return Err(Stopped);
        }
        Ok(())
    }

    /// Ends the worker's attempt if it is late, and registers the one that
    /// is wanted, unless the socket must be made again first.
    pub(crate) fn look(&mut self) -> Result<Look<S>, Stopped> {
        self.shared.hold(Some(self.side), |state| {
            let now = self.shared.clock.sample();
            let monitor = &mut state.monitor;
            monitor.expire(self.side, &now)?;
            // A socket to be made again registers nothing, and neither does
            // one whose next send is held off.
            if let Ok(now) = &now {
                self.held = self.held.filter(|held| {
                    // More than a horizon left means the clock went back.
                    let left = held.remaining(now.awake);
                    !left.is_zero() && left <= ROUTE_WAIT_HORIZON
                });
            }
            let send = match &now {
                Ok(now) if self.held.is_none() => monitor.commit(self.side, now)?,
                _ => None,
            };
            let installed = state.sockets.of(self.side);
            Ok(Look {
                socket: Arc::clone(&installed.socket),
                instance: installed.instance.ok_or(Stopped)?,
                renew: monitor.must_renew(self.side),
                send,
                next_send: now
                    .ok()
                    .and_then(|now| AwakeDeadline::after(now.awake, ROUTE_WAIT_HORIZON)),
                due: monitor.due(self.side),
            })
        })
    }

    /// Makes the socket again, without the lock, and installs it: whether
    /// it could be made. The socket it replaces is closed without the lock
    /// too.
    pub(crate) fn renew(&self) -> Result<bool, Stopped> {
        let Ok(fresh) = self.shared.site.socket(self.side) else {
            self.shared.hold(Some(self.side), |state| {
                state.monitor.not_installed(self.side)
            })?;
            return Ok(false);
        };
        let mut socket = Arc::new(fresh);
        self.shared.hold(Some(self.side), |state| {
            let instance = state.monitor.installed(self.side)?;
            let installed = state.sockets.of_mut(self.side);
            installed.instance = Some(instance);
            mem::swap(&mut installed.socket, &mut socket);
            Ok(())
        })?;
        Ok(true)
    }

    /// Makes the send `look` committed, if any.
    pub(crate) fn dispatch(&self, look: &Look<S>) -> Result<Dispatched, Stopped> {
        let Some(mut dispatch) = look.send else {
            return Ok(Dispatched::Made(look.due));
        };
        loop {
            match self.shared.site.send(&look.socket, dispatch.bytes()) {
                Ok(Sent::All) => return Ok(Dispatched::Made(look.due)),
                Ok(Sent::Interrupted) => {
                    let again = self.shared.hold(Some(self.side), |state| {
                        let now = self.shared.clock.sample();
                        state.monitor.recommit(dispatch.id(), &now)
                    })?;
                    match again {
                        Some(again) => dispatch = again,
                        None => return Ok(Dispatched::Ended),
                    }
                }
                Err(_) => {
                    let ended = self.shared.hold(Some(self.side), |state| {
                        state.monitor.send_failed(dispatch.id())
                    })?;
                    return Ok(if ended {
                        Dispatched::Failed
                    } else {
                        Dispatched::Ended
                    });
                }
            }
        }
    }

    /// Looks at the clock once more, without the lock, and takes the lock
    /// only if the attempt has ended by it or the clock failed.
    pub(crate) fn check(&self, due: Option<Due>) -> Result<Checked, Stopped> {
        let sample = self.shared.clock.sample();
        match &sample {
            Ok(now) if !due.is_some_and(|due| due.has_ended(&sample)) => {
                let due = due.map(|due| due.remaining(now));
                // Nothing is left of a hold that ended since the look: the
                // next turn sends what it held off.
                let held = self.held.map(|held| held.remaining(now.awake));
                let left = [due, held].into_iter().flatten().min();
                Ok(Checked::Wait(
                    left.unwrap_or(ROUTE_WAIT_HORIZON).min(ROUTE_WAIT_HORIZON),
                ))
            }
            _ => self.next(&sample),
        }
    }

    /// What the worker does next, read under the lock at `now`, which ends
    /// its attempt if it is late. Work that has become wanted of it since its
    /// turn began was signalled, which ends its wait at once.
    fn next(&self, now: &Sample) -> Result<Checked, Stopped> {
        self.shared.hold(Some(self.side), |state| {
            state.monitor.expire(self.side, now)?;
            Ok(if state.monitor.must_renew(self.side) {
                Checked::Renew
            } else {
                // While the clock fails, a horizon per turn.
                Checked::Wait(ROUTE_WAIT_HORIZON)
            })
        })
    }

    pub(crate) fn wait(&self, look: &Look<S>, timeout: Duration) -> Result<Waited, RouteError> {
        self.wake.wait(&self.shared.site, &look.socket, timeout)
    }

    /// Handles the stop, the reported faults and a dump's deadline, before
    /// the socket is read. Returns None to skip the read, otherwise whether
    /// the first receive must resolve a flag.
    pub(crate) fn act(&self, waited: &Result<Waited, RouteError>) -> Result<Option<bool>, Stopped> {
        let ready = match waited {
            Ok(Waited::Ready(ready)) if ready.socket() => *ready,
            Ok(Waited::Ready(_) | Waited::TimedOut | Waited::Interrupted) => return Ok(None),
            Err(_) => {
                return self.shared.hold(Some(self.side), |state| {
                    state.monitor.wait_failed(self.side)?;
                    Ok(None)
                });
            }
        };
        self.shared.hold(Some(self.side), |state| {
            let monitor = &mut state.monitor;
            monitor.flagged(self.side, ready.error, ready.hangup);
            let flagged = monitor.is_flagged(self.side);
            // The notify socket is always read, and so is a request socket
            // with a flag: that receive ends a late attempt, so a failure of
            // its own counts once with it.
            if self.side == Side::Request && !flagged {
                monitor.expire(self.side, &self.shared.clock.sample())?;
            }
            // A fault is resolved by a receive, even on a socket that is
            // to be made again.
            Ok((flagged || !monitor.must_renew(self.side)).then_some(flagged))
        })
    }

    /// Receives, and hands each relevant outcome over in a hold of its own, until
    /// nothing is queued, the batch is done, or the socket must be made
    /// again: whether that is to wait first.
    pub(crate) fn receive(&mut self, look: &Look<S>, flagged: bool) -> Result<bool, Stopped> {
        for index in 0..RECEIVE_BATCH {
            let receipt = self.shared.site.receive(&look.socket, &mut self.buffer);
            let received = outcome(&receipt, &self.buffer);
            if received == Received::Foreign && !(index == 0 && flagged) {
                continue;
            }
            let (more, pause) = self.shared.hold(Some(self.side), |state| {
                let now = self.shared.clock.sample();
                let monitor = &mut state.monitor;
                monitor.received(self.side, look.instance, &now, received)?;
                Ok((
                    !monitor.must_renew(self.side),
                    monitor.must_pause(self.side),
                ))
            })?;
            if !more || matches!(received, Received::Nothing | Received::Interrupted) {
                return Ok(pause);
            }
        }
        Ok(false)
    }
}

/// What the monitor is told of `receipt`, whose datagram is in `buffer`.
fn outcome<'a>(receipt: &Result<Receipt, RouteError>, buffer: &'a [u8]) -> Received<'a> {
    match receipt {
        Ok(Receipt::Datagram(length)) => buffer
            .get(..*length)
            .map_or(Received::Failed, Received::Datagram),
        Ok(Receipt::NothingQueued) => Received::Nothing,
        Ok(Receipt::Interrupted) => Received::Interrupted,
        Err(RouteError::BadSender | RouteError::NotKernel(_)) => Received::Foreign,
        Err(RouteError::Overflow(_)) => Received::Overflow,
        Err(RouteError::Truncated) => Received::Truncated,
        Err(_) => Received::Failed,
    }
}
