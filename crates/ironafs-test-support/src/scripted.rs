// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! A scripted core behind the `ironafs-vfs` contract, for layer tests
//! (ADR 0004, C7), so a layer is tested without the client chain and no
//! test-only command enters the shipped daemon.
//!
//! A test scripts the filesystem tree (directories, files with optional
//! per-context bytes, symbolic links, set-uid files and special/device
//! entries, with their attributes, access rights and statistics) and the
//! dynamic state (which attestation is which credential context, which
//! handles are revoked, which generations are retired, which callback
//! breaks arrive, which purges fail and when requests are held open before
//! submission). The layer under test talks to the core through the
//! contract's own [`Core`] trait and values:
//!
//! - the capability table: every caller and handle capability is minted
//!   through a [`Mint`](ironafs_vfs::Mint), and any the core did not
//!   record for the binding that presents it is refused with `Stale`
//!   (C8, point 2; contract specification, 5.3, point 3);
//! - the per-binding bounded request table (5.8, point 1), open request id
//!   uniqueness (5.2, point 1), single completions for operations that
//!   have one and none for those that do not (5.1; 5.6, point 6), held
//!   requests with submission fence checks (5.9) and cancellation;
//! - completions reach each binding through [`ScriptedCore::next_completion`]
//!   or the blocking [`ScriptedCore::wait_completion`] (matching
//!   [`ScriptedCore::next_event`]), because `ironafs-vfs` does not yet define
//!   a `Binding` trait;
//! - the invalidation stream of each binding, coalesced per node, with
//!   its acknowledgements and overflow (C17);
//! - weak and authoritative breaks (C24), and an injected purge failure,
//!   which stales one node in every binding (C15, point 6).
//!
//! The core stays deterministic: it holds no clock, spawns no thread and
//! never sleeps.
//!
//! What it does not model:
//! - time and deadlines: the core has no clock, so request deadlines
//!   (5.8, points 2 to 4) are not enforced automatically (an
//!   [`Ingress`](ironafs_vfs::Ingress) arrival stamp is accepted as given),
//!   and an event a binding neither acknowledges nor reports stays open for
//!   ever, where the contract treats it as a failed purge once its deadline
//!   passes (contract specification, 5.10, point 8);
//! - per-user bindings and their owner check (5.3, point 6): every
//!   binding is shared, so every uid is accepted;
//! - the binding and the end of an SMB session (5.3, point 1): a scripted
//!   session is accepted on every binding, for ever;
//! - suspended handles (C14): a handle is live, revoked, retired or on a
//!   detached binding;
//! - share-access conflict enforcement (5.4, point 1) and the write or
//!   mutation operations not yet on [`Core`];
//! - the reach of an event: a break's [`Scope`] is delivered with it, and
//!   gates or purges no node but the one it names;
//! - fence retries (5.9, point 6): a reply that fails its submission fence
//!   check completes immediately with `Stale` (or `Access` if a right was
//!   lost) instead of discarding and retrying;
//! - per-effect gating and waiting on pending purges (5.9, point 5): any
//!   pending event or overflow on a node gates every reply that depends on
//!   it, and a new operation needing a gated node completes immediately with
//!   `Stale` instead of waiting for acknowledgement.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};

use ironafs_vfs::{
    AccessMask, Ack, Attestation, Attributes, BindingId, ByteRange, CallerCap, Completion,
    ContextId, Cookie, Core, Effects, Envelope, Event, FsStatistics, HandleCap, HandleId,
    IgnoredExtensions, LinkTarget, ListingBudget, Name, NodeId, Open, PurgeFailed, Reply,
    RequestId, Scope, VfsError,
};

use binding::BindingState;
use ledger::Ledger;
use stream::{Answer, Stream};
use tree::Tree;

mod binding;
mod ledger;
mod ops;
mod stream;
mod tree;

