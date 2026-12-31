// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Submission on one thread, with resources recorded after a whole device write.

use ironafs_vfs::{
    AccessMask, Account, Allocation, Attestation, BindingId, ByteRange, CallerCap, Completion,
    Cookie, Envelope, Extensions, HandleCap, Ingress, ListingBudget, Name, NodeId, NodeKind, Open,
    PROCESS_BYTES, RequestId, ReserveError, VfsError,
};

use super::decision::{BindingOp, CallerOp, Decision, HandleOp, batch_forget, decide_request};
use super::encoding::{Answer, encode_answer};
use super::{
    Device, DriverError, EndReason, Ended, HandleKind, PendingReply, RECEIVE_BUFFER_SIZE, Received,
    allocate_handle_number, receive_frame, swap_node_id, write_reply,
};
use crate::init::{InitRequest, Negotiated};
use crate::reply::{InitAnswer, Reply, ReplyTo, shape};
use crate::request::{DecodeError, Header, Malformed};
use crate::session::DirectSession;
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

/// What happened at the preceding device receive, if any.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IdleProbe {
    /// The first attempt for the next request.
    First,
    /// A hinted request was absent at receive.
    Empty,
    /// The receive was interrupted.
    Interrupted,
}

/// The next action the serving loop may take.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoopStep {
    /// Continue serving.
    Continue,
    /// Take the stop path.
    Stop(StopCause),
}

impl LoopStep {
    fn cause(self) -> Option<StopCause> {
        match self {
            Self::Continue => None,
            Self::Stop(cause) => Some(cause),
        }
    }
}

/// Why the direct loop ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StopCause {
    /// The device returned zero bytes or ENODEV.
    DeviceEnd,
    /// The device returned another receive error.
    ReceiveError,
    /// The device sent DESTROY.
    Destroy,
    /// Negotiation was refused.
    RefusedInit,
    /// A reply write did not return its whole length.
    UnacceptedWrite,
    /// The owner lost policy or admission.
    OwnerRefusal,
    /// The driver could not finish a frame or record its result.
    DriverFailure,
    /// The in-process stop watch was signalled.
    Signal,
    /// The descriptor wait failed.
    WaitFailure,
    /// The serving clock failed.
    ClockFailed,
    /// The run-wide suspect count was exhausted.
    CountExhausted,
    /// The admission period was exhausted.
    PeriodExhausted,
    /// The local network generation was exhausted.
    NetworkExhausted,
    /// The transport needs a new binding.
    Rebind,
}

impl StopCause {
    /// Whether shutdown must discard any owed reply.
    #[must_use]
    pub const fn terminal(self) -> bool {
        matches!(
            self,
            Self::ClockFailed
                | Self::CountExhausted
                | Self::PeriodExhausted
                | Self::NetworkExhausted
                | Self::Rebind
        )
    }

    /// Selects a cause when a stop may already have been observed.
    #[must_use]
    pub fn first(seen: Option<Self>, cause: Self) -> Self {
        seen.map_or(cause, |seen| seen.prefer(Some(cause)))
    }

    /// Keeps the first observed cause unless a later one has higher precedence.
    #[must_use]
    pub fn prefer(self, later: Option<Self>) -> Self {
        later
            .filter(|cause| cause.terminal() && !self.terminal())
            .unwrap_or(self)
    }
}

/// The result of shutting down the owner.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stopped {
    /// The first cause at the highest observed precedence.
    pub cause: StopCause,
    /// Closing finished without a veto or terminal fault.
    pub closing_clean: bool,
    /// The error owed to an ordinary request, if there is one.
    pub error: Option<VfsError>,
}

