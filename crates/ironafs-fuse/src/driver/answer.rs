// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The `/dev/fuse` answerer: turns core completions into replies, inserts
//! opened handles before sending, undoes undelivered grants and drains on
//! teardown.

use ironafs_vfs::{
    Attributes, Completion, HandleCap, Listing, NodeId, Reply as VfsReply, RequestId, VfsError,
};

use super::{
    Attachment, Device, DriverError, EndReason, HandleEntry, HandleKind, HandleSlot, PendingReply,
    SendOutcome, SharedState, convert, release_handle, send_reply, swap_node_id,
};
use crate::Errno;
use crate::reply::{Reply, ReplyTo, shape};

/// Resource granted by a completion that must be given back to the core
/// unless the matching success reply is sent.
#[derive(Debug)]
pub(super) enum Undo {
    None,
    Forget(NodeId),
    ReleaseFile(HandleCap),
    ReleaseDirectory(HandleCap),
}

/// Reply token for a successful `OPEN` or `OPENDIR`, awaiting a handle
/// number.
#[derive(Debug)]
pub(super) enum OpenToken {
    File(ReplyTo<shape::Open>),
    Directory(ReplyTo<shape::Opendir>),
}

/// Pure result of combining one completion with its optional reply token.
#[derive(Debug)]
pub(super) enum AnswerPlan {
    /// No pending token: send nothing and undo any granted resource.
    Drop(Undo),
    /// Finish and send `reply`. `immediate_undo` runs before sending (on
    /// conversion, encoding or reply-kind mismatch); `on_fail_undo` runs
    /// only if sending fails with `ENOENT`.
    Reply {
        reply: Reply,
        immediate_undo: Undo,
        on_fail_undo: Undo,
    },
    /// Open succeeded: register `handle` under a fresh handle number
    /// before sending the encoded reply.
    Open { token: OpenToken, handle: HandleCap },
}

/// Extracts any binding reference or handle capability granted by `reply`.
fn granted_resource(outcome: Result<VfsReply, VfsError>) -> Undo {
    match outcome {
        Ok(VfsReply::Entry(attributes)) => Undo::Forget(attributes.node),
        Ok(VfsReply::Opened { handle, .. }) => Undo::ReleaseFile(handle),
        Ok(VfsReply::DirectoryOpened(handle)) => Undo::ReleaseDirectory(handle),
        Ok(
            VfsReply::Attributes(_)
            | VfsReply::Done
            | VfsReply::Data(_)
            | VfsReply::Listing(_)
            | VfsReply::LinkTarget(_)
            | VfsReply::Statistics(_),
        )
        | Err(_) => Undo::None,
    }
}

/// Purely turns one completion and its optional token into an
/// [`AnswerPlan`], without locks, I/O or threads.
pub(super) fn plan_answer(
    root: NodeId,
    token: Option<PendingReply>,
    completion: Completion,
) -> AnswerPlan {
    let Some(token) = token else {
        return AnswerPlan::Drop(granted_resource(completion.outcome));
    };
    match completion.outcome {
        Ok(vfs_reply) => plan_success(root, token, vfs_reply),
        Err(error) => plain_reply(token.error(convert::vfs_error_to_errno(error))),
    }
}

