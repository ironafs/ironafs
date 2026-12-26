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

use ironafs_vfs::{
    AccessMode, Attestation, BindingId, CallerCap, ContextId, Cookie, CredentialGeneration,
    HandleCap, HandleId, Mint, NodeId, VfsError,
};

use crate::SplitMix64;

use super::tree::DEFAULT_ACCESS_BITS;

#[cfg(test)]
mod tests;

/// Which kind of open created a handle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum HandleKind {
    /// Opened through `ScriptedCore::open_handle`.
    Any,
    /// Opened through `Core::open`.
    File,
    /// Opened through `Core::open_directory`.
    Directory,
}

/// Authority fields recorded when minting a new handle (C13, point 1).
#[derive(Clone, Copy, Debug)]
pub(super) struct HandleSpec {
    pub(super) binding: BindingId,
    pub(super) context: ContextId,
    pub(super) generation: CredentialGeneration,
    pub(super) node: NodeId,
    pub(super) kind: HandleKind,
    pub(super) access: AccessMode,
    pub(super) rights_at_open: u32,
}

/// The recorded authority returned after a handle capability check.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct CheckedHandle {
    pub(super) handle: HandleId,
    pub(super) nonce: u128,
    pub(super) context: ContextId,
    pub(super) generation: CredentialGeneration,
    pub(super) node: NodeId,
    pub(super) kind: HandleKind,
    pub(super) access: AccessMode,
    pub(super) rights_at_open: u32,
}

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
    kind: HandleKind,
    access: AccessMode,
    rights_at_open: u32,
    /// Listing cookies issued for this handle: `cookie -> (dir_version, next_index)`.
    cookies: BTreeMap<Cookie, (u64, usize)>,
    live: bool,
}

#[derive(Debug)]
pub(super) struct Ledger {
    mint: Mint,
    nonces: SplitMix64,
    /// Layer faults, one count per binding whatever the kind (contract
    /// specification, 7, point 3).
    faults: BTreeMap<BindingId, u64>,
    next_binding: u64,
    next_handle: u64,
    next_cookie: u64,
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
            faults: BTreeMap::new(),
            next_binding: 0,
            next_handle: 0,
            next_cookie: 0,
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

    /// The binding dies: its caller and handle records are removed so they
    /// act no more and leave nothing held (C14, point 3). Its fault count
    /// is kept.
    pub(super) fn detach(&mut self, binding: BindingId) {
        self.bindings.remove(&binding);
        self.callers.retain(|_, record| record.binding != binding);
        self.handles.retain(|_, record| record.binding != binding);
    }

    /// How many handle records `binding` currently holds in the ledger.
    pub(super) fn open_handles(&self, binding: BindingId) -> usize {
        self.handles
            .values()
            .filter(|record| record.binding == binding)
            .count()
    }

    pub(super) fn attached(&self, binding: BindingId) -> bool {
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
        &mut self,
        binding: BindingId,
        cap: &CallerCap,
    ) -> Result<ContextId, VfsError> {
        self.check_caller_full(binding, cap)
            .map(|(context, _)| context)
    }

    pub(super) fn check_caller_full(
        &mut self,
        binding: BindingId,
        cap: &CallerCap,
    ) -> Result<(ContextId, CredentialGeneration), VfsError> {
        if !self.attached(binding) {
            return Err(VfsError::Stale);
        }
        let Some(record) = self.callers.get(&cap.nonce()) else {
            return Err(VfsError::Stale);
        };
        let (rec_binding, context, generation) =
            (record.binding, record.context, record.generation);
        if rec_binding != binding {
            self.fault(binding);
            return Err(VfsError::Stale);
        }
        if cap.binding() != binding || generation != self.generation(context) {
            return Err(VfsError::Stale);
        }
        Ok((context, generation))
    }

