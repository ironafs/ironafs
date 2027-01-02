// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Independent packet construction and scripted transport and clock.

use std::{
    cell::RefCell,
    collections::{BTreeMap, VecDeque},
    io::ErrorKind,
    net::Ipv4Addr,
    rc::Rc,
    sync::{Arc, Mutex},
    time::Duration,
};

use ironafs_config::{CellName, Protocol};
use ironafs_rx::{
    AddrFamily, ConnId, EndpointGeneration, Peer, ServiceId,
    acceptor::{Procedure, Request},
    machine::Local,
};
use ironafs_test_support::{Flag, SeededClock};
use ironafs_time::{
    AwakeInstant, BootInstant, Clock, ClockError, ClockKind, Deadline, Rng, RngError, Stamp,
    Waited, WallTime, Watch,
};

use super::client::{
    Call, CheckedSend, Context, Cutoff, Datagram, Io, Owner, Policy, Received, SendCutoff,
    SendRefusal, Server, Ticket, WaitMount, time::deadline_after,
};

pub(crate) const LOCAL: Local = (AddrFamily::V4, EndpointGeneration(7));
pub(crate) const QUESTION: &[u8; 4] = b"\0\x01\0\x02";
pub(crate) const BODY: &[u8] = b"read";
pub(crate) const FILE: Ipv4Addr = Ipv4Addr::new(192, 0, 2, 17);
const TEMPLATE: [u8; 440] = [0x17; 440];

/// Fails a send-limited script whose clock should stay before cutoff.
pub(crate) struct UnexpectedCutoff;

impl Cutoff for UnexpectedCutoff {
    fn stop(&self, reason: SendCutoff) -> ! {
        panic!("unexpected cutoff: {reason:?}")
    }
}

/// Lets a test catch the cutoff and inspect its reason.
pub(super) struct PanicCutoff;

impl Cutoff for PanicCutoff {
    fn stop(&self, reason: SendCutoff) -> ! {
        std::panic::panic_any(reason)
    }
}

const PLAN: [Procedure<'_>; 2] = [
    Procedure {
        request: Request::Word {
            word: 213,
            length: 48,
        },
        reply: &[],
        identity: false,
    },
    Procedure {
        request: Request::Exact(QUESTION),
        reply: &TEMPLATE,
        identity: true,
    },
];

pub(crate) fn peer() -> Peer {
    Peer((FILE, 7000).into())
}

#[derive(Clone, Default)]
pub(crate) struct Script(Rc<RefCell<Packets>>);

type DatagramPrefix = (Peer, Local, bool, Vec<u8>);

#[derive(Default)]
struct Packets {
    receive: VecDeque<Io<DatagramPrefix>>,
    send: VecDeque<Io<()>>,
    sent: Vec<Vec<u8>>,
    accepted: usize,
    other_peers: Vec<Peer>,
    destinations: Vec<Peer>,
    reads: usize,
    read_effects: BTreeMap<usize, Box<dyn FnOnce()>>,
    send_effect: Option<Box<dyn FnOnce()>>,
    after_send: Option<Box<dyn FnOnce()>>,
    mount_waits: Option<VecDeque<Result<WaitMount, ErrorKind>>>,
    mount_wait_timeouts: Vec<i64>,
    mount_wait_effect: Option<Box<dyn FnOnce(i64)>>,
}

impl Script {
    pub(crate) fn allow_peer(&self, peer: Peer) {
        self.0.borrow_mut().other_peers.push(peer);
    }

    pub(crate) fn before_read(&self, number: usize, effect: impl FnOnce() + 'static) {
        assert!(
            self.0
                .borrow_mut()
                .read_effects
                .insert(number, Box::new(effect))
                .is_none()
        );
    }

    pub(crate) fn after_queued_reads(&self, effect: impl FnOnce() + 'static) {
        let state = self.0.borrow();
        let number = state.reads + state.receive.len() + 1;
        drop(state);
        self.before_read(number, effect);
    }

    /// Runs `effect` inside the next read, in place of one set before for it.
    pub(crate) fn during_next_read(&self, effect: impl FnOnce() + 'static) {
        let mut state = self.0.borrow_mut();
        let next = state.reads + 1;
        state.read_effects.insert(next, Box::new(effect));
    }

