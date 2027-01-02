// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The outgoing-call oracle shared by the seeded test and the fuzz target.

use std::collections::{BTreeMap, VecDeque};
use std::net::{IpAddr, SocketAddr, SocketAddrV6};
use std::time::Duration;

use ironafs_rx::machine::{
    AckResult, Bracket, CallId, DrainRequired, Failure, Input, Local, Machine, Notice, Open,
    Outcome, RequestResult, Send, SendKind, SendResult, SourceCounts, Start,
};
use ironafs_rx::packet::{Body, DropReason, Frame, PACKET_MAX};
use ironafs_rx::{
    AddrFamily, ConnId, EndpointGeneration, NullClass, Peer, Reply, ReplyEvidence, SecurityLevel,
    ServiceId,
};
use ironafs_time::{AwakeInstant, Deadline, Stamp};

pub(super) use super::support::stamp;

#[path = "machine_invariants/call.rs"]
mod call;
#[path = "machine_invariants/script.rs"]
mod script;
#[cfg(test)]
#[path = "machine_invariants/tests.rs"]
mod tests;

use call::{Ack, Call, Data, Limit, Request};
pub(super) use script::check_input;

const DROP_REASONS: [DropReason; 17] = [
    DropReason::TooLong,
    DropReason::TooShort,
    DropReason::MappedSource,
    DropReason::BadSource,
    DropReason::UnknownType,
    DropReason::UnusedType,
    DropReason::BadContext,
    DropReason::Jumbo,
    DropReason::Unmatched,
    DropReason::AckShort,
    DropReason::AckTrailerCount,
    DropReason::AbortLength,
    DropReason::BadSequence,
    DropReason::EmptyData,
    DropReason::AckInvalid,
    DropReason::AckBackwards,
    DropReason::AfterLast,
];

pub(super) fn draw_pair(epoch: u32, id: u32) -> impl FnMut(&mut [u8; 8]) -> bool {
    move |bytes| {
        let (first, second) = bytes.split_at_mut(4);
        first.copy_from_slice(&epoch.to_be_bytes());
        second.copy_from_slice(&id.to_be_bytes());
        true
    }
}

