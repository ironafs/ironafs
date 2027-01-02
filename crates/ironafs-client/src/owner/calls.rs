// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Admission, call verdicts and request-local use of fileserver replies.

use core::{fmt, net::SocketAddrV4, time::Duration};

use ironafs_proto::{Procedure, VolumeId};
use ironafs_rx::{
    ConnId, NoReplyCause, NotSentCause, Peer, Reply, RpcError, ServiceId,
    machine::{
        CallId, Failure, Input, Local, Open, Outcome, READ_BATCH, ResendState, Start,
        deadline_failure, remaining,
    },
    packet::{NUMBER_MAX, PAYLOAD_MAX},
};
use ironafs_time::{
    AwakeInstant, BootInstant, ClockKind, Deadline, Stamp, Waited, Watch, WatchRef,
};

use super::{Connection, Owner, ipv4_peer, kinds::KindHandOff, peer_identity};
use crate::{Context, Datagram, Io, Server, WaitRead};

pub(super) const DRAIN_LIMIT: usize = 1_024;
const SOCKET_WAIT_MARGIN: Duration = Duration::from_millis(10);

#[cfg(test)]
pub(super) mod tests;

/// An encoded read and its request-local bounds.
pub struct Call<'a> {
    /// Connection to use.
    pub connection: ConnId,
    /// Required kind of its server.
    pub server: Server,
    /// Encoded request including the opcode.
    pub bytes: &'a [u8],
    /// Request payload cap.
    pub request_cap: usize,
    /// Reply payload cap.
    pub reply_cap: usize,
    /// Original request deadline.
    pub deadline: Deadline,
    /// Caller cancellation, observed directly by the owner.
    pub cancel: WatchRef,
    /// Earlier result on which this read's plan depends.
    pub planning: Option<&'a Ticket>,
}

/// The direct owner qualifies only IPv4 links. Keep the same wire
/// identities in the crossing proof in their IPv4-sized representation.
#[derive(Clone, Copy, PartialEq, Eq)]
struct TicketLink {
    handle: ConnId,
    local: Local,
    peer: SocketAddrV4,
    service: ServiceId,
    permit: u64,
}

impl TicketLink {
    fn new(wire: Open) -> Option<Self> {
        Some(Self {
            handle: wire.handle,
            local: wire.local,
            peer: ipv4_peer(wire.peer)?,
            service: wire.service,
            permit: wire.permit,
        })
    }

    fn open(self) -> Open {
        Open {
            handle: self.handle,
            local: self.local,
            peer: Peer(self.peer.into()),
            service: self.service,
            permit: self.permit,
        }
    }
}

/// A fenced proof of when a result was fetched.
#[derive(Clone)]
pub struct Ticket {
    owner: std::sync::Arc<()>,
    wire: TicketLink,
    pub(super) server: Server,
    pub(super) volume: Option<VolumeId>,
    resolved: Option<SocketAddrV4>,
    pub(super) call: CallId,
    pub(super) planned_from: Option<CallId>,
    // File publication fence or the original location hand-off fence.
    fileserver_fence: Option<(u64, u64)>,
    first_send: Option<(Stamp, u64)>,
    #[cfg(test)]
    pub(super) accepted_first_send: bool,
    pub(super) deadline: Deadline,
}

impl Ticket {
    pub(super) fn location_call(&self, owner: u64) -> Option<ironafs_cache::routes::LocationCall> {
        let (stamp, network) = self.first_send?;
        Some(ironafs_cache::routes::LocationCall {
            first_sent: Some(stamp),
            network,
            ticket: self.identity_for(owner),
        })
    }

    fn identity_for(&self, owner: u64) -> ironafs_cache::proof::TicketIdentity {
        use ironafs_cache::proof::{LinkIdentity, TicketIdentity};
        TicketIdentity {
            owner,
            endpoint: self.wire.local.1.0,
            link: LinkIdentity {
                connection: self.wire.handle.0,
                permit: self.wire.permit,
                peer: peer_identity(self.wire.peer),
            },
            call: self.call.0,
        }
    }

    pub(super) fn record_first_send(&mut self, stamp: Stamp, network: u64) {
        self.first_send = Some((stamp, network));
    }

    pub(super) fn record_location_fence(&mut self, fence: ironafs_cache::proof::Fence) {
        self.fileserver_fence = Some((fence.count, fence.period));
    }

    pub(super) fn observation(
        &self,
        at: &ironafs_cache::routes::LiveRoute,
    ) -> Option<ironafs_cache::proof::Observation> {
        use ironafs_cache::proof::Observation;

        let (first, network) = self.first_send?;
        let link = match self.server {
            Server::File => at.file?.link,
            Server::Location => at.location?,
        };
        let (count, period) = self.fileserver_fence?;
        let ticket = self.identity_for(at.owner);
        (at.sample.is_some_and(|now| {
            first.doubt == now.doubt && first.boot <= now.boot && first.awake <= now.awake
        }) && network == at.network
            && ticket.link == link.identity
            && ticket.endpoint == at.endpoint)
            .then_some(Observation {
                first_sent: first.boot,
                fence: ironafs_cache::proof::Fence { count, period },
                ticket,
                permit_end: link.expires,
            })
    }

    pub(super) fn file_fence(&self) -> Option<ironafs_cache::proof::Fence> {
        if self.server != Server::File {
            return None;
        }
        let (count, period) = self.fileserver_fence?;
        Some(ironafs_cache::proof::Fence { count, period })
    }

    pub(super) const fn connection(&self) -> ConnId {
        self.wire.handle
    }

    pub(super) fn peer(&self) -> Peer {
        Peer(self.wire.peer.into())
    }