/// Negotiation and shutdown results for the idle-service loop.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DirectEnded {
    /// The last INIT offer, if one was received.
    pub offered: Option<InitRequest>,
    /// The protocol that was negotiated and accepted by the device.
    pub negotiated: Option<Negotiated>,
    /// Cause and outcome of owner shutdown.
    pub stopped: Stopped,
    /// Every attempted device write returned its whole length.
    pub writes_accepted: bool,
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
    /// A stop precludes a claim. A successful check claims the held reply
    /// or supplies the error to write in its place.
    fn check(&mut self, held: Held) -> Result<Option<VfsError>, StopCause>;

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

    /// Last for every request, also a failed one or one without a reply.
    /// Empties the caller's slot. Gives the cause if the loop must stop.
    fn end(&mut self) -> LoopStep;

    /// Runs owner work until one receive is permitted or the loop must stop.
    fn idle(&mut self, _probe: IdleProbe) -> LoopStep {
        LoopStep::Stop(StopCause::DriverFailure)
    }

    /// Runs a bounded owner turn before local work.
    fn turn(&mut self) -> LoopStep {
        LoopStep::Continue
    }

    /// Reads the recorded stop and the stop latch.
    fn stopped(&self) -> Option<StopCause> {
        None
    }

    /// Shuts down the owner and determines any owed error. Repeated calls
    /// return the same result.
    fn stop(&mut self, cause: StopCause) -> Stopped;
}

/// The fixed storage for one serial direct mount.
pub struct DirectStorage<'a> {
    buffer: Vec<u8>,
    session: DirectSession<'a>,
    handles: Handles,
    // Field drop order returns the charges after the storage.
    _charges: [Allocation<'a>; 2],
}

impl core::fmt::Debug for DirectStorage<'_> {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        formatter
            .debug_struct("DirectStorage")
            .finish_non_exhaustive()
    }
}

impl<'a> DirectStorage<'a> {
    /// Allocates the receive buffer, pending tokens, terminal workspace and
    /// driver handles before the core starts.
    ///
    /// # Errors
    ///
    /// Refuses startup on any layout, funding or allocation failure.
    pub fn new(account: &'a Account) -> Result<Self, ReserveError> {
        let mut receive = account.fixed_vec(RECEIVE_BUFFER_SIZE)?;
        let session = DirectSession::new(account)?;
        let handles = account.fixed_vec(MAX_HANDLES)?;
        receive.0.resize(RECEIVE_BUFFER_SIZE, 0);
        Ok(Self {
            buffer: receive.0,
            session,
            handles: Handles {
                entries: handles.0,
                next: Some(1),
            },
            _charges: [receive.1, handles.1],
        })
    }
}

/// Serves an idle-service mount on the caller's thread.
///
/// Each idle hint permits one nonblocking receive. Each request ends before
/// another receive. The device is notified before the owner closes.
///
/// # Errors
///
/// Returns a setup error if the core supplies an invalid root node.
pub fn serve_direct(
    device: &(impl Device + ?Sized),
    core: &mut (impl DirectCore + ?Sized),
    binding: BindingId,
) -> Result<DirectEnded, DriverError> {
    let account = Account::new(PROCESS_BYTES);
    let storage =
        DirectStorage::new(&account).map_err(|error| DriverError::Storage(error.into()))?;
    serve_direct_prepared(device, core, binding, storage)
}

