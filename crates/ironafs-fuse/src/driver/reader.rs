// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The `/dev/fuse` reader: decides each decoded request and dispatches it
//! in arrival order on the caller's thread.

use std::io;

use ironafs_vfs::{
    AccessMask, ByteRange, Cookie, Envelope, Extensions, HandleCap, ListingBudget, Name, NodeId,
    Open as VfsOpen, RequestId,
};

use super::{
    Attachment, DRIVER_ID_FLOOR, Device, DriverError, EndReason, HandleEntry, HandleKind,
    HandleSlot, PendingReply, RECEIVE_BUFFER_SIZE, SendOutcome, SharedState, convert, is_enodev,
    release_handle, send_reply, swap_node_id,
};
use crate::init::{DRIVER_INIT_CONFIG, InitRequest};
use crate::reply::{InitAnswer, Reply, ReplyTo, shape};
use crate::request::{
    DecodeError, ForgetBatch, Header, Malformed, Open as FuseOpen, Request, RequestError,
};
use crate::{Errno, errno};

/// A caller operation to submit to [`Core`](ironafs_vfs::Core).
#[derive(Debug, PartialEq, Eq)]
pub(super) enum CallerOp {
    Lookup { parent: NodeId, name: Name },
    GetAttributes { node: NodeId },
    Access { node: NodeId, mask: AccessMask },
    Open(VfsOpen),
    OpenDirectory { node: NodeId },
    ReadLink { node: NodeId },
}

/// Which handle kind a handle operation accepts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ExpectedHandle {
    Any,
    File,
    Directory,
}

impl ExpectedHandle {
    const fn matches(self, kind: HandleKind) -> bool {
        match self {
            Self::Any => true,
            Self::File => matches!(kind, HandleKind::File),
            Self::Directory => matches!(kind, HandleKind::Directory),
        }
    }
}

/// A handle operation to submit to [`Core`](ironafs_vfs::Core).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum HandleOp {
    GetInformation,
    Read(ByteRange),
    ReadDirectory {
        cookie: Cookie,
        budget: ListingBudget,
    },
}

/// A no-reply binding operation to call on [`Core`](ironafs_vfs::Core).
#[derive(Debug)]
pub(super) enum BindingOp<'a> {
    Forget { node: NodeId, count: u64 },
    BatchForget(ForgetBatch<'a>),
    Cancel(RequestId),
}

/// Pure decision for one decoded FUSE request.
#[derive(Debug)]
pub(super) enum Decision<'a> {
    ReplyNow(Reply),
    Init {
        offered: InitRequest,
        reply: Reply,
        answer: InitAnswer,
    },
    Destroy(Reply),
    Caller {
        op: CallerOp,
        reply: PendingReply,
    },
    Handle {
        fh: u64,
        expected: ExpectedHandle,
        op: HandleOp,
        reply: PendingReply,
    },
    Release {
        fh: u64,
        kind: HandleKind,
        reply: ReplyTo<shape::Empty>,
    },
    Binding(BindingOp<'a>),
    Ignore,
}

/// Decides whether a decoded request is answered immediately or forwarded
/// to the core, without touching locks, I/O or threads.
pub(super) fn decide_request<'a>(
    root: NodeId,
    header: Header,
    request: Request<'a>,
) -> Result<Decision<'a>, DriverError> {
    if header.unique >= DRIVER_ID_FLOOR {
        return Err(DriverError::RequestIdOutOfRange(header.unique));
    }
    Ok(match request {
        Request::Init { reply } => {
            let offered = *reply.request();
            let (reply, answer) = reply.answer(&DRIVER_INIT_CONFIG);
            Decision::Init {
                offered,
                reply,
                answer,
            }
        }
        Request::Destroy { reply } => Decision::Destroy(reply.ok()),
        Request::Flush { reply, .. } => Decision::ReplyNow(reply.ok()),
        Request::Statfs { reply } => Decision::ReplyNow(reply.error(Errno::EOPNOTSUPP)),
        Request::NotDecoded { opcode, reply } => {
            Decision::ReplyNow(reply.error(errno::for_read_only_mount(opcode)))
        }
        Request::Unknown { reply, .. } => Decision::ReplyNow(reply.error(Errno::EOPNOTSUPP)),
        Request::NotifyReply => Decision::Ignore,
        Request::Forget { nlookup } => match swap_node_id(root, header.nodeid) {
            Some(node) => Decision::Binding(BindingOp::Forget {
                node: NodeId(node),
                count: nlookup,
            }),
            None => Decision::Ignore,
        },
        Request::BatchForget(batch) => Decision::Binding(BindingOp::BatchForget(batch)),
        Request::Interrupt { target } => {
            if target < DRIVER_ID_FLOOR {
                Decision::Binding(BindingOp::Cancel(RequestId(target)))
            } else {
                Decision::Ignore
            }
        }
        other => decide_core_request(root, header.nodeid, other),
    })
}

