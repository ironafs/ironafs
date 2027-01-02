// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The real runner and codec against deterministic model servers.

use std::{
    collections::VecDeque,
    sync::{
        Mutex,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
};

use ironafs_client::{Io, MountEvents, Received, WaitMount};
use ironafs_fuse::Opcode;
use ironafs_rx::{
    Peer, ServiceId,
    machine::Local,
    packet::{HEADER_SIZE, Header, SendHeader},
};
use ironafs_test_support::{Flag, SeededClock, SeededRng, lock};
use ironafs_time::{BootInstant, ClockKind, RngError};

use super::*;
use crate::{
    model::Models,
    mount::tests::{UID, callback_trace::reset_question, frame_for, init},
};

mod journal;
mod safety;
mod trial;
pub(in crate::mount) use trial::hold_idle_closing;
use trial::{TRIALS, with_trial_model};

#[cfg(unix)]
mod sockets;

#[derive(Default)]
struct Script {
    frames: Mutex<VecDeque<Vec<u8>>>,
    writes: Mutex<Vec<Vec<u8>>>,
    short: Option<u64>,
    on_receive: Option<(u64, Box<dyn Fn() + Send + Sync>)>,
    on_write: Option<(u64, Box<dyn Fn() + Send + Sync>)>,
    on_stopping: Option<Box<dyn Fn() + Send + Sync>>,
    withdrawn: Option<(u64, io::ErrorKind)>,
    receive_end: Option<(u64, Option<i32>)>,
}

impl Device for Script {
    fn receive(&self, out: &mut [u8]) -> io::Result<usize> {
        let Some(bytes) = lock(&self.frames).pop_front() else {
            return Ok(0);
        };
        if let Some((id, change)) = &self.on_receive
            && word64(&bytes, 8) == *id
        {
            change();
        }
        if let Some((id, error)) = self.withdrawn
            && word64(&bytes, 8) == id
        {
            return Err(error.into());
        }
        if let Some((id, error)) = self.receive_end
            && word64(&bytes, 8) == id
        {
            return error.map_or(Ok(0), |errno| Err(io::Error::from_raw_os_error(errno)));
        }
        out[..bytes.len()].copy_from_slice(&bytes);
        Ok(bytes.len())
    }

    fn send(&self, bytes: &[u8]) -> io::Result<usize> {
        if let Some((id, observe)) = &self.on_write
            && word64(bytes, 8) == *id
        {
            observe();
        }
        lock(&self.writes).push(bytes.to_vec());
        Ok(bytes.len() - usize::from(self.short == Some(word64(bytes, 8))))
    }

    fn stopping(&self) {
        if let Some(observe) = &self.on_stopping {
            observe();
        }
    }
}

impl Script {
    fn new(frames: impl IntoIterator<Item = Vec<u8>>) -> Self {
        Self {
            frames: Mutex::new(std::iter::once(init(7, 23)).chain(frames).collect()),
            ..Self::default()
        }
    }
}

fn word64(bytes: &[u8], offset: usize) -> u64 {
    u64::from_le_bytes(bytes[offset..offset + 8].try_into().unwrap())
}

fn frame(opcode: u32, id: u64, node: u64, body: &[u8]) -> Vec<u8> {
    frame_for(opcode, id, node, UID, body)
}

fn read_body(handle: u64, offset: u64, size: u32) -> [u8; 40] {
    let mut body = [0; 40];
    body[..8].copy_from_slice(&handle.to_le_bytes());
    body[8..16].copy_from_slice(&offset.to_le_bytes());
    body[16..20].copy_from_slice(&size.to_le_bytes());
    body
}

fn release_body(handle: u64) -> [u8; 24] {
    let mut body = [0; 24];
    body[..8].copy_from_slice(&handle.to_le_bytes());
    body
}

fn wire_reply(id: u64, error: i32, payload: &[u8]) -> Vec<u8> {
    let mut bytes = u32::try_from(16 + payload.len())
        .unwrap()
        .to_le_bytes()
        .to_vec();
    bytes.extend(error.to_le_bytes());
    bytes.extend(id.to_le_bytes());
    bytes.extend(payload);
    bytes
}

fn expected_open(handle: u64, flags: u32) -> Vec<u8> {
    [
        handle.to_le_bytes().as_slice(),
        &flags.to_le_bytes(),
        &[0; 4],
    ]
    .concat()
}

#[track_caller]
fn assert_reply(writes: &[Vec<u8>], id: u64, status: i32, payload: &[u8]) {
    let mut found = writes.iter().filter(|bytes| word64(bytes, 8) == id);
    assert_eq!(
        found.next(),
        Some(&wire_reply(id, status, payload)),
        "request {id}"
    );
    assert_eq!(found.next(), None, "request {id}");
}

#[track_caller]
fn assert_attrs(writes: &[Vec<u8>], id: u64, lookup: bool, node: u64, length: u64, mode: u32) {
    let bytes = writes.iter().find(|bytes| word64(bytes, 8) == id).unwrap();
    let offset = if lookup { 56 } else { 32 };
    assert_eq!(
        &bytes[..16],
        &wire_reply(id, 0, &vec![0; offset + 88 - 16])[..16]
    );
    if lookup {
        assert_eq!(word64(bytes, 16), node);
        assert_eq!(&bytes[32..offset], &[0; 24]);
    } else {
        assert_eq!(&bytes[16..offset], &[0; 16]);
    }
    let attr = &bytes[offset..];
    assert_eq!(word64(attr, 0), node);
    assert_eq!(word64(attr, 8), length);
    assert_eq!(word64(attr, 24), word64(attr, 32));
    assert_eq!(word64(attr, 40), word64(attr, 32));
    assert_eq!(&attr[60..64], &mode.to_le_bytes());
    assert_eq!(&attr[76..80], &[0; 4]);
    assert_eq!(&attr[84..88], &[0; 4]);
}

fn scripted(
    device: &Script,
    clock: &dyn Clock,
    random: &dyn Rng,
) -> Result<DirectEnded, DriverError> {
    let link = ModelLink::new(Models::new().unwrap());
    with_model_owner(link, clock, random, |owner| {
        let result = run(
            device,
            &mut start(owner, model_config(UID), None, random).unwrap(),
        );
        crate::mount::close_owner(owner);
        Ok(result)
    })
    .unwrap()
}

#[test]
fn failed_uuid_draw_refuses_owner_before_start() {
    let clock = SeededClock::from_seed(4);
    let calls = AtomicUsize::new(0);
    let link = ModelLink::new(Models::new().unwrap());
    let cell = CellName::new(b"model.invalid").unwrap();
    let error = with_owner(
        link,
        &cell,
        &clock,
        &FailUuid(&calls),
        |_| -> io::Result<()> { panic!("UUID failure let startup enter the owner") },
    )
    .unwrap_err();
    assert_eq!(calls.load(Ordering::Relaxed), 1);
    assert_eq!(error.kind(), io::ErrorKind::Other);
    assert!(error.get_ref().unwrap().is::<RngError>());
}

struct FailUuid<'a>(&'a AtomicUsize);

impl Rng for FailUuid<'_> {
    fn fill(&self, out: &mut [u8]) -> Result<(), RngError> {
        assert_eq!(out.len(), 16, "draw the run UUID before any connection id");
        self.0.fetch_add(1, Ordering::Relaxed);
        Err(RngError::new())
    }
}

#[test]
fn closed_owner_cannot_start_another_binding() {
    let clock = SeededClock::from_seed(4);
    let random = SeededRng::new(9);
    with_model_owner(
        ModelLink::new(Models::new().unwrap()),
        &clock,
        &random,
        |owner| {
            assert_eq!(
                start(owner, model_config(UID), None, &random)
                    .unwrap()
                    .root(),
                NodeId(1)
            );
            crate::mount::close_owner(owner);
            assert_eq!(
                start(owner, model_config(UID), None, &random).err(),
                Some(VfsError::Stale),
            );
            Ok(())
        },
    )
    .unwrap();
}

#[test]
fn model_link_attributes_and_readlink_keep_mount_points_out() {
    let clock = SeededClock::from_seed(4);
    let random = SeededRng::new(9);
    let mut models = Models::new().unwrap();
    models.add_link_fixtures().unwrap();
    let script = Script::new([
        frame(1, 2, 1, b"relative\0"),
        frame(3, 3, 2, &[0; 16]),
        frame(5, 4, 2, &[]),
        frame(1, 5, 1, b"link-shaped-mount\0"),
        frame(5, 6, 3, &[]),
        frame(1, 7, 1, b"mount\0"),
        frame(1, 8, 1, b"no-execute\0"),
        frame_for(5, 9, 2, UID + 1, &[]),
    ]);
    with_model_owner(ModelLink::new(models), &clock, &random, |owner| {
        let mut runner = start(owner, model_config(UID), None, &random).unwrap();
        assert_eq!(
            run(&script, &mut runner).unwrap().stopped.cause,
            StopCause::DeviceEnd
        );
        Ok(())
    })
    .unwrap();
    let writes = lock(&script.writes);
    assert_attrs(&writes, 2, true, 2, 5, 0o120_755);
    assert_attrs(&writes, 3, false, 2, 5, 0o120_755);
    assert_reply(&writes, 4, 0, b"./one");
    assert_attrs(&writes, 5, true, 3, 11, 0o120_641);
    assert_reply(&writes, 6, 0, b"#vol.only1.");
    assert_reply(&writes, 7, -95, &[]);
    assert_reply(&writes, 8, -95, &[]);
    assert_reply(&writes, 9, -13, &[]);
}

/// Suppresses replies only after the driver receives the lookup frame.
struct SilentPeers<'a> {
    link: ModelLink,
    started: &'a AtomicBool,
    silent: &'a [Peer],
    calls: &'a Mutex<Vec<Peer>>,
}

impl Datagram for SilentPeers<'_> {
    fn send(&mut self, local: Local, peer: Peer, bytes: &[u8]) -> Io<()> {
        if self.started.load(Ordering::Relaxed) {
            let header: &[u8; HEADER_SIZE] = bytes.first_chunk().unwrap();
            if Header::decode(header).unwrap().starts_incoming() {
                lock(self.calls).push(peer);
            }
            if self.silent.contains(&peer) {
                return Io::Accepted(());
            }
        }
        self.link.send(local, peer, bytes)
    }

    fn receive(&mut self, bytes: &mut [u8]) -> Io<Received> {
        self.link.receive(bytes)
    }
}

#[test]
fn unlisted_lookup_needs_location_replies_to_reach_a_silent_fileserver() {
    let [location, file] = ENDPOINTS;
    for (silent, reaches_file) in [(&[location, file][..], false), (&[file][..], true)] {
        let started = Arc::new(AtomicBool::new(false));
        let on_lookup = started.clone();
        let mut device = Script::new([
            frame(Opcode::Getattr as u32, 2, 1, &[0; 16]),
            frame(Opcode::Lookup as u32, 3, 1, b"one\0"),
        ]);
        device.on_receive = Some((
            3,
            Box::new(move || on_lookup.store(true, Ordering::Relaxed)),
        ));
        let calls = Mutex::new(Vec::new());
        let link = SilentPeers {
            link: ModelLink::new(Models::new().unwrap()),
            started: &started,
            silent,
            calls: &calls,
        };
        let clock = SeededClock::from_seed(4);
        let random = SeededRng::new(9);
        let cell = CellName::new(b"model.invalid").unwrap();
        with_owner(link, &cell, &clock, &random, |mut owner| {
            let mut runner = start(&mut owner, model_config(UID), None, &random).unwrap();
            run(&device, &mut runner).unwrap();
            drop(runner);
            crate::mount::close_owner(&mut owner);
            Ok(())
        })
        .unwrap();
        let writes = lock(&device.writes);
        let stat = writes.iter().find(|bytes| word64(bytes, 8) == 2).unwrap();
        assert_eq!(&stat[4..8], &0_i32.to_le_bytes(), "root stat failed");
        let calls = lock(&calls);
        assert_eq!(calls.first(), Some(&location), "{silent:?}: {calls:?}");
        assert_eq!(calls.contains(&file), reaches_file, "{silent:?}: {calls:?}");
        assert_reply(&writes, 3, -110, &[]);
    }
}