/// Serves the idle loop with storage funded during composition.
///
/// # Errors
///
/// Returns a setup error if the core supplies an invalid root node.
pub fn serve_direct_prepared(
    device: &(impl Device + ?Sized),
    core: &mut (impl DirectCore + ?Sized),
    binding: BindingId,
    storage: DirectStorage<'_>,
) -> Result<DirectEnded, DriverError> {
    // Bind receipts first so they are dropped after the storage.
    let DirectStorage {
        _charges,
        mut buffer,
        session,
        handles,
    } = storage;
    let mut state = DirectState::new(core.root(), binding, true, session, handles)?;
    let mut probe = IdleProbe::First;
    let (cause, owed, in_hand, writes_accepted) = loop {
        device.waiting();
        if let LoopStep::Stop(cause) = core.idle(probe) {
            break (cause, None, false, true);
        }
        let frame = match receive_frame(device, &mut buffer) {
            Ok(Received::Frame(frame)) => frame,
            Ok(Received::Interrupted) => {
                probe = IdleProbe::Interrupted;
                continue;
            }
            Err(DriverError::Receive(error)) if error.kind() == std::io::ErrorKind::WouldBlock => {
                probe = IdleProbe::Empty;
                continue;
            }
            result => {
                let cause = if matches!(result, Ok(Received::End(_))) {
                    StopCause::DeviceEnd
                } else {
                    StopCause::ReceiveError
                };
                let cause = StopCause::first(core.stopped(), cause);
                break (cause, None, false, true);
            }
        };
        match state.serve_frame(device, core, frame) {
            Err(FrameEnd::Stop(cause, owed)) => break (cause, owed, true, true),
            Err(FrameEnd::Driver(error)) => {
                let cause = match error {
                    DriverError::Send(_) | DriverError::ShortSend { .. } => {
                        StopCause::UnacceptedWrite
                    }
                    _ => StopCause::DriverFailure,
                };
                let ended = StopCause::first(core.stopped(), cause);
                break (ended, None, true, cause != StopCause::UnacceptedWrite);
            }
            Ok(_) => {
                if let Some(cause) = core.stopped() {
                    break (cause, None, true, true);
                }
                if let LoopStep::Stop(cause) = core.end() {
                    break (cause, None, false, true);
                }
            }
        }
        probe = IdleProbe::First;
    };
    Ok(state
        .finish_stop(device, core, cause, owed, in_hand, writes_accepted)
        .0)
}

/// Serves a direct mount whose owner stays silent between requests.
///
/// Receive interruption retries without an owner step. A stop at the check
/// closes the owner before writing any owed reply. The caller handles teardown
/// on paths that have no owed stop reply.
///
/// # Errors
///
/// Returns a driver error for invalid setup, frame or device errors, or
/// refused negotiation.
pub fn serve_direct_blocking(
    device: &(impl Device + ?Sized),
    core: &mut (impl DirectCore + ?Sized),
    binding: BindingId,
) -> Result<Ended, DriverError> {
    let account = Account::new(PROCESS_BYTES);
    let storage =
        DirectStorage::new(&account).map_err(|error| DriverError::Storage(error.into()))?;
    serve_direct_blocking_prepared(device, core, binding, storage)
}

/// Serves the blocking loop with storage funded during composition.
///
/// # Errors
///
/// Returns a driver error for invalid setup, frame or device errors, or
/// refused negotiation.
pub fn serve_direct_blocking_prepared(
    device: &(impl Device + ?Sized),
    core: &mut (impl DirectCore + ?Sized),
    binding: BindingId,
    storage: DirectStorage<'_>,
) -> Result<Ended, DriverError> {
    let DirectStorage {
        _charges,
        mut buffer,
        session,
        handles,
    } = storage;
    let mut state = DirectState::new(core.root(), binding, false, session, handles)?;
    let reason = loop {
        let frame = match receive_frame(device, &mut buffer)? {
            Received::Frame(frame) => frame,
            Received::Interrupted => continue,
            Received::End(reason) => break reason,
        };
        let result = match state.serve_frame(device, core, frame) {
            Err(FrameEnd::Stop(cause, owed)) => {
                state.finish_stop(device, core, cause, owed, true, true).1?;
                break EndReason::CoreStopped;
            }
            Err(FrameEnd::Driver(error)) => {
                core.end();
                return Err(error);
            }
            Ok(result) => result,
        };
        let stop = core.end();
        match result {
            Some(reason) => break reason,
            None if stop == LoopStep::Continue => (),
            None => break EndReason::CoreStopped,
        }
    };
    Ok(Ended {
        offered: state.offered,
        negotiated: state.negotiated,
        reason,
    })
}

#[derive(Debug)]
enum FrameEnd<'a> {
    Driver(DriverError),
    Stop(StopCause, Option<Owed<'a>>),
}