#[expect(
    clippy::disallowed_methods,
    reason = "rule 7: both samples are supplied by the script"
)]
fn start(site: &Site, call: u64, cap: usize, now: Stamp) -> Option<Start<'static>> {
    let duration = Duration::from_secs(20);
    let deadline = match site.open.local.0 {
        AddrFamily::V4 => Deadline::boot_after(&now, &now, duration),
        AddrFamily::V6 => Deadline::awake_after(&now, &now, duration),
    }
    .ok()?;
    Some(Start {
        handle: site.open.handle,
        call: CallId(call),
        request: b"x",
        request_cap: 1,
        reply_cap: cap,
        deadline,
        timeout: Some(Duration::from_secs(10)),
        keepalive: false,
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Datagram {
    open: ConnId,
    local: Local,
    peer: Peer,
    permit: u64,
    call: CallId,
    kind: SendKind,
    bytes: Vec<u8>,
}

struct Site {
    open: Open,
    active: bool,
    epoch: u32,
    id: u32,
    number: u32,
    serial: u32,
    aborts: u64,
    last_ping: Option<AwakeInstant>,
    call: Option<Call>,
}

impl Site {
    fn new(family: AddrFamily) -> Self {
        let (word, address) = match family {
            AddrFamily::V4 => (1, SocketAddr::from(([192, 0, 2, 1], 7000))),
            AddrFamily::V6 => (
                2,
                SocketAddr::V6(SocketAddrV6::new(
                    [0x2001, 0xdb8, 0, 0, 0, 0, 0, 1].into(),
                    7001,
                    0,
                    3,
                )),
            ),
        };
        Self {
            open: Open {
                handle: ConnId(u64::from(word)),
                local: (family, EndpointGeneration(u64::from(word))),
                peer: Peer(address),
                service: ServiceId(1),
                permit: u64::from(word),
            },
            active: true,
            epoch: word,
            id: word * 4,
            number: 0,
            serial: 0,
            aborts: 0,
            last_ping: None,
            call: None,
        }
    }

    fn packet(&self, kind: u8, flags: u8, sequence: u32, serial: u32, body: &[u8]) -> Vec<u8> {
        super::support::datagram(
            [self.epoch, self.id, self.number, sequence, serial],
            kind,
            flags,
            self.open.service,
            body,
        )
    }

    fn outgoing(&mut self, call: CallId, ack: Option<Ack>) -> Datagram {
        self.serial += 1;
        let (kind, bytes) = ack.map_or_else(
            || (SendKind::Request, self.packet(1, 5, 1, self.serial, b"x")),
            |ack| {
                (
                    SendKind::Ack,
                    self.packet(2, 0x21, 0, self.serial, &ack.body()),
                )
            },
        );
        Datagram {
            open: self.open.handle,
            local: self.open.local,
            peer: self.open.peer,
            permit: self.open.permit,
            call,
            kind,
            bytes,
        }
    }

    fn queue_ack(&mut self, ack: Ack, queued: &mut VecDeque<Datagram>) {
        if let Some(call) = &mut self.call {
            call.delay = None;
            call.reported_prefix = ack.first - 1;
            let id = call.id;
            queued.push_back(self.outgoing(id, Some(ack)));
        }
    }

    fn via(&self, stamp: Stamp) -> ReplyEvidence {
        ReplyEvidence {
            family: self.open.local.0,
            local_generation: self.open.local.1,
            epoch: self.epoch,
            conn_id: self.id,
            call_number: self.number,
            security_index: 0,
            security_level: SecurityLevel::None,
            received: Some(stamp),
        }
    }
}

#[derive(Default)]
struct Accounting {
    drops: [u64; DROP_REASONS.len()],
    sources: BTreeMap<IpAddr, (u64, u64, SourceCounts)>,
    late: u64,
    service: u64,
    security: u64,
}

impl Accounting {
    fn drop(&mut self, peer: Peer, at: Stamp, reason: DropReason) {
        let ip = peer.0.ip();
        if reason == DropReason::Unmatched
            && (self.sources.len() < 256 || self.sources.contains_key(&ip))
        {
            let second = at.awake.as_nanos() / 1_000_000_000;
            let (bucket, previous, counts) = self.sources.entry(ip).or_default();
            if second > *bucket {
                *bucket = second;
                *previous = counts.unmatched;
            }
            if counts.unmatched - *previous == 100 {
                counts.over_rate += 1;
            } else {
                counts.unmatched += 1;
            }
        } else if let Some(count) = self.drops.get_mut(reason as usize) {
            *count += 1;
        }
    }
}

struct Run {
    machine: Machine<'static>,
    sites: [Site; 2],
    queued: VecDeque<Datagram>,
    pending: Option<(Datagram, Send)>,
    notices: Vec<Notice<'static>>,
    observed: Vec<Notice<'static>>,
    counts: Accounting,
    reads: usize,
}

impl Run {
    fn new(cap: usize) -> Self {
        let mut run = Self {
            machine: Machine::new(),
            sites: [Site::new(AddrFamily::V4), Site::new(AddrFamily::V6)],
            queued: VecDeque::new(),
            pending: None,
            notices: Vec::new(),
            observed: Vec::new(),
            counts: Accounting::default(),
            reads: 0,
        };
        for site in &run.sites {
            let mut draw = draw_pair(site.epoch, site.id / 4);
            assert_eq!(
                run.machine.step(
                    Some(stamp(0)),
                    Input::Open(site.open, &mut draw),
                    &mut |n| run.observed.push(n)
                ),
                Ok(())
            );
            run.notices.push(Notice::Opened(site.open.handle, Ok(())));
        }
        run.check();
        for i in 0..2 {
            if let Some(site) = run.sites.get(i)
                && let Some(start) = start(site, site.open.handle.0, cap, stamp(0))
            {
                run.step(Some(stamp(0)), Input::Start(start));
            }
        }
        run
    }

    #[track_caller]
    fn check(&mut self) {
        assert_eq!(self.observed, self.notices);
        self.observed.clear();
        self.notices.clear();

        let mut boot = Vec::new();
        let mut awake = Vec::new();
        for site in &self.sites {
            assert_eq!(
                self.machine.matched_aborts(site.open.handle),
                site.active.then_some(site.aborts)
            );
            if let Some(call) = &site.call {
                match call.limit {
                    Limit::Boot(at, _) => boot.push(at),
                    Limit::Awake(at, _) => awake.push(at),
                }
                awake.extend([call.hearing, call.delay].into_iter().flatten());
                if let Request::Wait(at) = call.request {
                    awake.push(at);
                }
            }
        }
        assert_eq!(
            self.machine.due(),
            (boot.into_iter().min(), awake.into_iter().min())
        );
        let observed = self.machine.counts();
        assert_eq!(
            (observed.redraws, observed.bound, observed.late),
            (0, 0, self.counts.late)
        );
        assert_eq!(observed.service_mismatch, self.counts.service);
        assert_eq!(observed.security_index_mismatch, self.counts.security);
        for (reason, count) in DROP_REASONS.into_iter().zip(self.counts.drops) {
            assert_eq!(observed.dropped(reason), count, "{reason:?}");
        }
        for (&ip, (_, _, counts)) in &self.counts.sources {
            assert_eq!(observed.source(ip), Some(*counts), "{ip}");
        }
    }

    fn finish(&mut self, index: usize, outcome: Outcome<'static>) {
        if let Some(site) = self.sites.get_mut(index)
            && let Some(call) = site.call.take()
        {
            if !matches!(outcome, Outcome::Completed(_)) {
                self.queued.retain(|packet| packet.call != call.id);
            }
            self.notices.push(Notice::Call(call.id, outcome));
        }
    }

    fn fail(&mut self, index: usize, failure: Failure) {
        if let Some(call) = self.sites.get(index).and_then(|site| site.call.as_ref()) {
            self.finish(index, Outcome::Failed(failure, call.sent()));
        }
    }

    fn expire(&mut self, now: Option<Stamp>) {
        for index in 0..self.sites.len() {
            if let Some(failure) = self
                .sites
                .get(index)
                .and_then(|site| site.call.as_ref())
                .and_then(|call| call.expired(now))
            {
                self.fail(index, failure);
            }
        }
    }

    #[track_caller]
    fn step(&mut self, now: Option<Stamp>, input: Input<'_>) {
        let expected = if self.pending.is_some()
            || (self.reads >= 64 && matches!(input, Input::Read { .. } | Input::ReadFrame { .. }))
        {
            Err(DrainRequired)
        } else {
            self.apply(now, &input);
            Ok(())
        };
        assert_eq!(
            self.machine
                .step(now, input, &mut |n| self.observed.push(n)),
            expected
        );
        self.check();
    }

    fn apply(&mut self, now: Option<Stamp>, input: &Input<'_>) {
        let now = if matches!(input, Input::ClockFault) {
            None
        } else {
            now
        };
        match *input {
            Input::Cancel(id) => {
                if let Some(index) = self
                    .sites
                    .iter()
                    .position(|site| site.call.as_ref().is_some_and(|call| call.id == id))
                {
                    self.fail(index, Failure::Cancelled);
                }
            }
            Input::Close(id) => {
                if let Some(index) = self.sites.iter().position(|site| site.open.handle == id) {
                    self.fail(index, Failure::Fenced);
                    if let Some(site) = self.sites.get_mut(index) {
                        site.active = false;
                    }
                    self.queued.retain(|packet| packet.open != id);
                }
            }
            _ => {}
        }
        // The decoder supplies framing. The oracle owns matching, time
        // arbitration, reply assembly and the meaning of accepted ACKs.
        let read = match *input {
            Input::Read { local, peer, bytes } => {
                self.reads += 1;
                now.map(|stamp| (stamp, local, peer, Frame::decode(bytes, peer)))
            }
            Input::ReadFrame { local, frame } => {
                self.reads += 1;
                now.map(|stamp| (stamp, local, frame.peer(), Ok(frame)))
            }
            _ => None,
        };
        if let Some((at, local, _, Ok(frame))) = read
            && matches!(frame.decode_body(NullClass), Ok(Body::Abort(_)))
            && let Some(site) = self
                .sites
                .iter_mut()
                .find(|site| Self::matches(site, local, frame))
            && site
                .call
                .as_ref()
                .is_some_and(|call| call.expired(Some(at)).is_some())
        {
            site.aborts += 1;
        }
        self.expire(now);
        if let Some((at, local, peer, frame)) = read
            && let Err(reason) = frame.and_then(|frame| self.read(at, local, frame))
        {
            self.counts.drop(peer, at, reason);
        }
        match *input {
            Input::Tick | Input::Writable if let Some(at) = now => {
                self.timers(at, matches!(input, Input::Writable));
            }
            Input::Start(start) => self.start(now, start),
            _ => {}
        }
    }

    fn start(&mut self, now: Option<Stamp>, start: Start<'_>) {
        let failure = if let Some(failure) = Limit::of(start).missed(now) {
            failure
        } else if self
            .sites
            .iter()
            .filter_map(|site| site.call.as_ref())
            .any(|call| call.id == start.call)
        {
            Failure::StartRefused
        } else if let Some(site) = self
            .sites
            .iter_mut()
            .find(|site| site.active && site.open.handle == start.handle && site.call.is_none())
        {
            site.number += 1;
            site.call = Some(Call::new(start));
            return;
        } else {
            Failure::StartRefused
        };
        self.notices
            .push(Notice::Call(start.call, Outcome::Failed(failure, false)));
    }

    fn timers(&mut self, now: Stamp, writable: bool) {
        for site in &mut self.sites {
            if let Some(call) = &mut site.call {
                call.wake(now.awake, writable);
                if !writable && call.delay.is_some_and(|at| now.awake >= at) {
                    let ack = Ack::delay(call.first());
                    site.queue_ack(ack, &mut self.queued);
                }
            }
        }
    }

    fn matches(site: &Site, local: Local, frame: Frame<'_>) -> bool {
        let head = frame.header();
        let key = (
            site.epoch,
            site.id,
            site.number,
            site.open.local,
            site.open.peer,
            0,
        );
        let actual = (
            head.epoch,
            head.connection,
            head.call,
            local,
            frame.peer(),
            head.flags & 1,
        );
        site.call.as_ref().is_some_and(Call::sent) && key == actual
    }

    fn read(&mut self, now: Stamp, local: Local, frame: Frame<'_>) -> Result<(), DropReason> {
        let index = self
            .sites
            .iter()
            .position(|site| Self::matches(site, local, frame))
            .ok_or(DropReason::Unmatched)?;
        let site = self.sites.get_mut(index).ok_or(DropReason::Unmatched)?;
        let via = site.via(now);
        let head = frame.header();
        let call = site.call.as_mut().ok_or(DropReason::Unmatched)?;
        let mut verdict = None;
        let feedback = match frame.decode_body(NullClass)? {
            Body::Ack(ack) => {
                call.ack(ack)?;
                if ack.reason == 6
                    && head.flags & 2 != 0
                    && call.no_data()
                    && site.last_ping.is_none_or(|last| {
                        last.checked_add(Duration::from_millis(250))
                            .is_some_and(|next| now.awake >= next)
                    })
                {
                    site.last_ping = Some(now.awake);
                    Some(Ack::ping(head.serial))
                } else {
                    None
                }
            }
            Body::Abort(code) => {
                site.aborts += 1;
                verdict = Some(Outcome::Aborted(code, via));
                None
            }
            Body::Data(bytes) => match call.data(head, bytes, now)? {
                Data::Heard => None,
                Data::Kept(ack, answer) => {
                    if let Some(bytes) = answer
                        && let Request::Handed(first_sent) = call.request
                    {
                        verdict = Some(Outcome::Completed(Reply {
                            bytes: bytes.into(),
                            first_sent,
                            via,
                        }));
                    }
                    ack
                }
                Data::TooLarge => {
                    self.fail(index, Failure::ReplyTooLarge);
                    return Ok(());
                }
            },
        };
        call.hear(now.awake);
        self.counts.service += u64::from(head.service != site.open.service);
        self.counts.security += u64::from(head.security_index != 0);
        if let Some(ack) = feedback {
            site.queue_ack(ack, &mut self.queued);
        }
        if let Some(outcome) = verdict {
            self.finish(index, outcome);
        }
        Ok(())
    }

    #[track_caller]
    fn prepare(&mut self) -> Option<SendKind> {
        let expected = if self.pending.is_some() {
            None
        } else if let Some(ack) = self.queued.pop_front() {
            Some(ack)
        } else {
            self.sites.iter_mut().find_map(|site| {
                let call = site.call.as_ref()?;
                let id = call.id;
                matches!(call.request, Request::Ready).then(|| site.outgoing(id, None))
            })
        };
        if expected.is_none() && self.pending.is_none() {
            self.reads = 0;
        }
        let mut bytes = [0; PACKET_MAX];
        let observed = self
            .machine
            .next_send(&mut bytes, &mut |n| self.observed.push(n));
        assert_eq!(
            observed.map(|send| Datagram {
                open: send.connection,
                local: send.local,
                peer: send.peer,
                permit: send.permit,
                call: send.call,
                kind: send.kind,
                bytes: bytes.get(..send.len).unwrap_or_default().to_vec(),
            }),
            expected
        );
        if let Some(pair) = expected.zip(observed) {
            self.pending = Some(pair);
        }
        self.check();
        observed.map(|send| send.kind)
    }

    #[track_caller]
    fn send(&mut self, result: SendResult) {
        if let Some((expected, action)) = self.pending.take() {
            if let SendResult::Request(result) = result {
                self.resolve(expected.open, result);
            }
            assert!(
                self.machine
                    .sent(action.id, result, &mut |n| self.observed.push(n))
            );
            self.check();
        }
    }

    fn resolve(&mut self, open: ConnId, result: RequestResult) {
        let Some(index) = self.sites.iter().position(|site| site.open.handle == open) else {
            return;
        };
        let Some(call) = self
            .sites
            .get_mut(index)
            .and_then(|site| site.call.as_mut())
        else {
            return;
        };
        match result {
            RequestResult::Refused => self.fail(index, Failure::Cancelled),
            RequestResult::Blocked(Some(at)) => call.blocked(at),
            RequestResult::Blocked(None) => {
                self.fail(index, Failure::DeadlineExceeded { clock_failed: true });
                self.expire(None);
            }
            RequestResult::Accepted(bracket) | RequestResult::Uncertain(bracket) => {
                call.request = Request::Handed(bracket.pre);
                if let Some(failure) = call.limit.handoff(bracket) {
                    self.counts.late += 1;
                    self.fail(index, failure);
                    if bracket.pre.is_none() || bracket.post.is_none() {
                        self.expire(None);
                    }
                } else if let Some(post) = bracket.post {
                    call.hear(post.awake);
                }
            }
        }
    }

    #[track_caller]
    fn read_packet(&mut self, now: Option<Stamp>, local: Local, peer: Peer, bytes: &[u8]) {
        // Mix raw and routed reads within a batch, including at the limit.
        let input = if self.reads.is_multiple_of(2)
            && let Ok(frame) = Frame::decode_routed(bytes, peer)
        {
            Input::ReadFrame { local, frame }
        } else {
            Input::Read { local, peer, bytes }
        };
        self.step(now, input);
        assert_eq!(
            self.machine.counts().source(peer.0.ip()),
            self.counts.sources.get(&peer.0.ip()).map(|(_, _, c)| *c)
        );
    }
}
