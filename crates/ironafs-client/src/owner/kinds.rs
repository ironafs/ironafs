// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Optional inline status calls and their request-local settlement.

use core::time::Duration;
use std::collections::VecDeque;

use ironafs_budget::{Account, Allocation, ReserveError};
use ironafs_proto::{FileId, ObjectKind, Procedure, fs::InlineBulkStatus};
use ironafs_rx::{
    NoReplyCause, NotSentCause, Peer, RpcError,
    machine::{CallId, Failure, Outcome},
};
use ironafs_time::{BootInstant, ClockKind, Deadline, Stamp, WatchRef};
use ironafs_vfs::NodeKind;

use super::{
    Connection, Owner, SECOND,
    calls::{Active, Call, CallError, PublishError, Ticket, check_time},
};
use crate::{Context, Datagram, Server};

#[cfg(test)]
mod tests;
#[cfg(test)]
pub(super) use tests::{link_failure, network_veto};

const MIN_INTERVAL: Duration = Duration::from_millis(500);
const RECORD_TTL: Duration = Duration::from_secs(3_600);
const RECORD_LIMIT: usize = 64;

#[derive(Clone, Copy, Debug)]
struct KindWindow {
    deadline: Deadline,
    half: Duration,
}

fn kind_interval(
    request: Deadline,
    now: Stamp,
    margin: Duration,
    route: Option<ironafs_time::BootDeadline>,
) -> Option<Duration> {
    let own_end = now.boot.checked_add(SECOND)?;
    let reserve = u64::try_from(SECOND.as_nanos()).ok()?;
    let end = request.boot_at()?;
    let request_end = BootInstant::from_nanos(
        route
            .map_or(end, |r| r.min(end))
            .instant()
            .as_nanos()
            .checked_sub(reserve)?,
    );
    let interval = own_end.min(request_end).checked_duration_since(now.boot)?;
    if interval < MIN_INTERVAL || interval < margin {
        return None;
    }
    check_time(request, now, Duration::ZERO).ok()?;
    Some(interval)
}

#[derive(Clone, Copy)]
pub(super) struct KindHandOff {
    pub(super) half: Duration,
    pub(super) fence: (u64, u64),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum KindFailure {
    Silence,
    Skip,
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct RecordKey<'a> {
    context: Context<'a>,
    peer: Peer,
}

impl<'a> From<Connection<'a>> for RecordKey<'a> {
    fn from(link: Connection<'a>) -> Self {
        Self {
            context: link.context,
            peer: link.wire.peer,
        }
    }
}

struct Record<'a> {
    key: RecordKey<'a>,
    failure: KindFailure,
    expires: BootInstant,
}

/// This direct owner admits one context at a time.
#[derive(Default)]
pub(super) struct KindRecords<'a>(VecDeque<Record<'a>>);

impl<'a> KindRecords<'a> {
    pub(super) fn fixed(account: &Account) -> Result<(Self, Allocation<'_>), ReserveError> {
        let (records, charge) = account.fixed_queue(RECORD_LIMIT)?;
        Ok((Self(records), charge))
    }

    pub(super) fn clear(&mut self) {
        self.0.clear();
    }