fn decide_core_request<'a>(root: NodeId, nodeid: u64, request: Request<'a>) -> Decision<'a> {
    match request {
        Request::Lookup { name, reply } => match swap_node_id(root, nodeid) {
            Some(parent) => Decision::Caller {
                op: CallerOp::Lookup {
                    parent: NodeId(parent),
                    name,
                },
                reply: PendingReply::Entry(reply),
            },
            None => Decision::ReplyNow(reply.error(Errno::ESTALE)),
        },
        Request::Getattr {
            fh: Some(fh),
            reply,
        } => Decision::Handle {
            fh,
            expected: ExpectedHandle::Any,
            op: HandleOp::GetInformation,
            reply: PendingReply::Attr(reply),
        },
        Request::Getattr { fh: None, reply } => match swap_node_id(root, nodeid) {
            Some(node) => Decision::Caller {
                op: CallerOp::GetAttributes { node: NodeId(node) },
                reply: PendingReply::Attr(reply),
            },
            None => Decision::ReplyNow(reply.error(Errno::ESTALE)),
        },
        Request::Statx {
            fh: Some(fh),
            reply,
            ..
        } => Decision::Handle {
            fh,
            expected: ExpectedHandle::Any,
            op: HandleOp::GetInformation,
            reply: PendingReply::Statx(reply),
        },
        Request::Statx {
            fh: None, reply, ..
        } => match swap_node_id(root, nodeid) {
            Some(node) => Decision::Caller {
                op: CallerOp::GetAttributes { node: NodeId(node) },
                reply: PendingReply::Statx(reply),
            },
            None => Decision::ReplyNow(reply.error(Errno::ESTALE)),
        },
        Request::Readlink { reply } => match swap_node_id(root, nodeid) {
            Some(node) => Decision::Caller {
                op: CallerOp::ReadLink { node: NodeId(node) },
                reply: PendingReply::Readlink(reply),
            },
            None => Decision::ReplyNow(reply.error(Errno::ESTALE)),
        },
        Request::Access { mask, reply } => decide_access(root, nodeid, mask, reply),
        Request::Open { open, reply } => decide_open(root, nodeid, open, reply),
        Request::Opendir { open, reply } => decide_opendir(root, nodeid, open, reply),
        Request::Read { read, reply } => match convert::read_range(&read) {
            Ok(range) => Decision::Handle {
                fh: read.fh,
                expected: ExpectedHandle::File,
                op: HandleOp::Read(range),
                reply: PendingReply::Data(reply),
            },
            Err(errno) => Decision::ReplyNow(reply.error(errno)),
        },
        Request::Readdir { read, reply } => match convert::readdir_request(&read) {
            Ok((cookie, budget)) => Decision::Handle {
                fh: read.fh,
                expected: ExpectedHandle::Directory,
                op: HandleOp::ReadDirectory { cookie, budget },
                reply: PendingReply::Readdir(reply),
            },
            Err(errno) => Decision::ReplyNow(reply.error(errno)),
        },
        Request::Release { release, reply } => Decision::Release {
            fh: release.fh,
            kind: HandleKind::File,
            reply,
        },
        Request::Releasedir { release, reply } => Decision::Release {
            fh: release.fh,
            kind: HandleKind::Directory,
            reply,
        },
        Request::Init { .. }
        | Request::Destroy { .. }
        | Request::Flush { .. }
        | Request::Statfs { .. }
        | Request::NotDecoded { .. }
        | Request::Unknown { .. }
        | Request::NotifyReply
        | Request::Forget { .. }
        | Request::BatchForget(_)
        | Request::Interrupt { .. } => Decision::Ignore,
    }
}

