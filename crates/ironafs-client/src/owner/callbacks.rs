// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Exactly one Rx acceptor per endpoint. The binding type determines
//! whether the end of a call or retirement of a link ends eligibility.

use ironafs_rx::{
    Peer,
    acceptor::{Acceptor, IdleConnectionKey, Procedure, ReplyId},
    machine::{Counts, DrainRequired, Local},
    packet::DropReason,
};
use ironafs_time::{AwakeInstant, BootInstant, Stamp};

pub(super) enum Callbacks<'a> {
    Sponsored(Acceptor<'a>, &'a [Procedure<'a>]),
    Idle(Acceptor<'a, IdleConnectionKey>),
}

impl Callbacks<'_> {
    pub(super) fn ready(&self) -> Option<ReplyId> {
        match self {
            Self::Sponsored(rx, _) => rx.ready().map(|item| item.id),
            Self::Idle(rx) => rx.ready().map(|item| item.id),
        }
    }

    pub(super) fn due(&self) -> (Option<BootInstant>, Option<AwakeInstant>) {
        match self {
            Self::Sponsored(rx, _) => rx.due(),
            Self::Idle(rx) => rx.due(),
        }
    }

    pub(super) fn tick(&mut self, now: Option<Stamp>) -> Result<(), DrainRequired> {
        match self {
            Self::Sponsored(rx, _) => rx.tick(now),
            Self::Idle(rx) => rx.tick(now),
        }
    }

    pub(super) fn tick_doubt(&mut self, now: Stamp) -> Result<(), DrainRequired> {
        match self {
            Self::Sponsored(rx, _) => rx.tick_doubt(now),
            Self::Idle(rx) => rx.tick_doubt(now),
        }
    }

    pub(super) fn clock_fault(&mut self, observed: Option<Stamp>) -> Result<(), DrainRequired> {
        match self {
            Self::Sponsored(rx, _) => rx.clock_fault(observed),
            Self::Idle(rx) => rx.clock_fault(observed),
        }
    }

    pub(super) fn purge(&mut self, local: Option<Local>) -> Result<(), DrainRequired> {
        match self {
            Self::Sponsored(rx, _) => rx.purge(local),
            Self::Idle(rx) => rx.purge(local),
        }
    }

    pub(super) fn sent(&mut self, id: ReplyId, accepted: bool, at: BootInstant) -> bool {
        match self {
            Self::Sponsored(rx, _) => rx.sent(id, accepted, at),
            Self::Idle(rx) => rx.sent(id, accepted, at),
        }
    }

    pub(super) fn refuse(&mut self, id: ReplyId) -> Result<(), DrainRequired> {
        match self {
            Self::Sponsored(rx, _) => rx.refuse(id),
            Self::Idle(rx) => rx.refuse(id),
        }
    }

    pub(super) fn refuse_prepared(&mut self, id: ReplyId) -> bool {
        match self {
            Self::Sponsored(rx, _) => rx.refuse_prepared(id),
            Self::Idle(rx) => rx.refuse_prepared(id),
        }
    }

    pub(super) fn record_drop(&mut self, peer: Peer, now: Stamp, reason: DropReason) {
        match self {
            Self::Sponsored(rx, _) => rx.record_drop(peer, now, reason),
            Self::Idle(rx) => rx.record_drop(peer, now, reason),
        }
    }

    pub(super) const fn counts(&self) -> &Counts {
        match self {
            Self::Sponsored(rx, _) => rx.counts(),
            Self::Idle(rx) => rx.counts(),
        }
    }

    pub(super) const fn acceptor_reply_refused(&self) -> u64 {
        match self {
            Self::Sponsored(rx, _) => rx.acceptor_reply_refused(),
            Self::Idle(rx) => rx.acceptor_reply_refused(),
        }
    }
}
