// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! One serial owner over the modeled socket and device, with a virtual clock.

use std::time::Duration;

use ironafs_test_support::Flag;
use ironafs_time::{
    AwakeInstant, BootInstant, ClockKind, Deadline, MonotonicDeadline, Stamp, Waited,
};

use super::{
    End, Event, MS, MountWake, REQUEST_TIME, ResultCode, SECOND, Site,
    rx::{self, Incoming, Outgoing},
    wire::{self, Datagram, DatagramFrame as _, Receive, Send, Wire},
};

const IDLE_SLICE: Duration = Duration::from_millis(250);
const HELPER_TIME: Duration = Duration::from_secs(30);
const DRAIN_MAX: usize = 1024;
const READ_BATCH: usize = 64;

#[derive(Clone, Copy, Debug)]
pub(super) enum Work {
    Read,
    Release,
    Forget,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Ticket {
    count: u64,
    period: u64,
    connection: u32,
    permit: u64,
    deadline: Deadline,
}

#[derive(Debug)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "rule 11: each flag represents a distinct request check"
)]
struct Pending {
    id: u64,
    work: Work,
    deadline: Option<Deadline>,
    earlier: Option<Ticket>,
    handed: Option<Ticket>,
    needs_drain: bool,
    crossed: bool,
    repeated: bool,
    right: bool,
    staged: Option<ResultCode>,
}

#[derive(Clone, Debug)]
pub(super) enum Inject {
    Stop(End),
    ClockFault(ClockKind),
    StopAndFault(End, ClockKind),
    PauseSignalThenFault(ClockKind),
    Advance(Duration),
    Suspend(Duration),
    Regress(ClockKind),
    WallJump,
    PermitLoss,
    DeviceEnd(End),
    Input(Receive),
}

#[derive(Debug)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "rule 11: independent device and policy inputs are scripted as flags"
)]
pub(super) struct Owner {
    pub wire: Wire,
    pub events: Vec<Event>,
    pub count: u64,
    pub period: u64,
    // ACK and callback fence. Post-write retirement belongs to the unmodeled kind calls.
    pub deferred: bool,
    pub closing_held: bool,
    pub short_write: bool,
    writes_accepted: bool,
    pub holds: (usize, usize),
    pub binding_live: bool,
    pub exit: Option<bool>,
    pub stop: Option<End>,
    outgoing: Option<Outgoing>,
    incoming: Incoming,
    acks: usize,
    outcome: Option<ResultCode>,
    connection: u32,
    pub(super) connection_live: bool,
    accepted: bool,
    pending: Option<Pending>,
    next_id: u64,
    next_call: u32,
    last: Stamp,
    reference: BootInstant,
    evidence: Option<Stamp>,
    idle_due: BootInstant,
    helper_due: Option<Duration>,
}

impl Owner {
    pub(super) fn new(seed: u64) -> Self {
        Self::startup(Wire::new(seed)).unwrap()
    }

    pub(super) fn startup(mut wire: Wire) -> Result<Self, End> {
        let last = wire.owner_sample().map_err(|_| End::Clock)?;
        if wire.wake == MountWake::Unsupported {
            return Err(End::UnsupportedWait);
        }
        let mut owner = Self {
            wire,
            events: Vec::new(),
            count: 0,
            period: 1,
            deferred: false,
            closing_held: false,
            short_write: false,
            writes_accepted: true,
            holds: (1, 1),
            binding_live: true,
            exit: None,
            stop: None,
            outgoing: None,
            incoming: Incoming::default(),
            acks: 0,
            outcome: None,
            connection: 0,
            connection_live: false,
            accepted: false,
            pending: None,
            next_id: 0,
            next_call: 0,
            last,
            reference: last.boot,
            evidence: None,
            idle_due: last.boot.checked_add(IDLE_SLICE).unwrap(),
            helper_due: None,
        };
        owner.open();
        Ok(owner)
    }

    pub(super) fn open(&mut self) {
        assert!(self.stop.is_none());
        self.connection += 1;
        self.connection_live = true;
        self.next_call = 0;
        self.deferred = false;
    }

    pub(super) fn retire(&mut self) {
        self.accepted = false;
        self.connection_live = false;
        self.outgoing = None;
        self.acks = 0;
        self.outcome = None;
        self.incoming.purge();
    }