/// How strong the evidence behind a callback break is (ADR 0004, C24).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Evidence {
    /// Anything weaker than authoritative: it may only lower trust (C24,
    /// points 2 and 3).
    Weak,
    /// Protected by a key no local user can determine, bound to the
    /// object and the event (C24, point 1).
    Authoritative,
}

/// What happened when a held request's reply reached its submission fence
/// check (contract specification, 5.9, point 2).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SubmitOutcome {
    /// The fence check passed, the request was claimed, and its completion
    /// was delivered to the binding.
    Delivered,
    /// The fence check refused the reply; the prepared reply was discarded,
    /// no state change was committed, and the request completed with an
    /// error (`Stale`, or `Access` if a right was lost).
    Fenced,
    /// The request was already claimed (for example by `cancel` or
    /// `detach`), or its cancel token fired before submission; no reply was
    /// delivered.
    Late,
}

#[derive(Debug)]
struct State {
    ledger: Ledger,
    event_bound: usize,
    max_open_requests: usize,
    streams: BTreeMap<BindingId, Stream>,
    bindings: BTreeMap<BindingId, BindingState>,
    tree: Tree,
    suspect: BTreeSet<NodeId>,
}

impl State {
    fn node_stale(&self, node: NodeId) -> bool {
        self.streams.values().any(|stream| stream.stale(node))
    }

    fn ack(&mut self, binding: BindingId, ack: Ack) {
        let Some(stream) = self.streams.get_mut(&binding) else {
            return;
        };
        if stream.ack(ack) == Answer::Fault {
            self.ledger.fault(binding);
        }
    }

    fn purge_failed(&mut self, binding: BindingId, report: PurgeFailed) {
        let Some(stream) = self.streams.get_mut(&binding) else {
            return;
        };
        match stream.fail(report) {
            Answer::Valid => {
                self.ledger.revoke_node(report.node());
            }
            Answer::Repeat => {}
            Answer::Fault => self.ledger.fault(binding),
        }
    }
}

/// A core whose state a test scripts, behind the contract's values and
/// [`Core`] trait.
///
/// ```
/// use ironafs_test_support::ScriptedCore;
/// use ironafs_vfs::{Attestation, ContextId, VfsError};
///
/// let core = ScriptedCore::new(7);
/// let mount = core.attach();
/// let other = core.attach();
/// core.script_context(Attestation::FuseUid { uid: 1000 }, ContextId(1));
/// let caller = core
///     .mint_caller(mount, Attestation::FuseUid { uid: 1000 })
///     .unwrap();
/// assert_eq!(core.check_caller(mount, &caller), Ok(ContextId(1)));
/// // A capability minted for one binding does not act on another.
/// assert_eq!(core.check_caller(other, &caller), Err(VfsError::Stale));
/// assert_eq!(core.layer_faults(other), 1);
/// ```
#[derive(Debug)]
pub struct ScriptedCore {
    state: Mutex<State>,
    completions_ready: Condvar,
}

impl ScriptedCore {
    /// The default byte bound of a binding's pending events: the contract
    /// specification's proposed 1 MiB of slot state per binding (5.10,
    /// point 9).
    pub const DEFAULT_EVENT_BOUND: usize = 1024 * 1024;

    /// The default open-request table size per binding (5.2; 5.8, point 1).
    pub const DEFAULT_MAX_OPEN_REQUESTS: usize = binding::DEFAULT_MAX_OPEN_REQUESTS;

    /// A core with no bindings, whose capability nonces come from `seed`.
    #[must_use]
    pub fn new(seed: u64) -> Self {
        Self::with_event_bound(seed, Self::DEFAULT_EVENT_BOUND)
    }

    /// As [`ScriptedCore::new`], with each binding's pending events
    /// bounded at `bytes` (C17, point 6). A slot counts 64 bytes and its
    /// entry names' bytes; the slots overflow when their sum passes the
    /// bound.
    #[must_use]
    pub fn with_event_bound(seed: u64, bytes: usize) -> Self {
        Self {
            state: Mutex::new(State {
                ledger: Ledger::new(seed),
                event_bound: bytes,
                max_open_requests: Self::DEFAULT_MAX_OPEN_REQUESTS,
                streams: BTreeMap::new(),
                bindings: BTreeMap::new(),
                tree: Tree::new(),
                suspect: BTreeSet::new(),
            }),
            completions_ready: Condvar::new(),
        }
    }

