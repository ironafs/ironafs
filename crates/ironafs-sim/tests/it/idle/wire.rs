// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Scripted server, strangers and independent packet fixtures.

use std::{
    collections::VecDeque,
    net::{Ipv4Addr, SocketAddr, SocketAddrV4},
    ops::ControlFlow::{Break, Continue},
    time::Duration,
};

use ironafs_test_support::{Flag, SeededClock, TimeOverflow};
use ironafs_time::{
    AwakeInstant, BootInstant, Clock, ClockError, ClockKind, Deadline, Stamp, Waited, Watch,
};

pub(super) use super::journal::{Datagram, Observation, Receive};
use super::{End, MS, MountWake, ResultCode, Site, check, owner::Inject};

pub(super) const SERVER: SocketAddr = peer(1, 7000);
pub(super) const STRANGER: SocketAddr = peer(2, 7000);
pub(super) const PACKET_MAX: usize = 1444;
const HEADER: usize = 28;

pub(super) const fn peer(host: u8, port: u16) -> SocketAddr {
    SocketAddr::V4(SocketAddrV4::new(Ipv4Addr::new(192, 0, 2, host), port))
}

pub(super) trait DatagramFrame {
    fn frame(&self) -> Option<Frame<'_>>;
}

impl DatagramFrame for Datagram {
    fn frame(&self) -> Option<Frame<'_>> {
        if self.cut || !(HEADER..=PACKET_MAX).contains(&self.bytes.len()) {
            return None;
        }
        let (prefix, body) = self.bytes.split_first_chunk::<HEADER>()?;
        let (words, _) = prefix.as_chunks::<4>();
        Some(Frame {
            key: [
                u32::from_be_bytes(words[0]),
                u32::from_be_bytes(words[1]),
                u32::from_be_bytes(words[2]),
            ],
            sequence: u32::from_be_bytes(words[3]),
            kind: prefix[20],
            flags: prefix[21],
            fields: prefix[22..].try_into().unwrap(),
            body,
        })
    }
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Frame<'a> {
    pub key: [u32; 3],
    pub sequence: u32,
    pub kind: u8,
    pub flags: u8,
    pub fields: [u8; 6],
    pub body: &'a [u8],
}

impl Frame<'_> {
    pub(super) fn starts_call(self) -> bool {
        self.kind == 1
            && matches!(self.flags, 5 | 7)
            && self.sequence == 1
            && self.key[1].is_multiple_of(4)
            && (1..=0x7fff_ffff).contains(&self.key[2])
    }
}

/// Apply callbacks.md 5.1.1's packet table to the datagram as received.
pub(super) fn counts(datagram: &Datagram) -> bool {
    match (datagram.bytes.get(20), datagram.bytes.get(21)) {
        (Some(2 | 4), _) => false,
        (Some(1), Some(flags)) if flags & 0xf1 == 0 => false,
        (Some(1), _) => !datagram.frame().is_some_and(|frame| {
            frame.starts_call()
                && frame.fields == [0, 0, 0, 0, 0, 1]
                && frame.body == 65538_u32.to_be_bytes()
        }),
        _ => true,
    }
}

/// A peer fixture with explicit wire words and flags.
pub(super) fn packet(words: [u32; 5], kind: u8, flags: u8, body: &[u8]) -> Vec<u8> {
    let mut bytes: Vec<_> = words.into_iter().flat_map(u32::to_be_bytes).collect();
    bytes.extend([kind, flags, 0, 0, 0, 0, 0, 1]);
    bytes.extend(body);
    bytes
}

pub(super) fn question(word: u32, call: u32, procedure: u32) -> Datagram {
    let mut body = procedure.to_be_bytes().to_vec();
    if procedure == 213 {
        body.resize(48, 0);
    }
    Datagram::new(SERVER, packet([42, word, call, 1, call], 1, 5, &body))
}

pub(super) fn control(kind: u8, flags: u8) -> Datagram {
    Datagram::new(STRANGER, packet([99, 4, 1, 1, 1], kind, flags, &[0; 4]))
}

#[derive(Debug)]
pub(super) struct Answer {
    pub key: [u32; 3],
    pub version: u8,
    pub absent: bool,
}

impl Answer {
    pub(super) fn part(&self, seq: u32, flags: u8, body: &[u8]) -> Datagram {
        let [epoch, connection, call] = self.key;
        Datagram::new(
            SERVER,
            packet([epoch, connection, call, seq, seq + 100], 1, flags, body),
        )
    }

