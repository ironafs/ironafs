// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! A scripted core behind the `ironafs-vfs` contract, for layer tests
//! (ADR 0004, C7), so a layer is tested without the client chain and no
//! test-only command enters the shipped daemon.
//!
//! A test scripts the state (which attestation is which credential
//! context, which handles are revoked, which generations are retired,
//! which callback breaks arrive and which purges fail) and the layer under
//! test talks to the core through the contract's own values:
//!
//! - the capability table: every caller and handle capability is minted
//!   through a [`Mint`](ironafs_vfs::Mint), and any the core did not
//!   record for the binding that presents it is refused with `Stale`
//!   (C8, point 2; contract specification, 5.3, point 3);
//! - the invalidation stream of each binding, coalesced per node, with
//!   its acknowledgements and overflow (C17);
//! - weak and authoritative breaks (C24), and an injected purge failure,
//!   which stales one node in every binding (C15, point 6).
//!
//! It does not implement the contract's operations
//! ([`Core`](ironafs_vfs::Core)): it has no read, lookup or reply path.
//! [`ScriptedCore::open_handle`] stands in for the contract's open, and
//! [`ScriptedCore::release`] returns the completion that the contract's
//! release writes to the binding.
//!
//! What it does not model:
//! - request ids and the request table (5.8, point 1), so no release here
//!   can name the id of an open request (5.2, point 1);
//! - time: the core has no clock, so an event a binding neither
//!   acknowledges nor reports stays open for ever, where the contract
//!   treats it as a failed purge once its deadline passes (contract
//!   specification, 5.10, point 8);
//! - per-user bindings and their owner check (5.3, point 6): every
//!   binding is shared, so every uid is accepted;
//! - the binding and the end of an SMB session (5.3, point 1): a scripted
//!   session is accepted on every binding, for ever;
//! - suspended handles (C14): a handle is live, revoked, retired or on a
//!   detached binding;
//! - the reach of an event: a break's [`Scope`] is delivered with it, and
//!   gates or purges no node but the one it names.

use std::collections::{BTreeMap, BTreeSet};

use ironafs_vfs::{
    Ack, Attestation, BindingId, CallerCap, Completion, ContextId, Effects, Event, HandleCap,
    HandleId, IgnoredExtensions, NodeId, PurgeFailed, Reply, Scope, VfsError,
};

use ledger::Ledger;
use stream::{Answer, Stream};

mod ledger;
mod stream;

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

/// A core whose state a test scripts, behind the contract's values.
///
/// ```
/// use ironafs_test_support::ScriptedCore;
/// use ironafs_vfs::{Attestation, ContextId, VfsError};
///
/// let mut core = ScriptedCore::new(7);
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
    ledger: Ledger,
    event_bound: usize,
    streams: BTreeMap<BindingId, Stream>,
    suspect: BTreeSet<NodeId>,
}

impl ScriptedCore {
    /// The default byte bound of a binding's pending events: the contract
    /// specification's proposed 1 MiB of slot state per binding (5.10,
    /// point 9).
    pub const DEFAULT_EVENT_BOUND: usize = 1024 * 1024;

