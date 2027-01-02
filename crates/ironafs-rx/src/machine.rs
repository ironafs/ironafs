// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The outgoing call machine (rx.md, 5.6–5.7 and Q1). One owner
//! supplies time, applies permits and resolves each prepared send.

use alloc::collections::VecDeque;
use core::{mem, time::Duration};

use ironafs_budget::{Account, Allocation, ReserveError, SortedMap};
use ironafs_time::{AwakeInstant, BootInstant, MonotonicDeadline, Stamp};

use crate::packet::{
    self, ABORT, Body, DropReason, Frame, NUMBER_MAX, OutgoingAck, PACKET_MAX, PAYLOAD_MAX,
    PLAIN_ACK_SIZE, SendHeader,
};
use crate::{AddrFamily, ConnId, NullClass, Reply, ReplyEvidence, SecurityObject};

mod call;
mod counts;
mod types;

use call::Call;
pub use call::{Payload, deadline_failure, remaining};
pub use counts::{Counts, SourceCounts};
pub use types::*;

/// Maximum live and reserved connection identities.
pub const IDENTITIES: usize = 4096;
/// Maximum datagrams between send drains.
pub const READ_BATCH: usize = 64;
const PING_INTERVAL: Duration = Duration::from_millis(250);

struct Connection<'a> {
    open: Open,
    epoch: u32,
    id: u32,
    number: u32,
    serial: u32,
    last_ping: Option<AwakeInstant>,
    aborts: u64,
    call: Option<Call<'a>>,
}

impl<'a> Connection<'a> {
    fn count_abort(aborts: &mut u64) {
        *aborts = aborts.saturating_add(1);
    }

    fn header(&mut self) -> SendHeader {
        self.serial = packet::next_serial(self.serial);
        SendHeader {
            epoch: self.epoch,
            connection: self.id,
            call: self.number,
            serial: self.serial,
            service: self.open.service,
        }
    }

    fn evidence(&self, stamp: Stamp) -> ReplyEvidence {
        ReplyEvidence {
            family: self.open.local.0,
            local_generation: self.open.local.1,
            epoch: self.epoch,
            conn_id: self.id,
            call_number: self.number,
            security_index: NullClass.index(),
            security_level: NullClass.level(),
            received: Some(stamp),
        }
    }

    fn finish(
        &mut self,
        outcome: Outcome<'a>,
        acks: &mut VecDeque<QueuedAck>,
        sink: &mut Sink<'_, 'a>,
    ) {
        if let Some(call) = self.call.take() {
            if !matches!(outcome, Outcome::Completed(_)) {
                acks.retain(|ack| ack.call != call.id);
            }
            sink(Notice::Call(call.id, outcome));
        }
    }

    fn fail(&mut self, cause: Failure, acks: &mut VecDeque<QueuedAck>, sink: &mut Sink<'_, 'a>) {
        if let Some(call) = &self.call {
            self.finish(Outcome::Failed(cause, call.sent_any), acks, sink);
        }
    }

    fn queue_ack(
        &mut self,
        form: OutgoingAck,
        completion: bool,
        acks: &mut VecDeque<QueuedAck>,
    ) -> Result<(), Failure> {
        let header = self.header();
        let call = self.call.as_mut().ok_or(Failure::ProtocolViolation)?;
        let mut bytes = [0; PLAIN_ACK_SIZE];
        packet::encode_ack(header, form, &mut bytes).map_err(|_| Failure::ProtocolViolation)?;
        call.reply.delay = None;
        if acks.len() >= READ_BATCH + IDENTITIES {
            return Err(Failure::ProtocolViolation);
        }
        acks.try_reserve_exact(1)
            .map_err(|_| Failure::ProtocolViolation)?;
        acks.push_back(QueuedAck {
            open: self.open,
            call: call.id,
            bytes,
            completion: completion && matches!(form, OutgoingAck::Delay { .. }),
        });
        call.reply.last_ack_first = form.first_packet();
        Ok(())
    }
}

struct QueuedAck {
    open: Open,
    call: CallId,
    bytes: [u8; PLAIN_ACK_SIZE],
    completion: bool,
}

