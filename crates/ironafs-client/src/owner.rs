// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The connection owner and the order of its state transitions.

use core::{
    fmt,
    net::{SocketAddr, SocketAddrV4},
    time::Duration,
};
use std::sync::Arc;

use ironafs_budget::{Account, Allocation, ReserveError, SortedMap};

use ironafs_proto::ServerUuid;
use ironafs_rx::{
    AddrFamily, ConnId, NotSentCause, Peer, RpcError, SecurityFailure, SecurityObject, ServiceId,
    acceptor::{Acceptor, BadService, Procedure},
    machine::{
        CallId, Failure, IDENTITIES, Input, Local, Machine, Notice, Open, OpenError, Outcome,
    },
};
use ironafs_time::{Clock, Rng, Stamp};

use crate::{Context, Datagram, Policy, Server};

mod callbacks;
mod calls;
mod idle;
mod idle_wait;
mod kinds;
pub(crate) use kinds::PageEvidence;
mod listing;
#[cfg(test)]
pub(crate) mod promise;
pub(crate) use listing::crossing::{
    CrossingCheck, CrossingClaim, CrossingDecision, CrossingInput, CrossingOperation,
    CrossingOutcome, check_attributes,
};
#[cfg(test)]
pub(crate) use listing::{DirectoryEvent, during_directory_decodes, prepared};
pub(crate) use listing::{FileRead, VolumeRead};
mod send_limit;
mod transport;

use callbacks::Callbacks;
use calls::Active;
pub use calls::{Call, CallError, PublishError, ResultReply, Ticket};
use idle::Idle;
pub use idle::OwnerStop;
pub use idle_wait::{IdleStep, IdleWaitFailure};
pub use listing::{
    ListingError, ListingRequest, Located, LocatedError, LocationEvidence, ReadCheck, UncheckedRead,
};
pub use send_limit::{Cutoff, SendLimit};

const SECOND: Duration = Duration::from_secs(1);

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
    Allocation,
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
#[expect(
    clippy::struct_excessive_bools,
    reason = "rule 11: initial setup eligibility is independent of the service and veto flags"
)]
pub struct Owner<'a, D> {
    io: D,
    clock: &'a dyn Clock,
    random: &'a dyn Rng,
    local: Local,
    machine: Machine<'a>,
    acceptor: Callbacks<'a>,
    idle: Option<Idle>,
    links: SortedMap<ConnId, Connection<'a>>,
    policy: Option<Policy<'a>>,
    allowed_endpoints: Option<&'a [Peer]>,
    send_limit: Option<SendLimit<'a>>,
    account: Option<&'a Account>,
    trial: Option<listing::crossing::Trial<'a>>,
    route_identity: Option<listing::RouteIdentity<'a>>,
    location_connection: Option<ConnId>,
    file_connection: Option<(ConnId, ServerUuid)>,
    admission: Admission,
    closing_permit: Option<Context<'a>>,
    sequence: u64,
    used: bool,
    #[cfg(test)]
    link_limit: usize,
    pending_read: Option<u64>,
    #[cfg(test)]
    model_promises: Option<promise::Script>,
    deferred_file_retirement: Option<ConnId>,
    deferred_after_unbind: bool,
    kind_records: kinds::KindRecords<'a>,
    count: u64,
    period: u64,
    network: u64,
    shutdown: bool,
    service_lost: bool,
    veto: bool,
    identity: Arc<()>,
    margin: Duration,
    budget: usize,
    active: Option<Active<'a>>,
    hints: u64,
    read_wait: ReadWait,
    // Returned after the kind records are freed.
    kind_charge: Option<Allocation<'a>>,
}