impl From<DriverError> for FrameEnd<'_> {
    fn from(error: DriverError) -> Self {
        Self::Driver(error)
    }
}

#[derive(Debug)]
enum Owed<'a> {
    Reply(Reply),
    Error {
        reply: Reply,
        answered: bool,
    },
    Binding(BindingOp<'a>),
    Release {
        fh: u64,
        kind: HandleKind,
        node: NodeId,
        reply: ReplyTo<shape::Empty>,
    },
}

/// Entries are in increasing handle number order, even across releases.
struct Handles {
    entries: Vec<(u64, HandleKind, HandleCap)>,
    next: Option<u64>,
}

impl Handles {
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

struct DirectState<'a> {
    idle_service: bool,
    binding: BindingId,
    root: NodeId,
    session: DirectSession<'a>,
    handles: Handles,
    offered: Option<crate::init::InitRequest>,
    negotiated: Option<Negotiated>,
}

impl<'a> DirectState<'a> {
    fn new(
        root: NodeId,
        binding: BindingId,
        idle_service: bool,
        session: DirectSession<'a>,
        handles: Handles,
    ) -> Result<Self, DriverError> {
        if root == NodeId(0) {
            return Err(DriverError::InvalidRoot);
        }
        Ok(Self {
            idle_service,
            binding,
            root,
            session,
            handles,
            offered: None,
            negotiated: None,
        })
    }

