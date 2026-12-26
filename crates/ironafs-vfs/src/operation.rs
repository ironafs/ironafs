// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The operations a layer asks of the core, in their three kinds (ADR
//! 0004, C7, points 2 to 4; the contract specification, 5.1 and 5.4 to
//! 5.6).
//!
//! - A **caller operation** takes a `&CallerCap`.
//! - A **handle operation** takes a `&HandleCap` and acts with the
//!   handle's authority.
//! - A **binding operation** takes no capability to act with, so it can
//!   act for no caller: it only gives up or reports what the binding
//!   already holds. `release` and `release_directory` take, by value, the
//!   `HandleCap` they end.
//!
//! The kinds are argument types, so the compiler refuses an operation
//! called with the wrong authority. The examples below each differ from
//! code that compiles only in the property they show, and name the error
//! they are written to give; stable rustdoc checks that they fail to
//! compile, not which error they give.
//!
//! ```compile_fail,E0061
//! // A binding operation takes no caller capability.
//! use ironafs_vfs::{BindingId, CallerCap, Core, NodeId};
//! fn misuse(core: &dyn Core, binding: BindingId, caller: &CallerCap) {
//!     core.forget(binding, caller, NodeId(1), 1);
//! }
//! ```
//!
//! ```compile_fail,E0061
//! // Nor a handle capability.
//! use ironafs_vfs::{BindingId, Core, HandleCap, NodeId};
//! fn misuse(core: &dyn Core, binding: BindingId, handle: &HandleCap) {
//!     core.forget(binding, handle, NodeId(1), 1);
//! }
//! ```
//!
//! ```compile_fail,E0061
//! // `cancel` takes no capability either.
//! use ironafs_vfs::{BindingId, CallerCap, Core, RequestId};
//! fn misuse(core: &dyn Core, binding: BindingId, caller: &CallerCap) {
//!     core.cancel(binding, caller, RequestId(1));
//! }
//! ```
//!
//! ```compile_fail,E0061
//! // Nor does `acknowledge`.
//! use ironafs_vfs::{Ack, BindingId, CallerCap, Core};
//! fn misuse(core: &dyn Core, binding: BindingId, caller: &CallerCap, ack: Ack) {
//!     core.acknowledge(binding, caller, ack);
//! }
//! ```
//!
//! ```compile_fail,E0061
//! // Nor does `purge_failed`.
//! use ironafs_vfs::{BindingId, CallerCap, Core, PurgeFailed};
//! fn misuse(core: &dyn Core, binding: BindingId, caller: &CallerCap, report: PurgeFailed) {
//!     core.purge_failed(binding, caller, report);
//! }
//! ```
//!
//! ```
//! // Without one, the same calls compile. They need no envelope, so no
//! // clock sample either.
//! use ironafs_vfs::{Ack, BindingId, Core, NodeId, PurgeFailed, RequestId};
//! fn report(core: &dyn Core, binding: BindingId, ack: Ack, report: PurgeFailed) {
//!     core.forget(binding, NodeId(1), 1);
//!     core.cancel(binding, RequestId(1));
//!     core.acknowledge(binding, ack);
//!     core.purge_failed(binding, report);
//! }
//! ```
//!
//! ```compile_fail,E0308
//! // A caller operation does not act on a handle's authority.
//! use ironafs_vfs::{Core, Envelope, HandleCap, NodeId};
//! fn misuse(core: &dyn Core, envelope: Envelope, handle: &HandleCap) {
//!     core.get_attributes(envelope, handle, NodeId(1));
//! }
//! ```
//!
//! ```
//! // It takes a caller, as each of the others does.
//! use ironafs_vfs::{AccessMask, CallerCap, Core, Envelope, Name, NodeId, Open};
//! fn call(core: &dyn Core, next: fn() -> Envelope, caller: &CallerCap, name: Name, mask: AccessMask, open: Open) {
//!     core.lookup(next(), caller, NodeId(1), name);
//!     core.get_attributes(next(), caller, NodeId(1));
//!     core.access(next(), caller, NodeId(1), mask);
//!     core.open(next(), caller, open);
//!     core.open_directory(next(), caller, NodeId(1));
//!     core.read_link(next(), caller, NodeId(1));
//!     core.statistics(next(), caller, NodeId(1));
//! }
//! ```
//!
//! ```compile_fail,E0308
//! // A handle operation does not act on a caller's authority.
//! use ironafs_vfs::{ByteRange, CallerCap, Core, Envelope};
//! fn misuse(core: &dyn Core, envelope: Envelope, caller: &CallerCap, range: ByteRange) {
//!     core.read(envelope, caller, range);
//! }
//! ```
//!
//! ```
//! // It takes a handle, as each of the others does.
//! use ironafs_vfs::{ByteRange, Cookie, Core, Envelope, HandleCap, ListingBudget};
//! fn call(core: &dyn Core, next: fn() -> Envelope, handle: &HandleCap, range: ByteRange, budget: ListingBudget) {
//!     core.read(next(), handle, range);
//!     core.read_directory(next(), handle, Cookie::START, budget);
//!     core.get_information(next(), handle);
//! }
//! ```
//!
//! ```compile_fail,E0382
//! // `release` takes the handle capability by value: the layer holds no
//! // copy afterwards, and cannot read through it.
//! use ironafs_vfs::{BindingId, ByteRange, Core, Envelope, HandleCap, RequestId};
//! fn misuse(core: &dyn Core, binding: BindingId, envelope: Envelope, handle: HandleCap, range: ByteRange) {
//!     core.release(binding, RequestId(1), handle);
//!     core.read(envelope, &handle, range);
//! }
//! ```
//!
//! ```
//! // In the other order, both calls compile.
//! use ironafs_vfs::{BindingId, ByteRange, Core, Envelope, HandleCap, RequestId};
//! fn close(core: &dyn Core, binding: BindingId, envelope: Envelope, handle: HandleCap, range: ByteRange) {
//!     core.read(envelope, &handle, range);
//!     core.release(binding, RequestId(1), handle);
//! }
//! ```
//!
//! ```
//! // Neither release needs an envelope, so no clock sample: a layer whose
//! // sample failed can still end a handle and be answered.
//! use ironafs_vfs::{BindingId, Core, HandleCap, RequestId};
//! fn end(core: &dyn Core, binding: BindingId, file: HandleCap, directory: HandleCap) {
//!     core.release(binding, RequestId(1), file);
//!     core.release_directory(binding, RequestId(2), directory);
//! }
//! ```
//!
//! ```compile_fail,E0061
//! // A release names the request its completion answers.
//! use ironafs_vfs::{BindingId, Core, HandleCap};
//! fn misuse(core: &dyn Core, binding: BindingId, handle: HandleCap) {
//!     core.release(binding, handle);
//! }
//! ```
//!
//! ```compile_fail,E0061
//! // So does a release of a directory.
//! use ironafs_vfs::{BindingId, Core, HandleCap};
//! fn misuse(core: &dyn Core, binding: BindingId, handle: HandleCap) {
//!     core.release_directory(binding, handle);
//! }
//! ```
//!
//! ```compile_fail,E0382
//! // `release_directory` takes it by value too.
//! use ironafs_vfs::{BindingId, Core, Envelope, HandleCap, RequestId};
//! fn misuse(core: &dyn Core, binding: BindingId, envelope: Envelope, handle: HandleCap) {
//!     core.release_directory(binding, RequestId(1), handle);
//!     core.get_information(envelope, &handle);
//! }
//! ```
//!
//! ```
//! // In the other order, both calls compile.
//! use ironafs_vfs::{BindingId, Core, Envelope, HandleCap, RequestId};
//! fn close(core: &dyn Core, binding: BindingId, envelope: Envelope, handle: HandleCap) {
//!     core.get_information(envelope, &handle);
//!     core.release_directory(binding, RequestId(1), handle);
//! }
//! ```

