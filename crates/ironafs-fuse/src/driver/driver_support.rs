// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Deterministic channel device, scripted attachment and wire helpers for
//! the `/dev/fuse` driver tests. No sleep, no polling, and every wait
//! carries a bounded timeout.

use core::num::NonZeroU32;
use core::sync::atomic::{AtomicU64, Ordering};
use std::collections::{BTreeMap, VecDeque};
use std::io;
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use ironafs_test_support::{Flag, ScriptedCore, SeededClock};
use ironafs_time::{Clock as _, WallTime};
use ironafs_vfs::{
    AccessMask, Ack, Attestation, Attributes, BindingId, ByteRange, CallerCap, Completion, Cookie,
    Core, Displayed, Envelope, Extensions, FileSize, HandleCap, Ingress, ListingBudget, Mode, Name,
    NodeId, NodeKind, Open, Promise, PurgeFailed, RequestId, StatusChange, VfsError,
};

use super::{Attachment, Device, DriverError, Ended, serve};
use crate::init::INIT_EXT;

/// Upper bound on every synchronization wait in driver tests.
const WAIT_LIMIT: Duration = Duration::from_secs(5);

/// `ENODEV` on Linux and macOS.
pub(super) const ENODEV_CODE: i32 = 19;

/// One-shot latch with bounded wait.
#[derive(Debug, Default)]
pub(super) struct Gate {
    open: Mutex<bool>,
    ready: Condvar,
}

impl Gate {
    pub(super) fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }

    pub(super) fn open(&self) {
        let mut guard = self.open.lock().unwrap_or_else(PoisonError::into_inner);
        *guard = true;
        self.ready.notify_all();
    }

    #[track_caller]
    pub(super) fn wait(&self, label: &str) {
        let guard = self.open.lock().unwrap_or_else(PoisonError::into_inner);
        let (guard, result) = self
            .ready
            .wait_timeout_while(guard, WAIT_LIMIT, |open| !*open)
            .unwrap_or_else(PoisonError::into_inner);
        assert!(
            *guard && !result.timed_out(),
            "timed out waiting for {label}"
        );
    }
}

#[derive(Debug)]
struct QueueState<T> {
    items: VecDeque<T>,
    closed: bool,
}

#[derive(Debug)]
struct Queue<T> {
    state: Mutex<QueueState<T>>,
    ready: Condvar,
}

impl<T> Queue<T> {
    fn new() -> Self {
        Self {
            state: Mutex::new(QueueState {
                items: VecDeque::new(),
                closed: false,
            }),
            ready: Condvar::new(),
        }
    }

    fn push(&self, item: T) -> bool {
        let mut guard = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        if guard.closed {
            return false;
        }
        guard.items.push_back(item);
        self.ready.notify_all();
        true
    }

    fn close(&self) {
        let mut guard = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        guard.closed = true;
        self.ready.notify_all();
    }

    fn pop(&self) -> Option<T> {
        let mut guard = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        while guard.items.is_empty() && !guard.closed {
            guard = self
                .ready
                .wait(guard)
                .unwrap_or_else(PoisonError::into_inner);
        }
        guard.items.pop_front()
    }

    #[track_caller]
    fn pop_timeout(&self, label: &str) -> T {
        let guard = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        let (mut guard, result) = self
            .ready
            .wait_timeout_while(guard, WAIT_LIMIT, |state| {
                state.items.is_empty() && !state.closed
            })
            .unwrap_or_else(PoisonError::into_inner);
        assert!(!result.timed_out(), "timed out waiting for {label}");
        guard
            .items
            .pop_front()
            .unwrap_or_else(|| panic!("queue closed while waiting for {label}"))
    }
}

/// Fault or pause applied when [`ChannelDevice::send`] sees a matching
/// reply `unique`.
pub(super) enum SendHook {
    Fail {
        error: io::Error,
        triggered: Arc<Gate>,
    },
    ShortWrite {
        written: usize,
        triggered: Arc<Gate>,
    },
    PauseThen {
        entered: Arc<Gate>,
        release: Arc<Gate>,
        error: Option<io::Error>,
    },
}