    fn tick(&mut self, now: Stamp) {
        self.events.push(Event::Tick);
        self.incoming.tick(now);
        self.expire_outgoing(now);
        if self.outgoing.as_mut().is_some_and(|call| call.tick(now)) {
            self.acks += 1;
        }
    }

    fn expire_outgoing(&mut self, now: Stamp) {
        if let Some(call) = self.outgoing.as_ref().filter(|call| call.expired(now)) {
            if call.accepted {
                self.retire();
            } else {
                self.outgoing = None;
            }
            self.outcome = Some(ResultCode::TimedOut);
        } else if self.outgoing.is_none() && self.outcome.is_none() && self.staged().is_none() {
            self.outcome = self.deadline_result(now);
        }
    }

    fn stage(&mut self, now: Stamp) {
        let Some(outcome) = self.outcome.take() else {
            return;
        };
        let read = self.pending.as_ref().unwrap();
        let crossed = matches!(outcome, ResultCode::Value(_) | ResultCode::Absent(_))
            && read.handed != Some(self.ticket(read.deadline.unwrap()));
        let result = if rx::expired(read.deadline.unwrap(), now) {
            ResultCode::TimedOut
        } else if crossed || !self.connection_live || !self.wire.permits() {
            ResultCode::Stale
        } else {
            outcome
        };
        let read = self.pending.as_mut().unwrap();
        read.crossed = crossed;
        read.staged = Some(result);
        self.events.push(Event::Settled);
    }

    fn advance_count(&mut self) -> bool {
        let Some(next) = self.count.checked_add(1) else {
            return false;
        };
        self.count = next;
        self.events.push(Event::Counted);
        true
    }

    pub(super) fn route_changed(&mut self) {
        self.count_receive();
    }

    pub(super) fn location(&mut self, before: Option<u64>, after: Option<u64>) {
        if before
            .zip(after)
            .is_some_and(|(before, after)| before != after)
        {
            self.count_receive();
        }
    }

    fn fault(&mut self) {
        self.advance_count();
        self.outgoing = None;
        self.acks = 0;
        self.outcome = None;
        self.incoming.clock_fault();
        self.shutdown(End::Clock);
    }

    fn scripted(&mut self, site: Site) {
        self.events.push(Event::At(site));
        self.wire.at(site);
    }

    fn sample(&mut self, site: Site) -> Option<Stamp> {
        if self.stop.is_some() || self.exit.is_some() {
            return None;
        }
        let now = self.sample_input(site)?;
        if let Some(end) = self.wire.stop.take() {
            self.shutdown(end);
            return None;
        }
        Some(now)
    }

    fn sample_input(&mut self, site: Site) -> Option<Stamp> {
        match self.observe(site) {
            Ok(now) => Some(now),
            Err(End::Clock) => {
                self.fault();
                None
            }
            Err(end) => {
                self.shutdown(end);
                None
            }
        }
    }

    fn observe(&mut self, site: Site) -> Result<Stamp, End> {
        self.scripted(site);
        if self.wire.stop == Some(End::Cutoff) {
            return Err(End::Cutoff);
        }
        let now = self.wire.owner_sample().map_err(|_| End::Clock)?;
        let doubt = now.doubt.boot > self.last.doubt.boot;
        if doubt {
            self.evidence = None;
            self.reference = now.boot;
        }
        let gap = now
            .boot
            .checked_duration_since(
                self.reference.max(
                    self.evidence
                        .map_or(self.reference, |evidence| evidence.boot),
                ),
            )
            .is_some_and(|age| age >= SECOND);
        if gap {
            self.reference = now.boot;
        }
        if ((doubt || now.episodes > self.last.episodes) && !self.advance_count())
            || (gap && !self.advance_count())
        {
            return Err(End::Exhausted);
        }
        self.last = now;
        Ok(now)
    }

    fn fresh(&self, now: Stamp) -> bool {
        self.evidence
            .is_some_and(|stamp| Self::current_evidence(stamp, now))
    }

    pub(super) fn current_evidence(stamp: Stamp, now: Stamp) -> bool {
        now.doubt.boot == stamp.doubt.boot
            && now
                .boot
                .checked_duration_since(stamp.boot)
                .is_some_and(|age| age < SECOND)
    }

    fn eligible(&self) -> bool {
        self.stop.is_none()
            && self.accepted
            && self.connection_live
            && self.wire.permits()
            && !self.deferred
    }