fn decide_access(
    root: NodeId,
    nodeid: u64,
    mask: u32,
    reply: ReplyTo<shape::Empty>,
) -> Decision<'static> {
    let Some(node) = swap_node_id(root, nodeid) else {
        return Decision::ReplyNow(reply.error(Errno::ESTALE));
    };
    match convert::access_mask(mask) {
        Ok(mask) => Decision::Caller {
            op: CallerOp::Access {
                node: NodeId(node),
                mask,
            },
            reply: PendingReply::Empty(reply),
        },
        Err(errno) => Decision::ReplyNow(reply.error(errno)),
    }
}

fn decide_open(
    root: NodeId,
    nodeid: u64,
    open: FuseOpen,
    reply: ReplyTo<shape::Open>,
) -> Decision<'static> {
    let Some(node) = swap_node_id(root, nodeid) else {
        return Decision::ReplyNow(reply.error(Errno::ESTALE));
    };
    match convert::open_request(NodeId(node), open) {
        Ok(open) => Decision::Caller {
            op: CallerOp::Open(open),
            reply: PendingReply::Open(reply),
        },
        Err(errno) => Decision::ReplyNow(reply.error(errno)),
    }
}

fn decide_opendir(
    root: NodeId,
    nodeid: u64,
    open: FuseOpen,
    reply: ReplyTo<shape::Opendir>,
) -> Decision<'static> {
    let Some(node) = swap_node_id(root, nodeid) else {
        return Decision::ReplyNow(reply.error(Errno::ESTALE));
    };
    match convert::check_opendir(open) {
        Ok(()) => Decision::Caller {
            op: CallerOp::OpenDirectory { node: NodeId(node) },
            reply: PendingReply::Opendir(reply),
        },
        Err(errno) => Decision::ReplyNow(reply.error(errno)),
    }
}

/// Runs the reader loop until the device ends or a fatal error occurs,
/// then detaches the binding so the answerer drains and exits.
pub(super) fn run<D: Device + ?Sized, A: Attachment + ?Sized>(
    device: &D,
    attachment: &A,
    state: &SharedState,
    root: NodeId,
) {
    let mut buffer = vec![0_u8; RECEIVE_BUFFER_SIZE];
    while state.lock().is_running() {
        let len = match device.receive(&mut buffer) {
            Ok(0) => {
                state.lock().close(EndReason::Eof);
                break;
            }
            Ok(len) => len,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(error) if is_enodev(&error) => {
                state.lock().close(EndReason::DeviceGone);
                break;
            }
            Err(error) => {
                state.lock().fail(DriverError::Receive(error));
                break;
            }
        };
        let Some(frame) = buffer.get(..len) else {
            state.lock().fail(DriverError::Receive(io::Error::new(
                io::ErrorKind::InvalidData,
                "device receive returned more bytes than the buffer",
            )));
            break;
        };
        if !handle_frame(device, attachment, state, root, frame) {
            break;
        }
    }
    attachment.detach();
}

fn handle_frame<D: Device + ?Sized, A: Attachment + ?Sized>(
    device: &D,
    attachment: &A,
    state: &SharedState,
    root: NodeId,
    frame: &[u8],
) -> bool {
    let decoded = {
        let mut guard = state.lock();
        if !guard.is_running() {
            return false;
        }
        guard.session.decode(frame)
    };
    match decoded {
        Err(DecodeError::Frame(error)) => {
            state.lock().fail(DriverError::Frame(error));
            false
        }
        Err(DecodeError::Request(error)) => handle_decode_refusal(device, state, error),
        Ok((header, request)) => match decide_request(root, header, request) {
            Ok(decision) => execute_decision(device, attachment, state, root, header, decision),
            Err(error) => {
                state.lock().fail(error);
                false
            }
        },
    }
}