#[derive(Default)]
struct DeviceHooks {
    eintr_once: bool,
    by_unique: BTreeMap<u64, SendHook>,
    min_receive_buffer: Option<usize>,
}

/// In-memory message-channel [`Device`]. When its [`ChannelPeer`] drops,
/// `receive` returns `Ok(0)` and `send` returns `ENODEV`.
pub(super) struct ChannelDevice {
    requests: Queue<Vec<u8>>,
    replies: Queue<Vec<u8>>,
    hooks: Mutex<DeviceHooks>,
}

impl ChannelDevice {
    pub(super) fn pair() -> (Arc<Self>, ChannelPeer) {
        let device = Arc::new(Self {
            requests: Queue::new(),
            replies: Queue::new(),
            hooks: Mutex::new(DeviceHooks::default()),
        });
        let peer = ChannelPeer {
            device: Arc::clone(&device),
        };
        (device, peer)
    }

    pub(super) fn arm_eintr_once(&self) {
        self.hooks
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .eintr_once = true;
    }

    pub(super) fn arm_send_hook(&self, unique: u64, hook: SendHook) {
        self.hooks
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .by_unique
            .insert(unique, hook);
    }

    pub(super) fn min_receive_buffer(&self) -> Option<usize> {
        self.hooks
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .min_receive_buffer
    }
}

impl Device for ChannelDevice {
    fn receive(&self, buffer: &mut [u8]) -> io::Result<usize> {
        let inject_eintr = {
            let mut hooks = self.hooks.lock().unwrap_or_else(PoisonError::into_inner);
            let offered = buffer.len();
            let min = match hooks.min_receive_buffer {
                Some(seen) => seen.min(offered),
                None => offered,
            };
            hooks.min_receive_buffer = Some(min);
            let value = hooks.eintr_once;
            hooks.eintr_once = false;
            value
        };
        if inject_eintr {
            return Err(io::Error::from(io::ErrorKind::Interrupted));
        }
        let Some(frame) = self.requests.pop() else {
            return Ok(0);
        };
        if frame.len() > buffer.len() {
            return Err(io::Error::from_raw_os_error(22));
        }
        buffer[..frame.len()].copy_from_slice(&frame);
        Ok(frame.len())
    }

    fn send(&self, reply: &[u8]) -> io::Result<usize> {
        let unique = reply
            .get(8..16)
            .and_then(|bytes| bytes.try_into().ok())
            .map(u64::from_le_bytes);
        let hook = unique.and_then(|id| {
            self.hooks
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .by_unique
                .remove(&id)
        });
        if let Some(hook) = hook {
            match hook {
                SendHook::Fail { error, triggered } => {
                    triggered.open();
                    return Err(error);
                }
                SendHook::ShortWrite { written, triggered } => {
                    triggered.open();
                    return Ok(written);
                }
                SendHook::PauseThen {
                    entered,
                    release,
                    error,
                } => {
                    entered.open();
                    release.wait("send pause release");
                    if let Some(error) = error {
                        return Err(error);
                    }
                }
            }
        }
        if self.replies.push(reply.to_vec()) {
            Ok(reply.len())
        } else {
            Err(io::Error::from_raw_os_error(ENODEV_CODE))
        }
    }
}

/// The test's side of a [`ChannelDevice`]. Dropping it closes both ends.
pub(super) struct ChannelPeer {
    device: Arc<ChannelDevice>,
}

impl ChannelPeer {
    pub(super) fn send_request(&self, frame: Vec<u8>) {
        assert!(self.device.requests.push(frame), "request channel closed");
    }

    #[track_caller]
    pub(super) fn recv_reply(&self) -> Vec<u8> {
        self.device.replies.pop_timeout("FUSE reply")
    }

    pub(super) fn device(&self) -> &ChannelDevice {
        &self.device
    }
}

impl Drop for ChannelPeer {
    fn drop(&mut self) {
        self.device.requests.close();
        self.device.replies.close();
    }
}

struct ReadPause {
    entered: Arc<Gate>,
    release: Arc<Gate>,
}

/// Wraps [`ScriptedCore`] to notify deterministic test waiters when
/// requests enter the core or when `read` pauses.
struct HookedCore {
    core: Arc<ScriptedCore>,
    notify_state: Mutex<u64>,
    notify_cv: Condvar,
    read_pause: Mutex<Option<ReadPause>>,
    release_calls: AtomicU64,
}