fn plan_success(root: NodeId, token: PendingReply, vfs_reply: VfsReply) -> AnswerPlan {
    match (token, vfs_reply) {
        (PendingReply::Entry(reply), VfsReply::Entry(attributes)) => {
            plan_entry(root, reply, &attributes)
        }
        (PendingReply::Attr(reply), VfsReply::Attributes(attributes)) => {
            let converted = swap_node_id(root, attributes.node.0)
                .ok_or(Errno::EIO)
                .and_then(|ino| convert::attributes_to_attr(ino, &attributes));
            plain_reply(match converted {
                Ok(attr) => reply.attr(&attr),
                Err(errno) => reply.error(errno),
            })
        }
        (PendingReply::Statx(reply), VfsReply::Attributes(attributes)) => {
            let converted = swap_node_id(root, attributes.node.0)
                .ok_or(Errno::EIO)
                .and_then(|ino| convert::attributes_to_statx(ino, &attributes));
            plain_reply(match converted {
                Ok(statx) => reply.statx(&statx.attr, statx.birth),
                Err(errno) => reply.error(errno),
            })
        }
        (PendingReply::Open(reply), VfsReply::Opened { handle, .. }) => AnswerPlan::Open {
            token: OpenToken::File(reply),
            handle,
        },
        (PendingReply::Opendir(reply), VfsReply::DirectoryOpened(handle)) => AnswerPlan::Open {
            token: OpenToken::Directory(reply),
            handle,
        },
        (PendingReply::Data(reply), VfsReply::Data(data)) => {
            let encoded = match reply.data(data.as_bytes()) {
                Ok(encoded) => encoded,
                Err(refused) => refused
                    .reply
                    .error(convert::encode_error_to_errno(refused.error)),
            };
            plain_reply(encoded)
        }
        (PendingReply::Readdir(reply), VfsReply::Listing(listing)) => {
            plain_reply(encode_listing(reply, &listing))
        }
        (PendingReply::Readlink(reply), VfsReply::LinkTarget(target)) => {
            let encoded = match reply.readlink(target.as_bytes()) {
                Ok(encoded) => encoded,
                Err(refused) => refused
                    .reply
                    .error(convert::encode_error_to_errno(refused.error)),
            };
            plain_reply(encoded)
        }
        (PendingReply::Empty(reply), VfsReply::Done) => plain_reply(reply.ok()),
        (token, unexpected) => AnswerPlan::Reply {
            reply: token.error(Errno::EIO),
            immediate_undo: granted_resource(Ok(unexpected)),
            on_fail_undo: Undo::None,
        },
    }
}

fn plan_entry(root: NodeId, reply: ReplyTo<shape::Entry>, attributes: &Attributes) -> AnswerPlan {
    let converted = swap_node_id(root, attributes.node.0)
        .ok_or(Errno::EIO)
        .and_then(|ino| convert::attributes_to_entry(ino, attributes));
    match converted {
        Ok(entry) => AnswerPlan::Reply {
            reply: reply.entry(entry.node, entry.generation, &entry.attr),
            immediate_undo: Undo::None,
            on_fail_undo: Undo::Forget(attributes.node),
        },
        Err(errno) => AnswerPlan::Reply {
            reply: reply.error(errno),
            immediate_undo: Undo::Forget(attributes.node),
            on_fail_undo: Undo::None,
        },
    }
}

fn encode_listing(reply: ReplyTo<shape::Readdir>, listing: &Listing) -> Reply {
    match convert::listing_entries(listing) {
        Ok((entries, listing_state)) => match reply.directory(entries, listing_state) {
            Ok(encoded) => encoded,
            Err(refused) => refused
                .reply
                .error(convert::encode_error_to_errno(refused.error)),
        },
        Err(errno) => reply.error(errno),
    }
}

fn plain_reply(reply: Reply) -> AnswerPlan {
    AnswerPlan::Reply {
        reply,
        immediate_undo: Undo::None,
        on_fail_undo: Undo::None,
    }
}

/// Runs the answerer loop until [`Attachment::next_completion`] returns
/// `None`. Once `state` is no longer running, drains without sending or
/// undoing.
pub(super) fn run<D: Device + ?Sized, A: Attachment + ?Sized>(
    device: &D,
    attachment: &A,
    state: &SharedState,
    root: NodeId,
) {
    while let Some((request, completion)) = attachment.next_completion() {
        let token = {
            let mut guard = state.lock();
            if !guard.is_running() {
                continue;
            }
            guard.open.remove(&request)
        };
        let plan = plan_answer(root, token, completion);
        execute_plan(device, attachment, state, plan);
    }
}

fn execute_plan<D: Device + ?Sized, A: Attachment + ?Sized>(
    device: &D,
    attachment: &A,
    state: &SharedState,
    plan: AnswerPlan,
) {
    match plan {
        AnswerPlan::Drop(undo) => run_undo(attachment, state, undo),
        AnswerPlan::Reply {
            reply,
            immediate_undo,
            on_fail_undo,
        } => {
            run_undo(attachment, state, immediate_undo);
            send_plain_reply(device, attachment, state, reply, on_fail_undo);
        }
        AnswerPlan::Open { token, handle } => {
            send_open_reply(device, attachment, state, token, handle);
        }
    }
}

