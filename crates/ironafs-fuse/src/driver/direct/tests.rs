// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Direct-loop ordering and FUSE replies on an in-process device.

use std::collections::{BTreeMap, VecDeque};
use std::io;
use std::sync::{Arc, Mutex};

use ironafs_test_support::{Flag, ScriptedCore, SeededClock, lock};
use ironafs_time::{Clock, WallTime};
use ironafs_vfs::{
    Attributes, DirectoryEntry, EntryName, IgnoredExtensions, Listing, Mode, Name, NodeKind,
    ReadData, Reply as VfsReply,
};

use super::*;
use crate::driver::driver_support::{
    access_frame, default_init_frame, destroy_frame, forget_frame, frame, getattr_frame,
    init_frame, interrupt_frame, lookup_frame, make_attrs, open_frame, opendir_frame,
    parse_dirents, read_frame, readdir_frame, readlink_frame, release_frame, releasedir_frame,
    reply_header, statfs_frame, statx_frame,
};

use crate::reply::HEADER_SIZE;
use crate::request::{FrameError, Request};

const UID: u32 = 1_000;
const FILE: u64 = 8;
const DIR: u64 = 9;

#[derive(Debug, PartialEq, Eq)]
enum Event {
    Receive,
    Idle(IdleProbe),
    Close(StopCause),
    Arm,
    Turn,
    Write(u64),
    Ready(u32),
    Arrive(u64),
    Attest(u32),
    Answer(u64),
    ReadLink(NodeId),
    Handle(NodeId),
    Budget(u32),
    Kinds(usize),
    Check(Held),
    Settle(Settled),
    Forget(NodeId, u64),
    Release(HandleKind, NodeId),
    End,
}

#[derive(Clone, Copy, Debug)]
enum WriteFault {
    Error(i32),
    Interrupted,
    Short,
    Long,
}

struct TestDevice {
    terminal_address: Option<usize>,
    pending: Mutex<VecDeque<io::Result<Vec<u8>>>>,
    replies: Mutex<Vec<Vec<u8>>>,
    fault: Option<(u64, WriteFault)>,
    events: Arc<Mutex<Vec<Event>>>,
    stopped: Arc<Mutex<Option<StopCause>>>,
    stop_on_receive: Option<(u64, StopCause)>,
    stop_on_write: Option<(u64, StopCause)>,
}

impl Device for TestDevice {
    fn receive(&self, buffer: &mut [u8]) -> io::Result<usize> {
        lock(&self.events).push(Event::Receive);
        let Some(frame) = lock(&self.pending).pop_front() else {
            return Ok(0);
        };
        let frame = frame?;
        if let Some((id, cause)) = self.stop_on_receive
            && frame.get(8..16) == Some(id.to_le_bytes().as_slice())
        {
            *lock(&self.stopped) = Some(cause);
        }
        buffer[..frame.len()].copy_from_slice(&frame);
        Ok(frame.len())
    }

    fn send(&self, bytes: &[u8]) -> io::Result<usize> {
        if let Some(address) = self.terminal_address
            && bytes.len() == HEADER_SIZE
        {
            assert_eq!(bytes.as_ptr().addr(), address);
        }
        let (_, _, id) = reply_header(bytes);
        lock(&self.events).push(Event::Write(id));
        if let Some((expected, cause)) = self.stop_on_write
            && id == expected
        {
            *lock(&self.stopped) = Some(cause);
        }
        lock(&self.replies).push(bytes.to_vec());
        Ok(match self.fault.filter(|(unique, _)| *unique == id) {
            Some((_, WriteFault::Error(error))) => return Err(io::Error::from_raw_os_error(error)),
            Some((_, WriteFault::Interrupted)) => return Err(io::ErrorKind::Interrupted.into()),
            Some((_, WriteFault::Short)) => bytes.len() - 1,
            Some((_, WriteFault::Long)) => bytes.len() + 1,
            None => bytes.len(),
        })
    }

    fn stopping(&self) {
        lock(&self.events).push(Event::Arm);
    }

    fn protocol_settled(&self, negotiated: Negotiated) {
        lock(&self.events).push(Event::Ready(negotiated.minor()));
    }
}

struct TestCore {
    mint: ScriptedCore,
    binding: BindingId,
    root: NodeId,
    clock: SeededClock,
    events: Arc<Mutex<Vec<Event>>>,
    outcomes: BTreeMap<u64, Result<VfsReply, VfsError>>,
    checks: BTreeMap<u64, VfsError>,
    kinds: BTreeMap<u64, Vec<Option<NodeKind>>>,
    breaks: Vec<u64>,
    arrive_error: Option<u64>,
    refuse_release: bool,
    stop_after: Option<(usize, StopCause)>,
    ends: usize,
    current: u64,
    stopped: Arc<Mutex<Option<StopCause>>>,
    stop_on_check: Option<(u64, StopCause, bool)>,
    stop_in_closing: Option<StopCause>,
    stop_error: Option<VfsError>,
    stop_on_cleanup: bool,
}

impl DirectCore for TestCore {
    fn root(&self) -> NodeId {
        self.root
    }

    fn arrive(&mut self, id: RequestId) -> Result<Ingress, VfsError> {
        self.current = id.0;
        lock(&self.events).push(Event::Arrive(id.0));
        if self.arrive_error == Some(id.0) {
            return Err(VfsError::TimedOut);
        }
        Ok(Ingress {
            request: id,
            arrival: self.clock.sample().unwrap(),
            cancel: Arc::new(Flag::default()),
        })
    }

    fn attest(&mut self, who: Attestation) -> Result<CallerCap, VfsError> {
        let Attestation::FuseUid { uid } = who else {
            panic!("expected FUSE uid");
        };
        lock(&self.events).push(Event::Attest(uid));
        if uid != UID {
            return Err(VfsError::Access);
        }
        Ok(self.mint.mint_caller(self.binding, who).unwrap())
    }

    fn answer(&mut self, envelope: Envelope, request: Direct<'_>) -> Completion {
        assert_eq!(envelope.binding, self.binding);
        assert_eq!(envelope.ingress.request, RequestId(self.current));
        lock(&self.events).push(Event::Answer(self.current));
        let default = match request {
            Direct::Lookup { .. } => Ok(VfsReply::Entry(make_attrs(
                NodeId(FILE),
                NodeKind::File,
                0o644,
            ))),
            Direct::GetAttributes { node, .. } => Ok(VfsReply::Attributes(make_attrs(
                node,
                NodeKind::File,
                0o644,
            ))),
            Direct::Access { .. } => Ok(VfsReply::Done),
            Direct::Open { caller, .. } => Ok(VfsReply::Opened {
                handle: self
                    .mint
                    .open_handle(self.binding, caller, NodeId(FILE))
                    .unwrap(),
                entry: make_attrs(NodeId(FILE), NodeKind::File, 0o644),
                created: false,
            }),
            Direct::OpenDirectory { caller, .. } => Ok(VfsReply::DirectoryOpened(
                self.mint
                    .open_handle(self.binding, caller, NodeId(DIR))
                    .unwrap(),
            )),
            Direct::ReadLink { node, .. } => {
                lock(&self.events).push(Event::ReadLink(node));
                Err(VfsError::NotSupported)
            }
            Direct::GetInformation { node, .. } => {
                lock(&self.events).push(Event::Handle(node));
                Ok(VfsReply::Attributes(make_attrs(
                    node,
                    NodeKind::File,
                    0o644,
                )))
            }
            Direct::Read { node, .. } => {
                lock(&self.events).push(Event::Handle(node));
                Ok(VfsReply::Data(
                    ReadData::new(vec![b'x'], Extensions::new()).unwrap(),
                ))
            }
            Direct::ReadDirectory { node, budget, .. } => {
                lock(&self.events).extend([Event::Handle(node), Event::Budget(budget.bytes())]);
                Ok(page(1, 1))
            }
        };
        Completion {
            outcome: self.outcomes.remove(&self.current).unwrap_or(default),
            ignored_extensions: IgnoredExtensions::default(),
        }
    }

    fn directory_kinds(&mut self, count: usize) -> Result<Vec<Option<NodeKind>>, VfsError> {
        if let Some(kinds) = self.kinds.remove(&self.current) {
            lock(&self.events).push(Event::Kinds(count));
            Ok(kinds)
        } else {
            Ok(vec![None; count])
        }
    }

    fn check(&mut self, held: Held) -> Result<Option<VfsError>, StopCause> {
        lock(&self.events).push(Event::Check(held));
        if let Some((id, cause, claimed)) = self.stop_on_check
            && self.current == id
        {
            *lock(&self.stopped) = Some(cause);
            if !claimed {
                return Err(cause);
            }
        }
        if held == Held::Answer && self.breaks.contains(&self.current) {
            return Ok(Some(VfsError::Stale));
        }
        Ok(self.checks.get(&self.current).copied())
    }

    fn settle(&mut self, reply: Settled) {
        lock(&self.events).push(Event::Settle(reply));
    }

    fn forget(&mut self, node: NodeId, count: u64) {
        lock(&self.events).push(Event::Forget(node, count));
        if self.stop_on_cleanup {
            *lock(&self.stopped) = Some(StopCause::Signal);
        }
    }

