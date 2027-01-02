// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Optional inline status calls and their request-local settlement.

use core::time::Duration;
use std::collections::VecDeque;

use ironafs_budget::{Account, Allocation, ReserveError};
use ironafs_cache::routes::RouteSerial;
use ironafs_proto::{FileId, ObjectKind, Procedure, fs::InlineBulkStatus};
use ironafs_rx::{
    NoReplyCause, NotSentCause, Peer, RpcError,
    machine::{CallId, Failure, Outcome},
};
use ironafs_time::{BootInstant, ClockKind, Deadline, Stamp, WatchRef};
use ironafs_vfs::{HandleId, NodeKind};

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

/// Authority held by the original page throughout fitted work.
#[derive(Clone, Copy)]
pub(crate) enum PageEvidence<'t> {
    Server(&'t [Ticket]),
    Local(HandleId, RouteSerial),
}

enum Batch {
    Accepted(Vec<Option<ObjectKind>>),
    Doubtful,
    Late,
    Stop,
    Local(NotSentCause),
}

fn kind_refusal(error: PublishError) -> Option<NotSentCause> {
    match error {
        PublishError::Refused(cause) if cause != NotSentCause::Deadline => Some(cause),
        _ => None,
    }
}

impl<'a, D: Datagram> Owner<'a, D> {
    /// Enriches a held page without consuming its proof or opening a link.
    pub(crate) fn page_kinds(
        &mut self,
        ids: &[FileId],
        evidence: PageEvidence<'_>,
        request: Deadline,
        cancel: &WatchRef,
    ) -> (Vec<Option<NodeKind>>, Option<NotSentCause>) {
        let hints = vec![None; ids.len()];
        let now = match self.sample() {
            Ok(now) => now,
            Err(error) => return (hints, Some(error)),
        };
        let (tickets, volume, ticket) = match evidence {
            PageEvidence::Server(tickets) => {
                let Some(ticket) = tickets
                    .last()
                    .filter(|ticket| ticket.server == Server::File)
                else {
                    return (hints, None);
                };
                (tickets, ticket.volume, Some(ticket))
            }
            PageEvidence::Local(handle, serial) => {
                let Some(volume) = self.local_kind_volume(handle, serial) else {
                    self.begin_kind_page();
                    self.veto_kind_page();
                    return (hints, None);
                };
                (&[][..], Some(volume), None)
            }
        };
        if self.has_trial() && ids.iter().any(|id| Some(id.volume) != volume) {
            return (hints, None);
        }
        let link = match ticket.map_or_else(
            || {
                Ok(self
                    .file_connection
                    .and_then(|(id, _)| self.links.get(&id))
                    .copied())
            },
            |ticket| self.check_ticket_link(ticket, true),
        ) {
            Ok(Some(link)) => link,
            Ok(None) => return (hints, None),
            Err(cause) => return (hints, Some(cause)),
        };
        self.begin_kind_page();
        if self.combined_trial()
            && let Err(error) = self.guard_kind_page(tickets, cancel.as_ref(), now)
        {
            return (hints, kind_refusal(error));
        }
        let (window, built) = match self.fit_kind_window(request, now) {
            Ok(Some(window)) => window,
            Ok(None) => return (hints, None),
            Err(cause) => return (hints, Some(cause)),
        };
        if self.combined_trial()
            && let Err(error) = self.guard_kind_page(tickets, cancel.as_ref(), built)
        {
            return (hints, kind_refusal(error));
        }
        let key = RecordKey::from(link);
        if self.kind_records.skips(key, now.boot) {
            return (hints, None);
        }
        self.run_kind_batches(ids, hints, link, (window, now), cancel, tickets)
    }