    pub(super) fn record_resolution(&mut self, peer: Option<Peer>) -> Result<(), NotSentCause> {
        self.resolved = peer
            .map(|peer| ipv4_peer(peer).ok_or(NotSentCause::Admission))
            .transpose()?;
        Ok(())
    }

    pub(super) fn resolved(&self) -> Option<Peer> {
        self.resolved.map(|peer| Peer(peer.into()))
    }

    pub(super) fn same_send(&self, other: &Self) -> bool {
        self.first_send == other.first_send
    }

    pub(super) fn binds(&self, other: &Self) -> bool {
        self.call == other.call
            && self.planned_from == other.planned_from
            && self.wire == other.wire
            && self.server == other.server
            && self.deadline == other.deadline
            && self.volume == other.volume
            && self.resolved == other.resolved
            && self.fileserver_fence == other.fileserver_fence
            && std::sync::Arc::ptr_eq(&self.owner, &other.owner)
    }

    /// The ticket's deadline and margin, for [`check_times`].
    pub(super) const fn time(&self) -> (Deadline, Duration) {
        (self.deadline, Duration::ZERO)
    }
}

/// A complete reply and its hand-off ticket.
pub struct ResultReply {
    /// Complete RPC payload and transport evidence.
    pub reply: Reply,
    /// Fence under which the result was accepted.
    pub ticket: Option<Ticket>,
}

pub(super) struct ListingReply {
    pub(super) reply: Reply,
    pub(super) ticket: Option<Ticket>,
    pub(super) comparison_refusal: Option<CallError>,
}

impl ListingReply {
    fn into_result(self) -> ResultReply {
        ResultReply {
            reply: self.reply,
            ticket: self.ticket,
        }
    }
}

/// Why an encoded read did not produce a usable reply.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CallError {
    /// The transport verdict.
    Rpc(RpcError),
    /// A suspect read crossed the fileserver result or its plan.
    Stale,
}

/// Why a request could not deliver its checked value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PublishError {
    /// A fence, cancellation, clock fault or deadline intervened.
    Refused(NotSentCause),
    /// The tickets do not prove current results for this request.
    Stale,
    /// The operation could not show its current private grant.
    Rights,
}

/// The last result needed to decide the answer being published.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum PublicationEnd {
    Data,
    Status,
}

#[derive(Clone, Copy)]
pub(super) enum ListingFence<'a> {
    Legacy(&'a [Ticket]),
    Checked(&'a [Ticket]),
    /// The binding root and single-name trial statuses can repeat behind the prefix fence.
    RetryChecked(&'a [Ticket]),
}

impl<'a> ListingFence<'a> {
    pub(super) fn earlier(self) -> &'a [Ticket] {
        match self {
            Self::Legacy(tickets) | Self::Checked(tickets) | Self::RetryChecked(tickets) => tickets,
        }
    }
}

pub(super) struct Active<'a> {
    pub(super) link: Connection<'a>,
    pub(super) id: CallId,
    bytes: Vec<u8>,
    resend: bool,
    request_cap: usize,
    reply_cap: usize,
    pub(super) deadline: Deadline,
    pub(super) cancel: WatchRef,
    pub(super) planning: Option<Ticket>,
    pub(super) ticket: Option<Ticket>,
    pub(super) accepted: Option<ironafs_time::AwakeInstant>,
    pub(super) handed: bool,
    pub(super) retried: bool,
    pub(super) outcome: Option<Outcome>,
    refusal: Option<CallError>,
    pub(super) kind_hand_off: Option<KindHandOff>,
}

impl Active<'_> {
    /// Only the outcome of this attempt counts, even after a crossed reply.
    pub(super) fn must_retire(&self, outcome: &Outcome, bad_reply: bool) -> bool {
        bad_reply || self.handed && matches!(outcome, Outcome::Failed(..))
    }

    pub(super) fn refusal(&self) -> Option<&CallError> {
        self.refusal.as_ref()
    }

    /// Preserves a final failure, whether recorded as a refusal or an outcome.
    /// A process cutoff can supersede either.
    pub(super) fn record_refusal(&mut self, error: CallError, cutoff: bool) {
        if cutoff || self.refusal.is_none() && !matches!(self.outcome, Some(Outcome::Failed(..))) {
            self.refusal = Some(error);
        }
    }

    pub(super) fn failure(&self, failure: Failure, sent: bool) -> CallError {
        self.refusal
            .clone()
            .unwrap_or_else(|| CallError::Rpc(failed(failure, sent || self.handed || self.retried)))
    }
}

impl<'a, D: Datagram> Owner<'a, D> {
    /// Queues one read without sending a datagram.
    ///
    /// # Errors
    ///
    /// Refuses a closed connection, wrong server kind or exhausted admission.
    pub fn begin(&mut self, call: Call<'_>) -> Result<(), RpcError> {
        if self.send_limit.is_some() {
            self.pending_read = None;
            self.finish_close();
            self.drain(&[], call.cancel.as_ref(), Some(call.deadline))
                .map_err(|error| match error {
                    PublishError::Refused(cause) => RpcError::NotSent(cause),
                    _ => RpcError::NotSent(NotSentCause::Admission),
                })?;
        }
        self.begin_call(call, None, None).map(|_| ())
    }