#[test]
fn driver_relays_requests_and_settles_delivered_entries() {
    let mut info = [0; 16];
    info[..4].copy_from_slice(&1_u32.to_le_bytes());
    info[8..].copy_from_slice(&1_u64.to_le_bytes());
    let cookie = (1 << 16) | 8;
    let last_cookie = (1 << 16) | 0xa;
    let device = Script::new([
        frame(1, 2, 1, b"one\0"),
        frame(3, 3, 2, &[0; 16]),
        frame(34, 4, 2, &[0; 8]),
        frame(14, 5, 2, &[0; 8]),
        frame(2, 6, 2, &1_u64.to_le_bytes()),
        frame_for(3, 7, 2, UID + 1, &info),
        frame_for(15, 8, 2, UID + 1, &read_body(1, 0, 1)),
        frame(18, 9, 1, &release_body(1)),
        frame(18, 10, 2, &release_body(1)),
        frame(15, 11, 2, &read_body(1, 0, 1)),
        frame(3, 12, 2, &[0; 16]),
        frame(27, 13, 1, &[0; 8]),
        frame(15, 14, 1, &read_body(2, 0, 1)),
        frame(28, 15, 1, &read_body(2, 0, 280)),
        frame(28, 22, 1, &read_body(2, last_cookie, 280)),
        frame(28, 16, 1, &read_body(2, cookie, 280)),
        frame(28, 17, 1, &read_body(2, last_cookie, 280)),
        frame(29, 18, 1, &release_body(2)),
        frame(28, 19, 1, &read_body(2, cookie, 280)),
        frame(5, 20, 1, &[]),
        frame(38, 21, 0, &[]),
    ]);
    let ended = scripted(&device, &SeededClock::from_seed(4), &SeededRng::new(9)).unwrap();
    assert_eq!(ended.stopped.cause, StopCause::Destroy);
    let writes = lock(&device.writes);
    assert_eq!(writes.len(), 21);
    let mut init_out = [0; 64];
    init_out[..8].copy_from_slice(&[7, 0, 0, 0, 23, 0, 0, 0]);
    init_out[16..24].copy_from_slice(&[64, 0, 48, 0, 0, 0, 16, 0]);
    init_out[24] = 1;
    assert_reply(&writes, 1, 0, &init_out);
    assert_attrs(&writes, 2, true, 2, 1, 0o100_644);
    assert_attrs(&writes, 3, false, 2, 1, 0o100_644);
    assert_reply(&writes, 5, 0, &expected_open(1, 1));
    assert!(!writes.iter().any(|bytes| word64(bytes, 8) == 6));
    assert_attrs(&writes, 7, false, 2, 1, 0o100_644);
    assert_reply(&writes, 8, 0, &[1]);
    assert_reply(&writes, 13, 0, &expected_open(2, 0));
    // Records follow the codec fixture: 24-byte prefix, then an aligned name.
    // The root's ten short names fit in two replies of 280 bytes.
    let mut directory = Vec::new();
    for (index, (name, display)) in [
        ("empty", 3_u64),
        ("many", 5),
        ("zero", 2),
        ("one", 4),
        ("piece", 6),
        ("pieces", 8),
        ("max", 10),
        ("oversized", 12),
        ("set-id", 14),
        ("large", 16),
    ]
    .into_iter()
    .enumerate()
    {
        directory.extend(display.to_le_bytes());
        directory.extend(((1 << 16) | u64::try_from(index + 1).unwrap()).to_le_bytes());
        directory.extend(u32::try_from(name.len()).unwrap().to_le_bytes());
        let kind = if index < 2 { 4_u32 } else { 8 };
        directory.extend(kind.to_le_bytes());
        directory.extend(name.as_bytes());
        directory.resize(directory.len().next_multiple_of(8), 0);
    }
    assert_reply(&writes, 15, 0, &directory[..264]);
    assert_reply(&writes, 16, 0, &directory[264..]);
    assert_reply(&writes, 17, 0, &[]);
    assert_reply(&writes, 22, -116, &[]);
    for (id, status) in [
        (4, 0),
        (9, -116),
        (10, 0),
        (11, -116),
        (12, -116),
        (14, -13),
        (18, 0),
        (19, -116),
        (20, -95),
        (21, 0),
    ] {
        assert_reply(&writes, id, status, &[]);
    }
}

#[test]
fn handle_ranges_and_header_nodes_reach_the_runner() {
    let mut batch = [0_u8; 24];
    batch[..4].copy_from_slice(&1_u32.to_le_bytes());
    batch[8..16].copy_from_slice(&2_u64.to_le_bytes());
    batch[16..24].copy_from_slice(&1_u64.to_le_bytes());
    let device = Script::new([
        frame(1, 2, 1, b"piece\0"),
        frame(14, 3, 2, &[0; 8]),
        frame(29, 4, 2, &release_body(1)),
        frame(42, 5, 0, &batch),
        frame(15, 6, 1, &read_body(1, 249, 4)),
        frame(15, 7, 2, &read_body(1, 249, 4)),
        frame(3, 8, 2, &[0; 16]),
    ]);
    scripted(&device, &SeededClock::from_seed(4), &SeededRng::new(9)).unwrap();
    let writes = lock(&device.writes);
    assert_eq!(writes.len(), 7);
    for id in [4, 6, 8] {
        assert_reply(&writes, id, -116, &[]);
    }
    assert_reply(&writes, 7, 0, &[250, 251, 1, 2]);
}

#[test]
fn driver_relays_refusals_and_no_reply_requests() {
    let clock = std::sync::Arc::new(SeededClock::from_seed(4));
    let mut device = Script::new([
        frame(1, 2, 1, b"missing\0"),
        frame_for(3, 3, 1, 0, &[0; 16]),
        frame(34, 4, 1, &[4, 0, 0, 0, 0, 0, 0, 0]),
        frame(34, 5, 1, &[2, 0, 0, 0, 0, 0, 0, 0]),
        frame(14, 6, 1, &[0; 8]),
        frame(17, 7, 1, &[]),
        frame(14, 8, 1, &[1, 0, 0, 0, 0, 0, 0, 0]),
        frame(28, 9, 1, &read_body(1, 0, 279)),
        frame(3, 10, 1, &[0; 16]),
        frame(42, 11, 0, &[0; 8]),
        frame(36, 12, 0, &10_u64.to_le_bytes()),
        frame(18, 13, 1, &release_body(42)),
    ]);
    let change = clock.clone();
    device.on_receive = Some((
        10,
        Box::new(move || change.set_failing(ClockKind::Boot, true)),
    ));
    scripted(&device, clock.as_ref(), &SeededRng::new(9)).unwrap();
    let writes = lock(&device.writes);
    assert_eq!(writes.len(), 11);
    for (id, error) in [
        (2, -2),
        (3, -13),
        (4, -13),
        (5, -30),
        (6, -21),
        (7, -95),
        (8, -30),
        (9, -22),
        (10, -110),
        (13, 0),
    ] {
        assert_reply(&writes, id, error, &[]);
    }
}

struct AdvanceOnOpen<'a> {
    clock: &'a SeededClock,
    random: SeededRng,
    draws: &'a AtomicUsize,
}

impl Rng for AdvanceOnOpen<'_> {
    fn fill(&self, out: &mut [u8]) -> Result<(), RngError> {
        if self.draws.load(Ordering::Relaxed) != 0
            && self.draws.fetch_sub(1, Ordering::Relaxed) == 1
        {
            self.clock.advance(Duration::from_secs(20)).unwrap();
        }
        self.random.fill(out)
    }
}

#[test]
fn final_check_replaces_open_and_discards_its_handle() {
    let clock = SeededClock::from_seed(4);
    let draws = Arc::new(AtomicUsize::new(0));
    let control = draws.clone();
    let mut device = Script::new([
        frame(1, 2, 1, b"one\0"),
        frame(14, 3, 2, &[0; 8]),
        frame(15, 4, 2, &read_body(1, 0, 1)),
        frame(14, 5, 2, &[0; 8]),
        frame(15, 6, 2, &read_body(2, 0, 1)),
    ]);
    device.on_receive = Some((3, Box::new(move || control.store(2, Ordering::Relaxed))));
    scripted(
        &device,
        &clock,
        &AdvanceOnOpen {
            clock: &clock,
            random: SeededRng::new(9),
            draws: &draws,
        },
    )
    .unwrap();
    let writes = lock(&device.writes);
    assert_eq!(writes.len(), 6);
    assert_reply(&writes, 3, -110, &[]);
    assert_reply(&writes, 4, -116, &[]);
    assert_reply(&writes, 5, 0, &expected_open(2, 1));
    assert_reply(&writes, 6, 0, &[1]);
}

#[test]
fn short_write_rejects_original_and_stops_the_runner() {
    let mut script = Script::new([frame(1, 2, 1, b"one\0"), frame(3, 3, 1, &[0; 16])]);
    script.short = Some(2);
    let clock = SeededClock::from_seed(4);
    let random = SeededRng::new(9);
    with_model_owner(
        ModelLink::new(Models::new().unwrap()),
        &clock,
        &random,
        |owner| {
            let mut runner = start(owner, model_config(UID), None, &random).unwrap();
            assert!(matches!(
                run(&script, &mut runner).unwrap().error,
                Some(DriverError::ShortSend {
                    expected: 144,
                    written: 143
                })
            ));
            assert_eq!(runner.arrive(RequestId(8)).unwrap_err(), VfsError::Stale);
            assert_eq!(lock(&script.frames).len(), 1);
            assert_attrs(&lock(&script.writes), 2, true, 2, 1, 0o100_644);
            Ok(())
        },
    )
    .unwrap();
}

