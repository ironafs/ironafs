// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! A call's reference state, using a sequence ledger for the reply.

use std::collections::BTreeMap;
use std::time::Duration;

use ironafs_rx::machine::{Bracket, CallId, Failure, Start};
use ironafs_rx::packet::{AckBody, DropReason, Header};
use ironafs_time::{AwakeInstant, BootInstant, MonotonicDeadline, Stamp};

#[derive(Clone, Copy)]
pub(super) enum Limit {
    Boot(BootInstant, u64),
    Awake(AwakeInstant, u64),
}

impl Limit {
    pub(super) fn of(start: Start<'_>) -> Self {
        let doubt = start.deadline.latched_doubt();
        if let Some(boot) = start.deadline.boot_at() {
            Self::Boot(boot.instant(), doubt)
        } else {
            let awake = start
                .deadline
                .awake_at()
                .map_or(AwakeInstant::from_nanos(0), MonotonicDeadline::instant);
            Self::Awake(awake, doubt)
        }
    }

    pub(super) fn missed(self, stamp: Option<Stamp>) -> Option<Failure> {
        let Some(now) = stamp else {
            return Some(Failure::DeadlineExceeded { clock_failed: true });
        };
        let (due, doubtful) = match self {
            Self::Boot(end, doubt) => (now.boot >= end, now.doubt.boot > doubt),
            Self::Awake(end, doubt) => (now.awake >= end, now.doubt.awake > doubt),
        };
        (due || doubtful).then_some(Failure::DeadlineExceeded {
            clock_failed: doubtful,
        })
    }

    pub(super) fn handoff(self, bracket: Bracket) -> Option<Failure> {
        let (Some(pre), Some(post)) = (bracket.pre, bracket.post) else {
            return self.missed(None);
        };
        let missed = [self.missed(Some(pre)), self.missed(Some(post))];
        if pre.awake > post.awake
            || (matches!(self, Self::Boot(..)) && pre.boot > post.boot)
            || missed.contains(&Some(Failure::DeadlineExceeded { clock_failed: true }))
        {
            self.missed(None)
        } else {
            missed.into_iter().flatten().next()
        }
    }
}

pub(super) enum Request {
    Ready,
    Wait(AwakeInstant),
    Handed(Option<Stamp>),
}

pub(super) struct Call {
    pub id: CallId,
    pub limit: Limit,
    pub request: Request,
    pub hearing: Option<AwakeInstant>,
    pub delay: Option<AwakeInstant>,
    pub reported_prefix: u32,
    blocks: usize,
    cap: usize,
    timeout: Duration,
    acknowledged: bool,
    packets: BTreeMap<u32, Vec<u8>>,
    end: Option<u32>,
}

pub(super) struct Ack {
    pub first: u32,
    previous: u32,
    echo: u32,
    reason: u8,
}

impl Ack {
    pub(super) fn delay(first: u32) -> Self {
        Self {
            first,
            previous: first - 1,
            echo: 0,
            reason: 8,
        }
    }

    pub(super) fn ping(echo: u32) -> Self {
        Self {
            first: 1,
            previous: 0,
            echo,
            reason: 7,
        }
    }

    pub(super) fn body(&self) -> Vec<u8> {
        let mut body = Vec::from([0; 4]);
        for word in [self.first, self.previous, self.echo] {
            body.extend(word.to_be_bytes());
        }
        body.extend([self.reason, 0, 0, 0, 0]);
        for word in [1444_u32, 1444, 32, 1] {
            body.extend(word.to_be_bytes());
        }
        body
    }
}

pub(super) enum Data {
    Heard,
    Kept(Option<Ack>, Option<Vec<u8>>),
    TooLarge,
}

impl Call {
    pub(super) fn new(start: Start<'_>) -> Self {
        Self {
            id: start.call,
            limit: Limit::of(start),
            request: Request::Ready,
            hearing: None,
            delay: None,
            reported_prefix: 0,
            blocks: 0,
            cap: start.reply_cap,
            timeout: start.timeout.unwrap_or(Duration::from_secs(60)),
            acknowledged: false,
            packets: BTreeMap::new(),
            end: None,
        }
    }