    /// Runs `effect` inside the next send, in place of one set before for it.
    pub(crate) fn during_next_send(&self, effect: impl FnOnce() + 'static) {
        self.0.borrow_mut().send_effect = Some(Box::new(effect));
    }

    /// Runs the effect after the next send has been recorded.
    pub(crate) fn after_next_send(&self, effect: impl FnOnce() + 'static) {
        self.0.borrow_mut().after_send = Some(Box::new(effect));
    }

    pub(crate) fn read(&self, bytes: Vec<u8>) {
        self.read_at(peer(), LOCAL, false, bytes);
    }

    pub(crate) fn read_at(&self, source: Peer, local: Local, cut: bool, bytes: Vec<u8>) {
        self.0
            .borrow_mut()
            .receive
            .push_back(Io::Accepted((source, local, cut, bytes)));
    }

    pub(crate) fn would_block(&self) {
        self.0.borrow_mut().receive.push_back(Io::WouldBlock);
    }

    pub(crate) fn receive_error(&self, error: ErrorKind) {
        self.0.borrow_mut().receive.push_back(Io::Error(error));
    }

    pub(crate) fn unread(&self) -> usize {
        self.0.borrow().receive.len()
    }

    pub(crate) fn accepted(&self) -> usize {
        self.0.borrow().accepted
    }

    pub(crate) fn send_result(&self, io: Io<()>) {
        self.0.borrow_mut().send.push_back(io);
    }

    pub(crate) fn writes(&self) -> Vec<Vec<u8>> {
        self.0.borrow().sent.clone()
    }

    pub(crate) fn destinations(&self) -> Vec<Peer> {
        self.0.borrow().destinations.clone()
    }

    pub(crate) fn enable_mount_wait(&self) {
        self.0.borrow_mut().mount_waits.get_or_insert_default();
    }

    pub(crate) fn push_mount_wait(&self, outcome: Result<WaitMount, ErrorKind>) {
        self.0
            .borrow_mut()
            .mount_waits
            .get_or_insert_default()
            .push_back(outcome);
    }

    pub(crate) fn during_next_mount_wait(&self, effect: impl FnOnce(i64) + 'static) {
        self.0.borrow_mut().mount_wait_effect = Some(Box::new(effect));
    }

    pub(crate) fn reads(&self) -> usize {
        self.0.borrow().reads
    }

    pub(crate) fn mount_wait_timeouts(&self) -> Vec<i64> {
        self.0.borrow().mount_wait_timeouts.clone()
    }
}

impl Datagram for Script {
    fn receive(&mut self, bytes: &mut [u8]) -> Io<Received> {
        let (packet, effect) = {
            let mut state = self.0.borrow_mut();
            state.reads += 1;
            let number = state.reads;
            (
                state.receive.pop_front(),
                state.read_effects.remove(&number),
            )
        };
        if let Some(effect) = effect {
            effect();
        }
        let (peer, local, cut, packet) = match packet {
            Some(Io::Accepted(packet)) => packet,
            Some(Io::Error(error)) => return Io::Error(error),
            Some(Io::WouldBlock) | None => return Io::WouldBlock,
        };
        let len = packet.len().min(bytes.len());
        bytes[..len].copy_from_slice(&packet[..len]);
        Io::Accepted(Received {
            len,
            cut: cut || len < packet.len(),
            local,
            peer,
        })
    }

    fn send(&mut self, local: Local, peer_addr: Peer, bytes: &[u8]) -> Io<()> {
        assert_eq!(local, LOCAL);
        let effect = self.0.borrow_mut().send_effect.take();
        if let Some(effect) = effect {
            effect();
        }
        let mut state = self.0.borrow_mut();
        assert!(peer_addr == peer() || state.other_peers.contains(&peer_addr));
        state.destinations.push(peer_addr);
        state.sent.push(bytes.to_vec());
        let result = state.send.pop_front().unwrap_or(Io::Accepted(()));
        if result == Io::Accepted(()) {
            state.accepted += 1;
        }
        let after_send = state.after_send.take();
        drop(state);
        if let Some(effect) = after_send {
            effect();
        }
        result
    }

