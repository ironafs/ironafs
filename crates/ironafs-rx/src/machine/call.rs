// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Per-call timers, transmit cursors and the bounded reply window.

use alloc::vec::Vec;
use core::ops::{ControlFlow::Break, Deref};
use core::time::Duration;

use ironafs_budget::{Account, Allocation, Reservation, ReserveError};
use ironafs_time::{AwakeInstant, Deadline, MonotonicDeadline, Stamp, Waited};

use super::{CallId, Failure, Start};
use crate::packet::{AckBody, DropReason, Header, OutgoingAck};

const WINDOW: u32 = 32;
const ACK_DELAY: Duration = Duration::from_millis(100);
const RTO_INITIAL: u64 = 1;
const RTO_MAX: u64 = 10;

/// Payload storage and its optional byte receipt. Borrowing the bytes keeps the receipt live.
#[derive(Debug, Default)]
pub struct Payload<'a> {
    bytes: Vec<u8>,
    // Drop storage before returning the charge.
    _charge: Option<Allocation<'a>>,
}

impl<'a> Payload<'a> {
    fn allocate(capacity: usize, account: Option<&'a Account>) -> Result<Self, ReserveError> {
        if let Some(account) = account {
            let (bytes, charge) = account.fixed_vec(capacity)?;
            Ok(Self {
                bytes,
                _charge: Some(charge),
            })
        } else {
            let mut payload = Self::default();
            payload
                .bytes
                .try_reserve_exact(capacity)
                .map_err(|_| ReserveError::Busy)?;
            Ok(payload)
        }
    }

    fn copy(bytes: &[u8], account: Option<&'a Account>) -> Result<Self, ReserveError> {
        let mut payload = Self::allocate(bytes.len(), account)?;
        payload.bytes.extend_from_slice(bytes);
        Ok(payload)
    }

    pub(super) fn capacity(&self) -> usize {
        self.bytes.capacity()
    }

    /// Replaces the charged buffer with both allocations funded during the copy.
    fn grow(&mut self, target: usize, account: Option<&'a Account>) -> Result<(), ReserveError> {
        if let Some(account) = account {
            let mut replacement = Self::allocate(target, Some(account))?;
            replacement.bytes.extend_from_slice(&self.bytes);
            *self = replacement;
        } else {
            self.bytes
                .try_reserve_exact(target.saturating_sub(self.bytes.len()))
                .map_err(|_| ReserveError::Busy)?;
        }
        Ok(())
    }
}

impl Deref for Payload<'_> {
    type Target = [u8];

    fn deref(&self) -> &[u8] {
        &self.bytes
    }
}

impl PartialEq for Payload<'_> {
    fn eq(&self, other: &Self) -> bool {
        self.bytes == other.bytes
    }
}

impl Eq for Payload<'_> {}

impl From<Vec<u8>> for Payload<'_> {
    fn from(bytes: Vec<u8>) -> Self {
        Self {
            bytes,
            _charge: None,
        }
    }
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
    let clock_failed = match stamp.map(|now| deadline.evaluate_wait(&now, false)) {
        None | Some(Break(Waited::ClockFailed)) => true,
        Some(Break(Waited::DeadlinePassed)) => false,
        Some(_) => return None,
    };
    Some(Failure::DeadlineExceeded { clock_failed })
}

pub(super) struct Request<'a> {
    pub bytes: Payload<'a>,
    pub ready: bool,
    pub retry: Option<AwakeInstant>,
    seconds: u64,
    pub resend: bool,
}

impl Request<'_> {
    /// Waits one interval and doubles the next, up to the cap.
    pub(super) fn back_off(&mut self, now: AwakeInstant) {
        self.retry = now.checked_add(Duration::from_secs(self.seconds.max(RTO_INITIAL)));
        self.seconds = self.seconds.saturating_mul(2).clamp(RTO_INITIAL, RTO_MAX);
        self.ready = false;
    }

    /// Only the first retry can run before its backoff elapses.
    pub(super) fn wake(&mut self, now: AwakeInstant, writable: bool) {
        if (writable && self.seconds == RTO_INITIAL) || self.retry.is_some_and(|at| now >= at) {
            self.ready = true;
            self.retry = None;
        }
    }
}

pub(super) struct Call<'a> {
    pub id: CallId,
    pub deadline: Deadline,
    pub timeout: Duration,
    pub request: Option<Request<'a>>,
    pub first_sent: Option<Stamp>,
    pub sent_any: bool,
    pub first_unacked: u32,
    pub heard: Option<AwakeInstant>,
    pub reply: ReplyState<'a>,
}

