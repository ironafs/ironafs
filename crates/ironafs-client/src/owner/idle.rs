// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Run-wide time, receive evidence and stop ordering for the direct mount.

use ironafs_rx::{
    NotSentCause, ServiceId,
    acceptor::{Acceptor, EmptyReceive, IdleConnection},
    machine::Input,
    machine::Local,
};
use ironafs_time::{BootInstant, Doubt, Stamp, WatchRef};

use super::{Callbacks, Owner, SECOND};
use crate::Datagram;

/// Why the mount owner must stop. Only idle-service terminal stops prohibit a device reply.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OwnerStop {
    /// A full sample or clock wait failed.
    ClockFailed,
    /// The run-wide fence cannot advance.
    CountExhausted,
    /// The admission period cannot advance.
    PeriodExhausted,
    /// The local network generation cannot advance.
    NetworkExhausted,
    /// The endpoint would have to change.
    Rebind,
    /// The stop watch fired.
    Signal,
    /// A policy or service refusal ended the mount.
    OwnerRefusal,
    /// The descriptor wait failed.
    WaitFailure,
    /// The binding requested an orderly shutdown.
    Shutdown,
}

impl OwnerStop {
    /// Whether an idle-service stop must discard any owed device reply.
    #[must_use]
    pub const fn terminal(self) -> bool {
        matches!(
            self,
            Self::ClockFailed
                | Self::CountExhausted
                | Self::PeriodExhausted
                | Self::NetworkExhausted
                | Self::Rebind
        )
    }
}

pub(super) struct Idle {
    pub(super) doubt: Doubt,
    pub(super) episodes: u64,
    reference: BootInstant,
    empty: Option<Stamp>,
    pub(super) link: Option<IdleConnection>,
    pub(super) watch: WatchRef,
    pub(super) next_receive: BootInstant,
    pub(super) progress: bool,
    pub(super) cause: Option<OwnerStop>,
    pub(super) clock_faulted: bool,
}

fn advance(count: &mut u64) -> Option<()> {
    *count = count.checked_add(1)?;
    Some(())
}

impl Idle {
    pub(super) fn stopped(&self) -> Option<OwnerStop> {
        self.cause
            .or_else(|| self.watch.is_set().then_some(OwnerStop::Signal))
    }

    /// Count time and socket gaps independently. Only a real empty receive
    /// can renew evidence, even when a gap moves the counting reference.
    pub(super) fn observe(
        &mut self,
        count: &mut u64,
        boot: BootInstant,
        doubt: Doubt,
        episodes: u64,
    ) -> Option<()> {
        let boot_doubt = doubt.boot > self.doubt.boot;
        let changed = boot_doubt || episodes > self.episodes;
        if boot_doubt {
            self.empty = None;
            self.reference = boot;
            self.next_receive = boot;
        }
        let gap = self.gap(boot);
        if gap {
            self.reference = boot;
        }
        self.doubt = doubt;
        self.episodes = episodes;
        if changed {
            advance(count)?;
        }
        if gap {
            advance(count)?;
        }
        Some(())
    }

    pub(super) fn gap(&self, boot: BootInstant) -> bool {
        let base = self
            .empty
            .map_or(self.reference, |stamp| self.reference.max(stamp.boot));
        boot.checked_duration_since(base)
            .is_some_and(|age| age >= SECOND)
    }

    /// Records a real would-block, dated before the receive.
    pub(super) fn record_empty_receive(&mut self, pre: Stamp, post: Stamp) {
        if pre.doubt.boot == post.doubt.boot {
            self.empty = Some(pre);
        }
    }

    pub(super) fn empty_evidence(&self, local: Local) -> Option<EmptyReceive> {
        self.empty
            .map(|stamp| EmptyReceive::from_would_block(local, stamp))
    }

    pub(super) fn fresh(&self, now: Stamp) -> bool {
        self.empty.is_some_and(|stamp| {
            stamp.doubt.boot == now.doubt.boot
                && now
                    .boot
                    .checked_duration_since(stamp.boot)
                    .is_some_and(|age| age < SECOND)
        })
    }
}

