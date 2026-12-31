// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Read-only FUSE request serving over a [`Device`].
//!
//! [`serve_direct`] receives, answers and submits each request on the caller's
//! thread. The test-only threaded entry point exercises asynchronous completions
//! against a scripted core, including completions arriving in a different order.

#[cfg(test)]
mod answer;
pub mod convert;
mod decision;
mod direct;
mod encoding;
#[cfg(test)]
mod reader;

pub use direct::{
    Direct, DirectCore, DirectEnded, DirectStorage, Held, IdleProbe, LoopStep, Settled, StopCause,
    Stopped, serve_direct, serve_direct_blocking, serve_direct_blocking_prepared,
    serve_direct_prepared,
};

#[cfg(test)]
mod channel_tests;
#[cfg(test)]
pub(crate) mod driver_support;
#[cfg(test)]
#[cfg(target_os = "linux")]
mod mount_tests;
#[cfg(test)]
mod tests;

#[cfg(test)]
use std::collections::BTreeMap;
use std::error::Error;
use std::fmt;
use std::fs::File;
use std::io::{self, Read as _, Write as _};
#[cfg(test)]
use std::sync::{Mutex, MutexGuard, PoisonError};

use ironafs_vfs::NodeId;
#[cfg(test)]
use ironafs_vfs::{
    BindingId, CallerCap, Completion, Core, HandleCap, Ingress, RequestId, VfsError,
};

use crate::init::{InitRefused, InitRequest, Negotiated};
use crate::reply::{Reply, ReplyTo, shape};
use crate::request::{FrameError, Malformed};
use crate::session::FinishError;
#[cfg(test)]
use crate::session::Session;
use crate::{Errno, MAX_DATA};

/// Size of the `/dev/fuse` receive buffer: [`MAX_DATA`] plus 4,096 bytes
/// for request headers and large non-write payloads such as `SETXATTR`.
pub const RECEIVE_BUFFER_SIZE: usize = MAX_DATA as usize + 4096;

/// The FUSE root node id.
const FUSE_ROOT_ID: u64 = 1;

/// First request id reserved for the driver's own undo releases, counting
/// down from `u64::MAX`. Kernel requests must stay below this value.
pub(super) const DRIVER_ID_FLOOR: u64 = 1 << 63;

/// `ENODEV` on Linux and macOS: the `/dev/fuse` device has been unmounted
/// or closed.
const UNIX_ENODEV: i32 = 19;

/// The binding and core services the `/dev/fuse` driver calls.
#[cfg(test)]
pub trait Attachment: Send + Sync {
    /// The core serving this binding's operations.
    fn core(&self) -> &dyn Core;

    /// This attachment's binding id.
    fn binding(&self) -> BindingId;

    /// The binding's root node, held until detach (vfs-contract 5.4,
    /// point 6).
    fn root(&self) -> NodeId;

    /// The daemon's record of a request arriving now: its clock sample and
    /// cancel token.
    ///
    /// # Errors
    ///
    /// Returns the contract error to answer the request with (for example
    /// [`VfsError::TimedOut`] when the clock sample failed).
    fn ingress(&self, request: RequestId) -> Result<Ingress, VfsError>;

    /// Mints a caller capability for the Linux user id carried in the FUSE
    /// request header.
    ///
    /// # Errors
    ///
    /// Returns the contract error to answer the request with.
    fn attest(&self, uid: u32) -> Result<CallerCap, VfsError>;

    /// Waits for the binding's next completion; returns `None` once the
    /// binding is detached and no completion remains.
    fn next_completion(&self) -> Option<(RequestId, Completion)>;

    /// Ends the binding, releasing every open request, handle and
    /// reference. Safe to call more than once.
    fn detach(&self);
}

/// One `/dev/fuse` message endpoint: each [`Device::receive`] reads one
/// whole request frame and each [`Device::send`] writes one whole reply
/// frame.
pub trait Device: Send + Sync {
    /// Receives one request frame into `buffer`, returning its byte length
    /// or `0` when the device ended.
    ///
    /// # Errors
    ///
    /// Returns an I/O error when reading the device fails. `EINTR` is
    /// retried. `ENODEV` is the end of the device. In the idle-service
    /// loop `WouldBlock` returns to the owner. Other errors end the loop.
    fn receive(&self, buffer: &mut [u8]) -> io::Result<usize>;

    /// Sends one encoded reply frame, returning the byte count written.
    ///
    /// # Errors
    ///
    /// Returns an I/O error when writing to the device fails.
    /// [`serve_direct`] requires the entire reply to be written in one call.
    fn send(&self, reply: &[u8]) -> io::Result<usize>;

