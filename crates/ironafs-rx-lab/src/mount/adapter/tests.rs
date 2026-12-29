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

use ironafs_client::{Io, Received};
use ironafs_fuse::{Opcode, driver::EndReason};
use ironafs_rx::{
    Peer,
    machine::Local,
    packet::{HEADER_SIZE, Header},
};
use ironafs_test_support::{SeededClock, SeededRng, lock};
use ironafs_time::{ClockKind, RngError};

use super::*;
use crate::{
    model::Models,
    mount::tests::{UID, frame_for, init},
};

#[derive(Default)]
struct Script {
    frames: Mutex<VecDeque<Vec<u8>>>,
    writes: Mutex<Vec<Vec<u8>>>,
    short: Option<u64>,
    on_receive: Option<(u64, Box<dyn Fn() + Send + Sync>)>,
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
        out[..bytes.len()].copy_from_slice(&bytes);
        Ok(bytes.len())
    }

    fn send(&self, bytes: &[u8]) -> io::Result<usize> {
        lock(&self.writes).push(bytes.to_vec());
        Ok(bytes.len() - usize::from(self.short == Some(word64(bytes, 8))))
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

fn scripted(device: &Script, clock: &dyn Clock, random: &dyn Rng) -> Result<Ended, DriverError> {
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
        assert_eq!(run(&script, &mut runner).unwrap().reason, EndReason::Eof);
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
    assert_eq!(ended.reason, EndReason::Destroy);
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
    let witness = Script::new([frame(3, 9, 1, &[0; 16])]);
    let clock = SeededClock::from_seed(4);
    let random = SeededRng::new(9);
    with_model_owner(
        ModelLink::new(Models::new().unwrap()),
        &clock,
        &random,
        |owner| {
            let mut runner = start(owner, model_config(UID), None, &random).unwrap();
            assert!(matches!(
                run(&script, &mut runner),
                Err(DriverError::ShortSend {
                    expected: 144,
                    written: 143
                })
            ));
            assert_eq!(runner.arrive(RequestId(8)).unwrap_err(), VfsError::Stale);
            // The new loop sends INIT then sees the real runner's end flag.
            assert_eq!(
                run(&witness, &mut runner).unwrap().reason,
                EndReason::CoreStopped
            );
            assert_eq!(lock(&script.frames).len(), 1);
            assert_eq!(lock(&witness.frames).len(), 1);
            assert_attrs(&lock(&script.writes), 2, true, 2, 1, 0o100_644);
            Ok(())
        },
    )
    .unwrap();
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
            assert_eq!(core.check(Held::Answer), Ok(()));
            core.settle(Settled::Accepted { entries: 0 });
            assert!(!core.end());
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
            let mut owner = owner.with_allowed_endpoints(&ENDPOINTS);
            assert_eq!(
                run(
                    &script,
                    &mut start(&mut owner, model_config(UID), None, &random).unwrap()
                )
                .unwrap()
                .reason,
                EndReason::Eof,
            );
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
            &[527, 533, 132, 65_537, 527, 533, 132]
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