impl HookedCore {
    fn new(core: Arc<ScriptedCore>) -> Self {
        Self {
            core,
            notify_state: Mutex::new(0),
            notify_cv: Condvar::new(),
            read_pause: Mutex::new(None),
            release_calls: AtomicU64::new(0),
        }
    }

    fn bump(&self) {
        let mut count = self
            .notify_state
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        *count = count.saturating_add(1);
        self.notify_cv.notify_all();
    }
}

impl Core for HookedCore {
    fn lookup(&self, envelope: Envelope, caller: &CallerCap, parent: NodeId, name: Name) {
        self.core.lookup(envelope, caller, parent, name);
        self.bump();
    }

    fn get_attributes(&self, envelope: Envelope, caller: &CallerCap, node: NodeId) {
        self.core.get_attributes(envelope, caller, node);
        self.bump();
    }

    fn access(&self, envelope: Envelope, caller: &CallerCap, node: NodeId, mask: AccessMask) {
        self.core.access(envelope, caller, node, mask);
        self.bump();
    }

    fn open(&self, envelope: Envelope, caller: &CallerCap, open: Open) {
        self.core.open(envelope, caller, open);
        self.bump();
    }

    fn open_directory(&self, envelope: Envelope, caller: &CallerCap, node: NodeId) {
        self.core.open_directory(envelope, caller, node);
        self.bump();
    }

    fn read_link(&self, envelope: Envelope, caller: &CallerCap, node: NodeId) {
        self.core.read_link(envelope, caller, node);
        self.bump();
    }

    fn statistics(&self, envelope: Envelope, caller: &CallerCap, node: NodeId) {
        self.core.statistics(envelope, caller, node);
        self.bump();
    }

    fn read(&self, envelope: Envelope, handle: &HandleCap, range: ByteRange) {
        let pause = self
            .read_pause
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
        if let Some(pause) = pause {
            pause.entered.open();
            pause.release.wait("core.read pause release");
        }
        self.core.read(envelope, handle, range);
        self.bump();
    }

    fn read_directory(
        &self,
        envelope: Envelope,
        handle: &HandleCap,
        cookie: Cookie,
        budget: ListingBudget,
    ) {
        self.core.read_directory(envelope, handle, cookie, budget);
        self.bump();
    }

    fn get_information(&self, envelope: Envelope, handle: &HandleCap) {
        self.core.get_information(envelope, handle);
        self.bump();
    }

    fn forget(&self, binding: BindingId, node: NodeId, count: u64) {
        self.core.forget(binding, node, count);
        self.bump();
    }

    fn release(&self, binding: BindingId, request: RequestId, handle: HandleCap) {
        self.release_calls.fetch_add(1, Ordering::Relaxed);
        Core::release(self.core.as_ref(), binding, request, handle);
        self.bump();
    }

    fn release_directory(&self, binding: BindingId, request: RequestId, handle: HandleCap) {
        self.release_calls.fetch_add(1, Ordering::Relaxed);
        self.core.release_directory(binding, request, handle);
        self.bump();
    }

    fn cancel(&self, binding: BindingId, request: RequestId) {
        self.core.cancel(binding, request);
        self.bump();
    }

    fn acknowledge(&self, binding: BindingId, ack: Ack) {
        self.core.acknowledge(binding, ack);
    }

    fn purge_failed(&self, binding: BindingId, report: PurgeFailed) {
        Core::purge_failed(self.core.as_ref(), binding, report);
    }
}

/// [`Attachment`] backed by [`ScriptedCore`] and [`SeededClock`].
pub(super) struct TestAttachment {
    hooked: HookedCore,
    binding: BindingId,
    root: NodeId,
    clock: SeededClock,
    detached: Arc<Gate>,
    completion_polls: Mutex<u64>,
    completion_cv: Condvar,
}

impl TestAttachment {
    pub(super) fn new(core: Arc<ScriptedCore>, binding: BindingId, root: NodeId) -> Arc<Self> {
        Arc::new(Self {
            hooked: HookedCore::new(core),
            binding,
            root,
            clock: SeededClock::from_seed(1),
            detached: Gate::new(),
            completion_polls: Mutex::new(0),
            completion_cv: Condvar::new(),
        })
    }