use alloc::vec::Vec;
use core::fmt;

use crate::{
    AccessMask, Ack, Attributes, BindingId, ByteRange, CallerCap, Cookie, Extensions, FsStatistics,
    HandleCap, IgnoredExtensions, Ingress, LinkTarget, Listing, ListingBudget, MAX_DATA_BYTES,
    Name, NodeId, Open, PurgeFailed, RequestId, VfsError,
};

#[cfg(test)]
mod tests;

/// What every caller and handle operation and `volume_sync` carry beside
/// their payload (the contract specification, 5.1, point 1).
///
/// The other binding operations take a [`BindingId`] instead. Those with
/// a completion also take the [`RequestId`] it answers. A layer can call
/// them when its clock sample failed and it has no [`Ingress`].
///
/// It holds no capability and no deadline: the core builds the deadline
/// itself, from the arrival the ingress recorded (5.8, point 2).
#[derive(Debug)]
pub struct Envelope {
    /// The binding the request arrived on.
    pub binding: BindingId,
    /// What the ingress recorded: the request's id, its arrival and its
    /// cancel token.
    pub ingress: Ingress,
    /// The request's extensions, the only such list a request carries. A
    /// critical one the core does not know refuses the request whole
    /// (N41, point 4; 5.6, point 5).
    pub extensions: Extensions,
}

