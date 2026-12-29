// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The connection owner and the order of its state transitions.

use core::{fmt, time::Duration};
use std::{collections::BTreeMap, sync::Arc};

use ironafs_proto::ServerUuid;
use ironafs_rx::{
    AddrFamily, ConnId, NotSentCause, Peer, RpcError, SecurityFailure, SecurityObject, ServiceId,
    acceptor::{Acceptor, BadService, Procedure},
    machine::{CallId, Failure, Input, Local, Machine, Notice, Open, OpenError, Outcome},
};
use ironafs_time::{Clock, Rng, Stamp};

use crate::{Context, Datagram, Policy, Server};

mod calls;
mod kinds;
mod listing;
pub(crate) use listing::crossing::{
    CrossingCheck, CrossingClaim, CrossingDecision, CrossingInput, CrossingOperation,
    CrossingOutcome, check_attributes,
};
pub(crate) use listing::{FileRead, VolumeRead};
mod send_limit;
mod transport;

use calls::Active;
pub use calls::{Call, CallError, PublishError, ResultReply, Ticket};
pub use listing::{
    ListingError, ListingRequest, Located, LocatedError, LocationEvidence, ReadCheck, UncheckedRead,
};
pub use send_limit::{Cutoff, SendLimit};

/// The whole request of procedure 65538 (callbacks.md, 5.1.1).
pub const IDENTITY_QUESTION: [u8; 4] = [0x00, 0x01, 0x00, 0x02];

const CLOSE_BOUND: Duration = Duration::from_millis(50);

/// A fence to apply before returning to the caller.
#[derive(Clone, Copy, Debug)]
pub enum Close<'a> {
    /// Ends one connection.
    Connection(ConnId),
    /// Installs effective policy, or removes it until a good copy is in force.
    Policy(Option<Policy<'a>>),
    /// The callback service can no longer answer.
    ServiceLost,
    /// Ends this run's network work.
    Shutdown,
}

#[derive(Clone, Copy)]
struct Connection<'a> {
    wire: Open,
    kind: Server,
    context: Context<'a>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Admission {
    Closed,
    Open,
    Closing(Option<Stamp>),
}

enum OpenRefusal {
    Rpc(RpcError),
    IdentityExhausted,
}

impl From<RpcError> for OpenRefusal {
    fn from(error: RpcError) -> Self {
        Self::Rpc(error)
    }
}

/// Owner-local state for the optional single-socket readability wait.
#[derive(Default)]
struct ReadWait {
    /// Set after any supported socket wait except `TimedOut` (which already
    /// used its millisecond). Cleared at raw `Io::Accepted` in
    /// `Owner::receive(None)` for a live handed call, or when `clock_wait`
    /// returns cleanly without a clock fault.
    pace_next: bool,
    /// Latched once an opted-in transport returns `WaitRead::Unsupported`, so
    /// later idle polls skip the fresh socket-wait admission sample.
    unsupported: bool,
}

/// Owns the machines and orders every hand-off, verdict and fence.
///
/// The Rx machine reserves up to 4,096 live and retired wire identities
/// until teardown. A long-lived run requires release after the Rx linger interval.
pub struct Owner<'a, D> {
    io: D,
    clock: &'a dyn Clock,
    random: &'a dyn Rng,
    local: Local,
    machine: Machine,
    acceptor: Acceptor<'a>,
    links: BTreeMap<ConnId, Connection<'a>>,
    policy: Option<Policy<'a>>,
    allowed_endpoints: Option<&'a [Peer]>,
    send_limit: Option<SendLimit<'a>>,
    location_connection: Option<ConnId>,
    file_connection: Option<(ConnId, ServerUuid)>,
    admission: Admission,
    closing_permit: Option<Context<'a>>,
    sequence: u64,
    pending_read: Option<u64>,
    deferred_file_retirement: Option<ConnId>,
    kind_records: kinds::KindRecords<'a>,
    count: u64,
    period: u64,
    shutdown: bool,
    service_lost: bool,
    veto: bool,
    identity: Arc<()>,
    margin: Duration,
    budget: usize,
    active: Option<Active<'a>>,
    hints: u64,
    read_wait: ReadWait,
}

