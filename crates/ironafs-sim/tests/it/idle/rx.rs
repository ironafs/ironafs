// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The finite transport state used by the idle scripts. One outgoing
//! validation and one eligible incoming slot are sufficient for these cases.

use std::{collections::VecDeque, ops::ControlFlow::Break, time::Duration};

use ironafs_time::{AwakeInstant, BootInstant, Deadline, Stamp};

mod tests;

use super::{ResultCode, SECOND, wire::Frame};

const REPLY_TIME: Duration = Duration::from_secs(60);
const ACK_DELAY: Duration = Duration::from_millis(100);

pub(super) fn expired(deadline: Deadline, now: Stamp) -> bool {
    matches!(deadline.evaluate_wait(&now, false), Break(_))
}

#[derive(Debug)]
pub(super) struct Outgoing {
    pub key: [u32; 3],
    pub(super) retry: Option<AwakeInstant>,
    pub(super) accepted: bool,
    deadline: Deadline,
    delay: Option<AwakeInstant>,
    sequence: u32,
    reported: u32,
    bytes: Vec<u8>,
}

impl Outgoing {
    pub(super) fn new(key: [u32; 3], deadline: Deadline) -> Self {
        Self {
            key,
            deadline,
            retry: None,
            accepted: false,
            delay: None,
            sequence: 0,
            reported: 0,
            bytes: Vec::new(),
        }
    }

    pub(super) fn due(&self) -> (Option<BootInstant>, Option<AwakeInstant>) {
        (
            self.deadline
                .boot_at()
                .map(ironafs_time::MonotonicDeadline::instant),
            self.delay.or(self.retry),
        )
    }

    pub(super) fn expired(&self, now: Stamp) -> bool {
        expired(self.deadline, now)
    }

    pub(super) fn tick(&mut self, now: Stamp) -> bool {
        if self.retry.is_some_and(|retry| retry <= now.awake) {
            self.retry = None;
        }
        let ack = self.delay.is_some_and(|due| due <= now.awake);
        if ack {
            self.mark_ack();
        }
        ack
    }

    fn mark_ack(&mut self) {
        self.delay = None;
        self.reported = self.sequence;
    }

    /// The script's server uses contiguous DATA, optional request-ack, and
    /// the last-packet bit. Keep only the short answer of the current call.
    pub(super) fn read(
        &mut self,
        frame: Frame<'_>,
        now: Stamp,
    ) -> Option<(bool, Option<ResultCode>)> {
        if !self.accepted || frame.key != self.key || frame.flags & 0xf1 != 0 {
            return None;
        }
        if frame.kind != 1
            || Some(frame.sequence) != self.sequence.checked_add(1)
            || self
                .bytes
                .len()
                .checked_add(frame.body.len())
                .is_none_or(|len| len > 64)
        {
            return None;
        }
        self.sequence = frame.sequence;
        self.bytes.extend(frame.body);
        let final_packet = frame.flags & 4 != 0;
        let ack = final_packet || frame.flags & 2 != 0 || self.sequence - self.reported >= 2;
        if ack {
            self.mark_ack();
        } else if self.delay.is_none() {
            self.delay = now.awake.checked_add(ACK_DELAY);
        }
        let result = final_packet.then_some(match self.bytes.as_slice() {
            [255, version] => ResultCode::Absent(*version),
            [.., version] => ResultCode::Value(*version),
            [] => ResultCode::Stale,
        });
        Some((ack, result))
    }
}

#[derive(Clone, Copy, Debug)]
struct Question {
    key: [u32; 3],
    identity: bool,
    expires: BootInstant,
    attempted: bool,
}

#[derive(Debug, Default)]
pub(super) struct Incoming {
    live: Option<Question>,
    committed: Option<[u32; 3]>,
    attempts: VecDeque<(BootInstant, bool)>,
    doubt: u64,
    quiet_until: Option<BootInstant>,
}

impl Incoming {
    pub(super) fn purge(&mut self) {
        self.live = None;
        self.committed = None;
    }

    pub(super) fn clock_fault(&mut self) {
        self.live = None;
    }

    pub(super) fn due(&self) -> Option<BootInstant> {
        self.live
            .map(|question| question.expires)
            .into_iter()
            .chain(self.quiet_until)
            .min()
    }

    pub(super) fn tick(&mut self, now: Stamp) {
        if now.doubt.boot > self.doubt {
            self.doubt = now.doubt.boot;
            self.live = None;
            self.quiet_until = now.boot.checked_add(SECOND);
        }
        if self.quiet_until.is_some_and(|until| now.boot >= until) {
            self.quiet_until = None;
            self.attempts.clear();
        }
        if self
            .live
            .is_some_and(|question| now.boot >= question.expires)
        {
            self.live = None;
        }
        self.attempts.retain(|(then, _)| {
            now.boot
                .checked_duration_since(*then)
                .is_none_or(|age| age < SECOND)
        });
    }

    fn vacant(&self, identity: bool) -> bool {
        self.quiet_until.is_none()
            && self.attempts.len() < 4
            && (!identity || !self.attempts.iter().any(|(_, identity)| *identity))
    }

    pub(super) fn ready(&self) -> bool {
        self.live.is_some_and(|question| !question.attempted)
    }

    pub(super) fn refuse(&mut self) {
        if self.ready() {
            self.live = None;
        }
    }

    pub(super) fn read(&mut self, frame: Frame<'_>, now: Stamp, eligible: bool) -> bool {
        self.tick(now);
        if let Some(question) = self.live.filter(|question| question.key == frame.key) {
            let ack = frame.kind == 2
                && frame.flags & 0x08 == 0
                && question.attempted
                && frame.body.len() >= 37
                && frame.body[4..8] == 2_u32.to_be_bytes()
                && frame.body[16..18] == [8, 0];
            if ack {
                self.live = None;
                return true;
            }
        }
        if !eligible
            || !frame.starts_call()
            || frame.fields[1] != 0
            || frame.fields[4..] != [0, 1]
            || self.ready()
            || self
                .committed
                .is_some_and(|key| frame.key[..2] == key[..2] && frame.key[2] <= key[2])
        {
            return false;
        }
        let identity = frame.body == 65538_u32.to_be_bytes();
        let reset = frame.body.len() == 48 && frame.body.starts_with(&213_u32.to_be_bytes());
        if (!identity && !reset) || !self.vacant(identity) {
            return false;
        }
        let Some(expires) = now.boot.checked_add(REPLY_TIME) else {
            return false;
        };
        self.live = Some(Question {
            key: frame.key,
            identity,
            expires,
            attempted: false,
        });
        true
    }

    /// Spend a slot's number and allowance at the attempt, even if the
    /// simulated socket rejects the packet.
    pub(super) fn attempt(&mut self, now: Stamp, eligible: bool, accepted: bool) -> Option<usize> {
        let question = self.live.filter(|question| !question.attempted)?;
        if !eligible || !self.vacant(question.identity) {
            self.refuse();
            return None;
        }
        self.committed = Some(question.key);
        self.attempts.push_back((now.boot, question.identity));
        self.live = accepted.then_some(Question {
            attempted: true,
            ..question
        });
        Some(if question.identity { 468 } else { 28 })
    }
}