/// The bytes a read returns, at most [`MAX_DATA_BYTES`] (the contract
/// specification, 5.5, point 1).
///
/// `Debug` shows how many bytes there are and none of them: they are a
/// user's file data, and must not reach a log.
#[derive(Clone, PartialEq, Eq)]
pub struct ReadData {
    bytes: Vec<u8>,
    extensions: Extensions,
}

impl ReadData {
    /// The result of a read: exactly the bytes of the range asked for, or
    /// fewer only where the file ends inside it. A read that cannot return
    /// every one of them fails; a hole reads as zeros (N46, point 4). The
    /// extensions are the read result's own (N41, point 10).
    ///
    /// # Errors
    ///
    /// [`VfsError::Protocol`] if there are more than [`MAX_DATA_BYTES`]
    /// bytes: a reply over its cap fails the operation (5.12, point 5).
    pub fn new(bytes: Vec<u8>, extensions: Extensions) -> Result<Self, VfsError> {
        match u32::try_from(bytes.len()) {
            Ok(length) if length <= MAX_DATA_BYTES => Ok(Self { bytes, extensions }),
            _ => Err(VfsError::Protocol),
        }
    }

    /// The bytes read.
    #[must_use]
    pub fn as_bytes(&self) -> &[u8] {
        &self.bytes
    }

    /// The read result's extensions.
    #[must_use]
    pub const fn extensions(&self) -> &Extensions {
        &self.extensions
    }
}

impl fmt::Debug for ReadData {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ReadData")
            .field("len", &self.bytes.len())
            .field("extensions", &self.extensions)
            .finish_non_exhaustive()
    }
}

/// The payload of a completion that succeeded (the contract
/// specification, 5.1, point 2).
///
/// A reply carries no error code and no room for one: a failure is the
/// `Err` of a [`Completion`]'s outcome, so no reply can be both (C46,
/// point 4).
#[derive(Debug)]
pub enum Reply {
    /// To `lookup`: the entry found. The binding now holds one more
    /// reference to its node, which a `forget` gives up.
    Entry(Attributes),
    /// To `get_attributes` and `get_information`.
    Attributes(Attributes),
    /// To `access`, `release` and `release_directory`: nothing but that
    /// the request succeeded.
    Done,
    /// To `open`.
    Opened {
        /// The handle opened.
        handle: HandleCap,
        /// The entry opened. For an open by name it is a reference as
        /// for a `lookup`; an open by node names the node the binding
        /// already holds, and gives it no further reference.
        entry: Attributes,
        /// Whether the open created the file.
        created: bool,
    },
    /// To `open_directory`: the handle to list the directory through.
    DirectoryOpened(HandleCap),
    /// To `read`.
    Data(ReadData),
    /// To `read_directory`.
    Listing(Listing),
    /// To `read_link`.
    LinkTarget(LinkTarget),
    /// To `statistics`.
    Statistics(FsStatistics),
}