impl<'a, D: Datagram> Owner<'a, D> {
    /// Composes a fixed-generation direct owner and its callback service.
    /// The caller provides the exact identity request, and the byte and
    /// hand-off limits for this owner. Pass the hand-off margin and then the
    /// in-flight byte budget in `limits`.
    ///
    /// # Errors
    ///
    /// Refuses a callback descriptor outside the Acceptor's limits or an
    /// identity question other than the first-read question.
    pub fn new(
        io: D,
        clock: &'a dyn Clock,
        random: &'a dyn Rng,
        local: Local,
        policy: Option<Policy<'a>>,
        service: (&'a [Procedure<'a>], &'a [u8; 4]),
        limits: (Duration, usize),
    ) -> Result<Self, BadService> {
        if *service.1 != IDENTITY_QUESTION {
            return Err(BadService);
        }
        Ok(Self {
            io,
            clock,
            random,
            local,
            policy,
            margin: limits.0,
            budget: limits.1,
            machine: Machine::new(),
            acceptor: Acceptor::new(ServiceId(1), service.0)?,
            links: BTreeMap::new(),
            allowed_endpoints: None,
            send_limit: None,
            location_connection: None,
            file_connection: None,
            admission: Admission::Closed,
            closing_permit: None,
            sequence: 0,
            pending_read: None,
            deferred_file_retirement: None,
            kind_records: kinds::KindRecords::default(),
            count: 0,
            period: 0,
            shutdown: false,
            service_lost: false,
            veto: false,
            identity: Arc::new(()),
            active: None,
            hints: 0,
            read_wait: ReadWait::default(),
        })
    }

    /// Whether an active call has been handed to the transport and has not
    /// yet staged an outcome.
    fn is_live_handed_call(&self) -> bool {
        self.active
            .as_ref()
            .is_some_and(|call| call.handed && call.outcome.is_none())
    }

    /// Restricts hand-offs to the given fixed set of normalized endpoints.
    ///
    /// Set this when constructing the owner. An empty set refuses every call.
    #[must_use]
    pub fn with_allowed_endpoints(mut self, endpoints: &'a [Peer]) -> Self {
        self.pending_read = None;
        self.allowed_endpoints = Some(endpoints);
        self
    }

    /// Enables the guarded transport, boot cutoff and wait cap. Install the
    /// limit before opening connections or processing requests.
    #[must_use]
    pub fn with_send_limit(mut self, limit: SendLimit<'a>) -> Self {
        self.pending_read = None;
        self.send_limit = Some(limit);
        self
    }

    fn check_endpoint(&self, peer: Peer) -> Result<(), NotSentCause> {
        if self
            .allowed_endpoints
            .is_none_or(|endpoints| endpoints.contains(&peer))
        {
            Ok(())
        } else {
            Err(NotSentCause::Admission)
        }
    }

    /// Opens under the current policy and registers a fileserver for callbacks.
    ///
    /// # Errors
    ///
    /// Refuses an unavailable policy, unsupported class, unusable time or
    /// endpoint, or exhaustion of the reserved identity table.
    pub fn open(
        &mut self,
        kind: Server,
        peer: Peer,
        service: ServiceId,
        class: &dyn SecurityObject,
    ) -> Result<ConnId, RpcError> {
        self.pending_read = None;
        self.open_link(kind, peer, service, class)
            .map_err(|refusal| match refusal {
                OpenRefusal::Rpc(error) => error,
                OpenRefusal::IdentityExhausted => RpcError::NotSent(NotSentCause::Admission),
            })
    }

    fn open_link(
        &mut self,
        kind: Server,
        peer: Peer,
        service: ServiceId,
        class: &dyn SecurityObject,
    ) -> Result<ConnId, OpenRefusal> {
        let now = self.sample().map_err(RpcError::NotSent)?;
        if let Admission::Closing(entry) = self.admission
            && !closing_within_bound(entry, now)
        {
            let _ = self.acceptor.tick(Some(now));
            let _ = self.acceptor.purge(None);
            self.end_closing(false);
            return Err(RpcError::NotSent(NotSentCause::Closed).into());
        }
        self.step(Input::Tick, Some(now));
        let link = self.open_connection(kind, peer, service, class, now)?;
        let handle = link.wire.handle;
        self.links.insert(handle, link);
        if kind == Server::File && self.admission == Admission::Closed {
            self.admission = Admission::Open;
        }
        Ok(handle)
    }