    /// Sets the open-request table cap applied to each binding (5.8,
    /// point 1).
    pub fn set_max_open_requests(&self, limit: usize) {
        self.state().max_open_requests = limit;
    }

    /// How many layer faults the core counted against `binding` (contract
    /// specification, 7, point 3): a capability it presented that was
    /// recorded for another binding (5.3, point 3), a handle capability
    /// whose handle id is not the recorded one, an SMB session the core
    /// does not know (5.3, point 1), a request or release naming an open
    /// request id (5.2, point 1), a `forget` count over the references
    /// held (5.6, point 4), a release of a capability with no record for
    /// it (5.6, point 2), and an acknowledgement or failure report in the
    /// fault class (5.10, point 6). Nothing is counted against a binding
    /// that is not attached; a detached one keeps its count.
    #[must_use]
    pub fn layer_faults(&self, binding: BindingId) -> u64 {
        self.state().ledger.faults(binding)
    }

    /// How many requests on `binding` were refused with [`VfsError::Busy`]
    /// because the request table was full (5.8, point 8).
    #[must_use]
    pub fn busy_refusals(&self, binding: BindingId) -> u64 {
        self.state()
            .bindings
            .get(&binding)
            .map_or(0, BindingState::busy_refusals)
    }

    /// Attaches a new binding (a mount, a volume, a share) and returns its
    /// id.
    #[must_use]
    pub fn attach(&self) -> BindingId {
        let mut state = self.state();
        let binding = state.ledger.attach();
        let bound = state.event_bound;
        state.streams.insert(binding, Stream::new(bound));
        state.bindings.insert(binding, BindingState::new());
        binding
    }

    /// The binding dies: its caller capabilities and handles act no more
    /// (C14, point 3), any open requests complete once with
    /// [`VfsError::Interrupted`] (5.8, point 9), its hold on every node
    /// (the root included) ends, its pending events are dropped, and a
    /// node stale only from its failed purge is stale no more (5.10,
    /// point 5).
    pub fn detach(&self, binding: BindingId) {
        {
            let mut state = self.state();
            state.ledger.detach(binding);
            state.streams.remove(&binding);
            if let Some(binding_state) = state.bindings.get_mut(&binding) {
                binding_state.teardown();
            }
        }
        self.completions_ready.notify_all();
    }

    /// Scripts the credential context the core gives a caller that the
    /// operating system attests as `attestation`, in place of one it would
    /// create. A context starts at its first generation.
    pub fn script_context(&self, attestation: Attestation, context: ContextId) {
        self.state().ledger.script_context(attestation, context);
    }

    /// Mints a caller capability for `binding` from the operating system's
    /// statement of the caller (C8, point 1), at its context's current
    /// generation.
    ///
    /// # Errors
    ///
    /// [`VfsError::Stale`] if `binding` is not attached;
    /// [`VfsError::Access`] for an SMB session no test scripted: the core
    /// did not authenticate it, so it mints nothing, and the session is
    /// counted as a layer fault of `binding` (contract specification, 5.3,
    /// point 1). A uid no test scripted is always accepted, as on a shared
    /// binding: the core creates a context for it, the same one on every
    /// later call. Per-user bindings and their owner check (5.3,
    /// point 6) are not modelled.
    pub fn mint_caller(
        &self,
        binding: BindingId,
        attestation: Attestation,
    ) -> Result<CallerCap, VfsError> {
        let mut state = self.state();
        state.ledger.mint_caller(binding, attestation)
    }

