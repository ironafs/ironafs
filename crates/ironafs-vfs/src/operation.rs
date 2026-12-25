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
//! use ironafs_vfs::{CallerCap, Core, Envelope, NodeId};
//! fn misuse(core: &dyn Core, envelope: Envelope, caller: &CallerCap) {
//!     core.forget(envelope, caller, NodeId(1), 1);
//! }
//! ```
//!
//! ```compile_fail,E0061
//! // Nor a handle capability.
//! use ironafs_vfs::{Core, Envelope, HandleCap, NodeId};
//! fn misuse(core: &dyn Core, envelope: Envelope, handle: &HandleCap) {
//!     core.forget(envelope, handle, NodeId(1), 1);
//! }
//! ```
//!
//! ```
//! // Without one, the same call compiles.
//! use ironafs_vfs::{Core, Envelope, NodeId};
//! fn forget(core: &dyn Core, envelope: Envelope) {
//!     core.forget(envelope, NodeId(1), 1);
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
//! // It takes a caller.
//! use ironafs_vfs::{CallerCap, Core, Envelope, NodeId};
//! fn get(core: &dyn Core, envelope: Envelope, caller: &CallerCap) {
//!     core.get_attributes(envelope, caller, NodeId(1));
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
//! // It takes a handle.
//! use ironafs_vfs::{ByteRange, Core, Envelope, HandleCap};
//! fn read(core: &dyn Core, envelope: Envelope, handle: &HandleCap, range: ByteRange) {
//!     core.read(envelope, handle, range);
//! }
//! ```
//!
//! ```compile_fail,E0382
//! // `release` takes the handle capability by value: the layer holds no
//! // copy afterwards, and cannot read through it.
//! use ironafs_vfs::{ByteRange, Core, Envelope, HandleCap};
//! fn misuse(core: &dyn Core, first: Envelope, second: Envelope, handle: HandleCap, range: ByteRange) {
//!     core.release(first, handle);
//!     core.read(second, &handle, range);
//! }
//! ```
//!
//! ```
//! // In the other order, both calls compile.
//! use ironafs_vfs::{ByteRange, Core, Envelope, HandleCap};
//! fn close(core: &dyn Core, first: Envelope, second: Envelope, handle: HandleCap, range: ByteRange) {
//!     core.read(first, &handle, range);
//!     core.release(second, handle);
//! }
//! ```

use alloc::vec::Vec;

use crate::{
    AccessMask, Ack, Attributes, BindingId, ByteRange, CallerCap, Cookie, Extensions, FsStatistics,
    HandleCap, Ingress, LinkTarget, Listing, ListingBudget, Name, NodeId, Open, PurgeFailed,
    RequestId, VfsError,
};

/// What every contract request carries beside its operation's payload
/// (the contract specification, 5.1, point 1).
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

/// The bytes a read returns (the contract specification, 5.5, point 1).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReadData {
    /// Exactly the bytes of the range asked for, or fewer only where the
    /// file ends inside it. A read that cannot return every one of them
    /// fails; a hole reads as zeros (N46, point 4).
    pub bytes: Vec<u8>,
    /// The read result's extensions (N41, point 10).
    pub extensions: Extensions,
}

/// The payload of a completion that succeeded (the contract
/// specification, 5.1, point 2).
///
/// A reply carries no error code and no room for one: a failure is the
/// `Err` of a [`Completion`], so no reply can be both (C46, point 4).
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

/// How a request ends: its reply, or the error it failed with, never both
/// (the contract specification, 5.1, point 2).
pub type Completion = Result<Reply, VfsError>;

/// The core, as a layer sees it (the contract specification, 5.1): the
/// operations of the read-only milestone. The operations that change a
/// volume, locks, ACLs, extended attributes, `control`, change
/// notification, `reclaim`, `volume_sync`, `pin` and `unpin` are not here
/// yet.
///
/// Each call hands one request on and returns without waiting for its
/// outcome, so a layer's reader calls it and goes back to reading (C39,
/// point 2). The request's one [`Completion`] reaches the binding the
/// envelope names, from the worker that served it or from whoever claimed
/// the request at its deadline, a cancel or shutdown (5.8, point 4).
/// `forget`, `cancel`, `acknowledge` and `purge_failed` have no completion,
/// and a layer never waits for one (5.6, point 6).
///
/// Every value a layer hands in is untrusted input. Its type has already
/// refused what is over a cap (5.2). The core still looks up every id and
/// capability, and refuses the ones it did not issue for the envelope's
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
    fn open(&self, envelope: Envelope, caller: &CallerCap, open: Open);

    /// Caller operation: opens the directory `node` for listing. Completes
    /// with [`Reply::DirectoryOpened`].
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
    /// is counted as a layer fault; it never wraps (5.6, point 4). No
    /// completion.
    fn forget(&self, envelope: Envelope, node: NodeId, count: u64);

    /// Binding operation: ends the open file's handle. It never fails and
    /// waits for nothing (C9, point 4; 5.6, point 2). Completes with
    /// [`Reply::Done`].
    fn release(&self, envelope: Envelope, handle: HandleCap);

    /// Binding operation: ends the open directory's handle, as
    /// [`Core::release`] does. Completes with [`Reply::Done`].
    fn release_directory(&self, envelope: Envelope, handle: HandleCap);

    /// Binding operation: fires the cancel token of the binding's open
    /// request `request`, and nothing else. One that names no open request
    /// is ignored (5.8, point 7). No completion.
    fn cancel(&self, envelope: Envelope, request: RequestId);

    /// Binding operation: the binding applied the purge of an event it
    /// was delivered (5.10, point 3). No completion.
    fn acknowledge(&self, envelope: Envelope, ack: Ack);

    /// Binding operation: a purge the binding was delivered failed (5.10,
    /// point 5). No completion.
    fn purge_failed(&self, envelope: Envelope, report: PurgeFailed);
}