    pub(super) fn sent(&self) -> bool {
        matches!(self.request, Request::Handed(_))
    }

    pub(super) fn blocked(&mut self, now: AwakeInstant) {
        let seconds = [1, 1, 2, 4, 8].get(self.blocks).copied().unwrap_or(10);
        self.blocks += 1;
        if let Some(at) = now.checked_add(Duration::from_secs(seconds)) {
            self.request = Request::Wait(at);
        }
    }

    pub(super) fn wake(&mut self, now: AwakeInstant, writable: bool) {
        if matches!(self.request, Request::Wait(at) if now >= at || (writable && self.blocks == 1))
        {
            self.request = Request::Ready;
        }
    }

    pub(super) fn hear(&mut self, now: AwakeInstant) {
        self.hearing = now.checked_add(self.timeout);
    }

    pub(super) fn expired(&self, stamp: Option<Stamp>) -> Option<Failure> {
        self.limit.missed(stamp).or_else(|| {
            (self
                .hearing
                .zip(stamp)
                .is_some_and(|(end, now)| now.awake >= end))
            .then_some(Failure::Timeout)
        })
    }

    pub(super) fn no_data(&self) -> bool {
        self.packets.is_empty()
    }

    pub(super) fn first(&self) -> u32 {
        (1..)
            .zip(self.packets.keys())
            .take_while(|(wanted, seen)| wanted == *seen)
            .map(|(sequence, _)| sequence)
            .last()
            .map_or(1, |sequence| sequence + 1)
    }

    pub(super) fn ack(&mut self, ack: AckBody<'_>) -> Result<(), DropReason> {
        let first = ack.first_packet;
        let entries = if first == 1 {
            ack.entries.get(1..)
        } else {
            Some(ack.entries)
        };
        if !matches!(first, 1 | 2)
            || entries.is_some_and(|entries| entries.iter().any(|entry| entry % 2 == 1))
        {
            return Err(DropReason::AckInvalid);
        }
        if first == 1 && self.acknowledged {
            return Err(DropReason::AckBackwards);
        }
        self.acknowledged = first == 2;
        Ok(())
    }

    pub(super) fn data(
        &mut self,
        head: Header,
        bytes: &[u8],
        now: Stamp,
    ) -> Result<Data, DropReason> {
        let first = self.first();
        let sequence = head.sequence;
        let last = head.flags & 4 != 0;
        if !(first..first + 32).contains(&sequence) || self.packets.contains_key(&sequence) {
            return Ok(Data::Heard);
        }
        if self
            .end
            .is_some_and(|end| sequence > end || (last && sequence != end))
            || (last && self.packets.range(sequence..).next().is_some())
        {
            return Err(DropReason::AfterLast);
        }
        if self.packets.values().map(Vec::len).sum::<usize>() + bytes.len() > self.cap {
            return Ok(Data::TooLarge);
        }
        self.packets.insert(sequence, bytes.to_vec());
        self.acknowledged = true;
        if last {
            self.end = Some(sequence);
        }
        if sequence != first {
            return Ok(Data::Kept(None, None));
        }
        let next = self.first();
        let complete = self.end == Some(next - 1);
        let ack = match (
            self.packets.range(next..).next(),
            head.flags & 2 != 0,
            complete,
        ) {
            (None, true, _) => Some(Ack {
                first: next,
                previous: sequence,
                echo: head.serial,
                reason: 1,
            }),
            (_, _, true) => Some(Ack::delay(next)),
            (None, false, false)
                if self
                    .packets
                    .range(self.reported_prefix + 1..next)
                    .take(2)
                    .count()
                    == 2 =>
            {
                Some(Ack::delay(next))
            }
            _ => {
                self.delay = self
                    .delay
                    .or_else(|| now.awake.checked_add(Duration::from_millis(100)));
                None
            }
        };
        let reply = complete.then(|| self.packets.values().flatten().copied().collect());
        Ok(Data::Kept(ack, reply))
    }
}