    fn release(&mut self, kind: HandleKind, node: NodeId, _: &HandleCap) -> Result<(), VfsError> {
        lock(&self.events).push(Event::Release(kind, node));
        if self.stop_on_cleanup {
            *lock(&self.stopped) = Some(StopCause::Signal);
        }
        if self.refuse_release {
            Err(VfsError::Stale)
        } else {
            Ok(())
        }
    }

    fn end(&mut self) -> LoopStep {
        lock(&self.events).push(Event::End);
        self.ends += 1;
        if let Some((ends, cause)) = self.stop_after
            && self.ends == ends
        {
            LoopStep::Stop(cause)
        } else {
            LoopStep::Continue
        }
    }

    fn idle(&mut self, probe: IdleProbe) -> LoopStep {
        lock(&self.events).push(Event::Idle(probe));
        LoopStep::Continue
    }

    fn turn(&mut self) -> LoopStep {
        lock(&self.events).push(Event::Turn);
        self.stopped().map_or(LoopStep::Continue, LoopStep::Stop)
    }

    fn stopped(&self) -> Option<StopCause> {
        *lock(&self.stopped)
    }

    fn stop(&mut self, cause: StopCause) -> Stopped {
        lock(&self.events).push(Event::Close(cause));
        let cause = cause.prefer(self.stop_in_closing);
        Stopped {
            cause,
            closing_clean: !cause.terminal(),
            error: self.stop_error,
        }
    }
}

fn page(count: u64, name_len: usize) -> VfsReply {
    let entries = (1..=count)
        .map(|id| DirectoryEntry {
            name: EntryName::Name(
                Name::new(&vec![b'a' + u8::try_from(id).unwrap(); name_len]).unwrap(),
            ),
            display: id,
            kind: None,
            next: Cookie(id),
        })
        .collect();
    VfsReply::Listing(Listing::new(entries, true).unwrap())
}

fn pair(requests: impl IntoIterator<Item = Vec<u8>>) -> (TestDevice, TestCore) {
    let events = Arc::new(Mutex::new(Vec::new()));
    let stopped = Arc::new(Mutex::new(None));
    let mint = ScriptedCore::new(7);
    let binding = mint.attach();
    (
        TestDevice {
            terminal_address: None,
            pending: Mutex::new(requests.into_iter().map(Ok).collect()),
            replies: Mutex::default(),
            fault: None,
            events: Arc::clone(&events),
            stopped: Arc::clone(&stopped),
            stop_on_receive: None,
            stop_on_write: None,
        },
        TestCore {
            mint,
            binding,
            root: NodeId(1),
            events,
            clock: SeededClock::from_seed(1),
            outcomes: BTreeMap::new(),
            checks: BTreeMap::new(),
            kinds: BTreeMap::new(),
            breaks: Vec::new(),
            arrive_error: None,
            refuse_release: false,
            stop_after: None,
            ends: 0,
            current: 0,
            stopped,
            stop_on_check: None,
            stop_in_closing: None,
            stop_error: None,
            stop_on_cleanup: false,
        },
    )
}

fn serve_pair(device: &TestDevice, core: &mut TestCore) -> Result<DirectEnded, DriverError> {
    serve_direct_blocking(device, core, core.binding)
}

fn headers(device: &TestDevice) -> Vec<(u32, i32, u64)> {
    lock(&device.replies)
        .iter()
        .map(|reply| reply_header(reply))
        .collect()
}

fn arrivals(device: &TestDevice) -> Vec<u64> {
    lock(&device.events)
        .iter()
        .filter_map(|event| {
            if let Event::Arrive(id) = event {
                Some(*id)
            } else {
                None
            }
        })
        .collect()
}

#[test]
fn late_interrupt_ignored() {
    use Event::*;
    let upper = u64::MAX;
    let (device, mut core) = pair([
        default_init_frame(),
        access_frame(upper, 1, UID, 0),
        interrupt_frame(2, upper),
        interrupt_frame(3, 2),
        access_frame(upper, 1, UID, 0),
    ]);
    assert_eq!(
        serve_pair(&device, &mut core).unwrap().stopped.cause,
        StopCause::DeviceEnd
    );
    assert_eq!(
        headers(&device),
        [(80, 0, 1), (16, 0, upper), (16, 0, upper)]
    );
    assert_eq!(
        *lock(&device.events),
        [
            Receive,
            Write(1),
            Ready(46),
            End,
            Receive,
            Arrive(upper),
            Attest(UID),
            Answer(upper),
            Check(Held::Answer),
            Write(upper),
            Settle(Settled::Accepted { entries: 0 }),
            End,
            Receive,
            End,
            Receive,
            End,
            Receive,
            Arrive(upper),
            Attest(UID),
            Answer(upper),
            Check(Held::Answer),
            Write(upper),
            Settle(Settled::Accepted { entries: 0 }),
            End,
            Receive,
            Arm,
            Close(StopCause::DeviceEnd),
        ]
    );
}

struct DirectStateFixture<'a> {
    state: DirectState<'a>,
    _buffer: Vec<u8>,
    _charges: [Allocation<'a>; 2],
}

fn direct_state<'a>(core: &TestCore, account: &'a Account) -> DirectStateFixture<'a> {
    let DirectStorage {
        _charges: charges,
        buffer,
        session,
        handles,
    } = DirectStorage::new(account).unwrap();
    DirectStateFixture {
        state: DirectState::new(core.root(), core.binding, false, session, handles).unwrap(),
        _buffer: buffer,
        _charges: charges,
    }
}

#[test]
fn unclear_write_ends_mount() {
    for fault in [
        WriteFault::Error(2),
        WriteFault::Error(19),
        WriteFault::Error(5),
        WriteFault::Interrupted,
        WriteFault::Short,
        WriteFault::Long,
    ] {
        for step in 0..=7 {
            let target = if step == 0 { 1 } else { 3 };
            let request = match step {
                0 | 1 => lookup_frame(3, 1, UID, b"file"),
                2 => open_frame(3, FILE, UID, 0),
                3 => readdir_frame(3, DIR, UID, 1, 0, 280),
                4 => getattr_frame(3, FILE, UID, None),
                5 => statfs_frame(3, 1),
                6 => frame(14, 3, FILE, UID, &[]),
                7 => destroy_frame(3),
                _ => panic!("unknown write case {step}"),
            };
            let (mut device, mut core) = pair([
                default_init_frame(),
                opendir_frame(2, DIR, UID, 0),
                request,
                access_frame(4, 1, UID, 0),
            ]);
            if step == 4 {
                core.checks.insert(3, VfsError::TimedOut);
            }
            device.fault = Some((target, fault));
            let ended = serve_pair(&device, &mut core).unwrap();
            assert!(!ended.writes_accepted);
            let result = ended.error;
            match fault {
                WriteFault::Error(number) => assert!(
                    matches!(result, Some(DriverError::Send(error)) if error.raw_os_error() == Some(number))
                ),
                WriteFault::Interrupted => assert!(
                    matches!(result, Some(DriverError::Send(error)) if error.kind() == io::ErrorKind::Interrupted)
                ),
                WriteFault::Short | WriteFault::Long => {
                    let length = headers(&device).last().unwrap().0 as usize;
                    let count = if matches!(fault, WriteFault::Short) {
                        length - 1
                    } else {
                        length + 1
                    };
                    assert!(
                        matches!(result, Some(DriverError::ShortSend { expected, written }) if expected == length && written == count)
                    );
                }
            }
            assert_eq!(lock(&device.pending).len(), if step == 0 { 3 } else { 1 });
            let events = lock(&device.events);
            let tail = if step == 7 {
                vec![
                    Event::Arm,
                    Event::Close(StopCause::Destroy),
                    Event::Write(target),
                    Event::End,
                ]
            } else if (1..=4).contains(&step) {
                vec![
                    Event::Write(target),
                    Event::Settle(Settled::NotAccepted),
                    Event::Arm,
                    Event::End,
                    Event::Close(StopCause::UnacceptedWrite),
                ]
            } else {
                vec![
                    Event::Write(target),
                    Event::Arm,
                    Event::End,
                    Event::Close(StopCause::UnacceptedWrite),
                ]
            };
            assert!(
                events.ends_with(&tail),
                "{fault:?}, step {step}, events {events:?}"
            );
        }
    }
}

#[test]
fn short_open_write_does_not_record_the_new_handle() {
    let (mut device, mut core) = pair([]);
    device.fault = Some((3, WriteFault::Short));
    let account = Account::new(PROCESS_BYTES);
    let mut fixture = direct_state(&core, &account);
    let state = &mut fixture.state;
    state
        .serve_frame(&device, &mut core, &default_init_frame())
        .unwrap();
    state
        .serve_frame(&device, &mut core, &open_frame(2, FILE, UID, 0))
        .unwrap();
    assert!(matches!(
        state.serve_frame(&device, &mut core, &open_frame(3, FILE, UID, 0)),
        Err(FrameEnd::Driver(DriverError::ShortSend {
            expected: 32,
            written: 31
        }))
    ));
    assert_eq!(state.handles.entries.len(), 1);
    assert_eq!(state.handles.position(1), Some(0));
    assert_eq!(state.handles.position(2), None);
}

