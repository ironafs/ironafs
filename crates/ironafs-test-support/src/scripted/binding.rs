// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Per-binding state for contract operations in the scripted core: node
//! reference counts, caller lookup records, the bounded open request
//! table (contract specification, 5.8, point 1), held requests awaiting
//! submission, and the completion queue.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fmt;

use ironafs_time::WatchRef;
use ironafs_vfs::{
    AccessMode, Attributes, Completion, ContextId, Cookie, CredentialGeneration, HandleId,
    IgnoredExtensions, NodeId, Reply, RequestId, VfsError,
};

/// The default cap on open requests per binding (contract specification,
/// 5.2; 5.8, point 1).
pub(super) const DEFAULT_MAX_OPEN_REQUESTS: usize = 1024;

/// The authority snapshotted at admission for the submission fence check
/// (5.9, point 2, step 3).
#[derive(Clone, Copy, Debug)]
pub(super) enum TicketAuth {
    Caller {
        nonce: u128,
        context: ContextId,
        generation: CredentialGeneration,
    },
    Handle {
        nonce: u128,
        handle: HandleId,
        context: ContextId,
        generation: CredentialGeneration,
        node: NodeId,
        rights_at_open: u32,
        required_right: u32,
    },
}

impl TicketAuth {
    pub(super) const fn context(self) -> ContextId {
        match self {
            Self::Caller { context, .. } | Self::Handle { context, .. } => context,
        }
    }
}

/// State changes committed only when a request wins its claim (contract
/// specification, section 13, Q10).
#[derive(Debug)]
pub(super) enum ClaimEffect {
    None,
    AddLookup {
        child: NodeId,
        context: ContextId,
        generation: CredentialGeneration,
    },
    OpenFile {
        node: NodeId,
        context: ContextId,
        generation: CredentialGeneration,
        access: AccessMode,
        rights_at_open: u32,
        entry: Attributes,
        add_ref: bool,
    },
    OpenDirectory {
        node: NodeId,
        context: ContextId,
        generation: CredentialGeneration,
        rights_at_open: u32,
    },
    CommitCookies {
        handle_nonce: u128,
        issued: Vec<(Cookie, u64, usize)>,
    },
}

/// What a prepared request will complete with if its fence check passes.
#[derive(Debug)]
#[expect(
    clippy::large_enum_variant,
    reason = "rule 17: the scripted request table keeps prepared replies inline without an extra allocation"
)]
pub(super) enum PreparedOutcome {
    Reply { reply: Reply, effect: ClaimEffect },
    MintOnClaim(ClaimEffect),
    Error(VfsError),
}

/// One open entry in a binding's request table (5.8, point 1), carrying
/// its fence ticket and prepared outcome until submission, cancel or
/// teardown claims it.
pub(super) struct OpenRequest {
    pub(super) cancel: WatchRef,
    pub(super) ignored_extensions: IgnoredExtensions,
    pub(super) auth: TicketAuth,
    /// Nodes in the reply's lock set (5.9, point 1) and their break
    /// counters recorded when the reply was prepared.
    pub(super) lock_set: Vec<(NodeId, u64)>,
    /// For `open` (parent when by name, node when by node) and
    /// `open_directory`: the node the binding must still hold a reference
    /// to at claim (5.4, point 6).
    pub(super) require_held: Option<NodeId>,
    /// For `open` by node: refuse if the file is marked unlinked while
    /// open at claim (5.4, point 6).
    pub(super) refuse_unlinked: Option<NodeId>,
    /// Caller effective rights to recheck at submission.
    pub(super) caller_right_checks: Vec<(NodeId, u32)>,
    pub(super) outcome: PreparedOutcome,
}

impl OpenRequest {
    pub(super) fn new(
        auth: TicketAuth,
        cancel: WatchRef,
        ignored_extensions: IgnoredExtensions,
        lock_set: Vec<(NodeId, u64)>,
        caller_right_checks: Vec<(NodeId, u32)>,
        outcome: PreparedOutcome,
    ) -> Self {
        Self {
            auth,
            cancel,
            ignored_extensions,
            lock_set,
            require_held: None,
            refuse_unlinked: None,
            caller_right_checks,
            outcome,
        }
    }
}

impl fmt::Debug for OpenRequest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("OpenRequest")
            .field("auth", &self.auth)
            .field("lock_set", &self.lock_set)
            .field("outcome", &self.outcome)
            .finish_non_exhaustive()
    }
}

/// Per-binding operation state beside the invalidation stream.
#[derive(Debug)]
pub(super) struct BindingState {
    root: Option<NodeId>,
    looked_up: BTreeSet<(NodeId, ContextId, CredentialGeneration)>,
    open: BTreeMap<RequestId, OpenRequest>,
    pub(super) holding: bool,
    busy_refusals: u64,
    completions: VecDeque<(RequestId, Completion)>,
}

impl BindingState {
    pub(super) const fn new() -> Self {
        Self {
            root: None,
            looked_up: BTreeSet::new(),
            open: BTreeMap::new(),
            holding: false,
            busy_refusals: 0,
            completions: VecDeque::new(),
        }
    }

    pub(super) fn set_root(&mut self, node: NodeId) {
        self.root = Some(node);
    }

    pub(super) fn is_root(&self, node: NodeId) -> bool {
        self.root == Some(node)
    }

    pub(super) fn forget_lookup(&mut self, node: NodeId) {
        self.looked_up.retain(|(held, _, _)| *held != node);
    }

    pub(super) fn record_lookup(
        &mut self,
        node: NodeId,
        context: ContextId,
        generation: CredentialGeneration,
    ) {
        self.looked_up.insert((node, context, generation));
    }

    pub(super) fn has_lookup(
        &self,
        node: NodeId,
        context: ContextId,
        generation: CredentialGeneration,
    ) -> bool {
        self.looked_up.contains(&(node, context, generation))
    }

    pub(super) fn has_open(&self, request: RequestId) -> bool {
        self.open.contains_key(&request)
    }

    pub(super) fn open_count(&self) -> usize {
        self.open.len()
    }

    pub(super) fn insert_open(&mut self, request: RequestId, entry: OpenRequest) {
        self.open.insert(request, entry);
    }

    pub(super) fn remove_open(&mut self, request: RequestId) -> Option<OpenRequest> {
        self.open.remove(&request)
    }

    pub(super) fn open_ids(&self) -> Vec<RequestId> {
        self.open.keys().copied().collect()
    }

    pub(super) fn push_completion(&mut self, request: RequestId, completion: Completion) {
        self.completions.push_back((request, completion));
    }

    pub(super) fn next_completion(&mut self) -> Option<(RequestId, Completion)> {
        self.completions.pop_front()
    }

    pub(super) fn cancel(&mut self, request: RequestId) {
        let Some(entry) = self.open.remove(&request) else {
            return;
        };
        self.push_completion(
            request,
            Completion {
                outcome: Err(VfsError::Interrupted),
                ignored_extensions: entry.ignored_extensions,
            },
        );
    }

    pub(super) fn teardown(&mut self) {
        while let Some(&request) = self.open.keys().next() {
            self.cancel(request);
        }
        self.looked_up.clear();
        self.root = None;
        self.holding = false;
    }

    pub(super) fn record_busy(&mut self) {
        self.busy_refusals = self.busy_refusals.saturating_add(1);
    }

    pub(super) const fn busy_refusals(&self) -> u64 {
        self.busy_refusals
    }
}
