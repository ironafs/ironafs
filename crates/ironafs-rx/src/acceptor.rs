// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The single-packet first-read acceptor (rx.md, 5.7 and 5.10).

use alloc::vec::Vec;
use core::{fmt, time::Duration};

use ironafs_time::{AwakeInstant, BootInstant, Stamp};

use crate::machine::{CallId, Counts, DrainRequired, IDENTITIES, Local};
use crate::packet::{
    self, Body, DATA, DropReason, Frame, HEADER_SIZE, Header, NUMBER_MAX, SendHeader,
};
use crate::{AddrFamily, ConnId, NullClass, Peer, SecurityObject, ServiceId};

mod rates;
mod service;

use rates::{Attempt, Rates, SECOND};
use service::Service;

pub use service::{BadService, Procedure, Request};

const SLOT_BYTES: usize = 1540;
const PEER_BYTES: usize = 262_144;
const SLOT_LIMIT: usize = 16;
const TOTAL_BYTES: usize = 8_388_608 - 524_288;
const REPLY_TIME: Duration = Duration::from_secs(60);

/// The outgoing call and endpoint that a reply depends on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SponsorKey {
    /// Outgoing connection.
    pub connection: ConnId,
    /// Live outgoing call.
    pub call: CallId,
    /// Local socket and generation.
    pub local: Local,
    /// Exact remote endpoint.
    pub peer: Peer,
}

/// Current transport facts about an eligible live outgoing call.
/// The owner supplies only permitted anonymous fileserver calls.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sponsor {
    /// Which call it is.
    pub key: SponsorKey,
    /// Time of actual, on-time socket acceptance of request DATA, if any.
    pub accepted: Option<AwakeInstant>,
}

impl Sponsor {
    fn eligible(self, local: Local, peer: Peer, now: Stamp) -> bool {
        self.key.local == local
            && self.key.peer == peer
            && self.accepted.is_some_and(|at| at <= now.awake)
    }
}

/// Handle for a single admitted candidate.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct ReplyId(u64);

/// A reply awaiting arbitration by the owner.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ready {
    /// Candidate handle.
    pub id: ReplyId,
    /// The call to look up again for [`Acceptor::prepare`].
    pub sponsor: SponsorKey,
}

#[derive(Clone, Copy)]
struct Live<'a> {
    id: ReplyId,
    sponsor: Sponsor,
    head: Header,
    answer: Procedure<'a>,
    expires: AwakeInstant,
    accepted: bool,
}

impl Live<'_> {
    fn matches(self, head: Header) -> bool {
        self.head.epoch == head.epoch
            && self.head.connection == head.connection
            && self.head.call == head.call
    }

    fn attempt(self, at: BootInstant) -> Option<Attempt> {
        Some(Attempt {
            ip: self.sponsor.key.peer.0.ip(),
            at,
            identity: self.answer.identity,
            len: HEADER_SIZE.checked_add(self.answer.reply.len())?,
        })
    }
}

struct Slot<'a> {
    local: Local,
    peer: Peer,
    connection: ConnId,
    committed: Option<SendHeader>,
    live: Option<Live<'a>>,
}

/// An encoded answer whose rate and slot state are still provisional.
struct Prepared {
    id: ReplyId,
    attempt: Attempt,
    header: SendHeader,
}

impl Slot<'_> {
    fn knows(&self, head: Header) -> bool {
        self.committed
            .map(|saved| (saved.epoch, saved.connection))
            .into_iter()
            .chain(
                self.live
                    .map(|live| (live.head.epoch, live.head.connection)),
            )
            .any(|identity| identity == (head.epoch, head.connection))
    }

    fn stale(&self, head: Header) -> bool {
        self.committed.is_some_and(|saved| {
            saved.epoch == head.epoch
                && saved.connection == head.connection
                && head.call <= saved.call
        })
    }
}

