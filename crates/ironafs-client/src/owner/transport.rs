// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Driving the machines and arbitrating datagrams.

use core::time::Duration;
use ironafs_rx::{
    NotSentCause, Peer, ServiceId,
    acceptor::{Sponsor, SponsorKey},
    machine::{
        AckResult, Bracket, CallId, Input, Notice, READ_BATCH, RequestResult, Send, SendKind,
        SendResult, deadline_failure,
    },
    packet::{DropReason, PACKET_MAX, Packet},
};
use ironafs_time::{AwakeInstant, BootInstant, Stamp};

use super::{
    Admission, IDENTITY_QUESTION, Owner,
    calls::{CallError, Ticket, check_time, check_times, rpc},
};
use crate::{CheckedSend, Datagram, Io, Received, SendRefusal, Server};

impl<D: Datagram> Owner<'_, D> {
    /// Runs due work, sends and a bounded receive turn.
    /// Returns true when idle polling can make progress.
    pub fn turn(&mut self) -> bool {
        self.pending_read = None;
        self.call_turn()
    }

    pub(super) fn call_turn(&mut self) -> bool {
        self.finish_close();
        let Ok(now) = self.sample() else { return false };
        self.tick(now);
        self.drain_sends();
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
            match self.receive(None) {
                Ok(Io::WouldBlock) => break,
                // Without a sample here, the next turn applies the cancel.
                Ok(Io::Error(_)) if self.cancelled().is_some() => return false,
                Ok(Io::Error(_)) => continue,
                Err(_) => return false,
                Ok(Io::Accepted(())) => read = true,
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

    fn tick(&mut self, now: Stamp) {
        self.apply_cancel(now);
        self.step(Input::Tick, Some(now));
    }

    fn apply_cancel(&mut self, now: Stamp) {
        if let Some(id) = self.cancelled() {
            self.step_machine(Input::Cancel(id), Some(now));
        }
    }

    fn cancelled(&self) -> Option<CallId> {
        let call = self.active.as_ref().filter(|call| call.cancel.is_set());
        call.map(|call| call.id)
    }

    pub(super) fn due(&self) -> (Option<BootInstant>, Option<AwakeInstant>) {
        let (boot, awake) = self.machine.due();
        let (incoming_boot, incoming_awake) = self.acceptor.due();
        (
            boot.into_iter()
                .chain(incoming_boot)
                .chain(self.send_limit.as_ref().map(|limit| limit.mark))
                .min(),
            awake.into_iter().chain(incoming_awake).min(),
        )
    }

    pub(super) fn drain_sends(&mut self) {
        let mut bytes = [0; PACKET_MAX];
        loop {
            let mut outcome = None;
            let action = self.machine.next_send(&mut bytes, &mut |notice| {
                if let Notice::Call(id, result) = notice {
                    outcome = Some((id, result));
                }
            });
            self.stage(outcome, None);
            let Some(action) = action else { break };
            self.send(action, bytes.get(..action.len).unwrap_or_default());
        }
    }

    fn send(&mut self, action: Send, bytes: &[u8]) {
        let fault;
        let mut refusal = None;
        let mut pre = None;
        let mut post = None;
        let attempted = self
            .pre_send(action, &mut pre)
            .map_err(|(error, missing)| (Some(error), missing))
            .and_then(|()| {
                self.attempt(action, bytes)
                    .map_err(|()| (Some(self.destination_refusal()), false))
            });
        let result = match attempted {
            Ok(sent) => {
                post = self.sample_clock().ok();
                let bracket = Bracket { pre, post };
                fault = post.is_none()
                    || self
                        .active
                        .as_ref()
                        .is_some_and(|call| bracket.regressed(call.deadline));
                if action.kind == SendKind::Ack {
                    SendResult::Ack(if matches!(sent, Io::Accepted(())) {
                        AckResult::Accepted
                    } else {
                        AckResult::Lost
                    })
                } else {
                    let request = if sent == Io::WouldBlock {
                        RequestResult::Blocked(post.map(|stamp| stamp.awake))
                    } else {
                        if let Some(call) = &self.active {
                            let ticket = self.make_ticket(call);
                            if let Some(call) = &mut self.active {
                                call.ticket = Some(ticket);
                                call.handed = true;
                                if deadline_failure(call.deadline, post).is_some() {
                                    // Handed late: no other cause can win.
                                    refusal = Some(rpc(NotSentCause::Deadline, true));
                                } else if sent == Io::Accepted(())
                                    && bracket.failure(call.deadline).is_none()
                                {
                                    call.accepted = post.map(|stamp| stamp.awake);
                                }
                            }
                        }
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
        let mut outcome = None;
        if self.machine.sent(action.id, result, &mut |notice| {
            if let Notice::Call(id, result) = notice {
                outcome = Some((id, result));
            }
        }) {
            self.stage(outcome, post.or(pre));
            if let Some(error) = refusal
                && let Some(call) = &mut self.active
                && call.id == action.call
            {
                call.refusal.get_or_insert(error);
                if call.outcome.is_none() && !fault {
                    if let Some(now) = post.or(pre) {
                        self.step_machine(Input::Cancel(action.call), Some(now));
                    } else if let Ok(now) = self.sample() {
                        self.step(Input::Cancel(action.call), Some(now));
                    }
                }
            }
        }
        // Resolve the outgoing action and its sponsor before expiring replies.
        for now in pre.into_iter().chain(post) {
            self.tick(now);
        }
        if fault {
            self.fault();
        }
    }

    fn pre_send(&mut self, action: Send, pre: &mut Option<Stamp>) -> Result<(), (CallError, bool)> {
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
            })
            .ok_or((rpc(NotSentCause::Closed, true), false))?;
        let error = |cause| (rpc(cause, call.handed || call.retried), false);
        let mut wire = call.link.wire;
        wire.local = action.local;
        wire.permit = action.permit;
        self.check(call.link.kind, Some(wire), false)
            .map_err(error)?;
        self.check_endpoint(wire.peer).map_err(error)?;
        if action.completion {
            return Ok(());
        }
        let plan = call
            .planning
            .as_ref()
            .filter(|_| action.kind == SendKind::Request);
        if let Some(plan) = plan {
            self.check_ticket_link(plan, false).map_err(error)?;
        }
        if call.cancel.is_set() {
            return Err(error(NotSentCause::Cancelled));
        }
        let sampled = self.clock.sample();
        if let Some(limit) = &mut self.send_limit
            && let Err(reason) = limit.check_time(sampled)
        {
            let refusal = error(NotSentCause::Deadline);
            self.stop(reason);
            return Err(refusal);
        }
        let now = sampled.map_err(|_| (error(NotSentCause::ClockFailed).0, true))?;
        *pre = Some(now);
        let margin = if action.kind == SendKind::Request {
            self.margin
        } else {
            Duration::ZERO
        };
        let own = (call.deadline, margin);
        check_times(plan.map(Ticket::time).into_iter().chain([own]), now).map_err(error)?;
        if action.kind == SendKind::Request
            && !call.handed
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
            self.fence_ticket(plan)
                .map_err(|_| (CallError::Stale, false))?;
        }
        Ok(())
    }

    fn attempt(&mut self, action: Send, bytes: &[u8]) -> Result<Io<()>, ()> {
        let mut result = self.outgoing_attempt(action, bytes)?;
        if let Io::Error(kind) = result {
            self.hint(kind);
            result = self.outgoing_attempt(action, bytes)?;
            match result {
                Io::Accepted(()) => {}
                Io::Error(kind) => self.hint(kind),
                Io::WouldBlock => result = Io::Error(kind),
            }
        }
        Ok(result)
    }

    fn outgoing_attempt(&mut self, action: Send, bytes: &[u8]) -> Result<Io<()>, ()> {
        let kind = self.active.as_ref().ok_or(())?.link.kind;
        match self.send_once(kind, action.local, action.peer, bytes) {
            CheckedSend::Refused(refusal) => {
                if let SendRefusal::Cutoff(reason) = refusal {
                    self.stop(reason);
                }
                Err(())
            }
            CheckedSend::Attempted { result, cutoff } => {
                if self.send_limit.is_some()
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

    /// The only attempt path in lab mode, including same-hold repeats.
    fn send_once(
        &mut self,
        kind: Server,
        local: ironafs_rx::machine::Local,
        peer: Peer,
        bytes: &[u8],
    ) -> CheckedSend<Io<()>> {
        if kind == Server::File && self.deferred_file_retirement.is_some() {
            return CheckedSend::Refused(SendRefusal::Destination);
        }
        if let Err(refusal) = self.check_lab_send(kind, peer) {
            return CheckedSend::Refused(refusal);
        }
        if let Some(limit) = &mut self.send_limit {
            let clock = self.clock;
            self.io
                .send_checked(local, peer, bytes, limit.endpoints(), &mut || {
                    limit.check_time(clock.sample())
                })
        } else {
            CheckedSend::Attempted {
                result: self.io.send(local, peer, bytes),
                cutoff: None,
            }
        }
    }

    fn destination_refusal(&self) -> CallError {
        let handed = self
            .active
            .as_ref()
            .is_some_and(|call| call.handed || call.retried);
        rpc(NotSentCause::Admission, handed)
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

    fn answer(&mut self) {
        let Ok(now) = self.sample() else { return };
        self.tick(now);
        let Some(ready) = self.acceptor.ready() else {
            return;
        };
        let Some(sponsor) = self
            .sponsor(now)
            .filter(|sponsor| sponsor.key == ready.sponsor)
        else {
            let _ = self.acceptor.refuse(ready.id);
            return;
        };
        if let Err(refusal) = self.check_lab_send(Server::File, sponsor.key.peer) {
            let _ = self.acceptor.refuse(ready.id);
            self.refuse_answer(refusal, now);
            return;
        }
        let mut bytes = [0; PACKET_MAX];
        if let Ok(Some(len)) = self
            .acceptor
            .prepare(ready.id, now, Some(sponsor), &mut bytes)
        {
            let result = self.send_once(
                Server::File,
                sponsor.key.local,
                sponsor.key.peer,
                bytes.get(..len).unwrap_or_default(),
            );
            match result {
                CheckedSend::Refused(refusal) => {
                    self.veto |= !self.acceptor.refuse_prepared(ready.id);
                    self.refuse_answer(refusal, now);
                }
                CheckedSend::Attempted { result, cutoff } => {
                    if let Io::Error(kind) = result {
                        self.hint(kind);
                    }
                    self.veto |= !self.acceptor.sent(ready.id, result == Io::Accepted(()));
                    if let Some(reason) = cutoff {
                        self.stop(reason);
                    }
                }
            }
        }
    }

    fn refuse_answer(&mut self, refusal: SendRefusal, now: Stamp) {
        if let SendRefusal::Cutoff(reason) = refusal {
            self.stop(reason);
        }
        let error = self.destination_refusal();
        if let Some(call) = &mut self.active {
            call.refusal = Some(error);
            let id = call.id;
            self.step_machine(Input::Cancel(id), Some(now));
        }
    }

    pub(super) fn receive(
        &mut self,
        mut drained: Option<&mut usize>,
    ) -> Result<Io<()>, NotSentCause> {
        let mut bytes = [0; PACKET_MAX + 1];
        let received = self.io.receive(&mut bytes);
        if !matches!(received, Io::WouldBlock)
            && let Some(count) = &mut drained
        {
            **count += 1;
        }
        let read = match received {
            Io::WouldBlock => return Ok(Io::WouldBlock),
            Io::Error(kind) => {
                self.hint(kind);
                return Ok(Io::Error(kind));
            }
            Io::Accepted(read) => read,
        };
        let bytes = bytes.get(..read.len).unwrap_or(&bytes);
        let sampled = self.clock.sample();
        let packet = sampled.ok().map(|now| (now, Packet::new(bytes, read.cut)));
        let exhausted = self.before_drop(packet.as_ref().map(|(_, packet)| packet));
        self.check_sample(sampled);
        if drained.is_none() && self.is_live_handed_call() {
            self.read_wait.pace_next = false;
        }
        // Account for this read's sample before closing can take another. A
        // call that it ends is `Closed` by the veto of an exhausted count.
        let result = self.route_read(read, packet, drained.is_some() || exhausted);
        if exhausted {
            self.enter_closing();
            self.retire_closing();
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
            self.fault();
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
                    let _ = self
                        .acceptor
                        .read(read.local, frame, now, sponsor.as_slice());
                }
            }
            Ok(frame) => self.step(
                Input::ReadFrame {
                    local: read.local,
                    frame,
                },
                Some(now),
            ),
        }
        if discard {
            return Ok(Io::Accepted(()));
        }
        let (boot, awake) = self.due();
        if boot.is_some_and(|at| at <= now.boot) || awake.is_some_and(|at| at <= now.awake) {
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
        if self.admission != Admission::Closed && packet.is_none_or(raises_first_read_count) {
            if let Some(count) = self.count.checked_add(1) {
                self.count = count;
            } else {
                self.veto = true;
                return true;
            }
        }
        false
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