#[test]
fn silent_policy_refusal_closes_before_the_owed_write() {
    let clock = SeededClock::from_seed(4);
    let random = SeededRng::new(9);
    for (expired, short) in [(false, false), (true, false), (false, true)] {
        let armed = Arc::new(AtomicBool::new(false));
        let closed = Arc::new(AtomicUsize::new(0));
        let withdraw = Arc::new(AtomicBool::new(false));
        let mut device = Script::new([frame(3, 2, 1, &[0; 16]), frame(3, 3, 1, &[0; 16])]);
        device.short = short.then_some(2);
        let armed_at_write = armed.clone();
        let closed_at_write = closed.clone();
        device.on_write = Some((
            2,
            Box::new(move || {
                assert!(armed_at_write.load(Ordering::Relaxed));
                assert_eq!(closed_at_write.load(Ordering::Relaxed), 1);
            }),
        ));
        device.on_stopping = Some(Box::new(move || armed.store(true, Ordering::Relaxed)));
        let link = IdleLink {
            advance_on_close: Duration::from_secs(20),
            ..IdleLink::new(&clock, &closed)
        };
        let cell = CellName::new(b"model.invalid").unwrap();
        with_owner(link, &cell, &clock, &random, |owner| {
            let mut owner = owner.with_allowed_endpoints(&ENDPOINTS);
            let observe = |event| {
                if matches!(event, Submission::Checking) {
                    if expired {
                        clock.advance(Duration::from_secs(20)).unwrap();
                    }
                    withdraw.store(true, Ordering::Relaxed);
                }
            };
            let mut runner = start(&mut owner, model_config(UID), None, &random).unwrap();
            runner.blocking = true;
            runner.close_transport = Some(IdleLink::close);
            runner.withdraw_policy = Some(withdraw.clone());
            runner.observe.0 = Some(&observe);
            let ended = run(&device, &mut runner).unwrap();
            assert_eq!(ended.stopped.cause, StopCause::OwnerRefusal);
            if short {
                assert!(matches!(
                    ended.error,
                    Some(DriverError::ShortSend {
                        expected: 16,
                        written: 15
                    })
                ));
            } else {
                assert!(ended.writes_accepted);
                assert!(ended.error.is_none());
            }
            assert_reply(
                &lock(&device.writes),
                2,
                if expired { -110 } else { -116 },
                &[],
            );
            assert_eq!(lock(&device.frames).len(), 1);
            Ok(())
        })
        .unwrap();
    }
}

#[test]
fn silent_start_uses_the_runners_boot_budget() {
    let clock = SeededClock::from_seed(4);
    let random = SeededRng::new(9);
    let mut models = Models::new().unwrap();
    models.set_silent(Some(ENDPOINTS[1]));
    with_model_owner(ModelLink::new(models), &clock, &random, |owner| {
        let before = clock.boot().unwrap();
        assert_eq!(
            start(owner, model_config(UID), None, &random).err(),
            Some(VfsError::TimedOut)
        );
        assert_eq!(
            clock.boot().unwrap().checked_duration_since(before),
            Some(Duration::from_secs(20))
        );
        crate::mount::close_owner(owner);
        assert!(owner.closing_clean());
        Ok(())
    })
    .unwrap();
}

#[test]
fn adapter_preserves_ingress_and_extensions() {
    let clock = SeededClock::from_seed(4);
    let random = SeededRng::new(9);
    with_model_owner(
        ModelLink::new(Models::new().unwrap()),
        &clock,
        &random,
        |owner| {
            let mut core = start(owner, model_config(UID), None, &random).unwrap();
            assert_eq!(core.root(), NodeId(1));
            let id = RequestId(0x1234_5678_9abc_def0);
            let ingress = core.arrive(id).unwrap();
            assert_eq!(ingress.request, id);
            let caller = core.attest(Attestation::FuseUid { uid: UID }).unwrap();
            let mut extensions = ironafs_vfs::Extensions::new();
            extensions.push(98, false, b"ignored").unwrap();
            extensions.push(99, true, b"").unwrap();
            let completion = core.answer(
                Envelope {
                    binding: BINDING,
                    ingress,
                    extensions,
                },
                Direct::GetAttributes {
                    caller: &caller,
                    node: NodeId(1),
                },
            );
            assert_eq!(completion.outcome.unwrap_err(), VfsError::NotSupported);
            assert_eq!(completion.ignored_extensions.tags(), &[98]);
            assert_eq!(core.check(Held::Answer), Ok(None));
            core.settle(Settled::Accepted { entries: 0 });
            assert_eq!(core.end(), LoopStep::Continue);
            Ok(())
        },
    )
    .unwrap();
}

#[test]
fn model_owner_refuses_a_foreign_destination_before_transport() {
    use std::net::Ipv4Addr;

    use ironafs_client::{ListingError, ListingRequest, time::deadline_after};
    use ironafs_proto::Procedure;
    use ironafs_rx::NotSentCause;
    use ironafs_time::Clock as _;

    let clock = SeededClock::from_seed(4);
    let random = SeededRng::new(9);
    let start = clock.sample().unwrap();
    let deadline =
        deadline_after(&clock, ClockKind::Boot, &start, Duration::from_secs(20)).unwrap();
    with_model_owner(
        ModelLink::new(Models::new().unwrap()),
        &clock,
        &random,
        |owner| {
            let mut request = ListingRequest {
                volume: VOLUME.as_bytes(),
                location: Ipv4Addr::new(192, 0, 2, 99),
                location_loopback_only: false,
                file_addresses: &[FILE],
                deadline,
                cancel: Arc::new(Never),
            };
            assert!(matches!(
                owner.list_root(&request),
                Err(ListingError::NotSent(
                    Procedure::GetEntryByName,
                    NotSentCause::Admission,
                ))
            ));
            assert_eq!(clock.boot().unwrap(), start.boot);
            request.location = LOCATION;
            assert!(
                owner
                    .list_root(&request)
                    .unwrap()
                    .iter()
                    .any(|name| name == b"one")
            );
            Ok(())
        },
    )
    .unwrap();
}

#[test]
fn child_start_qualifies_the_second_volume_before_serving_crossings() {
    let [location, file] = ["192.0.2.2:7003", "192.0.2.3:7000"];
    let words = [
        "model.invalid",
        VOLUME,
        crate::model::SECOND_VOLUME,
        location,
        file,
    ];
    let lab = crate::mount::LabMount::parse(&words).unwrap();
    let clock = SeededClock::from_seed(4);
    let random = SeededRng::new(9);
    let link = ModelLink::new(Models::two_volumes().unwrap());
    assert_eq!(link.second_volume().unwrap(), lab.second_volume());
    with_model_owner(link, &clock, &random, |owner| {
        let script = Script::new([
            frame(1, 2, 1, b"left\0"),
            frame(1, 3, 2, b"enter\0"),
            frame(1, 4, 3, b"one\0"),
        ]);
        let mut runner = start(owner, model_config(UID), lab.second_volume(), &random).unwrap();
        run(&script, &mut runner).unwrap();
        assert_attrs(&lock(&script.writes), 4, true, 4, 14, 0o100_644);
        drop(runner);
        crate::mount::close_owner(owner);
        Ok(())
    })
    .unwrap();
}

#[test]
fn child_start_does_not_drop_an_unavailable_second_name() {
    let clock = SeededClock::from_seed(4);
    let random = SeededRng::new(9);
    with_model_owner(
        ModelLink::new(Models::new().unwrap()),
        &clock,
        &random,
        |owner| {
            assert_eq!(
                start(
                    owner,
                    model_config(UID),
                    Some(crate::model::SECOND_VOLUME.as_bytes()),
                    &random
                )
                .err(),
                Some(VfsError::TimedOut),
            );
            crate::mount::close_owner(owner);
            Ok(())
        },
    )
    .unwrap();
}

fn with_model_owner<T>(
    link: ModelLink,
    clock: &dyn Clock,
    random: &dyn Rng,
    run: impl FnOnce(&mut Owner<'_, ModelLink>) -> io::Result<T>,
) -> io::Result<T> {
    super::with_model_owner(link, clock, random, |mut owner| run(&mut owner))
}

const DEVICE_HINT: MountEvents = MountEvents {
    readable: true,
    error: false,
    hangup: false,
    invalid: false,
};

struct IdleLink<'a> {
    models: Option<ModelLink>,
    clock: &'a SeededClock,
    waits: VecDeque<(Duration, WaitMount)>,
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    poll: Option<&'a mut dyn FnMut(i64) -> io::Result<WaitMount>>,
    closed: &'a AtomicUsize,
    advance_on_close: Duration,
    route_calls: Option<&'a Mutex<Vec<u32>>>,
    change_binding: Option<&'a AtomicBool>,
    final_wait: Option<&'a dyn Fn() -> Result<WaitMount, io::ErrorKind>>,
    late_read: Option<LateRead<'a>>,
    claim_input: Option<ClaimInput>,
}

struct ClaimInput {
    active: Arc<AtomicBool>,
    after_reply: bool,
    fetched: bool,
    remaining: usize,
    data: Result<(Vec<u8>, bool, Peer), io::ErrorKind>,
}

impl ClaimInput {
    fn receive(&mut self, bytes: &mut [u8]) -> Option<Io<Received>> {
        if self.after_reply || self.remaining == 0 {
            return None;
        }
        self.remaining -= 1;
        Some(match &self.data {
            Ok((data, cut, peer)) => {
                bytes[..data.len()].copy_from_slice(data);
                Io::Accepted(Received {
                    len: data.len(),
                    cut: *cut,
                    local: LINK_ENDPOINT,
                    peer: *peer,
                })
            }
            Err(kind) => Io::Error(*kind),
        })
    }
}

const RX_LIVE_SLOT: usize = 1_392;
const FETCH_STATUS: u32 = 132;
const FETCH_DATA: u32 = 65_537;

fn is_fetch(bytes: &[u8]) -> bool {
    bytes
        .split_first_chunk::<HEADER_SIZE>()
        .is_some_and(|(head, body)| {
            Header::decode(head).is_ok_and(Header::starts_incoming)
                && body.starts_with(&FETCH_DATA.to_be_bytes())
        })
}

fn is_dependent_read(bytes: &[u8]) -> bool {
    is_fetch(bytes)
        && bytes.get(HEADER_SIZE + 8..HEADER_SIZE + 12) == Some(&4_u32.to_be_bytes())
        && bytes.get(HEADER_SIZE + 28..HEADER_SIZE + 32) == Some(&1_u32.to_be_bytes())
}

struct LateRead<'a> {
    active: Arc<AtomicBool>,
    device: &'a Script,
    arrival: &'a Mutex<Option<BootInstant>>,
    attempts: &'a AtomicUsize,
    delay_reply: bool,
    empty_receives: usize,
}

impl<'a> IdleLink<'a> {
    fn new(clock: &'a SeededClock, closed: &'a AtomicUsize) -> Self {
        Self {
            models: Some(ModelLink::new(Models::new().unwrap())),
            clock,
            waits: VecDeque::new(),
            #[cfg(all(target_os = "linux", target_env = "gnu"))]
            poll: None,
            closed,
            advance_on_close: Duration::ZERO,
            route_calls: None,
            change_binding: None,
            final_wait: None,
            late_read: None,
            claim_input: None,
        }
    }

    fn close(&mut self) {
        assert!(self.models.take().is_some());
        self.closed.fetch_add(1, Ordering::Relaxed);
        self.clock.advance(self.advance_on_close).unwrap();
    }
}