impl<'a> Call<'a> {
    pub(super) fn new(
        start: Start<'_>,
        timeout: Duration,
        resend: bool,
        account: Option<&'a Account>,
    ) -> Result<Self, Failure> {
        let account = account.filter(|_| resend);
        let bytes = Payload::copy(start.request, account).map_err(|_| {
            if resend {
                Failure::Resource
            } else {
                Failure::StartRefused
            }
        })?;
        Ok(Self {
            id: start.call,
            deadline: start.deadline,
            timeout,
            request: Some(Request {
                bytes,
                ready: true,
                retry: None,
                seconds: 0,
                resend,
            }),
            first_sent: None,
            sent_any: false,
            first_unacked: 1,
            heard: None,
            reply: ReplyState {
                prefix: Payload::default(),
                account,
                gaps: [const { None }; WINDOW as usize - 1],
                gap_charge: None,
                allocation_failure: if resend {
                    Failure::Resource
                } else {
                    Failure::ReplyTooLarge
                },
                first: 1,
                last_ack_first: 1,
                last: None,
                held: 0,
                cap: start.reply_cap,
                delay: None,
            },
        })
    }

    /// Records the on-time possible first hand-off and starts its timers.
    pub(super) fn first_hand_off(&mut self, pre: Stamp, post: AwakeInstant) {
        self.first_sent = Some(pre);
        self.hear(post);
        if let Some(request) = self.request.as_mut().filter(|request| request.resend) {
            request.seconds = RTO_INITIAL;
            request.back_off(post);
        } else {
            self.request = None;
        }
    }

    pub(super) fn wake_request(&mut self, now: AwakeInstant, writable: bool) {
        if let Some(request) = &mut self.request
            && (!self.sent_any || !writable)
        {
            request.wake(now, writable);
        }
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
        if first == 2 || ack.reports().next() == Some(true) {
            self.request = None;
        }
        Ok(())
    }
}

struct Gap {
    sequence: u32,
    bytes: Vec<u8>,
}

pub(super) struct ReplyState<'a> {
    pub prefix: Payload<'a>,
    account: Option<&'a Account>,
    pub delay: Option<AwakeInstant>,
    pub last_ack_first: u32,
    gaps: [Option<Gap>; WINDOW as usize - 1],
    gap_charge: Option<Reservation<'a>>,
    allocation_failure: Failure,
    first: u32,
    last: Option<u32>,
    held: usize,
    cap: usize,
}

impl<'a> ReplyState<'a> {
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
        request: &mut Option<Request<'a>>,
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
        Ok(self.store(head, bytes, now, request))
    }

    fn store(
        &mut self,
        head: Header,
        bytes: &[u8],
        now: AwakeInstant,
        request: &mut Option<Request<'a>>,
    ) -> Result<(bool, Option<OutgoingAck>), Failure> {
        let total = self
            .held
            .checked_add(bytes.len())
            .filter(|&total| total <= self.cap)
            .ok_or(Failure::ReplyTooLarge)?;
        *request = None;
        let sequence = head.sequence;
        if head.is_last() {
            self.last = Some(sequence);
        }
        self.held = total;
        if sequence != self.first {
            let slot = self
                .gaps
                .iter_mut()
                .find(|slot| slot.is_none())
                .ok_or(Failure::ProtocolViolation)?;
            let Payload {
                bytes,
                _charge: charge,
            } = Payload::copy(bytes, self.account).map_err(|_| self.allocation_failure)?;
            if let Some(charge) = charge {
                let charge = charge.into_receipt();
                if let Some(total) = &mut self.gap_charge {
                    if let Err(charge) = total.merge(charge) {
                        drop(bytes);
                        drop(charge);
                        return Err(self.allocation_failure);
                    }
                } else {
                    self.gap_charge = Some(charge);
                }
            }
            *slot = Some(Gap { sequence, bytes });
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
            let capacity = gap.bytes.capacity();
            drop(gap);
            if let Some(charge) = &mut self.gap_charge {
                charge
                    .release(capacity)
                    .map_err(|_| self.allocation_failure)?;
            }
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
                .grow(target, self.account)
                .map_err(|_| self.allocation_failure)?;
        }
        self.prefix.bytes.extend_from_slice(bytes);
        self.first = self
            .first
            .checked_add(1)
            .ok_or(Failure::ProtocolViolation)?;
        Ok(())
    }
}
