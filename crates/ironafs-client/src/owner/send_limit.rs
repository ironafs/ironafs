// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The direct owner's fixed destinations and boot-clock cutoff.

use core::{
    fmt,
    net::{Ipv4Addr, SocketAddrV4},
    time::Duration,
};

use std::sync::OnceLock;

use ironafs_rx::{NotSentCause, Peer};
use ironafs_time::{
    AwakeInstant, BootInstant, Clock, ClockError, ClockKind, Deadline, DeadlineError, Stamp,
    Waited, WallTime, Watch,
};

use super::{Owner, calls::rpc};
use crate::{SendCutoff, SendRefusal, Server, time::deadline_after};

/// The serving thread's process cutoff. Its implementation must end the
/// process immediately without a lock, logging, cleanup or a device reply.
pub trait Cutoff {
    /// Ends the process for the given clock verdict.
    fn stop(&self, reason: SendCutoff) -> !;
}

/// Fixed lab destinations and boot times on the serving thread's clock.
pub struct SendLimit<'a> {
    location: SocketAddrV4,
    file: SocketAddrV4,
    pub(super) mark: BootInstant,
    end: BootInstant,
    last: BootInstant,
    doubt: u64,
    cutoff: &'a dyn Cutoff,
}

impl fmt::Debug for SendLimit<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SendLimit").finish_non_exhaustive()
    }
}

impl<'a> SendLimit<'a> {
    /// Starts from the child's validated handoff sample. The handoff must
    /// already have verified the start and both duration bounds.
    ///
    /// # Errors
    ///
    /// Refuses an invalid order or a sample at or past the mark.
    pub fn new(
        location: SocketAddrV4,
        file: SocketAddrV4,
        mark: BootInstant,
        end: BootInstant,
        handoff: Stamp,
        cutoff: &'a dyn Cutoff,
    ) -> Result<Self, SendCutoff> {
        if mark >= end {
            return Err(SendCutoff::Clock);
        }
        let mut limit = Self {
            location,
            file,
            mark,
            end,
            last: handoff.boot,
            doubt: handoff.doubt.boot,
            cutoff,
        };
        limit.check_time(Ok(handoff))?;
        Ok(limit)
    }

    /// The named endpoint for this kind of server.
    pub(super) fn endpoint(&self, kind: Server) -> SocketAddrV4 {
        match kind {
            Server::Location => self.location,
            Server::File => self.file,
        }
    }

    /// The socket guard needs endpoints only. The owner checks their roles.
    pub(super) fn endpoints(&self) -> [Peer; 2] {
        [Peer(self.location.into()), Peer(self.file.into())]
    }

    /// Checks a fresh sample against the handoff history and both boundaries.
    pub(super) fn check_time(&mut self, now: Result<Stamp, ClockError>) -> Result<(), SendCutoff> {
        self.check_boot(now.ok().map(|now| (now.boot, now.doubt.boot)))
    }

    /// Applies the run limit to the boot fields of a single observation.
    fn check_boot(&mut self, boot: Option<(BootInstant, u64)>) -> Result<(), SendCutoff> {
        self.check_boot_at(boot)?;
        if let Some((now, _)) = boot {
            self.last = now;
        }
        Ok(())
    }

    /// Checks a prospective sample without consuming the cutoff history.
    pub(super) fn check_boot_at(&self, boot: Option<(BootInstant, u64)>) -> Result<(), SendCutoff> {
        let (now, doubt) = boot.ok_or(SendCutoff::Clock)?;
        if now < self.last || doubt != self.doubt {
            return Err(SendCutoff::Clock);
        }
        if now >= self.end {
            Err(SendCutoff::End)
        } else if now >= self.mark {
            Err(SendCutoff::Mark)
        } else {
            Ok(())
        }
    }
}

impl<D> Owner<'_, D> {
    /// Checks a sample before the limited owner can act on it.
    pub(super) fn check_sample(&mut self, now: Result<Stamp, ClockError>) {
        self.used = true;
        if let Some(limit) = &mut self.send_limit
            && let Err(reason) = limit.check_time(now)
        {
            self.stop(reason);
        }
    }
}