impl Datagram for IdleLink<'_> {
    fn receive(&mut self, bytes: &mut [u8]) -> Io<Received> {
        if let Some(input) = &mut self.claim_input
            && input.active.load(Ordering::Relaxed)
            && let Some(result) = input.receive(bytes)
        {
            return result;
        }
        let delayed = self.late_read.as_mut().filter(|read| read.delay_reply);
        let late = delayed.is_some();
        if let Some(read) = delayed {
            let now = self.clock.sample().unwrap().boot;
            let arrival = lock(read.arrival).unwrap();
            let deliver_at = arrival.checked_add(Duration::from_millis(20_050)).unwrap();
            let left = deliver_at.checked_duration_since(now).unwrap();
            if left > Duration::from_millis(500) {
                self.clock.advance(Duration::from_millis(400)).unwrap();
                read.empty_receives += 1;
                return Io::WouldBlock;
            }
            assert!(now < arrival.checked_add(Duration::from_secs(20)).unwrap());
            assert!(read.empty_receives > 1);
            assert_eq!(
                lock(&read.device.frames).len(),
                1,
                "the next request has not been received"
            );
            self.clock.advance(left).unwrap();
            read.delay_reply = false;
        }
        let result = self
            .models
            .as_mut()
            .expect("receive after close")
            .receive(bytes);
        let file_data = matches!(result, Io::Accepted(received) if received.peer == ENDPOINTS[1])
            && bytes.get(20) == Some(&1);
        if late {
            assert!(file_data, "the late receive returned the file reply");
        }
        if let Some(input) = &mut self.claim_input
            && input.fetched
            && file_data
        {
            input.after_reply = false;
        }
        result
    }

    fn send(&mut self, local: Local, peer: Peer, bytes: &[u8]) -> Io<()> {
        if self
            .change_binding
            .is_some_and(|change| change.swap(false, Ordering::Relaxed))
        {
            self.models
                .as_ref()
                .unwrap()
                .models()
                .borrow_mut()
                .change_binding_read_only_id(17);
        }
        if let Some(calls) = self.route_calls
            && let Some((head, body)) = bytes.split_first_chunk::<HEADER_SIZE>()
            && Header::decode(head).is_ok_and(Header::starts_incoming)
            && let Some(word) = body.first_chunk().copied()
            && let procedure @ (527 | 533) = u32::from_be_bytes(word)
        {
            lock(calls).push(procedure);
        }
        if let Some(read) = &mut self.late_read
            && read.active.load(Ordering::Relaxed)
            && is_dependent_read(bytes)
        {
            let attempt = read.attempts.fetch_add(1, Ordering::Relaxed);
            if attempt == 0 {
                self.clock.advance(Duration::from_millis(100)).unwrap();
                return Io::WouldBlock;
            }
            if attempt > 1 {
                let head = Header::decode(bytes.first_chunk().unwrap()).unwrap();
                assert_eq!(head.flags, 0x07);
                return Io::Accepted(());
            }
            read.delay_reply = true;
        }
        if let Some(input) = &mut self.claim_input
            && input.active.load(Ordering::Relaxed)
            && is_dependent_read(bytes)
        {
            input.fetched = true;
        }
        self.models
            .as_mut()
            .expect("send after close")
            .send(local, peer, bytes)
    }

    fn send_checked(
        &mut self,
        local: Local,
        peer: Peer,
        bytes: &[u8],
        endpoints: [Peer; 2],
        time: &mut dyn FnMut() -> Result<(), ironafs_client::SendCutoff>,
    ) -> ironafs_client::CheckedSend<Io<()>> {
        use ironafs_client::{CheckedSend, SendRefusal};
        assert_eq!(endpoints, ENDPOINTS);
        assert!(endpoints.contains(&peer));
        if let Err(reason) = time() {
            return CheckedSend::Refused(SendRefusal::Cutoff(reason));
        }
        let result = self.send(local, peer, bytes);
        let cutoff = time().err();
        if let Some(read) = &self.late_read
            && read.delay_reply
            && is_dependent_read(bytes)
            && bytes.get(21) == Some(&0x05)
        {
            assert_eq!(result, Io::Accepted(()), "the retry was handed off");
            assert_eq!(cutoff, None, "the retry post sample was on time");
            assert_eq!(
                self.clock
                    .sample()
                    .unwrap()
                    .boot
                    .checked_duration_since(lock(read.arrival).unwrap()),
                Some(Duration::from_millis(1_100)),
                "the retry post sample preceded the original deadline"
            );
        }
        CheckedSend::Attempted { result, cutoff }
    }

    fn wait_mount(&mut self, timeout_ms: i64) -> Result<WaitMount, io::ErrorKind> {
        assert!((1..=250).contains(&timeout_ms));
        #[cfg(all(target_os = "linux", target_env = "gnu"))]
        if let Some(poll) = &mut self.poll {
            return poll(timeout_ms).map_err(|error| error.kind());
        }
        let Some((advance, wake)) = self.waits.pop_front() else {
            return self
                .final_wait
                .take()
                .expect("unexpected additional device wait")();
        };
        self.clock.advance(advance).unwrap();
        Ok(wake)
    }
}

fn with_idle_owner<T>(
    link: IdleLink<'_>,
    stop: Arc<Flag>,
    run: impl FnOnce(&mut Owner<'_, IdleLink<'_>>, &SeededRng) -> T,
) -> T {
    let clock = link.clock;
    let random = SeededRng::new(9);
    let cell = CellName::new(b"model.invalid").unwrap();
    with_owner(link, &cell, clock, &random, |owner| {
        let mut owner = owner
            .with_allowed_endpoints(&ENDPOINTS)
            .with_idle_service(stop)
            .unwrap();
        Ok(run(&mut owner, &random))
    })
    .unwrap()
}

fn device_hint(device: MountEvents) -> WaitMount {
    WaitMount::Ready {
        device,
        udp: MountEvents::default(),
        stop_byte: false,
    }
}

#[test]
fn f94_idle_binding_consumes_only_device_hints_and_refuses_unsupported() {
    for trial in TRIALS {
        check_idle_binding(trial);
    }
}

#[track_caller]
fn assert_warmup_replies(writes: &[Vec<u8>], warmup: &[Vec<u8>]) {
    for request in warmup {
        let id = word64(request, 8);
        let reply = writes.iter().find(|bytes| word64(bytes, 8) == id).unwrap();
        assert_eq!(&reply[4..8], &0_i32.to_le_bytes(), "warmup request {id}");
    }
}

fn check_idle_binding(trial: trial::Trial) {
    for supported in [false, true] {
        let clock = Arc::new(SeededClock::from_seed(4));
        let closed = AtomicUsize::new(0);
        let warmup = trial::warm_requests(trial);
        let mut waits = VecDeque::new();
        if supported {
            waits.extend((0..=warmup.len()).map(|_| (Duration::ZERO, device_hint(DEVICE_HINT))));
            waits.push_back((
                Duration::ZERO,
                WaitMount::Ready {
                    device: MountEvents::default(),
                    udp: DEVICE_HINT,
                    stop_byte: false,
                },
            ));
            for _ in 0..121 {
                waits.push_back((Duration::from_millis(250), WaitMount::TimedOut));
            }
            waits.push_back((
                Duration::ZERO,
                device_hint(MountEvents {
                    error: true,
                    ..MountEvents::default()
                }),
            ));
            waits.push_back((
                Duration::ZERO,
                device_hint(MountEvents {
                    hangup: true,
                    ..MountEvents::default()
                }),
            ));
        } else {
            waits.push_back((Duration::ZERO, WaitMount::Unsupported));
        }
        let link = IdleLink {
            waits,
            ..IdleLink::new(&clock, &closed)
        };
        let mut device = Script::new(warmup.iter().cloned().chain([frame(3, 2, 1, &[0; 16])]));
        let clock = clock.clone();
        let start_boot = clock.sample().unwrap().boot;
        device.on_receive = Some((
            2,
            Box::new(move || {
                assert!(
                    clock
                        .sample()
                        .unwrap()
                        .boot
                        .checked_duration_since(start_boot)
                        .unwrap()
                        > crate::mount::HELPER_INTERVAL
                );
            }),
        ));
        with_trial_model(
            trial,
            link,
            Arc::new(Flag::default()),
            None,
            |runner, storage| {
                let end = run_idle_prepared(&device, runner, IdleLink::close, storage).unwrap();
                let writes = lock(&device.writes);
                if supported {
                    assert_eq!(end.stopped.cause, StopCause::DeviceEnd);
                    assert!(end.stopped.closing_clean);
                    assert!(end.writes_accepted);
                    assert_eq!(writes.len(), warmup.len() + 2);
                    assert_warmup_replies(&writes, &warmup);
                    assert_attrs(&writes, 2, false, 1, 2048, 0o040_755);
                } else {
                    assert_eq!(end.stopped.cause, StopCause::WaitFailure);
                    assert!(writes.is_empty());
                    assert_eq!(lock(&device.frames).len(), warmup.len() + 2);
                }
            },
        );
        assert_eq!(closed.load(Ordering::Relaxed), 1);
    }
}

#[test]
fn f97f_binding_wait_failure_stops_without_receiving_or_retrying() {
    for trial in TRIALS {
        check_wait_failure(trial);
    }
}

fn check_wait_failure(trial: trial::Trial) {
    let invalid = MountEvents {
        invalid: true,
        ..MountEvents::default()
    };
    for result in [
        Ok((invalid, MountEvents::default())),
        Ok((DEVICE_HINT, invalid)),
        Ok((
            DEVICE_HINT,
            MountEvents {
                hangup: true,
                ..MountEvents::default()
            },
        )),
        Err(io::ErrorKind::BrokenPipe),
    ] {
        for stopped in [false, true] {
            let clock = SeededClock::from_seed(4);
            let closed = AtomicUsize::new(0);
            let stop = Arc::new(Flag::default());
            let warmup = trial::warm_requests(trial);
            let wake = || {
                if stopped && result.is_err() {
                    stop.fire();
                }
                result.map(|(device, udp)| WaitMount::Ready {
                    device,
                    udp,
                    stop_byte: stopped,
                })
            };
            let link = IdleLink {
                waits: (0..=warmup.len())
                    .map(|_| (Duration::ZERO, device_hint(DEVICE_HINT)))
                    .collect(),
                final_wait: Some(&wake),
                ..IdleLink::new(&clock, &closed)
            };
            let device = Script::new(warmup.iter().cloned().chain([frame(3, 3, 1, &[0; 16])]));
            with_trial_model(trial, link, stop.clone(), None, |runner, storage| {
                let ended = run_idle_prepared(&device, runner, IdleLink::close, storage).unwrap();
                assert_eq!(
                    ended.stopped.cause,
                    if stopped {
                        StopCause::Signal
                    } else {
                        StopCause::WaitFailure
                    }
                );
                let writes = lock(&device.writes);
                assert_eq!(writes.len(), warmup.len() + 1);
                assert_warmup_replies(&writes, &warmup);
                assert_eq!(lock(&device.frames).len(), 1);
                assert!(crate::mount::direct_exit(ended).is_err());
            });
            assert_eq!(closed.load(Ordering::Relaxed), 1);
        }
    }
}

#[test]
fn f94_regression_during_an_empty_device_receive_returns_through_owner() {
    let clock = Arc::new(SeededClock::from_seed(4));
    clock.advance(Duration::from_secs(2)).unwrap();
    let closed = AtomicUsize::new(0);
    let link = IdleLink {
        waits: VecDeque::from([(Duration::ZERO, device_hint(DEVICE_HINT)); 4]),
        ..IdleLink::new(&clock, &closed)
    };
    let mut device = Script::new([frame(17, 2, 1, &[]), frame(1, 3, 1, b"one\0")]);
    device.withdrawn = Some((2, io::ErrorKind::WouldBlock));
    let regress = clock.clone();
    device.on_receive = Some((
        2,
        Box::new(move || {
            regress
                .regress(ClockKind::Boot, Duration::from_millis(10))
                .unwrap();
        }),
    ));
    with_idle_owner(link, Arc::new(Flag::default()), |owner, random| {
        let runner = start(owner, model_config(UID), None, random).unwrap();
        let end = run_idle(&device, runner, IdleLink::close).unwrap();
        assert_eq!(end.stopped.cause, StopCause::DeviceEnd);
        assert_eq!(clock.sample().unwrap().doubt.boot, 1);
        assert!(
            owner.suspect_count() >= 2,
            "boot doubt and owner stop must both cross the count"
        );
        let writes = lock(&device.writes);
        assert_eq!(writes.len(), 2);
        assert_attrs(&writes, 3, true, 2, 1, 0o100_644);
    });
}

