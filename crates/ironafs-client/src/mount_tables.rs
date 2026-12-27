// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The live state of one read-only mount in its serving process.

use ironafs_proto::FileId;
use ironafs_vfs::{
    Attestation, BindingId, CallerCap, ContextId, CredentialGeneration, HandleCap, Mint, NodeId,
    VfsError,
};

pub(crate) mod handles;
mod listing;
mod nodes;

#[cfg(test)]
mod tests;

use handles::{HandleKind, HandleUpdate, Handles, LocationEvidence, PresentedHandle};
use listing::PageUpdate;
use nodes::{LookupUpdate, Nodes};

/// The one effect that can be published when the driver settles a reply.
enum ReservedStep {
    Lookup(LookupUpdate),
    Open(HandleUpdate),
    Page { nonce: u128, update: PageUpdate },
}

fn check_slot(reserved: Option<&ReservedStep>) -> Result<(), VfsError> {
    if reserved.is_some() {
        return Err(VfsError::Busy);
    }
    Ok(())
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Authority {
    binding: BindingId,
    context: ContextId,
    generation: CredentialGeneration,
}

impl Authority {
    fn of_caller(cap: &CallerCap) -> Self {
        Self {
            binding: cap.binding(),
            context: cap.context(),
            generation: cap.generation(),
        }
    }
}

/// State for one binding, volume and anonymous credential generation.
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "rule 6: the mount runner owns these tables")
)]
pub(crate) struct MountTables {
    authority: Authority,
    permitted_uid: u32,
    caller: Option<CallerCap>,
    reserved: Option<ReservedStep>,
    nodes: Nodes,
    handles: Handles,
    layer_faults: u64,
}

#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "rule 6: the mount runner drives the table entry points"
    )
)]
impl MountTables {
    /// Attaches the mount after the serving process has verified its root.
    pub(crate) fn attach(
        binding: BindingId,
        context: ContextId,
        generation: CredentialGeneration,
        root: FileId,
        permitted_uid: u32,
    ) -> Self {
        Self {
            authority: Authority {
                binding,
                context,
                generation,
            },
            permitted_uid,
            caller: None,
            reserved: None,
            nodes: Nodes::new(root),
            handles: Handles::new(),
            layer_faults: 0,
        }
    }

    /// The node held by the mount for its lifetime.
    pub(crate) const fn root() -> NodeId {
        nodes::ROOT
    }

    /// Count of layer faults, clamped at the counter's maximum.
    pub(crate) const fn layer_faults(&self) -> u64 {
        self.layer_faults
    }

    /// Records the current request's caller.
    ///
    /// # Errors
    ///
    /// Returns `Busy` while an effect is waiting. Otherwise, refuses
    /// attestations other than the permitted nonzero uid with `Access`
    /// and an occupied caller slot or live nonce collision with `Busy`.
    /// The runner supplies a fresh random nonce for each mint.
    pub(crate) fn attest(
        &mut self,
        mint: &Mint,
        who: Attestation,
        nonce: u128,
    ) -> Result<CallerCap, VfsError> {
        // End clears reservations. Attest also requires an empty slot.
        check_slot(self.reserved.as_ref())?;
        let Attestation::FuseUid { uid } = who else {
            return Err(VfsError::Access);
        };
        if uid == 0 || uid != self.permitted_uid {
            return Err(VfsError::Access);
        }
        if self.caller.is_some() || self.handles.has_nonce(nonce) {
            return Err(VfsError::Busy);
        }
        let authority = self.authority;
        let cap = mint.caller(
            authority.binding,
            authority.context,
            authority.generation,
            nonce,
        );
        self.caller = Some(cap.clone());
        Ok(cap)
    }

    /// Clears the caller and any unrecorded effect when the request ends.
    pub(crate) fn end_request(&mut self) {
        self.reserved = None;
        self.caller = None;
    }

    /// Checks the presented capability before the runner checks extensions.
    ///
    /// # Errors
    ///
    /// Returns `Stale` if the capability or recorded authority differs.
    pub(crate) fn check_caller(&mut self, cap: &CallerCap) -> Result<(), VfsError> {
        let record = self.caller.as_ref().ok_or(VfsError::Stale)?;
        if record.nonce() != cap.nonce() {
            return Err(VfsError::Stale);
        }
        if record.binding() != cap.binding() || record.binding() != self.authority.binding {
            count_fault(&mut self.layer_faults);
            return Err(VfsError::Stale);
        }
        let authority = Authority::of_caller(record);
        if authority != Authority::of_caller(cap) || authority != self.authority {
            return Err(VfsError::Stale);
        }
        Ok(())
    }