/// A request that succeeded, as its worker submits it to the fence check:
/// its reply, and what the core ignored of the request (the contract
/// specification, 5.1, point 2; 5.9, point 2).
#[derive(Debug)]
pub struct Answered {
    /// The operation's payload.
    pub reply: Reply,
    /// The tags of the request's unknown non-critical extensions (N41,
    /// point 9; 5.6, point 5).
    pub ignored_extensions: IgnoredExtensions,
}

/// How a request ends: with its reply or with the error it failed with,
/// never both, and in either case with what the core ignored of the
/// request (the contract specification, 5.1, point 2).
///
/// ```
/// use ironafs_vfs::{Answered, Completion, IgnoredExtensions, Reply, VfsError};
///
/// // A success that reaches its submission after the deadline: the error
/// // takes the reply's place, and still names the ignored extension.
/// fn too_late(answered: Answered) -> Completion {
///     Completion {
///         outcome: Err(VfsError::TimedOut),
///         ignored_extensions: answered.ignored_extensions,
///     }
/// }
///
/// let ignored_extensions = IgnoredExtensions::new([7])?;
/// let completion = too_late(Answered { reply: Reply::Done, ignored_extensions });
/// assert!(matches!(completion.outcome, Err(VfsError::TimedOut)));
/// assert_eq!(completion.ignored_extensions.tags(), [7]);
/// # Ok::<(), ironafs_vfs::ExtensionError>(())
/// ```
#[derive(Debug)]
pub struct Completion {
    /// The operation's payload, or why it failed.
    pub outcome: Result<Reply, VfsError>,
    /// The tags of the request's unknown non-critical extensions (N41,
    /// point 9; 5.6, point 5). Empty for a request without an envelope,
    /// since the core sees no list (5.1, points 1 and 2).
    pub ignored_extensions: IgnoredExtensions,
}

/// The core, as a layer sees it (the contract specification, 5.1): the
/// operations of the read-only milestone. The operations that change a
/// volume, locks, ACLs, `rights`, extended attributes, `seek`, `commit`,
/// `control`, change notification, `reclaim`, `volume_sync`, `pin` and
/// `unpin` are not here yet.
///
/// Each call with an envelope hands one request on and returns without
/// waiting for its outcome, so a layer's reader calls it and goes back to
/// reading (C39, point 2). Its one [`Completion`] reaches the binding the
/// envelope names, from the worker that served it or from whoever claimed
/// the request at its deadline, a cancel or shutdown (5.8, point 4).
///
/// A release has a completion and no deadline (5.8, point 3). `forget`,
/// `cancel`, `acknowledge` and `purge_failed` have no completion, and a
/// layer never waits for one (5.6, point 6).
///
/// A request whose id is that of an open request gets no completion (5.2,
/// point 1).
///
/// Every value a layer hands in is untrusted input. Its type has already
/// refused what is over a cap (5.2). What an open by node may ask is the
/// one rule its type does not hold. [`Core::open`] says when to apply
/// [`Open::refusal`]. The core still looks up every id and
/// capability, and refuses the ones it did not issue for the call's
/// binding (5.2, point 1; 5.3, point 3): the capability argument says
/// which kind of authority an operation takes, not that the authority is
/// valid.
///
/// ```
/// use ironafs_vfs::{CallerCap, Core, Envelope, Name, NodeId};
///
/// // A layer resolves a path one component at a time (5.4, point 2).
/// fn component(core: &dyn Core, envelope: Envelope, caller: &CallerCap, parent: NodeId) {
///     if let Ok(name) = Name::new(b"notes.txt") {
///         core.lookup(envelope, caller, parent, name);
///     }
/// }
/// ```
pub trait Core {
    /// Caller operation: looks `name` up in the directory `parent`.
    /// Completes with [`Reply::Entry`].
    fn lookup(&self, envelope: Envelope, caller: &CallerCap, parent: NodeId, name: Name);