#[test]
fn f94_empty_and_interrupted_device_receives_pause_before_retry() {
    for error in [io::ErrorKind::WouldBlock, io::ErrorKind::Interrupted] {
        let clock = Arc::new(SeededClock::from_seed(4));
        let closed = AtomicUsize::new(0);
        let link = IdleLink {
            waits: VecDeque::from([(Duration::ZERO, device_hint(DEVICE_HINT)); 4]),
            ..IdleLink::new(&clock, &closed)
        };
        let mut device = Script::new([frame(17, 2, 1, &[]), frame(1, 3, 1, b"one\0")]);
        device.withdrawn = Some((2, error));
        with_idle_owner(link, Arc::new(Flag::default()), |owner, random| {
            let runner = start(owner, model_config(UID), None, random).unwrap();
            let before = clock.awake().unwrap();
            let observed = clock.clone();
            device.on_receive = Some((
                3,
                Box::new(move || {
                    assert_eq!(
                        observed.awake().unwrap().checked_duration_since(before),
                        Some(Duration::from_millis(1)),
                        "{error:?}"
                    );
                }),
            ));
            let ended = run_idle(&device, runner, IdleLink::close).unwrap();
            assert_eq!(ended.stopped.cause, StopCause::DeviceEnd);
        });
        let writes = lock(&device.writes);
        assert_eq!(writes.len(), 2);
        assert_attrs(&writes, 3, true, 2, 1, 0o100_644);
    }
}

type ClaimCase = (Result<(Vec<u8>, bool, Peer), io::ErrorKind>, usize, i32);

const CALLBACK: SendHeader = SendHeader {
    epoch: 0x8000_0180,
    connection: 4,
    call: 1,
    serial: 1,
    service: ServiceId(1),
};

fn claim_packet(kind: u8, flags: u8, body: &[u8]) -> Vec<u8> {
    crate::model::packet(CALLBACK, 1, kind, flags, body)
}

fn claim_break_packet() -> Vec<u8> {
    reset_question(CALLBACK)
}

fn claim_inputs() -> Vec<ClaimCase> {
    let at_file = |bytes| Ok((bytes, false, ENDPOINTS[1]));
    let identity = claim_packet(1, 5, &crate::IDENTITY_QUESTION);
    let alternate = Peer((Ipv4Addr::new(192, 0, 2, 14), 7000).into());
    let mut cases = vec![
        (at_file(claim_packet(4, 0, &[])), 1, 0),
        (at_file(claim_packet(2, 0, &[])), 1, 0),
        (at_file(identity.clone()), 1, 0),
        (at_file(claim_packet(1, 7, &crate::IDENTITY_QUESTION)), 1, 0),
        (at_file(claim_packet(1, 4, b"duplicate")), 1, 0),
        (at_file(claim_packet(1, 5, &205_u32.to_be_bytes())), 1, -116),
        (at_file(claim_break_packet()), 1, -116),
        (
            Ok((
                claim_packet(1, 5, &65540_u32.to_be_bytes()),
                false,
                alternate,
            )),
            1,
            -116,
        ),
        (at_file(vec![1, 2, 3]), 1, -116),
        (at_file(identity[..21].to_vec()), 1, -116),
        (at_file(identity[..31].to_vec()), 1, -116),
        (Ok((identity.clone(), true, ENDPOINTS[1])), 1, -116),
        (Err(io::ErrorKind::ConnectionRefused), 1, -116),
        (Err(io::ErrorKind::Interrupted), 1, 0),
        (at_file(claim_packet(4, 0, &[])), 1024, -116),
    ];
    // Change one fixed identity field per row.
    for (offset, replacement) in [
        (7, 5),
        (8, 128),
        (11, 0),
        (15, 2),
        (20, 3),
        (21, 1),
        (22, 1),
        (23, 1),
        (24, 1),
        (25, 1),
        (27, 2),
        (31, 3),
    ] {
        let mut near = identity.clone();
        near[offset] = replacement;
        cases.push((at_file(near), 1, -116));
    }
    for flag in [0x10, 0x20, 0x40, 0x80] {
        for direction in [4, 5] {
            cases.push((
                at_file(claim_packet(1, flag | direction, &crate::IDENTITY_QUESTION)),
                1,
                -116,
            ));
        }
    }
    for kind in u8::MIN..=u8::MAX {
        if !matches!(kind, 1 | 2 | 4) {
            cases.push((at_file(claim_packet(kind, 0, &[])), 1, -116));
        }
    }
    cases
}

fn dependent_read(trial: trial::Trial) -> Vec<Vec<u8>> {
    let mut frames = trial::warm_requests(trial);
    let (parent, node) = if trial == trial::Trial::Two {
        (3, 4)
    } else {
        (1, 2)
    };
    frames.extend([
        frame(1, 2, parent, b"one\0"),
        frame(14, 3, node, &[0; 8]),
        frame(15, 4, node, &read_body(1, 0, 1)),
    ]);
    frames
}

#[test]
fn f92_final_drain_through_the_runner_fences_loss_breaks_and_floods() {
    for (trial, (data, remaining, status)) in TRIALS
        .into_iter()
        .flat_map(|trial| claim_inputs().into_iter().map(move |case| (trial, case)))
    {
        let clock = SeededClock::from_seed(4);
        let closed = AtomicUsize::new(0);
        let active = Arc::new(AtomicBool::new(false));
        let reading = active.clone();
        let frames = dependent_read(trial);
        let waits = frames.len() + 2;
        let mut device = Script::new(frames);
        device.on_receive = Some((4, Box::new(move || reading.store(true, Ordering::Relaxed))));
        let calls = Mutex::new(Vec::new());
        let link = IdleLink {
            route_calls: Some(&calls),
            waits: VecDeque::from(vec![(Duration::ZERO, device_hint(DEVICE_HINT)); waits]),
            claim_input: Some(ClaimInput {
                active,
                after_reply: true,
                fetched: false,
                remaining,
                data,
            }),
            ..IdleLink::new(&clock, &closed)
        };
        with_trial_model(
            trial,
            link,
            Arc::new(Flag::default()),
            None,
            |runner, storage| {
                let end = run_idle_prepared(
                    &device,
                    runner,
                    |link| {
                        assert_eq!(link.claim_input.as_ref().unwrap().remaining, 0);
                        link.close();
                    },
                    storage,
                )
                .unwrap();
                assert_eq!(end.stopped.cause, StopCause::DeviceEnd);
                assert_borrowed_read(trial, &calls);
                let writes = lock(&device.writes);
                if status == 0 {
                    assert_reply(
                        &writes,
                        4,
                        0,
                        if trial == trial::Trial::Two {
                            b"s"
                        } else {
                            &[1]
                        },
                    );
                } else {
                    assert_reply(&writes, 4, status, &[]);
                }
            },
        );
    }
}

#[test]
fn f95_read_retry_keeps_the_arrival_deadline_and_the_next_request_waits() {
    for trial in TRIALS {
        delayed_read(trial);
    }
}

fn delayed_read(trial: trial::Trial) {
    let clock = Arc::new(SeededClock::from_seed(4));
    let closed = AtomicUsize::new(0);
    let attempts = AtomicUsize::new(0);
    let active = Arc::new(AtomicBool::new(false));
    let reading = active.clone();
    let mut frames = dependent_read(trial);
    frames.push(frame(17, 5, 1, &[]));
    let waits = frames.len() + 2;
    let mut device = Script::new(frames);
    let arrival = Arc::new(Mutex::new(None));
    let record = arrival.clone();
    let arrival_clock = clock.clone();
    device.on_receive = Some((
        4,
        Box::new(move || {
            *lock(&record) = Some(arrival_clock.sample().unwrap().boot);
            reading.store(true, Ordering::Relaxed);
        }),
    ));
    let write_clock = clock.clone();
    let arrival_at_write = arrival.clone();
    device.on_write = Some((
        4,
        Box::new(move || {
            let arrival = lock(&arrival_at_write).unwrap();
            let elapsed = write_clock
                .sample()
                .unwrap()
                .boot
                .checked_duration_since(arrival);
            assert_eq!(elapsed, Some(Duration::from_millis(20_050)));
        }),
    ));
    let calls = Mutex::new(Vec::new());
    let link = IdleLink {
        route_calls: Some(&calls),
        waits: VecDeque::from(vec![(Duration::ZERO, device_hint(DEVICE_HINT)); waits]),
        late_read: Some(LateRead {
            active,
            device: &device,
            arrival: &arrival,
            attempts: &attempts,
            delay_reply: false,
            empty_receives: 0,
        }),
        ..IdleLink::new(&clock, &closed)
    };
    with_trial_model(
        trial,
        link,
        Arc::new(Flag::default()),
        None,
        |runner, storage| {
            let end = run_idle_prepared(&device, runner, IdleLink::close, storage).unwrap();
            assert_eq!(end.stopped.cause, StopCause::DeviceEnd);
            // Blocked first send, successful first hand-off, then four copies.
            assert_eq!(attempts.load(Ordering::Relaxed), 6);
            assert_borrowed_read(trial, &calls);
            let writes = lock(&device.writes);
            assert_reply(&writes, 4, -110, &[]);
            assert_reply(&writes, 5, -95, &[]);
        },
    );
}

fn assert_borrowed_read(trial: trial::Trial, calls: &Mutex<Vec<u32>>) {
    let pairs = match trial {
        trial::Trial::Fresh => return,
        trial::Trial::One => 2,
        trial::Trial::Two => 4,
    };
    assert_eq!(*lock(calls), [527, 533].repeat(pairs), "{trial:?}");
}

struct RegressOnAttest<'a>(&'a SeededClock);

impl Rng for RegressOnAttest<'_> {
    fn fill(&self, _out: &mut [u8]) -> Result<(), RngError> {
        self.0
            .regress(ClockKind::Boot, Duration::from_millis(10))
            .unwrap();
        Err(RngError::new())
    }
}

#[test]
fn f97c_last_sample_with_boot_doubt_replaces_a_held_error() {
    let clock = SeededClock::from_seed(4);
    clock.advance(Duration::from_secs(2)).unwrap();
    let closed = AtomicUsize::new(0);
    let link = IdleLink {
        waits: VecDeque::from([(Duration::ZERO, device_hint(DEVICE_HINT)); 3]),
        ..IdleLink::new(&clock, &closed)
    };
    let device = Script::new([frame(1, 2, 1, b"one\0")]);
    with_idle_owner(link, Arc::new(Flag::default()), |owner, _| {
        let random = RegressOnAttest(&clock);
        let runner = start(owner, model_config(UID), None, &random).unwrap();
        let end = run_idle(&device, runner, IdleLink::close).unwrap();
        assert_eq!(end.stopped.cause, StopCause::DeviceEnd);
        assert_reply(&lock(&device.writes), 2, -110, &[]);
    });
}