    #[expect(
        clippy::disallowed_methods,
        reason = "rule 7: the model samples once at device arrival"
    )]
    pub(super) fn begin(&mut self, work: Work, planned: bool) {
        if self.stop.is_some() || self.exit.is_some() {
            return;
        }
        assert!(self.pending.is_none());
        self.wire.request(self.next_id + 1, work);
        let deadline = if matches!(work, Work::Read) {
            let Some(now) = self.sample_input(Site::Device) else {
                return;
            };
            if !self.connection_live && self.wire.stop.is_none() && self.wire.permits() {
                self.open();
            }
            self.wire.record(wire::Observation::CoreEntered);
            Some(Deadline::boot_after(&now, &now, REQUEST_TIME).unwrap())
        } else {
            None
        };
        self.next_id += 1;
        self.pending = Some(Pending {
            id: self.next_id,
            work,
            deadline,
            earlier: deadline
                .filter(|_| planned)
                .map(|deadline| self.ticket(deadline)),
            handed: None,
            needs_drain: !planned && deadline.is_some(),
            crossed: false,
            repeated: false,
            right: true,
            staged: None,
        });
        if let Some(end) = self.wire.stop.take_if(|_| deadline.is_some()) {
            self.shutdown(end);
        } else {
            self.arm_helper();
        }
    }

    fn arm_helper(&mut self) {
        self.helper_due = self.wire.helper_awake.checked_add(HELPER_TIME);
    }

    pub(super) fn revoke_right(&mut self) {
        self.pending.as_mut().unwrap().right = false;
    }

    fn ticket(&self, deadline: Deadline) -> Ticket {
        Ticket {
            count: self.count,
            period: self.period,
            connection: self.connection,
            permit: u64::from(self.wire.permits()),
            deadline,
        }
    }

    pub(super) fn receive(&mut self) -> Option<bool> {
        let closing = self.stop.is_some() && self.closing_held && self.exit.is_none();
        let pre = if closing {
            self.sample_input(Site::Receive)?
        } else {
            self.sample(Site::Receive)?
        };
        self.events.push(Event::Receive);
        let input = self.wire.pop();
        let now = self.sample_input(Site::Received)?;
        self.wire.require_sites(&[Site::Received]);
        match &input {
            Some(Receive::Error(_)) => self.count_receive()?,
            Some(Receive::Packet(datagram)) => {
                if datagram.report.is_some() {
                    self.count_receive()?;
                }
                if wire::counts(datagram) {
                    self.count_receive()?;
                }
            }
            _ => {}
        }
        if let Some(end) = self.wire.stop.take() {
            self.shutdown(end);
            return None;
        }
        match input {
            None => {
                if pre.doubt.boot == now.doubt.boot {
                    self.evidence = Some(pre);
                }
                self.events.push(Event::Empty);
                Some(true)
            }
            Some(input) => {
                if let Receive::Packet(datagram) = input
                    && !closing
                {
                    self.route(now, &datagram);
                }
                Some(false)
            }
        }
    }

    fn count_receive(&mut self) -> Option<()> {
        if self.advance_count() {
            Some(())
        } else {
            self.shutdown(End::Exhausted);
            None
        }
    }

    fn route(&mut self, now: Stamp, datagram: &Datagram) {
        self.expire_outgoing(now);
        self.events.push(Event::Routed);
        let handled = datagram.peer == wire::SERVER
            && datagram.frame().is_some_and(|frame| {
                if frame.flags & 1 != 0 {
                    self.incoming.read(frame, now, self.eligible())
                } else if let Some((ack, outcome)) = self
                    .outgoing
                    .as_mut()
                    .and_then(|call| call.read(frame, now))
                {
                    self.acks += usize::from(ack);
                    if let Some(outcome) = outcome {
                        self.outgoing = None;
                        self.outcome = Some(outcome);
                    }
                    true
                } else {
                    false
                }
            });
        if !handled {
            self.events.push(Event::Dropped);
        }
    }

    /// The owner drains ACKs independently of empty-receive evidence.
    /// Only a first hand-off and an idle reply need that evidence.
    fn drain_sends(&mut self, ready: bool) {
        if self.deferred {
            self.acks = 0;
        }
        while self.acks != 0 {
            let Some(now) = self.sample(Site::Ack) else {
                return;
            };
            if !self.wire.permits() {
                self.shutdown(End::Policy);
                return;
            }
            self.expire_outgoing(now);
            if self.acks == 0 {
                break;
            }
            self.events.push(Event::Ack);
            self.wire.record(wire::Observation::Sent);
            self.acks -= 1;
        }
        if !ready {
            return;
        }
        if self.outgoing.is_none()
            && self.outcome.is_none()
            && let Some(read) = &self.pending
            && matches!(read.work, Work::Read)
            && read.staged.is_none()
        {
            self.next_call += 1;
            let key = [1, self.connection * 4, self.next_call];
            self.outgoing = Some(Outgoing::new(key, read.deadline.unwrap()));
        }
        if self
            .outgoing
            .as_ref()
            .is_some_and(|call| !call.accepted && call.retry.is_none())
        {
            self.events.push(Event::Draw);
            if let Some(now) = self.sample(Site::First) {
                self.first(now);
            }
        }
    }

    fn first(&mut self, now: Stamp) {
        if !self.wire.permits() {
            self.shutdown(End::Policy);
            return;
        }
        let read = self.pending.as_ref().unwrap();
        let ticket = self.ticket(read.deadline.unwrap());
        let refusal = if let Some(error) = self.deadline_result(now) {
            Some(error)
        } else if !self.connection_live || read.earlier.is_some_and(|earlier| earlier != ticket) {
            Some(ResultCode::Stale)
        } else if !self.fresh(now) {
            Some(ResultCode::SocketGap)
        } else {
            None
        };
        let read = self.pending.as_mut().unwrap();
        if let Some(refusal) = refusal {
            read.staged = Some(refusal);
            self.outgoing = None;
            return;
        }
        let call = self.outgoing.as_mut().unwrap();
        if !self.wire.handed(read.id, call.key) {
            self.events.push(Event::FirstBlocked);
            call.retry = now.awake.checked_add(SECOND);
            return;
        }
        self.events.push(Event::Handed(read.id));
        read.handed = Some(ticket);
        self.accepted = true;
        call.accepted = true;
    }

    pub(super) fn incoming(&mut self) -> bool {
        if self.stop.is_some() || !self.incoming.ready() {
            return false;
        }
        let Some(now) = self.sample(Site::Incoming) else {
            return true;
        };
        if !self.wire.permits() {
            self.shutdown(End::Policy);
            return true;
        }
        self.tick(now);
        if !self.fresh(now) {
            self.incoming.refuse();
            return true;
        }
        let allowed = self.eligible();
        let accepted = self.wire.blocked != Some(Send::Reply);
        if let Some(len) = self.incoming.attempt(now, allowed, accepted) {
            if !accepted {
                self.wire.blocked = None;
            }
            self.events.push(Event::ReplyAttempt(len, accepted));
            if accepted {
                self.wire.record(wire::Observation::Sent);
            }
            self.sample(Site::Received);
        }
        true
    }

    pub(super) fn turn(&mut self) {
        if self.pending.as_ref().is_some_and(|read| read.needs_drain) {
            let Some(now) = self.sample(Site::Entry) else {
                return;
            };
            self.tick(now);
            let result = self.outcome.take().or_else(|| self.request_drain(None));
            self.outcome = None;
            if self.stop.is_some() {
                return;
            }
            let read = self.pending.as_mut().unwrap();
            read.needs_drain = false;
            read.staged = result;
            if result.is_some() {
                return;
            }
        }
        let mut received = 0;
        let mut empty = false;
        let mut batch_was_ready = false;
        loop {
            let Some(now) = self.sample(Site::Entry) else {
                return;
            };
            self.tick(now);
            let ready = self.fresh(now);
            self.drain_sends(ready);
            if self.stop.is_some() {
                return;
            }
            let attempted = ready && self.incoming();
            if self.stop.is_some() {
                return;
            }
            self.stage(self.last);
            if attempted
                || empty
                || received == DRAIN_MAX
                || batch_was_ready
                || self.staged().is_some()
            {
                return;
            }
            batch_was_ready = ready;
            for _ in 0..READ_BATCH.min(DRAIN_MAX - received) {
                let Some(would_block) = self.receive() else {
                    return;
                };
                if would_block {
                    empty = true;
                    break;
                }
                received += 1;
                let (boot, awake) = self.outgoing.as_ref().map_or((None, None), Outgoing::due);
                if self.outcome.is_some()
                    || (ready && self.incoming.ready())
                    || boot
                        .into_iter()
                        .chain(self.incoming.due())
                        .any(|due| due <= self.last.boot)
                    || awake.is_some_and(|due| due <= self.last.awake)
                {
                    break;
                }
            }
        }
    }

    pub(super) fn staged(&self) -> Option<ResultCode> {
        self.pending.as_ref()?.staged
    }

    fn deadline_result(&self, now: Stamp) -> Option<ResultCode> {
        rx::expired(self.pending.as_ref()?.deadline?, now).then_some(ResultCode::TimedOut)
    }

    /// Final drain suppresses all output through the one device write.
    pub(super) fn claim(&mut self) {
        let Some(now) = self.sample(Site::Settle) else {
            return;
        };
        self.wire.record(wire::Observation::Checking);
        let mut result = self.deadline_result(now).or(self.staged()).unwrap();
        if matches!(result, ResultCode::Value(_) | ResultCode::Absent(_)) {
            result = self.request_drain(Some(result)).unwrap();
        } else if !self.wire.permits() {
            self.shutdown(End::Policy);
            return;
        }
        if self.stop.is_none() {
            let read = self.pending.take().unwrap();
            let result = if result == ResultCode::SocketGap {
                ResultCode::Stale
            } else {
                result
            };
            self.wire.claim(result);
            self.scripted(Site::Write);
            if self.wire.stop == Some(End::Cutoff) {
                self.shutdown(End::Cutoff);
                return;
            }
            let accepted = self.write(read.id, result);
            if let Some(end) = self.wire.stop.take() {
                self.shutdown(end);
            } else if accepted {
                self.helper_due = None;
            } else {
                self.shutdown(End::DeviceError);
            }
        }
    }

    fn request_drain(&mut self, result: Option<ResultCode>) -> Option<ResultCode> {
        // No call can still be producing ACKs during either request drain.
        for read in 1..=DRAIN_MAX {
            let Some(empty) = self.receive() else {
                return Some(ResultCode::Stale);
            };
            if empty || read % READ_BATCH == 0 {
                let site = if result.is_some() {
                    self.wire.at(Site::ClaimBatch(read));
                    Site::Claim
                } else {
                    Site::Entry
                };
                let Some(now) = self.sample(site) else {
                    return Some(ResultCode::Stale);
                };
                if !self.wire.permits() {
                    self.shutdown(End::Policy);
                    return Some(ResultCode::Stale);
                }
                if let Some(error) = self.deadline_result(now) {
                    return Some(error);
                }
                let pending = self.pending.as_ref().unwrap();
                let ticket = self.ticket(pending.deadline.unwrap());
                if result.is_some()
                    && (pending.handed != Some(ticket)
                        || pending.earlier.is_some_and(|prior| prior != ticket)
                        || !self.connection_live)
                {
                    return Some(ResultCode::Stale);
                }
                if !empty && read == DRAIN_MAX {
                    return Some(ResultCode::Stale);
                }
                if empty {
                    result?;
                    if !self.fresh(now) || !self.binding_live {
                        return Some(ResultCode::Stale);
                    }
                    if !pending.right {
                        return Some(ResultCode::Access);
                    }
                    return result;
                }
            }
        }
        Some(ResultCode::Stale)
    }

    /// The startup root validation can repeat once after a crossed reply,
    /// keeping the original request and deadline.
    pub(super) fn repeat_opening(&mut self) {
        let read = self.pending.as_mut().unwrap();
        assert!(read.crossed && !read.repeated);
        read.repeated = true;
        read.crossed = false;
        read.staged = None;
        read.handed = None;
        self.wire.record(wire::Observation::DiscardFileAttempt);
        self.turn();
    }

    pub(super) fn boot_deadline(&self) -> BootInstant {
        self.pending
            .as_ref()
            .unwrap()
            .deadline
            .unwrap()
            .boot_at()
            .unwrap()
            .instant()
    }

    pub(super) fn request_id(&self) -> u64 {
        self.pending.as_ref().unwrap().id
    }

    pub(super) fn device_end(&mut self, end: End) {
        self.wire.inject(Inject::DeviceEnd(end));
        self.idle_turn();
    }

    pub(super) fn idle_turn(&mut self) {
        self.turn();
        let Some(now) = self.sample(Site::Device) else {
            return;
        };
        if let Some(end) = self.wire.device_end {
            self.shutdown(end);
            return;
        }
        self.schedule_idle_receive(now.boot);
        self.closing_timeout();
    }

    pub(super) fn wait(&mut self, no_progress: bool, boot_due: Option<BootInstant>) {
        let previous = self.last;
        let Some(now) = self.sample(Site::BeforeWait) else {
            return;
        };
        if now.doubt != previous.doubt || now.episodes != previous.episodes {
            self.dispatch();
            return;
        }
        if self.pending.is_none() && self.idle_due <= now.boot.checked_add(MS).unwrap() {
            self.dispatch();
            return;
        }
        let (rx_boot, rx_awake) = self.outgoing.as_ref().map_or((None, None), Outgoing::due);
        let boot = boot_due
            .into_iter()
            .chain(rx_boot)
            .chain(self.incoming.due())
            .chain(
                self.pending
                    .as_ref()
                    .and_then(|r| r.deadline?.boot_at().map(MonotonicDeadline::instant)),
            )
            .chain(self.pending.is_none().then_some(self.idle_due))
            .min();
        let cap = if self.pending.is_none() {
            IDLE_SLICE
        } else {
            MS
        };
        let (kind, left) = interval(now, boot, rx_awake, cap);
        if left.is_zero() {
            self.dispatch();
            return;
        }
        let wake = if left < MS || no_progress {
            // With a request in hand this models the active call's short paced
            // wait. An idle owner has no request or ticket at its pause.
            self.short_pause(boot, rx_awake);
            MountWake::Timeout
        } else {
            let interval = u64::try_from(left.as_millis()).unwrap();
            self.events.push(Event::Wait(kind, interval * 1_000_000));
            self.scripted(Site::DuringWait);
            let wake = std::mem::take(&mut self.wire.wake);
            if wake == MountWake::Timeout && self.wire.stop.is_none() {
                self.wire.advance(Duration::from_millis(interval));
            }
            wake
        };
        if self.sample(Site::AfterWait).is_some() {
            match wake {
                MountWake::Unsupported => self.shutdown(End::UnsupportedWait),
                MountWake::Failed(failure) => self.shutdown(End::WaitFailed(failure)),
                MountWake::Device | MountWake::DeviceError | MountWake::DeviceHangup
                    if self.pending.is_none() =>
                {
                    self.idle_turn();
                }
                _ => self.dispatch(),
            }
        }
    }

    fn dispatch(&mut self) {
        self.turn();
        if self.pending.is_none() && self.stop.is_none() {
            self.schedule_idle_receive(self.last.boot);
        }
    }

    fn schedule_idle_receive(&mut self, boot: BootInstant) {
        if self.idle_due <= boot.checked_add(MS).unwrap() {
            self.idle_due = boot.checked_add(IDLE_SLICE).unwrap();
        }
    }

    #[expect(
        clippy::disallowed_methods,
        reason = "rule 7: the model pause samples and keeps its own deadline"
    )]
    fn short_pause(&mut self, boot: Option<BootInstant>, awake: Option<AwakeInstant>) {
        let previous = self.last;
        self.scripted(Site::Pause);
        if self.wire.stop == Some(End::Cutoff) {
            self.shutdown(End::Cutoff);
            return;
        }
        let Ok(now) = self.wire.owner_sample() else {
            self.fault();
            return;
        };
        if self.wire.stop.is_some() {
            return;
        }
        let (kind, interval) = interval(now, boot, awake, MS);
        if now.doubt != previous.doubt
            || now.episodes != previous.episodes
            || interval.is_zero()
            || (self.pending.is_none() && self.idle_due <= now.boot.checked_add(MS).unwrap())
        {
            return;
        }
        let deadline = if kind == ClockKind::Boot {
            Deadline::boot_after(&now, &now, interval)
        } else {
            Deadline::awake_after(&now, &now, interval)
        }
        .unwrap();
        self.events
            .push(Event::Wait(kind, interval.as_nanos().try_into().unwrap()));
        self.scripted(Site::DuringWait);
        if self.wire.stop == Some(End::Cutoff) {
            self.shutdown(End::Cutoff);
            return;
        }
        let cancel = Flag::default();
        if self.wire.stop.is_some() {
            cancel.fire();
        }
        let result = self.wire.wait(&deadline, &cancel);
        self.events.push(Event::PauseEnded(result));
        if result == Waited::ClockFailed {
            self.fault();
        }
    }

    pub(super) fn shutdown(&mut self, end: End) {
        if self.exit.is_some() {
            return;
        }
        if end == End::Cutoff {
            self.stop = Some(end);
            self.wire.record(wire::Observation::Cutoff);
            self.events.push(Event::Stop(end));
            self.abort();
            return;
        }
        if let Some(prior) = self.stop {
            if end.rank() > prior.rank() {
                self.stop = Some(end);
                self.wire.record(wire::Observation::TerminalStop);
            }
            return;
        }
        let end = if !end.terminal()
            && (self.count.checked_add(2).is_none() || self.period == u64::MAX)
        {
            End::Exhausted
        } else {
            end
        };
        self.stop = Some(end);
        self.wire.record(if end.terminal() {
            wire::Observation::TerminalStop
        } else {
            wire::Observation::Stop
        });
        self.events.push(Event::Stop(end));
        self.advance_count();
        self.arm_helper();
        self.events.push(Event::Closing);
        let period = self.period.checked_add(1);
        let clean = self.advance_count() && period.is_some();
        if let Some(period) = period {
            self.period = period;
        }
        if self.closing_held {
            return;
        }
        self.events.push(Event::Revoked);
        self.retire();
        self.events.extend([Event::Purged, Event::SocketClosed]);
        if let Some(read) = self.pending.take()
            && !end.terminal()
        {
            let error = if read
                .deadline
                .is_some_and(|deadline| rx::expired(deadline, self.last))
            {
                ResultCode::TimedOut
            } else if end == End::Policy {
                ResultCode::Stale
            } else {
                ResultCode::Interrupted
            };
            match read.work {
                Work::Read => {
                    self.write(read.id, error);
                }
                Work::Release => {
                    self.events.push(Event::Released);
                    self.write(read.id, ResultCode::Released);
                }
                Work::Forget => {
                    self.events.push(Event::Forgotten);
                }
            }
        }
        self.finish(clean && matches!(end, End::Zero | End::NoDevice));
    }

    pub(super) fn closing_timeout(&mut self) {
        if self.exit.is_none()
            && self
                .helper_due
                .is_some_and(|due| self.wire.helper_awake >= due)
        {
            self.abort();
        }
    }

    fn abort(&mut self) {
        self.exit = Some(false);
        self.events.push(Event::Exit(false));
    }

    fn write(&mut self, id: u64, result: ResultCode) -> bool {
        self.events.push(Event::Write(id, result));
        let accepted = self.wire.write(id, result, self.short_write);
        self.writes_accepted &= accepted;
        accepted
    }

    pub(super) fn incoming_live(&self) -> bool {
        self.incoming.due().is_some()
    }

    pub(super) fn rx_state(&self) -> (bool, usize, bool) {
        (self.outgoing.is_some(), self.acks, self.incoming.ready())
    }

    fn finish(&mut self, success: bool) {
        let success = success && self.writes_accepted;
        self.holds = (0, 0);
        self.events
            .extend([Event::HoldsReleased, Event::Exit(success)]);
        self.exit = Some(success);
    }
}