    /// The credential context `cap` acts in, if the core minted it for
    /// `binding` and its generation is current.
    ///
    /// # Errors
    ///
    /// [`VfsError::Stale`] if the core has no record of `cap`'s nonce, if
    /// it recorded it for another binding (also counted as a layer fault),
    /// if `cap` names another binding, if `binding` is not attached, or if
    /// the generation recorded is retired (contract specification, 5.3,
    /// point 3). The context and generation `cap` reports about itself
    /// decide nothing (5.3, point 4).
    pub fn check_caller(&self, binding: BindingId, cap: &CallerCap) -> Result<ContextId, VfsError> {
        self.state().ledger.check_caller(binding, cap)
    }

    /// Retires the context's current generation, as a token replaced by
    /// a different identity does (C14, points 1 and 3): its caller
    /// capabilities and handles answer [`VfsError::Stale`], and callers
    /// minted afterwards get the next generation.
    pub fn retire_generation(&self, context: ContextId) {
        self.state().ledger.retire_generation(context);
    }

    /// Opens a handle on `node` for `caller`, on `binding`, and mints its
    /// capability (C13, point 1). This is a script helper beside
    /// [`Core::open`]: it checks the caller, and refuses a node a failed
    /// purge left stale (C15, point 6).
    ///
    /// # Errors
    ///
    /// As [`ScriptedCore::check_caller`] for `caller`;
    /// [`VfsError::Stale`] if `node` is stale.
    pub fn open_handle(
        &self,
        binding: BindingId,
        caller: &CallerCap,
        node: NodeId,
    ) -> Result<HandleCap, VfsError> {
        let mut state = self.state();
        if state.node_stale(node) {
            state.ledger.check_caller(binding, caller)?;
            return Err(VfsError::Stale);
        }
        state.ledger.open_handle(binding, caller, node)
    }

    /// The node `cap`'s handle is open on, if the core minted it for
    /// `binding` and it is live (C13, point 2).
    ///
    /// # Errors
    ///
    /// [`VfsError::Stale`] if the core has no record of `cap`'s nonce
    /// (another mint's, or released), if it recorded it for another binding
    /// or another handle id (each also counted as a layer fault), if `cap`
    /// names another binding, or if the handle is revoked, its generation
    /// retired or `binding` not attached (contract specification, 5.3,
    /// point 3).
    pub fn check_handle(&self, binding: BindingId, cap: &HandleCap) -> Result<NodeId, VfsError> {
        self.state().ledger.check_handle(binding, cap)
    }

    /// Revokes the handle (C14, point 3): every later check or submission
    /// of it answers [`VfsError::Stale`].
    pub fn revoke_handle(&self, handle: HandleId) {
        self.state().ledger.revoke_handle(handle);
    }

    /// Releases the handle `cap` names, if the core minted `cap` for
    /// `binding`, live or revoked. Release never fails (C9, point 4): any
    /// other capability releases nothing and is counted as a layer fault
    /// (contract specification, 5.6, point 2).
    ///
    /// Returns the release's one completion, always a success with nothing
    /// ignored, or `None` if `binding` is not attached, so that nothing is
    /// left to complete it to.
    #[must_use]
    pub fn release(&self, binding: BindingId, cap: HandleCap) -> Option<Completion> {
        let mut state = self.state();
        state.ledger.release(binding, cap);
        state.streams.contains_key(&binding).then(|| Completion {
            outcome: Ok(Reply::Done),
            ignored_extensions: IgnoredExtensions::default(),
        })
    }

    /// Adds or replaces a directory node in the scripted tree.
    ///
    /// # Errors
    ///
    /// [`VfsError::NotADirectory`] if `attributes.kind` is not
    /// [`NodeKind::Directory`](ironafs_vfs::NodeKind::Directory).
    pub fn script_directory(&self, attributes: Attributes) -> Result<(), VfsError> {
        self.state().tree.add_directory(attributes)
    }

