// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Values passed between the outgoing machine and its owner.

use core::time::Duration;

use ironafs_time::{AwakeInstant, Deadline, Stamp};

use super::call::{Payload, deadline_failure};
use crate::{
    AddrFamily, ConnId, EndpointGeneration, Peer, Reply, ReplyEvidence, ServiceId, packet::Frame,
};

/// The receiving or sending socket's family and generation.
pub type Local = (AddrFamily, EndpointGeneration);

/// An owner-assigned call handle. The owner never reuses a handle in a run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CallId(pub u64);

/// Identifies a prepared send until its owner resolves it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SendId(pub(super) u64);

/// The owner stages notices without re-entering the machine.
pub type Sink<'sink, 'account> = dyn FnMut(Notice<'account>) + 'sink;

/// An open request carrying the owner's current permit.
#[derive(Clone, Copy, Debug)]
pub struct Open {
    /// Owner-assigned connection handle.
    pub handle: ConnId,
    /// Local socket.
    pub local: Local,
    /// Remote endpoint.
    pub peer: Peer,
    /// Bound service.
    pub service: ServiceId,
    /// Permit generation, starting at one.
    pub permit: u64,
}

/// One call on an open connection.
#[derive(Clone, Copy, Debug)]
pub struct Start<'a> {
    /// Connection to use.
    pub handle: ConnId,
    /// Owner-assigned call handle.
    pub call: CallId,
    /// The complete request.
    pub request: &'a [u8],
    /// Maximum request octets.
    pub request_cap: usize,
    /// Maximum retained reply payload octets.
    pub reply_cap: usize,
    /// Deadline on its caller's chosen clock.
    pub deadline: Deadline,
    /// Awake silence timeout, with a default of 60 seconds.
    pub timeout: Option<Duration>,
    /// Whether the caller asks for a keepalive start.
    pub keepalive: bool,
}

/// One input in the owner's order.
pub enum Input<'a> {
    /// Open and draw identity candidates as needed.
    Open(Open, &'a mut dyn FnMut(&mut [u8; 8]) -> bool),
    /// Start a call without request retransmission.
    Start(Start<'a>),
    /// Start an eligible single-packet read on a direct owner.
    StartWithRequestResend(Start<'a>),
    /// Retire the connection and end its call.
    Close(ConnId),
    /// End a call.
    Cancel(CallId),
    /// Process a received datagram.
    Read {
        /// Receiving socket.
        local: Local,
        /// Source endpoint.
        peer: Peer,
        /// Datagram bytes.
        bytes: &'a [u8],
    },
    /// Process a frame already decoded for role dispatch.
    ReadFrame {
        /// Receiving socket.
        local: Local,
        /// Borrowed frame for the outgoing role.
        frame: Frame<'a>,
    },
    /// End live calls for a failed sample.
    ClockFault,
    /// Run due timers.
    Tick,
    /// Wake a first send's retry. A retransmission waits for a timer step.
    Writable,
}

/// Request retransmission work for a handed call.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResendState {
    /// The awake due time participates in [`super::Machine::due`].
    Pending,
    /// The timer fired and the copy is waiting for the send drain.
    Ready,
}

/// The input remains with the owner until a send is resolved or a drain ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DrainRequired;

/// An open request was refused before it created a connection.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OpenError {
    /// Invalid endpoint, family or permit.
    BadEndpoint,
    /// The handle already names a live connection.
    DuplicateHandle,
    /// Eight draws found no usable identity.
    Redraws,
    /// The live and reserved identity bound was reached.
    Bound,
    /// Storage for the new connection could not be reserved.
    Allocation,
    /// A draw failed.
    RandomFailed,
}

/// An open result or the terminal outcome of a call.
#[expect(
    clippy::large_enum_variant,
    reason = "rule 3: move the completed payload and receipt without allocating a notice"
)]
#[derive(Debug, PartialEq, Eq)]
pub enum Notice<'account> {
    /// The open result, identified by its requested handle.
    Opened(ConnId, Result<(), OpenError>),
    /// A call verdict, identified by its requested handle.
    Call(CallId, Outcome<'account>),
}

/// A call's single terminal outcome.
#[derive(Debug, PartialEq, Eq)]
pub enum Outcome<'account> {
    /// The whole reply and its evidence.
    Completed(Reply<Payload<'account>>),
    /// The signed ABORT code and evidence of its receipt.
    Aborted(i32, ReplyEvidence),
    /// The cause and whether the request might have been sent.
    Failed(Failure, bool),
}

