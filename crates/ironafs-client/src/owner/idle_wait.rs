// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Waiting between mount requests.

use std::{io::ErrorKind, sync::Arc, time::Duration};

use ironafs_rx::NotSentCause;
use ironafs_time::{
    AwakeInstant, BootInstant, Clock, ClockKind, Deadline, Registration, Stamp, Waited, Waker,
    Watch, WatchFull,
};

use super::{Owner, OwnerStop, SendLimit, idle::Idle};
use crate::{Datagram, SendCutoff, WaitMount};

pub(super) const IDLE_SLICE: Duration = Duration::from_millis(250);
const PAUSE: Duration = Duration::from_millis(1);
// Allow one recheck after a timer or doubt change crosses the receive guard.
pub(super) const RECEIVE_RECHECKS: usize = 2;

type Due = (Option<BootInstant>, Option<AwakeInstant>);

/// The binding's next action between requests.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IdleStep {
    /// Try one nonblocking device receive.
    ReadDevice,
    /// Run another owner idle step.
    TurnAgain,
    /// End service with the owner's stop cause.
    Stopped(OwnerStop),
    /// End service with the descriptor wait's failure.
    Failed(IdleWaitFailure),
    /// Idle service is disabled or a call still occupies the owner.
    WrongState,
}

/// Why the descriptor wait could not continue.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IdleWaitFailure {
    /// The transport does not support the mount wait.
    Unsupported,
    /// The device descriptor was invalid.
    DeviceInvalid,
    /// The socket descriptor was invalid or hung up.
    UdpClosed,
    /// The wait or stop-channel operation failed.
    Io(ErrorKind),
}

impl Idle {
    pub(super) fn receive_due(&self, boot: BootInstant) -> bool {
        self.next_receive
            .checked_duration_since(boot)
            .is_none_or(|left| left <= PAUSE)
    }
}

impl<D: Datagram> Owner<'_, D> {
    /// Runs one bounded step with no device request in hand. The first
    /// descriptor wait also probes support before permitting a device read.
    /// After a read returns `WouldBlock` or `Interrupted`, pass `true` once.
    #[must_use]
    pub fn idle_step(&mut self, device_no_progress: bool) -> IdleStep {
        let (Some(idle), None) = (&mut self.idle, &self.active) else {
            return self
                .stopped()
                .map_or(IdleStep::WrongState, IdleStep::Stopped);
        };
        idle.progress = false;
        let before = (idle.doubt, idle.episodes);
        self.turn();
        let Ok(now) = self.sample() else {
            return self.idle_outcome();
        };
        if self.reap_combined_idle(now).is_err() {
            return self.idle_outcome();
        }
        let Some(idle) = &self.idle else {
            return IdleStep::WrongState;
        };
        let due = self.due();
        let (_, left) = interval(now, due, idle.next_receive, IDLE_SLICE);
        if before != (now.doubt, now.episodes)
            || idle.receive_due(now.boot)
            || left.is_zero()
            || self.acceptor.ready().is_some() && self.ready_at(now)
        {
            return IdleStep::TurnAgain;
        }

        let pause = if left < PAUSE || device_no_progress && !idle.progress {
            true
        } else {
            // The cap and floor above establish the descriptor interval.
            let Ok(ms) = i64::try_from(left.as_millis()) else {
                return self.wait_failed(IdleWaitFailure::Io(ErrorKind::InvalidInput));
            };
            if let Some(idle) = &mut self.idle {
                idle.progress = false;
            }
            let wake = self.io.wait_mount(ms);
            let Ok(after) = self.sample() else {
                return self.idle_outcome();
            };
            match wake {
                Ok(WaitMount::Ready {
                    stop_byte: true, ..
                }) => {
                    self.request_stop(OwnerStop::Signal);
                    return self.idle_outcome();
                }
                Ok(WaitMount::Unsupported) => {
                    return self.wait_failed(IdleWaitFailure::Unsupported);
                }
                Err(kind) if kind != ErrorKind::Interrupted => {
                    return self.wait_failed(IdleWaitFailure::Io(kind));
                }
                Ok(WaitMount::TimedOut) => return IdleStep::TurnAgain,
                Ok(WaitMount::Ready { device, udp, .. }) => {
                    if device.invalid {
                        return self.wait_failed(IdleWaitFailure::DeviceInvalid);
                    }
                    if udp.invalid || udp.hangup {
                        return self.wait_failed(IdleWaitFailure::UdpClosed);
                    }
                    if udp.error && !udp.readable {
                        if !self.receive_mount_error() {
                            self.stop_work();
                            return self.idle_outcome();
                        }
                    } else if udp.readable
                        || self.idle_due_at(after)
                        || now.doubt != after.doubt
                        || now.episodes != after.episodes
                    {
                        self.turn();
                    }
                    if self.stop_work() {
                        return self.idle_outcome();
                    }
                    if device.readable || device.error || device.hangup {
                        return IdleStep::ReadDevice;
                    }
                    self.idle.as_ref().is_some_and(|idle| {
                        !idle.progress
                            && (idle.doubt, idle.episodes) == (after.doubt, after.episodes)
                    })
                }
                Ok(WaitMount::Interrupted) | Err(_) => {
                    (now.doubt, now.episodes) == (after.doubt, after.episodes)
                        && !self.idle_due_at(after)
                }
            }
        };
        if pause && let Some(idle) = &self.idle {
            let outcome = short_pause(self.clock, idle, self.send_limit.as_ref(), self.due());
            if let PauseOutcome::Cutoff(reason) = outcome {
                self.stop(reason);
            }
            // A pause can return ClockFailed even when the next sample works.
            if outcome == PauseOutcome::ClockFailed || self.sample_clock().is_err() {
                self.fault();
            }
            self.stop_work();
        }
        self.idle_outcome()
    }

    /// The recorded pause returns an outcome without a stamp.
    fn fault(&mut self) {
        self.fault_at(None);
    }

    /// Services due work around at most one attempt to consume the socket error.
    /// A device hint can leave the step only after the attempt.
    fn receive_mount_error(&mut self) -> bool {
        for _ in 0..RECEIVE_RECHECKS {
            let Some((batch, _)) = self.start_batch(&[]) else {
                return false;
            };
            match self.receive_after(batch, &[]) {
                Ok(None) => (),
                Ok(Some(_)) | Err(NotSentCause::Deadline) => {
                    if let Some((_, true)) = self.start_batch(&[])
                        && self.acceptor.ready().is_some()
                    {
                        self.answer();
                    }
                    return true;
                }
                Err(_) => return false,
            }
        }
        false
    }

    fn idle_due_at(&self, now: Stamp) -> bool {
        self.timer_due(now)
            || self
                .idle
                .as_ref()
                .is_some_and(|idle| idle.receive_due(now.boot))
    }

    fn idle_outcome(&self) -> IdleStep {
        self.stopped()
            .map_or(IdleStep::TurnAgain, IdleStep::Stopped)
    }

    fn wait_failed(&mut self, reason: IdleWaitFailure) -> IdleStep {
        self.request_stop(OwnerStop::WaitFailure);
        match self.stopped() {
            Some(OwnerStop::WaitFailure) | None => IdleStep::Failed(reason),
            Some(cause) => IdleStep::Stopped(cause),
        }
    }
}