impl<D> Owner<'_, D> {
    /// The idle service's first cause at the highest rank, including its stop watch.
    /// A terminal cause prohibits a device reply only with idle service.
    #[must_use]
    pub fn stopped(&self) -> Option<OwnerStop> {
        self.idle.as_ref().and_then(Idle::stopped)
    }

    /// Distinguishes a stop from a fault reported by the deadline helper.
    pub(super) fn deadline_stop(&self) -> Option<NotSentCause> {
        self.stopped().map(|cause| match cause {
            OwnerStop::ClockFailed => NotSentCause::ClockFailed,
            _ => NotSentCause::Closed,
        })
    }

    pub(super) fn terminal(&self) -> bool {
        self.stopped().is_some_and(OwnerStop::terminal)
    }

    /// Count service stop once, independently of entry into Closing.
    pub(super) fn latch(&mut self, cause: OwnerStop) {
        if self.record_stop(cause) {
            self.advance_count();
        }
    }

    /// Records the cause and reports whether this is the first stop.
    fn record_stop(&mut self, cause: OwnerStop) -> bool {
        let Some(idle) = &mut self.idle else {
            return false;
        };
        let previous = idle.cause;
        if previous.is_none() || cause.terminal() && !previous.is_some_and(OwnerStop::terminal) {
            idle.cause = Some(cause);
        }
        if matches!(
            cause,
            OwnerStop::ClockFailed
                | OwnerStop::CountExhausted
                | OwnerStop::PeriodExhausted
                | OwnerStop::NetworkExhausted
        ) {
            self.veto = true;
        }
        if previous.is_none() {
            self.close_routes();
        }
        previous.is_none()
    }

    pub(super) fn advance_count(&mut self) -> bool {
        if advance(&mut self.count).is_some() {
            true
        } else {
            self.veto = true;
            self.record_stop(OwnerStop::CountExhausted);
            false
        }
    }

    pub(super) fn idle_change(&mut self) {
        if self.idle.is_some() {
            self.advance_count();
        }
    }

    pub(super) fn ready_at(&self, now: Stamp) -> bool {
        self.idle.as_ref().is_none_or(|idle| idle.fresh(now))
    }

    pub(super) fn account_time(&mut self, boot: BootInstant, doubt: Doubt, episodes: u64) {
        if let Some(idle) = &mut self.idle
            && idle
                .observe(&mut self.count, boot, doubt, episodes)
                .is_none()
        {
            self.latch(OwnerStop::CountExhausted);
        }
    }
}

impl<D: Datagram> Owner<'_, D> {
    /// Records an observed local address or route change.
    pub fn network_changed(&mut self) {
        if advance(&mut self.network).is_none() {
            self.veto = true;
            self.latch(OwnerStop::NetworkExhausted);
            self.cancel_pending_call();
        } else if self.stopped().is_none() {
            self.idle_change();
        }
    }

    /// Selects connection-based service at endpoint creation. If configured,
    /// the lab cutoff applies during setup in either builder order.
    ///
    /// # Errors
    ///
    /// Refuses a used or funded owner, invalid service or failed initial sample.
    pub fn with_idle_service(mut self, watch: WatchRef) -> Result<Self, NotSentCause> {
        if self.kind_charge.is_some() {
            return Err(NotSentCause::Admission);
        }
        let Callbacks::Sponsored(_, procedures) = self.acceptor else {
            return Err(NotSentCause::Admission);
        };
        if self.used || self.sequence != 0 || self.shutdown || self.service_lost || self.veto {
            return Err(NotSentCause::Closed);
        }
        self.acceptor = Callbacks::Idle(
            Acceptor::new_idle(ServiceId(1), procedures).map_err(|_| NotSentCause::Admission)?,
        );
        let now = self.observe()?;
        // The first sample establishes the idle baseline during setup.
        self.used = false;
        self.idle = Some(Idle {
            doubt: now.doubt,
            episodes: now.episodes,
            reference: now.boot,
            empty: None,
            link: None,
            watch,
            next_receive: now.boot,
            progress: false,
            cause: None,
            clock_faulted: false,
        });
        Ok(self)
    }

    /// Applies an external stop between owner steps. The binding still arms
    /// its helper and closes the owner before any ordinary stop reply.
    pub fn request_stop(&mut self, cause: OwnerStop) {
        if self.idle.is_none() {
            return;
        }
        if cause == OwnerStop::ClockFailed {
            self.fault_at(None);
        } else {
            if !cause.terminal()
                && let Some(prior) = self.stopped()
            {
                self.latch(prior);
            }
            self.latch(cause);
        }
        self.stop_work();
    }

    /// Applies the binding's stop decision, made before arming the helper.
    pub(crate) fn request_stop_resolved(&mut self, cause: OwnerStop) {
        if cause.terminal() {
            self.request_stop(cause);
        } else {
            self.latch(cause);
            self.stop_work();
        }
    }

    /// Ends pending work after resolving any outstanding Rx send.
    pub(super) fn stop_work(&mut self) -> bool {
        let Some(cause) = self.stopped() else {
            return false;
        };
        self.latch(cause);
        self.cancel_pending_call();
        true
    }

    fn cancel_pending_call(&mut self) {
        if let Some(call) = &self.active
            && call.outcome.is_none()
        {
            self.step_machine(Input::Cancel(call.id), None);
        }
    }
}

#[cfg(test)]
impl<D> Owner<'_, D> {
    pub(crate) fn test_clear_socket_evidence(&mut self) {
        self.idle.as_mut().unwrap().empty = None;
    }

    pub(crate) fn test_count_reference(&mut self, boot: BootInstant) {
        self.idle.as_mut().unwrap().reference = boot;
    }
}