    fn serve_frame<'frame>(
        &mut self,
        device: &(impl Device + ?Sized),
        core: &mut (impl DirectCore + ?Sized),
        frame: &'frame [u8],
    ) -> Result<Option<EndReason>, FrameEnd<'frame>> {
        let (header, request) = match self.session.decode(frame) {
            Ok(decoded) => decoded,
            Err(DecodeError::Frame(error)) => return Err(DriverError::Frame(error).into()),
            Err(DecodeError::Request(error)) => {
                let malformed = error.malformed;
                if malformed == Malformed::Overloaded {
                    return Err(DriverError::Overloaded.into());
                }
                let init = Opcode::from_u32(error.header.opcode) == Some(Opcode::Init);
                let reply = error.into_reply();
                if init && self.idle_service {
                    return Err(FrameEnd::Stop(
                        core.stopped().unwrap_or(StopCause::RefusedInit),
                        reply.map(Owed::Reply),
                    ));
                }
                if let Some(reply) = reply {
                    self.local_reply(device, core, reply)?;
                } else if let Some(cause) = self.local_stop(core) {
                    return Err(FrameEnd::Stop(cause, None));
                }
                return if init {
                    Err(DriverError::MalformedInit(malformed).into())
                } else {
                    Ok(None)
                };
            }
        };
        match decide_request(self.root, header, request, true) {
            Decision::Ignore => {
                if let Some(cause) = self.local_stop(core) {
                    return Err(FrameEnd::Stop(cause, None));
                }
            }
            Decision::ReplyNow(reply) => self.local_reply(device, core, reply)?,
            Decision::Init {
                offered,
                reply,
                answer,
            } => {
                self.offered = Some(offered);
                if self.idle_service && matches!(answer, InitAnswer::Refused(_)) {
                    return Err(FrameEnd::Stop(
                        core.stopped().unwrap_or(StopCause::RefusedInit),
                        Some(Owed::Reply(reply)),
                    ));
                }
                self.local_reply(device, core, reply)?;
                match answer {
                    InitAnswer::Ready(negotiated) => {
                        self.negotiated = Some(negotiated);
                        device.protocol_settled(negotiated);
                    }
                    InitAnswer::NewInitAwaited => {}
                    InitAnswer::Refused(refused) => {
                        return Err(DriverError::InitRefused { offered, refused }.into());
                    }
                }
            }
            Decision::Destroy(reply) => {
                if self.idle_service {
                    return Err(FrameEnd::Stop(
                        core.stopped().unwrap_or(StopCause::Destroy),
                        Some(Owed::Reply(reply)),
                    ));
                }
                self.submit(device, reply)?;
                return Ok(Some(EndReason::Destroy));
            }
            Decision::Caller { op, reply } => self.caller(device, core, header, op, reply)?,
            Decision::Handle(call) => self.handle(device, core, header, call)?,
            Decision::Release { fh, kind, reply } => {
                let node = NodeId(swap_node_id(self.root, header.nodeid).unwrap_or(header.nodeid));
                if let Some(cause) = self.local_stop(core) {
                    let release = Owed::Release {
                        fh,
                        kind,
                        node,
                        reply,
                    };
                    return Err(FrameEnd::Stop(cause, Some(release)));
                }
                let reply = self.release(core, fh, kind, node, reply);
                if self.idle_service
                    && let Some(cause) = core.stopped()
                {
                    return Err(FrameEnd::Stop(cause, Some(Owed::Reply(reply))));
                }
                self.submit(device, reply)?;
            }
            Decision::Binding(operation) => {
                if let Some(cause) = self.local_stop(core) {
                    return Err(FrameEnd::Stop(cause, Some(Owed::Binding(operation))));
                }
                self.binding_op(core, &operation);
            }
        }
        Ok(None)
    }

    fn handle<'frame>(
        &mut self,
        device: &(impl Device + ?Sized),
        core: &mut (impl DirectCore + ?Sized),
        header: Header,
        call: super::decision::HandleCall,
    ) -> Result<(), FrameEnd<'frame>> {
        let pending = call.reply;
        let node = NodeId(swap_node_id(self.root, header.nodeid).unwrap_or(header.nodeid));
        let entry = self
            .handles
            .position(call.fh)
            .and_then(|position| self.handles.entries.get(position));
        let Some((_, _, handle)) = entry else {
            self.local_reply(device, core, pending.error(Errno::ESTALE))?;
            return Ok(());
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
            Err(error) => {
                self.local_reply(device, core, pending.error(errno::for_error(error)))?;
            }
        }
        Ok(())
    }

    fn local_stop(&self, core: &mut (impl DirectCore + ?Sized)) -> Option<StopCause> {
        if !self.idle_service {
            return None;
        }
        let turn = core.turn().cause();
        let observed = core.stopped();
        turn.map_or(observed, |cause| Some(cause.prefer(observed)))
    }

    fn local_reply<'frame>(
        &mut self,
        device: &(impl Device + ?Sized),
        core: &mut (impl DirectCore + ?Sized),
        reply: Reply,
    ) -> Result<(), FrameEnd<'frame>> {
        if let Some(cause) = self.local_stop(core) {
            return Err(FrameEnd::Stop(
                cause,
                Some(Owed::Error {
                    reply,
                    answered: false,
                }),
            ));
        }
        Ok(self.submit(device, reply)?)
    }

    fn binding_op(&self, core: &mut (impl DirectCore + ?Sized), op: &BindingOp<'_>) {
        match op {
            BindingOp::Forget { node, count } => core.forget(*node, *count),
            BindingOp::BatchForget(batch) => {
                batch_forget(self.root, batch, |node, count| core.forget(node, count));
            }
            // A synchronous request has finished before the next receive.
            BindingOp::Cancel(_target) => (),
        }
    }

    fn release(
        &mut self,
        core: &mut (impl DirectCore + ?Sized),
        fh: u64,
        kind: HandleKind,
        node: NodeId,
        reply: ReplyTo<shape::Empty>,
    ) -> Reply {
        match self.handles.release(core, fh, kind, node) {
            Ok(()) => reply.ok(),
            Err(error) => reply.error(error),
        }
    }

    fn finish_stop(
        &mut self,
        device: &(impl Device + ?Sized),
        core: &mut (impl DirectCore + ?Sized),
        cause: StopCause,
        owed: Option<Owed<'_>>,
        in_hand: bool,
        writes_accepted: bool,
    ) -> (DirectEnded, Result<(), DriverError>) {
        let cause = cause.prefer(core.stopped());
        device.stopping();
        let finished = in_hand && owed.is_none();
        let cause = if finished {
            cause.prefer(core.end().cause())
        } else {
            cause
        };
        let stopped = core.stop(cause);
        if matches!(&owed, Some(Owed::Error { answered: true, .. })) {
            core.settle(Settled::NotAccepted);
        }
        let mut write = Ok(());
        if !stopped.cause.terminal() {
            let reply = match owed {
                Some(Owed::Reply(reply)) => Some(reply),
                Some(Owed::Error { reply, .. }) => {
                    let error =
                        stopped
                            .error
                            .unwrap_or(if stopped.cause == StopCause::OwnerRefusal {
                                VfsError::Stale
                            } else {
                                VfsError::Interrupted
                            });
                    Some(reply.into_error(errno::for_error(error)))
                }
                Some(Owed::Release {
                    fh,
                    kind,
                    node,
                    reply,
                }) => Some(self.release(core, fh, kind, node, reply)),
                Some(Owed::Binding(operation)) => {
                    self.binding_op(core, &operation);
                    None
                }
                None => None,
            };
            if let Some(reply) = reply {
                write = self.submit(device, reply);
                let _ = core.stopped();
            }
        }
        if in_hand && !finished {
            core.end();
        }
        let ended = DirectEnded {
            offered: self.offered,
            negotiated: self.negotiated,
            stopped,
            writes_accepted: writes_accepted && write.is_ok(),
        };
        (ended, write)
    }

    fn envelope(&self, ingress: Ingress) -> Envelope {
        Envelope {
            binding: self.binding,
            ingress,
            extensions: Extensions::new(),
        }
    }

    fn caller<'frame>(
        &mut self,
        device: &(impl Device + ?Sized),
        core: &mut (impl DirectCore + ?Sized),
        header: Header,
        op: CallerOp,
        pending: PendingReply,
    ) -> Result<(), FrameEnd<'frame>> {
        let ingress = match core.arrive(RequestId(header.unique)) {
            Ok(ingress) => ingress,
            Err(error) => {
                return self.local_reply(device, core, pending.error(errno::for_error(error)));
            }
        };
        let caller = match core.attest(Attestation::FuseUid { uid: header.uid }) {
            Ok(caller) => caller,
            Err(error) => {
                let (reply, _) = self.checked(
                    core,
                    pending.error(errno::for_error(error)),
                    Held::Error,
                    false,
                )?;
                return Ok(self.submit(device, reply)?);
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

    fn submit_answer<'frame>(
        &mut self,
        device: &(impl Device + ?Sized),
        core: &mut (impl DirectCore + ?Sized),
        pending: PendingReply,
        completion: Completion,
    ) -> Result<(), FrameEnd<'frame>> {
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
        let (reply, held) = self.checked(core, reply, held, true)?;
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
        Ok(result?)
    }

    fn submit(&mut self, device: &(impl Device + ?Sized), reply: Reply) -> Result<(), DriverError> {
        self.session
            .finish_with(reply, |bytes| write_reply(device, bytes))
            .map_err(|unfinished| DriverError::Finish(unfinished.error))?
    }
    fn checked<'frame>(
        &self,
        core: &mut (impl DirectCore + ?Sized),
        reply: Reply,
        held: Held,
        answered: bool,
    ) -> Result<(Reply, Held), FrameEnd<'frame>> {
        if held == Held::Error
            && let Some(cause) = self.local_stop(core)
        {
            return Err(FrameEnd::Stop(cause, Some(Owed::Error { reply, answered })));
        }
        match core.check(held) {
            Ok(None) => Ok((reply, held)),
            Ok(Some(error)) => Ok((reply.into_error(errno::for_error(error)), Held::Error)),
            Err(cause) => Err(FrameEnd::Stop(cause, Some(Owed::Error { reply, answered }))),
        }
    }
}