    /// Observes entry to the wait for the next request in the idle loop.
    fn waiting(&self) {}

    /// Arms any shutdown watchdog before the owner closes.
    fn stopping(&self) {}

    /// Observes successful direct negotiation after the device takes its reply.
    fn protocol_settled(&self, _negotiated: Negotiated) {}
}

impl Device for File {
    fn receive(&self, buffer: &mut [u8]) -> io::Result<usize> {
        let mut file = self;
        file.read(buffer)
    }

    fn send(&self, reply: &[u8]) -> io::Result<usize> {
        let mut file = self;
        file.write(reply)
    }
}

/// How a `/dev/fuse` connection ended without a driver error.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EndReason {
    /// The kernel sent `DESTROY` and the driver tried to answer it.
    /// The kernel may no longer have been waiting for the reply.
    Destroy,
    /// [`Device::receive`] returned `Ok(0)`.
    Eof,
    /// [`Device::receive`] or [`Device::send`] reported `ENODEV`.
    DeviceGone,
    /// The direct core ended the loop after the current request.
    CoreStopped,
}

/// Result of a `/dev/fuse` connection that ended without a driver error.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ended {
    /// The last `INIT` offer received from the kernel, if any.
    pub offered: Option<InitRequest>,
    /// What `INIT` settled, if protocol negotiation succeeded.
    pub negotiated: Option<Negotiated>,
    /// Why the connection ended.
    pub reason: EndReason,
}

/// Fatal error that ended a `/dev/fuse` connection.
#[derive(Debug)]
pub enum DriverError {
    /// The core returned a root node id of zero, which FUSE reserves.
    InvalidRoot,
    /// Fixed startup storage could not be funded or allocated.
    Storage(ironafs_vfs::VfsError),
    /// Reading a request frame from the device failed.
    Receive(io::Error),
    /// Writing a reply frame to the device failed.
    Send(io::Error),
    /// [`Device::send`] returned a count different from the encoded length.
    ShortSend {
        /// The encoded reply length.
        expected: usize,
        /// The byte count `Device::send` returned.
        written: usize,
    },
    /// A request frame's header could not be trusted.
    Frame(FrameError),
    /// The codec session reached its pending-request cap.
    Overloaded,
    /// A kernel request carried a `unique` id in the upper half reserved
    /// for the driver's own undo releases.
    RequestIdOutOfRange(u64),
    /// `INIT` negotiation refused the kernel's offer and the driver tried
    /// to answer with `EPROTO`. The kernel may no longer have been waiting.
    InitRefused {
        /// What the kernel offered.
        offered: InitRequest,
        /// Why negotiation refused it.
        refused: InitRefused,
    },
    /// [`Session::finish`](crate::session::Session::finish) refused a reply built by the driver.
    Finish(FinishError),
    /// The decoder refused an INIT request.
    MalformedInit(Malformed),
    /// The driver exhausted its internal handle or undo-request id range.
    IdExhausted,
}

impl fmt::Display for DriverError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidRoot => formatter.write_str("attachment root node id must not be zero"),
            Self::Storage(error) => write!(formatter, "fuse startup storage refused: {error}"),
            Self::Receive(error) => write!(formatter, "fuse device receive failed: {error}"),
            Self::Send(error) => write!(formatter, "fuse device send failed: {error}"),
            Self::ShortSend { expected, written } => {
                write!(
                    formatter,
                    "fuse device short send: wrote {written} of {expected} bytes"
                )
            }
            Self::Frame(error) => write!(formatter, "fuse frame error: {error}"),
            Self::Overloaded => formatter.write_str("fuse session pending-request cap reached"),
            Self::RequestIdOutOfRange(unique) => {
                write!(
                    formatter,
                    "fuse request id {unique} is in the reserved range"
                )
            }
            Self::InitRefused { refused, .. } => write!(formatter, "fuse init refused: {refused}"),
            Self::MalformedInit(malformed) => {
                write!(formatter, "malformed fuse init: {malformed:?}")
            }
            Self::Finish(error) => write!(formatter, "fuse reply finish failed: {error}"),
            Self::IdExhausted => formatter.write_str("fuse driver internal id range exhausted"),
        }
    }
}

impl Error for DriverError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Receive(error) | Self::Send(error) => Some(error),
            Self::Frame(error) => Some(error),
            Self::Storage(error) => Some(error),
            Self::InitRefused { refused, .. } => Some(refused),
            Self::Finish(error) => Some(error),
            Self::InvalidRoot
            | Self::ShortSend { .. }
            | Self::Overloaded
            | Self::RequestIdOutOfRange(_)
            | Self::MalformedInit(_)
            | Self::IdExhausted => None,
        }
    }
}

