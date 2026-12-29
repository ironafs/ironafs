// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The `/dev/fuse` answerer: turns core completions into replies, inserts
//! opened handles before sending, undoes undelivered grants and drains on
//! teardown.

use ironafs_vfs::{Completion, HandleCap, NodeId, Reply as VfsReply, RequestId};

pub(super) use super::encoding::Grant as Undo;
use super::encoding::{Answer, OpenToken, encode_answer, granted_resource};
use super::reader::{FinishOutcome, finish_reply, finish_reply_locked};
use super::{
    Attachment, Device, EndReason, HandleEntry, HandleKind, HandleSlot, PendingReply, SendOutcome,
    SharedState, release_handle, send_reply,
};
use crate::reply::Reply;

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
    let entry_node = match (&token, &completion.outcome) {
        (PendingReply::Entry(_), Ok(VfsReply::Entry(attributes))) => Some(attributes.node),
        _ => None,
    };
    let (reply, immediate_undo, on_fail_undo) = match encode_answer(root, token, completion, None) {
        Answer::Encoded { reply, replaced } => {
            let reference = entry_node.map_or(Undo::None, Undo::Forget);
            if replaced {
                (reply, reference, Undo::None)
            } else {
                (reply, Undo::None, reference)
            }
        }
        Answer::Open { token, handle } => return AnswerPlan::Open { token, handle },
        Answer::Unexpected { reply, grant } => (reply, grant, Undo::None),
    };
    AnswerPlan::Reply {
        reply,
        immediate_undo,
        on_fail_undo,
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
    let bytes = match finish_reply(state, reply) {
        FinishOutcome::Encoded(bytes) => bytes,
        FinishOutcome::Stopped => return,
        FinishOutcome::Refused => {
            attachment.detach();
            return;
        }
    };
    if send_answer(device, attachment, state, &bytes) {
        run_undo(attachment, state, on_fail_undo);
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
        let (kind, reply) = token.encode(fh);
        let Some(bytes) = finish_reply_locked(&mut guard, reply) else {
            drop(guard);
            attachment.detach();
            return;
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
    if send_answer(device, attachment, state, &bytes) {
        undo_open_slot(attachment, state, fh);
    }
}

/// Sends a completion reply and detaches on a terminal send error.
/// Returns true on `ENOENT`, when the caller must undo any undelivered grant.
fn send_answer<D: Device + ?Sized, A: Attachment + ?Sized>(
    device: &D,
    attachment: &A,
    state: &SharedState,
    bytes: &[u8],
) -> bool {
    match send_reply(device, bytes) {
        SendOutcome::Sent => return false,
        SendOutcome::Gone => return true,
        SendOutcome::DeviceGone => state.lock().close(EndReason::DeviceGone),
        SendOutcome::Fatal(error) => state.lock().fail(error),
    }
    attachment.detach();
    false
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