    fn send_checked(
        &mut self,
        local: Local,
        peer: Peer,
        bytes: &[u8],
        endpoints: [Peer; 2],
        time: &mut dyn FnMut() -> Result<(), SendCutoff>,
    ) -> CheckedSend<Io<()>> {
        if !endpoints.contains(&peer) {
            return CheckedSend::Refused(SendRefusal::Destination);
        }
        if let Err(reason) = time() {
            return CheckedSend::Refused(SendRefusal::Cutoff(reason));
        }
        let result = self.send(local, peer, bytes);
        CheckedSend::Attempted {
            result,
            cutoff: time().err(),
        }
    }

    fn wait_mount(&mut self, timeout_ms: i64) -> Result<WaitMount, ErrorKind> {
        let mut state = self.0.borrow_mut();
        let Some(queue) = state.mount_waits.as_mut() else {
            return Ok(WaitMount::Unsupported);
        };
        if !(1..=250).contains(&timeout_ms) {
            return Err(ErrorKind::InvalidInput);
        }
        let outcome = queue.pop_front().unwrap_or(Ok(WaitMount::TimedOut));
        state.mount_wait_timeouts.push(timeout_ms);
        let effect = state.mount_wait_effect.take();
        drop(state);
        if let Some(effect) = effect {
            effect(timeout_ms);
        }
        outcome
    }
}

pub(crate) struct Time {
    clock: SeededClock,
    samples: Mutex<VecDeque<Sample>>,
    failed_wait: Mutex<bool>,
    wait_effect: Mutex<Option<Box<dyn FnOnce() + Send>>>,
    wait_kind: Mutex<Option<ClockKind>>,
}

pub(crate) enum Sample {
    Advance(Duration),
    Failed,
    Exact(Stamp),
    Fire(Duration, Arc<Flag>),
}

impl Time {
    pub(crate) fn new() -> Self {
        Self {
            clock: SeededClock::starting_at(
                BootInstant::from_nanos(0),
                AwakeInstant::from_nanos(0),
                WallTime::UNIX_EPOCH,
            ),
            samples: Mutex::default(),
            failed_wait: Mutex::default(),
            wait_effect: Mutex::default(),
            wait_kind: Mutex::default(),
        }
    }

    pub(crate) fn samples(&self, script: impl IntoIterator<Item = Option<Duration>>) {
        self.scripted(
            script
                .into_iter()
                .map(|sample| sample.map_or(Sample::Failed, Sample::Advance)),
        );
    }

    pub(crate) fn scripted(&self, script: impl IntoIterator<Item = Sample>) {
        self.samples.lock().unwrap().extend(script);
    }

    /// Makes the next wait report a failed clock, with every sample good.
    pub(crate) fn fail_next_wait(&self) {
        *self.failed_wait.lock().unwrap() = true;
    }

    pub(crate) fn during_next_clock_wait(&self, effect: impl FnOnce() + Send + 'static) {
        *self.wait_effect.lock().unwrap() = Some(Box::new(effect));
    }

    pub(crate) fn last_wait_kind(&self) -> Option<ClockKind> {
        *self.wait_kind.lock().unwrap()
    }

    pub(crate) fn set_failing(&self, kind: ClockKind, failing: bool) {
        self.clock.set_failing(kind, failing);
    }

    pub(crate) fn clear(&self) {
        self.samples.lock().unwrap().clear();
    }

    pub(crate) fn advance(&self, d: Duration) {
        self.clock.advance(d).unwrap();
    }

    pub(crate) fn suspend(&self, d: Duration) {
        self.clock.suspend(d).unwrap();
    }

    /// Sets the boot clock back after a sample of it, which leaves it in
    /// doubt.
    pub(crate) fn regress(&self, d: Duration) {
        self.clock.sample().unwrap();
        self.clock.regress(ClockKind::Boot, d).unwrap();
    }

    pub(crate) fn deadline(&self) -> Deadline {
        self.deadline_in(Duration::from_secs(120))
    }

    pub(crate) fn deadline_in(&self, duration: Duration) -> Deadline {
        self.deadline_on(ClockKind::Boot, duration)
    }