/// Select the shortest checked remainder, with a boot due time winning ties.
fn interval(
    now: Stamp,
    (boot, awake): Due,
    receive: BootInstant,
    cap: Duration,
) -> (ClockKind, Duration) {
    let boot = boot.map_or(receive, |at| at.min(receive));
    let boot_left = boot.checked_duration_since(now.boot).unwrap_or_default();
    let awake_left = awake.map_or(cap, |at| {
        at.checked_duration_since(now.awake)
            .unwrap_or_default()
            .min(cap)
    });
    if boot_left <= awake_left {
        (ClockKind::Boot, boot_left)
    } else {
        (ClockKind::Awake, awake_left)
    }
}

#[derive(PartialEq, Eq)]
enum PauseOutcome {
    Turn,
    Stopped,
    ClockFailed,
    Cutoff(SendCutoff),
}

/// Samples and consumes its deadline locally. The caller applies the returned
/// cutoff or fault before doing more work, and accounts for time on return.
#[expect(
    clippy::disallowed_methods,
    reason = "rule 7: the mount pause owns its fresh sample and deadline"
)]
fn short_pause(
    clock: &dyn Clock,
    idle: &Idle,
    limit: Option<&SendLimit<'_>>,
    due: Due,
) -> PauseOutcome {
    let sample = clock.sample();
    if let Some(limit) = limit
        && let Err(reason) = limit.check_boot_at(sample.ok().map(|now| (now.boot, now.doubt.boot)))
    {
        return PauseOutcome::Cutoff(reason);
    }
    let Ok(now) = sample else {
        return PauseOutcome::ClockFailed;
    };
    let (kind, left) = interval(now, due, idle.next_receive, PAUSE);
    if now.doubt != idle.doubt
        || now.episodes != idle.episodes
        || idle.gap(now.boot)
        || idle.receive_due(now.boot)
        || left.is_zero()
    {
        return PauseOutcome::Turn;
    }
    if idle.stopped().is_some() {
        return PauseOutcome::Stopped;
    }
    let deadline = if kind == ClockKind::Boot {
        Deadline::boot_after(&now, &now, left)
    } else {
        Deadline::awake_after(&now, &now, left)
    };
    let Ok(deadline) = deadline else {
        return PauseOutcome::ClockFailed;
    };
    match clock.wait(&Unraised, &deadline, idle.watch.as_ref()) {
        Waited::Cancelled => PauseOutcome::Stopped,
        Waited::ClockFailed => PauseOutcome::ClockFailed,
        Waited::DeadlinePassed | Waited::Signalled => PauseOutcome::Turn,
    }
}

/// Constant unset signal for the polling clock.
struct Unraised;

impl Watch for Unraised {
    fn is_set(&self) -> bool {
        false
    }

    fn register(&self, _waker: Arc<dyn Waker>) -> Result<Registration, WatchFull> {
        Ok(Registration::new(0))
    }

    fn deregister(&self, _registration: Registration) {}
}

#[cfg(test)]
mod tests;