fn handle_decode_refusal<D: Device + ?Sized>(
    device: &D,
    state: &SharedState,
    error: RequestError,
) -> bool {
    if error.malformed == Malformed::Overloaded {
        state.lock().fail(DriverError::Overloaded);
        return false;
    }
    if error.header.unique >= DRIVER_ID_FLOOR {
        state
            .lock()
            .fail(DriverError::RequestIdOutOfRange(error.header.unique));
        return false;
    }
    match error.into_reply() {
        Some(reply) => finish_and_send(device, state, reply),
        None => true,
    }
}

fn execute_decision<D: Device + ?Sized, A: Attachment + ?Sized>(
    device: &D,
    attachment: &A,
    state: &SharedState,
    root: NodeId,
    header: Header,
    decision: Decision<'_>,
) -> bool {
    match decision {
        Decision::Ignore => true,
        Decision::ReplyNow(reply) => finish_and_send(device, state, reply),
        Decision::Init {
            offered,
            reply,
            answer,
        } => handle_init(device, state, offered, reply, answer),
        Decision::Destroy(reply) => {
            handle_destroy(device, state, reply);
            false
        }
        Decision::Caller { op, reply } => {
            handle_caller(device, attachment, state, header, op, reply)
        }
        Decision::Handle {
            fh,
            expected,
            op,
            reply,
        } => handle_handle_op(
            device,
            attachment,
            state,
            RequestId(header.unique),
            HandleCall {
                fh,
                expected,
                op,
                reply,
            },
        ),
        Decision::Release { fh, kind, reply } => handle_release(
            device,
            attachment,
            state,
            RequestId(header.unique),
            fh,
            kind,
            reply,
        ),
        Decision::Binding(op) => {
            run_binding(attachment, root, op);
            true
        }
    }
}

fn finish_and_send<D: Device + ?Sized>(device: &D, state: &SharedState, reply: Reply) -> bool {
    let bytes = {
        let mut guard = state.lock();
        if !guard.is_running() {
            return false;
        }
        match guard.session.finish(reply) {
            Ok(bytes) => bytes,
            Err(unfinished) => {
                guard.fail(DriverError::Finish(unfinished.error));
                return false;
            }
        }
    };
    match send_reply(device, &bytes) {
        SendOutcome::Sent | SendOutcome::Gone => true,
        SendOutcome::DeviceGone => {
            state.lock().close(EndReason::DeviceGone);
            false
        }
        SendOutcome::Fatal(error) => {
            state.lock().fail(error);
            false
        }
    }
}

fn handle_init<D: Device + ?Sized>(
    device: &D,
    state: &SharedState,
    offered: InitRequest,
    reply: Reply,
    answer: InitAnswer,
) -> bool {
    let bytes = {
        let mut guard = state.lock();
        if !guard.is_running() {
            return false;
        }
        guard.offered = Some(offered);
        match guard.session.finish(reply) {
            Ok(bytes) => {
                if let InitAnswer::Ready(negotiated) = answer {
                    guard.negotiated = Some(negotiated);
                }
                bytes
            }
            Err(unfinished) => {
                guard.fail(DriverError::Finish(unfinished.error));
                return false;
            }
        }
    };
    match send_reply(device, &bytes) {
        SendOutcome::Sent | SendOutcome::Gone => {
            if let InitAnswer::Refused(refused) = answer {
                state
                    .lock()
                    .fail(DriverError::InitRefused { offered, refused });
                return false;
            }
            true
        }
        SendOutcome::DeviceGone => {
            state.lock().close(EndReason::DeviceGone);
            false
        }
        SendOutcome::Fatal(error) => {
            state.lock().fail(error);
            false
        }
    }
}