    /// Adds or replaces a regular file node (including a set-uid file, via
    /// `attributes.mode`) with its default `bytes`. The file's reported
    /// `size` is set from `bytes.len()`.
    ///
    /// # Errors
    ///
    /// [`VfsError::OutOfRange`] if `attributes.kind` is not
    /// [`NodeKind::File`](ironafs_vfs::NodeKind::File);
    /// [`VfsError::Protocol`] if `bytes.len()` exceeds `i64::MAX`.
    pub fn script_file(&self, attributes: Attributes, bytes: Vec<u8>) -> Result<(), VfsError> {
        self.state().tree.add_file(attributes, bytes)
    }

    /// Scripts the bytes served to `context` when it reads or queries the
    /// attributes of `node`, overriding the file's default bytes.
    ///
    /// # Errors
    ///
    /// [`VfsError::NotFound`] if `node` is not in the tree;
    /// [`VfsError::IsADirectory`] or [`VfsError::OutOfRange`] if `node` is
    /// not a regular file; [`VfsError::Protocol`] if `bytes.len()` exceeds
    /// `i64::MAX`.
    pub fn script_file_bytes(
        &self,
        node: NodeId,
        context: ContextId,
        bytes: Vec<u8>,
    ) -> Result<(), VfsError> {
        self.state().tree.set_file_bytes(node, context, bytes)
    }

    /// Marks or clears `node` as tracked as unlinked while open (C10,
    /// point 1; 5.4, point 6): `open` by node refuses it with `Stale`.
    ///
    /// # Errors
    ///
    /// [`VfsError::NotFound`] if `node` is not in the tree;
    /// [`VfsError::IsADirectory`] or [`VfsError::OutOfRange`] if `node` is
    /// not a regular file.
    pub fn script_unlinked_while_open(&self, node: NodeId, unlinked: bool) -> Result<(), VfsError> {
        self.state().tree.set_unlinked_while_open(node, unlinked)
    }

    /// Adds or replaces a symbolic link node with `target`.
    ///
    /// # Errors
    ///
    /// [`VfsError::OutOfRange`] if `attributes.kind` is not
    /// [`NodeKind::SymbolicLink`](ironafs_vfs::NodeKind::SymbolicLink);
    /// [`VfsError::Protocol`] if `target`'s length exceeds `i64::MAX`.
    pub fn script_symlink(
        &self,
        attributes: Attributes,
        target: LinkTarget,
    ) -> Result<(), VfsError> {
        self.state().tree.add_symlink(attributes, target)
    }

    /// Adds or replaces a special (device) entry node in the scripted tree
    /// (L3, point 2).
    ///
    /// # Errors
    ///
    /// [`VfsError::OutOfRange`] if `attributes.kind` is not
    /// [`NodeKind::Special`](ironafs_vfs::NodeKind::Special).
    pub fn script_special(&self, attributes: Attributes) -> Result<(), VfsError> {
        self.state().tree.add_special(attributes)
    }

    /// Inserts `name -> child` into directory `parent` and bumps `parent`'s
    /// directory version (staling previously issued listing cookies).
    ///
    /// # Errors
    ///
    /// [`VfsError::NotFound`] if `parent` or `child` is not in the tree;
    /// [`VfsError::NotADirectory`] if `parent` is not a directory.
    pub fn script_link(&self, parent: NodeId, name: Name, child: NodeId) -> Result<(), VfsError> {
        self.state().tree.link(parent, name, child)
    }

    /// Scripts the effective access rights `context` holds on `node`.
    /// Unscripted pairs default to read and execute (no write).
    pub fn script_access(&self, node: NodeId, context: ContextId, allowed: AccessMask) {
        self.state().tree.set_access(node, context, allowed);
    }

    /// Scripts the filesystem figures returned by [`Core::statistics`].
    pub fn script_statistics(&self, statistics: FsStatistics) {
        self.state().tree.set_statistics(statistics);
    }