    pub(crate) fn deadline_on(&self, kind: ClockKind, duration: Duration) -> Deadline {
        struct Request {
            arrival: Stamp,
        }
        let request = Request {
            arrival: self.sample().unwrap(),
        };
        deadline_after(self, kind, &request.arrival, duration).unwrap()
    }
}

impl Clock for Time {
    fn boot(&self) -> Result<BootInstant, ClockError> {
        self.clock.boot()
    }
    fn awake(&self) -> Result<AwakeInstant, ClockError> {
        self.clock.awake()
    }
    fn wall(&self) -> Result<WallTime, ClockError> {
        self.clock.wall()
    }
    fn sample(&self) -> Result<Stamp, ClockError> {
        match self.samples.lock().unwrap().pop_front() {
            Some(Sample::Failed) => Err(ClockError::new(ClockKind::Boot)),
            Some(Sample::Advance(d)) => {
                self.advance(d);
                self.clock.sample()
            }
            Some(Sample::Exact(stamp)) => Ok(stamp),
            Some(Sample::Fire(duration, flag)) => {
                self.advance(duration);
                flag.fire();
                self.clock.sample()
            }
            None => self.clock.sample(),
        }
    }
    fn wait(&self, signal: &dyn Watch, deadline: &Deadline, cancel: &dyn Watch) -> Waited {
        *self.wait_kind.lock().unwrap() = Some(deadline.clock());
        let effect = self.wait_effect.lock().unwrap().take();
        if let Some(effect) = effect {
            effect();
        }
        if std::mem::take(&mut *self.failed_wait.lock().unwrap()) {
            return Waited::ClockFailed;
        }
        self.clock.wait(signal, deadline, cancel)
    }
}

pub(crate) struct Draw(Mutex<u32>, bool);

impl Draw {
    pub(crate) const fn new() -> Self {
        Self(Mutex::new(0), false)
    }

    pub(crate) const fn failing() -> Self {
        Self(Mutex::new(0), true)
    }

    pub(crate) fn calls(&self) -> u32 {
        *self.0.lock().unwrap()
    }
}

impl Rng for Draw {
    fn fill(&self, bytes: &mut [u8]) -> Result<(), RngError> {
        if self.1 {
            return Err(RngError::new());
        }
        let mut value = self.0.lock().unwrap();
        *value += 1;
        bytes.copy_from_slice(&[42_u32.to_be_bytes(), value.to_be_bytes()].concat());
        Ok(())
    }
}

pub(crate) fn cell() -> CellName {
    CellName::new(b"test.example").unwrap()
}

pub(crate) fn policy(cell: &CellName, token: bool, intent: bool) -> Policy<'_> {
    Policy::new(
        Context {
            cell,
            protocol: Protocol::Afs3,
            configuration: 1_u128.to_be_bytes(),
            credential: (1, 1),
        },
        None,
        None,
        token,
        intent,
    )
}

pub(crate) fn owner<'a>(
    clock: &'a Time,
    draw: &'a Draw,
    cell: &'a CellName,
    script: Script,
) -> Owner<'a, Script> {
    owner_with_budget(clock, draw, cell, script, 65_536)
}

pub(crate) fn idle_owner<'a>(
    clock: &'a Time,
    draw: &'a Draw,
    cell: &'a CellName,
    script: Script,
) -> Owner<'a, Script> {
    idle_owner_with_stop(clock, draw, cell, script, Arc::new(Flag::default()))
}

pub(crate) fn idle_owner_with_stop<'a>(
    clock: &'a Time,
    draw: &'a Draw,
    cell: &'a CellName,
    script: Script,
    stop: Arc<Flag>,
) -> Owner<'a, Script> {
    owner(clock, draw, cell, script)
        .with_idle_service(stop)
        .unwrap()
}

pub(crate) fn owner_with_budget<'a>(
    clock: &'a Time,
    draw: &'a Draw,
    cell: &'a CellName,
    script: Script,
    budget: usize,
) -> Owner<'a, Script> {
    Owner::new(
        script,
        clock,
        draw,
        LOCAL,
        Some(policy(cell, false, false)),
        &PLAN,
        (Duration::from_millis(50), budget),
    )
    .unwrap()
}