    /// Resolves a node under the mount's current authority.
    ///
    /// # Errors
    ///
    /// Returns `Stale` for an absent node or an earlier lookup under other authority.
    pub(crate) fn node(&self, node: NodeId) -> Result<FileId, VfsError> {
        self.nodes.resolve(node, self.authority)
    }

    /// Reserves a lookup reference and returns the node id for the reply.
    ///
    /// # Errors
    ///
    /// Returns `CrossDevice` for another volume, `Stale` for a conflicting
    /// lookup authority, or `Busy` if an effect is waiting or no room, count
    /// or new id is available.
    pub(crate) fn prepare_lookup(&mut self, file: FileId) -> Result<NodeId, VfsError> {
        check_slot(self.reserved.as_ref())?;
        let update = self.nodes.prepare(file, self.authority)?;
        let node = update.node;
        self.reserved = Some(ReservedStep::Lookup(update));
        Ok(node)
    }

    /// Publishes the waiting effect for an accepted reply, or drops it.
    /// `Some(n)` reports the number of entries in an accepted reply.
    /// `None` means the reply was not accepted.
    ///
    /// # Errors
    ///
    /// Returns `Protocol` and discards the effect if the driver reports more
    /// entries than offered. Only a page can offer entries.
    pub(crate) fn settle(&mut self, delivered: Option<usize>) -> Result<(), VfsError> {
        let offered = match &self.reserved {
            Some(ReservedStep::Page { update, .. }) => update.offered,
            _ => 0,
        };
        if delivered.is_some_and(|count| count > offered) {
            self.reserved = None;
            return Err(VfsError::Protocol);
        }
        match (self.reserved.take(), delivered) {
            (Some(ReservedStep::Lookup(update)), Some(_)) => {
                self.nodes.record(&update, self.authority);
            }
            (Some(ReservedStep::Open(update)), Some(_)) => self.handles.record(update),
            (Some(ReservedStep::Page { nonce, update }), Some(count)) => {
                self.handles.record_page(nonce, update, count);
            }
            _ => {}
        }
        Ok(())
    }

    /// Drops the pending effect and the supplied references, and counts excess.
    pub(crate) fn forget(&mut self, node: NodeId, count: u64) {
        self.reserved = None;
        if self.nodes.forget(node, count) {
            count_fault(&mut self.layer_faults);
        }
    }

    /// Checks for handle room before the runner starts an open's calls.
    ///
    /// # Errors
    ///
    /// Returns `Busy` if the table is full or the id counter is exhausted.
    pub(crate) fn check_open_room(&self) -> Result<(), VfsError> {
        self.handles.check_room().map(|_| ())
    }

    /// Reserves an open for which the runner obtained the current grant.
    ///
    /// # Errors
    ///
    /// Returns `Stale` for a missing or mismatched node or location,
    /// `Offline` for incomplete location evidence, `IsADirectory` for a
    /// file open of the root, or `Busy` if an effect is waiting or room, id
    /// or nonce is unavailable.
    pub(crate) fn prepare_handle(
        &mut self,
        mint: &Mint,
        node: NodeId,
        kind: HandleKind,
        evidence: LocationEvidence,
        nonce: u128,
    ) -> Result<HandleCap, VfsError> {
        check_slot(self.reserved.as_ref())?;
        let file = self.node(node)?;
        if node == nodes::ROOT && kind == HandleKind::File {
            return Err(VfsError::IsADirectory);
        }
        if self.caller.as_ref().is_some_and(|cap| cap.nonce() == nonce) {
            return Err(VfsError::Busy);
        }
        let (cap, update) =
            self.handles
                .prepare(mint, (node, file), kind, self.authority, evidence, nonce)?;
        self.reserved = Some(ReservedStep::Open(update));
        Ok(cap)
    }

    /// Checks a handle capability before the runner checks extensions.
    ///
    /// # Errors
    ///
    /// Returns `Stale` for an unmatched capability.
    pub(crate) fn check_handle(
        &mut self,
        cap: &HandleCap,
    ) -> Result<PresentedHandle<'_>, VfsError> {
        self.handles.present(
            cap,
            self.authority,
            &mut self.layer_faults,
            &mut self.reserved,
        )
    }

    /// Drops a matching open, even after it finished. A successful release
    /// discards any pending reply effect.
    ///
    /// # Errors
    ///
    /// Returns `Stale` if the matched capability names a different
    /// kind or node. An unmatched capability counts a fault and succeeds.
    pub(crate) fn release(
        &mut self,
        kind: HandleKind,
        node: NodeId,
        cap: &HandleCap,
    ) -> Result<(), VfsError> {
        self.handles.release(
            self.authority.binding,
            kind,
            node,
            cap,
            &mut self.layer_faults,
        )?;
        self.reserved = None;
        Ok(())
    }
}

fn count_fault(faults: &mut u64) {
    *faults = faults.saturating_add(1);
}
