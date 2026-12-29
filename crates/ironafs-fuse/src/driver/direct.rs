// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Submission on one thread, with resources recorded after a whole device write.

use ironafs_vfs::{
    AccessMask, Attestation, BindingId, ByteRange, CallerCap, Completion, Cookie, Envelope,
    Extensions, HandleCap, Ingress, ListingBudget, Name, NodeId, NodeKind, Open, RequestId,
    VfsError,
};

use super::decision::{BindingOp, CallerOp, Decision, HandleOp, batch_forget, decide_request};
use super::encoding::{Answer, encode_answer};
use super::{
    Device, DriverError, EndReason, Ended, HandleKind, PendingReply, RECEIVE_BUFFER_SIZE, Received,
    allocate_handle_number, receive_frame, swap_node_id, write_reply,
};
use crate::init::Negotiated;
use crate::reply::{InitAnswer, Reply};
use crate::request::{DecodeError, Header, Malformed};
use crate::session::Session;
use crate::{Errno, Opcode, errno};

#[cfg(test)]
mod tests;

/// The handle map must be able to record an accepted open without allocating.
const MAX_HANDLES: usize = 1_024;

/// One read-only operation and the capability used to authorize it.
#[derive(Debug)]
pub enum Direct<'a> {
    /// Looks up a name in its parent directory.
    Lookup {
        caller: &'a CallerCap,
        parent: NodeId,
        name: Name,
    },
    /// Gets attributes of a node.
    GetAttributes { caller: &'a CallerCap, node: NodeId },
    /// Checks access to a node.
    Access {
        caller: &'a CallerCap,
        node: NodeId,
        mask: AccessMask,
    },
    /// Opens a file by node.
    Open { caller: &'a CallerCap, open: Open },
    /// Opens a directory by node.
    OpenDirectory { caller: &'a CallerCap, node: NodeId },
    /// Asks for the target of a link.
    ReadLink { caller: &'a CallerCap, node: NodeId },
    /// Gets attributes through a handle, with the node named by the request.
    GetInformation { handle: &'a HandleCap, node: NodeId },
    /// Reads a file range, with the node named by the request.
    Read {
        handle: &'a HandleCap,
        node: NodeId,
        range: ByteRange,
    },
    /// Reads a directory page, with the node named by the request.
    ReadDirectory {
        handle: &'a HandleCap,
        node: NodeId,
        cookie: Cookie,
        budget: ListingBudget,
    },
}

/// The reply held for the core's final check.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Held {
    /// The core's answer, including a refusal it supplied.
    Answer,
    /// A driver error in place of the answer, or an attestation failure.
    Error,
}

/// The disposition of the core's answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Settled {
    /// The device accepted the whole answer.
    Accepted {
        /// Directory records actually sent, or zero for other replies.
        entries: usize,
    },
    /// The driver replaced the answer, or could not deliver it whole.
    NotAccepted,
}

/// The core services called by the single-threaded read-only driver.
pub trait DirectCore {
    /// Returns the mount's root node.
    fn root(&self) -> NodeId;

    /// Records the arrival of a request before attestation or answering.
    ///
    /// # Errors
    ///
    /// Returns the request's refusal if no arrival could be recorded.
    fn arrive(&mut self, id: RequestId) -> Result<Ingress, VfsError>;

    /// Attests a caller using the uid supplied by the device.
    ///
    /// # Errors
    ///
    /// Returns the refusal if the core did not mint a caller capability.
    fn attest(&mut self, who: Attestation) -> Result<CallerCap, VfsError>;

    /// Answers the request and reserves any resources the reply may deliver.
    fn answer(&mut self, envelope: Envelope, request: Direct<'_>) -> Completion;

    /// Supplies kinds for the fitted prefix of the held directory page.
    ///
    /// # Errors
    ///
    /// Returns a refusal when the core cannot honor the request's contract.
    fn directory_kinds(&mut self, count: usize) -> Result<Vec<Option<NodeKind>>, VfsError> {
        Ok(vec![None; count])
    }

    /// Checks one encoded reply for each successful arrival.
    ///
    /// # Errors
    ///
    /// A refusal replaces the held reply and discards its reservations.
    fn check(&mut self, held: Held) -> Result<(), VfsError>;

    /// Records the disposition of one answer from [`Self::answer`].
    fn settle(&mut self, reply: Settled);

    /// Drops the specified number of references to a node, without a deadline.
    fn forget(&mut self, node: NodeId, count: u64);

    /// Ends the handle if it matches the kind and the request's node.
    ///
    /// # Errors
    ///
    /// A refusal leaves the driver's handle live.
    fn release(
        &mut self,
        kind: HandleKind,
        node: NodeId,
        handle: &HandleCap,
    ) -> Result<(), VfsError>;

    /// Clears the caller slot after every request, including no-reply requests.
    /// Returns true to end the loop.
    fn end(&mut self) -> bool;
}

/// Serves an isolated read-only mount on the caller's thread.
///
/// Each request is handled to completion before the next receive. The device
/// observes successful negotiation through [`Device::protocol_settled`].
/// The caller owns teardown after the loop returns.
///
/// # Errors
///
/// Returns a [`DriverError`] for invalid setup, fatal codec or receive errors,
/// refused negotiation, or a write that did not take the whole reply.
pub fn serve_direct(
    device: &(impl Device + ?Sized),
    core: &mut (impl DirectCore + ?Sized),
    binding: BindingId,
) -> Result<Ended, DriverError> {
    let root = core.root();
    if root == NodeId(0) {
        return Err(DriverError::InvalidRoot);
    }
    let mut state = DirectState {
        binding,
        root,
        session: Session::new(),
        handles: Handles::new(),
        offered: None,
        negotiated: None,
    };
    let mut buffer = vec![0; RECEIVE_BUFFER_SIZE];
    let reason = loop {
        let frame = match receive_frame(device, &mut buffer)? {
            Received::Frame(frame) => frame,
            Received::Interrupted => continue,
            Received::End(reason) => break reason,
        };
        let result = state.serve_frame(device, core, frame);
        let stop = core.end();
        if let Some(reason) = result? {
            break reason;
        }
        if stop {
            break EndReason::CoreStopped;
        }
    };
    Ok(Ended {
        offered: state.offered,
        negotiated: state.negotiated,
        reason,
    })
}

/// Entries are in increasing handle number order, even across releases.
struct Handles {
    entries: Vec<(u64, HandleKind, HandleCap)>,
    next: Option<u64>,
}

impl Handles {
    fn new() -> Self {
        Self {
            entries: Vec::with_capacity(MAX_HANDLES),
            next: Some(1),
        }
    }

    fn reserve(&mut self) -> Option<u64> {
        if self.entries.len() == MAX_HANDLES {
            return None;
        }
        allocate_handle_number(&mut self.next)
    }

    fn position(&self, fh: u64) -> Option<usize> {
        self.entries.binary_search_by_key(&fh, |entry| entry.0).ok()
    }

    fn release(
        &mut self,
        core: &mut (impl DirectCore + ?Sized),
        fh: u64,
        kind: HandleKind,
        node: NodeId,
    ) -> Result<(), Errno> {
        let Some(position) = self.position(fh) else {
            return Ok(());
        };
        let Some((_, found, handle)) = self.entries.get(position) else {
            return Err(Errno::ESTALE);
        };
        if kind != *found {
            return Err(Errno::ESTALE);
        }
        core.release(kind, node, handle).map_err(errno::for_error)?;
        self.entries.remove(position);
        Ok(())
    }
}

struct DirectState {
    binding: BindingId,
    root: NodeId,
    session: Session,
    handles: Handles,
    offered: Option<crate::init::InitRequest>,
    negotiated: Option<Negotiated>,
}

impl DirectState {
    fn serve_frame(
        &mut self,
        device: &(impl Device + ?Sized),
        core: &mut (impl DirectCore + ?Sized),
        frame: &[u8],
    ) -> Result<Option<EndReason>, DriverError> {
        let (header, request) = match self.session.decode(frame) {
            Ok(decoded) => decoded,
            Err(DecodeError::Frame(error)) => return Err(DriverError::Frame(error)),
            Err(DecodeError::Request(error)) => {
                let malformed = error.malformed;
                if malformed == Malformed::Overloaded {
                    return Err(DriverError::Overloaded);
                }
                let init = Opcode::from_u32(error.header.opcode) == Some(Opcode::Init);
                if let Some(reply) = error.into_reply() {
                    self.submit(device, reply)?;
                }
                return if init {
                    Err(DriverError::MalformedInit(malformed))
                } else {
                    Ok(None)
                };
            }
        };
        match decide_request(self.root, header, request, true) {
            // A synchronous request has finished before the next receive.
            Decision::Ignore => {}
            Decision::Binding(BindingOp::Cancel(_target)) => {}
            Decision::ReplyNow(reply) => self.submit(device, reply)?,
            Decision::Init {
                offered,
                reply,
                answer,
            } => {
                self.offered = Some(offered);
                self.submit(device, reply)?;
                match answer {
                    InitAnswer::Ready(negotiated) => {
                        self.negotiated = Some(negotiated);
                        device.protocol_settled(negotiated);
                    }
                    InitAnswer::NewInitAwaited => {}
                    InitAnswer::Refused(refused) => {
                        return Err(DriverError::InitRefused { offered, refused });
                    }
                }
            }
            Decision::Destroy(reply) => {
                self.submit(device, reply)?;
                return Ok(Some(EndReason::Destroy));
            }
            Decision::Caller { op, reply } => self.caller(device, core, header, op, reply)?,
            Decision::Handle(call) => {
                let pending = call.reply;
                let node = NodeId(swap_node_id(self.root, header.nodeid).unwrap_or(header.nodeid));
                let entry = self
                    .handles
                    .position(call.fh)
                    .and_then(|position| self.handles.entries.get(position));
                let Some((_, _, handle)) = entry else {
                    self.submit(device, pending.error(Errno::ESTALE))?;
                    return Ok(None);
                };
                let request = match call.op {
                    HandleOp::GetInformation => Direct::GetInformation { handle, node },
                    HandleOp::Read(range) => Direct::Read {
                        handle,
                        node,
                        range,
                    },
                    HandleOp::ReadDirectory { cookie, budget } => Direct::ReadDirectory {
                        handle,
                        node,
                        cookie,
                        budget,
                    },
                };
                match core.arrive(RequestId(header.unique)) {
                    Ok(ingress) => {
                        let completion = core.answer(self.envelope(ingress), request);
                        self.submit_answer(device, core, pending, completion)?;
                    }
                    Err(error) => self.submit(device, pending.error(errno::for_error(error)))?,
                }
            }
            Decision::Release { fh, kind, reply } => {
                let node = NodeId(swap_node_id(self.root, header.nodeid).unwrap_or(header.nodeid));
                let reply = match self.handles.release(core, fh, kind, node) {
                    Ok(()) => reply.ok(),
                    Err(error) => reply.error(error),
                };
                self.submit(device, reply)?;
            }
            Decision::Binding(BindingOp::Forget { node, count }) => core.forget(node, count),
            Decision::Binding(BindingOp::BatchForget(batch)) => {
                batch_forget(self.root, &batch, |node, count| core.forget(node, count));
            }
        }
        Ok(None)
    }

    fn envelope(&self, ingress: Ingress) -> Envelope {
        Envelope {
            binding: self.binding,
            ingress,
            extensions: Extensions::new(),
        }
    }

    fn caller(
        &mut self,
        device: &(impl Device + ?Sized),
        core: &mut (impl DirectCore + ?Sized),
        header: Header,
        op: CallerOp,
        pending: PendingReply,
    ) -> Result<(), DriverError> {
        let ingress = match core.arrive(RequestId(header.unique)) {
            Ok(ingress) => ingress,
            Err(error) => return self.submit(device, pending.error(errno::for_error(error))),
        };
        let caller = match core.attest(Attestation::FuseUid { uid: header.uid }) {
            Ok(caller) => caller,
            Err(error) => {
                let reply = checked(core, pending.error(errno::for_error(error)), Held::Error).0;
                return self.submit(device, reply);
            }
        };
        let request = match op {
            CallerOp::Lookup { parent, name } => Direct::Lookup {
                caller: &caller,
                parent,
                name,
            },
            CallerOp::GetAttributes { node } => Direct::GetAttributes {
                caller: &caller,
                node,
            },
            CallerOp::Access { node, mask } => Direct::Access {
                caller: &caller,
                node,
                mask,
            },
            CallerOp::Open(open) => Direct::Open {
                caller: &caller,
                open,
            },
            CallerOp::OpenDirectory { node } => Direct::OpenDirectory {
                caller: &caller,
                node,
            },
            CallerOp::ReadLink { node } => Direct::ReadLink {
                caller: &caller,
                node,
            },
        };
        let completion = core.answer(self.envelope(ingress), request);
        self.submit_answer(device, core, pending, completion)
    }

    fn submit_answer(
        &mut self,
        device: &(impl Device + ?Sized),
        core: &mut (impl DirectCore + ?Sized),
        pending: PendingReply,
        completion: Completion,
    ) -> Result<(), DriverError> {
        let mut open = None;
        let (reply, held) = match encode_answer(
            self.root,
            pending,
            completion,
            Some(&mut |count| core.directory_kinds(count)),
        ) {
            Answer::Encoded { reply, replaced } => {
                (reply, if replaced { Held::Error } else { Held::Answer })
            }
            Answer::Unexpected { reply, .. } => (reply, Held::Error),
            Answer::Open { token, handle } => match self.handles.reserve() {
                Some(fh) => {
                    let (kind, reply) = token.encode(fh);
                    open = Some((fh, kind, handle));
                    (reply, Held::Answer)
                }
                None => (token.error(errno::for_error(VfsError::Busy)), Held::Error),
            },
        };
        let (reply, held) = checked(core, reply, held);
        let entries = reply.directory_entries();
        let result = self.submit(device, reply);
        if result.is_ok() && held == Held::Answer {
            core.settle(Settled::Accepted { entries });
            if let Some(entry) = open {
                self.handles.entries.push(entry);
            }
        } else {
            core.settle(Settled::NotAccepted);
        }
        result
    }

    fn submit(&mut self, device: &(impl Device + ?Sized), reply: Reply) -> Result<(), DriverError> {
        let bytes = self
            .session
            .finish(reply)
            .map_err(|unfinished| DriverError::Finish(unfinished.error))?;
        write_reply(device, &bytes)
    }
}

fn checked(core: &mut (impl DirectCore + ?Sized), reply: Reply, held: Held) -> (Reply, Held) {
    match core.check(held) {
        Ok(()) => (reply, held),
        Err(error) => (reply.into_error(errno::for_error(error)), Held::Error),
    }
}
