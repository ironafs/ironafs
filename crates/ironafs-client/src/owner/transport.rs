// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Driving the machines and arbitrating datagrams.

use core::time::Duration;
use ironafs_rx::{
    NotSentCause, Peer, ServiceId,
    acceptor::{IdleConnection, IdleConnectionKey, Sponsor, SponsorKey},
    machine::{
        AckResult, Bracket, CallId, Input, Notice, READ_BATCH, RequestResult, ResendResult,
        ResendState, Send, SendKind, SendResult,
    },
    packet::{DropReason, PACKET_MAX, Packet},
};
use ironafs_time::{AwakeInstant, BootInstant, Stamp};

use super::{
    Admission, Callbacks, IDENTITY_QUESTION, Owner,
    calls::{CallError, DRAIN_LIMIT, Ticket, check_time, check_times, rpc},
    idle_wait::{IDLE_SLICE, RECEIVE_RECHECKS},
};
use crate::{CheckedSend, Datagram, Io, Received, SendRefusal, Server};

impl<D: Datagram> Owner<'_, D> {
    /// Runs due work, sends and a bounded receive turn.
    /// Returns true when idle polling can make progress.
    pub fn turn(&mut self) -> bool {
        self.settle_combined_idle();
        self.pending_read = None;
        self.call_turn(&[])
    }

    pub(super) fn call_turn(&mut self, earlier: &[Ticket]) -> bool {
        self.finish_close();
        if self.idle.is_some() {
            let poll = self.mount_turn(earlier);
            return !self.stop_work() && poll;
        }
        let Some((batch, _)) = self.start_batch(earlier) else {
            return false;
        };
        if self
            .active
            .as_ref()
            .is_some_and(|call| call.outcome.is_some())
        {
            return false;
        }
        if self.acceptor.ready().is_some() {
            self.answer();
            return false;
        }
        if self.active.as_ref().is_some_and(|call| !call.handed) {
            return true;
        }
        let mut read = false;
        for _ in 0..READ_BATCH {
            let received = if self.resend_state().is_some() {
                self.receive_after(batch, earlier)
            } else {
                self.receive(None).map(Some)
            };
            match received {
                Ok(Some(Io::WouldBlock)) => break,
                // Without a sample here, the next turn applies the cancel.
                Ok(Some(Io::Error(_))) if self.cancelled().is_some() => return false,
                Ok(Some(Io::Error(_))) => continue,
                Ok(None) | Err(_) => return false,
                Ok(Some(Io::Accepted(()))) => read = true,
            }
            if self.acceptor.ready().is_some()
                || self
                    .active
                    .as_ref()
                    .is_some_and(|call| call.outcome.is_some())
            {
                return false;
            }
        }
        !read
    }

    /// Steps 1 through 5 of seams 5.4. Every batch returns through expiry
    /// and the send drain, including an immediate empty receive.
    fn mount_turn(&mut self, earlier: &[Ticket]) -> bool {
        let mut remaining = DRAIN_LIMIT;
        let mut restarts = 0;
        let mut empty = false;
        let mut interrupted_only = true;
        let mut started_ready = false;
        loop {
            let Some((now, ready)) = self.start_batch(earlier) else {
                return false;
            };
            if ready && self.acceptor.ready().is_some() {
                self.answer();
                return false;
            }
            if self
                .active
                .as_ref()
                .is_some_and(|call| call.outcome.is_some())
            {
                return false;
            }
            if empty || remaining == 0 || started_ready || restarts == RECEIVE_RECHECKS {
                return empty || remaining < DRAIN_LIMIT && interrupted_only;
            }
            started_ready = ready;
            let before = remaining;
            for _ in 0..READ_BATCH.min(remaining) {
                match self.receive_after(now, earlier) {
                    Ok(None) => break,
                    Ok(Some(Io::WouldBlock)) => {
                        empty = true;
                        break;
                    }
                    Ok(Some(Io::Error(std::io::ErrorKind::Interrupted))) => remaining -= 1,
                    Ok(Some(_)) => {
                        interrupted_only = false;
                        remaining -= 1;
                    }
                    Err(NotSentCause::Deadline) => {
                        interrupted_only = false;
                        remaining -= 1;
                        break;
                    }
                    Err(_) => return false,
                }
                if self
                    .active
                    .as_ref()
                    .is_some_and(|call| call.outcome.is_some())
                    || ready && self.acceptor.ready().is_some()
                {
                    break;
                }
            }
            restarts = if remaining == before { restarts + 1 } else { 0 };
        }
    }

    /// Applies expiry and drains sends before the next receive batch.
    pub(super) fn start_batch(&mut self, earlier: &[Ticket]) -> Option<(Stamp, bool)> {
        let now = self.sample_for_tick().ok()?;
        self.tick(now);
        self.guard_active_kind(earlier, now);
        let ready = self.ready_at(now);
        // An unhanded call has no ACKs and cannot match replies. Its Rx
        // read count stays zero while first DATA is waiting for evidence.
        if ready || !self.unsent() {
            self.drain_sends(earlier);
        }
        self.stopped().is_none().then_some((now, ready))
    }

    fn unsent(&self) -> bool {
        self.active
            .as_ref()
            .is_some_and(|call| !call.handed && call.outcome.is_none())
    }

    fn tick(&mut self, now: Stamp) {
        self.apply_cancel(now);
        self.step(Input::Tick, Some(now));
    }

    fn apply_cancel(&mut self, now: Stamp) {
        if let Some(id) = self.cancelled() {
            self.step_machine(Input::Cancel(id), Some(now));
        } else {
            self.cancel_route(now);
        }
    }

    pub(super) fn route_vetoed(&self, id: CallId) -> bool {
        self.trial
            .as_ref()
            .is_some_and(|trial| trial.veto == Some(id))
    }

    // Only an outstanding request can be cancelled. A staged outcome is
    // judged at take, after any completion ACK has been resolved.
    pub(super) fn cancel_route(&mut self, now: Stamp) {
        if !self.has_trial() {
            return;
        }
        let Some(call) = self.active.as_ref().filter(|c| c.outcome.is_none()) else {
            return;
        };
        if call.cancel.is_set()
            || self.stopped().is_some()
            || check_time(call.deadline, now, Duration::ZERO).is_err()
        {
            return;
        }
        let id = call.id;
        if self.route_guard(id, now, Duration::ZERO, true).is_err() {
            self.step_machine(Input::Cancel(id), Some(now));
        }
    }

    fn route_guard(
        &mut self,
        id: CallId,
        now: Stamp,
        margin: Duration,
        record_veto: bool,
    ) -> Result<(), CallError> {
        let guarded = self.guard_routes(now);
        if guarded.is_err()
            || self
                .route_end()
                .is_some_and(|end| end.remaining(now.boot) < margin)
        {
            if record_veto && let Some(trial) = &mut self.trial {
                if guarded.is_ok() {
                    trial.veto_kept_margin(now, margin);
                }
                trial.veto = Some(id);
            }
            return Err(CallError::Stale);
        }
        Ok(())
    }

    fn cancelled(&self) -> Option<CallId> {
        let call = self.active.as_ref().filter(|call| call.cancel.is_set());
        call.map(|call| call.id)
    }

    pub(super) fn resend_state(&self) -> Option<ResendState> {
        let call = self.active.as_ref()?;
        self.machine.resend_state(call.link.wire.handle)
    }

    pub(super) fn due(&self) -> (Option<BootInstant>, Option<AwakeInstant>) {
        let (boot, awake) = self.machine.due();
        let (incoming_boot, incoming_awake) = self.acceptor.due();
        (
            boot.into_iter()
                .chain(incoming_boot)
                .chain(
                    self.route_end()
                        .filter(|_| self.active.as_ref().is_some_and(|c| c.outcome.is_none()))
                        .map(ironafs_time::BootDeadline::instant),
                )
                .chain(self.send_limit.as_ref().map(|limit| limit.mark))
                .min(),
            awake.into_iter().chain(incoming_awake).min(),
        )
    }

    pub(super) fn drain_sends(&mut self, earlier: &[Ticket]) {
        let mut bytes = [0; PACKET_MAX];
        while self.stopped().is_none() {
            let mut outcome = None;
            let action = self.machine.next_send(&mut bytes, &mut |notice| {
                if let Notice::Call(id, result) = notice {
                    outcome = Some((id, result));
                }
            });
            self.stage(outcome, None);
            let Some(action) = action else { break };
            self.send(action, bytes.get(..action.len).unwrap_or_default(), earlier);
        }
    }

    fn send(&mut self, action: Send, bytes: &[u8], earlier: &[Ticket]) {
        let mut pre = None;
        let guard = self.pre_send(action, &mut pre, earlier);
        if action.retransmission {
            self.send_resend(
                action,
                bytes,
                pre,
                guard.map_err(|(_, fault)| fault),
                earlier,
            );
            return;
        }
        let (fault, refusal);
        let mut post = None;
        let mut ticket = None;
        let mut location = None;
        let attempted = guard
            .map_err(|(error, missing)| (Some(error), missing))
            .and_then(|()| {
                if action.kind == SendKind::Ack
                    && pre.is_some_and(|now| self.machine.prepared_call_expired(now))
                {
                    return Err((None, false));
                }
                if action.kind == SendKind::Request && self.unsent() {
                    ticket = self.active.as_ref().and_then(|call| self.make_ticket(call));
                    if ticket.is_none() {
                        return Err((Some(self.send_refusal(NotSentCause::Admission)), false));
                    }
                    if self.combined_trial()
                        && ticket
                            .as_ref()
                            .is_some_and(|ticket| ticket.server == Server::Location)
                    {
                        location = Some(
                            self.route_facts(|_| pre)
                                .map_err(|_| (Some(CallError::Stale), false))?,
                        );
                    }
                }
                self.attempt(action, bytes, earlier)
                    .map_err(|()| (Some(self.send_refusal(NotSentCause::Admission)), false))
            });
        let result = match attempted {
            Ok((sent, refused)) => {
                post = self.sample_clock_for_bracket().ok();
                let bracket = Bracket { pre, post };
                fault = post.is_none()
                    || self
                        .active
                        .as_ref()
                        .is_some_and(|call| bracket.regressed(call.deadline));
                if action.kind == SendKind::Ack {
                    refusal = refused;
                    SendResult::Ack(if matches!(sent, Io::Accepted(())) {
                        AckResult::Accepted
                    } else {
                        AckResult::Lost
                    })
                } else {
                    let request = if sent == Io::WouldBlock {
                        refusal = refused;
                        RequestResult::Blocked(post.map(|stamp| stamp.awake))
                    } else {
                        refusal = self
                            .handed(action, ticket, bracket, sent, location.as_ref())
                            .or(refused);
                        if sent == Io::Accepted(()) {
                            RequestResult::Accepted(bracket)
                        } else {
                            RequestResult::Uncertain(bracket)
                        }
                    };
                    SendResult::Request(request)
                }
            }
            Err((error, missing)) => {
                fault = missing;
                refusal = error;
                match action.kind {
                    SendKind::Request => SendResult::Request(RequestResult::Refused),
                    SendKind::Ack => SendResult::Ack(AckResult::Refused),
                }
            }
        };
        self.resolve_send(action, result, refusal, Bracket { pre, post }, fault, None);
        if action.kind == SendKind::Request
            && !fault
            && let Some(now) = post
        {
            self.guard_active_kind(earlier, now);
        }
    }

    fn send_resend(
        &mut self,
        action: Send,
        bytes: &[u8],
        pre: Option<Stamp>,
        guard: Result<(), bool>,
        earlier: &[Ticket],
    ) {
        let mut post = None;
        let mut cutoff = None;
        let (result, fault) = match guard {
            Err(fault) => (ResendResult::Refused, fault),
            Ok(()) => match self.checked_outgoing(action, bytes) {
                Some(CheckedSend::Attempted {
                    result,
                    cutoff: after,
                }) => {
                    cutoff = after;
                    if let Io::Error(kind) = result {
                        self.hint(kind);
                    }
                    if cutoff.is_none() {
                        let sample = self.clock.sample();
                        if let Some(limit) = &mut self.send_limit {
                            cutoff = limit.check_time(sample).err();
                        }
                        post = sample.ok();
                    }
                    if cutoff.is_some() {
                        (ResendResult::Cutoff, false)
                    } else {
                        (
                            ResendResult::Attempted(post.map(|stamp| stamp.awake)),
                            post.is_none(),
                        )
                    }
                }
                Some(CheckedSend::Refused(SendRefusal::Cutoff(reason))) => {
                    cutoff = Some(reason);
                    (ResendResult::Refused, false)
                }
                _ => (ResendResult::Refused, false),
            },
        };
        self.resolve_send(
            action,
            SendResult::RequestResend(result),
            None,
            Bracket { pre, post },
            fault,
            cutoff,
        );
        if !fault && let Some(now) = post {
            self.guard_active_kind(earlier, now);
        }
    }

    fn resolve_send(
        &mut self,
        action: Send,
        result: SendResult,
        refusal: Option<CallError>,
        Bracket { pre, post }: Bracket,
        fault: bool,
        cutoff: Option<crate::SendCutoff>,
    ) {
        let mut outcome = None;
        let resolved = self.machine.sent(action.id, result, &mut |notice| {
            if let Notice::Call(id, result) = notice
                && id == action.call
            {
                outcome = Some((id, result));
            }
        });
        if let Some(reason) = cutoff {
            self.stop(reason);
        }
        if action.retransmission
            && let Some(now) = post
        {
            self.account_time(now.boot, now.doubt, now.episodes);
        }
        let deliver_fault = fault && self.record_clock_fault();
        if resolved {
            if let Some(pre) = pre {
                outcome = outcome.or(self.expire_send_guard(pre));
                if !fault {
                    let _ = self.acceptor.tick_doubt(pre);
                }
            }
            let clock_ends_live_call = match result {
                SendResult::Request(RequestResult::Blocked(_)) => true,
                SendResult::Ack(AckResult::Accepted | AckResult::Lost) => !action.completion,
                _ => false,
            };
            let refusal = refusal
                .or_else(|| (fault && clock_ends_live_call).then(|| self.send_clock_refusal()));
            let refused = refusal.is_some();
            if let Some(error) = refusal
                && !self.route_vetoed(action.call)
                && let Some(call) = &mut self.active
                && call.id == action.call
            {
                call.record_refusal(error, false);
            }
            self.stage(outcome, if fault { None } else { post.or(pre) });
            if refused
                && !fault
                && self
                    .active
                    .as_ref()
                    .is_some_and(|call| call.id == action.call && call.outcome.is_none())
            {
                if let Some(now) = post.or(pre) {
                    self.step_machine(Input::Cancel(action.call), Some(now));
                } else if let Ok(now) = self.sample() {
                    self.step(Input::Cancel(action.call), Some(now));
                }
            }
        }
        // Resolve the outgoing action and its sponsor before expiring replies.
        if deliver_fault {
            self.deliver_clock_fault(post);
        } else if !fault
            && !self.stop_work()
            && let Some(now) = post.or(pre)
        {
            if action.retransmission {
                let _ = self.acceptor.tick_doubt(now);
            } else {
                self.tick(now);
            }
        }
    }

    /// Preserves call expiry at the guard without waking a retry dated
    /// by the post sample.
    fn expire_send_guard(&mut self, now: Stamp) -> Option<(CallId, ironafs_rx::machine::Outcome)> {
        let active = self.active.as_ref().map(|call| call.id);
        let mut outcome = None;
        let _ = self.machine.expire_calls(now, &mut |notice| {
            if let Notice::Call(id, result) = notice
                && Some(id) == active
            {
                outcome = Some((id, result));
            }
        });
        outcome
    }

    /// Keep the guard ticket even if the post sample crossed it. Only actual
    /// socket acceptance can establish incoming eligibility.
    fn handed(
        &mut self,
        action: Send,
        ticket: Option<Ticket>,
        bracket: Bracket,
        sent: Io<()>,
        location: Option<&ironafs_cache::routes::LiveRoute>,
    ) -> Option<CallError> {
        let call = self.active.as_mut()?;
        let failure = bracket.failure(call.deadline);
        let mut veto = None;
        if let Some(mut ticket) = ticket {
            if failure.is_none()
                && let Some(stamp) = bracket.pre
            {
                let network = location.map_or(self.network, |live| live.network);
                ticket.record_first_send(stamp, network);
                #[cfg(test)]
                {
                    ticket.accepted_first_send = sent == Io::Accepted(());
                }
                if let Some(live) = location {
                    ticket.record_location_fence(live.fence);
                }
                if let Some(trial) = &mut self.trial
                    && trial.sent(&ticket, location).is_err()
                {
                    trial.veto = Some(call.id);
                    veto = Some(CallError::Stale);
                }
            }
            call.ticket = Some(ticket);
        }
        call.handed = true;
        if failure.is_some() {
            return Some(rpc(NotSentCause::Deadline, true));
        }
        if sent == Io::Accepted(()) {
            call.accepted = bracket.post.map(|stamp| stamp.awake);
            if call.link.kind == Server::File
                && let Some(idle) = &mut self.idle
            {
                idle.link = Some(IdleConnection {
                    key: IdleConnectionKey {
                        connection: action.connection,
                        local: action.local,
                        peer: action.peer,
                    },
                    accepted: call.accepted,
                });
            }
        }
        veto
    }

    fn data_margin(&self) -> Duration {
        if self.has_trial() {
            self.margin.max(Duration::from_millis(50))
        } else {
            self.margin
        }
    }

    fn pre_send(
        &mut self,
        action: Send,
        pre: &mut Option<Stamp>,
        earlier: &[Ticket],
    ) -> Result<(), (CallError, bool)> {
        if self.deferred_file_retirement == Some(action.connection) {
            return Err((rpc(NotSentCause::Closed, true), false));
        }
        let call = self
            .active
            .as_ref()
            .filter(|call| {
                call.id == action.call
                    && call.link.wire.handle == action.connection
                    && call.link.wire.peer == action.peer
                    && (!action.retransmission || call.handed && call.outcome.is_none())
            })
            .ok_or((rpc(NotSentCause::Closed, true), false))?;
        let handed = call.handed || call.retried;
        let error = |cause| (rpc(cause, handed), false);
        let mut wire = call.link.wire;
        wire.local = action.local;
        wire.permit = action.permit;
        self.check(call.link.kind, Some(wire), false)
            .map_err(error)?;
        self.check_endpoint(wire.peer).map_err(error)?;
        if action.completion && self.idle.is_none() {
            return Ok(());
        }
        if !action.completion
            && action.kind == SendKind::Request
            && let Some(plan) = &call.planning
        {
            self.check_ticket_link(plan, false).map_err(error)?;
        }
        if !action.completion && call.cancel.is_set() {
            return Err(error(NotSentCause::Cancelled));
        }
        let now = self
            .sample_clock_for_bracket()
            .map_err(|_| (error(NotSentCause::ClockFailed).0, true))?;
        *pre = Some(now);
        if self.stopped().is_some() {
            return Err(error(NotSentCause::Closed));
        }
        if action.completion {
            return Ok(());
        }
        let call = self
            .active
            .as_ref()
            .ok_or_else(|| error(NotSentCause::Closed))?;
        let plan = call
            .planning
            .as_ref()
            .filter(|_| action.kind == SendKind::Request);
        let margin = if action.kind == SendKind::Request {
            self.data_margin()
        } else {
            Duration::ZERO
        };
        let own = (call.deadline, margin);
        check_times(plan.map(Ticket::time).into_iter().chain([own]), now).map_err(error)?;
        if action.retransmission && self.machine.prepared_call_expired(now) {
            return Err(error(NotSentCause::Deadline));
        }
        let check_prefix = action.retransmission || self.idle.is_some() && !call.handed;
        if action.kind == SendKind::Request && self.has_trial() {
            self.route_guard(action.call, now, margin, !action.retransmission)
                .map_err(|e| (e, false))?;
        }
        if check_prefix && action.kind == SendKind::Request {
            if !action.retransmission && !self.ready_at(now) {
                return Err(error(NotSentCause::SocketGap));
            }
            self.check_earlier(earlier, now, handed)
                .map_err(|error| (error, false))?;
        }
        let call = self
            .active
            .as_ref()
            .ok_or_else(|| error(NotSentCause::Closed))?;
        let plan = call
            .planning
            .as_ref()
            .filter(|_| action.kind == SendKind::Request);
        if action.kind == SendKind::Request
            && (!call.handed || action.retransmission)
            && let Some(kind) = call.kind_hand_off
        {
            self.check(call.link.kind, Some(wire), true)
                .map_err(error)?;
            check_time(call.deadline, now, kind.half).map_err(error)?;
            if kind.fence != (self.count, self.period) {
                return Err((CallError::Stale, false));
            }
        }
        if let Some(plan) = plan {
            if plan.connection() != wire.handle {
                return Err((CallError::Stale, false));
            }
            self.check_fresh(plan, Some(now))
                .map_err(|_| (CallError::Stale, false))?;
        }
        Ok(())
    }

    /// Keeps the first possible hand-off if a repeat is refused.
    fn attempt(
        &mut self,
        action: Send,
        bytes: &[u8],
        earlier: &[Ticket],
    ) -> Result<(Io<()>, Option<CallError>), ()> {
        let mut result = self.outgoing_attempt(action, bytes)?;
        if let Io::Error(kind) = result {
            self.hint(kind);
            if self.stopped().is_some() {
                return Ok((result, None));
            }
            if self.has_trial() && action.kind == SendKind::Request {
                let Ok(now) = self.sample_clock_for_bracket() else {
                    return Ok((result, Some(self.send_clock_refusal())));
                };
                let call = self.active.as_ref().ok_or(())?;
                if let Err(cause) = check_time(call.deadline, now, self.data_margin()) {
                    return Ok((result, Some(rpc(cause, true))));
                }
                if call.cancel.is_set() {
                    return Ok((result, Some(rpc(NotSentCause::Cancelled, true))));
                }
                if self.combined_trial()
                    && let Some(kind) = call.kind_hand_off
                    && let Err(cause) = check_time(call.deadline, now, kind.half)
                {
                    return Ok((result, Some(rpc(cause, true))));
                }
                if let Err(e) = self
                    .route_guard(action.call, now, self.data_margin(), true)
                    .and_then(|()| self.check_earlier(earlier, now, true))
                {
                    // A crossed prefix also vetoes the repeat after possible hand-off.
                    if e == CallError::Stale
                        && let Some(trial) = &mut self.trial
                    {
                        trial.veto = Some(action.call);
                    }
                    return Ok((result, Some(e)));
                }
            }
            match self.outgoing_attempt(action, bytes) {
                Ok(Io::Accepted(())) => result = Io::Accepted(()),
                Ok(Io::Error(kind)) => {
                    self.hint(kind);
                    result = Io::Error(kind);
                }
                Ok(Io::WouldBlock) => (),
                Err(()) => {
                    let refusal = self
                        .stopped()
                        .is_none()
                        .then(|| self.send_refusal(NotSentCause::Admission));
                    return Ok((result, refusal));
                }
            }
        }
        Ok((result, None))
    }

    fn outgoing_attempt(&mut self, action: Send, bytes: &[u8]) -> Result<Io<()>, ()> {
        match self.checked_outgoing(action, bytes).ok_or(())? {
            CheckedSend::Refused(refusal) => {
                if let SendRefusal::Cutoff(reason) = refusal {
                    self.stop(reason);
                }
                Err(())
            }
            CheckedSend::Attempted { result, cutoff } => {
                if (self.send_limit.is_some() || self.idle.is_some())
                    && action.kind == SendKind::Request
                    && result != Io::WouldBlock
                    && let Some(call) = &mut self.active
                {
                    // Even an interrupted attempt may have handed over DATA.
                    call.handed = true;
                }
                if let Some(reason) = cutoff {
                    self.stop(reason);
                }
                Ok(result)
            }
        }
    }

    fn checked_outgoing(&mut self, action: Send, bytes: &[u8]) -> Option<CheckedSend<Io<()>>> {
        let kind = self.active.as_ref()?.link.kind;
        self.send_once(kind, action.local, action.peer, bytes, None)
    }

    /// The only attempt path in lab mode, including same-hold repeats.
    fn send_once(
        &mut self,
        kind: Server,
        local: ironafs_rx::machine::Local,
        peer: Peer,
        bytes: &[u8],
        mut idle_reply_due: Option<BootInstant>,
    ) -> Option<CheckedSend<Io<()>>> {
        if self.deferred_file_retirement.is_some() && (self.idle.is_some() || kind == Server::File)
        {
            return Some(CheckedSend::Refused(SendRefusal::Destination));
        }
        if idle_reply_due.is_none()
            && let Err(refusal) = self.check_lab_send(kind, peer)
        {
            return Some(CheckedSend::Refused(refusal));
        }
        if self.stopped().is_some() {
            return None;
        }
        let Some(limit) = &mut self.send_limit else {
            return Some(CheckedSend::Attempted {
                result: self.io.send(local, peer, bytes),
                cutoff: None,
            });
        };
        // This synchronous hook accepts only a clock veto. Remember a
        // local stop separately so it never starts a process cutoff.
        let mut stop = None;
        let mut reply_refused = false;
        let sent = self
            .io
            .send_checked(local, peer, bytes, limit.endpoints(), &mut || {
                let now = self.clock.sample();
                limit.check_time(now)?;
                if let Ok(now) = now
                    && let Some(idle) = &mut self.idle
                {
                    stop = if idle
                        .observe(&mut self.count, now.boot, now.doubt, now.episodes)
                        .is_some()
                    {
                        idle.stopped()
                    } else {
                        Some(super::OwnerStop::CountExhausted)
                    };
                    // The socket may observe a later boundary than the
                    // preparation sample. A local refusal spends no quota.
                    reply_refused = idle_reply_due
                        .take()
                        .is_some_and(|due| now.boot >= due || !idle.fresh(now));
                    if stop.is_some() || reply_refused {
                        return Err(crate::SendCutoff::Clock);
                    }
                }
                Ok(())
            });
        if let Some(cause) = stop {
            self.latch(cause);
            return match sent {
                CheckedSend::Refused(_) => None,
                CheckedSend::Attempted { result, .. } => Some(CheckedSend::Attempted {
                    result,
                    cutoff: None,
                }),
            };
        }
        if reply_refused {
            return None;
        }
        Some(sent)
    }

    fn send_refusal(&self, cause: NotSentCause) -> CallError {
        let handed = self
            .active
            .as_ref()
            .is_some_and(|call| call.handed || call.retried);
        rpc(cause, handed)
    }

    fn send_clock_refusal(&self) -> CallError {
        self.send_refusal(if self.cancelled().is_some() {
            NotSentCause::Cancelled
        } else {
            NotSentCause::ClockFailed
        })
    }

    pub(super) fn hint(&mut self, _kind: std::io::ErrorKind) {
        self.hints = self.hints.saturating_add(1);
    }

    fn sponsor(&self, now: Stamp) -> Option<Sponsor> {
        let call = self.active.as_ref().filter(|call| {
            call.link.kind == crate::Server::File
                && call.outcome.is_none()
                && !call.cancel.is_set()
                && check_time(call.deadline, now, Duration::ZERO).is_ok()
        })?;
        self.check(call.link.kind, Some(call.link.wire), true)
            .ok()?;
        self.check_endpoint(call.link.wire.peer).ok()?;
        Some(Sponsor {
            key: SponsorKey {
                connection: call.link.wire.handle,
                call: call.id,
                local: call.link.wire.local,
                peer: call.link.wire.peer,
            },
            accepted: Some(call.accepted?),
        })
    }

    fn idle_connection(&self) -> Option<IdleConnection> {
        let link = self.idle.as_ref()?.link?;
        let current = self.links.get(&link.key.connection)?;
        self.check(Server::File, Some(current.wire), true).ok()?;
        self.check_endpoint(link.key.peer).ok()?;
        (self.deferred_file_retirement.is_none()
            && current.kind == Server::File
            && current.wire.peer == link.key.peer
            && current.wire.local == link.key.local)
            .then_some(link)
    }

    pub(super) fn answer(&mut self) {
        let Ok(now) = self.sample_for_tick() else {
            return;
        };
        self.tick(now);
        let Some(id) = self.acceptor.ready() else {
            return;
        };
        let mut bytes = [0; PACKET_MAX];
        let sponsor = self.sponsor(now);
        let link = self.idle_connection();
        let (local, peer) = match &mut self.acceptor {
            Callbacks::Sponsored(rx, _) => {
                let Some(key) = rx.ready().map(|ready| ready.sponsor) else {
                    return;
                };
                if !sponsor.is_some_and(|s| s.key == key) {
                    let _ = rx.refuse(id);
                    return;
                }
                (key.local, key.peer)
            }
            Callbacks::Idle(rx) => {
                let Some(key) = rx.ready().map(|ready| ready.connection) else {
                    return;
                };
                (key.local, key.peer)
            }
        };
        let venue = if self.idle.is_some() {
            self.check_lab_destination(Server::File, peer)
        } else {
            self.check_lab_send(Server::File, peer)
        };
        if let Err(refusal) = venue {
            let _ = self.acceptor.refuse(id);
            self.refuse_answer(refusal, now);
            return;
        }
        if self.stopped().is_some() {
            return;
        }
        // The mount has one eligible endpoint. Its queued reply is the
        // acceptor's boot due time after tick has applied expiry.
        let idle_reply_due = match &self.acceptor {
            Callbacks::Sponsored(..) => None,
            Callbacks::Idle(rx) => {
                let Some(due) = rx.due().0 else { return };
                Some(due)
            }
        };
        let prepared = match &mut self.acceptor {
            Callbacks::Sponsored(rx, _) => rx.prepare(id, now, sponsor, &mut bytes),
            Callbacks::Idle(rx) => {
                let evidence = self
                    .idle
                    .as_ref()
                    .and_then(|idle| idle.empty_evidence(self.local));
                rx.prepare(id, now, link, evidence, &mut bytes)
            }
        };
        let Ok(Some(len)) = prepared else { return };
        let Some(attempt) = self.send_once(
            Server::File,
            local,
            peer,
            bytes.get(..len).unwrap_or_default(),
            idle_reply_due,
        ) else {
            self.veto |= !self.acceptor.refuse_prepared(id);
            return;
        };
        match attempt {
            CheckedSend::Refused(refusal) => {
                self.veto |= !self.acceptor.refuse_prepared(id);
                self.refuse_answer(refusal, now);
            }
            CheckedSend::Attempted { result, cutoff } => {
                self.finish_answer_attempt(id, now.boot, result, cutoff);
            }
        }
    }

    /// Resolves the socket attempt before another action or a clock fault.
    fn finish_answer_attempt(
        &mut self,
        id: ironafs_rx::acceptor::ReplyId,
        prepared: BootInstant,
        result: Io<()>,
        cutoff: Option<crate::SendCutoff>,
    ) {
        let post = cutoff.is_none().then(|| self.clock.sample());
        if let Some(idle) = &mut self.idle {
            idle.progress |= result == Io::Accepted(());
        }
        if let Io::Error(kind) = result {
            self.hint(kind);
        }
        let at = post
            .and_then(Result::ok)
            .map_or(prepared, |stamp| stamp.boot);
        self.veto |= !self.acceptor.sent(id, result == Io::Accepted(()), at);
        if let Some(reason) = cutoff {
            self.stop(reason);
            return;
        }
        let Some(post) = post else { return };
        self.check_clock_sample(post);
        match post {
            Ok(stamp) if self.idle.is_none() => {
                let _ = self.acceptor.tick_doubt(stamp);
            }
            Ok(stamp) if !self.stop_work() => self.tick(stamp),
            Err(_) => self.fault_at(None),
            Ok(_) => (),
        }
    }

    fn refuse_answer(&mut self, refusal: SendRefusal, now: Stamp) {
        if let SendRefusal::Cutoff(reason) = refusal {
            self.stop(reason);
            return;
        }
        let error = self.send_refusal(NotSentCause::Admission);
        if let Some(call) = &mut self.active {
            call.record_refusal(error, false);
            let id = call.id;
            self.step_machine(Input::Cancel(id), Some(now));
        }
    }

    pub(super) fn timer_due(&self, now: Stamp) -> bool {
        let (boot, awake) = self.due();
        self.resend_state() == Some(ResendState::Ready)
            || boot.is_some_and(|at| at <= now.boot)
            || awake.is_some_and(|at| at <= now.awake)
    }

    /// Checks the receive boundary against the batch that just ran due work.
    pub(super) fn receive_after(
        &mut self,
        batch: Stamp,
        earlier: &[Ticket],
    ) -> Result<Option<Io<()>>, NotSentCause> {
        let pre = self.sample()?;
        if !self.guard_active_kind(earlier, pre)
            || self.cancelled().is_some()
            || self.timer_due(pre)
            || pre.doubt != batch.doubt
        {
            return Ok(None);
        }
        self.receive_at(None, Some(pre), earlier).map(Some)
    }

    pub(super) fn receive(&mut self, drained: Option<&mut usize>) -> Result<Io<()>, NotSentCause> {
        let pre = self.idle.is_some().then(|| self.sample()).transpose()?;
        self.receive_at(drained, pre, &[])
    }

    fn receive_at(
        &mut self,
        mut drained: Option<&mut usize>,
        pre: Option<Stamp>,
        earlier: &[Ticket],
    ) -> Result<Io<()>, NotSentCause> {
        if let Some(pre) = pre
            && let Some(idle) = &mut self.idle
            && idle.receive_due(pre.boot)
        {
            let Some(next) = pre.boot.checked_add(IDLE_SLICE) else {
                self.fault_at(Some(pre));
                return Err(NotSentCause::ClockFailed);
            };
            idle.next_receive = next;
        }
        let mut bytes = [0; PACKET_MAX + 1];
        let received = self.io.receive(&mut bytes);
        if !matches!(received, Io::WouldBlock)
            && let Some(count) = &mut drained
        {
            **count += 1;
        }
        let post = if let Some(pre) = pre
            && (self.idle.is_some() || !matches!(received, Io::Accepted(_)))
        {
            let sampled = self.sample_clock_for_bracket();
            // The transport has already reported this loss, even if the
            // return stamp fails and no packet can be classified.
            if let Io::Error(kind) = received
                && !matches!(
                    kind,
                    std::io::ErrorKind::Interrupted | std::io::ErrorKind::WouldBlock
                )
            {
                self.idle_change();
                if let Some(idle) = &mut self.idle {
                    idle.progress = true;
                }
            }
            let now = sampled.map_err(|_| {
                self.fault_at(None);
                NotSentCause::ClockFailed
            })?;
            if matches!(received, Io::WouldBlock)
                && let Some(idle) = &mut self.idle
            {
                idle.record_empty_receive(pre, now);
            }
            if !matches!(received, Io::Accepted(_)) {
                if self.stop_work() {
                    return Err(NotSentCause::Closed);
                }
                let _ = self.acceptor.tick_doubt(now);
                self.guard_active_kind(earlier, now);
            }
            Some(now)
        } else {
            None
        };
        let read = match received {
            Io::WouldBlock => return Ok(Io::WouldBlock),
            Io::Error(kind) => {
                self.hint(kind);
                let due = drained.is_none() && post.is_some_and(|now| self.timer_due(now));
                return if due {
                    Err(NotSentCause::Deadline)
                } else {
                    Ok(Io::Error(kind))
                };
            }
            Io::Accepted(read) => read,
        };
        let bytes = bytes.get(..read.len).unwrap_or(&bytes);
        let sampled = post.map_or_else(|| self.clock.sample(), Ok);
        // Routing can clear a due resend when it keeps reply data.
        let due =
            drained.is_none() && pre.is_some() && sampled.is_ok_and(|now| self.timer_due(now));
        let packet = sampled.ok().map(|now| (now, Packet::new(bytes, read.cut)));
        let exhausted = self.before_drop(packet.as_ref().map(|(_, packet)| packet));
        if post.is_none() {
            self.check_sample(sampled);
        }
        if self.stop_work() {
            return Err(NotSentCause::Closed);
        }
        if drained.is_none() && self.is_live_handed_call() {
            self.read_wait.pace_next = false;
        }
        // Account for this read's sample before closing can take another. A
        // call that it ends is `Closed` by the veto of an exhausted count.
        let discard = exhausted || drained.is_some() && self.idle.is_none();
        let result = self.route_read(read, packet, discard);
        if let Ok(now) = sampled {
            self.guard_active_kind(earlier, now);
        }
        if exhausted {
            self.enter_closing();
            self.retire_closing();
        }
        if drained.is_none() && (due || post.is_some_and(|now| self.timer_due(now))) {
            return Err(NotSentCause::Deadline);
        }
        result
    }

    fn route_read(
        &mut self,
        read: Received,
        sampled: Option<(Stamp, Packet<'_>)>,
        discard: bool,
    ) -> Result<Io<()>, NotSentCause> {
        let Some((now, packet)) = sampled else {
            self.fault_at(None);
            return Err(NotSentCause::ClockFailed);
        };
        // A cancel can fire while a turn reads. It ends the call, and what
        // the call sponsors, before the datagram is judged.
        self.apply_cancel(now);
        match packet.route(read.peer) {
            Err(reason) => self.drop_packet(packet.from_initiator(), read.peer, now, reason),
            Ok(frame) if read.local != self.local || discard => {
                self.drop_packet(
                    frame.header().from_initiator(),
                    read.peer,
                    now,
                    DropReason::Unmatched,
                );
            }
            Ok(frame) if frame.header().from_initiator() => {
                if self.admission == Admission::Closed {
                    let reason = if frame.header().starts_incoming() {
                        DropReason::NoService
                    } else {
                        DropReason::Unmatched
                    };
                    self.drop_packet(true, read.peer, now, reason);
                } else {
                    self.step_machine(Input::Tick, Some(now));
                    let sponsor = self.sponsor(now);
                    let link = self.idle_connection();
                    let _ = match &mut self.acceptor {
                        Callbacks::Sponsored(rx, _) => {
                            rx.read(read.local, frame, now, sponsor.as_slice())
                        }
                        Callbacks::Idle(rx) => rx.read(read.local, frame, now, link),
                    };
                }
            }
            Ok(_) if self.idle.is_some() && !self.is_live_handed_call() => {
                self.drop_packet(false, read.peer, now, DropReason::Unmatched);
            }
            Ok(frame) => self.step(
                Input::ReadFrame {
                    local: read.local,
                    frame,
                },
                Some(now),
            ),
        }
        if !discard && self.idle.is_none() && self.timer_due(now) {
            return Err(NotSentCause::Deadline);
        }
        Ok(Io::Accepted(()))
    }

    fn drop_packet(&mut self, incoming: bool, peer: Peer, now: Stamp, reason: DropReason) {
        self.step(Input::Tick, Some(now));
        if incoming {
            self.acceptor.record_drop(peer, now, reason);
        } else {
            self.machine.record_drop(peer, now, reason);
        }
    }

    /// A missing packet represents a failed sample and always crosses a ticket.
    fn before_drop(&mut self, packet: Option<&Packet<'_>>) -> bool {
        self.admission != Admission::Closed
            && packet.is_none_or(raises_first_read_count)
            && !self.advance_count()
    }
}

/// Applies callbacks.md, 5.1.1 before any receive validation or routing.
fn raises_first_read_count(packet: &Packet<'_>) -> bool {
    // Only the initiator bit and the four high bits concern the DATA fence.
    const SUSPECT_DATA_FLAGS: u8 = 0xf1;
    match packet.type_and_flags() {
        Some((2 | 4, _)) => false,
        Some((1, Some(flags))) if flags & SUSPECT_DATA_FLAGS == 0 => false,
        Some((1, _)) => !packet.header_and_body().is_some_and(|(header, body)| {
            header.starts_incoming()
                && header.service == ServiceId(1)
                && header.security_index == 0
                && header.user_status == 0
                && header.security_specific == 0
                && body == IDENTITY_QUESTION
        }),
        _ => true,
    }
}

#[cfg(test)]
pub(super) mod tests;