fn handle_destroy<D: Device + ?Sized>(device: &D, state: &SharedState, reply: Reply) {
    let bytes = {
        let mut guard = state.lock();
        if !guard.is_running() {
            return;
        }
        match guard.session.finish(reply) {
            Ok(bytes) => bytes,
            Err(unfinished) => {
                guard.fail(DriverError::Finish(unfinished.error));
                return;
            }
        }
    };
    match send_reply(device, &bytes) {
        SendOutcome::Sent | SendOutcome::Gone | SendOutcome::DeviceGone => {
            state.lock().close(EndReason::Destroy);
        }
        SendOutcome::Fatal(error) => {
            state.lock().fail(error);
        }
    }
}

fn handle_caller<D: Device + ?Sized, A: Attachment + ?Sized>(
    device: &D,
    attachment: &A,
    state: &SharedState,
    header: Header,
    op: CallerOp,
    reply: PendingReply,
) -> bool {
    let request = RequestId(header.unique);
    let ingress = match attachment.ingress(request) {
        Ok(ingress) => ingress,
        Err(error) => {
            return finish_and_send(
                device,
                state,
                reply.error(convert::vfs_error_to_errno(error)),
            );
        }
    };
    let caller = match attachment.attest(header.uid) {
        Ok(caller) => caller,
        Err(error) => {
            return finish_and_send(
                device,
                state,
                reply.error(convert::vfs_error_to_errno(error)),
            );
        }
    };
    {
        let mut guard = state.lock();
        if !guard.is_running() {
            return false;
        }
        guard.open.insert(request, reply);
    }
    let envelope = Envelope {
        binding: attachment.binding(),
        ingress,
        extensions: Extensions::new(),
    };
    let core = attachment.core();
    match op {
        CallerOp::Lookup { parent, name } => core.lookup(envelope, &caller, parent, name),
        CallerOp::GetAttributes { node } => core.get_attributes(envelope, &caller, node),
        CallerOp::Access { node, mask } => core.access(envelope, &caller, node, mask),
        CallerOp::Open(open) => core.open(envelope, &caller, open),
        CallerOp::OpenDirectory { node } => core.open_directory(envelope, &caller, node),
        CallerOp::ReadLink { node } => core.read_link(envelope, &caller, node),
    }
    true
}

struct HandleCall {
    fh: u64,
    expected: ExpectedHandle,
    op: HandleOp,
    reply: PendingReply,
}

enum TakeHandle {
    Stopped,
    Stale(PendingReply),
    Taken(HandleCap),
}

fn handle_handle_op<D: Device + ?Sized, A: Attachment + ?Sized>(
    device: &D,
    attachment: &A,
    state: &SharedState,
    request: RequestId,
    call: HandleCall,
) -> bool {
    let present = {
        let guard = state.lock();
        if !guard.is_running() {
            return false;
        }
        guard
            .handles
            .get(&call.fh)
            .is_some_and(|entry| call.expected.matches(entry.kind))
    };
    if !present {
        return finish_and_send(device, state, call.reply.error(Errno::ESTALE));
    }
    let ingress = match attachment.ingress(request) {
        Ok(ingress) => ingress,
        Err(error) => {
            return finish_and_send(
                device,
                state,
                call.reply.error(convert::vfs_error_to_errno(error)),
            );
        }
    };
    let cap = match take_handle(state, call.fh, call.expected, request, call.reply) {
        TakeHandle::Stopped => return false,
        TakeHandle::Stale(reply) => {
            return finish_and_send(device, state, reply.error(Errno::ESTALE));
        }
        TakeHandle::Taken(cap) => cap,
    };
    let envelope = Envelope {
        binding: attachment.binding(),
        ingress,
        extensions: Extensions::new(),
    };
    let core = attachment.core();
    match call.op {
        HandleOp::GetInformation => core.get_information(envelope, &cap),
        HandleOp::Read(range) => core.read(envelope, &cap, range),
        HandleOp::ReadDirectory { cookie, budget } => {
            core.read_directory(envelope, &cap, cookie, budget);
        }
    }
    return_handle(state, attachment, call.fh, cap)
}