impl<D: crate::Datagram> Owner<'_, D> {
    /// Builds a deadline from the recorded arrival, applying the constructor's
    /// sample and any clock fault before an ordinary stop. Overflow has no deadline.
    pub(super) fn deadline_from_arrival(
        &mut self,
        kind: ClockKind,
        arrival: Stamp,
        duration: Duration,
    ) -> Result<(Option<Deadline>, Stamp), NotSentCause> {
        let (deadline, stamp) = self.sample_deadline(kind, arrival, duration)?;
        self.finish_deadline_sample(stamp)?;
        Ok((deadline, stamp))
    }

    /// Builds the deadline and accounts for time before checking admission.
    pub(super) fn sample_deadline(
        &mut self,
        kind: ClockKind,
        arrival: Stamp,
        duration: Duration,
    ) -> Result<(Option<Deadline>, Stamp), NotSentCause> {
        struct Start {
            arrival: Stamp,
        }
        self.used = true;
        let start = Start { arrival };
        let clock = DeadlineClock {
            clock: self.clock,
            observed: OnceLock::new(),
        };
        let deadline = deadline_after(&clock, kind, &start.arrival, duration);
        let observed = clock.observed.into_inner();
        if let Some(stamp) = observed {
            self.check_clock_sample(Ok(stamp));
        }
        let (deadline, stamp) = match (deadline, observed) {
            (Ok(deadline), Some(stamp)) => (Some(deadline), stamp),
            (Err(DeadlineError::Overflow), Some(stamp)) => (None, stamp),
            _ => {
                self.fault_at(observed);
                return Err(NotSentCause::ClockFailed);
            }
        };
        Ok((deadline, stamp))
    }

    pub(super) fn finish_deadline_sample(&mut self, stamp: Stamp) -> Result<(), NotSentCause> {
        if self.stop_work() {
            return Err(self.deadline_stop().unwrap_or(NotSentCause::Closed));
        }
        let _ = self.acceptor.tick_doubt(stamp);
        Ok(())
    }
}

impl<D> Owner<'_, D> {
    /// Checks the role's fixed endpoint, including its port.
    pub(super) fn check_lab_destination(
        &self,
        kind: Server,
        peer: Peer,
    ) -> Result<(), SendRefusal> {
        if self
            .send_limit
            .as_ref()
            .is_some_and(|limit| peer != Peer(limit.endpoint(kind).into()))
        {
            return Err(SendRefusal::Destination);
        }
        Ok(())
    }

    /// Rechecks the lab cutoff immediately before an outgoing attempt or a
    /// sponsored reply. The idle reply uses its own stamped guard.
    pub(super) fn check_lab_send(&mut self, kind: Server, peer: Peer) -> Result<(), SendRefusal> {
        self.check_lab_destination(kind, peer)?;
        if let Some(limit) = &mut self.send_limit {
            let sample = self.clock.sample();
            limit.check_time(sample).map_err(SendRefusal::Cutoff)?;
            if let Ok(stamp) = sample {
                self.account_time(stamp.boot, stamp.doubt, stamp.episodes);
            }
        }
        Ok(())
    }

    /// With a lab limit, latches the live call's verdict and stops the owner.
    pub(super) fn stop(&mut self, reason: SendCutoff) {
        if let Some(limit) = &self.send_limit {
            if let Some(call) = &mut self.active {
                call.record_refusal(
                    rpc(NotSentCause::Deadline, call.handed || call.retried),
                    true,
                );
            }
            limit.cutoff.stop(reason);
        }
    }

    /// Uses the fixed port when building a connection or its address ticket.
    pub(super) fn server_peer(&self, kind: Server, address: Ipv4Addr) -> Peer {
        let port = self.send_limit.as_ref().map_or_else(
            || match kind {
                Server::Location => ironafs_proto::vl::PORT,
                Server::File => ironafs_proto::fs::PORT,
            },
            |limit| limit.endpoint(kind).port(),
        );
        Peer((address, port).into())
    }
}

/// Captures the constructor's one fresh stamp. This adapter is local to
/// one call on the serving thread.
struct DeadlineClock<'a> {
    clock: &'a dyn Clock,
    observed: OnceLock<Stamp>,
}

impl Clock for DeadlineClock<'_> {
    fn boot(&self) -> Result<BootInstant, ClockError> {
        self.clock.boot()
    }

    fn awake(&self) -> Result<AwakeInstant, ClockError> {
        self.clock.awake()
    }

    fn wall(&self) -> Result<WallTime, ClockError> {
        self.clock.wall()
    }

    fn sample(&self) -> Result<Stamp, ClockError> {
        let sample = self.clock.sample();
        if let Ok(now) = sample {
            let _ = self.observed.set(now);
        }
        sample
    }

    fn wait(&self, signal: &dyn Watch, deadline: &Deadline, cancel: &dyn Watch) -> Waited {
        self.clock.wait(signal, deadline, cancel)
    }
}