#[derive(Default)]
enum ClockState {
    #[default]
    Initial,
    Good(Stamp),
    Failed,
    Waiting(Stamp, BootInstant),
}

/// The first-read slot machine for one run and one owner.
pub struct Acceptor<'a> {
    service: Service<'a>,
    slots: Vec<Slot<'a>>,
    rates: Rates,
    clock: ClockState,
    serial: u64,
    action: Option<Prepared>,
    counts: Counts,
    refused: u64,
    aborts: u64,
}

impl<'a> Acceptor<'a> {
    /// Registers a service. Procedures must be in ascending word order.
    ///
    /// # Errors
    ///
    /// Refuses ambiguous shapes, multiple exception procedures or a service
    /// that exceeds the first-read storage or packet limits.
    pub fn new(service: ServiceId, procedures: &'a [Procedure<'a>]) -> Result<Self, BadService> {
        let bytes = TOTAL_BYTES
            .checked_sub(SLOT_BYTES * IDENTITIES + size_of::<Self>())
            .ok_or(BadService)?;
        Ok(Self {
            service: Service::new(service, procedures, bytes)?,
            slots: Vec::new(),
            rates: Rates::default(),
            clock: ClockState::Initial,
            serial: 0,
            action: None,
            counts: Counts::default(),
            refused: 0,
            aborts: 0,
        })
    }

    /// Bounded packet and expiry counts.
    #[must_use]
    pub const fn counts(&self) -> &Counts {
        &self.counts
    }

    /// Records a drop made by the owner before this role's lookup.
    pub fn record_drop(&mut self, peer: crate::Peer, now: Stamp, reason: DropReason) {
        self.counts.drop_packet(peer.0.ip(), now.awake, reason);
    }

    /// Run total of local refusals of ready replies.
    #[must_use]
    pub const fn acceptor_reply_refused(&self) -> u64 {
        self.refused
    }

    /// Run total of valid matching ABORTs.
    #[must_use]
    pub const fn matched_aborts(&self) -> u64 {
        self.aborts
    }

    /// Earliest clock-wait completion and reply expiry.
    #[must_use]
    pub fn due(&self) -> (Option<BootInstant>, Option<AwakeInstant>) {
        let boot = match self.clock {
            ClockState::Waiting(_, since) => since.checked_add(SECOND),
            _ => None,
        };
        (boot, self.lives().map(|live| live.expires).min())
    }

    fn lives(&self) -> impl Iterator<Item = Live<'a>> + '_ {
        self.slots.iter().filter_map(|slot| slot.live)
    }

    /// Earliest queued candidate, if a send can be prepared.
    #[must_use]
    pub fn ready(&self) -> Option<Ready> {
        if self.action.is_some() {
            return None;
        }
        self.lives()
            .filter(|live| !live.accepted)
            .map(|live| Ready {
                id: live.id,
                sponsor: live.sponsor.key,
            })
            .min_by_key(|ready| ready.id)
    }

    /// Applies a time step. A missing sample ends live calls and starts the wait.
    ///
    /// # Errors
    ///
    /// A prepared send must be resolved first.
    pub fn tick(&mut self, now: Option<Stamp>) -> Result<(), DrainRequired> {
        self.unprepared()?;
        let Some(now) = now else {
            self.purge_live();
            self.clock = ClockState::Failed;
            return Ok(());
        };
        self.clock = match self.clock {
            ClockState::Good(last) | ClockState::Waiting(last, _)
                if now.doubt.boot != last.doubt.boot
                    || now.boot < last.boot
                    || now.awake < last.awake =>
            {
                self.purge_live();
                ClockState::Waiting(now, now.boot)
            }
            ClockState::Failed => ClockState::Waiting(now, now.boot),
            ClockState::Waiting(_, since)
                if now
                    .boot
                    .checked_duration_since(since)
                    .is_none_or(|age| age < SECOND) =>
            {
                ClockState::Waiting(now, since)
            }
            ClockState::Waiting(..) => {
                self.rates = Rates::default();
                ClockState::Good(now)
            }
            ClockState::Initial | ClockState::Good(_) => {
                self.rates.age(now.boot);
                ClockState::Good(now)
            }
        };
        for slot in &mut self.slots {
            if slot.live.is_some_and(|live| now.awake >= live.expires) {
                slot.live = None;
                self.counts
                    .drop_packet(slot.peer.0.ip(), now.awake, DropReason::ReplyExpired);
            }
        }
        self.release_empty();
        Ok(())
    }

    fn unprepared(&self) -> Result<(), DrainRequired> {
        if self.action.is_some() {
            Err(DrainRequired)
        } else {
            Ok(())
        }
    }

    fn release_empty(&mut self) {
        self.slots
            .retain(|slot| slot.live.is_some() || slot.committed.is_some());
    }

    fn purge_live(&mut self) {
        for slot in &mut self.slots {
            slot.live = None;
        }
        self.release_empty();
    }

    /// Reads a routed frame after the owner's pre-lookup and eligibility checks.
    /// Supply current sponsors in input order to break acceptance-time ties.
    ///
    /// # Errors
    ///
    /// A prepared send must be resolved first.
    pub fn read(
        &mut self,
        local: Local,
        frame: Frame<'_>,
        now: Stamp,
        sponsors: &[Sponsor],
    ) -> Result<(), DrainRequired> {
        self.tick(Some(now))?;
        let peer = frame.peer();
        let head = frame.header();
        let index = self
            .slots
            .iter()
            .position(|slot| slot.local == local && slot.peer == peer);
        let result = if !head.from_initiator() || peer.0.is_ipv4() != (local.0 == AddrFamily::V4) {
            Err(DropReason::Unmatched)
        } else if head.packet_type == DATA {
            self.start(local, frame, now, sponsors, index)
        } else {
            self.end_packet(frame, index)
        };
        if let Err(reason) = result {
            self.counts.drop_packet(peer.0.ip(), now.awake, reason);
        }
        Ok(())
    }

    fn start(
        &mut self,
        local: Local,
        frame: Frame<'_>,
        now: Stamp,
        sponsors: &[Sponsor],
        index: Option<usize>,
    ) -> Result<(), DropReason> {
        let head = frame.header();
        let peer = frame.peer();
        let existing = index.and_then(|i| self.slots.get(i));
        if head.sequence == 0
            && existing
                .and_then(|slot| slot.live)
                .is_some_and(|live| live.matches(head))
        {
            return Err(DropReason::BadSequence);
        }
        let numbered = head.sequence == 1 || existing.is_some_and(|slot| slot.knows(head));
        if (numbered && head.call > NUMBER_MAX) || existing.is_some_and(|slot| slot.stale(head)) {
            return Err(DropReason::StaleCall);
        }
        if !head.starts_incoming() {
            return Err(DropReason::Unmatched);
        }
        if head.service != self.service.id {
            return Err(DropReason::NoService);
        }
        if head.security_index != NullClass.index() {
            return Err(DropReason::BadSecurityIndex);
        }
        let Body::Data(bytes) = frame.decode_body(NullClass)? else {
            return Err(DropReason::Unmatched);
        };
        let answer = self.service.answer(bytes)?;
        if !matches!(self.clock, ClockState::Good(_)) || sponsors.len() > IDENTITIES {
            return Err(DropReason::OverloadDropped);
        }
        let sponsor = sponsors
            .iter()
            .copied()
            .filter(|candidate| {
                candidate.eligible(local, peer, now)
                    && existing.is_none_or(|slot| slot.connection == candidate.key.connection)
            })
            .min_by_key(|candidate| candidate.accepted)
            .ok_or(DropReason::Unmatched)?;
        if existing.is_some_and(|slot| slot.live.is_some_and(|live| !live.accepted)) {
            return Err(DropReason::Unmatched);
        }
        let serial = self
            .serial
            .checked_add(1)
            .ok_or(DropReason::OverloadDropped)?;
        let live = Live {
            id: ReplyId(serial),
            sponsor,
            head,
            answer,
            accepted: false,
            expires: now
                .awake
                .checked_add(REPLY_TIME)
                .ok_or(DropReason::OverloadDropped)?,
        };
        let attempt = live.attempt(now.boot).ok_or(DropReason::ReplyRefused)?;
        self.rates
            .vacancy(attempt)
            .ok_or(DropReason::OverloadDropped)?;
        if let Some(slot) = index.and_then(|i| self.slots.get_mut(i)) {
            slot.live = Some(live);
        } else {
            let peer_slots = self
                .slots
                .iter()
                .filter(|slot| slot.peer.0.ip() == peer.0.ip())
                .count();
            if self.slots.len() >= IDENTITIES || peer_slots >= SLOT_LIMIT {
                return Err(DropReason::OverloadDropped);
            }
            self.slots
                .try_reserve_exact(1)
                .map_err(|_| DropReason::OverloadDropped)?;
            self.slots.push(Slot {
                local,
                peer,
                connection: sponsor.key.connection,
                committed: None,
                live: Some(live),
            });
        }
        self.serial = serial;
        Ok(())
    }

    fn end_packet(&mut self, frame: Frame<'_>, index: Option<usize>) -> Result<(), DropReason> {
        let head = frame.header();
        let slot = index
            .and_then(|i| self.slots.get_mut(i))
            .ok_or(DropReason::Unmatched)?;
        let live = slot
            .live
            .filter(|live| live.matches(head))
            .ok_or(DropReason::Unmatched)?;
        match frame.decode_body(NullClass)? {
            Body::Abort(_) => self.aborts = self.aborts.saturating_add(1),
            Body::Ack(ack)
                if live.accepted
                    && ack.reason == 8
                    && ack.first_packet == 2
                    && ack.entries.is_empty() => {}
            _ => return Ok(()),
        }
        self.counts.mismatches(
            head.service != self.service.id,
            head.security_index != NullClass.index(),
        );
        slot.live = None;
        self.release_empty();
        Ok(())
    }

    /// Ends a sponsor. Report whether its connection still has an eligible call.
    ///
    /// # Errors
    ///
    /// A prepared send must be resolved first.
    pub fn sponsor_ended(
        &mut self,
        connection: ConnId,
        call: CallId,
        connection_eligible: bool,
    ) -> Result<(), DrainRequired> {
        self.unprepared()?;
        self.slots.retain_mut(|slot| {
            if slot.connection != connection {
                return true;
            }
            if slot.live.is_some_and(|live| live.sponsor.key.call == call) {
                slot.live = None;
            }
            connection_eligible && (slot.live.is_some() || slot.committed.is_some())
        });
        Ok(())
    }

    /// Purges one local generation, or all slots with `None`. Quotas are run-wide.
    ///
    /// # Errors
    ///
    /// A prepared send must be resolved first.
    pub fn purge(&mut self, local: Option<Local>) -> Result<(), DrainRequired> {
        self.unprepared()?;
        self.slots
            .retain(|slot| local.is_some_and(|local| local != slot.local));
        Ok(())
    }

    fn pending(&mut self, id: ReplyId) -> Option<&mut Slot<'a>> {
        self.slots.iter_mut().find(|slot| {
            slot.live
                .is_some_and(|live| !live.accepted && live.id == id)
        })
    }

    /// Refuses a queued reply before any attempt.
    ///
    /// # Errors
    ///
    /// A prepared send must be resolved first.
    pub fn refuse(&mut self, id: ReplyId) -> Result<(), DrainRequired> {
        self.unprepared()?;
        if let Some(slot) = self.pending(id) {
            slot.live = None;
            self.refused = self.refused.saturating_add(1);
            self.release_empty();
        }
        Ok(())
    }

    /// Writes the one reply for an immediate socket attempt. Returns its length.
    /// Supply freshly checked sponsor facts for this arbitration. Report the
    /// outcome with [`Self::sent`] or [`Self::refuse_prepared`] before handing
    /// back control to the machine.
    /// `None` means that there is nothing to send for this handle.
    ///
    /// # Errors
    ///
    /// An earlier prepared send must be resolved first.
    pub fn prepare(
        &mut self,
        id: ReplyId,
        now: Stamp,
        sponsor: Option<Sponsor>,
        out: &mut [u8],
    ) -> Result<Option<usize>, DrainRequired> {
        self.tick(Some(now))?;
        Ok(self.encode(id, now, sponsor, out))
    }

    fn encode(
        &mut self,
        id: ReplyId,
        now: Stamp,
        sponsor: Option<Sponsor>,
        out: &mut [u8],
    ) -> Option<usize> {
        let live = self.pending(id)?.live?;
        let SponsorKey { local, peer, .. } = live.sponsor.key;
        if sponsor != Some(live.sponsor) || !live.sponsor.eligible(local, peer, now) {
            self.refuse(id).ok()?;
            return None;
        }
        let attempt = live.attempt(now.boot)?;
        if self.rates.vacancy(attempt).is_none() {
            self.counts
                .drop_packet(attempt.ip, now.awake, DropReason::OverloadDropped);
            self.end(id);
            return None;
        }
        let slot = self
            .slots
            .iter_mut()
            .find(|slot| slot.live.is_some_and(|call| call.id == id))?;
        let head = live.head;
        let previous = slot
            .committed
            .filter(|saved| saved.epoch == head.epoch && saved.connection == head.connection);
        let header = SendHeader {
            epoch: head.epoch,
            connection: head.connection,
            call: head.call,
            serial: packet::next_serial(previous.map_or(0, |saved| saved.serial)),
            service: self.service.id,
        };
        let Ok(len) = packet::encode_reply(header, live.answer.reply, out) else {
            self.counts
                .drop_packet(attempt.ip, now.awake, DropReason::EncodeRefused);
            self.end(id);
            return None;
        };
        self.action = Some(Prepared {
            id,
            attempt,
            header,
        });
        Some(len)
    }

    fn end(&mut self, id: ReplyId) {
        if let Some(slot) = self.pending(id) {
            slot.live = None;
        }
        self.release_empty();
    }

    /// Discards an answer that the transport refused before a socket attempt.
    #[must_use = "a wrong id leaves the attempt outstanding"]
    pub fn refuse_prepared(&mut self, id: ReplyId) -> bool {
        if self.action.as_ref().is_none_or(|action| action.id != id) {
            return false;
        }
        self.action = None;
        self.end(id);
        self.refused = self.refused.saturating_add(1);
        true
    }

    /// Commits the attempt. Socket failure still consumes its allowance and
    /// advances identity state, and ends the live call.
    #[must_use = "a wrong id leaves the attempt outstanding"]
    pub fn sent(&mut self, id: ReplyId, accepted: bool) -> bool {
        let Some(prepared) = self.action.as_ref().filter(|action| action.id == id) else {
            return false;
        };
        let Some(stamp) = self.rates.vacancy(prepared.attempt) else {
            return false;
        };
        *stamp = Some(prepared.attempt);
        let header = prepared.header;
        self.action = None;
        if let Some(slot) = self.pending(id) {
            slot.committed = Some(header);
            if accepted && let Some(live) = &mut slot.live {
                live.accepted = true;
            }
        }
        if !accepted {
            self.end(id);
        }
        true
    }
}

impl fmt::Debug for Acceptor<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Acceptor").finish_non_exhaustive()
    }
}

const _: () = assert!(size_of::<Slot<'_>>() <= SLOT_BYTES);
const _: () = assert!(SLOT_LIMIT * SLOT_BYTES <= PEER_BYTES);
