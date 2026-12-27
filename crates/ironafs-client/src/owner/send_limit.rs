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
        let now = now.map_err(|_| SendCutoff::Clock)?;
        if now.boot < self.last || now.doubt.boot != self.doubt {
            return Err(SendCutoff::Clock);
        }
        self.last = now.boot;
        if now.boot >= self.end {
            Err(SendCutoff::End)
        } else if now.boot >= self.mark {
            Err(SendCutoff::Mark)
        } else {
            Ok(())
        }
    }
}

impl<D> Owner<'_, D> {
    /// Checks a sample before the limited owner can act on it.
    pub(super) fn check_sample(&mut self, now: Result<Stamp, ClockError>) {
        if let Some(limit) = &mut self.send_limit
            && let Err(reason) = limit.check_time(now)
        {
            self.stop(reason);
        }
    }

    /// Builds a deadline and checks the constructor's own sample under the limit.
    pub(super) fn deadline_from_arrival(
        &mut self,
        kind: ClockKind,
        arrival: Stamp,
        duration: Duration,
    ) -> Result<Deadline, DeadlineError> {
        struct Start {
            arrival: Stamp,
        }
        let start = Start { arrival };
        if self.send_limit.is_none() {
            return deadline_after(self.clock, kind, &start.arrival, duration);
        }
        let clock = DeadlineClock {
            clock: self.clock,
            sampled: OnceLock::new(),
        };
        let deadline = deadline_after(&clock, kind, &start.arrival, duration);
        self.check_sample(
            clock
                .sampled
                .into_inner()
                .unwrap_or(Err(ClockError::new(kind))),
        );
        deadline
    }

    /// Checks the role's fixed endpoint, including its port, just before a
    /// lab send or before preparing a server answer.
    pub(super) fn check_lab_send(&mut self, kind: Server, peer: Peer) -> Result<(), SendRefusal> {
        if let Some(limit) = &mut self.send_limit {
            if peer != Peer(limit.endpoint(kind).into()) {
                return Err(SendRefusal::Destination);
            }
            limit
                .check_time(self.clock.sample())
                .map_err(SendRefusal::Cutoff)?;
        }
        Ok(())
    }

    /// With a lab limit, latches the live call's verdict and stops the owner.
    pub(super) fn stop(&mut self, reason: SendCutoff) {
        if let Some(limit) = &self.send_limit {
            if let Some(call) = &mut self.active {
                call.refusal = Some(rpc(NotSentCause::Deadline, call.handed || call.retried));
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

/// Captures the one fresh sample used by the deadline constructor.
struct DeadlineClock<'a> {
    clock: &'a dyn Clock,
    sampled: OnceLock<Result<Stamp, ClockError>>,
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
        let sampled = self.clock.sample();
        let _ = self.sampled.set(sampled);
        sampled
    }

    fn wait(&self, signal: &dyn Watch, deadline: &Deadline, cancel: &dyn Watch) -> Waited {
        self.clock.wait(signal, deadline, cancel)
    }
}
