// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Claim oracle over the world's journal and device writes.

use std::{
    collections::{BTreeSet, VecDeque},
    ops::Bound::{Excluded, Unbounded},
};

use ironafs_time::{BootInstant, Stamp, Waited};

use super::{
    REQUEST_TIME, ResultCode, SECOND,
    wire::{Observation, Receive},
};

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Violation {
    StaleClaim(u64),
    RequestJournal(u64),
    UnboundClaim,
    SocketJournal,
}

#[derive(Debug, PartialEq, Eq)]
pub(super) struct Lost(pub u64, pub BTreeSet<u8>);

/// Independent reading of the packet table from the delivered bytes.
fn fences(bytes: &[u8], cut: bool) -> bool {
    match bytes.get(20) {
        Some(2 | 4) => false,
        Some(1) if bytes.get(21).is_some_and(|flags| flags & 0xf1 == 0) => false,
        Some(1) if !cut && bytes.len() == 32 => {
            let number = u32::from_be_bytes(bytes[8..12].try_into().unwrap());
            !(bytes[7].is_multiple_of(4)
                && (1..=i32::MAX.cast_unsigned()).contains(&number)
                && bytes[12..16] == [0, 0, 0, 1]
                && matches!(bytes[21], 5 | 7)
                && bytes[22..] == [0, 0, 0, 0, 0, 1, 0, 1, 0, 2])
        }
        _ => true,
    }
}

fn fresh(empty: Option<(usize, Stamp)>, now: Option<Stamp>) -> Option<usize> {
    let ((at, empty), now) = empty.zip(now)?;
    (empty.doubt.boot == now.doubt.boot
        && now
            .boot
            .checked_duration_since(empty.boot)
            .is_some_and(|age| age < SECOND))
    .then_some(at)
}

fn received(input: &Receive) -> (bool, Option<u8>, Option<u8>) {
    match input {
        Receive::Packet(p) => (fences(&p.bytes, p.cut), p.change, p.report),
        Receive::Error(report) => (true, None, *report),
        Receive::Interrupted => (false, None, None),
    }
}

#[derive(Default)]
struct Requests {
    seen: BTreeSet<u64>,
    open: Option<(u64, Option<(BootInstant, u64)>)>,
}

impl Requests {
    fn start(&mut self, id: u64, now: Option<Stamp>) -> Result<(), Violation> {
        if !self.seen.insert(id) {
            return Err(Violation::RequestJournal(id));
        }
        let deadline =
            now.and_then(|now| Some((now.boot.checked_add(REQUEST_TIME)?, now.doubt.boot)));
        self.open = Some((id, deadline));
        Ok(())
    }

    fn finish(&mut self, id: u64, now: Option<Stamp>) -> Result<bool, Violation> {
        let on_time = self.on_time(id, now)?;
        self.open = None;
        Ok(on_time)
    }

    fn on_time(&self, id: u64, now: Option<Stamp>) -> Result<bool, Violation> {
        let (_, deadline) = self
            .open
            .filter(|(open, _)| *open == id)
            .ok_or(Violation::RequestJournal(id))?;
        Ok(deadline
            .zip(now)
            .is_some_and(|((due, doubt), now)| now.boot < due && now.doubt.boot == doubt))
    }

    fn unclaimed_write(&mut self, id: u64, code: ResultCode) -> Result<(), Violation> {
        match code {
            ResultCode::Value(_) | ResultCode::Absent(_) => Err(Violation::RequestJournal(id)),
            _ => self.finish(id, None).map(|_| ()),
        }
    }
}

fn record_loss(lost: &mut Vec<Lost>, unreported: &BTreeSet<u8>, id: u64, version: u8) {
    let missed: BTreeSet<_> = unreported
        .range((Excluded(&version), Unbounded))
        .copied()
        .collect();
    if !missed.is_empty() {
        lost.push(Lost(id, missed));
    }
}

fn claimed_write(tail: &[Observation], id: u64) -> Result<ResultCode, Violation> {
    use Observation::{Drop, Queued, Sample, Stop};

    match tail
        .iter()
        .find(|event| !matches!(event, Sample(_) | Stop | Queued(_) | Drop(_)))
    {
        Some(Observation::Write(written, code, _)) if *written == id => Ok(*code),
        _ => Err(Violation::RequestJournal(id)),
    }
}

