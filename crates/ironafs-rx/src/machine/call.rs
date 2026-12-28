// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Per-call timers, transmit cursors and the bounded reply window.

use alloc::{collections::TryReserveError, vec::Vec};
use core::time::Duration;

use ironafs_time::{AwakeInstant, Deadline, MonotonicDeadline, Stamp};

use super::{CallId, Failure, Start};
use crate::packet::{AckBody, DropReason, Header, OutgoingAck};

const WINDOW: u32 = 32;
const ACK_DELAY: Duration = Duration::from_millis(100);

fn copy_payload(bytes: &[u8]) -> Result<Vec<u8>, TryReserveError> {
    let mut payload = Vec::new();
    payload.try_reserve_exact(bytes.len())?;
    payload.extend_from_slice(bytes);
    Ok(payload)
}

/// Time left on the chosen deadline clock.
#[must_use]
pub fn remaining(deadline: Deadline, now: Stamp) -> Duration {
    if let Some(at) = deadline.boot_at() {
        at.remaining(now.boot)
    } else {
        deadline
            .awake_at()
            .map_or(Duration::ZERO, |at| at.remaining(now.awake))
    }
}

/// Checks failed sampling, doubt and expiry in that order.
#[must_use]
pub fn deadline_failure(deadline: Deadline, stamp: Option<Stamp>) -> Option<Failure> {
    let clock_failed = stamp.is_none_or(|now| {
        let doubt = if deadline.boot_at().is_some() {
            now.doubt.boot
        } else {
            now.doubt.awake
        };
        doubt > deadline.latched_doubt()
    });
    if clock_failed || stamp.is_some_and(|now| remaining(deadline, now).is_zero()) {
        Some(Failure::DeadlineExceeded { clock_failed })
    } else {
        None
    }
}

pub(super) struct Request {
    pub bytes: Vec<u8>,
    pub ready: bool,
    pub retry: Option<AwakeInstant>,
    seconds: u64,
}

impl Request {
    pub(super) fn block(&mut self, now: AwakeInstant) {
        self.retry = now.checked_add(Duration::from_secs(self.seconds.max(1)));
        self.seconds = self.seconds.saturating_mul(2).clamp(1, 10);
        self.ready = false;
    }

    /// Only the first retry can run before its backoff elapses.
    pub(super) fn wake(&mut self, now: AwakeInstant, writable: bool) {
        if (writable && self.seconds == 1) || self.retry.is_some_and(|at| now >= at) {
            self.ready = true;
            self.retry = None;
        }
    }
}

pub(super) struct Call {
    pub id: CallId,
    pub deadline: Deadline,
    pub timeout: Duration,
    pub request: Option<Request>,
    pub first_sent: Option<Stamp>,
    pub first_unacked: u32,
    pub heard: Option<AwakeInstant>,
    pub reply: ReplyState,
}

impl Call {
    pub(super) fn new(start: Start<'_>, timeout: Duration) -> Result<Self, Failure> {
        let bytes = copy_payload(start.request).map_err(|_| Failure::StartRefused)?;
        Ok(Self {
            id: start.call,
            deadline: start.deadline,
            timeout,
            request: Some(Request {
                bytes,
                ready: true,
                retry: None,
                seconds: 0,
            }),
            first_sent: None,
            first_unacked: 1,
            heard: None,
            reply: ReplyState {
                prefix: Vec::new(),
                gaps: [const { None }; WINDOW as usize - 1],
                first: 1,
                last_ack_first: 1,
                last: None,
                held: 0,
                cap: start.reply_cap,
                delay: None,
            },
        })
    }

    pub(super) const fn sent(&self) -> bool {
        self.request.is_none()
    }

    pub(super) fn hear(&mut self, now: AwakeInstant) {
        self.heard = now.checked_add(self.timeout);
    }

    pub(super) fn awake_due(&self) -> [Option<AwakeInstant>; 4] {
        [
            self.deadline.awake_at().map(MonotonicDeadline::instant),
            self.heard,
            self.reply.delay,
            self.request.as_ref().and_then(|request| request.retry),
        ]
    }

    pub(super) fn expired(&self, stamp: Option<Stamp>) -> Option<Failure> {
        deadline_failure(self.deadline, stamp).or_else(|| {
            self.heard
                .zip(stamp)
                .filter(|(at, now)| now.awake >= *at)
                .map(|_| Failure::Timeout)
        })
    }