#[test]
fn f97h_destroy_reply_is_after_the_transport_closes() {
    let clock = SeededClock::from_seed(4);
    let closed = Arc::new(AtomicUsize::new(0));
    let link = IdleLink {
        waits: VecDeque::from([(Duration::ZERO, device_hint(DEVICE_HINT)); 2]),
        ..IdleLink::new(&clock, &closed)
    };
    let mut device = Script::new([frame(38, 2, 0, &[])]);
    let observed = closed.clone();
    device.on_write = Some((
        2,
        Box::new(move || {
            assert_eq!(observed.load(Ordering::Relaxed), 1);
        }),
    ));
    with_idle_owner(link, Arc::new(Flag::default()), |owner, random| {
        let runner = start(owner, model_config(UID), None, random).unwrap();
        let end = run_idle(&device, runner, IdleLink::close).unwrap();
        assert_eq!(end.stopped.cause, StopCause::Destroy);
        assert!(end.stopped.closing_clean);
        assert!(end.writes_accepted);
    });
    assert_reply(&lock(&device.writes), 2, 0, &[]);
}

#[test]
fn f98a_finished_writes_do_not_sample_time_after_close() {
    for phase in ["claimed", "writing", "failed", "failed replacement"] {
        let clock = SeededClock::from_seed(4);
        let closed = AtomicUsize::new(0);
        let stop = Arc::new(Flag::default());
        let link = IdleLink {
            waits: VecDeque::from([(Duration::ZERO, device_hint(DEVICE_HINT)); 2]),
            ..IdleLink::new(&clock, &closed)
        };
        let uid = if phase == "failed replacement" {
            UID + 1
        } else {
            UID
        };
        let mut device = Script::new([frame_for(1, 2, 1, uid, b"one\0")]);
        if phase.starts_with("failed") {
            device.short = Some(2);
        }
        if phase == "writing" {
            let stop = stop.clone();
            device.on_write = Some((2, Box::new(move || stop.fire())));
        }
        let observe = |event| {
            if phase == "claimed" && matches!(event, Submission::Claim) {
                stop.fire();
            }
        };
        with_idle_owner(link, stop.clone(), |owner, random| {
            let mut runner = start(owner, model_config(UID), None, random).unwrap();
            runner.observe.0 = Some(&observe);
            let ended = run_idle(&device, runner, |link| {
                link.close();
                // The first sample from now on would be a terminal fault.
                link.clock.set_failing(ClockKind::Boot, true);
            })
            .unwrap();
            assert!(ended.stopped.closing_clean, "{phase}: {ended:?}");
            assert_eq!(ended.stopped.error, None, "{phase}");
            assert_eq!(
                ended.stopped.cause,
                if phase.starts_with("failed") {
                    StopCause::UnacceptedWrite
                } else {
                    StopCause::Signal
                },
                "{phase}"
            );
            assert_eq!(ended.writes_accepted, !phase.starts_with("failed"));
            assert_eq!(lock(&device.writes).len(), 2);
        });
    }
}

#[test]
fn f98a_finished_arrival_refusals_do_not_sample_time_after_close() {
    for short in [false, true] {
        check_finished_arrival_refusals(short, !short);
    }
}

#[test]
fn f98a_signal_during_a_short_arrival_refusal_write_keeps_precedence() {
    check_finished_arrival_refusals(true, true);
}

fn check_finished_arrival_refusals(short: bool, signal_on_write: bool) {
    let combined = short && signal_on_write;
    let mut cases = vec![
        (vec![frame(1, 2, 1, b"one\0")], 2, -110),
        (
            vec![
                frame(1, 2, 1, b"one\0"),
                frame(14, 3, 2, &[0; 8]),
                frame(15, 4, 2, &read_body(1, 0, 1)),
            ],
            4,
            -110,
        ),
    ];
    if !combined {
        cases.push((vec![frame(15, 2, 2, &read_body(99, 0, 1))], 2, -116));
    }
    for (mut frames, id, status) in cases {
        let clock = Arc::new(SeededClock::from_seed(4));
        let closed = AtomicUsize::new(0);
        let signal = Arc::new(Flag::default());
        let link = IdleLink {
            waits: VecDeque::from([(Duration::ZERO, device_hint(DEVICE_HINT)); 4]),
            ..IdleLink::new(&clock, &closed)
        };
        if combined {
            frames.push(frame(17, id + 1, 1, &[]));
        }
        let mut device = Script::new(frames);
        let arrival_clock = clock.clone();
        device.on_receive = Some((
            id,
            Box::new(move || {
                let near_end = BootInstant::from_nanos(u64::MAX - 10_000_000_000);
                let now = arrival_clock.boot().unwrap();
                arrival_clock
                    .suspend(near_end.checked_duration_since(now).unwrap())
                    .unwrap();
            }),
        ));
        if short {
            device.short = Some(id);
        }
        if signal_on_write {
            let signal = signal.clone();
            device.on_write = Some((id, Box::new(move || signal.fire())));
        }
        with_idle_owner(link, signal, |owner, random| {
            let runner = start(owner, model_config(UID), None, random).unwrap();
            let ended = run_idle(&device, runner, |link| {
                link.close();
                link.clock.set_failing(ClockKind::Boot, true);
            })
            .unwrap();
            assert_eq!(
                ended.stopped.cause,
                if signal_on_write {
                    StopCause::Signal
                } else {
                    StopCause::UnacceptedWrite
                },
                "id {id}, status {status}, short {short}, signal {signal_on_write}: {ended:?}"
            );
            assert!(ended.stopped.closing_clean);
            assert_eq!(ended.stopped.error, None);
            assert_eq!(ended.writes_accepted, !short);
        });
        assert_eq!(closed.load(Ordering::Relaxed), 1);
        assert_eq!(lock(&device.frames).len(), usize::from(combined));
        let writes = lock(&device.writes);
        assert_eq!(writes.len(), usize::try_from(id).unwrap());
        assert_reply(&writes, id, status, &[]);
    }
}

#[test]
fn f97e_failed_original_write_is_not_an_owner_refusal() {
    let clock = SeededClock::from_seed(4);
    let closed = AtomicUsize::new(0);
    let link = IdleLink::new(&clock, &closed);
    with_idle_owner(link, Arc::new(Flag::default()), |owner, random| {
        let mut runner = start(owner, model_config(UID), None, random).unwrap();
        runner.close_transport = Some(IdleLink::close);
        let ingress = runner.arrive(RequestId(2)).unwrap();
        let caller = runner.attest(Attestation::FuseUid { uid: UID }).unwrap();
        let node = runner.root();
        runner.answer(
            Envelope {
                binding: BINDING,
                ingress,
                extensions: ironafs_vfs::Extensions::new(),
            },
            Direct::Access {
                caller: &caller,
                node,
                mask: ironafs_vfs::AccessMask::from_bits(ironafs_vfs::AccessMask::WRITE).unwrap(),
            },
        );
        assert!(runner.check(Held::Answer).is_ok());
        runner.settle(Settled::NotAccepted);
        assert_eq!(runner.stopped(), None);
        assert_eq!(runner.end(), LoopStep::Stop(StopCause::DriverFailure));
    });
}

#[test]
fn f97c_an_already_latched_stop_takes_no_further_request() {
    let clock = SeededClock::from_seed(4);
    let closed = AtomicUsize::new(0);
    let link = IdleLink {
        waits: VecDeque::from([(
            Duration::ZERO,
            WaitMount::Ready {
                device: DEVICE_HINT,
                udp: MountEvents::default(),
                stop_byte: true,
            },
        )]),
        advance_on_close: Duration::from_secs(21),
        ..IdleLink::new(&clock, &closed)
    };
    let device = Script::new([frame(1, 2, 1, b"one\0")]);
    with_idle_owner(link, Arc::new(Flag::default()), |owner, random| {
        let mut runner = start(owner, model_config(UID), None, random).unwrap();
        assert_eq!(
            runner.idle(IdleProbe::First),
            LoopStep::Stop(StopCause::Signal)
        );
        // Exercise the defensive arrival refusal as well as the normal loop,
        // which never asks for another frame once it observes that stop.
        assert_eq!(runner.arrive(RequestId(2)).unwrap_err(), VfsError::Stale);
        let ended = run_idle(&device, runner, IdleLink::close).unwrap();
        assert_eq!(ended.stopped.cause, StopCause::Signal);
        assert_eq!(ended.stopped.error, None);
    });
    assert_eq!(closed.load(Ordering::Relaxed), 1);
    assert_eq!(lock(&device.frames).len(), 2);
    assert_eq!(lock(&device.writes).len(), 0);
}

#[test]
fn f97c_adapter_keeps_the_cause_selected_before_the_stop_hook() {
    for before in [false, true] {
        let clock = SeededClock::from_seed(4);
        let closed = AtomicUsize::new(0);
        let watch = Arc::new(Flag::default());
        let link = IdleLink {
            waits: VecDeque::from([(Duration::ZERO, device_hint(DEVICE_HINT)); 2]),
            ..IdleLink::new(&clock, &closed)
        };
        let mut device = Script::new([frame(38, 2, 0, &[])]);
        let signal = watch.clone();
        if before {
            device.on_receive = Some((2, Box::new(move || signal.fire())));
        } else {
            device.on_stopping = Some(Box::new(move || signal.fire()));
        }
        with_idle_owner(link, watch, |owner, random| {
            let runner = start(owner, model_config(UID), None, random).unwrap();
            let end = run_idle(&device, runner, IdleLink::close).unwrap();
            assert_eq!(
                end.stopped.cause,
                if before {
                    StopCause::Signal
                } else {
                    StopCause::Destroy
                }
            );
            assert_eq!(crate::mount::direct_exit(end).is_ok(), !before);
            assert_eq!(
                owner.stopped(),
                Some(if before {
                    OwnerStop::Signal
                } else {
                    OwnerStop::Shutdown
                })
            );
        });
        assert_eq!(closed.load(Ordering::Relaxed), 1);
        assert_reply(&lock(&device.writes), 2, 0, &[]);
    }
}

#[test]
fn f97c_first_ordinary_cause_chooses_the_owed_error() {
    for later in [
        StopCause::DeviceEnd,
        StopCause::ReceiveError,
        StopCause::Destroy,
        StopCause::RefusedInit,
        StopCause::UnacceptedWrite,
        StopCause::OwnerRefusal,
        StopCause::DriverFailure,
        StopCause::Signal,
        StopCause::WaitFailure,
    ] {
        let clock = SeededClock::from_seed(4);
        let closed = AtomicUsize::new(0);
        let watch = Arc::new(Flag::default());
        let link = IdleLink::new(&clock, &closed);
        with_idle_owner(link, watch.clone(), |owner, random| {
            let mut runner = start(owner, model_config(UID), None, random).unwrap();
            runner.close_transport = Some(IdleLink::close);
            runner.arrive(RequestId(2)).unwrap();
            watch.fire();
            let ended = runner.stop(StopCause::first(runner.stopped(), later));
            assert_eq!(ended.cause, StopCause::Signal);
            assert_eq!(ended.error, Some(VfsError::Interrupted));
        });
    }
}