fn handoff_matches(
    handed: Option<(u64, u8, usize)>,
    id: u64,
    version: u8,
    fence: usize,
    last_input: usize,
    empty: Option<usize>,
) -> bool {
    handed.is_some_and(|(sent, minimum, when)| {
        sent == id
            && version >= minimum
            && when >= fence
            && empty.is_some_and(|read| when < read && last_input <= read)
    })
}

pub(super) fn check(trace: &[Observation]) -> Result<Vec<Lost>, Violation> {
    let mut lost = Vec::new();
    let mut unreported = BTreeSet::new();
    let mut required = 0;
    let (mut fence, mut last_input) = (0, 0);
    let mut previous_sample: Option<Stamp> = None;
    let mut empty: Option<(usize, Stamp)> = None;
    let mut socket = VecDeque::new();
    let mut stopped = false;
    let mut write_refused = false;
    let mut requests = Requests::default();
    let mut reference = None;
    let mut handed = None;
    let mut claimed = false;
    for (at, observation) in trace.iter().enumerate() {
        match observation {
            Observation::Sample(now) => {
                let since = reference.get_or_insert(now.boot);
                if let Some(previous) = previous_sample {
                    if now.doubt.boot > previous.doubt.boot {
                        *since = now.boot;
                        empty = None;
                    }
                    if now.doubt.boot > previous.doubt.boot || now.episodes > previous.episodes {
                        fence = at;
                    }
                }
                let base = empty.map_or(*since, |(_, stamp)| stamp.boot.max(*since));
                if now
                    .boot
                    .checked_duration_since(base)
                    .is_some_and(|age| age >= SECOND)
                {
                    *since = now.boot;
                    fence = at;
                }
                previous_sample = Some(*now);
            }
            Observation::Empty if !socket.is_empty() => return Err(Violation::SocketJournal),
            Observation::Empty => empty = previous_sample.map(|stamp| (at, stamp)),
            Observation::Queued(input) => socket.push_back(input),
            Observation::Stop | Observation::Wait(Waited::ClockFailed) => stopped = true,
            Observation::Request(id) => requests.start(*id, previous_sample)?,
            Observation::Route => fence = at,
            Observation::Location(Some(old), Some(new)) if old != new => fence = at,
            Observation::Input(input) => {
                if socket.pop_front() != Some(input) {
                    return Err(Violation::SocketJournal);
                }
                last_input = at;
                let (crosses, change, report) = received(input);
                if crosses || report.is_some() {
                    fence = at;
                }
                required = required.max(change.unwrap_or(0)).max(report.unwrap_or(0));
                if let Some(version) = report {
                    unreported.remove(&version);
                }
            }
            Observation::Drop(version) => {
                unreported.insert(*version);
            }
            Observation::Handed(id, version) => {
                let on_time = requests.on_time(*id, previous_sample)?;
                if !on_time || stopped || fresh(empty, previous_sample).is_none() {
                    return Err(Violation::StaleClaim(*id));
                }
                handed = Some((*id, *version, at));
            }
            Observation::Claimed => {
                let (id, _) = requests.open.ok_or(Violation::UnboundClaim)?;
                // Look ahead only to pair the write. Judge it against the state at claim.
                let code = claimed_write(&trace[at + 1..], id)?;
                let on_time = requests.finish(id, previous_sample)?;
                claimed = true;
                let (ResultCode::Value(version) | ResultCode::Absent(version)) = code else {
                    continue;
                };
                let empty_at_claim = fresh(empty, previous_sample);
                if stopped
                    || version < required
                    || !on_time
                    || !handoff_matches(handed, id, version, fence, last_input, empty_at_claim)
                {
                    return Err(Violation::StaleClaim(id));
                }
                record_loss(&mut lost, &unreported, id, version);
            }
            Observation::Write(id, _, _) if write_refused => {
                return Err(Violation::RequestJournal(*id));
            }
            Observation::Write(id, code, accepted) => {
                if !std::mem::take(&mut claimed) {
                    requests.unclaimed_write(*id, *code)?;
                }
                write_refused = !accepted;
                stopped |= write_refused;
            }
            Observation::Wait(_) | Observation::Location(..) => {}
        }
    }
    Ok(lost)
}

#[cfg(test)]
mod tests;