    pub(super) fn begin_call(
        &mut self,
        call: Call<'_>,
        procedure: Option<Procedure>,
        kind_hand_off: Option<KindHandOff>,
    ) -> Result<Connection<'a>, RpcError> {
        if kind_hand_off.is_none() {
            self.pending_read = None;
        }
        self.finish_close();
        let link = self
            .links
            .get(&call.connection)
            .copied()
            .ok_or(RpcError::NotSent(NotSentCause::Closed))?;
        self.check(link.kind, Some(link.wire), false)
            .map_err(RpcError::NotSent)?;
        if link.kind != call.server || call.planning.is_some_and(|plan| plan.server != call.server)
        {
            return Err(RpcError::NotSent(NotSentCause::ProtocolViolation));
        }
        let refused = RpcError::NotSent(NotSentCause::Admission);
        if self.active.is_some()
            || self.idle.is_some() && self.deferred_file_retirement.is_some()
            || call.bytes.is_empty()
            || call.request_cap > PAYLOAD_MAX
            || call.bytes.len() > call.request_cap
            || call.reply_cap > NUMBER_MAX as usize
            || call
                .bytes
                .len()
                .checked_add(call.reply_cap)
                .is_none_or(|charge| charge > self.budget)
        {
            return Err(refused);
        }
        let id = CallId(self.next_id()?);
        let mut bytes = Vec::new();
        bytes
            .try_reserve_exact(call.bytes.len())
            .map_err(|_| refused)?;
        bytes.extend_from_slice(call.bytes);
        let active = Active {
            link,
            id,
            bytes,
            resend: matches!(
                procedure,
                Some(
                    Procedure::GetEntryByName
                        | Procedure::GetAddrs
                        | Procedure::FetchStatus
                        | Procedure::FetchData64
                        | Procedure::InlineBulkStatus
                )
            ),
            request_cap: call.request_cap,
            reply_cap: call.reply_cap,
            deadline: call.deadline,
            cancel: call.cancel,
            planning: call.planning.cloned(),
            ticket: None,
            accepted: None,
            handed: false,
            retried: false,
            outcome: None,
            refusal: None,
            kind_hand_off,
        };
        self.start(active);
        Ok(link)
    }

    fn start(&mut self, mut active: Active<'a>) {
        if active.cancel.is_set() {
            active.outcome = Some(Outcome::Failed(Failure::Cancelled, false));
            self.active = Some(active);
            return;
        }
        // The machine takes its own bounded copy at Start.
        let Ok(now) = self.sample_clock_for_bracket() else {
            self.fault_at(None);
            let failure = if active.cancel.is_set() {
                Failure::Cancelled
            } else {
                Failure::DeadlineExceeded { clock_failed: true }
            };
            active.outcome = Some(Outcome::Failed(failure, false));
            self.active = Some(active);
            return;
        };
        if self.stop_work() {
            active.outcome = Some(Outcome::Failed(Failure::Fenced, false));
            self.active = Some(active);
            return;
        }
        let now = Some(now);
        let mut notice = None;
        let start = Start {
            handle: active.link.wire.handle,
            call: active.id,
            request: &active.bytes,
            request_cap: active.request_cap,
            reply_cap: active.reply_cap,
            deadline: active.deadline,
            timeout: None,
            keepalive: false,
        };
        let input = if active.resend {
            Input::StartWithRequestResend(start)
        } else {
            Input::Start(start)
        };
        let _ = self.machine.step(now, input, &mut |event| {
            if let ironafs_rx::machine::Notice::Call(id, result) = event {
                notice = Some((id, result));
            }
        });
        let handle = active.link.wire.handle;
        self.active = Some(active);
        self.stage(notice, now);
        let _ = self.acceptor.tick(now);
        if !self.machine.is_open(handle) {
            self.clear_deferred_retirement(handle);
            if self.links.remove(&handle).is_some() {
                self.retire_route(handle);
            }
            self.refuse_ready(handle, now);
        }
    }

    /// Finishes a staged verdict or queues the one eligible crossed-read retry.
    #[must_use]
    pub fn take(&mut self) -> Option<Result<ResultReply, CallError>> {
        self.pending_read = None;
        self.take_with(ListingFence::Legacy(&[]), false, |_| true)
            .map(|result| result.map(ListingReply::into_result))
    }

    /// A discarded whole reply can keep its connection only if it fits the call.
    fn take_with(
        &mut self,
        fence: ListingFence<'_>,
        compares: bool,
        fits: impl FnOnce(&[u8]) -> bool,
    ) -> Option<Result<ListingReply, CallError>> {
        self.finish_close();
        self.active.as_ref()?.outcome.as_ref()?;
        self.drain_sends(&[]);
        let mut call = self.active.take()?;
        let outcome = call.outcome.take()?;
        let verdict = self.verdict(&call, &outcome, fence.earlier(), compares);
        let bad_discard = !matches!(verdict, Ok(None))
            && matches!(&outcome, Outcome::Completed(reply) if !fits(&reply.bytes));
        let verdict = verdict.and_then(|refusal| match refusal {
            Some(error) if bad_discard => Err(error),
            _ => Ok(refusal),
        });
        if matches!(
            fence,
            ListingFence::Legacy(_) | ListingFence::RetryChecked(_)
        ) && !self.route_vetoed(call.id)
            && matches!(outcome, Outcome::Completed(_))
            && !bad_discard
            && matches!(verdict, Err(CallError::Stale))
            && call.planning.is_none()
            && !call.retried
            && call.ticket.is_some()
        {
            if let ListingFence::RetryChecked(earlier) = fence
                && let Err(error) = self.crossing_fence(earlier, call.cancel.as_ref())
            {
                return Some(Err(match error {
                    PublishError::Refused(cause) => rpc(cause, true),
                    _ => CallError::Stale,
                }));
            }
            match self.next_id() {
                Ok(id) => {
                    call.id = CallId(id);
                    call.retried = true;
                    call.handed = false;
                    call.accepted = None;
                    call.ticket = None;
                    self.start(call);
                    return None;
                }
                Err(_) => return Some(Err(CallError::Stale)),
            }
        }
        if call.must_retire(&outcome, bad_discard) {
            let _ = self.retire(call.link.wire.handle);
        }
        Some(verdict.and_then(|comparison_refusal| match outcome {
            Outcome::Completed(reply) => Ok(ListingReply {
                reply,
                ticket: call.ticket,
                comparison_refusal,
            }),
            _ => Err(rpc(NotSentCause::ProtocolViolation, call.handed)),
        }))
    }

    fn verdict(
        &mut self,
        call: &Active<'_>,
        outcome: &Outcome,
        earlier: &[Ticket],
        compares: bool,
    ) -> Result<Option<CallError>, CallError> {
        let handed = call.handed || call.retried;
        let stale = matches!(call.refusal, Some(CallError::Stale))
            || self.route_vetoed(call.id)
                && matches!(
                    outcome,
                    Outcome::Failed(Failure::Cancelled, _) | Outcome::Completed(_)
                );
        if let Outcome::Failed(failure, sent) = outcome
            && !stale
        {
            return Err(call.failure(*failure, *sent));
        }
        self.check(call.link.kind, Some(call.link.wire), false)
            .map_err(|cause| match &call.refusal {
                // A completion ACK can fault the clock after the reply was staged.
                Some(error @ CallError::Rpc(RpcError::NoReply(NoReplyCause::ClockFailed)))
                    if self.deadline_stop() == Some(NotSentCause::ClockFailed) =>
                {
                    error.clone()
                }
                _ => rpc(cause, handed),
            })?;
        let checks_tickets = stale || matches!(outcome, Outcome::Completed(_));
        let compares = matches!((compares, outcome), (true, Outcome::Completed(_)));
        let combined = compares && self.combined_trial();
        if checks_tickets
            && !combined
            && let Some(plan) = &call.planning
        {
            self.check_ticket_link(plan, false)
                .map_err(|cause| rpc(cause, handed))?;
        }
        if call.cancel.is_set() {
            return Err(rpc(NotSentCause::Cancelled, handed));
        }
        if let Some(error) = &call.refusal
            && !stale
        {
            return Err(error.clone());
        }
        let now = self.observe().map_err(|cause| rpc(cause, handed))?;
        if combined {
            let ticket = call.ticket.as_ref().ok_or(CallError::Stale)?;
            self.check_observation_ticket(ticket, earlier, Some(now), call.cancel.as_ref())
                .map_err(|error| match error {
                    PublishError::Refused(cause) => rpc(cause, handed),
                    _ => CallError::Stale,
                })?;
            let dependency = self.check_earlier(earlier, now, handed);
            return Ok(dependency
                .err()
                .or_else(|| stale.then_some(CallError::Stale)));
        }
        let tickets = call.ticket.iter().chain(&call.planning);
        let times = tickets.filter(|_| checks_tickets).map(Ticket::time);
        check_times(times.chain([(call.deadline, Duration::ZERO)]), now)
            .map_err(|cause| rpc(cause, handed))?;
        let dependency = if self.idle.is_some() && checks_tickets {
            self.check_earlier(earlier, now, handed)
        } else {
            Ok(())
        };
        if let Some(error) = dependency
            .err()
            .or_else(|| stale.then_some(CallError::Stale))
        {
            // Keep the original verdict if the reply itself cannot be compared.
            if compares
                && let Some(ticket) = &call.ticket
                && self
                    .check_observation_ticket(ticket, earlier, Some(now), call.cancel.as_ref())
                    .is_ok()
            {
                return Ok(Some(error));
            }
            return Err(error);
        }
        match outcome {
            Outcome::Completed(_) => {
                for ticket in call.ticket.iter().chain(&call.planning) {
                    self.check_fresh(ticket, Some(now))
                        .map_err(|_| CallError::Stale)?;
                }
                Ok(None)
            }
            Outcome::Aborted(code, via) => Err(CallError::Rpc(RpcError::Aborted {
                code: *code,
                via: *via,
            })),
            Outcome::Failed(_, _) => Err(rpc(NotSentCause::ProtocolViolation, handed)),
        }
    }

    /// Drives a read to its single verdict, waiting through the transport or
    /// clock seam.
    ///
    /// # Errors
    ///
    /// Returns admission, transport or fileserver fence failures.
    pub fn fetch(&mut self, call: Call<'_>) -> Result<ResultReply, CallError> {
        if self.send_limit.is_some() {
            self.pending_read = None;
            self.finish_close();
            self.drain(&[], call.cancel.as_ref(), Some(call.deadline))
                .map_err(|error| match error {
                    PublishError::Refused(cause) => rpc(cause, false),
                    _ => CallError::Stale,
                })?;
        }
        self.fetch_with_link(call, None, ListingFence::Legacy(&[]), |_| true)
            .map(|(reply, _)| reply.into_result())
    }

    /// Returns the admitted link only with the call's accepted reply.
    pub(super) fn fetch_with_link(
        &mut self,
        call: Call<'_>,
        procedure: Option<Procedure>,
        fence: ListingFence<'_>,
        mut fits: impl FnMut(&[u8]) -> bool,
    ) -> Result<(ListingReply, Connection<'a>), CallError> {
        use Procedure::{FetchData64, FetchStatus, GetAddrs, GetEntryByName};

        let link = self
            .begin_call(call, procedure, None)
            .map_err(CallError::Rpc)?;
        let compares = matches!(
            (procedure, fence),
            (Some(GetEntryByName), ListingFence::Checked(_))
        ) || self.combined_trial()
            && matches!(
                procedure,
                Some(GetEntryByName | GetAddrs | FetchStatus | FetchData64)
            );
        self.drive_call(fence.earlier(), |owner| {
            owner.take_with(fence, compares, &mut fits)
        })
        .map(|reply| (reply, link))
    }

    pub(super) fn drive_call<T>(
        &mut self,
        earlier: &[Ticket],
        mut settle: impl FnMut(&mut Self) -> Option<T>,
    ) -> T {
        loop {
            let idle = self.call_turn(earlier);
            if let Some(result) = settle(self) {
                return result;
            }
            if idle && let Some(call) = &self.active {
                let cancel = call.cancel.clone();
                let _ = self.poll(cancel.as_ref(), earlier);
            }
        }
    }

    pub(super) fn poll(
        &mut self,
        cancel: &dyn Watch,
        earlier: &[Ticket],
    ) -> Result<(), NotSentCause> {
        // Entry cancellation precedes sampling and ticking; retaining pre-tick
        // dues ensures a due consumed by the tick still returns to the turn.
        if cancel.is_set() {
            return Ok(());
        }
        let (saved_boot, saved_awake) = self.due();
        let before = self.count;
        let arrival = self.observe()?;
        if !self.guard_active_kind(earlier, arrival)
            || self.count != before
            || cancel.is_set()
            || self
                .active
                .as_ref()
                .is_some_and(|call| call.outcome.is_some())
            || self.acceptor.ready().is_some() && self.ready_at(arrival)
            || self.resend_state() == Some(ResendState::Ready)
            || saved_boot.is_some_and(|at| at <= arrival.boot)
            || saved_awake.is_some_and(|at| at <= arrival.awake)
        {
            return Ok(());
        }

        // Gate socket-wait candidacy without sampling or waiting so clock-only
        // transports keep their exact sample and clock-wait sequence.
        let current = self.due();
        let opted_in = !self.read_wait.unsupported && self.io.can_wait_read();
        let candidate = opted_in
            && self.is_live_handed_call()
            && !self.read_wait.pace_next
            && dues_at_least((saved_boot, saved_awake), arrival, SOCKET_WAIT_MARGIN)
            && dues_at_least(current, arrival, SOCKET_WAIT_MARGIN);
        if !candidate {
            return self.clock_wait(cancel, arrival, current, earlier);
        }

        // Fresh admission sample with lab cutoff and two-clock guard before
        // asking the socket for a single 1 ms readability wait.
        let fresh = self.sample()?;
        let clock_changed = self.count != before
            || fresh.doubt != arrival.doubt
            || fresh.boot < arrival.boot
            || fresh.awake < arrival.awake;
        if !self.guard_active_kind(earlier, fresh)
            || cancel.is_set()
            || clock_changed
            || !dues_at_least((saved_boot, saved_awake), fresh, SOCKET_WAIT_MARGIN)
            || !dues_at_least(current, fresh, SOCKET_WAIT_MARGIN)
        {
            return Ok(());
        }
        let result = self.io.wait_read();

        // Anchor an Unsupported fallback to the tick stamp and remember this
        // transport as clock-only for the rest of the owner's lifetime.
        if matches!(result, Ok(WaitRead::Unsupported)) {
            self.read_wait.unsupported = true;
            return self.clock_wait(cancel, arrival, current, earlier);
        }

        // Apply the lab cutoff before mutating pacing or hints. A TimedOut wait
        // already spent its millisecond, so only other results arm pacing.
        self.finish_wait(earlier, !matches!(result, Ok(WaitRead::TimedOut)))?;
        if let Err(kind) = result
            && kind != std::io::ErrorKind::Interrupted
        {
            self.hint(kind);
        }
        Ok(())
    }

    fn clock_wait(
        &mut self,
        cancel: &dyn Watch,
        arrival: Stamp,
        (boot, awake): (Option<BootInstant>, Option<AwakeInstant>),
        earlier: &[Ticket],
    ) -> Result<(), NotSentCause> {
        // A time already due leaves nothing to wait for.
        let boot = boot.map(|at| at.checked_duration_since(arrival.boot));
        let awake = awake.map(|at| at.checked_duration_since(arrival.awake));
        let mut delay = Duration::from_millis(1);
        for due in boot.into_iter().chain(awake) {
            delay = delay.min(due.unwrap_or(Duration::ZERO));
        }
        let kind = if self.send_limit.is_some() {
            ClockKind::Boot
        } else {
            ClockKind::Awake
        };
        let before = self.count;
        let (deadline, stamp) = self.deadline_from_arrival(kind, arrival, delay)?;
        let Some(deadline) = deadline else {
            self.fault_at(Some(stamp));
            return Err(NotSentCause::ClockFailed);
        };
        // A good sample inside the deadline helper can itself reveal a
        // suspend or regression. Re-enter the turn before any wait.
        if !self.guard_active_kind(earlier, stamp) || self.count != before {
            return Ok(());
        }
        if self.clock.wait(cancel, &deadline, cancel) == Waited::ClockFailed {
            self.fault_at(None);
            return Err(NotSentCause::ClockFailed);
        }
        self.finish_wait(earlier, false)
    }

    fn finish_wait(&mut self, earlier: &[Ticket], pace: bool) -> Result<(), NotSentCause> {
        if self.send_limit.is_some() || self.idle.is_some() {
            let now = self.sample()?;
            self.cancel_route(now);
            self.guard_active_kind(earlier, now);
        }
        self.read_wait.pace_next = pace;
        Ok(())
    }

    /// Validate all dependencies of the call at the same guard or return stamp.
    pub(super) fn check_earlier(
        &mut self,
        earlier: &[Ticket],
        now: Stamp,
        handed: bool,
    ) -> Result<(), CallError> {
        check_times(earlier.iter().map(Ticket::time), now).map_err(|cause| rpc(cause, handed))?;
        self.guard_routes(now).map_err(|_| CallError::Stale)?;
        for ticket in earlier {
            self.check_ticket_link(ticket, false)
                .map_err(|cause| rpc(cause, handed))?;
            self.check_fresh(ticket, Some(now))
                .map_err(|_| CallError::Stale)?;
        }
        Ok(())
    }

    pub(super) fn make_ticket(&self, call: &Active<'_>) -> Option<Ticket> {
        Some(Ticket {
            owner: self.identity.clone(),
            wire: TicketLink::new(call.link.wire)?,
            server: call.link.kind,
            volume: None,
            resolved: None,
            call: call.id,
            planned_from: call.planning.as_ref().map(|ticket| ticket.call),
            fileserver_fence: (call.link.kind == Server::File).then_some((self.count, self.period)),
            first_send: None,
            #[cfg(test)]
            accepted_first_send: false,
            deadline: call.deadline,
        })
    }

    pub(super) fn fresh_after_decode(&mut self, ticket: &Ticket) -> Result<(), PublishError> {
        if self.has_trial() {
            let now = self.sample().map_err(PublishError::Refused)?;
            self.crossing_evidence(core::slice::from_ref(ticket), Some(now))?;
        }
        Ok(())
    }

    pub(super) fn check_fresh(
        &self,
        ticket: &Ticket,
        now: Option<Stamp>,
    ) -> Result<(), PublishError> {
        self.fence_ticket(ticket)?;
        if self.has_trial() && ticket.server == Server::Location {
            let now = now.ok_or(PublishError::Stale)?;
            let (sent, network) = ticket.first_send.ok_or(PublishError::Stale)?;
            if network != self.network
                || sent.doubt != now.doubt
                || sent.boot > now.boot
                || sent.awake > now.awake
                || self.location_connection != Some(ticket.connection())
                || !self.machine.is_open(ticket.connection())
                || self.check_endpoint(ticket.peer()).is_err()
                || self
                    .check_lab_destination(Server::Location, ticket.peer())
                    .is_err()
                || self
                    .check_ticket_link(ticket, false)
                    .ok()
                    .flatten()
                    .is_none_or(|link| TicketLink::new(link.wire) != Some(ticket.wire))
            {
                return Err(PublishError::Stale);
            }
        }
        Ok(())
    }

    pub(super) fn fence_ticket(&self, ticket: &Ticket) -> Result<(), PublishError> {
        if !std::sync::Arc::ptr_eq(&self.identity, &ticket.owner)
            || ticket.server == Server::File
                && ticket.fileserver_fence.is_some_and(|fence| {
                    fence != (self.count, self.period)
                        && self.retired_file_fence().map(|pre| (pre.count, pre.period))
                            != Some(fence)
                })
        {
            return Err(PublishError::Stale);
        }
        Ok(())
    }

    pub(super) fn check_ticket_link(
        &self,
        ticket: &Ticket,
        requires_open: bool,
    ) -> Result<Option<Connection<'a>>, NotSentCause> {
        self.check(ticket.server, None, requires_open)?;
        if self.permit().is_none() {
            return Err(NotSentCause::Closed);
        }
        if !std::sync::Arc::ptr_eq(&self.identity, &ticket.owner) {
            return Ok(None);
        }
        let link = self
            .links
            .get(&ticket.wire.handle)
            .copied()
            .ok_or(NotSentCause::Closed)?;
        self.check(ticket.server, Some(ticket.wire.open()), false)?;
        Ok(Some(link))
    }

    /// Drains available reads and delivers a value under two current fileserver
    /// tickets. The operation checks its own current grant in `rights`.
    ///
    /// # Errors
    ///
    /// Refuses a crossed ticket, unusable time, a fence or missing authority.
    pub fn publish<T>(
        &mut self,
        tickets: [&Ticket; 2],
        cancel: &dyn Watch,
        rights: impl FnOnce(Stamp) -> bool,
        value: T,
    ) -> Result<T, PublishError> {
        self.pending_read = None;
        let [plan, result] = tickets;
        self.publish_with(
            &[plan.clone(), result.clone()],
            cancel,
            PublicationEnd::Data,
            (None, None),
            |now, _, _, _| rights(now),
            value,
        )
    }

    /// Gives the operation the live permit, generation and result link after
    /// the shared drain and final ticket checks.
    pub(super) fn publish_with<T>(
        &mut self,
        tickets: &[Ticket],
        cancel: &dyn Watch,
        end: PublicationEnd,
        (volume, deadline): (Option<VolumeId>, Option<Deadline>),
        rights: impl FnOnce(Stamp, Option<Context<'a>>, Local, Connection<'a>) -> bool,
        value: T,
    ) -> Result<T, PublishError> {
        self.used = true;
        self.finish_close();
        let drained = self.drain(tickets, cancel, None);
        let (now, link) = self.publication(tickets, cancel, end, (volume, deadline), drained)?;
        if !rights(now, self.permit(), self.local, link) {
            return Err(PublishError::Rights);
        }
        Ok(value)
    }

    /// Reads without sends or a live call, fencing the request after each batch.
    pub(super) fn drain(
        &mut self,
        tickets: &[Ticket],
        cancel: &dyn Watch,
        deadline: Option<Deadline>,
    ) -> Result<(), PublishError> {
        self.check_drain(tickets, cancel, deadline)?;
        if self.active.is_some() {
            return Err(PublishError::Stale);
        }
        let mut receives = 0;
        loop {
            let mut empty = false;
            for _ in 0..READ_BATCH.min(DRAIN_LIMIT - receives) {
                let result = self.receive(Some(&mut receives));
                self.publication_fence(tickets, cancel, true)?;
                match result {
                    Ok(Io::WouldBlock) => {
                        empty = true;
                        break;
                    }
                    Ok(Io::Accepted(()) | Io::Error(_)) => (),
                    Err(cause) => return Err(PublishError::Refused(cause)),
                }
            }
            self.check_drain(tickets, cancel, deadline)?;
            if empty {
                return Ok(());
            }
            if receives == DRAIN_LIMIT {
                return Err(PublishError::Stale);
            }
        }
    }

    fn check_drain(
        &mut self,
        tickets: &[Ticket],
        cancel: &dyn Watch,
        deadline: Option<Deadline>,
    ) -> Result<(), PublishError> {
        self.publication_fence(tickets, cancel, true)?;
        let sample = self.observe();
        self.publication_fence(tickets, cancel, true)?;
        let now = sample.map_err(PublishError::Refused)?;
        check_times(
            tickets
                .iter()
                .map(Ticket::time)
                .chain(deadline.map(|at| (at, Duration::ZERO))),
            now,
        )
        .map_err(PublishError::Refused)?;
        self.guard_routes(now)?;
        for ticket in tickets {
            self.check_fresh(ticket, Some(now))?;
        }
        Ok(())
    }

    pub(super) fn crossing_fence(
        &mut self,
        tickets: &[Ticket],
        cancel: &dyn Watch,
    ) -> Result<(), PublishError> {
        let now = self
            .has_trial()
            .then(|| self.sample())
            .transpose()
            .map_err(PublishError::Refused)?;
        self.crossing_at(tickets, cancel, now)
    }

    pub(super) fn crossing_at(
        &mut self,
        tickets: &[Ticket],
        cancel: &dyn Watch,
        now: Option<Stamp>,
    ) -> Result<(), PublishError> {
        // Closure and cancellation take precedence over a crossed ticket.
        self.publication_fence(tickets, cancel, false)?;
        self.crossing_evidence(tickets, now)
    }

    /// Rechecks dependencies after the observation's deadline and cancel guard.
    pub(super) fn crossing_after_reply(
        &mut self,
        earlier: &[Ticket],
        now: Stamp,
    ) -> Result<(), PublishError> {
        self.publication_links(earlier, false)?;
        self.crossing_evidence(earlier, Some(now))
    }

    pub(super) fn crossing_evidence(
        &mut self,
        tickets: &[Ticket],
        now: Option<Stamp>,
    ) -> Result<(), PublishError> {
        if let Some(now) = now
            && self.has_trial()
        {
            check_times(tickets.iter().map(Ticket::time), now).map_err(PublishError::Refused)?;
            self.guard_routes(now)?;
        }
        for ticket in tickets {
            self.check_fresh(ticket, now)?;
        }
        Ok(())
    }

    pub(super) fn publication_fence(
        &self,
        tickets: &[Ticket],
        cancel: &dyn Watch,
        requires_open: bool,
    ) -> Result<Option<Connection<'a>>, PublishError> {
        let link = self.publication_links(tickets, requires_open)?;
        if cancel.is_set() {
            return Err(PublishError::Refused(NotSentCause::Cancelled));
        }
        Ok(link)
    }

    fn publication_links(
        &self,
        tickets: &[Ticket],
        requires_open: bool,
    ) -> Result<Option<Connection<'a>>, PublishError> {
        self.check(Server::Location, None, false)
            .map_err(PublishError::Refused)?;
        if self.permit().is_none() {
            return Err(PublishError::Refused(NotSentCause::Closed));
        }
        let mut link = None;
        for ticket in tickets {
            link = self
                .check_ticket_link(ticket, requires_open)
                .map_err(PublishError::Refused)?;
        }
        Ok(link)
    }

    pub(super) fn claim_evidence(
        &self,
        tickets: &[Ticket],
        now: Stamp,
    ) -> Result<(), PublishError> {
        if !self.ready_at(now) && tickets.iter().any(|ticket| ticket.server == Server::File) {
            return Err(PublishError::Stale);
        }
        Ok(())
    }

    fn publication(
        &mut self,
        tickets: &[Ticket],
        cancel: &dyn Watch,
        end: PublicationEnd,
        (volume, deadline): (Option<VolumeId>, Option<Deadline>),
        drained: Result<(), PublishError>,
    ) -> Result<(Stamp, Connection<'a>), PublishError> {
        let link = drained.and_then(|()| self.publication_fence(tickets, cancel, true));
        if matches!(link, Err(PublishError::Refused(NotSentCause::Cancelled)))
            && let Some(deadline) = deadline
        {
            self.claim_deadline(deadline)?;
        }
        let link = link?;
        let now = self.observe().map_err(PublishError::Refused)?;
        if cancel.is_set() {
            if let Some(deadline) = deadline {
                check_time(deadline, now, Duration::ZERO).map_err(PublishError::Refused)?;
            }
            return Err(PublishError::Refused(NotSentCause::Cancelled));
        }
        check_times(tickets.iter().map(Ticket::time), now).map_err(PublishError::Refused)?;
        if self.active.is_some() {
            return Err(PublishError::Stale);
        }

        self.claim_evidence(tickets, now)?;
        // Status tickets start groups. Data tickets must use that group's
        // status and connection. Only an answer decided by status ends
        // with a status that has no data tickets.
        for ticket in tickets {
            self.check_fresh(ticket, Some(now))?;
        }
        let files = if let Some(volume) = volume {
            let [entry, address, rest @ ..] = tickets else {
                return Err(PublishError::Stale);
            };
            if entry.server != Server::Location
                || entry.planned_from.is_some()
                || address.server != Server::Location
                || address.planned_from != Some(entry.call)
                || entry.wire.handle != address.wire.handle
                || entry.volume != Some(volume)
                || address.resolved.is_none()
                || rest.is_empty()
                || rest.iter().any(|ticket| {
                    ticket.volume != Some(volume) || Some(ticket.wire.peer) != address.resolved
                })
            {
                return Err(PublishError::Stale);
            }
            rest
        } else {
            tickets
        };
        let mut plan: Option<&Ticket> = None;
        let mut needs_result = false;
        for ticket in files {
            if ticket.server != Server::File {
                return Err(PublishError::Stale);
            }
            if let Some(planned_from) = ticket.planned_from {
                if !plan.is_some_and(|plan| {
                    plan.call == planned_from && plan.wire.handle == ticket.wire.handle
                }) {
                    return Err(PublishError::Stale);
                }
                needs_result = false;
            } else {
                if needs_result {
                    return Err(PublishError::Stale);
                }
                plan = Some(ticket);
                needs_result = true;
            }
        }
        if needs_result != (end == PublicationEnd::Status) {
            return Err(PublishError::Stale);
        }
        Ok((now, link.ok_or(PublishError::Stale)?))
    }
}