    /// How many layer faults the core counted against `binding` (contract
    /// specification, 7, point 3): a capability it presented that was
    /// recorded for another binding (5.3, point 3), a handle capability
    /// whose handle id is not the recorded one, an SMB session the core
    /// does not know (5.3, point 1), a release of a capability with no
    /// record for it (5.6, point 2), and an acknowledgement or failure
    /// report in the fault class (5.10, point 6). Nothing is counted against
    /// a binding that is not attached; a detached one keeps its count.
    #[must_use]
    pub fn layer_faults(&self, binding: BindingId) -> u64 {
        self.ledger.faults(binding)
    }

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
            ledger: Ledger::new(seed),
            event_bound: bytes,
            streams: BTreeMap::new(),
            suspect: BTreeSet::new(),
        }
    }

    /// Attaches a new binding (a mount, a volume, a share) and returns its
    /// id.
    pub fn attach(&mut self) -> BindingId {
        let binding = self.ledger.attach();
        self.streams.insert(binding, Stream::new(self.event_bound));
        binding
    }

    /// The binding dies: its caller capabilities and handles act no more
    /// (C14, point 3), its pending events are dropped, and a node stale
    /// only from its failed purge is stale no more (5.10, point 5).
    pub fn detach(&mut self, binding: BindingId) {
        self.ledger.detach(binding);
        self.streams.remove(&binding);
    }

    /// Scripts the credential context the core gives a caller that the
    /// operating system attests as `attestation`, in place of one it would
    /// create. A context starts at its first generation.
    pub fn script_context(&mut self, attestation: Attestation, context: ContextId) {
        self.ledger.script_context(attestation, context);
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
        &mut self,
        binding: BindingId,
        attestation: Attestation,
    ) -> Result<CallerCap, VfsError> {
        self.ledger.mint_caller(binding, attestation)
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
        self.ledger.check_caller(binding, cap)
    }

    /// Retires the context's current generation, as a token replaced by
    /// a different identity does (C14, points 1 and 3): its caller
    /// capabilities and handles answer [`VfsError::Stale`], and callers
    /// minted afterwards get the next generation.
    pub fn retire_generation(&mut self, context: ContextId) {
        self.ledger.retire_generation(context);
    }

    /// Opens a handle on `node` for `caller`, on `binding`, and mints its
    /// capability (C13, point 1). This is the script's stand-in for the
    /// contract's open: it checks the caller, and refuses a node a failed
    /// purge left stale (C15, point 6).
    ///
    /// # Errors
    ///
    /// As [`ScriptedCore::check_caller`] for `caller`;
    /// [`VfsError::Stale`] if `node` is stale.
    pub fn open_handle(
        &mut self,
        binding: BindingId,
        caller: &CallerCap,
        node: NodeId,
    ) -> Result<HandleCap, VfsError> {
        if self.node_stale(node) {
            self.ledger.check_caller(binding, caller)?;
            return Err(VfsError::Stale);
        }
        self.ledger.open_handle(binding, caller, node)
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
        self.ledger.check_handle(binding, cap)
    }

    /// Revokes the handle (C14, point 3): every later check of it answers
    /// [`VfsError::Stale`].
    pub fn revoke_handle(&mut self, handle: HandleId) {
        self.ledger.revoke_handle(handle);
    }

    /// Releases the handle `cap` names, if the core minted `cap` for
    /// `binding`, live or revoked. Release never fails (C9, point 4): any
    /// other capability releases nothing and is counted as a layer fault
    /// (contract specification, 5.6, point 2).
    ///
    /// Returns the release's one completion, always a success with nothing
    /// ignored, or `None` if `binding` is not attached: a release that
    /// arrives after teardown began gets none (5.8, point 9).
    pub fn release(&mut self, binding: BindingId, cap: HandleCap) -> Option<Completion> {
        self.ledger.release(binding, cap);
        self.streams.contains_key(&binding).then(|| Completion {
            outcome: Ok(Reply::Done),
            ignored_extensions: IgnoredExtensions::default(),
        })
    }

    /// Scripts that `binding` has handed its operating system `node`, so
    /// the node's coherency events reach it (C17, point 3).
    ///
    /// # Errors
    ///
    /// [`VfsError::Stale`] if `binding` is not attached.
    pub fn hold(&mut self, binding: BindingId, node: NodeId) -> Result<(), VfsError> {
        self.streams
            .get_mut(&binding)
            .ok_or(VfsError::Stale)?
            .hold(node);
        Ok(())
    }

    /// A callback break on `node`: its effects merge into the node's slot
    /// in every binding that holds it (C17, points 1 and 3). Weak evidence
    /// also marks the node suspect (C24, point 2). Neither revokes a
    /// handle: weak evidence never does (C24, point 3). A break with
    /// [`Effects::NONE`] changes nothing.
    pub fn break_node(
        &mut self,
        node: NodeId,
        evidence: Evidence,
        scope: Scope,
        effects: &Effects,
    ) {
        if *effects == Effects::NONE {
            return;
        }
        if evidence == Evidence::Weak {
            self.suspect.insert(node);
        }
        for stream in self.streams.values_mut() {
            stream.push(node, scope, effects);
        }
    }

    /// Whether a weak break marked `node` suspect.
    #[must_use]
    pub fn suspect(&self, node: NodeId) -> bool {
        self.suspect.contains(&node)
    }

    /// The next event `binding` has not been delivered: an overflow
    /// first, then node slots in node order. While an overflow waits for an
    /// earlier one's acknowledgement, node slots wait behind it. A delivered
    /// event is not delivered again until it is acknowledged.
    pub fn next_event(&mut self, binding: BindingId) -> Option<Event> {
        self.streams.get_mut(&binding)?.next_event()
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
    pub fn ack(&mut self, binding: BindingId, ack: Ack) {
        let Some(stream) = self.streams.get_mut(&binding) else {
            return;
        };
        if stream.ack(ack) == Answer::Fault {
            self.ledger.fault(binding);
        }
    }

    /// Whether `binding` must gate replies on `node` (C16, point 5): the
    /// node has pending effects there, or the binding has an
    /// unacknowledged overflow and holds the node.
    #[must_use]
    pub fn gated(&self, binding: BindingId, node: NodeId) -> bool {
        self.streams
            .get(&binding)
            .is_some_and(|stream| stream.gated(node))
    }

    /// `binding` reports that a purge it was delivered failed: a node
    /// event's ([`PurgeFailed::Node`]) or, under an overflow, one node's
    /// ([`PurgeFailed::OverflowNode`], reported before the overflow is
    /// acknowledged) (C15, point 6; C17, point 5; contract specification,
    /// 5.10, point 5). The operating system may still serve the node's old state, so the node answers
    /// [`VfsError::Stale`] in every binding: every context's handles on it,
    /// on every binding, are revoked, and new opens of it are refused. The
    /// purge is offered to `binding` again, widened to every effect, as a
    /// node event or, when its slot does not fit the bound, within the
    /// next overflow; the node's staleness ends when `binding`
    /// acknowledges the delivery that carries that offer, or is detached
    /// (a node stale in several bindings waits for each).
    /// Nothing else changes: no other node, handle or pending event.
    ///
    /// The report has no reply (5.6, point 1) and follows the validity
    /// rule of [`ScriptedCore::ack`]. An `OverflowNode` report is valid
    /// for the open overflow, a node `binding` held at its delivery, once;
    /// naming a node not held at the delivery of an overflow still open is
    /// a fault. On an overflow already acknowledged, a report is a repeat
    /// if `binding` holds the node now, and a fault if it does not. An
    /// invalid report revokes nothing.
    pub fn purge_failed(&mut self, binding: BindingId, report: PurgeFailed) {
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

    /// Whether a failed purge left `node` stale (C15, point 6).
    #[must_use]
    pub fn node_stale(&self, node: NodeId) -> bool {
        self.streams.values().any(|stream| stream.stale(node))
    }
}