    pub(super) fn arm_read_pause(&self, entered: Arc<Gate>, release: Arc<Gate>) {
        *self
            .hooked
            .read_pause
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = Some(ReadPause { entered, release });
    }

    pub(super) fn completion_poll_count(&self) -> u64 {
        *self
            .completion_polls
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    #[track_caller]
    pub(super) fn wait_completion_polls_above(&self, before: u64) {
        let guard = self
            .completion_polls
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let (guard, result) = self
            .completion_cv
            .wait_timeout_while(guard, WAIT_LIMIT, |count| *count <= before)
            .unwrap_or_else(PoisonError::into_inner);
        assert!(
            *guard > before && !result.timed_out(),
            "timed out waiting for answerer to loop to next_completion"
        );
    }

    #[track_caller]
    pub(super) fn wait_open_requests(&self, expected: usize) {
        let guard = self
            .hooked
            .notify_state
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let (_guard, result) = self
            .hooked
            .notify_cv
            .wait_timeout_while(guard, WAIT_LIMIT, |_| {
                self.hooked.core.open_requests(self.binding).len() < expected
            })
            .unwrap_or_else(PoisonError::into_inner);
        assert!(
            !result.timed_out(),
            "timed out waiting for {expected} open requests"
        );
    }

    #[track_caller]
    pub(super) fn wait_open_handles(&self, expected: usize) {
        let guard = self
            .hooked
            .notify_state
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let (_guard, result) = self
            .hooked
            .notify_cv
            .wait_timeout_while(guard, WAIT_LIMIT, |_| {
                self.hooked.core.open_handles(self.binding) != expected
            })
            .unwrap_or_else(PoisonError::into_inner);
        assert!(
            !result.timed_out(),
            "timed out waiting for {expected} open handles"
        );
    }

    pub(super) fn release_calls(&self) -> u64 {
        self.hooked.release_calls.load(Ordering::Relaxed)
    }

    #[track_caller]
    pub(super) fn wait_detached(&self) {
        self.detached.wait("attachment.detach");
    }
}

impl Attachment for TestAttachment {
    fn core(&self) -> &dyn Core {
        &self.hooked
    }

    fn binding(&self) -> BindingId {
        self.binding
    }

    fn root(&self) -> NodeId {
        self.root
    }

    fn ingress(&self, request: RequestId) -> Result<Ingress, VfsError> {
        let arrival = self.clock.sample().map_err(|_| VfsError::TimedOut)?;
        Ok(Ingress {
            request,
            arrival,
            cancel: Arc::new(Flag::default()),
        })
    }

    fn attest(&self, uid: u32) -> Result<CallerCap, VfsError> {
        self.hooked
            .core
            .mint_caller(self.binding, Attestation::FuseUid { uid })
    }

    fn next_completion(&self) -> Option<(RequestId, Completion)> {
        {
            let mut count = self
                .completion_polls
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            *count = count.saturating_add(1);
            self.completion_cv.notify_all();
        }
        self.hooked.core.wait_completion(self.binding)
    }

    fn detach(&self) {
        self.hooked.core.detach(self.binding);
        self.detached.open();
    }
}

type ServeOutcome = Mutex<Option<Result<Ended, DriverError>>>;

/// Runs `serve` on a thread and reports its result through a bounded
/// condvar wait so no test can hang indefinitely.
pub(super) struct ServeHandle {
    outcome: Arc<(ServeOutcome, Condvar)>,
    thread: JoinHandle<()>,
}

impl ServeHandle {
    pub(super) fn spawn(device: Arc<ChannelDevice>, attachment: Arc<TestAttachment>) -> Self {
        let outcome = Arc::new((Mutex::new(None), Condvar::new()));
        let slot = Arc::clone(&outcome);
        let thread = thread::spawn(move || {
            let result = serve(device.as_ref(), attachment.as_ref());
            let mut guard = slot.0.lock().unwrap_or_else(PoisonError::into_inner);
            *guard = Some(result);
            slot.1.notify_all();
        });
        Self { outcome, thread }
    }