    fn take_live(&mut self, key: RecordKey<'a>, now: BootInstant) -> Option<Record<'a>> {
        self.0.retain(|record| record.expires > now);
        let index = self.0.iter().position(|record| record.key == key)?;
        self.0.remove(index)
    }

    fn skips(&mut self, key: RecordKey<'a>, now: BootInstant) -> bool {
        self.take_live(key, now).is_some_and(|record| {
            let skip = record.failure == KindFailure::Skip;
            self.0.push_back(record);
            skip
        })
    }

    fn record(&mut self, key: RecordKey<'a>, failure: KindFailure, now: BootInstant) {
        let prior = self.take_live(key, now);
        let Some(expires) = now.checked_add(RECORD_TTL) else {
            return;
        };
        let failure = if prior.is_some() {
            KindFailure::Skip
        } else {
            failure
        };
        if self.0.len() == RECORD_LIMIT {
            self.0.pop_front();
        }
        self.0.push_back(Record {
            key,
            failure,
            expires,
        });
    }
}

const _: () = assert!(core::mem::size_of::<Record<'_>>() <= 128);

enum Batch {
    Accepted(Vec<Option<ObjectKind>>),
    Doubtful,
    Late,
    Stop,
    Local(NotSentCause),
}

impl<'a, D: Datagram> Owner<'a, D> {
    /// Enriches a held page without consuming its proof or opening a link.
    pub(crate) fn page_kinds(
        &mut self,
        ids: &[FileId],
        tickets: &[Ticket],
        request: Deadline,
        cancel: &WatchRef,
    ) -> (Vec<Option<NodeKind>>, Option<NotSentCause>) {
        let mut hints = vec![None; ids.len()];
        let now = match self.sample() {
            Ok(now) => now,
            Err(error) => return (hints, Some(error)),
        };
        let Some(ticket) = tickets
            .last()
            .filter(|ticket| ticket.server == Server::File)
        else {
            return (hints, None);
        };
        if self.has_trial() && ids.iter().any(|id| Some(id.volume) != ticket.volume) {
            return (hints, None);
        }
        let link = match self.check_ticket_link(ticket, true) {
            Ok(Some(link)) => link,
            Ok(None) => return (hints, None),
            Err(cause) => return (hints, Some(cause)),
        };
        let window = match self.fit_kind_window(request, now) {
            Ok(Some(window)) => window,
            Ok(None) => return (hints, None),
            Err(cause) => return (hints, Some(cause)),
        };
        let key = RecordKey::from(link);
        if self.kind_records.skips(key, now.boot) {
            return (hints, None);
        }
        let mut accepted = false;
        let mut batches = ids
            .chunks(InlineBulkStatus::MAX_IDS)
            .zip(hints.chunks_mut(InlineBulkStatus::MAX_IDS));
        let mut completed = true;
        while let Some((ids, batch_hints)) = batches.next() {
            // Pending packets can cross the original page, even before the first kind call.
            if let Err(error) = self.drain(tickets, cancel.as_ref(), Some(window.deadline)) {
                if let PublishError::Refused(cause) = error
                    && cause != NotSentCause::Deadline
                {
                    return (hints, Some(cause));
                }
                completed = false;
                break;
            }
            let batch = self.kind_batch(link, ids, window, cancel, tickets);
            match batch {
                Batch::Accepted(kinds) => {
                    accepted = true;
                    for (hint, kind) in batch_hints.iter_mut().zip(kinds) {
                        *hint = match kind {
                            Some(ObjectKind::File) => Some(NodeKind::File),
                            Some(ObjectKind::Directory) => Some(NodeKind::Directory),
                            Some(ObjectKind::Link) | None => None,
                        };
                    }
                }
                Batch::Doubtful => {}
                Batch::Late => {
                    completed = batches.next().is_none();
                    break;
                }
                Batch::Stop => {
                    completed = false;
                    break;
                }
                Batch::Local(cause) => return (hints, Some(cause)),
            }
        }
        if accepted && completed {
            // No skip was live when this page started, and a skip ends the page.
            let _ = self.kind_records.take_live(key, now.boot);
        }
        (hints, None)
    }

    fn fit_kind_window(
        &mut self,
        request: Deadline,
        now: Stamp,
    ) -> Result<Option<KindWindow>, NotSentCause> {
        let Some(interval) = kind_interval(request, now, self.margin, self.route_end()) else {
            return Ok(None);
        };
        let Ok(ticks) = u64::try_from(interval.as_nanos()) else {
            return Ok(None);
        };
        let (deadline, _) = self.deadline_from_arrival(ClockKind::Boot, now, interval)?;
        Ok(deadline.map(|deadline| KindWindow {
            deadline,
            half: Duration::from_nanos(ticks.div_ceil(2)),
        }))
    }

    fn kind_batch(
        &mut self,
        link: Connection<'a>,
        ids: &[FileId],
        window: KindWindow,
        cancel: &WatchRef,
        tickets: &[Ticket],
    ) -> Batch {
        let now = match self.observe() {
            Ok(now) => now,
            Err(cause) => return Batch::Local(cause),
        };
        if let Err(cause) = check_time(window.deadline, now, window.half) {
            return if cause == NotSentCause::Deadline {
                Batch::Stop
            } else {
                Batch::Local(cause)
            };
        }
        let Ok(request) = InlineBulkStatus::new(ids) else {
            return Batch::Stop;
        };
        let Ok(bytes) = request.encode() else {
            return Batch::Stop;
        };
        let call = Call {
            connection: link.wire.handle,
            server: Server::File,
            bytes: &bytes,
            request_cap: bytes.len(),
            reply_cap: request.reply_cap(),
            deadline: window.deadline,
            cancel: cancel.clone(),
            planning: None,
        };
        let hand_off = KindHandOff {
            half: window.half,
            fence: (self.count, self.period),
        };
        if let Err(error) = self.begin_call(call, Some(Procedure::InlineBulkStatus), Some(hand_off))
        {
            return match error {
                RpcError::NotSent(cause @ (NotSentCause::Closed | NotSentCause::SocketGap)) => {
                    Batch::Local(cause)
                }
                _ => Batch::Stop,
            };
        }
        self.drive_call(tickets, |owner| owner.take_kind_batch(&request, tickets))
    }

    fn take_kind_batch(
        &mut self,
        request: &InlineBulkStatus<'_>,
        tickets: &[Ticket],
    ) -> Option<Batch> {
        self.finish_close();
        self.active.as_ref()?.outcome.as_ref()?;
        self.drain_sends(&[]);
        let mut call = self.active.take()?;
        let outcome = call.outcome.take()?;
        let settlement = self.kind_settlement(&call, &outcome);
        let mut decoded = None;
        let malformed = match &outcome {
            Outcome::Completed(reply) if settlement.is_err() => {
                request.validate(&reply.bytes).is_err()
            }
            Outcome::Completed(reply) => {
                let result = request.decode(&reply.bytes);
                let malformed = result.is_err();
                decoded = Some(result);
                malformed
            }
            _ => false,
        };
        if call.must_retire(&outcome, malformed) {
            if settlement.is_err() {
                // A local refusal already ends the page. No claim needs its link.
                let _ = self.retire(call.link.wire.handle);
            } else {
                self.deferred_file_retirement = Some(call.link.wire.handle);
            }
        }
        let (now, late) = match settlement {
            Ok(settled) => settled,
            Err(cause) => return Some(Batch::Local(cause)),
        };
        let batch = match decoded {
            Some(Err(_)) => {
                self.kind_records
                    .record(call.link.into(), KindFailure::Skip, now.boot);
                Batch::Stop
            }
            Some(Ok(_))
                if call
                    .ticket
                    .as_ref()
                    .is_none_or(|ticket| self.fence_ticket(ticket).is_err()) =>
            {
                Batch::Stop
            }
            Some(Ok(_)) if self.has_trial() && self.check_earlier(tickets, now, true).is_err() => {
                Batch::Stop
            }
            Some(Ok(_)) if late => Batch::Late,
            Some(Ok(Ok(kinds))) => Batch::Accepted(kinds),
            Some(Ok(Err(_))) => Batch::Doubtful,
            None => Batch::Stop,
        };
        Some(batch)
    }

    fn kind_settlement(
        &mut self,
        call: &Active<'_>,
        outcome: &Outcome<'_>,
    ) -> Result<(Stamp, bool), NotSentCause> {
        if call.cancel.is_set() {
            return Err(NotSentCause::Cancelled);
        }
        self.check(Server::File, Some(call.link.wire), true)?;
        let now = self.observe()?;
        let time = check_time(call.deadline, now, Duration::ZERO);
        if matches!(time, Err(NotSentCause::ClockFailed))
            || matches!(
                outcome,
                Outcome::Failed(Failure::DeadlineExceeded { clock_failed: true }, _)
            )
        {
            return Err(NotSentCause::ClockFailed);
        }
        if matches!(outcome, Outcome::Failed(Failure::Resource, _)) {
            return Err(NotSentCause::Resource);
        }
        match call.refusal() {
            Some(CallError::Rpc(RpcError::NoReply(NoReplyCause::ClockFailed))) => {
                Err(NotSentCause::ClockFailed)
            }
            Some(CallError::Rpc(RpcError::NoReply(NoReplyCause::Cancelled))) => {
                Err(NotSentCause::Cancelled)
            }
            Some(CallError::Rpc(RpcError::NoReply(NoReplyCause::Closed))) => {
                Err(NotSentCause::Closed)
            }
            Some(CallError::Rpc(RpcError::NoReply(NoReplyCause::Security(reason)))) => {
                Err(NotSentCause::Security(*reason))
            }
            Some(CallError::Rpc(RpcError::NotSent(cause)))
                if matches!(
                    cause,
                    NotSentCause::Closed
                        | NotSentCause::ClockFailed
                        | NotSentCause::Cancelled
                        | NotSentCause::Security(_)
                        | NotSentCause::SocketGap
                ) =>
            {
                Err(*cause)
            }
            _ => Ok((now, time.is_err())),
        }
    }

    pub(super) fn kind_transport_failure(
        &self,
        id: CallId,
        result: &Outcome<'_>,
        now: Option<Stamp>,
    ) -> Option<(Connection<'a>, KindFailure)> {
        let call = self.active.as_ref()?;
        if call.id != id
            || call.kind_hand_off.is_none()
            || !call.must_retire(result, false)
            || call.cancel.is_set()
            || self
                .check(Server::File, Some(call.link.wire), true)
                .is_err()
        {
            return None;
        }
        let Outcome::Failed(
            failure @ (Failure::Timeout
            | Failure::DeadlineExceeded {
                clock_failed: false,
            }
            | Failure::ReplyTooLarge
            | Failure::ProtocolViolation
            | Failure::Cancelled),
            sent,
        ) = result
        else {
            return None;
        };
        let failure = match call.failure(*failure, *sent) {
            CallError::Rpc(RpcError::NoReply(NoReplyCause::PeerLost)) => KindFailure::Silence,
            // The send margin can end a repeat before the kind deadline.
            CallError::Rpc(RpcError::NoReply(NoReplyCause::Deadline))
                if check_time(call.deadline, now?, Duration::ZERO)
                    == Err(NotSentCause::Deadline) =>
            {
                KindFailure::Silence
            }
            CallError::Rpc(RpcError::NoReply(
                NoReplyCause::ReplyTooLarge | NoReplyCause::ProtocolViolation,
            )) => KindFailure::Skip,
            _ => return None,
        };
        Some((call.link, failure))
    }

    pub(super) fn defer_kind_failure(
        &mut self,
        link: Connection<'a>,
        failure: KindFailure,
        now: Option<Stamp>,
    ) {
        self.deferred_file_retirement = Some(link.wire.handle);
        if let Some(now) = now.or_else(|| self.sample().ok()) {
            self.kind_records.record(link.into(), failure, now.boot);
        }
    }
}