#[test]
fn held_reply_is_replaced() {
    use Event::*;
    let (device, mut core) = pair([
        default_init_frame(),
        open_frame(2, FILE, UID, 0),
        read_frame(3, FILE, 0, 1, 0, 0),
        read_frame(4, FILE, 0, 1, 0, 0),
        read_frame(5, FILE, 0, 1, 0, 0),
        read_frame(6, FILE, 0, 1, 0, 1),
        open_frame(7, FILE, UID, 0),
        read_frame(8, FILE, 0, 2, 0, 1),
        lookup_frame(9, 1, UID, b"missing"),
        access_frame(10, 1, UID, 0),
    ]);
    // The first three READs return one byte for a zero-byte limit. The
    // check accepts the encoded error twice and refuses it on expiry once.
    core.checks.insert(5, VfsError::TimedOut);
    core.breaks.extend([4, 6]);
    core.checks.insert(7, VfsError::TimedOut);
    core.outcomes.insert(9, Err(VfsError::NotFound));
    serve_pair(&device, &mut core).unwrap();
    assert_eq!(
        headers(&device),
        [
            (80, 0, 1),
            (32, 0, 2),
            (16, -5, 3),
            (16, -5, 4),
            (16, -110, 5),
            (16, -116, 6),
            (16, -110, 7),
            (16, -116, 8),
            (16, -2, 9),
            (16, 0, 10),
        ]
    );
    let events = lock(&device.events);
    for (id, held) in [
        (3, Held::Error),
        (4, Held::Error),
        (5, Held::Error),
        (6, Held::Answer),
        (7, Held::Answer),
    ] {
        assert!(
            events
                .windows(4)
                .any(|part| part == [Check(held), Write(id), Settle(Settled::NotAccepted), End]),
            "request {id}: {events:?}"
        );
    }
    assert!(events.windows(4).any(|part| part
        == [
            Check(Held::Answer),
            Write(9),
            Settle(Settled::Accepted { entries: 0 }),
            End
        ]));
}

