// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The `/dev/fuse` driver: serves read-only FUSE requests over a [`Device`]
//! against a core behind [`Attachment`], with zero entry and attribute
//! timeouts and direct I/O on every open (ADR 0004, L2 to L5).
//!
//! Compiled for tests alone so that no shipped build holds it: the
//! contract's fence step (`docs/specs/vfs-contract.md` section 13, Q11) is
//! not yet settled, and the scripted core ends each request in one step so
//! it does not exercise the races around submission fencing, invalidation
//! and teardown. This driver handles no invalidation events (`Attachment`
//! carries none) and answers `STATFS` as not supported
//! (`docs/specs/vfs-contract.md` 5.9 and 5.10).
//!
//! Two threads share one mutex-guarded state: the caller's thread reads and
//! decodes requests in order, and one scoped answerer thread waits in
//! [`Attachment::next_completion`] and sends replies. The lock is never
//! held across a call of [`Core`], [`Attachment`] or [`Device`]. If the
//! answerer meets a fatal error while the reader is waiting in
//! [`Device::receive`], the reader returns that error once `receive` wakes;
//! the host must unmount or abort the device when
//! [`Attachment::next_completion`] ends without its own detach.

mod answer;
pub mod convert;
mod reader;

#[cfg(test)]
mod channel_tests;
#[cfg(test)]
mod driver_support;
#[cfg(all(test, target_os = "linux"))]
mod mount_tests;
#[cfg(test)]
mod tests;

use std::collections::BTreeMap;
use std::error::Error;
use std::fmt;
use std::fs::File;
use std::io::{self, Read as _, Write as _};
use std::sync::{Mutex, MutexGuard, PoisonError};

use ironafs_vfs::{
    BindingId, CallerCap, Completion, Core, HandleCap, Ingress, NodeId, RequestId, VfsError,
};

use crate::init::{InitRefused, InitRequest, Negotiated};
use crate::reply::{Reply, ReplyTo, shape};
use crate::request::FrameError;
use crate::session::{FinishError, Session};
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
    /// retried; `ENODEV` ends the connection cleanly; every other error is
    /// fatal.
    fn receive(&self, buffer: &mut [u8]) -> io::Result<usize>;

    /// Sends one encoded reply frame, returning the byte count written.
    ///
    /// # Errors
    ///
    /// Returns an I/O error when writing the device fails. `ENOENT` means
    /// the kernel no longer waits for the request; `ENODEV` ends the
    /// connection cleanly; any other error or short write is fatal.
    fn send(&self, reply: &[u8]) -> io::Result<usize>;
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

/// How a `/dev/fuse` connection ended cleanly.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EndReason {
    /// The kernel sent `DESTROY` and the driver tried to answer it.
    /// The kernel may no longer have been waiting for the reply.
    Destroy,
    /// [`Device::receive`] returned `Ok(0)`.
    Eof,
    /// [`Device::receive`] or [`Device::send`] reported `ENODEV`.
    DeviceGone,
}

/// Result of a `/dev/fuse` connection that ended cleanly.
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
    /// [`Attachment::root`] returned `NodeId(0)`, which FUSE reserves.
    InvalidRoot,
    /// Reading a request frame from the device failed.
    Receive(io::Error),
    /// Writing a reply frame to the device failed.
    Send(io::Error),
    /// [`Device::send`] wrote fewer bytes than the whole encoded reply.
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
    /// [`Session::finish`] refused a reply built by the driver.
    Finish(FinishError),
    /// The driver exhausted its internal handle or undo-request id range.
    IdExhausted,
}

impl fmt::Display for DriverError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidRoot => formatter.write_str("attachment root node id must not be zero"),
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
            Self::InitRefused { refused, .. } => Some(refused),
            Self::Finish(error) => Some(error),
            Self::InvalidRoot
            | Self::ShortSend { .. }
            | Self::Overloaded
            | Self::RequestIdOutOfRange(_)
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

pub(super) fn is_enoent(error: &io::Error) -> bool {
    error.kind() == io::ErrorKind::NotFound || error.raw_os_error() == Some(Errno::ENOENT.get())
}

pub(super) fn is_enodev(error: &io::Error) -> bool {
    error.raw_os_error() == Some(UNIX_ENODEV)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum HandleKind {
    File,
    Directory,
}

#[derive(Debug)]
pub(super) enum HandleSlot {
    Idle(HandleCap),
    InUse { undo: bool },
}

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

#[derive(Debug)]
pub(super) enum EndState {
    Running,
    Closing(EndReason),
    Failed(DriverError),
}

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
        let fh = self.next_fh.ok_or(DriverError::IdExhausted)?;
        self.next_fh = fh.checked_add(1);
        Ok(fh)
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

#[derive(Debug)]
pub(super) struct SharedState(Mutex<DriverState>);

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

#[derive(Debug)]
pub(super) enum SendOutcome {
    Sent,
    Gone,
    DeviceGone,
    Fatal(DriverError),
}

pub(super) fn send_reply<D: Device + ?Sized>(device: &D, bytes: &[u8]) -> SendOutcome {
    match device.send(bytes) {
        Ok(written) if written == bytes.len() => SendOutcome::Sent,
        Ok(written) => SendOutcome::Fatal(DriverError::ShortSend {
            expected: bytes.len(),
            written,
        }),
        Err(error) if is_enoent(&error) => SendOutcome::Gone,
        Err(error) if is_enodev(&error) => SendOutcome::DeviceGone,
        Err(error) => SendOutcome::Fatal(DriverError::Send(error)),
    }
}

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