    /// Scripts that `binding` holds a reference to `node`, so the node's
    /// coherency events reach it (C17, point 3) and operations on `binding`
    /// may name it.
    ///
    /// # Errors
    ///
    /// [`VfsError::Stale`] if `binding` is not attached.
    pub fn hold(&self, binding: BindingId, node: NodeId) -> Result<(), VfsError> {
        let mut state = self.state();
        state
            .streams
            .get_mut(&binding)
            .ok_or(VfsError::Stale)?
            .hold(node);
        if let Some(binding_state) = state.bindings.get_mut(&binding) {
            binding_state.hold(node);
        }
        Ok(())
    }

    /// Designates `root` as `binding`'s root directory and pins one
    /// reference to it that [`Core::forget`] never drops.
    /// [`Core::open_directory`] on `root` needs no earlier `lookup`, by any
    /// caller.
    ///
    /// # Errors
    ///
    /// [`VfsError::Stale`] if `binding` is not attached.
    pub fn set_root(&self, binding: BindingId, root: NodeId) -> Result<(), VfsError> {
        let mut state = self.state();
        state
            .streams
            .get_mut(&binding)
            .ok_or(VfsError::Stale)?
            .hold(root);
        if let Some(binding_state) = state.bindings.get_mut(&binding) {
            binding_state.set_root(root);
        }
        Ok(())
    }

    /// How many references `binding` currently holds for `node`.
    #[must_use]
    pub fn held_refs(&self, binding: BindingId, node: NodeId) -> u64 {
        self.state()
            .bindings
            .get(&binding)
            .map_or(0, |held| held.ref_count(node))
    }

    /// How many handle records `binding` currently holds in the ledger.
    #[must_use]
    pub fn open_handles(&self, binding: BindingId) -> usize {
        self.state().ledger.open_handles(binding)
    }

    /// When `hold` is true, new [`Core`] operations with an envelope on
    /// `binding` stay open in its request table instead of submitting
    /// immediately, so a test can mutate state (revoke, break, retire,
    /// forget or cancel) before calling [`ScriptedCore::submit_held`].
    pub fn hold_requests(&self, binding: BindingId, hold: bool) {
        if let Some(binding_state) = self.state().bindings.get_mut(&binding) {
            binding_state.holding = hold;
        }
    }

    /// The request ids currently open (held) in `binding`'s request table.
    #[must_use]
    pub fn open_requests(&self, binding: BindingId) -> Vec<RequestId> {
        self.state()
            .bindings
            .get(&binding)
            .map_or_else(Vec::new, BindingState::open_ids)
    }

    /// Lets the held request `request` on `binding` reach its submission
    /// fence check (5.9, point 2) and claim.
    #[must_use]
    pub fn submit_held(&self, binding: BindingId, request: RequestId) -> SubmitOutcome {
        let outcome = ops::submit_open(&mut self.state(), binding, request);
        self.completions_ready.notify_all();
        outcome
    }

    /// Lets every currently held request on `binding` reach submission, in
    /// ascending [`RequestId`] order.
    #[must_use]
    pub fn submit_all_held(&self, binding: BindingId) -> Vec<(RequestId, SubmitOutcome)> {
        let outcomes = {
            let mut state = self.state();
            let ids = state
                .bindings
                .get(&binding)
                .map_or_else(Vec::new, BindingState::open_ids);
            ids.into_iter()
                .map(|id| (id, ops::submit_open(&mut state, binding, id)))
                .collect()
        };
        self.completions_ready.notify_all();
        outcomes
    }

    /// The next [`Completion`] delivered to `binding`, paired with the
    /// [`RequestId`] it answers, in delivery order.
    #[must_use]
    pub fn next_completion(&self, binding: BindingId) -> Option<(RequestId, Completion)> {
        self.state()
            .bindings
            .get_mut(&binding)
            .and_then(BindingState::next_completion)
    }

