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
    packet::{DropReason, Frame, HEADER_SIZE, Header, PACKET_MAX},
};
use ironafs_time::{AwakeInstant, BootInstant, Stamp};

use super::{
    Admission, Owner,
    calls::{CallError, Ticket, check_time, check_times, rpc},
};
use crate::{CheckedSend, Datagram, Io, Received, SendRefusal, Server};

impl<D: Datagram> Owner<'_, D> {
    /// Runs due work, sends and a bounded receive turn.
    /// Returns true when idle polling can make progress.
    pub fn turn(&mut self) -> bool {
        self.pending_read = None;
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

    fn hint(&mut self, _kind: std::io::ErrorKind) {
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
        let cut = read.cut || read.len > PACKET_MAX;
        let bytes = bytes.get(..read.len).unwrap_or(&bytes);
        let sampled = self.clock.sample();
        let cutoff = self
            .send_limit
            .as_mut()
            .and_then(|limit| limit.check_time(sampled).err());
        let now = sampled.ok();
        let exhausted = self.before_drop(bytes, cut, now.filter(|_| cutoff.is_none()));
        if let Some(reason) = cutoff {
            self.stop(reason);
        }
        // Account for this read's sample before closing can take another. A
        // call that it ends is `Closed` by the veto of an exhausted count.
        if drained.is_some()
            && bytes.get(28..) == Some(self.question)
            && let (Some((connection, _)), Some(now), Ok(frame)) = (
                self.file_connection,
                now,
                Frame::decode_routed(bytes, read.peer),
            )
        {
            let sponsor = Sponsor {
                key: SponsorKey {
                    connection,
                    call: CallId(0),
                    local: read.local,
                    peer: read.peer,
                },
                accepted: Some(now.awake),
            };
            let _ = self.acceptor.read(read.local, frame, now, &[sponsor]);
            if let Some(ready) = self.acceptor.ready() {
                let mut answer = [0; PACKET_MAX];
                if let Ok(Some(len)) =
                    self.acceptor
                        .prepare(ready.id, now, Some(sponsor), &mut answer)
                {
                    let sent = self.send_once(
                        Server::File,
                        read.local,
                        read.peer,
                        answer.get(..len).unwrap_or_default(),
                    );
                    let _ = self.acceptor.sent(
                        ready.id,
                        matches!(
                            sent,
                            CheckedSend::Attempted {
                                result: Io::Accepted(()),
                                ..
                            }
                        ),
                    );
                }
            }
        }
        let result = self.route_read(read, bytes, cut, now, drained.is_some() || exhausted);
        if exhausted {
            self.enter_closing();
            self.retire_closing();
        }
        result
    }

    fn route_read(
        &mut self,
        read: Received,
        bytes: &[u8],
        cut: bool,
        now: Option<Stamp>,
        discard: bool,
    ) -> Result<Io<()>, NotSentCause> {
        let Some(now) = now else {
            self.fault();
            return Err(NotSentCause::ClockFailed);
        };
        // A cancel can fire while a turn reads. It ends the call, and what
        // the call sponsors, before the datagram is judged.
        self.apply_cancel(now);
        let incoming = bytes.get(21).is_some_and(|flags| flags & 1 != 0);
        let frame = if cut {
            Err(DropReason::TooLong)
        } else {
            Frame::decode_routed(bytes, read.peer)
        };
        match frame {
            Err(reason) => self.drop_packet(incoming, read.peer, now, reason),
            Ok(_) if read.local != self.local || discard => {
                self.drop_packet(incoming, read.peer, now, DropReason::Unmatched);
            }
            Ok(frame) if incoming => {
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
            Ok(_) => self.step(
                Input::Read {
                    local: read.local,
                    peer: read.peer,
                    bytes,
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

    fn before_drop(&mut self, bytes: &[u8], cut: bool, now: Option<Stamp>) -> bool {
        let exceptional = !cut
            && bytes
                .split_first_chunk::<HEADER_SIZE>()
                .is_some_and(|(head, body)| {
                    body == self.question
                        && Header::decode(head).is_ok_and(|head| {
                            head.service == ServiceId(1)
                                && head.security_index == 0
                                && head.starts_incoming()
                        })
                });
        if self.admission != Admission::Closed
            && (now.is_none()
                || (cut && !Header::has_type(bytes))
                || (Header::possible_initiator_data(bytes) && !exceptional))
        {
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

#[cfg(test)]
mod tests;
