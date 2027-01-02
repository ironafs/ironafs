// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The checker verifies the proof for server answers and the order of checks,
//! stops and writes. Named scenarios verify the exact device error status
//! and the conditions that should produce it.

use std::{
    collections::{BTreeSet, VecDeque},
    ops::Bound::{Excluded, Unbounded},
};

use ironafs_time::{BootInstant, Stamp, Waited};

use super::{Observation, REQUEST_TIME, Receive, ResultCode, SECOND};

#[derive(Debug, PartialEq, Eq)]
/// A claim or ordering failure identified in the journal.
pub enum Violation {
    /// A hand-off or claim lacked valid evidence for this request.
    StaleClaim(u64),
    /// The request or its write was missing, repeated or out of order.
    RequestJournal(u64),
    /// There was no current request to claim.
    UnboundClaim,
    /// The receive order differed from the socket queue.
    SocketJournal,
}

#[derive(Debug, PartialEq, Eq)]
/// The request and the unreported versions it missed.
pub struct Lost(pub u64, pub BTreeSet<u8>);

/// Independent reading of the packet table from the delivered bytes.
fn fences(bytes: &[u8], cut: bool) -> bool {
    match bytes.get(20) {
        Some(2 | 4) => false,
        Some(1) if bytes.get(21).is_some_and(|flags| flags & 0xf1 == 0) => false,
        Some(1) if !cut && bytes.len() == 32 => {
            let Some(number) = bytes.get(8..).and_then(<[_]>::first_chunk::<4>) else {
                return true;
            };
            let number = u32::from_be_bytes(*number);
            !(bytes
                .get(7)
                .is_some_and(|channel| channel.is_multiple_of(4))
                && (1..=i32::MAX.cast_unsigned()).contains(&number)
                && bytes.get(12..16) == Some(&[0, 0, 0, 1])
                && matches!(bytes.get(21), Some(5 | 7))
                && bytes.get(22..) == Some(&[0, 0, 0, 0, 0, 1, 0, 1, 0, 2]))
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

#[derive(Clone, Copy, PartialEq, Eq)]
enum StopKind {
    World { receive_allowed: bool },
    Ordinary,
    Terminal,
    Cutoff,
}

#[derive(Default)]
struct Requests {
    open: Option<(u64, Option<(BootInstant, u64)>)>,
    entered: bool,
    checked: Option<usize>,
    repeated: bool,
}

impl Requests {
    fn start(&mut self, id: u64, now: Option<Stamp>) {
        let deadline =
            now.and_then(|now| Some((now.boot.checked_add(REQUEST_TIME)?, now.doubt.boot)));
        self.open = Some((id, deadline));
        self.entered = false;
        self.checked = None;
        self.repeated = false;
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

    fn id(&self) -> Result<u64, Violation> {
        self.open.map(|(id, _)| id).ok_or(Violation::UnboundClaim)
    }

    fn enter(&mut self) -> Result<(), Violation> {
        let id = self.id()?;
        if std::mem::replace(&mut self.entered, true) {
            return Err(Violation::RequestJournal(id));
        }
        Ok(())
    }

    fn ask(&mut self, at: usize) -> Result<(), Violation> {
        let id = self.id()?;
        if !self.entered || self.checked.replace(at).is_some() {
            return Err(Violation::RequestJournal(id));
        }
        Ok(())
    }

    fn unclaimed_write(
        &mut self,
        id: u64,
        code: ResultCode,
        stopped: bool,
    ) -> Result<(), Violation> {
        match code {
            ResultCode::Value(_)
            | ResultCode::Absent(_)
            | ResultCode::Unversioned
            | ResultCode::Access
            | ResultCode::Error(_)
            | ResultCode::Local(_) => Err(Violation::RequestJournal(id)),
            ResultCode::DriverSuccess if self.entered => Err(Violation::RequestJournal(id)),
            ResultCode::DeviceError(status)
                if status == 0 || self.entered && self.checked.is_none() && !stopped =>
            {
                Err(Violation::RequestJournal(id))
            }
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

fn claimed_write(tail: &[Observation], id: u64) -> Result<Option<ResultCode>, Violation> {
    use Observation::{
        Checking, Claimed, CoreEntered, Cutoff, Drop, ErrorClaimed, NoReply, OwnerSampleFailed,
        Queued, Request, Sample, Stop, TerminalStop, TimeoutClaimed, WorldSample,
        WorldSampleFailed, WorldStop, Write,
    };

    let mut serial = true;
    for event in tail {
        match *event {
            Write(written, code, _) if written == id && serial => return Ok(Some(code)),
            Cutoff if serial => return Ok(None),
            Cutoff | Request(_) | NoReply(_) | CoreEntered | Checking | Claimed | ErrorClaimed
            | TimeoutClaimed | Write(..) => break,
            Sample(_) | WorldSample(_) | OwnerSampleFailed | WorldSampleFailed | Stop
            | TerminalStop | WorldStop | Queued(_) | Drop(_) => {}
            _ => serial = false,
        }
    }
    Err(Violation::RequestJournal(id))
}

#[derive(Clone, Copy)]
struct Handoff {
    minimum: u8,
    first: usize,
    last: usize,
}

impl Handoff {
    fn record(handed: &mut Option<Self>, version: u8, at: usize) {
        if let Some(previous) = handed {
            previous.minimum = previous.minimum.max(version);
            previous.last = at;
        } else {
            *handed = Some(Self {
                minimum: version,
                first: at,
                last: at,
            });
        }
    }

    fn matches(self, version: Option<u8>, fence: usize, empty: Option<usize>) -> bool {
        version.is_none_or(|version| version >= self.minimum)
            && self.first >= fence
            && empty.is_some_and(|read| self.last < read)
    }
}

#[derive(Default)]
struct Evidence {
    file: Option<Handoff>,
    fence: usize,
    last_input: usize,
    last_send: Option<usize>,
    empty: Option<(usize, Stamp)>,
    owner_sample: Option<usize>,
}

impl Evidence {
    fn drained(&self, now: Option<Stamp>, checked: Option<usize>) -> Option<usize> {
        let check = checked?;
        let owner_sample = self.owner_sample?;
        fresh(self.empty, now)
            .filter(|_| self.last_send.is_none_or(|send| send < check))
            .filter(|read| self.last_input <= *read && check < *read && *read < owner_sample)
    }

    fn claim(
        &self,
        id: u64,
        code: ResultCode,
        live: bool,
        now: Option<Stamp>,
        required: u8,
        checked: Option<usize>,
    ) -> Result<Option<u8>, Violation> {
        use ResultCode::{Absent, Access, Error, Local, Unversioned, Value};

        let version = match code {
            Value(version) | Absent(version) => Some(version),
            _ => None,
        };
        let server = matches!(code, Value(_) | Absent(_) | Access | Unversioned | Error(_));
        if (server || matches!(code, Local(_))) && !live
            || server
                && !self
                    .file
                    .is_some_and(|h| h.matches(version, self.fence, self.drained(now, checked)))
            || version.is_some_and(|version| version < required)
        {
            Err(Violation::StaleClaim(id))
        } else {
            Ok(version)
        }
    }
}

fn sample_crosses(
    previous: Option<Stamp>,
    now: Stamp,
    reference: &mut Option<BootInstant>,
    empty: &mut Option<(usize, Stamp)>,
) -> bool {
    let since = reference.get_or_insert(now.boot);
    let boot_doubt = previous.is_some_and(|before| now.doubt.boot > before.doubt.boot);
    if boot_doubt {
        *since = now.boot;
        *empty = None;
    }
    let base = empty.map_or(*since, |(_, stamp)| stamp.boot.max(*since));
    let gap = now
        .boot
        .checked_duration_since(base)
        .is_some_and(|age| age >= SECOND);
    if gap {
        *since = now.boot;
    }
    boot_doubt || gap || previous.is_some_and(|before| now.episodes > before.episodes)
}

#[derive(Default)]
struct Submission {
    requests: Requests,
    stop: Option<StopKind>,
    authorised: bool,
    failed_write: bool,
}

impl Submission {
    fn stop_observed(&self) -> bool {
        matches!(
            self.stop,
            Some(StopKind::Ordinary | StopKind::Terminal | StopKind::Cutoff)
        )
    }

    fn arrive(&mut self, id: u64) -> Result<(), Violation> {
        if self.stop_observed() || self.requests.open.is_some() || self.authorised {
            return Err(Violation::RequestJournal(id));
        }
        if let Some(StopKind::World { receive_allowed }) = &mut self.stop
            && !std::mem::take(receive_allowed)
        {
            return Err(Violation::RequestJournal(id));
        }
        Ok(())
    }

    fn world_stop(&mut self) {
        self.stop.get_or_insert(StopKind::World {
            receive_allowed: !self.authorised && self.requests.open.is_none(),
        });
    }

    fn discard_opening(&mut self, evidence: &mut Evidence) -> Result<(), Violation> {
        let request = &mut self.requests;
        let id = request.id()?;
        if self.stop.is_some()
            || request.repeated
            || request.checked.is_some()
            || !evidence
                .file
                .is_some_and(|file| file.first == file.last && file.first < evidence.fence)
        {
            return Err(Violation::RequestJournal(id));
        }
        request.repeated = true;
        evidence.file = None;
        Ok(())
    }

    fn grant(
        &mut self,
        claim: &Observation,
        tail: &[Observation],
        evidence: &Evidence,
        now: Option<Stamp>,
        required: u8,
    ) -> Result<Option<(u64, u8)>, Violation> {
        let id = self.requests.id()?;
        if self.stop_observed() {
            return Err(Violation::RequestJournal(id));
        }
        let code = claimed_write(tail, id)?;
        let abandoned = code.is_none();
        let device_error = matches!(code, Some(ResultCode::DeviceError(_)));
        let timeout = matches!(claim, Observation::TimeoutClaimed);
        let error_only = timeout || matches!(claim, Observation::ErrorClaimed);
        if error_only
            && !(abandoned || device_error || timeout && code == Some(ResultCode::TimedOut))
            || matches!(
                code,
                Some(ResultCode::DeviceError(0) | ResultCode::DriverSuccess)
            )
            || (self.requests.entered || device_error || abandoned || timeout)
                && self.requests.checked.is_none()
            || (device_error || abandoned || timeout) && self.stop.is_some()
        {
            return Err(Violation::RequestJournal(id));
        }
        let live = self.requests.finish(id, now)? && self.stop.is_none();
        let version = match code {
            Some(code) => evidence.claim(id, code, live, now, required, self.requests.checked)?,
            None if live || timeout => None,
            None => return Err(Violation::StaleClaim(id)),
        };
        self.authorised = true;
        Ok(version.map(|version| (id, version)))
    }

    fn write(&mut self, id: u64, code: ResultCode, accepted: bool) -> Result<(), Violation> {
        if self.failed_write
            || self.stop == Some(StopKind::Cutoff)
            || self.stop == Some(StopKind::Terminal) && !self.authorised
        {
            return Err(Violation::RequestJournal(id));
        }
        if !std::mem::take(&mut self.authorised) {
            let stopped = self.stop_observed();
            self.requests.unclaimed_write(id, code, stopped)?;
        }
        if !accepted {
            self.failed_write = true;
            self.ordinary_stop();
        }
        Ok(())
    }

    fn ordinary_stop(&mut self) {
        if !self.stop_observed() {
            self.stop = Some(StopKind::Ordinary);
        }
    }
}

/// Checks the socket and request journal, returning unreported losses.
///
/// # Errors
///
/// Returns the first inconsistent observation or unsafe device claim.
pub fn check(trace: &[Observation]) -> Result<Vec<Lost>, Violation> {
    let mut lost = Vec::new();
    let mut unreported = BTreeSet::new();
    let mut required = 0;
    let mut evidence = Evidence::default();
    let mut now = None;
    let mut socket = VecDeque::new();
    let mut submission = Submission::default();
    let mut reference = None;
    for (at, observation) in trace.iter().enumerate() {
        match observation {
            Observation::Sample(sample) | Observation::WorldSample(sample) => {
                if matches!(observation, Observation::Sample(_)) {
                    evidence.owner_sample = Some(at);
                }
                if sample_crosses(now, *sample, &mut reference, &mut evidence.empty) {
                    evidence.fence = at;
                }
                now = Some(*sample);
            }
            Observation::Empty if !socket.is_empty() => return Err(Violation::SocketJournal),
            Observation::Empty => evidence.empty = now.map(|stamp| (at, stamp)),
            Observation::Queued(input) => socket.push_back(input),
            Observation::WorldStop => submission.world_stop(),
            Observation::Stop => submission.ordinary_stop(),
            Observation::Cutoff => submission.stop = Some(StopKind::Cutoff),
            Observation::WorldSampleFailed => {
                now = None;
                evidence.empty = None;
                evidence.fence = at;
            }
            Observation::OwnerSampleFailed
            | Observation::TerminalStop
            | Observation::Wait(Waited::ClockFailed) => {
                if submission.stop != Some(StopKind::Cutoff) {
                    submission.stop = Some(StopKind::Terminal);
                }
            }
            Observation::NoReply(id) => submission.arrive(*id)?,
            Observation::Request(id) => {
                submission.arrive(*id)?;
                submission.requests.start(*id, now);
                evidence.file = None;
            }
            Observation::Sent if submission.stop.is_some() => return Err(Violation::SocketJournal),
            Observation::Sent => evidence.last_send = Some(at),
            Observation::Route => {
                evidence.fence = at;
            }
            Observation::Location(Some(old), Some(new)) if old != new => {
                evidence.fence = at;
            }
            Observation::Input(input) => {
                if socket.pop_front() != Some(input) {
                    return Err(Violation::SocketJournal);
                }
                evidence.last_input = at;
                let (crosses, change, report) = received(input);
                if crosses || report.is_some() {
                    evidence.fence = at;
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
                if !submission.requests.on_time(*id, now)?
                    || submission.stop.is_some()
                    || submission.requests.checked.is_some()
                    || fresh(evidence.empty, now).is_none()
                {
                    return Err(Violation::StaleClaim(*id));
                }
                Handoff::record(&mut evidence.file, *version, at);
            }
            Observation::DiscardFileAttempt => submission.discard_opening(&mut evidence)?,
            Observation::CoreEntered => submission.requests.enter()?,
            Observation::Checking => submission.requests.ask(at)?,
            Observation::Claimed | Observation::ErrorClaimed | Observation::TimeoutClaimed => {
                let tail = trace.get(at + 1..).unwrap_or_default();
                if let Some((id, version)) =
                    submission.grant(observation, tail, &evidence, now, required)?
                {
                    record_loss(&mut lost, &unreported, id, version);
                }
            }
            Observation::Write(id, code, accepted) => {
                submission.write(*id, *code, *accepted)?;
            }
            Observation::Wait(_) | Observation::Location(..) => {}
        }
    }
    Ok(lost)
}