/// Serves `device` against `attachment` until the device ends or a fatal
/// error stops the connection.
///
/// Refuses a root node id of `0` before reading from `device`. Spawns one
/// scoped answerer thread, reads requests on the caller's thread, calls
/// [`Attachment::detach`] on teardown and joins the answerer before
/// returning.
///
/// # Errors
///
/// Returns [`DriverError`] if the root id is `0`, `INIT` is refused, a
/// frame or session error occurs, a request id enters the reserved upper
/// half, or device I/O fails fatally.
#[cfg(test)]
pub fn serve<D: Device + ?Sized, A: Attachment + ?Sized>(
    device: &D,
    attachment: &A,
) -> Result<Ended, DriverError> {
    let root = attachment.root();
    if root == NodeId(0) {
        return Err(DriverError::InvalidRoot);
    }
    let shared = SharedState::new();
    std::thread::scope(|scope| {
        scope.spawn(|| answer::run(device, attachment, &shared, root));
        reader::run(device, attachment, &shared, root);
    });
    let final_state = shared.into_inner();
    match final_state.end {
        EndState::Failed(error) => Err(error),
        EndState::Closing(reason) => Ok(Ended {
            offered: final_state.offered,
            negotiated: final_state.negotiated,
            reason,
        }),
        EndState::Running => Ok(Ended {
            offered: final_state.offered,
            negotiated: final_state.negotiated,
            reason: EndReason::Eof,
        }),
    }
}

/// Translates between a FUSE node id and a core [`NodeId`], swapping `1`
/// and `root`.
///
/// The swap is its own inverse, so distinct ids remain distinct. A `0`
/// either before or after the swap is refused (`None`).
pub(super) const fn swap_node_id(root: NodeId, id: u64) -> Option<u64> {
    if id == 0 || root.0 == 0 {
        return None;
    }
    let swapped = if id == FUSE_ROOT_ID {
        root.0
    } else if id == root.0 {
        FUSE_ROOT_ID
    } else {
        id
    };
    if swapped == 0 { None } else { Some(swapped) }
}

#[cfg(test)]
pub(super) fn is_enoent(error: &io::Error) -> bool {
    error.kind() == io::ErrorKind::NotFound || error.raw_os_error() == Some(Errno::ENOENT.get())
}

pub(super) fn is_enodev(error: &io::Error) -> bool {
    error.raw_os_error() == Some(UNIX_ENODEV)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HandleKind {
    /// A handle granted by OPEN.
    File,
    /// A handle granted by OPENDIR.
    Directory,
}

#[cfg(test)]
#[derive(Debug)]
pub(super) enum HandleSlot {
    Idle(HandleCap),
    InUse { undo: bool },
}

#[cfg(test)]
#[derive(Debug)]
pub(super) struct HandleEntry {
    pub(super) kind: HandleKind,
    pub(super) slot: HandleSlot,
}

#[derive(Debug)]
pub(super) enum PendingReply {
    Entry(ReplyTo<shape::Entry>),
    Attr(ReplyTo<shape::Attr>),
    Statx(ReplyTo<shape::Statx>),
    Open(ReplyTo<shape::Open>),
    Opendir(ReplyTo<shape::Opendir>),
    Data(ReplyTo<shape::Data>),
    Readdir(ReplyTo<shape::Readdir>),
    Readlink(ReplyTo<shape::Readlink>),
    Empty(ReplyTo<shape::Empty>),
}

impl PendingReply {
    pub(super) fn error(self, errno: Errno) -> Reply {
        match self {
            Self::Entry(reply) => reply.error(errno),
            Self::Attr(reply) => reply.error(errno),
            Self::Statx(reply) => reply.error(errno),
            Self::Open(reply) => reply.error(errno),
            Self::Opendir(reply) => reply.error(errno),
            Self::Data(reply) => reply.error(errno),
            Self::Readdir(reply) => reply.error(errno),
            Self::Readlink(reply) => reply.error(errno),
            Self::Empty(reply) => reply.error(errno),
        }
    }
}

#[cfg(test)]
#[derive(Debug)]
pub(super) enum EndState {
    Running,
    Closing(EndReason),
    Failed(DriverError),
}

#[cfg(test)]
#[derive(Debug)]
pub(super) struct DriverState {
    pub(super) session: Session,
    pub(super) open: BTreeMap<RequestId, PendingReply>,
    pub(super) handles: BTreeMap<u64, HandleEntry>,
    next_fh: Option<u64>,
    next_undo_id: u64,
    pub(super) offered: Option<InitRequest>,
    pub(super) negotiated: Option<Negotiated>,
    pub(super) end: EndState,
}

#[cfg(test)]
impl DriverState {
    fn new() -> Self {
        Self {
            session: Session::new(),
            open: BTreeMap::new(),
            handles: BTreeMap::new(),
            next_fh: Some(1),
            next_undo_id: u64::MAX,
            offered: None,
            negotiated: None,
            end: EndState::Running,
        }
    }

    pub(super) const fn is_running(&self) -> bool {
        matches!(self.end, EndState::Running)
    }

    pub(super) fn alloc_fh(&mut self) -> Result<u64, DriverError> {
        allocate_handle_number(&mut self.next_fh).ok_or(DriverError::IdExhausted)
    }

    pub(super) fn alloc_undo_id(&mut self) -> Result<RequestId, DriverError> {
        let id = self.next_undo_id;
        if id < DRIVER_ID_FLOOR {
            return Err(DriverError::IdExhausted);
        }
        self.next_undo_id = id.saturating_sub(1);
        Ok(RequestId(id))
    }

    pub(super) fn close(&mut self, reason: EndReason) {
        self.set_end(EndState::Closing(reason));
    }

    pub(super) fn fail(&mut self, error: DriverError) {
        self.set_end(EndState::Failed(error));
    }

    fn set_end(&mut self, end: EndState) {
        if self.is_running() {
            self.end = end;
        }
        self.handles.clear();
        self.open.clear();
    }
}

#[cfg(test)]
#[derive(Debug)]
pub(super) struct SharedState(Mutex<DriverState>);

#[cfg(test)]
impl SharedState {
    fn new() -> Self {
        Self(Mutex::new(DriverState::new()))
    }

    pub(super) fn lock(&self) -> MutexGuard<'_, DriverState> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn into_inner(self) -> DriverState {
        self.0.into_inner().unwrap_or_else(PoisonError::into_inner)
    }
}