/// Bounded, deterministic state for one owner and one lab run.
#[derive(Default)]
pub struct Machine<'a> {
    live: SortedMap<u32, Connection<'a>>,
    handles: SortedMap<ConnId, u32>,
    // Includes the live pairs so retirement needs no allocation.
    pairs: SortedMap<(u32, u32), ()>,
    acks: VecDeque<QueuedAck>,
    action: Option<Send>,
    serial: u64,
    reads: usize,
    counts: Counts,
    safety: Option<Allocation<'a>>,
    account: Option<&'a Account>,
    live_charge: Option<Allocation<'a>>,
    #[cfg(test)]
    open_limits: Option<[usize; 3]>,
}

impl<'a> Machine<'a> {
    /// Starts with no connections, reservations or work.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Funds and allocates the ACK queue before the owner starts.
    /// Eligible calls use the same account for request and reply payload storage.
    /// The machine retains the receipt through teardown.
    ///
    /// # Errors
    ///
    /// Returns Busy if the queue is already allocated or if a live table was allocated or funding is refused.
    pub fn with_safety<'account>(
        self,
        account: &'account Account,
    ) -> Result<Machine<'account>, ReserveError>
    where
        'a: 'account,
    {
        let mut machine: Machine<'account> = self;
        if machine.safety.is_some() || machine.acks.capacity() != 0 || machine.live.capacity() != 0
        {
            return Err(ReserveError::Busy);
        }
        let (queue, charge) = account.fixed_queue(READ_BATCH + IDENTITIES)?;
        machine.acks = queue;
        machine.safety = Some(charge);
        machine.account = Some(account);
        Ok(machine)
    }

    /// Returns the run's counters.
    #[must_use]
    pub const fn counts(&self) -> &Counts {
        &self.counts
    }

    /// Records a drop made by the owner before this role's lookup.
    pub fn record_drop(&mut self, peer: crate::Peer, now: Stamp, reason: DropReason) {
        self.counts.drop_packet(peer.0.ip(), now.awake, reason);
    }

    /// Returns the matched ABORT count of a live connection.
    #[must_use]
    pub fn matched_aborts(&self, conn: ConnId) -> Option<u64> {
        Some(self.live.get(self.handles.get(&conn)?)?.aborts)
    }

    /// Whether the connection still has a live machine entry.
    #[must_use]
    pub fn is_open(&self, conn: ConnId) -> bool {
        self.handles.contains_key(&conn)
    }

    /// Whether all wire identities, including retired ones, are reserved.
    #[must_use]
    pub fn identities_spent(&self) -> bool {
        self.pairs.len() >= IDENTITIES
    }

    /// Earliest due instant on each clock. Ready sends can be drained at once.
    #[must_use]
    pub fn due(&self) -> (Option<BootInstant>, Option<AwakeInstant>) {
        let calls = || self.live.values().filter_map(|conn| conn.call.as_ref());
        let boot = calls()
            .filter_map(|call| call.deadline.boot_at().map(MonotonicDeadline::instant))
            .min();
        let awake = calls().flat_map(Call::awake_due).flatten().min();
        (boot, awake)
    }

    /// Whether the handed call on this connection has a pending or ready resend.
    #[must_use]
    pub fn resend_state(&self, handle: ConnId) -> Option<ResendState> {
        let call = self.live.get(self.handles.get(&handle)?)?.call.as_ref()?;
        call.first_sent?;
        let request = call.request.as_ref()?;
        if request.ready {
            Some(ResendState::Ready)
        } else {
            request.retry.map(|_| ResendState::Pending)
        }
    }

    /// Applies one owner input. The sink stages notices without re-entry.
    ///
    /// # Errors
    ///
    /// An outstanding send blocks all inputs. After a full read batch,
    /// a read waits until a drain reaches the end.
    pub fn step(
        &mut self,
        stamp: Option<Stamp>,
        input: Input<'_>,
        sink: &mut Sink<'_, 'a>,
    ) -> Result<(), DrainRequired> {
        if self.action.is_some()
            || (matches!(input, Input::Read { .. } | Input::ReadFrame { .. })
                && self.reads >= READ_BATCH)
        {
            return Err(DrainRequired);
        }
        let stamp = if matches!(input, Input::ClockFault) {
            None
        } else {
            stamp
        };
        match input {
            Input::Close(handle) => self.close(handle, sink),
            Input::Cancel(id) => {
                if let Some(conn) = self
                    .live
                    .values_mut()
                    .find(|conn| conn.call.as_ref().is_some_and(|call| call.id == id))
                {
                    conn.fail(Failure::Cancelled, &mut self.acks, sink);
                }
            }
            _ => {}
        }
        let read = match (&input, stamp) {
            (Input::Read { local, peer, bytes }, Some(now)) => {
                Some((*local, *peer, Frame::decode(bytes, *peer), now))
            }
            (Input::ReadFrame { local, frame }, Some(now)) => {
                Some((*local, frame.peer(), Ok(*frame), now))
            }
            _ => None,
        };
        // Count a valid ABORT on a call that time is about to remove.
        // This pre-check can neither accept the datagram nor end the call.
        if let Some((local, _, Ok(frame), now)) = read {
            self.count_overtaken_abort(local, frame, now);
        }
        self.expire(stamp, sink);
        match input {
            Input::Open(open, draw) => sink(Notice::Opened(open.handle, self.open(open, draw))),
            Input::Start(start) | Input::StartWithRequestResend(start) => {
                let resend = matches!(input, Input::StartWithRequestResend(_));
                if let Err(failure) = self.start(stamp, start, resend, sink) {
                    sink(Notice::Call(start.call, Outcome::Failed(failure, false)));
                }
            }
            Input::Read { .. } | Input::ReadFrame { .. } => {
                self.reads = self.reads.saturating_add(1);
                if let Some((local, peer, decoded, now)) = read
                    && let Err(reason) =
                        decoded.and_then(|frame| self.read(local, frame, now, sink))
                {
                    self.counts.drop_packet(peer.0.ip(), now.awake, reason);
                }
            }
            Input::Tick | Input::Writable => {
                if let Some(now) = stamp {
                    self.ready(now.awake, matches!(input, Input::Writable), sink);
                }
            }
            Input::Close(_) | Input::Cancel(_) | Input::ClockFault => {}
        }
        Ok(())
    }

    fn open(
        &mut self,
        mut open: Open,
        draw: &mut dyn FnMut(&mut [u8; 8]) -> bool,
    ) -> Result<(), OpenError> {
        open.peer = packet::normalize_peer(open.peer).map_err(|_| OpenError::BadEndpoint)?;
        if open.peer.0.is_ipv4() != (open.local.0 == AddrFamily::V4) {
            return Err(OpenError::BadEndpoint);
        }
        if self.handles.contains_key(&open.handle) {
            return Err(OpenError::DuplicateHandle);
        }
        if open.permit == 0 {
            return Err(OpenError::BadEndpoint);
        }
        if self.identities_spent() {
            self.counts.bound = self.counts.bound.saturating_add(1);
            return Err(OpenError::Bound);
        }
        for _ in 0..8 {
            let mut bytes = [0; 8];
            if !draw(&mut bytes) {
                return Err(OpenError::RandomFailed);
            }
            let ([epoch, id], []) = bytes.as_chunks::<4>() else {
                return Err(OpenError::RandomFailed);
            };
            let epoch = u32::from_be_bytes(*epoch) & NUMBER_MAX;
            let id = (u32::from_be_bytes(*id) & 0x3fff_ffff) << 2;
            if epoch != 0
                && id != 0
                && !self.live.contains_key(&id)
                && !self.pairs.contains_key(&(epoch, id))
            {
                let limits = [IDENTITIES; 3];
                #[cfg(test)]
                let limits = self.open_limits.unwrap_or(limits);
                let [live_limit, handles_limit, pairs_limit] = limits;
                let live_room = if let Some(account) = self.account {
                    self.live
                        .reserve_funded(live_limit, account, &mut self.live_charge)
                } else {
                    self.live.reserve_bounded(live_limit)
                };
                if live_room.is_err()
                    || self.handles.reserve_bounded(handles_limit).is_err()
                    || self.pairs.reserve_bounded(pairs_limit).is_err()
                {
                    return Err(OpenError::Allocation);
                }
                self.pairs.insert((epoch, id), ());
                self.handles.insert(open.handle, id);
                self.live.insert(
                    id,
                    Connection {
                        open,
                        epoch,
                        id,
                        number: 0,
                        serial: 0,
                        last_ping: None,
                        aborts: 0,
                        call: None,
                    },
                );
                return Ok(());
            }
        }
        self.counts.redraws = self.counts.redraws.saturating_add(1);
        Err(OpenError::Redraws)
    }

    fn close(&mut self, handle: ConnId, sink: &mut Sink<'_, 'a>) {
        if let Some(mut conn) = self
            .handles
            .remove(&handle)
            .and_then(|id| self.live.remove(&id))
        {
            conn.fail(Failure::Fenced, &mut self.acks, sink);
            self.acks.retain(|ack| ack.open.handle != handle);
        }
    }

    fn start(
        &mut self,
        stamp: Option<Stamp>,
        start: Start<'_>,
        resend: bool,
        sink: &mut Sink<'_, 'a>,
    ) -> Result<(), Failure> {
        if let Some(failure) = deadline_failure(start.deadline, stamp) {
            return Err(failure);
        }
        let id = *self
            .handles
            .get(&start.handle)
            .ok_or(Failure::StartRefused)?;
        if self
            .live
            .values()
            .filter_map(|conn| conn.call.as_ref())
            .any(|call| call.id == start.call)
        {
            return Err(Failure::StartRefused);
        }
        let conn = self.live.get_mut(&id).ok_or(Failure::StartRefused)?;
        if conn.call.is_some() {
            return Err(Failure::StartRefused);
        }
        let now = stamp.ok_or(Failure::DeadlineExceeded { clock_failed: true })?;
        if remaining(start.deadline, now) > Duration::from_mins(30) {
            return Err(Failure::DeadlineInvalid);
        }
        let timeout = start.timeout.unwrap_or(Duration::from_mins(1));
        if !(Duration::from_secs(10)..=Duration::from_mins(10)).contains(&timeout)
            || start.keepalive
            || start.request.is_empty()
            || start.request_cap > PAYLOAD_MAX
            || start.request.len() > start.request_cap
            || start.reply_cap > NUMBER_MAX as usize
        {
            return Err(Failure::StartRefused);
        }
        let Some(number) = conn.number.checked_add(1).filter(|&n| n <= NUMBER_MAX) else {
            self.close(start.handle, sink);
            return Err(Failure::StartRefused);
        };
        conn.call = Some(Call::new(start, timeout, resend, self.account)?);
        conn.number = number;
        Ok(())
    }

    fn ready(&mut self, now: AwakeInstant, writable: bool, sink: &mut Sink<'_, 'a>) {
        for conn in self.live.values_mut() {
            let Some(call) = &mut conn.call else { continue };
            call.wake_request(now, writable);
            if !writable && call.reply.delay.is_some_and(|at| now >= at) {
                let form = call.reply.delay_ack();
                if let Err(failure) = conn.queue_ack(form, false, &mut self.acks) {
                    conn.fail(failure, &mut self.acks, sink);
                }
            }
        }
    }

    fn lookup<'live>(
        live: &'live mut SortedMap<u32, Connection<'a>>,
        local: Local,
        frame: Frame<'_>,
    ) -> Result<&'live mut Connection<'a>, DropReason> {
        let head = frame.header();
        live.get_mut(&head.connection)
            .filter(|conn| {
                !head.from_initiator()
                    && conn.epoch == head.epoch
                    && conn.open.local == local
                    && conn.open.peer == frame.peer()
                    && conn.number == head.call
                    && conn
                        .call
                        .as_ref()
                        .is_some_and(|call| call.first_sent.is_some())
            })
            .ok_or(DropReason::Unmatched)
    }

    fn count_overtaken_abort(&mut self, local: Local, frame: Frame<'_>, now: Stamp) {
        if frame.header().packet_type == ABORT
            && let Ok(conn) = Self::lookup(&mut self.live, local, frame)
            && conn
                .call
                .as_ref()
                .and_then(|call| call.expired(Some(now)))
                .is_some()
            && matches!(frame.decode_body(NullClass), Ok(Body::Abort(_)))
        {
            Connection::count_abort(&mut conn.aborts);
        }
    }

    fn read(
        &mut self,
        local: Local,
        frame: Frame<'_>,
        now: Stamp,
        sink: &mut Sink<'_, 'a>,
    ) -> Result<(), DropReason> {
        let head = frame.header();
        let conn = Self::lookup(&mut self.live, local, frame)?;
        let body = frame.decode_body(NullClass)?;
        let via = conn.evidence(now);
        let service_mismatch = head.service != conn.open.service;
        let call = conn.call.as_mut().ok_or(DropReason::Unmatched)?;
        let (ack, outcome) = match body {
            Body::Ack(ack) => {
                call.accept_ack(ack)?;
                let ping_due = conn.last_ping.is_none_or(|last| {
                    now.awake
                        .checked_duration_since(last)
                        .is_some_and(|d| d >= PING_INTERVAL)
                });
                let form =
                    if ack.reason == 6 && head.requests_ack() && call.reply.empty() && ping_due {
                        conn.last_ping = Some(now.awake);
                        Some(OutgoingAck::PingResponse {
                            serial: head.serial,
                        })
                    } else {
                        None
                    };
                (form, None)
            }
            Body::Data(bytes) => {
                match call.reply.keep(head, bytes, now.awake, &mut call.request)? {
                    Err(failure) => {
                        conn.fail(failure, &mut self.acks, sink);
                        return Ok(());
                    }
                    Ok((kept, form)) => {
                        if kept {
                            call.first_unacked = 2;
                        }
                        let outcome = call.reply.complete().then(|| {
                            Outcome::Completed(Reply {
                                bytes: mem::take(&mut call.reply.prefix),
                                first_sent: call.first_sent,
                                via,
                            })
                        });
                        (form, outcome)
                    }
                }
            }
            Body::Abort(code) => {
                Connection::count_abort(&mut conn.aborts);
                (None, Some(Outcome::Aborted(code, via)))
            }
        };
        call.hear(now.awake);
        self.counts
            .mismatches(service_mismatch, head.security_index != NullClass.index());
        if let Some(ack) = ack
            && let Err(failure) = conn.queue_ack(ack, outcome.is_some(), &mut self.acks)
        {
            conn.fail(failure, &mut self.acks, sink);
        } else if let Some(outcome) = outcome {
            conn.finish(outcome, &mut self.acks, sink);
        }
        Ok(())
    }

    /// Prepares one send. Resolve its id with [`Self::sent`] before stepping
    /// or preparing another. Reaching the end of the drain allows more reads.
    pub fn next_send(
        &mut self,
        out: &mut [u8; PACKET_MAX],
        sink: &mut Sink<'_, 'a>,
    ) -> Option<Send> {
        if self.action.is_some() {
            return None;
        }
        let serial = self.serial.checked_add(1).unwrap_or(1);
        let id = SendId(serial);
        let action = if let Some(ack) = self.acks.pop_front() {
            out.get_mut(..PLAIN_ACK_SIZE)?.copy_from_slice(&ack.bytes);
            Send::new(id, ack.open, ack.call, SendKind::Ack, PLAIN_ACK_SIZE)
                .with_completion(ack.completion)
        } else {
            loop {
                let Some(conn) = self.live.values_mut().find(|conn| {
                    conn.call
                        .as_ref()
                        .and_then(|call| call.request.as_ref())
                        .is_some_and(|request| request.ready)
                }) else {
                    self.reads = 0;
                    return None;
                };
                let head = conn.header();
                let call = conn.call.as_ref()?;
                let request = call.request.as_ref()?;
                let retransmission = call.first_sent.is_some();
                if let Ok(len) =
                    packet::encode_request_data(head, &request.bytes, retransmission, out)
                {
                    break Send {
                        retransmission,
                        ..Send::new(id, conn.open, call.id, SendKind::Request, len)
                    };
                }
                conn.fail(Failure::ProtocolViolation, &mut self.acks, sink);
            }
        };
        self.serial = serial;
        self.action = Some(action);
        Some(action)
    }

    /// Whether a prepared send still has a call whose expiry is due.
    #[must_use]
    pub fn prepared_call_expired(&self, now: Stamp) -> bool {
        self.action.is_some_and(|action| {
            self.handles
                .get(&action.connection)
                .and_then(|id| self.live.get(id))
                .and_then(|conn| conn.call.as_ref())
                .is_some_and(|call| call.id == action.call && call.expired(Some(now)).is_some())
        })
    }

    /// Resolves a prepared send. A wrong id or result kind consumes nothing.
    ///
    /// ```compile_fail
    /// #![deny(unused_must_use)]
    /// use ironafs_rx::machine::{Machine, SendId, SendResult};
    ///
    /// fn ignore_resolution(machine: &mut Machine<'_>, id: SendId, result: SendResult) {
    ///     machine.sent(id, result, &mut |_| {});
    /// }
    /// ```
    #[must_use = "a rejected result leaves the prepared send outstanding"]
    pub fn sent(&mut self, id: SendId, result: SendResult, sink: &mut Sink<'_, 'a>) -> bool {
        let Some(action) = self.action.filter(|action| {
            action.id == id
                && action.kind == result.kind()
                && action.retransmission == matches!(result, SendResult::RequestResend(_))
        }) else {
            return false;
        };
        self.action = None;
        match result {
            SendResult::Request(result) => self.request_sent(action.connection, result, sink),
            SendResult::RequestResend(result) => {
                self.request_resent(action.connection, result, sink);
            }
            SendResult::Ack(_) => {}
        }
        true
    }

    fn request_sent(&mut self, handle: ConnId, result: RequestResult, sink: &mut Sink<'_, 'a>) {
        let Some(conn) = self
            .handles
            .get(&handle)
            .and_then(|id| self.live.get_mut(id))
        else {
            return;
        };
        let Some(call) = conn.call.as_mut() else {
            return;
        };
        let (failure, missing) = match result {
            RequestResult::Refused => (Some(Failure::Cancelled), false),
            RequestResult::Blocked(Some(now)) => {
                if let Some(request) = &mut call.request {
                    request.back_off(now);
                }
                return;
            }
            RequestResult::Blocked(None) => (deadline_failure(call.deadline, None), true),
            RequestResult::Accepted(bracket) | RequestResult::Uncertain(bracket) => {
                call.sent_any = true;
                let failure = bracket.failure(call.deadline);
                if failure.is_some() {
                    self.counts.late = self.counts.late.saturating_add(1);
                } else if let (Some(pre), Some(post)) = (bracket.pre, bracket.post) {
                    call.first_hand_off(pre, post.awake);
                }
                (failure, bracket.pre.is_none() || bracket.post.is_none())
            }
        };
        if let Some(failure) = failure {
            conn.fail(failure, &mut self.acks, sink);
        }
        if missing {
            self.expire(None, sink);
        }
    }

    fn request_resent(&mut self, handle: ConnId, result: ResendResult, sink: &mut Sink<'_, 'a>) {
        if !matches!(result, ResendResult::Refused) {
            self.counts.request_retransmits = self.counts.request_retransmits.saturating_add(1);
        }
        if matches!(result, ResendResult::Cutoff) {
            return;
        }
        let Some(request) = self
            .handles
            .get(&handle)
            .and_then(|id| self.live.get_mut(id))
            .and_then(|conn| conn.call.as_mut())
            .and_then(|call| call.request.as_mut())
        else {
            return;
        };
        request.ready = false;
        if let ResendResult::Attempted(post) = result {
            if let Some(now) = post {
                request.back_off(now);
            } else {
                self.expire(None, sink);
            }
        }
    }

    /// Applies call expiry observed at a send guard after resolving its
    /// action. This cannot wake a retry or run any other timer.
    ///
    /// # Errors
    ///
    /// A prepared send must be resolved first.
    pub fn expire_calls(
        &mut self,
        now: Stamp,
        sink: &mut Sink<'_, 'a>,
    ) -> Result<(), DrainRequired> {
        if self.action.is_some() {
            return Err(DrainRequired);
        }
        self.expire(Some(now), sink);
        Ok(())
    }

    fn expire(&mut self, stamp: Option<Stamp>, sink: &mut Sink<'_, 'a>) {
        for conn in self.live.values_mut() {
            if let Some(failure) = conn.call.as_ref().and_then(|call| call.expired(stamp)) {
                conn.fail(failure, &mut self.acks, sink);
            }
        }
    }
}

impl core::fmt::Debug for Machine<'_> {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        formatter.debug_struct("Machine").finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests;
