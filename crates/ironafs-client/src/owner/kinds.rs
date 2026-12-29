// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Optional inline status calls and their request-local settlement.

use core::time::Duration;
use std::collections::VecDeque;

use ironafs_proto::{FileId, ObjectKind, fs::InlineBulkStatus};
use ironafs_rx::{
    NoReplyCause, NotSentCause, Peer, RpcError,
    machine::{CallId, Failure, Outcome},
};
use ironafs_time::{BootInstant, ClockKind, Deadline, DeadlineError, Stamp, WatchRef};
use ironafs_vfs::NodeKind;

use super::{
    Connection, Owner,
    calls::{Call, CallError, PublishError, Ticket, check_time},
};
use crate::{Context, Datagram, Server};

#[cfg(test)]
mod tests;

const SECOND: Duration = Duration::from_secs(1);
const MIN_INTERVAL: Duration = Duration::from_millis(500);
const RECORD_TTL: Duration = Duration::from_secs(3_600);
const RECORD_LIMIT: usize = 64;

#[derive(Clone, Copy, Debug)]
struct KindWindow {
    deadline: Deadline,
    half: Duration,
}

fn kind_interval(request: Deadline, now: Stamp, margin: Duration) -> Option<Duration> {
    let own_end = now.boot.checked_add(SECOND)?;
    let reserve = u64::try_from(SECOND.as_nanos()).ok()?;
    let request_end = BootInstant::from_nanos(
        request
            .boot_at()?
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
        let window = match self.fit_kind_window(request, now) {
            Ok(Some(window)) => window,
            Ok(None) => return (hints, None),
            Err(cause) => return (hints, Some(cause)),
        };
        let Some(connection) = tickets
            .last()
            .filter(|ticket| ticket.server == Server::File)
            .map(Ticket::connection)
        else {
            return (hints, None);
        };
        let Some(link) = self.links.get(&connection).copied() else {
            return (hints, None);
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
            let batch = self.kind_batch(link, ids, window, cancel);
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
        let Some(interval) = kind_interval(request, now, self.margin) else {
            return Ok(None);
        };
        let Ok(ticks) = u64::try_from(interval.as_nanos()) else {
            return Ok(None);
        };
        let deadline = match self.deadline_from_arrival(ClockKind::Boot, now, interval) {
            Ok(deadline) => deadline,
            Err(DeadlineError::Overflow) => return Ok(None),
            Err(_) => return Err(NotSentCause::ClockFailed),
        };
        Ok(Some(KindWindow {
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
        if let Err(error) = self.begin_call(call, Some(hand_off)) {
            return match error {
                RpcError::NotSent(NotSentCause::Closed) => Batch::Local(NotSentCause::Closed),
                _ => Batch::Stop,
            };
        }
        self.drive_call(|owner| owner.take_kind_batch(&request))
    }

    fn take_kind_batch(&mut self, request: &InlineBulkStatus<'_>) -> Option<Batch> {
        self.finish_close();
        self.active.as_ref()?.outcome.as_ref()?;
        self.drain_sends();
        let mut call = self.active.take()?;
        let outcome = call.outcome.take()?;
        if call.cancel.is_set() {
            return Some(Batch::Local(NotSentCause::Cancelled));
        }
        if let Err(cause) = self.check(Server::File, Some(call.link.wire), true) {
            return Some(Batch::Local(cause));
        }
        let now = match self.observe() {
            Ok(now) => now,
            Err(cause) => return Some(Batch::Local(cause)),
        };
        let time = check_time(call.deadline, now, Duration::ZERO);
        if matches!(time, Err(NotSentCause::ClockFailed)) {
            return Some(Batch::Local(NotSentCause::ClockFailed));
        }
        match call.refusal {
            Some(CallError::Rpc(RpcError::NoReply(NoReplyCause::ClockFailed))) => {
                return Some(Batch::Local(NotSentCause::ClockFailed));
            }
            Some(CallError::Rpc(RpcError::NotSent(cause)))
                if matches!(
                    cause,
                    NotSentCause::Closed
                        | NotSentCause::ClockFailed
                        | NotSentCause::Cancelled
                        | NotSentCause::Security(_)
                ) =>
            {
                return Some(Batch::Local(cause));
            }
            _ => {}
        }
        let batch = match outcome {
            Outcome::Completed(reply) => match request.decode(&reply.bytes) {
                Err(_) => {
                    self.defer_kind_failure(call.link, KindFailure::Skip, Some(now));
                    Batch::Stop
                }
                Ok(_) if time.is_err() => Batch::Late,
                Ok(_)
                    if call
                        .ticket
                        .as_ref()
                        .is_none_or(|ticket| self.fence_ticket(ticket).is_err()) =>
                {
                    Batch::Stop
                }
                Ok(Ok(kinds)) => Batch::Accepted(kinds),
                Ok(Err(_)) => Batch::Doubtful,
            },
            Outcome::Aborted(-455, _) if time.is_ok() => {
                self.kind_records
                    .record(call.link.into(), KindFailure::Skip, now.boot);
                Batch::Stop
            }
            Outcome::Failed(Failure::DeadlineExceeded { clock_failed: true }, _) => {
                Batch::Local(NotSentCause::ClockFailed)
            }
            Outcome::Aborted(..) | Outcome::Failed(..) => Batch::Stop,
        };
        Some(batch)
    }

    pub(super) fn kind_transport_failure(
        &self,
        id: CallId,
        result: &Outcome,
    ) -> Option<(Connection<'a>, KindFailure)> {
        let call = self.active.as_ref()?;
        if call.id != id
            || call.kind_hand_off.is_none()
            || !call.handed
            || call.refusal.is_some()
            || call.cancel.is_set()
            || self
                .check(Server::File, Some(call.link.wire), true)
                .is_err()
        {
            return None;
        }
        let failure = match result {
            Outcome::Failed(
                Failure::Timeout
                | Failure::DeadlineExceeded {
                    clock_failed: false,
                },
                _,
            ) => KindFailure::Silence,
            Outcome::Failed(Failure::ReplyTooLarge | Failure::ProtocolViolation, _) => {
                KindFailure::Skip
            }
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
        if let Some(now) = now.or_else(|| self.sample_clock().ok()) {
            self.kind_records.record(link.into(), failure, now.boot);
        }
    }
}