#[test]
fn f97c_core_local_refusal_turns_before_checking() {
    for held in [Held::Answer, Held::Error] {
        let clock = SeededClock::from_seed(4);
        let closed = AtomicUsize::new(0);
        let activate = Arc::new(AtomicBool::new(false));
        let link = IdleLink {
            claim_input: Some(ClaimInput {
                active: activate.clone(),
                after_reply: false,
                fetched: false,
                // A turn starting with fresh receive evidence reads one batch.
                remaining: ironafs_rx::machine::READ_BATCH + 1,
                data: Err(io::ErrorKind::ConnectionRefused),
            }),
            ..IdleLink::new(&clock, &closed)
        };
        with_idle_owner(link, Arc::new(Flag::default()), |owner, random| {
            let mut runner = start(owner, model_config(UID), None, random).unwrap();
            runner.close_transport = Some(|link| {
                assert_eq!(link.claim_input.as_ref().unwrap().remaining, 1);
                link.close();
            });
            let ingress = runner.arrive(RequestId(2)).unwrap();
            if held == Held::Answer {
                let caller = runner.attest(Attestation::FuseUid { uid: UID }).unwrap();
                let node = runner.root();
                let answer = runner.answer(
                    Envelope {
                        binding: BINDING,
                        ingress,
                        extensions: ironafs_vfs::Extensions::new(),
                    },
                    Direct::Access {
                        caller: &caller,
                        node,
                        mask: ironafs_vfs::AccessMask::from_bits(ironafs_vfs::AccessMask::WRITE)
                            .unwrap(),
                    },
                );
                assert!(matches!(answer.outcome, Err(VfsError::ReadOnly)));
            }
            activate.store(true, Ordering::Relaxed);
            if held == Held::Error {
                assert_eq!(runner.turn(), LoopStep::Continue);
            }
            assert_eq!(runner.check(held), Ok(None));
            runner.stop(StopCause::Signal);
        });
    }
}

#[test]
fn f97c_f97d_stop_checks_time_after_close_and_closes_once() {
    for (cause, close_delay, expected) in [
        (StopCause::Signal, Duration::ZERO, VfsError::Interrupted),
        (
            StopCause::Signal,
            Duration::from_secs(20),
            VfsError::TimedOut,
        ),
        (StopCause::OwnerRefusal, Duration::ZERO, VfsError::Stale),
    ] {
        let clock = SeededClock::from_seed(4);
        let closed = AtomicUsize::new(0);
        let link = IdleLink {
            advance_on_close: close_delay,
            ..IdleLink::new(&clock, &closed)
        };
        with_idle_owner(link, Arc::new(Flag::default()), |owner, random| {
            let mut runner = start(owner, model_config(UID), None, random).unwrap();
            runner.close_transport = Some(IdleLink::close);
            runner.arrive(RequestId(2)).unwrap();
            let stopped = runner.stop(cause);
            assert_eq!(stopped.error, Some(expected));
            assert_eq!(stopped.cause, cause);
            assert_eq!(runner.stop(StopCause::ClockFailed), stopped);
            assert_eq!(closed.load(Ordering::Relaxed), 1);
        });
    }
}

#[test]
fn f96a_clock_fault_inside_closing_vetoes_the_owed_error() {
    for kind in [ClockKind::Boot, ClockKind::Awake, ClockKind::Wall] {
        let clock = SeededClock::from_seed(4);
        let closed = AtomicUsize::new(0);
        let link = IdleLink::new(&clock, &closed);
        with_idle_owner(link, Arc::new(Flag::default()), |owner, random| {
            let mut runner = start(owner, model_config(UID), None, random).unwrap();
            runner.close_transport = Some(IdleLink::close);
            runner.arrive(RequestId(2)).unwrap();
            clock.set_failing(kind, true);
            let stopped = runner.stop(StopCause::Signal);
            assert_eq!(stopped.cause, StopCause::ClockFailed);
            assert!(!stopped.closing_clean);
            assert_eq!(stopped.error, None);
            assert_eq!(closed.load(Ordering::Relaxed), 1);
            clock.set_failing(kind, false);
            assert_eq!(runner.stop(StopCause::Signal), stopped);
        });
    }
}

#[derive(Debug, PartialEq, Eq)]
struct ModelCall {
    opcode: u32,
    connection: u32,
    ids: Vec<(u32, u32, u32)>,
}

struct KindTraceLink<'a> {
    link: ModelLink,
    clock: &'a SeededClock,
    calls: &'a Mutex<Vec<ModelCall>>,
    kind_calls: usize,
    silence: Vec<usize>,
    slow: Option<usize>,
    doubtful: &'a [usize],
    receive_delay: Option<Duration>,
    doubtful_reply: bool,
    distinct_ids: bool,
    funding: Option<(&'a Account, &'a std::cell::RefCell<Vec<usize>>)>,
}

impl Datagram for KindTraceLink<'_> {
    fn receive(&mut self, bytes: &mut [u8]) -> Io<Received> {
        if let Some(delay) = self.receive_delay.take() {
            self.clock.advance(delay).unwrap();
        }
        let reply = self.link.receive(bytes);
        if self.distinct_ids
            && let Io::Accepted(received) = reply
        {
            let bytes = &mut bytes[..received.len];
            // Give two names one id, and another name the same vnode with
            // a different uniquifier. The names and hash chains stay intact.
            for (name, unique) in [(b"one\0".as_slice(), 7_u32), (b"sub\0", 8), (b"back\0", 7)] {
                if let Some(at) = bytes.windows(name.len()).position(|part| part == name) {
                    bytes[at - 8..at - 4].copy_from_slice(&4_u32.to_be_bytes());
                    bytes[at - 4..at].copy_from_slice(&unique.to_be_bytes());
                }
            }
        }
        if self.doubtful_reply
            && let Io::Accepted(received) = reply
        {
            self.doubtful_reply = false;
            assert_eq!(received.peer, ENDPOINTS[1]);
            let header = Header::decode(bytes.first_chunk().unwrap()).unwrap();
            assert_eq!(header.sequence, 1);
            // Change status w0, leaving the completed reply's frame and both counts intact.
            let status_word = &mut bytes[HEADER_SIZE + 4..HEADER_SIZE + 8];
            assert_eq!(status_word, &1_u32.to_be_bytes());
            status_word.fill(0);
        }
        reply
    }

    fn send(&mut self, local: Local, peer: Peer, bytes: &[u8]) -> Io<()> {
        if let Some(raw) = bytes.first_chunk::<HEADER_SIZE>()
            && let Ok(header) = Header::decode(raw)
            && header.starts_incoming()
        {
            let body = &bytes[HEADER_SIZE..];
            let opcode = u32::from_be_bytes(body[..4].try_into().unwrap());
            let kinds = opcode == 65_536;
            let ids = if kinds {
                let (ids, tail) = body[8..].as_chunks::<12>();
                assert_eq!(tail, []);
                assert_eq!(
                    ids.len(),
                    u32::from_be_bytes(body[4..8].try_into().unwrap()) as usize
                );
                ids.iter()
                    .map(|id| {
                        (
                            u32::from_be_bytes(id[0..4].try_into().unwrap()),
                            u32::from_be_bytes(id[4..8].try_into().unwrap()),
                            u32::from_be_bytes(id[8..12].try_into().unwrap()),
                        )
                    })
                    .collect()
            } else {
                Vec::new()
            };
            lock(self.calls).push(ModelCall {
                opcode,
                connection: header.connection,
                ids,
            });
            if kinds {
                self.kind_calls += 1;
                if let Some((account, charges)) = self.funding {
                    charges.borrow_mut().push(account.reserved());
                }
                if self.silence.contains(&self.kind_calls) {
                    self.receive_delay = Some(Duration::from_secs(1));
                    return Io::Accepted(());
                }
                if self.slow == Some(self.kind_calls) {
                    self.receive_delay = Some(Duration::from_millis(750));
                }
                self.doubtful_reply = self.doubtful.contains(&self.kind_calls);
                if self.distinct_ids {
                    // The fixture models these two incarnations with its
                    // existing file and directory status records.
                    let mut request = bytes.to_vec();
                    for id in request[HEADER_SIZE + 8..].as_chunks_mut::<12>().0 {
                        if id[8..12] == 8_u32.to_be_bytes() {
                            id[4..8].copy_from_slice(&31_u32.to_be_bytes());
                        }
                        id[8..12].copy_from_slice(&1_u32.to_be_bytes());
                    }
                    return self.link.send(local, peer, &request);
                }
            }
        }
        self.link.send(local, peer, bytes)
    }
}

#[test]
fn f76_f80_f87_nested_model_pages_measure_calls_and_recover_after_one_silence() {
    for drop_first in [false, true] {
        let mut models = Models::new().unwrap();
        models.add_kind_workload().unwrap();
        let clock = SeededClock::from_seed(4);
        let random = SeededRng::new(21);
        let calls = Mutex::new(Vec::new());
        let account = Account::new(ironafs_budget::PROCESS_BYTES);
        let charges = std::cell::RefCell::new(Vec::new());
        let link = KindTraceLink {
            link: ModelLink::new(models),
            clock: &clock,
            calls: &calls,
            kind_calls: 0,
            silence: if drop_first { vec![1] } else { Vec::new() },
            slow: None,
            doubtful: &[],
            receive_delay: None,
            doubtful_reply: false,
            distinct_ids: false,
            funding: Some((&account, &charges)),
        };
        let cell = CellName::new(b"model.invalid").unwrap();
        let script = Script::new([
            frame(1, 2, 1, b"kinds\0"),
            frame(27, 3, 2, &[0; 8]),
            frame(28, 4, 2, &read_body(1, 0, 4096)),
            frame(28, 5, 2, &read_body(1, 65_600, 2048)),
            frame(28, 6, 2, &read_body(1, 65_664, 4096)),
            frame(3, 7, 2, &[0; 16]),
        ]);
        with_owner(link, &cell, &clock, &random, |owner| {
            let mut owner = owner
                .with_allowed_endpoints(&ENDPOINTS)
                .with_safety(&account)
                .unwrap();
            let fixed = account.reserved();
            assert_eq!(
                run(
                    &script,
                    &mut start(&mut owner, model_config(UID), None, &random).unwrap()
                )
                .unwrap()
                .stopped
                .cause,
                StopCause::DeviceEnd,
            );
            // The request consists of an opcode, a count and 32 three-word fids.
            let request_bytes = (2 + 32 * 3) * size_of::<u32>();
            assert!(
                charges
                    .borrow()
                    .iter()
                    .all(|&charge| charge - fixed == 2 * RX_LIVE_SLOT + request_bytes)
            );
            assert_eq!(owner.outgoing_counts().request_retransmits, 0);
            Ok(())
        })
        .unwrap();
        let writes = lock(&script.writes);
        let payload = |id| {
            let reply = writes.iter().find(|reply| word64(reply, 8) == id).unwrap();
            assert_eq!(&reply[4..8], &[0; 4], "request {id}");
            &reply[16..]
        };
        for (id, count) in [(4, 128), (5, 64), (6, 0)] {
            let bytes = payload(id);
            assert_eq!(bytes.len(), count * 32);
            for entry in bytes.as_chunks::<32>().0 {
                assert_eq!(
                    &entry[20..24],
                    &(if drop_first && id == 4 { 0_u32 } else { 8 }).to_le_bytes()
                );
            }
        }
        let calls = lock(&calls);
        let batches: Vec<_> = calls.iter().filter(|call| call.opcode == 65_536).collect();
        let expected = if drop_first { 3 } else { 6 };
        assert_eq!(batches.len(), expected);
        assert!(batches.iter().all(|call| call.ids.len() == 32));
        assert_eq!(batches[0].connection == batches[1].connection, !drop_first);
        let opcodes: Vec<_> = calls.iter().map(|call| call.opcode).collect();
        eprintln!("drop_first={drop_first} model RPCs: {opcodes:?}");
        assert_eq!(
            &opcodes[opcodes.len() - 7..],
            &[527, 533, FETCH_STATUS, FETCH_DATA, 527, 533, FETCH_STATUS]
        );
        assert_attrs(&writes, 7, false, 2, 6144, 0o40755);
    }
}