    pub(super) fn caller_still_live(
        &self,
        binding: BindingId,
        nonce: u128,
        context: ContextId,
        generation: CredentialGeneration,
    ) -> bool {
        self.attached(binding)
            && self.callers.get(&nonce).is_some_and(|record| {
                record.binding == binding
                    && record.context == context
                    && record.generation == generation
                    && self.generation(context) == generation
            })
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
        let (context, generation) = self.check_caller_full(binding, caller)?;
        Ok(self.mint_handle(HandleSpec {
            binding,
            context,
            generation,
            node,
            kind: HandleKind::Any,
            access: AccessMode::Read,
            rights_at_open: DEFAULT_ACCESS_BITS,
        }))
    }

    pub(super) fn mint_handle(&mut self, spec: HandleSpec) -> HandleCap {
        self.next_handle = self.next_handle.wrapping_add(1);
        let handle = HandleId(self.next_handle);
        let nonce = self.fresh_nonce();
        self.handles.insert(
            nonce,
            HandleRecord {
                binding: spec.binding,
                handle,
                context: spec.context,
                generation: spec.generation,
                node: spec.node,
                kind: spec.kind,
                access: spec.access,
                rights_at_open: spec.rights_at_open,
                cookies: BTreeMap::new(),
                live: true,
            },
        );
        self.mint.handle(spec.binding, handle, nonce)
    }

    pub(super) fn check_handle(
        &mut self,
        binding: BindingId,
        cap: &HandleCap,
    ) -> Result<NodeId, VfsError> {
        self.check_handle_info(binding, cap).map(|info| info.node)
    }

    pub(super) fn check_handle_info(
        &mut self,
        binding: BindingId,
        cap: &HandleCap,
    ) -> Result<CheckedHandle, VfsError> {
        if !self.attached(binding) {
            return Err(VfsError::Stale);
        }
        let Some(record) = self.handles.get(&cap.nonce()) else {
            return Err(VfsError::Stale);
        };
        let (rec_binding, handle, context, generation, node, kind, access, rights_at_open, live) = (
            record.binding,
            record.handle,
            record.context,
            record.generation,
            record.node,
            record.kind,
            record.access,
            record.rights_at_open,
            record.live,
        );
        if rec_binding != binding || handle != cap.handle() {
            self.fault(binding);
            return Err(VfsError::Stale);
        }
        if cap.binding() != binding || !live || generation != self.generation(context) {
            return Err(VfsError::Stale);
        }
        Ok(CheckedHandle {
            handle,
            nonce: cap.nonce(),
            context,
            generation,
            node,
            kind,
            access,
            rights_at_open,
        })
    }

    pub(super) fn handle_still_live(
        &self,
        binding: BindingId,
        nonce: u128,
        handle: HandleId,
        context: ContextId,
        generation: CredentialGeneration,
    ) -> bool {
        self.attached(binding)
            && self.handles.get(&nonce).is_some_and(|record| {
                record.binding == binding
                    && record.handle == handle
                    && record.context == context
                    && record.generation == generation
                    && record.live
                    && self.generation(context) == generation
            })
    }

    pub(super) fn fresh_cookie(&mut self) -> Cookie {
        self.next_cookie = self.next_cookie.wrapping_add(1);
        if self.next_cookie == 0 {
            self.next_cookie = 1;
        }
        Cookie(self.next_cookie)
    }

    pub(super) fn lookup_cookie(&self, nonce: u128, cookie: Cookie) -> Option<(u64, usize)> {
        self.handles
            .get(&nonce)
            .and_then(|record| record.cookies.get(&cookie).copied())
    }

    pub(super) fn commit_cookies(&mut self, nonce: u128, issued: &[(Cookie, u64, usize)]) {
        let Some(record) = self.handles.get_mut(&nonce) else {
            return;
        };
        for &(cookie, version, index) in issued {
            record.cookies.insert(cookie, (version, index));
        }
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
        self.faults.get(&binding).copied().unwrap_or(0)
    }

    /// Counts a layer fault against `binding`, if it is attached.
    pub(super) fn fault(&mut self, binding: BindingId) {
        if !self.attached(binding) {
            return;
        }
        let count = self.faults.entry(binding).or_insert(0);
        *count = count.saturating_add(1);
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