fn take_handle(
    state: &SharedState,
    fh: u64,
    expected: ExpectedHandle,
    request: RequestId,
    reply: PendingReply,
) -> TakeHandle {
    let mut guard = state.lock();
    if !guard.is_running() {
        return TakeHandle::Stopped;
    }
    let Some(entry) = guard
        .handles
        .get_mut(&fh)
        .filter(|entry| expected.matches(entry.kind) && matches!(entry.slot, HandleSlot::Idle(_)))
    else {
        return TakeHandle::Stale(reply);
    };
    match std::mem::replace(&mut entry.slot, HandleSlot::InUse { undo: false }) {
        HandleSlot::Idle(cap) => {
            guard.open.insert(request, reply);
            TakeHandle::Taken(cap)
        }
        HandleSlot::InUse { undo } => {
            entry.slot = HandleSlot::InUse { undo };
            TakeHandle::Stale(reply)
        }
    }
}

fn return_handle<A: Attachment + ?Sized>(
    state: &SharedState,
    attachment: &A,
    fh: u64,
    cap: HandleCap,
) -> bool {
    let release = {
        let mut guard = state.lock();
        if !guard.is_running() {
            return false;
        }
        match guard.handles.get_mut(&fh) {
            Some(entry) => match entry.slot {
                HandleSlot::InUse { undo: false } => {
                    entry.slot = HandleSlot::Idle(cap);
                    return true;
                }
                HandleSlot::InUse { undo: true } => {
                    let kind = entry.kind;
                    guard.handles.remove(&fh);
                    match guard.alloc_undo_id() {
                        Ok(id) => Some((kind, id)),
                        Err(error) => {
                            guard.fail(error);
                            return false;
                        }
                    }
                }
                HandleSlot::Idle(_) => None,
            },
            None => None,
        }
    };
    if let Some((kind, id)) = release {
        release_handle(attachment, kind, id, cap);
    }
    true
}

enum ReleaseAction {
    Stopped,
    ReplyNow(Reply),
    CallCore(HandleCap),
}

fn handle_release<D: Device + ?Sized, A: Attachment + ?Sized>(
    device: &D,
    attachment: &A,
    state: &SharedState,
    request: RequestId,
    fh: u64,
    kind: HandleKind,
    reply: ReplyTo<shape::Empty>,
) -> bool {
    let action = {
        let mut guard = state.lock();
        if !guard.is_running() {
            ReleaseAction::Stopped
        } else {
            match guard.handles.get(&fh).map(|entry| entry.kind) {
                None => ReleaseAction::ReplyNow(reply.ok()),
                Some(found) if found != kind => ReleaseAction::ReplyNow(reply.error(Errno::ESTALE)),
                Some(_) => match guard.handles.remove(&fh) {
                    Some(HandleEntry {
                        slot: HandleSlot::Idle(cap),
                        ..
                    }) => {
                        guard.open.insert(request, PendingReply::Empty(reply));
                        ReleaseAction::CallCore(cap)
                    }
                    _ => ReleaseAction::ReplyNow(reply.error(Errno::ESTALE)),
                },
            }
        }
    };
    match action {
        ReleaseAction::Stopped => false,
        ReleaseAction::ReplyNow(reply) => finish_and_send(device, state, reply),
        ReleaseAction::CallCore(cap) => {
            release_handle(attachment, kind, request, cap);
            true
        }
    }
}

fn run_binding<A: Attachment + ?Sized>(attachment: &A, root: NodeId, op: BindingOp<'_>) {
    let binding = attachment.binding();
    let core = attachment.core();
    match op {
        BindingOp::Forget { node, count } => core.forget(binding, node, count),
        BindingOp::BatchForget(batch) => {
            for item in batch.iter() {
                if let Some(node) = swap_node_id(root, item.node) {
                    core.forget(binding, NodeId(node), item.nlookup);
                }
            }
        }
        BindingOp::Cancel(target) => core.cancel(binding, target),
    }
}