/// Why a call ended without a reply or matching ABORT.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Failure {
    /// The connection or request could not take this start.
    StartRefused,
    /// An eligible call could not allocate its request or reply storage.
    Resource,
    /// The deadline is too far ahead.
    DeadlineInvalid,
    /// The deadline has come or its clock could not be trusted.
    DeadlineExceeded {
        /// Whether sampling failed or time was in doubt.
        clock_failed: bool,
    },
    /// The peer did not answer within the silence timeout.
    Timeout,
    /// The owner closed the connection.
    Fenced,
    /// The owner cancelled the call or refused the prepared request.
    Cancelled,
    /// The reply exceeded its cap or could not be retained.
    ReplyTooLarge,
    /// The machine could not encode or queue an outgoing packet or place a reply fragment.
    ProtocolViolation,
}

/// Metadata for a datagram written into the owner's buffer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Send {
    /// The action's id.
    pub id: SendId,
    /// Sending socket.
    pub local: Local,
    /// Destination.
    pub peer: Peer,
    /// Connection handle.
    pub connection: ConnId,
    /// Call that produced the action.
    pub call: CallId,
    /// Permit generation to check at hand-off.
    pub permit: u64,
    /// Determines the result the owner supplies.
    pub kind: SendKind,
    /// Length of the datagram in the provided buffer.
    pub len: usize,
    /// Whether this is reason 8 reporting completion.
    pub completion: bool,
    /// Whether this request DATA 1 is a retransmission.
    pub retransmission: bool,
}

impl Send {
    pub(super) fn new(id: SendId, open: Open, call: CallId, kind: SendKind, len: usize) -> Self {
        Self {
            id,
            local: open.local,
            peer: open.peer,
            connection: open.handle,
            call,
            permit: open.permit,
            kind,
            len,
            completion: false,
            retransmission: false,
        }
    }

    pub(super) fn with_completion(mut self, completion: bool) -> Self {
        self.completion = completion;
        self
    }
}

/// Which kind of send the owner is resolving.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SendKind {
    /// Request DATA 1.
    Request,
    /// A plain ACK.
    Ack,
}

/// The samples bracketing a first hand-off attempt.
#[derive(Clone, Copy, Debug)]
pub struct Bracket {
    /// Sample before the attempt.
    pub pre: Option<Stamp>,
    /// Sample after the last attempt.
    pub post: Option<Stamp>,
}

impl Bracket {
    /// Whether either clock used to measure hand-off moved backwards.
    #[must_use]
    pub fn regressed(self, deadline: Deadline) -> bool {
        self.pre.zip(self.post).is_some_and(|(pre, post)| {
            pre.awake > post.awake || (deadline.boot_at().is_some() && pre.boot > post.boot)
        })
    }

    /// Tests the bracket with the same clocks as the outgoing machine.
    #[must_use]
    pub fn failure(self, deadline: Deadline) -> Option<Failure> {
        let clock_failed = match (self.pre, self.post) {
            (Some(_), Some(_)) => {
                self.regressed(deadline)
                    || [self.pre, self.post].into_iter().any(|stamp| {
                        matches!(
                            deadline_failure(deadline, stamp),
                            Some(Failure::DeadlineExceeded { clock_failed: true })
                        )
                    })
            }
            _ => true,
        };
        if clock_failed {
            Some(Failure::DeadlineExceeded { clock_failed })
        } else {
            deadline_failure(deadline, self.pre).or_else(|| deadline_failure(deadline, self.post))
        }
    }
}

/// How the owner resolved request DATA 1.
#[derive(Clone, Copy, Debug)]
pub enum RequestResult {
    /// The owner refused the action before trying it.
    Refused,
    /// The socket would block at the sampled awake instant.
    Blocked(Option<AwakeInstant>),
    /// The socket accepted the datagram.
    Accepted(Bracket),
    /// The attempt may have handed the datagram off.
    Uncertain(Bracket),
}

/// How the owner resolved an ACK action.
#[derive(Clone, Copy, Debug)]
pub enum AckResult {
    /// The owner refused it.
    Refused,
    /// The socket accepted it.
    Accepted,
    /// The action was attempted and is treated as lost.
    Lost,
}

/// The disposition of a single request retransmission.
#[derive(Clone, Copy, Debug)]
pub enum ResendResult {
    /// The owner refused the action without a socket attempt.
    Refused,
    /// One socket attempt, regardless of result. A missing sample is a clock fault.
    Attempted(Option<AwakeInstant>),
    /// The socket was asked and the owner will now invoke a known cutoff.
    Cutoff,
}

/// The result of a prepared action.
#[derive(Clone, Copy, Debug)]
pub enum SendResult {
    /// Request result with hand-off evidence where applicable.
    Request(RequestResult),
    /// Retransmission result without first-hand-off evidence.
    RequestResend(ResendResult),
    /// ACK result without a first-send bracket.
    Ack(AckResult),
}

impl SendResult {
    pub(super) const fn kind(self) -> SendKind {
        match self {
            Self::Request(_) | Self::RequestResend(_) => SendKind::Request,
            Self::Ack(_) => SendKind::Ack,
        }
    }
}

impl core::fmt::Debug for Input<'_> {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        formatter.debug_struct("Input").finish_non_exhaustive()
    }
}