    #[track_caller]
    pub(super) fn join(self) -> Result<Ended, DriverError> {
        let guard = self
            .outcome
            .0
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let (mut guard, result) = self
            .outcome
            .1
            .wait_timeout_while(guard, WAIT_LIMIT, |slot| slot.is_none())
            .unwrap_or_else(PoisonError::into_inner);
        assert!(!result.timed_out(), "timed out waiting for serve to return");
        let ended = guard.take().unwrap();
        drop(guard);
        self.thread.join().unwrap();
        ended
    }
}

pub(super) fn make_attrs(node: NodeId, kind: NodeKind, mode_bits: u32) -> Attributes {
    let ts = WallTime::from_unix(1_700_000_000, 0).unwrap();
    Attributes {
        node,
        kind,
        size: FileSize::new(0).unwrap(),
        links: if kind == NodeKind::Directory { 2 } else { 1 },
        mode: Mode::new(mode_bits).unwrap(),
        owner: Displayed::Posix(NonZeroU32::new(1000).unwrap()),
        group: Displayed::Posix(NonZeroU32::new(100).unwrap()),
        accessed: ts,
        modified: ts,
        changed: ts,
        created: None,
        data_version: 1,
        status_change: StatusChange::None,
        promise: Promise::none(),
        extensions: Extensions::new(),
    }
}

fn frame(opcode: u32, unique: u64, nodeid: u64, uid: u32, body: &[u8]) -> Vec<u8> {
    let len = u32::try_from(40 + body.len()).unwrap();
    [
        &len.to_le_bytes()[..],
        &opcode.to_le_bytes(),
        &unique.to_le_bytes(),
        &nodeid.to_le_bytes(),
        &uid.to_le_bytes(),
        &100u32.to_le_bytes(),
        &42u32.to_le_bytes(),
        &[0; 4],
        body,
    ]
    .concat()
}

pub(super) fn init_frame(unique: u64, minor: u32, flags: u32, flags2: u32) -> Vec<u8> {
    let mut body = [7u32, minor, 131_072, flags].map(u32::to_le_bytes).concat();
    if u64::from(flags) & INIT_EXT.bits() != 0 {
        body.extend_from_slice(&flags2.to_le_bytes());
        body.resize(64, 0);
    }
    frame(26, unique, 0, 0, &body)
}

pub(super) fn negotiate_default(peer: &ChannelPeer) {
    let flags = u32::try_from(INIT_EXT.bits()).unwrap();
    peer.send_request(init_frame(1, 46, flags, 1 << 6));
    let reply = peer.recv_reply();
    assert_eq!(reply_header(&reply), (80, 0, 1));
}

pub(super) fn lookup_frame(unique: u64, parent: u64, uid: u32, name: &[u8]) -> Vec<u8> {
    let mut body = name.to_vec();
    body.push(0);
    frame(1, unique, parent, uid, &body)
}

pub(super) fn getattr_frame(unique: u64, node: u64, uid: u32, fh: Option<u64>) -> Vec<u8> {
    let (flags, handle) = fh.map_or((0u32, 0u64), |id| (1, id));
    let body = [&flags.to_le_bytes()[..], &[0; 4], &handle.to_le_bytes()].concat();
    frame(3, unique, node, uid, &body)
}

pub(super) fn statx_frame(unique: u64, node: u64, uid: u32, fh: Option<u64>) -> Vec<u8> {
    let (flags, handle) = fh.map_or((0u32, 0u64), |id| (1, id));
    let body = [
        &flags.to_le_bytes()[..],
        &[0; 4],
        &handle.to_le_bytes(),
        &[0; 8],
    ]
    .concat();
    frame(52, unique, node, uid, &body)
}

pub(super) fn open_frame(unique: u64, node: u64, uid: u32, flags: u32) -> Vec<u8> {
    let body = [&flags.to_le_bytes()[..], &[0; 4]].concat();
    frame(14, unique, node, uid, &body)
}

pub(super) fn opendir_frame(unique: u64, node: u64, uid: u32, flags: u32) -> Vec<u8> {
    let body = [&flags.to_le_bytes()[..], &[0; 4]].concat();
    frame(27, unique, node, uid, &body)
}

pub(super) fn read_frame(
    unique: u64,
    node: u64,
    uid: u32,
    fh: u64,
    offset: u64,
    size: u32,
) -> Vec<u8> {
    let body = [
        &fh.to_le_bytes()[..],
        &offset.to_le_bytes(),
        &size.to_le_bytes(),
        &[0; 20],
    ]
    .concat();
    frame(15, unique, node, uid, &body)
}

pub(super) fn readdir_frame(
    unique: u64,
    node: u64,
    uid: u32,
    fh: u64,
    offset: u64,
    size: u32,
) -> Vec<u8> {
    let body = [
        &fh.to_le_bytes()[..],
        &offset.to_le_bytes(),
        &size.to_le_bytes(),
        &[0; 20],
    ]
    .concat();
    frame(28, unique, node, uid, &body)
}

pub(super) fn release_frame(unique: u64, node: u64, fh: u64) -> Vec<u8> {
    let body = [&fh.to_le_bytes()[..], &[0; 16]].concat();
    frame(18, unique, node, 0, &body)
}

pub(super) fn releasedir_frame(unique: u64, node: u64, fh: u64) -> Vec<u8> {
    let body = [&fh.to_le_bytes()[..], &[0; 16]].concat();
    frame(29, unique, node, 0, &body)
}

pub(super) fn access_frame(unique: u64, node: u64, uid: u32, mask: u32) -> Vec<u8> {
    let body = [&mask.to_le_bytes()[..], &[0; 4]].concat();
    frame(34, unique, node, uid, &body)
}

pub(super) fn forget_frame(unique: u64, node: u64, nlookup: u64) -> Vec<u8> {
    frame(2, unique, node, 0, &nlookup.to_le_bytes())
}

pub(super) fn interrupt_frame(unique: u64, target: u64) -> Vec<u8> {
    frame(36, unique, 0, 0, &target.to_le_bytes())
}

pub(super) fn destroy_frame(unique: u64) -> Vec<u8> {
    frame(38, unique, 0, 0, &[])
}

pub(super) fn statfs_frame(unique: u64, node: u64) -> Vec<u8> {
    frame(17, unique, node, 0, &[])
}

pub(super) fn readlink_frame(unique: u64, node: u64, uid: u32) -> Vec<u8> {
    frame(5, unique, node, uid, &[])
}

pub(super) fn setxattr_frame(
    unique: u64,
    node: u64,
    uid: u32,
    name: &[u8],
    value: &[u8],
) -> Vec<u8> {
    let size = u32::try_from(value.len()).unwrap();
    let mut body = Vec::with_capacity(8 + name.len() + 1 + value.len());
    body.extend_from_slice(&size.to_le_bytes());
    body.extend_from_slice(&0u32.to_le_bytes());
    body.extend_from_slice(name);
    body.push(0);
    body.extend_from_slice(value);
    frame(21, unique, node, uid, &body)
}

pub(super) fn notify_reply_frame(unique: u64, body: &[u8]) -> Vec<u8> {
    frame(41, unique, 0, 0, body)
}

pub(super) fn reply_header(bytes: &[u8]) -> (u32, i32, u64) {
    (
        u32::from_le_bytes(bytes[0..4].try_into().unwrap()),
        i32::from_le_bytes(bytes[4..8].try_into().unwrap()),
        u64::from_le_bytes(bytes[8..16].try_into().unwrap()),
    )
}

pub(super) fn parse_dirents(reply: &[u8]) -> Vec<(u64, u64, u32, Vec<u8>)> {
    let mut rest = &reply[16..];
    let mut out = Vec::new();
    while !rest.is_empty() {
        let ino = u64::from_le_bytes(rest[0..8].try_into().unwrap());
        let off = u64::from_le_bytes(rest[8..16].try_into().unwrap());
        let raw_len = u32::from_le_bytes(rest[16..20].try_into().unwrap());
        let namelen = usize::try_from(raw_len).unwrap();
        let kind = u32::from_le_bytes(rest[20..24].try_into().unwrap());
        let name = rest[24..24 + namelen].to_vec();
        let record_len = (24 + namelen).next_multiple_of(8);
        rest = &rest[record_len..];
        out.push((ino, off, kind, name));
    }
    out
}