#[test]
fn header_node_is_handed_on() {
    let (device, mut core) = pair([
        default_init_frame(),
        open_frame(2, FILE, UID, 0),
        opendir_frame(3, DIR, UID, 0),
        read_frame(4, 7, 0, 1, 0, 1),
        readdir_frame(5, 12, 0, 2, 0, 280),
        getattr_frame(6, 13, 0, Some(1)),
        statx_frame(7, 14, 0, Some(2)),
        release_frame(8, 15, 1),
        releasedir_frame(9, 16, 2),
    ]);
    serve_pair(&device, &mut core).unwrap();
    let nodes = lock(&device.events)
        .iter()
        .filter_map(|event| match event {
            Event::Handle(node) | Event::Release(_, node) => Some(*node),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(nodes, [7, 12, 13, 14, 15, 16].map(NodeId));
    assert_eq!(arrivals(&device), [2, 3, 4, 5, 6, 7]);
    assert_eq!(
        lock(&device.events)
            .iter()
            .filter(|event| matches!(event, Event::Attest(_)))
            .count(),
        2
    );
}

#[test]
fn refused_release_keeps_the_handle() {
    let (device, mut core) = pair([
        default_init_frame(),
        open_frame(2, FILE, UID, 0),
        releasedir_frame(3, FILE, 1),
        release_frame(4, FILE, 1),
        read_frame(5, FILE, 0, 1, 0, 1),
        release_frame(6, FILE, 99),
    ]);
    core.refuse_release = true;
    serve_pair(&device, &mut core).unwrap();
    assert_eq!(
        headers(&device),
        [
            (80, 0, 1),
            (32, 0, 2),
            (16, -116, 3),
            (16, -116, 4),
            (17, 0, 5),
            (16, 0, 6),
        ]
    );
    assert_eq!(
        lock(&device.events)
            .iter()
            .filter(|event| matches!(event, Event::Release(_, _)))
            .count(),
        1
    );
}

#[test]
fn page_is_cut_and_counted() {
    let (device, mut core) = pair([
        default_init_frame(),
        opendir_frame(2, DIR, UID, 0),
        readdir_frame(3, DIR, 0, 1, 0, 279),
        readdir_frame(4, DIR, 0, 1, 0, 280),
        readdir_frame(5, DIR, 0, 1, 0, 280),
        readdir_frame(6, DIR, 0, 1, 4, 280),
    ]);
    core.outcomes.insert(4, Ok(page(1, 255)));
    // 39 name bytes plus a 24-byte header use 64 bytes on the wire.
    core.outcomes.insert(5, Ok(page(10, 39)));
    core.outcomes.insert(6, Ok(page(0, 1)));
    serve_pair(&device, &mut core).unwrap();
    assert_eq!(arrivals(&device), [2, 4, 5, 6]);
    assert_eq!(
        headers(&device),
        [
            (80, 0, 1),
            (32, 0, 2),
            (16, -22, 3),
            (296, 0, 4),
            (272, 0, 5),
            (16, 0, 6)
        ]
    );
    let replies = lock(&device.replies);
    assert_eq!(parse_dirents(&replies[3]), [(1, 1, 0, vec![b'b'; 255])]);
    assert_eq!(
        parse_dirents(&replies[4]),
        [
            (1, 1, 0, vec![b'b'; 39]),
            (2, 2, 0, vec![b'c'; 39]),
            (3, 3, 0, vec![b'd'; 39]),
            (4, 4, 0, vec![b'e'; 39]),
        ]
    );
    let events = lock(&device.events);
    for (id, entries) in [(4, 1), (5, 4), (6, 0)] {
        assert!(
            events.windows(4).any(|part| part
                == [
                    Event::Budget(280),
                    Event::Check(Held::Answer),
                    Event::Write(id),
                    Event::Settle(Settled::Accepted { entries })
                ]),
            "request {id}: {events:?}"
        );
    }
}

#[test]
fn mutations_refused() {
    use Opcode::*;
    let mut requests = vec![default_init_frame()];
    let mut expected = vec![(80, 0, 1)];
    for (opcodes, errno) in [
        (
            &[
                Setattr, Symlink, Mknod, Mkdir, Unlink, Rmdir, Rename, Link, Write, Create,
            ][..],
            -30,
        ),
        (&[Rename2][..], -22),
        (
            &[
                Fsync,
                Setxattr,
                Getxattr,
                Listxattr,
                Removexattr,
                Fsyncdir,
                Getlk,
                Setlk,
                Setlkw,
                Bmap,
                Ioctl,
                Poll,
                Fallocate,
                Readdirplus,
                Lseek,
                CopyFileRange,
                Setupmapping,
                Removemapping,
                Syncfs,
                Tmpfile,
                CopyFileRange64,
            ][..],
            -95,
        ),
    ] {
        for &opcode in opcodes {
            let id = u64::try_from(expected.len()).unwrap() + 1;
            requests.push(frame(opcode.number(), id, FILE, UID, &[0xff]));
            expected.push((16, errno, id));
        }
    }
    let mut accepted = Vec::new();
    for open in [open_frame, opendir_frame] {
        for (flags, errno) in [
            (1, -30),
            (2, -30),
            (3, -22),
            (0o1000, -30),
            (0o2000, -30),
            (0o20_000_000, -30),
            (0o300, -17),
            (0o1301, -30),
            (0o1003, -22),
            (0o1300, -30),
            (0o100, 0),
            (0o200, 0),
        ] {
            let id = u64::try_from(expected.len()).unwrap() + 1;
            requests.push(open(id, FILE, UID, flags));
            if errno == 0 {
                accepted.push(id);
            }
            expected.push((if errno == 0 { 32 } else { 16 }, errno, id));
        }
    }
    let id = u64::try_from(expected.len()).unwrap() + 1;
    requests.push(frame(14, id, FILE, UID, &1u32.to_le_bytes()));
    expected.push((16, -5, id));
    let (device, mut core) = pair(requests);
    serve_pair(&device, &mut core).unwrap();
    assert_eq!(headers(&device), expected);
    assert_eq!(arrivals(&device), accepted);
}

#[test]
fn f94_withdrawn_request_returns_to_idle_and_serves_the_next_frame() {
    let (device, mut core) = pair([default_init_frame(), statfs_frame(2, 1)]);
    lock(&device.pending).insert(1, Err(io::ErrorKind::WouldBlock.into()));
    lock(&device.pending).insert(2, Err(io::ErrorKind::Interrupted.into()));
    let binding = core.binding;
    serve_direct(&device, &mut core, binding).unwrap();
    assert_eq!(headers(&device), [(80, 0, 1), (16, -95, 2)]);
    assert_eq!(
        *lock(&device.events),
        [
            Event::Idle(IdleProbe::First),
            Event::Receive,
            Event::Turn,
            Event::Write(1),
            Event::Ready(46),
            Event::End,
            Event::Idle(IdleProbe::First),
            Event::Receive,
            Event::Idle(IdleProbe::Empty),
            Event::Receive,
            Event::Idle(IdleProbe::Interrupted),
            Event::Receive,
            Event::Turn,
            Event::Write(2),
            Event::End,
            Event::Idle(IdleProbe::First),
            Event::Receive,
            Event::Arm,
            Event::Close(StopCause::DeviceEnd),
        ]
    );
}

#[test]
fn f48_end_causes_arm_and_close_once() {
    for (request, cause) in [
        (destroy_frame(2), StopCause::Destroy),
        (init_frame(2, 23, 0, 0), StopCause::RefusedInit),
        (vec![1, 2, 3], StopCause::DriverFailure),
    ] {
        let (device, mut core) = pair([default_init_frame(), request, statfs_frame(3, 1)]);
        let binding = core.binding;
        let ended = serve_direct(&device, &mut core, binding).unwrap();
        assert_eq!(ended.stopped.cause, cause);
        assert_eq!(lock(&device.pending).len(), 1);
        let events = lock(&device.events);
        let suffix = events
            .split(|event| *event == Event::Arm)
            .collect::<Vec<_>>();
        assert_eq!(suffix.len(), 2);
        let tail = if cause == StopCause::DriverFailure {
            vec![Event::End, Event::Close(cause)]
        } else {
            vec![Event::Close(cause), Event::Write(2), Event::End]
        };
        assert_eq!(suffix[1], tail);
    }
}

#[test]
fn f96a_terminal_stop_and_terminal_escalation_discard_a_held_reply() {
    for (first, closing) in [
        (StopCause::Signal, StopCause::ClockFailed),
        (StopCause::ClockFailed, StopCause::Signal),
        (StopCause::CountExhausted, StopCause::Rebind),
        (StopCause::Signal, StopCause::CountExhausted),
        (StopCause::Signal, StopCause::PeriodExhausted),
        (StopCause::Signal, StopCause::Rebind),
        (StopCause::Signal, StopCause::NetworkExhausted),
        (StopCause::ClockFailed, StopCause::NetworkExhausted),
    ] {
        let (device, mut core) = pair([default_init_frame(), access_frame(2, 1, UID, 0)]);
        core.stop_on_check = Some((2, first, false));
        core.stop_in_closing = Some(closing);
        core.stop_error = Some(VfsError::TimedOut);
        let binding = core.binding;
        let ended = serve_direct(&device, &mut core, binding).unwrap();
        let expected = if first == StopCause::Signal {
            closing
        } else {
            first
        };
        assert_eq!(ended.stopped.cause, expected);
        assert!(!ended.stopped.closing_clean);
        assert_eq!(headers(&device), [(80, 0, 1)]);
        assert!(lock(&device.events).ends_with(&[
            Event::Arm,
            Event::Close(first),
            Event::Settle(Settled::NotAccepted),
            Event::End,
        ]));
    }
}

#[test]
fn f97c_unclaimed_reply_is_replaced_after_closing() {
    for (cause, owed, status) in [
        (StopCause::Signal, None, -4),
        (StopCause::Signal, Some(VfsError::TimedOut), -110),
        (StopCause::OwnerRefusal, None, -116),
        (StopCause::OwnerRefusal, Some(VfsError::Stale), -116),
        (StopCause::OwnerRefusal, Some(VfsError::TimedOut), -110),
    ] {
        let (device, mut core) = pair([default_init_frame(), access_frame(2, 1, UID, 0)]);
        core.stop_on_check = Some((2, cause, false));
        core.stop_error = owed;
        let binding = core.binding;
        let ended = serve_direct(&device, &mut core, binding).unwrap();
        assert_eq!(ended.stopped.cause, cause);
        assert_eq!(headers(&device), [(80, 0, 1), (16, status, 2)]);
        assert!(lock(&device.events).ends_with(&[
            Event::Check(Held::Answer),
            Event::Arm,
            Event::Close(cause),
            Event::Settle(Settled::NotAccepted),
            Event::Write(2),
            Event::End,
        ]));
    }
}

#[test]
fn f98a_arrival_refusal_ends_after_the_write_attempt() {
    use StopCause::{CountExhausted, OwnerRefusal, Signal, UnacceptedWrite};

    for (fault, signal, end_cause, expected_cause) in [
        (None, true, Some(OwnerRefusal), Signal),
        (None, true, Some(CountExhausted), CountExhausted),
        (
            Some(WriteFault::Error(5)),
            false,
            Some(Signal),
            UnacceptedWrite,
        ),
        (Some(WriteFault::Short), true, None, Signal),
        (
            Some(WriteFault::Short),
            true,
            Some(CountExhausted),
            CountExhausted,
        ),
    ] {
        for handle in [false, true] {
            let mut requests = vec![default_init_frame()];
            let mut expected = vec![(80, 0, 1)];
            let id = if handle {
                requests.push(open_frame(2, FILE, UID, 0));
                requests.push(read_frame(3, FILE, 0, 1, 0, 1));
                expected.push((32, 0, 2));
                3
            } else {
                requests.push(lookup_frame(2, 1, UID, b"file"));
                2
            };
            requests.push(statfs_frame(id + 1, 1));
            let (mut device, mut core) = pair(requests);
            device.fault = fault.map(|fault| (id, fault));
            device.stop_on_write = signal.then_some((id, Signal));
            core.arrive_error = Some(id);
            core.stop_after = end_cause.map(|cause| (usize::try_from(id).unwrap(), cause));
            let binding = core.binding;
            let ended = serve_direct(&device, &mut core, binding).unwrap();
            let context = (fault, signal, end_cause, handle);
            assert_eq!(ended.stopped.cause, expected_cause, "{context:?}");
            assert_eq!(ended.writes_accepted, fault.is_none(), "{context:?}");
            assert_eq!(lock(&device.pending).len(), 1);
            assert_eq!(core.ends, usize::try_from(id).unwrap(), "{context:?}");

            expected.push((16, -110, id));
            assert_eq!(headers(&device), expected, "{context:?}");
            let ordered = [
                Event::Arrive(id),
                Event::Turn,
                Event::Write(id),
                Event::Arm,
                Event::End,
                Event::Close(expected_cause),
            ];
            let events = lock(&device.events);
            assert!(events.ends_with(&ordered), "{context:?}: {events:?}");
        }
    }
}

#[test]
fn f98a_continuing_arrival_refusal_ends_once() {
    let (device, mut core) = pair([
        default_init_frame(),
        lookup_frame(2, 1, UID, b"file"),
        statfs_frame(3, 1),
    ]);
    core.arrive_error = Some(2);
    let binding = core.binding;
    let ended = serve_direct(&device, &mut core, binding).unwrap();
    assert_eq!(ended.stopped.cause, StopCause::DeviceEnd);
    assert_eq!(headers(&device), [(80, 0, 1), (16, -110, 2), (16, -95, 3)]);
    assert_eq!(core.ends, 3);
    assert!(lock(&device.events).windows(4).any(|part| part
        == [
            Event::Write(2),
            Event::End,
            Event::Idle(IdleProbe::First),
            Event::Receive,
        ]));
}

#[test]
fn f97c_received_release_and_forget_finish_on_ordinary_stop() {
    for forget in [false, true] {
        let cleanup = if forget {
            forget_frame(3, FILE, 3)
        } else {
            release_frame(3, FILE, 1)
        };
        let (mut device, mut core) =
            pair([default_init_frame(), open_frame(2, FILE, UID, 0), cleanup]);
        device.stop_on_receive = Some((3, StopCause::Signal));
        let binding = core.binding;
        let ended = serve_direct(&device, &mut core, binding).unwrap();
        assert_eq!(ended.stopped.cause, StopCause::Signal);
        let mut tail = vec![Event::Arm, Event::Close(StopCause::Signal)];
        if forget {
            tail.push(Event::Forget(NodeId(FILE), 3));
            assert_eq!(headers(&device), [(80, 0, 1), (32, 0, 2)]);
        } else {
            tail.extend([
                Event::Release(HandleKind::File, NodeId(FILE)),
                Event::Write(3),
            ]);
            assert_eq!(headers(&device), [(80, 0, 1), (32, 0, 2), (16, 0, 3)]);
        }
        tail.push(Event::End);
        assert!(lock(&device.events).ends_with(&tail));
    }
}

#[test]
fn f97c_stop_during_release_or_forget_does_not_repeat_it() {
    for (cleanup, event, replied) in [
        (
            release_frame(3, FILE, 1),
            Event::Release(HandleKind::File, NodeId(FILE)),
            true,
        ),
        (
            forget_frame(3, FILE, 3),
            Event::Forget(NodeId(FILE), 3),
            false,
        ),
    ] {
        let (device, mut core) = pair([
            default_init_frame(),
            open_frame(2, FILE, UID, 0),
            cleanup,
            statfs_frame(4, 1),
        ]);
        core.stop_on_cleanup = true;
        let binding = core.binding;
        let ended = serve_direct(&device, &mut core, binding).unwrap();
        assert_eq!(ended.stopped.cause, StopCause::Signal);
        assert_eq!(lock(&device.pending).len(), 1);
        let mut tail = vec![Event::Turn, event, Event::Arm];
        if replied {
            tail.extend([Event::Close(StopCause::Signal), Event::Write(3), Event::End]);
        } else {
            tail.extend([Event::End, Event::Close(StopCause::Signal)]);
        }
        assert!(lock(&device.events).ends_with(&tail));
    }
}

#[test]
fn f97e_owed_write_is_attempted_once_after_closing() {
    let (mut device, mut core) = pair([default_init_frame(), destroy_frame(2)]);
    device.fault = Some((2, WriteFault::Short));
    let binding = core.binding;
    let ended = serve_direct(&device, &mut core, binding).unwrap();
    assert_eq!(ended.stopped.cause, StopCause::Destroy);
    assert!(!ended.writes_accepted);
    assert_eq!(headers(&device), [(80, 0, 1), (16, 0, 2)]);
    assert!(lock(&device.events).ends_with(&[
        Event::Arm,
        Event::Close(StopCause::Destroy),
        Event::Write(2),
        Event::End,
    ]));
}

#[test]
fn f97f_receive_end_and_error_preserve_an_observed_stop() {
    for (error, expected) in [
        (None, StopCause::DeviceEnd),
        (Some(19), StopCause::DeviceEnd),
        (Some(5), StopCause::ReceiveError),
    ] {
        for latched in [true, false] {
            let (device, mut core) = pair([]);
            if let Some(error) = error {
                lock(&device.pending).push_back(Err(io::Error::from_raw_os_error(error)));
            }
            if latched {
                *lock(&core.stopped) = Some(StopCause::Signal);
            }
            let binding = core.binding;
            let ended = serve_direct(&device, &mut core, binding).unwrap();
            let cause = if latched { StopCause::Signal } else { expected };
            assert_eq!(ended.stopped.cause, cause);
            assert_eq!(
                *lock(&device.events),
                [
                    Event::Idle(IdleProbe::First),
                    Event::Receive,
                    Event::Arm,
                    Event::Close(cause)
                ]
            );
        }
    }
}

#[test]
fn blocking_check_stop_closes_before_the_owed_write() {
    for (request, held) in [
        (access_frame(2, 1, UID, 0), Held::Answer),
        (open_frame(2, FILE, UID, 0), Held::Error),
    ] {
        let (device, mut core) = pair([default_init_frame(), request]);
        core.stop_on_check = Some((2, StopCause::OwnerRefusal, false));
        let binding = core.binding;
        let account = Account::new(PROCESS_BYTES);
        let mut storage = DirectStorage::new(&account).unwrap();
        // Exhaust the driver's handle numbers so OPEN encodes a local Busy.
        storage.handles.next = None;
        let ended = serve_direct_blocking_prepared(&device, &mut core, binding, storage).unwrap();
        assert_eq!(ended.stopped.cause, StopCause::OwnerRefusal);
        let events = lock(&device.events);
        let close = events
            .iter()
            .position(|event| *event == Event::Close(StopCause::OwnerRefusal));
        let write = events
            .iter()
            .position(|event| *event == Event::Write(2))
            .unwrap();
        assert!(close.is_some_and(|close| close < write), "{events:?}");
        assert!(events.ends_with(&[
            Event::Check(held),
            Event::Arm,
            Event::Close(StopCause::OwnerRefusal),
            Event::Settle(Settled::NotAccepted),
            Event::Write(2),
            Event::End,
        ]));
        assert_eq!(headers(&device), [(80, 0, 1), (16, -116, 2)]);
    }
}

#[test]
fn blocking_destroy_and_refused_init_write_after_close() {
    for (frames, cause, id) in [
        (
            vec![default_init_frame(), destroy_frame(2)],
            StopCause::Destroy,
            2,
        ),
        (vec![init_frame(1, 22, 0, 0)], StopCause::RefusedInit, 1),
        (
            vec![frame(26, 1, 0, 0, &7_u32.to_le_bytes())],
            StopCause::RefusedInit,
            1,
        ),
    ] {
        let (device, mut core) = pair(frames);
        let _ = serve_pair(&device, &mut core);
        let events = lock(&device.events);
        let close = events
            .iter()
            .position(|event| *event == Event::Close(cause));
        let write = events
            .iter()
            .position(|event| *event == Event::Write(id))
            .unwrap();
        assert!(
            close.is_some_and(|close| close < write),
            "{cause:?}: {events:?}"
        );
    }
}

#[test]
fn owed_stop_write_keeps_the_first_driver_error() {
    let (mut device, mut core) = pair([frame(26, 1, 0, 0, &7_u32.to_le_bytes())]);
    device.fault = Some((1, WriteFault::Error(5)));
    let ended = serve_pair(&device, &mut core).unwrap();
    assert_eq!(ended.stopped.cause, StopCause::RefusedInit);
    assert_eq!(headers(&device), [(16, -5, 1)]);
    assert!(!ended.writes_accepted);
    assert!(matches!(
        ended.error,
        Some(DriverError::MalformedInit(Malformed::InitBody))
    ));

    let (mut device, mut core) = pair([default_init_frame(), destroy_frame(2)]);
    device.fault = Some((2, WriteFault::Error(5)));
    let ended = serve_pair(&device, &mut core).unwrap();
    assert_eq!(ended.stopped.cause, StopCause::Destroy);
    assert_eq!(headers(&device), [(80, 0, 1), (16, 0, 2)]);
    assert!(!ended.writes_accepted);
    assert!(matches!(
        ended.error,
        Some(DriverError::Send(error)) if error.raw_os_error() == Some(5)
    ));
}

#[test]
fn blocking_observes_stop_before_local_write_and_after_claimed_write() {
    for claimed in [false, true] {
        let request = if claimed {
            access_frame(2, 1, UID, 0)
        } else {
            statfs_frame(2, 1)
        };
        let (mut device, mut core) = pair([default_init_frame(), request, statfs_frame(3, 1)]);
        if claimed {
            device.stop_on_write = Some((2, StopCause::Signal));
        } else {
            device.stop_on_receive = Some((2, StopCause::Signal));
        }
        let _ = serve_pair(&device, &mut core);
        assert_eq!(
            headers(&device),
            [(80, 0, 1), (16, if claimed { 0 } else { -4 }, 2)]
        );
        assert_eq!(lock(&device.pending).len(), 1);
        assert!(!lock(&device.events).contains(&Event::Turn));
    }
}

#[test]
fn f97f_prior_ordinary_stop_survives_a_driver_error() {
    let mut malformed = access_frame(2, 1, UID, 0);
    malformed[..4].copy_from_slice(&40_u32.to_le_bytes());
    for (frame, fault) in [
        (malformed, None),
        (access_frame(2, 1, UID, 0), Some((2, WriteFault::Short))),
    ] {
        let (mut device, mut core) = pair([default_init_frame(), frame]);
        device.fault = fault;
        if fault.is_some() {
            device.stop_on_write = Some((2, StopCause::Signal));
        } else {
            device.stop_on_receive = Some((2, StopCause::Signal));
        }
        let binding = core.binding;
        let ended = serve_direct(&device, &mut core, binding).unwrap();
        assert_eq!(ended.stopped.cause, StopCause::Signal);
        assert!(lock(&device.pending).is_empty());
        assert_eq!(ended.writes_accepted, fault.is_none());
    }
}

#[test]
fn f97c_ordinary_stop_pairs_keep_the_first_cause() {
    use StopCause::*;
    let ordinary = [
        DeviceEnd,
        ReceiveError,
        Destroy,
        RefusedInit,
        UnacceptedWrite,
        OwnerRefusal,
        DriverFailure,
        Signal,
        WaitFailure,
    ];
    for first in ordinary {
        for later in ordinary {
            assert_eq!(StopCause::first(Some(first), later), first);
        }
        for terminal in [ClockFailed, CountExhausted, PeriodExhausted, Rebind] {
            assert_eq!(StopCause::first(Some(first), terminal), terminal);
            assert_eq!(StopCause::first(Some(terminal), first), terminal);
        }
    }
}

#[test]
fn f98a_claimed_reply_is_written_and_settled_before_stop() {
    for during_write in [false, true] {
        let (mut device, mut core) = pair([
            default_init_frame(),
            access_frame(2, 1, UID, 0),
            statfs_frame(3, 1),
        ]);
        if during_write {
            device.stop_on_write = Some((2, StopCause::Signal));
        } else {
            core.stop_on_check = Some((2, StopCause::Signal, true));
        }
        let binding = core.binding;
        let ended = serve_direct(&device, &mut core, binding).unwrap();
        assert_eq!(ended.stopped.cause, StopCause::Signal);
        assert_eq!(headers(&device), [(80, 0, 1), (16, 0, 2)]);
        assert_eq!(lock(&device.pending).len(), 1);
        assert!(lock(&device.events).ends_with(&[
            Event::Check(Held::Answer),
            Event::Write(2),
            Event::Settle(Settled::Accepted { entries: 0 }),
            Event::Arm,
            Event::End,
            Event::Close(StopCause::Signal),
        ]));
    }
}

#[test]
fn loop_ends() {
    let (device, mut core) = pair([default_init_frame()]);
    assert_eq!(
        serve_pair(&device, &mut core).unwrap().stopped.cause,
        StopCause::DeviceEnd
    );
    assert_eq!(core.ends, 1);
    for number in [2, 19, 5] {
        let (device, mut core) = pair([default_init_frame(), statfs_frame(2, 1)]);
        lock(&device.pending).insert(1, Err(io::Error::from_raw_os_error(number)));
        let result = serve_pair(&device, &mut core);
        if number == 19 {
            assert_eq!(result.unwrap().stopped.cause, StopCause::DeviceEnd);
        } else {
            assert!(
                matches!(result.unwrap().error, Some(DriverError::Receive(error)) if error.raw_os_error() == Some(number))
            );
        }
        assert_eq!(lock(&device.pending).len(), 1);
        assert_eq!(headers(&device), [(80, 0, 1)]);
    }

    let (device, mut core) = pair([
        frame(26, 1, 0, 0, &8u32.to_le_bytes()),
        init_frame(2, 23, 0, 0),
        destroy_frame(3),
        statfs_frame(4, 1),
    ]);
    lock(&device.pending).push_front(Err(io::ErrorKind::Interrupted.into()));
    let ended = serve_pair(&device, &mut core).unwrap();
    assert_eq!(ended.stopped.cause, StopCause::Destroy);
    assert_eq!(ended.negotiated.unwrap().minor(), 23);
    assert_eq!(headers(&device), [(20, 0, 1), (80, 0, 2), (16, 0, 3)]);
    assert_eq!(lock(&device.replies)[0][16..], 7u32.to_le_bytes());
    assert_eq!(lock(&device.pending).len(), 1);
    assert_eq!(
        *lock(&device.events),
        [
            Event::Receive,
            Event::Receive,
            Event::Write(1),
            Event::End,
            Event::Receive,
            Event::Write(2),
            Event::Ready(23),
            Event::End,
            Event::Receive,
            Event::Arm,
            Event::Close(StopCause::Destroy),
            Event::Write(3),
            Event::End,
        ]
    );

    for (init, errno) in [
        (init_frame(1, 22, 0, 0), -71),
        (frame(26, 1, 0, 0, &6u32.to_le_bytes()), -71),
        (frame(26, 1, 0, 0, &7u32.to_le_bytes()), -5),
    ] {
        let (device, mut core) = pair([init, default_init_frame()]);
        let ended = serve_pair(&device, &mut core).unwrap();
        assert!(match errno {
            -71 => matches!(ended.error, Some(DriverError::InitRefused { .. })),
            _ => matches!(
                ended.error,
                Some(DriverError::MalformedInit(Malformed::InitBody))
            ),
        });
        assert_eq!(headers(&device), [(16, errno, 1)]);
        assert_eq!(
            *lock(&device.events),
            [
                Event::Receive,
                Event::Arm,
                Event::Close(StopCause::RefusedInit),
                Event::Write(1),
                Event::End
            ]
        );
    }

    for (request, has_reply) in [
        (access_frame(2, 1, UID, 0), true),
        (forget_frame(2, FILE, 3), false),
    ] {
        let (device, mut core) = pair([default_init_frame(), request, statfs_frame(3, 1)]);
        core.stop_after = Some((2, StopCause::OwnerRefusal));
        assert_eq!(
            serve_pair(&device, &mut core).unwrap().stopped.cause,
            StopCause::OwnerRefusal
        );
        let expected = if has_reply {
            vec![(80, 0, 1), (16, 0, 2)]
        } else {
            vec![(80, 0, 1)]
        };
        assert_eq!(headers(&device), expected);
        assert_eq!(lock(&device.pending).len(), 1);
    }
}

#[test]
fn failed_ingress_and_attestation_end_without_answer() {
    let (device, mut core) = pair([
        default_init_frame(),
        open_frame(2, FILE, UID, 0),
        access_frame(3, 1, UID, 0),
        forget_frame(4, FILE, 1),
        release_frame(5, FILE, 1),
        access_frame(6, 1, 0, 0),
        access_frame(7, 1, UID, 0),
    ]);
    core.arrive_error = Some(3);
    core.checks.insert(6, VfsError::TimedOut);
    serve_pair(&device, &mut core).unwrap();
    assert_eq!(
        headers(&device),
        [
            (80, 0, 1),
            (32, 0, 2),
            (16, -110, 3),
            (16, 0, 5),
            (16, -110, 6),
            (16, 0, 7),
        ]
    );
    let events = lock(&device.events);
    for order in [
        &[Event::Arrive(3), Event::Write(3), Event::End][..],
        &[Event::Forget(NodeId(FILE), 1), Event::End],
        &[
            Event::Release(HandleKind::File, NodeId(FILE)),
            Event::Write(5),
            Event::End,
        ],
        &[
            Event::Arrive(6),
            Event::Attest(0),
            Event::Check(Held::Error),
            Event::Write(6),
            Event::End,
        ],
    ] {
        assert!(
            events.windows(order.len()).any(|part| part == order),
            "{events:?}"
        );
    }
}

#[track_caller]
fn assert_answer_discarded(device: &TestDevice, id: u64) {
    let events = lock(&device.events);
    assert!(
        events.windows(4).any(|part| part
            == [
                Event::Answer(id),
                Event::Check(Held::Error),
                Event::Write(id),
                Event::Settle(Settled::NotAccepted),
            ]),
        "request {id}: {events:?}"
    );
}

#[test]
fn full_handle_map_refuses_open_until_release() {
    const HANDLE_LIMIT: u64 = 1_024;
    let opens = 2..=HANDLE_LIMIT + 1;
    let refused = HANDLE_LIMIT + 2;
    let release = refused + 1;
    let reopened = release + 1;
    let requests = [default_init_frame()]
        .into_iter()
        .chain(opens.clone().map(|id| open_frame(id, FILE, UID, 0)))
        .chain([
            open_frame(refused, FILE, UID, 0),
            release_frame(release, FILE, 1),
            open_frame(reopened, FILE, UID, 0),
        ]);
    let (device, mut core) = pair(requests);
    assert_eq!(
        serve_pair(&device, &mut core).unwrap().stopped.cause,
        StopCause::DeviceEnd
    );
    let expected = [(80, 0, 1)]
        .into_iter()
        .chain(opens.map(|id| (32, 0, id)))
        .chain([(16, -11, refused), (16, 0, release), (32, 0, reopened)])
        .collect::<Vec<_>>();
    assert_eq!(headers(&device), expected);
    assert_answer_discarded(&device, refused);
}

/// A number set aside for an open that was not accepted is used up.
#[test]
fn handle_number_of_a_refused_open_is_not_given_again() {
    let (device, mut core) = pair([
        default_init_frame(),
        open_frame(2, FILE, UID, 0),
        open_frame(3, FILE, UID, 0),
    ]);
    core.checks.insert(2, VfsError::TimedOut);
    serve_pair(&device, &mut core).unwrap();
    assert_eq!(headers(&device), [(80, 0, 1), (16, -110, 2), (32, 0, 3)]);
    assert_eq!(lock(&device.replies)[2][16..24], 2_u64.to_le_bytes());
}

#[test]
fn exhausted_handle_numbers_refuse_open_after_release() {
    let (device, mut core) = pair([]);
    let account = Account::new(PROCESS_BYTES);
    let mut fixture = direct_state(&core, &account);
    let state = &mut fixture.state;
    state.handles.next = Some(u64::MAX);
    for request in [
        default_init_frame(),
        open_frame(2, FILE, UID, 0),
        open_frame(3, FILE, UID, 0),
        release_frame(4, FILE, u64::MAX),
        open_frame(5, FILE, UID, 0),
    ] {
        state.serve_frame(&device, &mut core, &request).unwrap();
    }
    assert_eq!(
        headers(&device),
        [
            (80, 0, 1),
            (32, 0, 2),
            (16, -11, 3),
            (16, 0, 4),
            (16, -11, 5)
        ]
    );
    assert_eq!(lock(&device.replies)[1][16..24], u64::MAX.to_le_bytes());
    for id in [3, 5] {
        assert_answer_discarded(&device, id);
    }
}

#[test]
fn handle_release_and_forget_translate_root_node_ids() {
    let root = 19;
    let (device, mut core) = pair([
        default_init_frame(),
        open_frame(2, FILE, UID, 0),
        opendir_frame(3, DIR, UID, 0),
        read_frame(4, 1, 0, 1, 0, 1),
        getattr_frame(5, root, 0, Some(2)),
        release_frame(6, 1, 1),
        releasedir_frame(7, root, 2),
        forget_frame(8, 1, 3),
        forget_frame(9, root, 7),
    ]);
    core.root = NodeId(root);
    serve_pair(&device, &mut core).unwrap();
    let events = lock(&device.events);
    let calls = events
        .iter()
        .filter(|event| {
            matches!(
                event,
                Event::Handle(_) | Event::Release(_, _) | Event::Forget(_, _)
            )
        })
        .collect::<Vec<_>>();
    assert_eq!(
        calls,
        [
            &Event::Handle(NodeId(root)),
            &Event::Handle(NodeId(1)),
            &Event::Release(HandleKind::File, NodeId(root)),
            &Event::Release(HandleKind::Directory, NodeId(1)),
            &Event::Forget(NodeId(root), 3),
            &Event::Forget(NodeId(1), 7),
        ]
    );
}

#[test]
fn zero_root_is_refused_before_receive() {
    let (device, mut core) = pair([default_init_frame()]);
    core.root = NodeId(0);
    assert!(matches!(
        serve_pair(&device, &mut core),
        Err(DriverError::InvalidRoot)
    ));
    assert!(lock(&device.events).is_empty());
}

#[test]
fn readlink_attests_and_forwards_node_before_refusal() {
    use Event::*;
    let (device, mut core) = pair([default_init_frame(), readlink_frame(2, FILE, UID)]);
    serve_pair(&device, &mut core).unwrap();
    assert_eq!(headers(&device), [(80, 0, 1), (16, -95, 2)]);
    assert_eq!(
        *lock(&device.events),
        [
            Receive,
            Write(1),
            Ready(46),
            End,
            Receive,
            Arrive(2),
            Attest(UID),
            Answer(2),
            ReadLink(NodeId(FILE)),
            Check(Held::Answer),
            Write(2),
            Settle(Settled::Accepted { entries: 0 }),
            End,
            Receive,
            Arm,
            Close(StopCause::DeviceEnd),
        ]
    );
}

#[test]
fn statfs_is_refused_without_core_work() {
    use Event::*;
    let (device, mut core) = pair([default_init_frame(), statfs_frame(2, 1)]);
    serve_pair(&device, &mut core).unwrap();
    assert_eq!(headers(&device), [(80, 0, 1), (16, -95, 2)]);
    assert_eq!(
        *lock(&device.events),
        [
            Receive,
            Write(1),
            Ready(46),
            End,
            Receive,
            Write(2),
            End,
            Receive,
            Arm,
            Close(StopCause::DeviceEnd),
        ]
    );
}

#[test]
fn batch_forget_forwards_each_record_without_arrival_or_reply() {
    use Event::*;
    let body = [
        &2u32.to_le_bytes()[..],
        &[0; 4],
        &FILE.to_le_bytes(),
        &3u64.to_le_bytes(),
        &DIR.to_le_bytes(),
        &7u64.to_le_bytes(),
    ]
    .concat();
    let (device, mut core) = pair([default_init_frame(), frame(42, 2, 0, 0, &body)]);
    serve_pair(&device, &mut core).unwrap();
    assert_eq!(headers(&device), [(80, 0, 1)]);
    assert_eq!(
        *lock(&device.events),
        [
            Receive,
            Write(1),
            Ready(46),
            End,
            Receive,
            Forget(NodeId(FILE), 3),
            Forget(NodeId(DIR), 7),
            End,
            Receive,
            Arm,
            Close(StopCause::DeviceEnd),
        ]
    );
}

#[test]
fn known_handles_reach_the_core_for_rights_checks() {
    let (device, mut core) = pair([
        default_init_frame(),
        open_frame(2, FILE, UID, 0),
        opendir_frame(3, DIR, UID, 0),
        read_frame(4, DIR, 0, 2, 0, 1),
        readdir_frame(5, FILE, 0, 1, 0, 280),
        read_frame(6, FILE, 0, 1, 0, 1),
        readdir_frame(7, DIR, 0, 2, 0, 280),
    ]);
    serve_pair(&device, &mut core).unwrap();
    assert_eq!(
        headers(&device),
        [
            (80, 0, 1),
            (32, 0, 2),
            (32, 0, 3),
            (17, 0, 4),
            (48, 0, 5),
            (17, 0, 6),
            (48, 0, 7),
        ]
    );
    assert_eq!(arrivals(&device), [2, 3, 4, 5, 6, 7]);
}

#[test]
fn failed_handle_arrival_skips_answer_and_next_read_works() {
    use Event::*;
    let (device, mut core) = pair([
        default_init_frame(),
        open_frame(2, FILE, UID, 0),
        read_frame(3, FILE, 0, 1, 0, 1),
        read_frame(4, FILE, 0, 1, 0, 1),
    ]);
    core.arrive_error = Some(3);
    serve_pair(&device, &mut core).unwrap();
    assert_eq!(
        headers(&device),
        [(80, 0, 1), (32, 0, 2), (16, -110, 3), (17, 0, 4)]
    );
    assert!(
        lock(&device.events)
            .windows(4)
            .any(|part| part == [Arrive(3), Write(3), End, Receive])
    );
}

#[test]
fn unexpected_completion_is_checked_as_error_and_discarded() {
    let (device, mut core) = pair([
        default_init_frame(),
        lookup_frame(2, 1, UID, b"file"),
        access_frame(3, 1, UID, 0),
    ]);
    core.outcomes.insert(2, Ok(VfsReply::Done));
    serve_pair(&device, &mut core).unwrap();
    assert_eq!(headers(&device), [(80, 0, 1), (16, -5, 2), (16, 0, 3)]);
    assert_answer_discarded(&device, 2);
}

#[test]
fn frame_error_ends_without_reply_or_another_receive() {
    for (frame, error) in [
        (vec![0; 39], FrameError::Short { read: 39 }),
        (
            {
                let mut bytes = statfs_frame(2, 1);
                bytes.push(0);
                bytes
            },
            FrameError::LengthMismatch {
                declared: 40,
                read: 41,
            },
        ),
    ] {
        let (device, mut core) = pair([default_init_frame(), frame, access_frame(3, 1, UID, 0)]);
        assert!(
            matches!(serve_pair(&device, &mut core).unwrap().error, Some(DriverError::Frame(found)) if found == error)
        );
        assert_eq!(headers(&device), [(80, 0, 1)]);
        assert_eq!(lock(&device.pending).len(), 1);
    }
}

#[test]
fn request_before_init_gets_eio_and_can_negotiate() {
    use Event::*;
    let (device, mut core) = pair([getattr_frame(2, FILE, UID, None), default_init_frame()]);
    assert_eq!(
        serve_pair(&device, &mut core).unwrap().stopped.cause,
        StopCause::DeviceEnd
    );
    assert_eq!(headers(&device), [(16, -5, 2), (80, 0, 1)]);
    assert_eq!(
        *lock(&device.events),
        [
            Receive,
            Write(2),
            End,
            Receive,
            Write(1),
            Ready(46),
            End,
            Receive,
            Arm,
            Close(StopCause::DeviceEnd),
        ]
    );
}

#[test]
fn second_init_gets_eio_and_ends_serving() {
    use Event::*;
    let (device, mut core) = pair([
        default_init_frame(),
        init_frame(2, 46, 0, 0),
        access_frame(3, 1, UID, 0),
    ]);
    assert!(matches!(
        serve_pair(&device, &mut core).unwrap().error,
        Some(DriverError::MalformedInit(Malformed::InitAgain))
    ));
    assert_eq!(headers(&device), [(80, 0, 1), (16, -5, 2)]);
    assert_eq!(
        *lock(&device.events),
        [
            Receive,
            Write(1),
            Ready(46),
            End,
            Receive,
            Arm,
            Close(StopCause::RefusedInit),
            Write(2),
            End
        ]
    );
    assert_eq!(lock(&device.pending).len(), 1);
}

#[test]
fn f73_f85_f91_direct_fits_then_applies_exact_kinds_before_encoding() {
    let (device, mut core) = pair([
        default_init_frame(),
        opendir_frame(2, DIR, UID, 0),
        readdir_frame(3, DIR, 0, 1, 45, 280),
        readdir_frame(4, DIR, 0, 1, 45, 280),
        readdir_frame(5, DIR, 0, 1, 45, 280),
        readdir_frame(6, DIR, 0, 1, 45, 280),
        readdir_frame(7, DIR, 0, 1, 45, 280),
    ]);
    for (id, count) in [(3, 8), (4, 7), (5, 9)] {
        core.outcomes.insert(id, Ok(page(10, 1)));
        let mut kinds = vec![Some(NodeKind::File); count];
        kinds[1] = Some(NodeKind::Directory);
        core.kinds.insert(id, kinds);
    }
    core.outcomes.insert(
        6,
        Ok(VfsReply::Listing(Listing::new(Vec::new(), false).unwrap())),
    );
    core.kinds.insert(6, Vec::new());
    core.outcomes.insert(7, Ok(page(0, 1)));
    core.kinds.insert(7, Vec::new());
    serve_pair(&device, &mut core).unwrap();
    let replies = lock(&device.replies);
    let dirents = parse_dirents(&replies[2]);
    assert_eq!(dirents.len(), 8);
    assert_eq!(dirents[0], (1, 1, 8, b"b".to_vec()));
    assert_eq!(dirents[1], (2, 2, 4, b"c".to_vec()));
    assert_eq!(dirents[7], (8, 8, 8, b"i".to_vec()));
    for (id, errno) in [(4, -5), (5, -5), (6, -22), (7, 0)] {
        assert_eq!(
            reply_header(&replies[usize::try_from(id).unwrap() - 1]),
            (16, errno, id)
        );
    }
    assert_eq!(core.kinds.keys().copied().collect::<Vec<_>>(), [6, 7]);
    let events = lock(&core.events);
    for (id, held, settled) in [
        (3, Held::Answer, Settled::Accepted { entries: 8 }),
        (4, Held::Error, Settled::NotAccepted),
        (5, Held::Error, Settled::NotAccepted),
    ] {
        assert!(events.windows(5).any(|events| events
            == [
                Event::Budget(280),
                Event::Kinds(8),
                Event::Check(held),
                Event::Write(id),
                Event::Settle(settled),
            ]));
    }
}

#[test]
fn negative_lookup_and_getattr_refuse_with_eio_and_keep_serving() {
    use Event::*;

    let mut neg_dir = make_attrs(NodeId(10), NodeKind::Directory, 0o755);
    neg_dir.accessed = None;
    neg_dir.modified = WallTime::from_unix(-1, 0).unwrap();
    neg_dir.changed = None;
    let neg_file = Attributes {
        node: NodeId(FILE),
        kind: NodeKind::File,
        links: 1,
        mode: Mode::new(0o644).unwrap(),
        ..neg_dir.clone()
    };

    let (device, mut core) = pair([
        default_init_frame(),
        lookup_frame(2, 1, UID, b"old"),
        getattr_frame(3, FILE, UID, None),
        lookup_frame(4, 1, UID, b"good"),
        opendir_frame(5, DIR, UID, 0),
        readdir_frame(6, DIR, 0, 1, 0, 280),
    ]);
    core.outcomes.insert(2, Ok(VfsReply::Entry(neg_dir)));
    core.outcomes.insert(3, Ok(VfsReply::Attributes(neg_file)));

    assert_eq!(
        serve_pair(&device, &mut core).unwrap().stopped.cause,
        StopCause::DeviceEnd
    );

    assert_eq!(
        headers(&device),
        [
            (80, 0, 1),
            (16, -Errno::EIO.get(), 2),
            (16, -Errno::EIO.get(), 3),
            (144, 0, 4),
            (32, 0, 5),
            (48, 0, 6),
        ]
    );
    let replies = lock(&device.replies);
    assert_eq!(replies[3][16..24], FILE.to_le_bytes());
    assert_eq!(parse_dirents(&replies[5]), [(1, 1, 0, b"b".to_vec())]);

    let events = lock(&device.events);
    assert_eq!(
        *events,
        [
            Receive,
            Write(1),
            Ready(46),
            End,
            Receive,
            Arrive(2),
            Attest(UID),
            Answer(2),
            Check(Held::Error),
            Write(2),
            Settle(Settled::NotAccepted),
            End,
            Receive,
            Arrive(3),
            Attest(UID),
            Answer(3),
            Check(Held::Error),
            Write(3),
            Settle(Settled::NotAccepted),
            End,
            Receive,
            Arrive(4),
            Attest(UID),
            Answer(4),
            Check(Held::Answer),
            Write(4),
            Settle(Settled::Accepted { entries: 0 }),
            End,
            Receive,
            Arrive(5),
            Attest(UID),
            Answer(5),
            Check(Held::Answer),
            Write(5),
            Settle(Settled::Accepted { entries: 0 }),
            End,
            Receive,
            Arrive(6),
            Answer(6),
            Handle(NodeId(DIR)),
            Budget(280),
            Check(Held::Answer),
            Write(6),
            Settle(Settled::Accepted { entries: 1 }),
            End,
            Receive,
            Arm,
            Close(StopCause::DeviceEnd),
        ]
    );
}

fn saturated_direct_storage(account: &Account) -> DirectStorage<'_> {
    let mut storage = DirectStorage::new(account).unwrap();
    let session = &mut storage.session;
    let init = default_init_frame();
    let (_, Request::Init { reply }) = session.decode(&init).unwrap() else {
        panic!("init refused");
    };
    let config = crate::init::InitConfig::new(4096, 131_072, 12, 9, 1).unwrap();
    session.finish(reply.answer(&config).0).unwrap();
    for unique in 2..=4096 {
        session
            .decode(&getattr_frame(unique, FILE, UID, None))
            .unwrap();
    }
    storage
}

#[test]
fn direct_ingress_keeps_a_token_for_release() {
    let account = Account::new(PROCESS_BYTES);
    let mut storage = saturated_direct_storage(&account);
    let session = &mut storage.session;
    assert!(matches!(
        session.decode(&getattr_frame(4097, FILE, UID, None)),
        Err(DecodeError::Request(error)) if error.malformed == Malformed::Overloaded
    ));
    let bytes = frame(18, 4098, FILE, UID, &[0; 24]);
    assert!(matches!(
        session.decode(&bytes),
        Ok((_, Request::Release { .. }))
    ));
    assert_eq!(session.pending(), 4096);
    assert!(matches!(
        session.decode(&getattr_frame(2, FILE, UID, None)),
        Err(DecodeError::Request(error)) if error.malformed == Malformed::DuplicateUnique
    ));
}

#[test]
fn startup_refuses_each_driver_reservation_and_returns_prior_charges() {
    let mut required = 0;
    for bytes in [
        1_052_672,
        32_768,
        16,
        1_024 * core::mem::size_of::<(u64, HandleKind, HandleCap)>(),
    ] {
        required += bytes;
        let account = Account::new(required - 1);
        assert_eq!(
            DirectStorage::new(&account).unwrap_err(),
            ReserveError::Busy
        );
        assert_eq!(account.reserved(), 0);
        assert_eq!(account.faults(), 0);
    }
    let account = Account::new(required);
    let storage = DirectStorage::new(&account).unwrap();
    assert_eq!(account.reserved(), required);
    drop(storage);
    assert_eq!(account.reserved(), 0);
}

#[test]
fn direct_loop_writes_terminal_success_and_refusal_from_the_startup_workspace() {
    let account = Account::new(PROCESS_BYTES);
    let storage = DirectStorage::new(&account).unwrap();
    let (mut device, mut core) = pair([
        default_init_frame(),
        open_frame(2, FILE, UID, 0),
        release_frame(3, FILE, 1),
        opendir_frame(4, DIR, UID, 0),
        releasedir_frame(5, DIR, 2),
        frame(4095, 6, FILE, UID, &[]),
        destroy_frame(7),
    ]);
    device.terminal_address = storage.session.terminal_address();
    assert!(device.terminal_address.is_some());
    let binding = core.binding;
    let ordinary = account
        .reserve(account.ceiling() - account.reserved())
        .unwrap();
    let ended = serve_direct_prepared(&device, &mut core, binding, storage).unwrap();
    assert_eq!(ended.stopped.cause, StopCause::Destroy);
    assert!(ended.writes_accepted);
    assert_eq!(
        headers(&device),
        [
            (80, 0, 1),
            (32, 0, 2),
            (16, 0, 3),
            (32, 0, 4),
            (16, 0, 5),
            (16, -95, 6),
            (16, 0, 7),
        ]
    );
    assert!(lock(&device.events).contains(&Event::Release(HandleKind::File, NodeId(FILE))));
    assert!(lock(&device.events).contains(&Event::Release(HandleKind::Directory, NodeId(DIR))));
    assert_eq!(account.reserved(), ordinary.bytes());
    drop(ordinary);
    assert_eq!(account.reserved(), 0);
}

#[test]
fn direct_ingress_admits_local_replies_and_malformed_lookup_in_the_last_slot() {
    let account = Account::new(PROCESS_BYTES);
    let mut storage = saturated_direct_storage(&account);
    let session = &mut storage.session;
    let occupied = session.occupied_storage();
    let address = session.terminal_address().unwrap();
    let write = |bytes: &[u8]| {
        assert_eq!(bytes.as_ptr().addr(), address);
        reply_header(bytes)
    };
    let ordinary = account
        .reserve(account.ceiling() - account.reserved())
        .unwrap();
    let flush = frame(25, 4097, FILE, UID, &[0; 24]);
    let (_, Request::Flush { reply, .. }) = session.decode(&flush).unwrap() else {
        panic!("flush refused");
    };
    let written = session.finish_with(reply.ok(), write).unwrap();
    assert_eq!(written, (16, 0, 4097));

    let statfs = frame(17, 4098, FILE, UID, &[]);
    let (_, Request::Statfs { reply }) = session.decode(&statfs).unwrap() else {
        panic!("statfs refused");
    };
    let written = session
        .finish_with(reply.error(Errno::EOPNOTSUPP), write)
        .unwrap();
    assert_eq!(written, (16, -95, 4098));

    let lookup = frame(1, 4099, FILE, UID, b"one\0");
    let refused = session.decode(&lookup);
    assert!(matches!(
        refused,
        Err(DecodeError::Request(error))
            if error.malformed == Malformed::Overloaded && error.errno().is_none()
    ));

    let malformed_lookup = frame(1, 4100, FILE, UID, b"bad/name\0");
    let Err(DecodeError::Request(error)) = session.decode(&malformed_lookup) else {
        panic!("malformed lookup was admitted");
    };
    assert_eq!(
        error.malformed,
        Malformed::Name(ironafs_vfs::NameError::Slash)
    );
    let written = session
        .finish_with(error.into_reply().unwrap(), write)
        .unwrap();
    assert_eq!(written, (16, -22, 4100));
    assert_eq!(session.pending(), 4095);
    assert_eq!(session.occupied_storage(), occupied);
    assert_eq!(account.reserved(), account.ceiling());
    drop(storage);
    assert_eq!(account.reserved(), ordinary.bytes());
    drop(ordinary);
    assert_eq!(account.reserved(), 0);
}

#[test]
fn direct_session_keeps_its_charges_when_moved_out_of_the_driver_storage() {
    let account = Account::new(PROCESS_BYTES);
    let DirectStorage {
        buffer,
        session,
        handles,
        _charges: charges,
    } = DirectStorage::new(&account).unwrap();
    drop(buffer);
    drop(handles);
    drop(charges);
    assert_eq!(account.reserved(), 32_768 + 16);
    drop(session);
    assert_eq!(account.reserved(), 0);
}