    pub(super) fn accept_ack(&mut self, ack: AckBody<'_>) -> Result<(), DropReason> {
        let first = ack.first_packet;
        if !(1..=2).contains(&first)
            || ack.reports().enumerate().any(|(i, present)| {
                present
                    && u64::from(first)
                        .checked_add(i as u64)
                        .is_none_or(|s| s >= 2)
            })
        {
            return Err(DropReason::AckInvalid);
        }
        if first < self.first_unacked {
            return Err(DropReason::AckBackwards);
        }
        self.first_unacked = first;
        Ok(())
    }
}

struct Gap {
    sequence: u32,
    bytes: Vec<u8>,
}

pub(super) struct ReplyState {
    pub prefix: Vec<u8>,
    pub delay: Option<AwakeInstant>,
    pub last_ack_first: u32,
    gaps: [Option<Gap>; WINDOW as usize - 1],
    first: u32,
    last: Option<u32>,
    held: usize,
    cap: usize,
}

impl ReplyState {
    pub(super) fn empty(&self) -> bool {
        self.first == 1 && self.gaps.iter().all(Option::is_none)
    }

    pub(super) fn complete(&self) -> bool {
        self.last.and_then(|last| last.checked_add(1)) == Some(self.first)
    }

    pub(super) const fn delay_ack(&self) -> OutgoingAck {
        OutgoingAck::Delay {
            first_packet: self.first,
        }
    }

    pub(super) fn keep(
        &mut self,
        head: Header,
        bytes: &[u8],
        now: AwakeInstant,
    ) -> Result<Result<(bool, Option<OutgoingAck>), Failure>, DropReason> {
        let sequence = head.sequence;
        if sequence < self.first
            || self
                .gaps
                .iter()
                .flatten()
                .any(|gap| gap.sequence == sequence)
            || sequence
                .checked_sub(self.first)
                .is_none_or(|offset| offset >= WINDOW)
        {
            return Ok(Ok((false, None)));
        }
        let last = head.is_last();
        if self
            .last
            .is_some_and(|end| sequence > end || last && sequence != end)
            || last
                && self
                    .gaps
                    .iter()
                    .flatten()
                    .any(|gap| gap.sequence > sequence)
        {
            return Err(DropReason::AfterLast);
        }
        Ok(self.store(head, bytes, now))
    }

    fn store(
        &mut self,
        head: Header,
        bytes: &[u8],
        now: AwakeInstant,
    ) -> Result<(bool, Option<OutgoingAck>), Failure> {
        let total = self
            .held
            .checked_add(bytes.len())
            .filter(|&total| total <= self.cap)
            .ok_or(Failure::ReplyTooLarge)?;
        let sequence = head.sequence;
        if head.is_last() {
            self.last = Some(sequence);
        }
        self.held = total;
        if sequence != self.first {
            let payload = copy_payload(bytes).map_err(|_| Failure::ReplyTooLarge)?;
            let slot = self
                .gaps
                .iter_mut()
                .find(|slot| slot.is_none())
                .ok_or(Failure::ProtocolViolation)?;
            *slot = Some(Gap {
                sequence,
                bytes: payload,
            });
            return Ok((true, None));
        }
        self.append(bytes)?;
        while let Some(gap) = self
            .gaps
            .iter_mut()
            .find(|slot| slot.as_ref().is_some_and(|gap| gap.sequence == self.first))
            .and_then(Option::take)
        {
            self.append(&gap.bytes)?;
        }
        let gap_free = self.gaps.iter().all(Option::is_none);
        let ack = if gap_free && head.requests_ack() {
            Some(OutgoingAck::Requested {
                first_packet: self.first,
                previous_packet: sequence,
                serial: head.serial,
            })
        } else if self.complete()
            || gap_free
                && self
                    .first
                    .checked_sub(self.last_ack_first)
                    .is_some_and(|advance| advance >= 2)
        {
            Some(self.delay_ack())
        } else {
            if self.delay.is_none() {
                self.delay = now.checked_add(ACK_DELAY);
            }
            None
        };
        Ok((true, ack))
    }

    fn append(&mut self, bytes: &[u8]) -> Result<(), Failure> {
        let len = self.prefix.len();
        let capacity = self.prefix.capacity();
        if bytes.len() > capacity.saturating_sub(len) {
            let needed = len.checked_add(bytes.len()).ok_or(Failure::ReplyTooLarge)?;
            let target = needed.max(capacity.saturating_mul(2)).min(self.cap);
            self.prefix
                .try_reserve_exact(target.saturating_sub(len))
                .map_err(|_| Failure::ReplyTooLarge)?;
        }
        self.prefix.extend_from_slice(bytes);
        self.first = self
            .first
            .checked_add(1)
            .ok_or(Failure::ProtocolViolation)?;
        Ok(())
    }
}