    fn run_kind_batches(
        &mut self,
        ids: &[FileId],
        mut hints: Vec<Option<NodeKind>>,
        link: Connection<'a>,
        (window, now): (KindWindow, Stamp),
        cancel: &WatchRef,
        tickets: &[Ticket],
    ) -> (Vec<Option<NodeKind>>, Option<NotSentCause>) {
        let key = RecordKey::from(link);
        let mut accepted = false;
        let mut batches = ids
            .chunks(InlineBulkStatus::MAX_IDS)
            .zip(hints.chunks_mut(InlineBulkStatus::MAX_IDS));
        let mut completed = true;
        while let Some((ids, batch_hints)) = batches.next() {
            // Pending packets can cross the original page, even before the first kind call.
            if let Err(error) = self.drain(tickets, cancel.as_ref(), Some(window.deadline)) {
                if let Some(cause) = kind_refusal(error) {
                    return (hints, Some(cause));
                }
                if error != PublishError::Refused(NotSentCause::Deadline) {
                    self.veto_kind_page();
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

    pub(super) fn guard_kind_page(
        &mut self,
        tickets: &[Ticket],
        cancel: &dyn ironafs_time::Watch,
        now: Stamp,
    ) -> Result<(), PublishError> {
        let result = self.crossing_at(tickets, cancel, Some(now));
        if result.is_err() {
            self.veto_kind_page();
        }
        result
    }

    /// Checks the held page independently of expiry of the optional call.
    pub(super) fn guard_active_kind(&mut self, earlier: &[Ticket], now: Stamp) -> bool {
        if !self.combined_trial() {
            return true;
        }
        let Some((id, deadline, cancel)) = self.active.as_ref().and_then(|call| {
            call.kind_hand_off
                .map(|_| (call.id, call.deadline, call.cancel.clone()))
        }) else {
            return true;
        };
        if self.guard_kind_page(earlier, cancel.as_ref(), now).is_ok() {
            return true;
        }
        if check_time(deadline, now, Duration::ZERO).is_ok()
            && self
                .active
                .as_ref()
                .is_some_and(|call| call.outcome.is_none())
        {
            self.step_machine(ironafs_rx::machine::Input::Cancel(id), Some(now));
        }
        false
    }

    fn fit_kind_window(
        &mut self,
        request: Deadline,
        now: Stamp,
    ) -> Result<Option<(KindWindow, Stamp)>, NotSentCause> {
        let Some(interval) = kind_interval(request, now, self.margin, self.kind_route_end()) else {
            return Ok(None);
        };
        let Ok(ticks) = u64::try_from(interval.as_nanos()) else {
            return Ok(None);
        };
        let (deadline, built) = self.deadline_from_arrival(ClockKind::Boot, now, interval)?;
        Ok(deadline.map(|deadline| {
            (
                KindWindow {
                    deadline,
                    half: Duration::from_nanos(ticks.div_ceil(2)),
                },
                built,
            )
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
        if self.combined_trial()
            && let Err(error) = self.guard_kind_page(tickets, cancel.as_ref(), now)
        {
            return kind_refusal(error).map_or(Batch::Stop, Batch::Local);
        }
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
            if settlement.is_err() && !self.combined_trial() {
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
        let page = if self.combined_trial() {
            self.guard_kind_page(tickets, call.cancel.as_ref(), now)
        } else {
            Ok(())
        };
        let batch = match decoded {
            Some(Err(_)) => {
                self.kind_records
                    .record(call.link.into(), KindFailure::Skip, now.boot);
                Batch::Stop
            }
            Some(Ok(_)) if let Err(error) = page => {
                kind_refusal(error).map_or(Batch::Stop, Batch::Local)
            }
            Some(Ok(_))
                if call
                    .ticket
                    .as_ref()
                    .is_none_or(|ticket| self.fence_ticket(ticket).is_err()) =>
            {
                Batch::Stop
            }
            Some(Ok(_))
                if self.has_trial()
                    && !self.combined_trial()
                    && self.check_earlier(tickets, now, true).is_err() =>
            {
                Batch::Stop
            }
            Some(Ok(_)) if late => Batch::Late,
            Some(Ok(_)) if self.combined_trial() && !self.ready_at(now) => Batch::Stop,
            Some(Ok(Ok(kinds))) => Batch::Accepted(kinds),
            Some(Ok(Err(_))) => Batch::Doubtful,
            None => Batch::Stop,
        };
        Some(batch)
    }

    fn kind_settlement(
        &mut self,
        call: &Active<'_>,
        outcome: &Outcome,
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
        result: &Outcome,
        now: Option<Stamp>,
    ) -> Option<(Connection<'a>, KindFailure)> {
        let call = self.active.as_ref()?;
        if call.id != id
            || call.kind_hand_off.is_none()
            || self.combined_trial()
                && now.is_none_or(|now| {
                    check_time(call.deadline, now, Duration::ZERO) == Err(NotSentCause::ClockFailed)
                })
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