fn send_plain_reply<D: Device + ?Sized, A: Attachment + ?Sized>(
    device: &D,
    attachment: &A,
    state: &SharedState,
    reply: Reply,
    on_fail_undo: Undo,
) {
    let bytes = {
        let mut guard = state.lock();
        if !guard.is_running() {
            return;
        }
        match guard.session.finish(reply) {
            Ok(bytes) => bytes,
            Err(unfinished) => {
                guard.fail(DriverError::Finish(unfinished.error));
                drop(guard);
                attachment.detach();
                return;
            }
        }
    };
    match send_reply(device, &bytes) {
        SendOutcome::Sent => {}
        SendOutcome::Gone => run_undo(attachment, state, on_fail_undo),
        SendOutcome::DeviceGone => {
            state.lock().close(EndReason::DeviceGone);
            attachment.detach();
        }
        SendOutcome::Fatal(error) => {
            state.lock().fail(error);
            attachment.detach();
        }
    }
}

fn send_open_reply<D: Device + ?Sized, A: Attachment + ?Sized>(
    device: &D,
    attachment: &A,
    state: &SharedState,
    token: OpenToken,
    handle: HandleCap,
) {
    let (fh, bytes) = {
        let mut guard = state.lock();
        if !guard.is_running() {
            return;
        }
        let fh = match guard.alloc_fh() {
            Ok(fh) => fh,
            Err(error) => {
                guard.fail(error);
                drop(guard);
                attachment.detach();
                return;
            }
        };
        let (kind, reply) = match token {
            OpenToken::File(reply) => (HandleKind::File, reply.open(fh)),
            OpenToken::Directory(reply) => (HandleKind::Directory, reply.opendir(fh)),
        };
        let bytes = match guard.session.finish(reply) {
            Ok(bytes) => bytes,
            Err(unfinished) => {
                guard.fail(DriverError::Finish(unfinished.error));
                drop(guard);
                attachment.detach();
                return;
            }
        };
        // Insert before sending: the kernel may issue READ or RELEASE
        // before Device::send returns.
        guard.handles.insert(
            fh,
            HandleEntry {
                kind,
                slot: HandleSlot::Idle(handle),
            },
        );
        (fh, bytes)
    };
    match send_reply(device, &bytes) {
        SendOutcome::Sent => {}
        SendOutcome::Gone => undo_open_slot(attachment, state, fh),
        SendOutcome::DeviceGone => {
            state.lock().close(EndReason::DeviceGone);
            attachment.detach();
        }
        SendOutcome::Fatal(error) => {
            state.lock().fail(error);
            attachment.detach();
        }
    }
}

fn run_undo<A: Attachment + ?Sized>(attachment: &A, state: &SharedState, undo: Undo) {
    let (kind, handle) = match undo {
        Undo::None => return,
        Undo::Forget(node) => {
            if state.lock().is_running() {
                attachment.core().forget(attachment.binding(), node, 1);
            }
            return;
        }
        Undo::ReleaseFile(handle) => (HandleKind::File, handle),
        Undo::ReleaseDirectory(handle) => (HandleKind::Directory, handle),
    };
    let id = {
        let mut guard = state.lock();
        if !guard.is_running() {
            return;
        }
        match guard.alloc_undo_id() {
            Ok(id) => id,
            Err(error) => {
                guard.fail(error);
                drop(guard);
                attachment.detach();
                return;
            }
        }
    };
    release_handle(attachment, kind, id, handle);
}

enum SlotUndo {
    None,
    Fatal,
    Release {
        kind: HandleKind,
        id: RequestId,
        handle: HandleCap,
    },
}

fn undo_open_slot<A: Attachment + ?Sized>(attachment: &A, state: &SharedState, fh: u64) {
    let action = {
        let mut guard = state.lock();
        if !guard.is_running() {
            return;
        }
        match guard.handles.get_mut(&fh) {
            None => SlotUndo::None,
            Some(entry) => match &mut entry.slot {
                HandleSlot::InUse { undo } => {
                    *undo = true;
                    SlotUndo::None
                }
                HandleSlot::Idle(_) => match guard.handles.remove(&fh) {
                    Some(HandleEntry {
                        kind,
                        slot: HandleSlot::Idle(handle),
                    }) => match guard.alloc_undo_id() {
                        Ok(id) => SlotUndo::Release { kind, id, handle },
                        Err(error) => {
                            guard.fail(error);
                            SlotUndo::Fatal
                        }
                    },
                    _ => SlotUndo::None,
                },
            },
        }
    };
    match action {
        SlotUndo::None => {}
        SlotUndo::Fatal => attachment.detach(),
        SlotUndo::Release { kind, id, handle } => release_handle(attachment, kind, id, handle),
    }
}