#[test]
fn f77_f86_only_completed_clean_page_clears_first_silence() {
    for complete in [false, true] {
        let calls = repeated_kind_pages(
            vec![1, if complete { 6 } else { 3 }],
            (!complete).then_some(2),
            &[],
            &[
                [0; 4],
                if complete { [8; 4] } else { [8, 0, 0, 0] },
                [0; 4],
                if complete { [8; 4] } else { [0; 4] },
            ],
        );
        assert_eq!(calls.len(), if complete { 10 } else { 3 });
    }
}

#[test]
fn f77_doubtful_batches_clear_silence_only_beside_clean_batches() {
    for (doubtful, intervening, following, count) in [
        (&[2, 3, 4, 5][..], [0; 4], [0; 4], 6),
        (&[5][..], [8, 8, 8, 0], [8; 4], 10),
    ] {
        // The same endpoint stays eligible for the four intervening batches
        // and the next silence. The final listing reveals whether it skips.
        let calls = repeated_kind_pages(
            vec![1, 6],
            None,
            doubtful,
            &[[0; 4], intervening, [0; 4], following],
        );
        assert_eq!(calls.len(), count);
    }
}

#[test]
fn f82_doubtful_decode_leaves_later_batches_on_the_same_link() {
    let calls = repeated_kind_pages(Vec::new(), None, &[1], &[[0, 8, 8, 8]]);
    assert_eq!(calls.len(), 4);
    assert!(
        calls
            .iter()
            .all(|call| call.connection == calls[0].connection)
    );
}

#[track_caller]
fn repeated_kind_pages(
    silence: Vec<usize>,
    slow: Option<usize>,
    doubtful: &[usize],
    expected_kinds: &[[u32; 4]],
) -> Vec<ModelCall> {
    let mut models = Models::new().unwrap();
    models.add_kind_workload().unwrap();
    let clock = SeededClock::from_seed(4);
    let random = SeededRng::new(21);
    let calls = Mutex::new(Vec::new());
    let link = KindTraceLink {
        link: ModelLink::new(models),
        clock: &clock,
        calls: &calls,
        kind_calls: 0,
        silence,
        slow,
        doubtful,
        receive_delay: None,
        doubtful_reply: false,
        distinct_ids: false,
        funding: None,
    };
    let cell = CellName::new(b"model.invalid").unwrap();
    let pages = (4..).zip(expected_kinds);
    let script = Script::new(
        [frame(1, 2, 1, b"kinds\0"), frame(27, 3, 2, &[0; 8])]
            .into_iter()
            .chain(
                pages
                    .clone()
                    .map(|(id, _)| frame(28, id, 2, &read_body(1, 0, 4096))),
            ),
    );
    with_owner(link, &cell, &clock, &random, |owner| {
        let mut owner = owner.with_allowed_endpoints(&ENDPOINTS);
        run(
            &script,
            &mut start(&mut owner, model_config(UID), None, &random).unwrap(),
        )
        .unwrap();
        Ok(())
    })
    .unwrap();
    let writes = lock(&script.writes);
    for (id, kinds) in pages {
        let reply = writes.iter().find(|reply| word64(reply, 8) == id).unwrap();
        assert_eq!(&reply[4..8], &[0; 4], "request {id}");
        let (entries, tail) = reply[16..].as_chunks::<32>();
        assert_eq!(entries.len(), 128, "request {id}");
        assert_eq!(tail, []);
        for (batch, kind) in entries.as_chunks::<32>().0.iter().zip(kinds) {
            for entry in batch {
                assert_eq!(&entry[20..24], &kind.to_le_bytes(), "request {id}");
            }
        }
    }
    calls
        .into_inner()
        .unwrap()
        .into_iter()
        .filter(|call| call.opcode == 65_536)
        .collect()
}

#[test]
fn f73_f75_f81_crossed_model_page_uses_target_objects_without_crossing_names() {
    for distinct_ids in [false, true] {
        let models = Models::two_volumes().unwrap();
        let clock = SeededClock::from_seed(4);
        let random = SeededRng::new(21);
        let calls = Mutex::new(Vec::new());
        let link = KindTraceLink {
            link: ModelLink::new(models),
            clock: &clock,
            calls: &calls,
            kind_calls: 0,
            silence: Vec::new(),
            slow: None,
            doubtful: &[],
            receive_delay: None,
            doubtful_reply: false,
            distinct_ids,
            funding: None,
        };
        let cell = CellName::new(b"model.invalid").unwrap();
        let script = Script::new([
            frame(1, 2, 1, b"left\0"),
            frame(1, 3, 2, b"enter\0"),
            frame(27, 4, 3, &[0; 8]),
            frame(28, 5, 3, &read_body(1, 0, 4096)),
            frame(28, 6, 3, &read_body(1, 65_541, 4096)),
        ]);
        with_owner(link, &cell, &clock, &random, |owner| {
            let mut owner = owner.with_allowed_endpoints(&ENDPOINTS);
            run(
                &script,
                &mut start(
                    &mut owner,
                    model_config(UID),
                    Some(crate::model::SECOND_VOLUME.as_bytes()),
                    &random,
                )
                .unwrap(),
            )
            .unwrap();
            Ok(())
        })
        .unwrap();
        let writes = lock(&script.writes);
        let page = writes.iter().find(|reply| word64(reply, 8) == 5).unwrap();
        assert_eq!(&page[4..8], &[0; 4]);
        let (entries, tail) = page[16..].as_chunks::<32>();
        assert_eq!(tail, []);
        assert_eq!(
            entries
                .iter()
                .map(|entry| (
                    std::str::from_utf8(&entry[24..])
                        .unwrap()
                        .trim_end_matches('\0'),
                    u32::from_le_bytes(entry[20..24].try_into().unwrap()),
                ))
                .collect::<Vec<_>>(),
            [
                ("one", 8),
                ("sub", 4),
                ("back", if distinct_ids { 8 } else { 0 }),
                ("empty", 4),
                ("many", 4)
            ],
        );
        assert_reply(&writes, 6, 0, &[]);
        let calls = lock(&calls);
        let batches: Vec<_> = calls.iter().filter(|call| call.opcode == 65_536).collect();
        assert_eq!(batches.len(), 1);
        assert_eq!(
            batches[0].ids,
            if distinct_ids {
                [
                    (0x2000_000c, 4, 7),
                    (0x2000_000c, 4, 8),
                    (0x2000_000c, 4, 7),
                    (0x2000_000c, 3, 1),
                    (0x2000_000c, 5, 1),
                ]
            } else {
                [4, 31, 32, 3, 5].map(|node| (0x2000_000c, node, 1))
            }
        );
        eprintln!(
            "crossed page RPCs: {:?}",
            calls.iter().map(|call| call.opcode).collect::<Vec<_>>()
        );
    }
}

#[test]
fn funded_idle_loop_replies_and_closes_at_the_account_ceiling() {
    let clock = SeededClock::from_seed(4);
    let closed = AtomicUsize::new(0);
    let random = SeededRng::new(9);
    let cell = CellName::new(b"model.invalid").unwrap();
    let account = Account::new(ironafs_budget::PROCESS_BYTES);
    let waits = (0..7)
        .map(|_| (Duration::ZERO, device_hint(DEVICE_HINT)))
        .collect();
    let link = IdleLink {
        waits,
        ..IdleLink::new(&clock, &closed)
    };
    with_owner(link, &cell, &clock, &random, |owner| {
        let owner = owner
            .with_allowed_endpoints(&ENDPOINTS)
            .with_idle_service(Arc::new(Flag::default()))
            .unwrap();
        let (mut owner, storage) = prepare(owner, &account).unwrap();
        let runner = start(&mut owner, model_config(UID), None, &random).unwrap();
        let reserved = account.reserved();
        let device = Script::new([
            frame(18, 8, 1, &release_body(19)),
            frame(29, 9, 1, &release_body(20)),
            frame(2, 10, 1, &1_u64.to_le_bytes()),
            frame(36, 11, 1, &10_u64.to_le_bytes()),
            frame(4095, 12, 1, &[]),
            frame(38, 13, 1, &[]),
        ]);
        let ordinary = account.reserve(account.ceiling() - reserved).unwrap();
        let ended = run_idle_prepared(&device, runner, IdleLink::close, storage).unwrap();
        assert_eq!(ended.stopped.cause, StopCause::Destroy);
        assert!(ended.stopped.closing_clean);
        assert!(ended.writes_accepted);
        let writes = lock(&device.writes);
        assert_reply(&writes, 8, 0, &[]);
        assert_reply(&writes, 9, 0, &[]);
        assert_reply(&writes, 12, -95, &[]);
        assert_reply(&writes, 13, 0, &[]);
        assert!(
            !writes
                .iter()
                .any(|reply| matches!(word64(reply, 8), 10 | 11))
        );
        drop(owner);
        assert_eq!(account.reserved(), ordinary.bytes());
        drop(ordinary);
        Ok(())
    })
    .unwrap();
    assert_eq!(closed.load(Ordering::Relaxed), 1);
    assert_eq!(account.reserved(), 0);
    assert_eq!(account.faults(), 0);
}

#[test]
#[cfg(target_pointer_width = "64")]
fn startup_refuses_each_network_reservation_and_returns_driver_charges() {
    let clock = SeededClock::from_seed(4);
    let random = SeededRng::new(9);
    // Usable layout for the one-reader sponsored mount on 64-bit targets.
    let driver = 1_052_672 + 32_768 + 16 + 49_152;
    let mut required = driver;
    for bytes in [632_320, 5_632, 1_081_344] {
        required += bytes;
        let account = Account::new(required - 1);
        let link = ModelLink::new(Models::new().unwrap());
        super::with_model_owner(link, &clock, &random, |owner| {
            assert!(matches!(prepare(owner, &account), Err(VfsError::Busy)));
            Ok(())
        })
        .unwrap();
        assert_eq!(account.reserved(), 0);
        assert_eq!(account.faults(), 0);
    }
    let account = Account::new(required);
    let link = ModelLink::new(Models::new().unwrap());
    super::with_model_owner(link, &clock, &random, |owner| {
        let prepared = prepare(owner, &account).unwrap();
        assert_eq!(account.reserved(), required);
        drop(prepared);
        Ok(())
    })
    .unwrap();
    assert_eq!(account.reserved(), 0);
}

#[test]
fn network_exhaustion_maps_to_the_same_terminal_cause_in_both_directions() {
    assert_eq!(
        super::stop_cause(OwnerStop::NetworkExhausted),
        StopCause::NetworkExhausted
    );
    assert_eq!(
        super::owner_cause(StopCause::NetworkExhausted),
        OwnerStop::NetworkExhausted
    );
    assert!(StopCause::NetworkExhausted.terminal());
}

#[cfg(all(target_os = "linux", target_env = "gnu"))]
pub(in crate::mount) fn serve_kernel_trial(
    device: &dyn Device,
    route_calls: &Mutex<Vec<u32>>,
    poll: &mut dyn FnMut(i64) -> io::Result<WaitMount>,
) -> DirectEnded {
    let clock = SeededClock::from_seed(4);
    let closed = AtomicUsize::new(0);
    let link = IdleLink {
        poll: Some(poll),
        route_calls: Some(route_calls),
        ..IdleLink::new(&clock, &closed)
    };
    let ended = with_trial_model(
        trial::Trial::One,
        link,
        Arc::new(Flag::default()),
        None,
        |runner, storage| run_idle_prepared(device, runner, IdleLink::close, storage).unwrap(),
    );
    assert_eq!(closed.load(Ordering::Relaxed), 1);
    ended
}