fn dues_at_least(
    (boot, awake): (Option<BootInstant>, Option<AwakeInstant>),
    now: Stamp,
    margin: Duration,
) -> bool {
    boot.is_none_or(|at| {
        at.checked_duration_since(now.boot)
            .is_some_and(|remaining| remaining >= margin)
    }) && awake.is_none_or(|at| {
        at.checked_duration_since(now.awake)
            .is_some_and(|remaining| remaining >= margin)
    })
}

pub(super) fn check_time(
    deadline: Deadline,
    now: Stamp,
    margin: Duration,
) -> Result<(), NotSentCause> {
    match deadline_failure(deadline, Some(now)) {
        Some(Failure::DeadlineExceeded { clock_failed: true }) => Err(NotSentCause::ClockFailed),
        Some(_) => Err(NotSentCause::Deadline),
        None if remaining(deadline, now) < margin => Err(NotSentCause::Deadline),
        None => Ok(()),
    }
}

/// Checks several deadlines at one sample. A clock in doubt outranks any
/// deadline that has passed.
pub(super) fn check_times(
    times: impl IntoIterator<Item = (Deadline, Duration)>,
    now: Stamp,
) -> Result<(), NotSentCause> {
    let mut passed = Ok(());
    for (deadline, margin) in times {
        match check_time(deadline, now, margin) {
            Err(NotSentCause::Deadline) => passed = Err(NotSentCause::Deadline),
            other => other?,
        }
    }
    passed
}