    /// Waits for the next [`Completion`] delivered to `binding`, paired
    /// with the [`RequestId`] it answers, in delivery order, returning
    /// `None` once `binding` is detached and no completion remains.
    #[must_use]
    pub fn wait_completion(&self, binding: BindingId) -> Option<(RequestId, Completion)> {
        let mut state = self.state();
        loop {
            if let Some(completion) = state
                .bindings
                .get_mut(&binding)
                .and_then(BindingState::next_completion)
            {
                return Some(completion);
            }
            if !state.ledger.attached(binding) {
                return None;
            }
            state = self
                .completions_ready
                .wait(state)
                .unwrap_or_else(PoisonError::into_inner);
        }
    }

    /// A callback break on `node`: its break counter advances (C16,
    /// point 1), and its effects merge into the node's slot in every
    /// binding that holds it (C17, points 1 and 3). Weak evidence also
    /// marks the node suspect (C24, point 2). Neither revokes a handle:
    /// weak evidence never does (C24, point 3). A break with
    /// [`Effects::NONE`] changes nothing.
    pub fn break_node(&self, node: NodeId, evidence: Evidence, scope: Scope, effects: &Effects) {
        if *effects == Effects::NONE {
            return;
        }
        let mut state = self.state();
        state.tree.record_break(node);
        if evidence == Evidence::Weak {
            state.suspect.insert(node);
        }
        for stream in state.streams.values_mut() {
            stream.push(node, scope, effects);
        }
    }

    /// Whether a weak break marked `node` suspect.
    #[must_use]
    pub fn suspect(&self, node: NodeId) -> bool {
        self.state().suspect.contains(&node)
    }

    /// The next event `binding` has not been delivered: an overflow
    /// first, then node slots in node order. While an overflow waits for an
    /// earlier one's acknowledgement, node slots wait behind it. A delivered
    /// event is not delivered again until it is acknowledged.
    #[must_use]
    pub fn next_event(&self, binding: BindingId) -> Option<Event> {
        self.state().streams.get_mut(&binding)?.next_event()
    }

    /// `binding` acknowledges that it applied an event's purge (C17,
    /// point 2; contract specification, 5.10, point 3). It clears each
    /// effect merged at or below the revision it names; effects merged
    /// later stay pending under their own revision (C17, point 6).
    ///
    /// An acknowledgement has no reply, and is valid only if it answers an
    /// open delivery: the node's one unanswered delivery (still open when
    /// its slot folded into an overflow), or the open overflow (5.10,
    /// point 6). An invalid one changes nothing and is in one of two
    /// classes. It is a layer fault of `binding` if its revision is above
    /// the latest delivered for that node or overflow, if `binding` does
    /// not hold the node or never had a delivery for it, or if no overflow
    /// was delivered. Otherwise it is a repeat, ignored: a second answer, a
    /// revision at or below the latest delivered (zero included), an
    /// overflow already acknowledged. A binding not attached is ignored.
    pub fn ack(&self, binding: BindingId, ack: Ack) {
        self.state().ack(binding, ack);
    }

    /// Whether `binding` must gate replies on `node` (C16, point 5): the
    /// node has pending effects there, or the binding has an
    /// unacknowledged overflow and holds the node.
    #[must_use]
    pub fn gated(&self, binding: BindingId, node: NodeId) -> bool {
        self.state()
            .streams
            .get(&binding)
            .is_some_and(|stream| stream.gated(node))
    }

    /// `binding` reports that a purge it was delivered failed: a node
    /// event's ([`PurgeFailed::Node`]) or, under an overflow, one node's
    /// ([`PurgeFailed::OverflowNode`], reported before the overflow is
    /// acknowledged) (C15, point 6; C17, point 5; contract specification,
    /// 5.10, point 5). The operating system may still serve the node's old
    /// state, so the node answers [`VfsError::Stale`] in every binding:
    /// every context's handles on it, on every binding, are revoked, and
    /// new opens of it are refused. The purge is offered to `binding`
    /// again, widened to every effect, as a node event or, when its slot
    /// does not fit the bound, within the next overflow; the node's
    /// staleness ends when `binding` acknowledges the delivery that carries
    /// that offer, or is detached (a node stale in several bindings waits
    /// for each). Nothing else changes: no other node, handle or pending
    /// event.
    ///
    /// The report has no reply (5.6, point 1) and follows the validity
    /// rule of [`ScriptedCore::ack`]. An `OverflowNode` report is valid
    /// for the open overflow, a node `binding` held at its delivery, once;
    /// naming a node not held at the delivery of an overflow still open is
    /// a fault. On an overflow already acknowledged, a report is a repeat
    /// if `binding` holds the node now, and a fault if it does not. An
    /// invalid report revokes nothing.
    pub fn purge_failed(&self, binding: BindingId, report: PurgeFailed) {
        self.state().purge_failed(binding, report);
    }