    fn open_connection(
        &mut self,
        kind: Server,
        peer: Peer,
        service: ServiceId,
        class: &dyn SecurityObject,
        now: Stamp,
    ) -> Result<Connection<'a>, OpenRefusal> {
        self.check(kind, None, false).map_err(RpcError::NotSent)?;
        let null = ironafs_rx::NullClass;
        if class.index() != null.index()
            || class.level() != null.level()
            || class.overhead() != null.overhead()
        {
            return Err(RpcError::NotSent(NotSentCause::Security(SecurityFailure::new())).into());
        }
        let context = self
            .permit()
            .ok_or(RpcError::NotSent(NotSentCause::Closed))?;
        let refused = RpcError::NotSent(NotSentCause::Admission);
        if self.local.0 != AddrFamily::V4 {
            return Err(refused.into());
        }
        let peer = ironafs_rx::packet::normalize_peer(peer)
            .map_err(|_| RpcError::NotSent(NotSentCause::ProtocolViolation))?;
        let handle = ConnId(self.next_id()?);
        let wire = Open {
            handle,
            local: self.local,
            peer,
            service,
            permit: handle.0,
        };
        let mut opened = None;
        let mut outcome = None;
        let random = self.random;
        let mut draw = |bytes: &mut [u8; 8]| random.fill(bytes).is_ok();
        self.machine
            .step(
                Some(now),
                Input::Open(wire, &mut draw),
                &mut |notice| match notice {
                    Notice::Opened(id, verdict) if id == handle => opened = Some(verdict),
                    Notice::Opened(..) => (),
                    Notice::Call(id, result) => outcome = Some((id, result)),
                },
            )
            .map_err(|_| refused)?;
        self.stage(outcome, Some(now));
        match opened {
            Some(Ok(())) => (),
            Some(Err(OpenError::Bound | OpenError::Redraws)) => {
                return Err(OpenRefusal::IdentityExhausted);
            }
            _ => return Err(refused.into()),
        }
        Ok(Connection {
            wire,
            kind,
            context,
        })
    }

    fn next_id(&mut self) -> Result<u64, RpcError> {
        self.sequence = self
            .sequence
            .checked_add(1)
            .ok_or(RpcError::NotSent(NotSentCause::Admission))?;
        Ok(self.sequence)
    }

    fn permit(&self) -> Option<Context<'a>> {
        let chosen = self.policy.and_then(Policy::permit);
        chosen.filter(|context| {
            !matches!(self.admission, Admission::Closing(_))
                || self.closing_permit == Some(*context)
        })
    }

    fn check(
        &self,
        kind: Server,
        facts: Option<Open>,
        requires_open: bool,
    ) -> Result<(), NotSentCause> {
        if self.shutdown
            || self.veto
            || (kind == Server::File
                && (self.service_lost || matches!(self.admission, Admission::Closing(_))))
            || (requires_open && self.admission != Admission::Open)
        {
            return Err(NotSentCause::Closed);
        }
        if let Some(wire) = facts {
            let link = self.links.get(&wire.handle).ok_or(NotSentCause::Closed)?;
            if self.permit() != Some(link.context) || link.wire.permit != wire.permit {
                return Err(NotSentCause::Closed);
            }
            if wire.local != self.local {
                return Err(NotSentCause::Closed);
            }
        }
        Ok(())
    }

    /// Applies a fence, or starts closing admission before returning.
    pub fn close(&mut self, close: Close<'a>) {
        match close {
            Close::Connection(id) => {
                let _ = self.retire(id);
                return;
            }
            Close::Policy(policy) => {
                if self.policy.and_then(Policy::permit) != policy.and_then(Policy::permit) {
                    self.kind_records.clear();
                }
                self.policy = policy;
            }
            Close::ServiceLost => self.service_lost = true,
            Close::Shutdown => self.shutdown = true,
        }
        if self.shutdown || self.service_lost || !self.policy.is_some_and(Policy::permits_any_file)
        {
            self.enter_closing();
        }
        if matches!(self.admission, Admission::Closing(_)) {
            self.closing_permit = self.permit();
        }
        self.retire_closing();
    }

    /// Ends what a closing refuses, then reports an entry that had no sample.
    fn retire_closing(&mut self) {
        self.retire_refused();
        if matches!(self.admission, Admission::Closing(None)) {
            self.fault();
        }
    }

    fn enter_closing(&mut self) {
        if self.admission == Admission::Open {
            self.closing_permit = self.permit();
            let entry = self.sample_clock().ok();
            self.admission = Admission::Closing(entry);
            if entry.is_none() {
                self.veto = true;
            }
            if let Some(period) = self.period.checked_add(1) {
                self.period = period;
            } else {
                self.veto = true;
            }
            if entry.is_some() {
                // The refusals hold from here. A reply out of time still
                // expires before the closing refuses it.
                let _ = self.acceptor.tick(entry);
                self.step_machine(Input::Tick, entry);
            }
        }
    }

    fn retire_refused(&mut self) {
        loop {
            let refused = self
                .links
                .values()
                .find(|link| self.check(link.kind, Some(link.wire), false).is_err());
            let Some(link) = refused else { break };
            let _ = self.retire(link.wire.handle);
        }
    }

    fn retire(&mut self, id: ConnId) -> Result<(), NotSentCause> {
        if self.location_connection == Some(id) {
            self.location_connection = None;
        }
        if self
            .file_connection
            .is_some_and(|(connection, _)| connection == id)
        {
            self.file_connection = None;
        }
        if self.links.remove(&id).is_some() {
            let now = self.sample_clock().ok();
            self.refuse_ready(id, now);
            self.step(Input::Close(id), now);
            if now.is_none() {
                self.fault();
                return Err(NotSentCause::ClockFailed);
            }
        }
        Ok(())
    }

    /// Refuses the ready reply of an ended connection, unless its own time is
    /// up at this sample.
    fn refuse_ready(&mut self, id: ConnId, now: Option<Stamp>) {
        let ready = |acceptor: &Acceptor<'_>| {
            acceptor
                .ready()
                .filter(|ready| ready.sponsor.connection == id)
        };
        if ready(&self.acceptor).is_some() && now.is_some() {
            let _ = self.acceptor.tick(now);
        }
        if let Some(ready) = ready(&self.acceptor) {
            let _ = self.acceptor.refuse(ready.id);
        }
    }

    /// Finishes an admission closing without a transport wait.
    pub fn finish_close(&mut self) {
        let Admission::Closing(entry) = self.admission else {
            return;
        };
        self.retire_refused();
        let purged = self.acceptor.purge(None).is_ok();
        let finish = self.sample_clock().ok();
        if finish.is_some() {
            let _ = self.acceptor.tick(finish);
        }
        let clean = purged && finish.is_some_and(|now| closing_within_bound(entry, now));
        self.end_closing(clean);
        if clean {
            self.step_machine(Input::Tick, finish);
        } else if finish.is_none() {
            self.fault();
        }
    }

    fn end_closing(&mut self, clean: bool) {
        if !clean {
            self.veto = true;
            self.retire_refused();
        }
        self.admission = Admission::Closed;
    }

    /// A direct mount cannot continue across a policy or admission refusal.
    pub(crate) fn mount_refused(&self) -> bool {
        self.permit().is_none() || self.check(Server::File, None, false).is_err()
    }

    pub(crate) fn mount_ingress(
        &mut self,
        request: ironafs_vfs::RequestId,
        cancel: ironafs_time::WatchRef,
        length: Duration,
    ) -> Result<(ironafs_vfs::Ingress, ironafs_time::Deadline), NotSentCause> {
        let ingress = ironafs_vfs::Ingress {
            request,
            arrival: self.sample()?,
            cancel,
        };
        let length = self.send_limit.as_ref().map_or(length, |limit| {
            length.min(
                limit
                    .mark
                    .checked_duration_since(ingress.arrival.boot)
                    .unwrap_or_default(),
            )
        });
        let deadline = self
            .deadline_from_arrival(ironafs_time::ClockKind::Boot, ingress.arrival, length)
            .map_err(|_| {
                if self.send_limit.is_some() {
                    self.stop(crate::SendCutoff::Clock);
                }
                NotSentCause::ClockFailed
            })?;
        Ok((ingress, deadline))
    }

    fn sample(&mut self) -> Result<Stamp, NotSentCause> {
        self.sample_clock().map_err(|_| {
            self.fault();
            NotSentCause::ClockFailed
        })
    }

    /// Samples without applying the ordinary owner clock-fault machinery.
    fn sample_clock(&mut self) -> Result<Stamp, ironafs_time::ClockError> {
        let now = self.clock.sample();
        self.check_sample(now);
        now
    }

    /// Samples the clock for both roles, the outgoing machine first.
    fn observe(&mut self) -> Result<Stamp, NotSentCause> {
        let now = self.sample()?;
        self.step(Input::Tick, Some(now));
        Ok(now)
    }

    fn fault(&mut self) {
        if self.send_limit.is_some() {
            self.stop(crate::SendCutoff::Clock);
        }
        if let Some(call) = &mut self.active
            && matches!(
                call.outcome,
                Some(Outcome::Completed(_) | Outcome::Aborted(..))
            )
        {
            call.refusal
                .get_or_insert_with(|| calls::rpc(NotSentCause::ClockFailed, true));
        }
        self.step(Input::ClockFault, None);
        let _ = self.acceptor.tick(None);
    }

    fn step(&mut self, input: Input<'_>, now: Option<Stamp>) {
        self.step_machine(input, now);
        if now.is_some() {
            let _ = self.acceptor.tick(now);
        }
    }

    fn step_machine(&mut self, input: Input<'_>, now: Option<Stamp>) {
        let mut outcome = None;
        if self
            .machine
            .step(now, input, &mut |notice| {
                if let Notice::Call(id, result) = notice {
                    outcome = Some((id, result));
                }
            })
            .is_ok()
        {
            self.stage(outcome, now);
        }
    }

    /// Records the active call's end, reported by a step at `now`. A refusal
    /// that already covers its connection outranks any other failure, and a
    /// fired cancel outranks the clock, the deadline and silence.
    fn stage(&mut self, outcome: Option<(CallId, Outcome)>, now: Option<Stamp>) {
        let Some((id, mut result)) = outcome else {
            return;
        };
        let live = self.active.as_ref().filter(|call| call.outcome.is_none());
        let Some((kind, wire, cancelled)) = live
            .filter(|call| call.id == id)
            .map(|call| (call.link.kind, call.link.wire, call.cancel.is_set()))
        else {
            return;
        };
        if let Outcome::Failed(failure, sent) = result {
            if self.check(kind, Some(wire), false).is_err() {
                self.refuse_ready(wire.handle, now);
                result = Outcome::Failed(Failure::Fenced, sent);
            } else if cancelled
                && matches!(failure, Failure::DeadlineExceeded { .. } | Failure::Timeout)
            {
                result = Outcome::Failed(Failure::Cancelled, sent);
            }
        }
        if let Some((link, failure)) = self.kind_transport_failure(id, &result) {
            self.defer_kind_failure(link, failure, now);
        }
        let _ = self.acceptor.sponsor_ended(wire.handle, id, false);
        if let Some(call) = &mut self.active {
            call.outcome = Some(result);
        }
    }

    /// Run-wide count of reads that can invalidate fileserver tickets.
    #[must_use]
    pub const fn suspect_count(&self) -> u64 {
        self.count
    }

    /// Count of hard transport results across send and receive.
    #[must_use]
    pub const fn socket_hints(&self) -> u64 {
        self.hints
    }

    /// Outgoing packet accounting for this run.
    #[must_use]
    pub fn outgoing_counts(&self) -> &ironafs_rx::machine::Counts {
        self.machine.counts()
    }

    /// Callback accounting for this run.
    #[must_use]
    pub fn incoming_counts(&self) -> &ironafs_rx::machine::Counts {
        self.acceptor.counts()
    }

    /// Local refusals of otherwise ready incoming replies.
    #[must_use]
    pub const fn acceptor_reply_refused(&self) -> u64 {
        self.acceptor.acceptor_reply_refused()
    }
}

fn closing_within_bound(entry: Option<Stamp>, now: Stamp) -> bool {
    entry.is_some_and(|entry| {
        entry.doubt == now.doubt
            && now
                .awake
                .checked_duration_since(entry.awake)
                .is_some_and(|elapsed| elapsed <= CLOSE_BOUND)
    })
}

impl<D> fmt::Debug for Owner<'_, D> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Owner").finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests;
#[cfg(test)]
pub(crate) use tests::{Site, exhaust_suspect_count};