pub(crate) fn call(connection: ConnId, deadline: Deadline, plan: Option<&Ticket>) -> Call<'_> {
    Call {
        connection,
        server: Server::File,
        bytes: BODY,
        request_cap: 64,
        reply_cap: 64,
        deadline,
        cancel: Arc::new(Flag::default()),
        planning: plan,
    }
}

pub(crate) fn packet(words: [u32; 5], kind: u8, flags: u8, service: u16, body: &[u8]) -> Vec<u8> {
    let mut bytes: Vec<_> = words.into_iter().flat_map(u32::to_be_bytes).collect();
    bytes.extend_from_slice(&[kind, flags, 0, 0, 0, 0]);
    bytes.extend(service.to_be_bytes());
    bytes.extend_from_slice(body);
    bytes
}

pub(crate) fn reply(call: u32, bytes: &[u8]) -> Vec<u8> {
    packet([42, 4, call, 1, 5], 1, 4, 1, bytes)
}

pub(crate) fn request(call: u32, serial: u32) -> Vec<u8> {
    packet([42, 4, call, 1, serial], 1, 5, 1, BODY)
}

pub(crate) fn callback(call: u32) -> Vec<u8> {
    let mut reset = [0; 48];
    reset[3] = 213;
    packet(
        [81, 12, call, 1, call],
        1,
        5,
        1,
        if call == 1 { QUESTION } else { &reset },
    )
}

pub(crate) fn answer(call: u32) -> Vec<u8> {
    packet(
        [81, 12, call, 1, call],
        1,
        4,
        1,
        if call == 1 { &TEMPLATE } else { &[] },
    )
}

pub(crate) fn ack(
    call: u32,
    serial: u32,
    reason: u8,
    first: u32,
    previous: u32,
    echo: u32,
) -> Vec<u8> {
    let mut body = vec![0; 37];
    body[4..8].copy_from_slice(&first.to_be_bytes());
    body[8..12].copy_from_slice(&previous.to_be_bytes());
    body[12..16].copy_from_slice(&echo.to_be_bytes());
    body[16] = reason;
    for (word, value) in body[21..]
        .as_chunks_mut::<4>()
        .0
        .iter_mut()
        .zip([1444_u32, 1444, 32, 1])
    {
        word.copy_from_slice(&value.to_be_bytes());
    }
    packet([42, 4, call, 0, serial], 2, 0x21, 1, &body)
}

pub(crate) fn completion(call: u32, serial: u32) -> Vec<u8> {
    ack(call, serial, 8, 2, 1, 0)
}

pub(crate) fn feedback(reason: u8) -> (Vec<u8>, Vec<u8>) {
    match reason {
        1 => (
            packet([42, 4, 1, 1, 5], 1, 2, 1, b"more"),
            ack(1, 2, 1, 2, 1, 5),
        ),
        7 => {
            let mut body = [0; 37];
            body[7] = 1;
            body[16] = 6;
            (
                packet([42, 4, 1, 0, 5], 2, 2, 1, &body),
                ack(1, 2, 7, 1, 0, 5),
            )
        }
        10 => (
            packet([42, 4, 1, 1, 5], 1, 6, 1, b"final"),
            ack(1, 2, 1, 2, 1, 5),
        ),
        8 => (packet([42, 4, 1, 1, 5], 1, 0, 1, b"more"), completion(1, 2)),
        _ => (reply(1, b"final"), completion(1, 2)),
    }
}

pub(crate) fn abort() -> Vec<u8> {
    packet([42, 4, 1, 0, 5], 4, 0, 1, &(-1_i32).to_be_bytes())
}

#[track_caller]
pub(crate) fn ticket(
    owner: &mut Owner<'_, Script>,
    script: &Script,
    connection: ConnId,
    number: u32,
    deadline: Deadline,
    plan: Option<&Ticket>,
) -> Ticket {
    script.read(reply(number, b"success"));
    owner
        .fetch(call(connection, deadline, plan))
        .unwrap()
        .ticket
        .unwrap()
}

pub(crate) fn open(owner: &mut Owner<'_, Script>, kind: Server) -> ConnId {
    owner
        .open(kind, peer(), ServiceId(1), &ironafs_rx::NullClass)
        .unwrap()
}