    /// Whether a failed purge left `node` stale (C15, point 6).
    #[must_use]
    pub fn node_stale(&self, node: NodeId) -> bool {
        self.state().node_stale(node)
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Core for ScriptedCore {
    fn lookup(&self, envelope: Envelope, caller: &CallerCap, parent: NodeId, name: Name) {
        ops::lookup(&mut self.state(), envelope, caller, parent, &name);
        self.completions_ready.notify_all();
    }

    fn get_attributes(&self, envelope: Envelope, caller: &CallerCap, node: NodeId) {
        ops::get_attributes(&mut self.state(), envelope, caller, node);
        self.completions_ready.notify_all();
    }

    fn access(&self, envelope: Envelope, caller: &CallerCap, node: NodeId, mask: AccessMask) {
        ops::access(&mut self.state(), envelope, caller, node, mask);
        self.completions_ready.notify_all();
    }

    fn open(&self, envelope: Envelope, caller: &CallerCap, open: Open) {
        ops::open(&mut self.state(), envelope, caller, &open);
        self.completions_ready.notify_all();
    }

    fn open_directory(&self, envelope: Envelope, caller: &CallerCap, node: NodeId) {
        ops::open_directory(&mut self.state(), envelope, caller, node);
        self.completions_ready.notify_all();
    }

    fn read_link(&self, envelope: Envelope, caller: &CallerCap, node: NodeId) {
        ops::read_link(&mut self.state(), envelope, caller, node);
        self.completions_ready.notify_all();
    }

    fn statistics(&self, envelope: Envelope, caller: &CallerCap, node: NodeId) {
        ops::statistics(&mut self.state(), envelope, caller, node);
        self.completions_ready.notify_all();
    }

    fn read(&self, envelope: Envelope, handle: &HandleCap, range: ByteRange) {
        ops::read(&mut self.state(), envelope, handle, range);
        self.completions_ready.notify_all();
    }

    fn read_directory(
        &self,
        envelope: Envelope,
        handle: &HandleCap,
        cookie: Cookie,
        budget: ListingBudget,
    ) {
        ops::read_directory(&mut self.state(), envelope, handle, cookie, budget);
        self.completions_ready.notify_all();
    }

    fn get_information(&self, envelope: Envelope, handle: &HandleCap) {
        ops::get_information(&mut self.state(), envelope, handle);
        self.completions_ready.notify_all();
    }

    fn forget(&self, binding: BindingId, node: NodeId, count: u64) {
        ops::forget(&mut self.state(), binding, node, count);
    }

    fn release(&self, binding: BindingId, request: RequestId, handle: HandleCap) {
        ops::release(&mut self.state(), binding, request, handle);
        self.completions_ready.notify_all();
    }

    fn release_directory(&self, binding: BindingId, request: RequestId, handle: HandleCap) {
        ops::release(&mut self.state(), binding, request, handle);
        self.completions_ready.notify_all();
    }

    fn cancel(&self, binding: BindingId, request: RequestId) {
        ops::cancel(&mut self.state(), binding, request);
        self.completions_ready.notify_all();
    }

    fn acknowledge(&self, binding: BindingId, ack: Ack) {
        self.state().ack(binding, ack);
    }

    fn purge_failed(&self, binding: BindingId, report: PurgeFailed) {
        self.state().purge_failed(binding, report);
    }
}