pub(super) fn rpc(cause: NotSentCause, handed: bool) -> CallError {
    let error = if handed {
        RpcError::NoReply(match cause {
            NotSentCause::Closed => NoReplyCause::Closed,
            NotSentCause::Deadline => NoReplyCause::Deadline,
            NotSentCause::ClockFailed => NoReplyCause::ClockFailed,
            NotSentCause::Cancelled => NoReplyCause::Cancelled,
            NotSentCause::Security(reason) => NoReplyCause::Security(reason),
            // The first hand-off of a startup repeat has its own socket-gap check.
            NotSentCause::SocketGap => return CallError::Rpc(RpcError::NotSent(cause)),
            NotSentCause::Admission | NotSentCause::ProtocolViolation => {
                NoReplyCause::ProtocolViolation
            }
        })
    } else {
        RpcError::NotSent(cause)
    };
    CallError::Rpc(error)
}

fn failed(failure: Failure, sent: bool) -> RpcError {
    match failure {
        Failure::Timeout => return RpcError::NoReply(NoReplyCause::PeerLost),
        Failure::ReplyTooLarge => return RpcError::NoReply(NoReplyCause::ReplyTooLarge),
        _ => {}
    }
    let cause = match failure {
        Failure::Fenced => NotSentCause::Closed,
        Failure::Cancelled => NotSentCause::Cancelled,
        Failure::DeadlineExceeded { clock_failed: true } => NotSentCause::ClockFailed,
        Failure::DeadlineExceeded {
            clock_failed: false,
        }
        | Failure::DeadlineInvalid => NotSentCause::Deadline,
        Failure::StartRefused => NotSentCause::Admission,
        _ => NotSentCause::ProtocolViolation,
    };
    match rpc(cause, sent) {
        CallError::Rpc(error) => error,
        CallError::Stale => RpcError::NotSent(NotSentCause::ProtocolViolation),
    }
}

impl fmt::Debug for Call<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Call").finish_non_exhaustive()
    }
}

impl fmt::Debug for Ticket {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Ticket").finish_non_exhaustive()
    }
}

impl fmt::Debug for ResultReply {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ResultReply").finish_non_exhaustive()
    }
}

impl fmt::Display for CallError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Rpc(error) => error.fmt(f),
            Self::Stale => f.write_str("fileserver result crossed"),
        }
    }
}

impl std::error::Error for CallError {}

impl fmt::Display for PublishError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Refused(cause) => RpcError::NotSent(*cause).fmt(f),
            Self::Stale => f.write_str("fileserver tickets crossed"),
            Self::Rights => f.write_str("listing grant unavailable"),
        }
    }
}

impl std::error::Error for PublishError {}
