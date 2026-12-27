// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The direct owner's fixed destinations and boot-clock cutoff.

use core::{
    fmt,
    net::{Ipv4Addr, SocketAddrV4},
};

use ironafs_rx::{NotSentCause, Peer};
use ironafs_time::{BootInstant, ClockError, Stamp};

use super::{Owner, calls::rpc};
use crate::{SendCutoff, SendRefusal, Server};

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
