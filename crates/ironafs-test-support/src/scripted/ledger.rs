// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The scripted core's capability table (ADR 0004, C8 and C13): what it
//! minted, for which binding, context and generation, and which handles
//! are still live.
//!
//! Every capability a test hands back is looked up in this table, and what
//! the table recorded decides, so a capability minted for another binding,
//! made by another [`Mint`], or of a retired generation is refused (C8,
//! point 2; C14, point 3). Every refusal is `Stale`, which tells the layer
//! to attest the caller again and names no other binding; one recorded
//! for another binding (contract specification, 5.3, point 3) or for
//! another handle id is also counted as a layer fault. Nonces come from a
//! seeded [`SplitMix64`], so a run is replayed from its seed.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Mutex, MutexGuard, PoisonError};

use ironafs_vfs::{
    Attestation, BindingId, CallerCap, ContextId, CredentialGeneration, HandleCap, HandleId, Mint,
    NodeId, VfsError,
};

use crate::SplitMix64;

/// What the core recorded for one caller capability, by its nonce.
#[derive(Debug)]
struct CallerRecord {
    binding: BindingId,
    context: ContextId,
    generation: CredentialGeneration,
}

/// What the core recorded for one open handle, by its capability's nonce
/// (C13, point 1).
#[derive(Debug)]
struct HandleRecord {
    binding: BindingId,
    handle: HandleId,
    context: ContextId,
    generation: CredentialGeneration,
    node: NodeId,
    live: bool,
}

#[derive(Debug)]
pub(super) struct Ledger {
    mint: Mint,
    nonces: SplitMix64,
    /// Layer faults, one count per binding whatever the kind (contract
    /// specification, 7, point 3). Behind a lock because a check counts
    /// one and takes the table by shared reference.
    faults: Mutex<BTreeMap<BindingId, u64>>,
    next_binding: u64,
    next_handle: u64,
    /// The last number tried for the id of a context the core creates.
    created_contexts: u64,
    bindings: BTreeSet<BindingId>,
    /// The scripted context of each attestation.
    attested: BTreeMap<AttestationKey, ContextId>,
    /// Every context id a test named or the core created.
    contexts: BTreeSet<ContextId>,
    /// Each context's current generation; absent means the first.
    generations: BTreeMap<ContextId, CredentialGeneration>,
    callers: BTreeMap<u128, CallerRecord>,
    handles: BTreeMap<u128, HandleRecord>,
}

/// An attestation as an ordered key ([`Attestation`] is not `Ord`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum AttestationKey {
    Fuse(u32),
    Fskit(u32),
    Smb(u64),
}

impl From<Attestation> for AttestationKey {
    fn from(attestation: Attestation) -> Self {
        match attestation {
            Attestation::FuseUid { uid } => Self::Fuse(uid),
            Attestation::FskitUid { uid } => Self::Fskit(uid),
            Attestation::SmbSession { session } => Self::Smb(session),
        }
    }
}

const FIRST_GENERATION: CredentialGeneration = CredentialGeneration(1);

/// The ids of contexts the core creates count up from here, clear of the
/// small ids tests script.
const FIRST_CREATED_CONTEXT: u64 = 1 << 63;

impl Ledger {
    pub(super) fn new(seed: u64) -> Self {
        Self {
            mint: Mint::new(),
            nonces: SplitMix64::new(seed),
            faults: Mutex::new(BTreeMap::new()),
            next_binding: 0,
            next_handle: 0,
            created_contexts: 0,
            bindings: BTreeSet::new(),
            attested: BTreeMap::new(),
            contexts: BTreeSet::new(),
            generations: BTreeMap::new(),
            callers: BTreeMap::new(),
            handles: BTreeMap::new(),
        }
    }

    pub(super) fn attach(&mut self) -> BindingId {
        self.next_binding = self.next_binding.wrapping_add(1);
        let binding = BindingId(self.next_binding);
        self.bindings.insert(binding);
        binding
    }

    /// The binding dies: its callers and handles act no more (C14,
    /// point 3), since every check asks first whether the binding is
    /// attached and no binding id is given twice.
    pub(super) fn detach(&mut self, binding: BindingId) {
        self.bindings.remove(&binding);
    }

    fn attached(&self, binding: BindingId) -> bool {
        self.bindings.contains(&binding)
    }

    pub(super) fn script_context(&mut self, attestation: Attestation, context: ContextId) {
        self.contexts.insert(context);
        self.attested.insert(attestation.into(), context);
    }

    pub(super) fn mint_caller(
        &mut self,
        binding: BindingId,
        attestation: Attestation,
    ) -> Result<CallerCap, VfsError> {
        if !self.attached(binding) {
            return Err(VfsError::Stale);
        }
        let key = AttestationKey::from(attestation);
        let context = match (self.attested.get(&key).copied(), attestation) {
            (Some(context), _) => context,
            // A uid on a shared binding is always accepted: the core finds
            // or creates its context (contract specification, 5.3,
            // point 1). Every binding here is shared.
            (None, Attestation::FuseUid { .. } | Attestation::FskitUid { .. }) => {
                let context = self.create_context();
                self.attested.insert(key, context);
                context
            }
            // An SMB session the core did not authenticate mints nothing:
            // `Access`, and a layer fault.
            (None, Attestation::SmbSession { .. }) => {
                self.fault(binding);
                return Err(VfsError::Access);
            }
        };
        let generation = self.generation(context);
        let nonce = self.fresh_nonce();
        self.callers.insert(
            nonce,
            CallerRecord {
                binding,
                context,
                generation,
            },
        );
        Ok(self.mint.caller(binding, context, generation, nonce))
    }