fn interval(
    now: Stamp,
    boot: Option<BootInstant>,
    awake: Option<AwakeInstant>,
    cap: Duration,
) -> (ClockKind, Duration) {
    boot.map(|at| {
        (
            ClockKind::Boot,
            at.checked_duration_since(now.boot).unwrap_or_default(),
        )
    })
    .into_iter()
    .chain(awake.map(|at| {
        (
            ClockKind::Awake,
            at.checked_duration_since(now.awake).unwrap_or_default(),
        )
    }))
    .chain([(ClockKind::Awake, cap)])
    .min_by_key(|&(_, left)| left)
    .unwrap()
}

#[test]
fn pause_counts_changes_at_the_owner_return_sample() {
    for count in [0, u64::MAX - 1] {
        let mut owner = Owner::new(66);
        owner.turn();
        owner.count = count;
        owner.wire.action = Some((Site::Pause, Inject::WallJump));
        owner.short_pause(None, None);
        owner.wire.action = Some((Site::AfterWait, Inject::WallJump));

        assert!(owner.sample(Site::AfterWait).is_some());
        assert_eq!(owner.count, count + 1);
        assert_eq!(owner.stop, None);
    }
}

#[test]
fn pause_signal_yields_to_fault_at_the_owner_return_sample() {
    let mut owner = Owner::new(66);
    owner.turn();
    owner.wire.action = Some((Site::Pause, Inject::PauseSignalThenFault(ClockKind::Awake)));
    owner.wait(true, None);

    assert!(owner.wire.action.is_none());
    assert!(owner.events.contains(&Event::At(Site::AfterWait)));
    assert_eq!(owner.stop, Some(End::Clock));
}