    /// Caller operation: the attributes of `node`. Completes with
    /// [`Reply::Attributes`].
    fn get_attributes(&self, envelope: Envelope, caller: &CallerCap, node: NodeId);

    /// Caller operation: whether the caller may do what `mask` names to
    /// `node`. Completes with [`Reply::Done`] if so, and with
    /// [`VfsError::Access`] if not.
    fn access(&self, envelope: Envelope, caller: &CallerCap, node: NodeId, mask: AccessMask);

    /// Caller operation: opens a file. Completes with [`Reply::Opened`].
    ///
    /// The core applies [`Open::refusal`] after checking the request id
    /// (5.2, point 1), the caller capability (5.3, point 3) and the
    /// extensions (5.6, point 5), before acting on the target or stream.
    fn open(&self, envelope: Envelope, caller: &CallerCap, open: Open);

    /// Caller operation: opens the directory `node` for listing. Completes
    /// with [`Reply::DirectoryOpened`].
    ///
    /// As for an open by node, the binding must hold a reference at
    /// admission and claim, and the caller's own context must have looked
    /// up the node on this binding (5.4, point 6). The binding's root node
    /// needs no lookup. Only the tests' scripted core opens a directory by
    /// node until section 13's Q11 and Q12 are settled.
    fn open_directory(&self, envelope: Envelope, caller: &CallerCap, node: NodeId);

    /// Caller operation: the target of the symbolic link `node`. Completes
    /// with [`Reply::LinkTarget`].
    fn read_link(&self, envelope: Envelope, caller: &CallerCap, node: NodeId);

    /// Caller operation: the figures of the file system `node` is in.
    /// Completes with [`Reply::Statistics`].
    fn statistics(&self, envelope: Envelope, caller: &CallerCap, node: NodeId);

    /// Handle operation: reads `range` of the open file. Completes with
    /// [`Reply::Data`].
    fn read(&self, envelope: Envelope, handle: &HandleCap, range: ByteRange);

    /// Handle operation: one page of the open directory's listing, from
    /// `cookie`, of whole entries up to `budget`. Completes with
    /// [`Reply::Listing`].
    fn read_directory(
        &self,
        envelope: Envelope,
        handle: &HandleCap,
        cookie: Cookie,
        budget: ListingBudget,
    );

    /// Handle operation: the attributes of the open node. Completes with
    /// [`Reply::Attributes`].
    fn get_information(&self, envelope: Envelope, handle: &HandleCap);

    /// Binding operation: the binding gives up `count` references to
    /// `node`. A count over what the binding holds gives them all up and
    /// is counted as a layer fault; it never wraps (5.6, point 4). The
    /// hold on the binding's root that attaching gave is no such reference,
    /// and stays (5.4, point 6). No completion.
    fn forget(&self, binding: BindingId, node: NodeId, count: u64);

    /// Binding operation: ends the open file's handle. It never fails and
    /// waits for nothing (C9, point 4; 5.6, point 2). Completes `request`
    /// with [`Reply::Done`], and never with an error.
    ///
    /// If `request` is the id of an open request, that is a layer fault: the
    /// handle ends all the same, and nothing is completed (5.2, point 1).
    fn release(&self, binding: BindingId, request: RequestId, handle: HandleCap);

    /// Binding operation: ends the open directory's handle, as
    /// [`Core::release`] does. Completes with [`Reply::Done`], as it does.
    fn release_directory(&self, binding: BindingId, request: RequestId, handle: HandleCap);

    /// Binding operation: fires the cancel token of the binding's open
    /// request `request`, and nothing else. One that names no open request
    /// is ignored (5.8, point 7). No completion.
    fn cancel(&self, binding: BindingId, request: RequestId);

    /// Binding operation: the binding applied the purge of an event it
    /// was delivered (5.10, point 3). No completion.
    fn acknowledge(&self, binding: BindingId, ack: Ack);

    /// Binding operation: a purge the binding was delivered failed (5.10,
    /// point 5). No completion.
    fn purge_failed(&self, binding: BindingId, report: PurgeFailed);
}