    pub(super) fn check_caller(
        &self,
        binding: BindingId,
        cap: &CallerCap,
    ) -> Result<ContextId, VfsError> {
        if !self.attached(binding) {
            return Err(VfsError::Stale);
        }
        let record = self.callers.get(&cap.nonce()).ok_or(VfsError::Stale)?;
        if record.binding != binding {
            self.fault(binding);
            return Err(VfsError::Stale);
        }
        if cap.binding() != binding || record.generation != self.generation(record.context) {
            return Err(VfsError::Stale);
        }
        Ok(record.context)
    }

    /// The context's credentials changed (C14, points 1 and 3): every
    /// capability and handle of its current generation stops acting.
    pub(super) fn retire_generation(&mut self, context: ContextId) {
        self.contexts.insert(context);
        let next = CredentialGeneration(self.generation(context).0.wrapping_add(1));
        self.generations.insert(context, next);
    }

    pub(super) fn open_handle(
        &mut self,
        binding: BindingId,
        caller: &CallerCap,
        node: NodeId,
    ) -> Result<HandleCap, VfsError> {
        let context = self.check_caller(binding, caller)?;
        self.next_handle = self.next_handle.wrapping_add(1);
        let handle = HandleId(self.next_handle);
        let nonce = self.fresh_nonce();
        self.handles.insert(
            nonce,
            HandleRecord {
                binding,
                handle,
                context,
                generation: self.generation(context),
                node,
                live: true,
            },
        );
        Ok(self.mint.handle(binding, handle, nonce))
    }

    pub(super) fn check_handle(
        &self,
        binding: BindingId,
        cap: &HandleCap,
    ) -> Result<NodeId, VfsError> {
        if !self.attached(binding) {
            return Err(VfsError::Stale);
        }
        let record = self.handles.get(&cap.nonce()).ok_or(VfsError::Stale)?;
        if record.binding != binding || record.handle != cap.handle() {
            self.fault(binding);
            return Err(VfsError::Stale);
        }
        if cap.binding() != binding
            || !record.live
            || record.generation != self.generation(record.context)
        {
            return Err(VfsError::Stale);
        }
        Ok(record.node)
    }

    pub(super) fn revoke_handle(&mut self, handle: HandleId) {
        for record in self.handles.values_mut() {
            if record.handle == handle {
                record.live = false;
            }
        }
    }

    /// Revokes every handle on `node`, in every binding and context.
    pub(super) fn revoke_node(&mut self, node: NodeId) {
        for record in self.handles.values_mut() {
            if record.node == node {
                record.live = false;
            }
        }
    }

    /// Ends the handle if `cap` is the one recorded for it on `binding`,
    /// live or not: releasing a revoked handle, or one of a retired
    /// generation or a detached binding, is ordinary. Release never fails
    /// (C9, point 4), so any other capability releases nothing and is
    /// counted as a layer fault (contract specification, 5.6, point 2).
    #[expect(
        clippy::needless_pass_by_value,
        reason = "release takes the capability, so the layer keeps no copy (C7, point 4)"
    )]
    pub(super) fn release(&mut self, binding: BindingId, cap: HandleCap) {
        let recorded = self.handles.get(&cap.nonce()).is_some_and(|record| {
            record.binding == binding && cap.binding() == binding && record.handle == cap.handle()
        });
        if recorded {
            self.handles.remove(&cap.nonce());
        } else {
            self.fault(binding);
        }
    }

    /// How many layer faults were counted against `binding`.
    pub(super) fn faults(&self, binding: BindingId) -> u64 {
        self.counts().get(&binding).copied().unwrap_or(0)
    }

    /// Counts a layer fault against `binding`, if it is attached.
    pub(super) fn fault(&self, binding: BindingId) {
        if !self.attached(binding) {
            return;
        }
        let mut counts = self.counts();
        let count = counts.entry(binding).or_insert(0);
        *count = count.saturating_add(1);
    }

    fn counts(&self) -> MutexGuard<'_, BTreeMap<BindingId, u64>> {
        self.faults.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn generation(&self, context: ContextId) -> CredentialGeneration {
        self.generations
            .get(&context)
            .copied()
            .unwrap_or(FIRST_GENERATION)
    }

    /// A context for a uid no test scripted, with an id no test has named.
    fn create_context(&mut self) -> ContextId {
        loop {
            self.created_contexts = self.created_contexts.wrapping_add(1);
            let context = ContextId(FIRST_CREATED_CONTEXT.wrapping_add(self.created_contexts));
            if self.contexts.insert(context) {
                return context;
            }
        }
    }

    /// A nonce no capability in the table holds.
    fn fresh_nonce(&mut self) -> u128 {
        loop {
            let high = u128::from(self.nonces.next_u64());
            let nonce = (high << 64) | u128::from(self.nonces.next_u64());
            if !self.callers.contains_key(&nonce) && !self.handles.contains_key(&nonce) {
                return nonce;
            }
        }
    }
}