#[cfg(test)]
#[derive(Debug)]
pub(super) enum SendOutcome {
    Sent,
    Gone,
    DeviceGone,
    Fatal(DriverError),
}

#[cfg(test)]
pub(super) fn send_reply<D: Device + ?Sized>(device: &D, bytes: &[u8]) -> SendOutcome {
    match write_reply(device, bytes) {
        Ok(()) => SendOutcome::Sent,
        Err(DriverError::Send(error)) if is_enoent(&error) => SendOutcome::Gone,
        Err(DriverError::Send(error)) if is_enodev(&error) => SendOutcome::DeviceGone,
        Err(error) => SendOutcome::Fatal(error),
    }
}

#[cfg(test)]
pub(super) fn release_handle<A: Attachment + ?Sized>(
    attachment: &A,
    kind: HandleKind,
    request: RequestId,
    handle: HandleCap,
) {
    let binding = attachment.binding();
    match kind {
        HandleKind::File => attachment.core().release(binding, request, handle),
        HandleKind::Directory => attachment
            .core()
            .release_directory(binding, request, handle),
    }
}

/// Issues a handle number once, even if the reply carrying it is refused.
fn allocate_handle_number(next: &mut Option<u64>) -> Option<u64> {
    let fh = (*next)?;
    *next = fh.checked_add(1);
    Some(fh)
}

enum Received<'a> {
    Frame(&'a [u8]),
    Interrupted,
    End(EndReason),
}

fn receive_frame<'a>(
    device: &(impl Device + ?Sized),
    buffer: &'a mut [u8],
) -> Result<Received<'a>, DriverError> {
    match device.receive(buffer) {
        Ok(0) => Ok(Received::End(EndReason::Eof)),
        Ok(len) => buffer.get(..len).map(Received::Frame).ok_or_else(|| {
            DriverError::Receive(io::Error::new(
                io::ErrorKind::InvalidData,
                "device receive returned more bytes than the buffer",
            ))
        }),
        Err(error) if error.kind() == io::ErrorKind::Interrupted => Ok(Received::Interrupted),
        Err(error) if is_enodev(&error) => Ok(Received::End(EndReason::DeviceGone)),
        Err(error) => Err(DriverError::Receive(error)),
    }
}

/// Performs one write and preserves its error for the serving loop to interpret.
fn write_reply(device: &(impl Device + ?Sized), bytes: &[u8]) -> Result<(), DriverError> {
    match device.send(bytes) {
        Ok(written) if written == bytes.len() => Ok(()),
        Ok(written) => Err(DriverError::ShortSend {
            expected: bytes.len(),
            written,
        }),
        Err(error) => Err(DriverError::Send(error)),
    }
}