impl<'a, D: Datagram> Owner<'a, D> {
    /// Composes a fixed-generation direct owner and its callback service.
    /// Pass the hand-off margin and then the in-flight byte budget in `limits`.
    ///
    /// # Errors
    ///
    /// Refuses a callback descriptor outside the Acceptor's limits.
    pub fn new(
        io: D,
        clock: &'a dyn Clock,
        random: &'a dyn Rng,
        local: Local,
        policy: Option<Policy<'a>>,
        procedures: &'a [Procedure<'a>],
        limits: (Duration, usize),
    ) -> Result<Self, BadService> {
        Ok(Self {
            io,
            clock,
            random,
            local,
            policy,
            margin: limits.0,
            budget: limits.1,
            machine: Machine::new(),
            acceptor: Callbacks::Sponsored(Acceptor::new(ServiceId(1), procedures)?, procedures),
            idle: None,
            links: SortedMap::new(),
            allowed_endpoints: None,
            send_limit: None,
            account: None,
            trial: None,
            route_identity: None,
            location_connection: None,
            file_connection: None,
            admission: Admission::Closed,
            closing_permit: None,
            sequence: 0,
            used: false,
            #[cfg(test)]
            link_limit: IDENTITIES,
            pending_read: None,
            #[cfg(test)]
            model_promises: None,
            deferred_file_retirement: None,
            deferred_after_unbind: false,
            kind_records: kinds::KindRecords::default(),
            count: 0,
            period: 0,
            network: 0,
            shutdown: false,
            service_lost: false,
            veto: false,
            identity: Arc::new(()),
            active: None,
            hints: 0,
            read_wait: ReadWait::default(),
            kind_charge: None,
        })
    }

    /// Funds all network-owner safety storage before the first open or call.
    /// Choose the callback binding before preparing storage.
    ///
    /// A funded owner cannot outlive its account.
    ///
    /// ```compile_fail,E0515
    /// use ironafs_budget::Account;
    /// use ironafs_client::{Datagram, Owner};
    ///
    /// fn escape<'a, D: Datagram>(owner: Owner<'a, D>) -> Owner<'a, D> {
    ///     let account = Account::new(2_000_000);
    ///     owner.with_safety(&account).unwrap()
    /// }
    /// ```
    ///
    /// # Errors
    ///
    /// Refuses an already used owner or one whose safety storage cannot be funded.
    pub fn with_safety<'account>(
        self,
        account: &'account Account,
    ) -> Result<Owner<'account, D>, ReserveError>
    where
        'a: 'account,
    {
        let mut owner: Owner<'account, D> = self;
        if owner.used
            || owner.sequence != 0
            || owner.count != 0
            || owner.shutdown
            || owner.service_lost
            || owner.veto
            || owner.stopped().is_some()
            || owner.kind_charge.is_some()
        {
            return Err(ReserveError::Busy);
        }
        owner.machine = owner.machine.with_safety(account)?;
        let records = kinds::KindRecords::fixed(account)?;
        owner.acceptor = match owner.acceptor {
            Callbacks::Sponsored(rx, procedures) => {
                Callbacks::Sponsored(rx.with_safety(account)?, procedures)
            }
            Callbacks::Idle(rx) => Callbacks::Idle(rx.with_safety(account)?),
        };
        owner.kind_records = records.0;
        owner.kind_charge = Some(records.1);
        owner.account = Some(account);
        Ok(owner)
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
        let used = self.used;
        if self.idle.is_some() && self.sample_clock().is_ok() {
            self.used = used;
        }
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
    /// endpoint, unavailable storage, or exhaustion of the reserved identity table.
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
                OpenRefusal::IdentityExhausted | OpenRefusal::Allocation => {
                    RpcError::NotSent(NotSentCause::Admission)
                }
            })
    }

    fn open_link(
        &mut self,
        kind: Server,
        peer: Peer,
        service: ServiceId,
        class: &dyn SecurityObject,
    ) -> Result<ConnId, OpenRefusal> {
        let now = self.sample_for_tick().map_err(RpcError::NotSent)?;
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
        // Rx records identity exhaustion even when link storage cannot grow.
        if !self.machine.identities_spent() {
            let limit = IDENTITIES;
            #[cfg(test)]
            let limit = limit.min(self.link_limit);
            self.links
                .reserve_bounded(limit)
                .map_err(|_| OpenRefusal::Allocation)?;
        }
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
            Some(Err(OpenError::Allocation)) => return Err(OpenRefusal::Allocation),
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
            || self.stopped().is_some()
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
        self.used = true;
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
                if self
                    .trial
                    .as_ref()
                    .is_some_and(|trial| self.permit() != Some(trial.context))
                {
                    self.latch(OwnerStop::OwnerRefusal);
                    self.enter_closing();
                }
            }
            Close::ServiceLost => self.service_lost = true,
            Close::Shutdown => self.shutdown = true,
        }
        if self.shutdown {
            self.latch(self.stopped().unwrap_or(OwnerStop::Shutdown));
        } else if self.service_lost || self.permit().is_none() {
            self.latch(self.stopped().unwrap_or(OwnerStop::OwnerRefusal));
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
        if self.deferred_after_unbind {
            self.settle_crossing();
        }
        self.retire_refused();
        if matches!(self.admission, Admission::Closing(None)) && !self.terminal() {
            self.fault_at(None);
        }
    }

    fn enter_closing(&mut self) {
        self.close_routes();
        if self.admission == Admission::Open {
            self.closing_permit = self.permit();
            let entry = self.closing_sample();
            self.idle_change();
            self.admission = Admission::Closing(entry);
            if entry.is_none() {
                self.veto = true;
            }
            if let Some(period) = self.period.checked_add(1) {
                self.period = period;
            } else {
                self.latch(OwnerStop::PeriodExhausted);
                self.veto = true;
            }
            if entry.is_some() && !self.terminal() {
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

    fn clear_deferred_retirement(&mut self, id: ConnId) {
        if self.deferred_file_retirement == Some(id) {
            (self.deferred_file_retirement, self.deferred_after_unbind) = (None, false);
        }
    }

    fn retire(&mut self, id: ConnId) -> Result<(), NotSentCause> {
        self.clear_deferred_retirement(id);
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
            self.retire_route(id);
            let already_terminal = self.terminal();
            let now = self.closing_sample();
            self.refuse_ready(id, now);
            self.step(Input::Close(id), now);
            if already_terminal {
                return Err(NotSentCause::Closed);
            }
            if now.is_none() {
                if !self.terminal() {
                    self.fault_at(None);
                }
                return Err(NotSentCause::ClockFailed);
            }
        }
        Ok(())
    }

    /// Refuses the ready reply of an ended connection, unless its own time is
    /// up at this sample.
    fn refuse_ready(&mut self, id: ConnId, now: Option<Stamp>) {
        match &mut self.acceptor {
            Callbacks::Idle(rx) => {
                let _ = rx.connection_retired(id);
                if let Some(idle) = &mut self.idle
                    && idle.link.is_some_and(|link| link.key.connection == id)
                {
                    idle.link = None;
                }
            }
            Callbacks::Sponsored(rx, _) => {
                let ready = |acceptor: &Acceptor<'_>| {
                    acceptor
                        .ready()
                        .filter(|ready| ready.sponsor.connection == id)
                };
                if ready(rx).is_some() && now.is_some() {
                    let _ = rx.tick(now);
                }
                if let Some(ready) = ready(rx) {
                    let _ = rx.refuse(ready.id);
                }
            }
        }
    }

    fn closing_sample(&mut self) -> Option<Stamp> {
        if self.terminal() {
            return None;
        }
        let now = self.sample_clock().ok();
        if now.is_none() && self.idle.is_some() {
            self.fault_at(None);
        }
        now
    }

    /// Finishes an admission closing without a transport wait.
    pub fn finish_close(&mut self) {
        let Admission::Closing(entry) = self.admission else {
            return;
        };
        self.retire_refused();
        let purged = self.acceptor.purge(None).is_ok();
        let finish = self.closing_sample();
        if finish.is_some() {
            let _ = self.acceptor.tick(finish);
        }
        let clean = purged && finish.is_some_and(|now| closing_within_bound(entry, now));
        self.end_closing(clean);
        if clean {
            self.step_machine(Input::Tick, finish);
        } else if finish.is_none() && !self.terminal() {
            self.fault_at(None);
        }
    }

    fn end_closing(&mut self, clean: bool) {
        if !clean {
            self.latch(OwnerStop::OwnerRefusal);
            self.veto = true;
            self.retire_refused();
        }
        self.admission = Admission::Closed;
    }

    /// Closes admission and purges queued work before the binding drops its
    /// transport. The binding still owns the final device write.
    pub(crate) fn close_mount_transport(&mut self, close_transport: impl FnOnce(&mut D)) {
        self.close(Close::Shutdown);
        self.finish_close();
        close_transport(&mut self.io);
    }

    /// Checks only time for an owed stop error. The ordinary claim rejects
    /// closed admission, so shutdown uses the closing sample.
    pub(crate) fn check_stopping_deadline(
        &mut self,
        deadline: Option<ironafs_time::Deadline>,
    ) -> Result<(), NotSentCause> {
        let now = self.closing_sample().ok_or(NotSentCause::ClockFailed)?;
        let deadline = deadline.ok_or(NotSentCause::Deadline)?;
        calls::check_time(deadline, now, Duration::ZERO)
    }

    /// Whether shutdown finished without a lasting veto or terminal stop.
    /// The binding must also drop the owner to release the transport.
    #[must_use]
    pub fn closing_clean(&self) -> bool {
        self.shutdown
            && self.admission == Admission::Closed
            && self.links.is_empty()
            && !self.veto
            && !self.terminal()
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
    ) -> Result<(ironafs_vfs::Ingress, Option<ironafs_time::Deadline>), NotSentCause> {
        self.settle_combined_idle();
        let ingress = ironafs_vfs::Ingress {
            request,
            arrival: self.sample_running_clock()?,
            cancel,
        };
        self.finish_ingress_sample(ingress.arrival)?;
        let length = self.send_limit.as_ref().map_or(length, |limit| {
            length.min(
                limit
                    .mark
                    .checked_duration_since(ingress.arrival.boot)
                    .unwrap_or_default(),
            )
        });
        let (deadline, stamp) =
            self.sample_deadline(ironafs_time::ClockKind::Boot, ingress.arrival, length)?;
        self.finish_ingress_sample(stamp)?;
        Ok((ingress, deadline))
    }

    /// Latches an ordinary stop without losing the sample or the owed deadline.
    fn finish_ingress_sample(&mut self, stamp: Stamp) -> Result<(), NotSentCause> {
        match self.finish_deadline_sample(stamp) {
            Err(cause) if self.terminal() => Err(cause),
            _ => Ok(()),
        }
    }

    fn sample(&mut self) -> Result<Stamp, NotSentCause> {
        let now = self.sample_for_tick()?;
        let _ = self.acceptor.tick_doubt(now);
        Ok(now)
    }

    /// Samples before a caller's stamped Rx step, which applies doubt itself.
    fn sample_for_tick(&mut self) -> Result<Stamp, NotSentCause> {
        let now = self.sample_running_clock()?;
        if self.stop_work() {
            return Err(NotSentCause::Closed);
        }
        Ok(now)
    }

    /// A latched idle-service stop prevents sampling for another arrival.
    /// Callers decide separately whether a new sample permits more work.
    fn sample_running_clock(&mut self) -> Result<Stamp, NotSentCause> {
        if self.idle.as_ref().is_some_and(|idle| idle.cause.is_some()) {
            return Err(NotSentCause::Closed);
        }
        self.sample_clock_for_bracket().map_err(|_| {
            self.fault_at(None);
            NotSentCause::ClockFailed
        })
    }

    /// Accounts the sample without ticking either role. Outgoing send
    /// brackets resolve the action before ticking their samples in order.
    fn sample_clock_for_bracket(&mut self) -> Result<Stamp, ironafs_time::ClockError> {
        let now = self.clock.sample();
        self.check_clock_sample(now);
        now
    }

    /// Samples without reporting a clock fault and applies new boot doubt
    /// at this boundary. No outgoing bracket or reply is outstanding.
    fn sample_clock(&mut self) -> Result<Stamp, ironafs_time::ClockError> {
        let now = self.sample_clock_for_bracket()?;
        let _ = self.acceptor.tick_doubt(now);
        Ok(now)
    }

    fn check_clock_sample(&mut self, now: Result<Stamp, ironafs_time::ClockError>) {
        self.check_sample(now);
        if let Ok(stamp) = now {
            self.account_time(stamp.boot, stamp.doubt, stamp.episodes);
        }
    }

    /// Samples the clock and then runs due work for both Rx roles.
    fn observe(&mut self) -> Result<Stamp, NotSentCause> {
        let now = self.sample_for_tick()?;
        self.cancel_route(now);
        self.step(Input::Tick, Some(now));
        Ok(now)
    }

    fn fault_at(&mut self, observed: Option<Stamp>) {
        if self.record_clock_fault() {
            self.deliver_clock_fault(observed);
        }
    }

    /// Stops idle service and accounts the fault before discarding work.
    fn record_clock_fault(&mut self) -> bool {
        if self.send_limit.is_some() {
            self.stop(crate::SendCutoff::Clock);
        }
        if let Some(idle) = &mut self.idle {
            if idle.clock_faulted {
                return false;
            }
            idle.clock_faulted = true;
            self.latch(OwnerStop::ClockFailed);
            self.advance_count();
        }
        true
    }

    /// Delivers a fault after any prepared action has been resolved.
    /// Only the incoming role uses an observed stamp to start recovery.
    fn deliver_clock_fault(&mut self, observed: Option<Stamp>) {
        if let Some(call) = &mut self.active
            && matches!(
                call.outcome,
                Some(Outcome::Completed(_) | Outcome::Aborted(..))
            )
        {
            call.record_refusal(calls::rpc(NotSentCause::ClockFailed, true), false);
        }
        self.step_machine(Input::ClockFault, None);
        let _ = self.acceptor.clock_fault(observed);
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
        if let Some((link, failure)) = self.kind_transport_failure(id, &result, now) {
            self.defer_kind_failure(link, failure, now);
        }
        if let Callbacks::Sponsored(rx, _) = &mut self.acceptor {
            let _ = rx.sponsor_ended(wire.handle, id, false);
        } else if matches!(result, Outcome::Failed(..))
            && self.active.as_ref().is_some_and(|call| call.handed)
        {
            // A handed failure ends eligibility now, before the send drain.
            // Settlement decides when the outgoing link itself is released.
            self.refuse_ready(wire.handle, now);
        }
        if let Some(call) = &mut self.active {
            call.outcome = Some(result);
        }
    }

    /// Run-wide count of events that can invalidate fileserver tickets.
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

fn ipv4_peer(peer: Peer) -> Option<SocketAddrV4> {
    match peer.0 {
        SocketAddr::V4(address) => Some(address),
        SocketAddr::V6(_) => None,
    }
}

/// Packs the full IPv4 address and port of a direct connection.
fn peer_identity(address: SocketAddrV4) -> u64 {
    (u64::from(address.ip().to_bits()) << u16::BITS) | u64::from(address.port())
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
pub(crate) use tests::{Site, Socket, StopOnRepeat, exhaust_suspect_count};
#[cfg(test)]
pub(crate) use transport::tests::send_limit::stopped;