    pub(super) fn reply(&self) -> Datagram {
        if self.absent {
            self.part(1, 4, &[255, self.version])
        } else {
            self.part(1, 4, &[self.version])
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Send {
    First,
    Reply,
}

#[derive(Debug)]
pub(super) struct Wire {
    clock: SeededClock,
    // Elapsed awake time for the independent helper.
    pub helper_awake: Duration,
    queue: VecDeque<Receive>,
    pub answer: Option<Answer>,
    pub version: u8,
    pub absent: bool,
    pub blocked: Option<Send>,
    pub device_end: Option<End>,
    pub wake: MountWake,
    pub stop: Option<End>,
    permitted: bool,
    pub action: Option<(Site, Inject)>,
    pub recover_after_wait: Option<ClockKind>,
    expected_losses: Vec<check::Lost>,
    journal: Vec<Observation>,
}

impl Wire {
    pub(super) fn new(seed: u64) -> Self {
        Self {
            clock: SeededClock::from_seed(seed),
            helper_awake: Duration::ZERO,
            queue: VecDeque::new(),
            answer: None,
            version: 0,
            absent: false,
            blocked: None,
            device_end: None,
            wake: MountWake::Timeout,
            stop: None,
            permitted: true,
            action: None,
            recover_after_wait: None,
            expected_losses: Vec::new(),
            journal: Vec::new(),
        }
    }

    pub(super) fn sample(&mut self) -> Result<Stamp, ClockError> {
        self.sample_as(Observation::WorldSample, Observation::WorldSampleFailed)
    }

    pub(super) fn owner_sample(&mut self) -> Result<Stamp, ClockError> {
        self.sample_as(Observation::Sample, Observation::OwnerSampleFailed)
    }

    fn sample_as(
        &mut self,
        read: impl FnOnce(Stamp) -> Observation,
        failure: Observation,
    ) -> Result<Stamp, ClockError> {
        let now = self.clock.sample();
        self.journal.push(now.map_or(failure, read));
        now
    }

    pub(super) fn boot(&mut self) -> BootInstant {
        self.sample().unwrap().boot
    }

    pub(super) fn set_failing(&mut self, kind: ClockKind, failing: bool) {
        self.clock.set_failing(kind, failing);
    }

    pub(super) fn awake(&mut self) -> Result<AwakeInstant, ClockError> {
        let result = self.clock.awake();
        if result.is_err() {
            self.journal.push(Observation::WorldSampleFailed);
        }
        result
    }

    pub(super) fn wait(&mut self, deadline: &Deadline, cancel: &Flag) -> Waited {
        let result = match self
            .clock
            .evaluate_wait(cancel.is_set(), || false, deadline)
        {
            Break(result) => result,
            Continue(left) => self
                .advance_awake(left)
                .map_or(Waited::ClockFailed, |()| Waited::DeadlinePassed),
        };
        self.journal.push(Observation::Wait(result));
        if result == Waited::ClockFailed {
            if let Some(kind) = self.recover_after_wait.take() {
                self.set_failing(kind, false);
            }
        } else if result != Waited::Cancelled {
            let _ = self.sample();
        }
        result
    }

    pub(super) fn permits(&self) -> bool {
        self.permitted
    }

    pub(super) fn request(&mut self, id: u64, work: super::owner::Work) {
        use super::owner::Work;
        if matches!(work, Work::Read) {
            let _ = self.sample();
        }
        self.journal.push(if matches!(work, Work::Forget) {
            Observation::NoReply(id)
        } else {
            Observation::Request(id)
        });
    }

    pub(super) fn change(&mut self, mut packet: Datagram) -> Datagram {
        self.version += 1;
        packet.change = Some(self.version);
        packet
    }

    pub(super) fn push(&mut self, datagram: Datagram) {
        self.enqueue(Receive::Packet(datagram));
    }

    pub(super) fn queued(&self) -> usize {
        self.queue.len()
    }

    pub(super) fn enqueue(&mut self, input: Receive) {
        self.journal.push(Observation::Queued(input.clone()));
        self.queue.push_back(input);
    }

    pub(super) fn report(&mut self, version: u8, on_datagram: bool) {
        if on_datagram {
            let mut carrier = control(2, 0);
            carrier.report = Some(version);
            self.push(carrier);
        } else {
            self.enqueue(Receive::Error(Some(version)));
        }
    }

    pub(super) fn handed(&mut self, id: u64, key: [u32; 3]) -> bool {
        self.require_sites(&[Site::Received, Site::First]);
        if self.blocked.take_if(|kind| *kind == Send::First).is_some() {
            return false;
        }
        let _ = self.sample();
        self.journal.push(Observation::Handed(id, self.version));
        self.journal.push(Observation::Sent);
        self.answer = Some(Answer {
            key,
            version: self.version,
            absent: self.absent,
        });
        true
    }

    pub(super) fn lose(&mut self, version: u8) {
        assert_eq!(self.queue.len(), 64);
        self.journal
            .extend(std::iter::repeat_with(|| Observation::Drop(version)).take(3));
    }

    pub(super) fn at(&mut self, site: Site) {
        if let Some((_, action)) = self.action.take_if(|(at, _)| *at == site) {
            self.inject(action);
        }
    }

    /// A scripted action must be consumed at its site before crossing the edge.
    pub(super) fn require_sites(&self, sites: &[Site]) {
        if let Some((site, _)) = &self.action {
            assert!(
                !sites.contains(site),
                "wire edge passed scripted site {site:?}"
            );
        }
    }

    pub(super) fn advance(&mut self, duration: Duration) {
        self.inject(Inject::Advance(duration));
    }

    fn advance_awake(&mut self, duration: Duration) -> Result<(), TimeOverflow> {
        self.clock.advance(duration)?;
        self.helper_awake += duration;
        Ok(())
    }

    pub(super) fn inject(&mut self, action: Inject) {
        match action {
            Inject::Stop(end) => {
                if end == End::Cutoff {
                    self.journal.push(Observation::Cutoff);
                } else {
                    self.journal.push(Observation::WorldStop);
                }
                if self.stop.is_none_or(|prior| end.rank() > prior.rank()) {
                    self.stop = Some(end);
                }
            }
            Inject::ClockFault(kind) => self.set_failing(kind, true),
            Inject::StopAndFault(end, kind) => {
                self.inject(Inject::Stop(end));
                self.set_failing(kind, true);
            }
            Inject::PauseSignalThenFault(kind) => {
                self.inject(Inject::Stop(End::Signal));
                self.action = Some((Site::AfterWait, Inject::ClockFault(kind)));
            }
            Inject::PermitLoss => {
                self.journal.push(Observation::WorldStop);
                self.permitted = false;
            }
            Inject::DeviceEnd(end) => {
                self.device_end = Some(end);
            }
            Inject::Input(input) => self.enqueue(input),
            Inject::Advance(duration) => self.advance_awake(duration).unwrap(),
            Inject::Suspend(duration) => self.clock.suspend(duration).unwrap(),
            Inject::Regress(kind) => self.clock.regress(kind, MS).unwrap(),
            Inject::WallJump => {
                let wall = self.clock.wall().unwrap();
                self.clock
                    .set_wall(wall.checked_add(2 * super::SECOND).unwrap());
            }
        }
    }

    pub(super) fn pop(&mut self) -> Option<Receive> {
        self.require_sites(&[Site::Settle, Site::Receive]);
        let _ = self.sample();
        let input = self.queue.pop_front();
        self.journal
            .push(input.clone().map_or(Observation::Empty, Observation::Input));
        input
    }

    pub(super) fn expect_loss(&mut self, request: u64, versions: &[u8]) {
        self.expected_losses
            .push(check::Lost(request, versions.iter().copied().collect()));
    }

    pub(super) fn record(&mut self, event: Observation) {
        self.journal.push(event);
    }

    pub(super) fn observations(&self) -> &[Observation] {
        &self.journal
    }

    /// The last state a reply is judged by, whether or not the owner looked.
    pub(super) fn claim(&mut self, result: ResultCode) {
        self.require_sites(&[Site::Settle, Site::Received, Site::Claim]);
        let _ = self.sample();
        self.journal.push(if result == ResultCode::TimedOut {
            Observation::TimeoutClaimed
        } else {
            Observation::Claimed
        });
    }

    pub(super) fn write(&mut self, id: u64, code: ResultCode, short: bool) -> bool {
        self.require_sites(&[Site::Settle, Site::Received, Site::Claim, Site::Write]);
        let _ = self.sample();
        let accepted = !short && self.device_end.is_none();
        self.journal.push(Observation::Write(id, code, accepted));
        accepted
    }

    pub(super) fn write_outcomes(&self) -> impl Iterator<Item = (ResultCode, bool)> + '_ {
        self.journal.iter().filter_map(|event| match *event {
            Observation::Write(_, code, accepted) => Some((code, accepted)),
            _ => None,
        })
    }

    pub(super) fn verdict(&self) -> Result<Vec<check::Lost>, check::Violation> {
        check::check(&self.journal)
    }

    pub(super) fn reply(&mut self) {
        let reply = self.answer.take().unwrap().reply();
        self.push(reply);
    }
}

impl Drop for Wire {
    fn drop(&mut self) {
        let verdict = self.verdict();
        if !std::thread::panicking() {
            assert!(
                self.action.is_none(),
                "unreached world action: {:?}",
                self.action
            );
            assert_eq!(
                verdict,
                Ok(std::mem::take(&mut self.expected_losses)),
                "checker rejected device writes"
            );
        }
    }
}
