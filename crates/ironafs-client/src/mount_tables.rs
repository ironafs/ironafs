// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The live state of one read-only mount in its serving process.

use ironafs_proto::FileId;
use ironafs_vfs::{
    Attestation, BindingId, CallerCap, ContextId, CredentialGeneration, HandleCap, HandleId, Mint,
    NodeId, Reply, VfsError,
};

pub(crate) mod chains;
pub(crate) mod handles;
mod listing;
pub(crate) use listing::Source as PageSource;
mod nodes;

#[cfg(test)]
mod tests;

use crate::LocationEvidence;
use chains::{ChainId, ChainUpdate, Chains, Edge, Identity};
use handles::{HandleClaim, HandleKind, HandleUpdate, Handles, Locations, PresentedHandle};
use listing::PageUpdate;
use nodes::{LookupUpdate, Nodes};

/// The one effect that can be published when the driver settles a reply.
enum ReservedStep {
    Lookup(LookupUpdate, Option<ChainUpdate>),
    Open(HandleUpdate),
    Page { nonce: u128, update: PageUpdate },
}

/// Identifies the reserved effect from the original answer through settlement.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct ReplyReservation(ReservationIdentity);

impl ReplyReservation {
    pub(crate) fn is_page(self) -> bool {
        matches!(self.0, ReservationIdentity::Page(..))
    }

    pub(crate) fn directory_open(self) -> Option<HandleId> {
        match self.0 {
            ReservationIdentity::Open(_, id, _, HandleKind::Directory, _) => Some(id),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ReservationIdentity {
    Lookup(LookupUpdate, Option<ChainId>),
    Open(NodeId, HandleId, u128, HandleKind, BindingId),
    Page(u128, PageUpdate),
}

impl ReservedStep {
    fn identity(&self) -> ReplyReservation {
        let identity = match self {
            Self::Lookup(update, edge) => {
                ReservationIdentity::Lookup(*update, edge.as_ref().map(|edge| edge.id))
            }
            Self::Open(update) => {
                let (node, id, nonce, kind, binding) = update.reply_key();
                ReservationIdentity::Open(node, id, nonce, kind, binding)
            }
            Self::Page { nonce, update } => ReservationIdentity::Page(*nonce, *update),
        };
        ReplyReservation(identity)
    }

    fn matches(&self, reply: &Reply) -> bool {
        match (self, reply) {
            (Self::Lookup(update, _), Reply::Entry(entry)) => update.node == entry.node,
            (
                Self::Open(update),
                Reply::Opened {
                    handle,
                    entry,
                    created: false,
                },
            ) => update.matches_reply(handle, Some(entry.node), HandleKind::File),
            (Self::Open(update), Reply::DirectoryOpened(handle)) => {
                update.matches_reply(handle, None, HandleKind::Directory)
            }
            (Self::Page { update, .. }, Reply::Listing(listing)) => update.matches(listing),
            _ => false,
        }
    }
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

/// State for one binding and anonymous credential generation.
pub(crate) struct MountTables {
    authority: Authority,
    permitted_uid: u32,
    caller: Option<CallerCap>,
    reserved: Option<ReservedStep>,
    nodes: Nodes,
    handles: Handles,
    chains: Chains,
    layer_faults: u64,
}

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
            chains: Chains::default(),
            layer_faults: 0,
        }
    }

    /// The node held by the mount for its lifetime.
    pub(crate) const fn root() -> NodeId {
        nodes::ROOT
    }

    /// Count of layer faults, clamped at the counter's maximum.
    #[cfg(test)]
    pub(crate) const fn layer_faults(&self) -> u64 {
        self.layer_faults
    }

    /// Records the current request's caller.
    ///
    /// # Errors
    ///
    /// Refuses attestations other than the permitted nonzero uid with
    /// `Access`. Otherwise, an effect that waits, an occupied caller slot
    /// or a live nonce collision gives `Busy`. For an eligible caller, a
    /// failure from the nonce supplier is returned before the table mints
    /// a capability.
    pub(crate) fn attest(
        &mut self,
        mint: &Mint,
        who: Attestation,
        draw: impl FnOnce() -> Result<u128, VfsError>,
    ) -> Result<CallerCap, VfsError> {
        let Attestation::FuseUid { uid } = who else {
            return Err(VfsError::Access);
        };
        if uid == 0 || uid != self.permitted_uid {
            return Err(VfsError::Access);
        }
        // The end of a request clears both slots.
        check_slot(self.reserved.as_ref())?;
        if self.caller.is_some() {
            return Err(VfsError::Busy);
        }
        let nonce = draw()?;
        if self.handles.has_nonce(nonce) {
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

    pub(crate) fn caller_matches(&self, cap: &CallerCap) -> bool {
        self.caller.as_ref().is_some_and(|record| {
            record.nonce() == cap.nonce()
                && Authority::of_caller(record) == self.authority
                && Authority::of_caller(cap) == self.authority
        })
    }

    /// Resolves a node under the mount's current authority.
    ///
    /// # Errors
    ///
    /// Returns `Stale` for an absent node or an earlier lookup under other authority.
    pub(crate) fn node(&self, node: NodeId) -> Result<FileId, VfsError> {
        self.identity(node).map(|identity| identity.file)
    }

    /// Reserves a lookup reference and returns the node id for the reply.
    ///
    /// # Errors
    ///
    /// Returns `CrossDevice` for another volume, `Stale` for a conflicting
    /// lookup authority, or `Busy` if an effect is waiting or no room, count
    /// or new id is available.
    pub(crate) fn prepare_lookup(&mut self, file: FileId) -> Result<NodeId, VfsError> {
        self.prepare_entry(ChainId::EMPTY, file, None)
    }

    pub(crate) fn check_handle_claim(
        &self,
        claim: &HandleClaim,
        finished: bool,
    ) -> Result<(), VfsError> {
        if !claim.matches(&self.handles, self.authority, finished) {
            return Err(VfsError::Stale);
        }
        Ok(())
    }

    pub(crate) fn binding_values(
        &self,
        volume: ironafs_proto::VolumeId,
    ) -> impl Iterator<Item = ironafs_cache::routes::RouteValues> {
        self.handles.binding_values(volume)
    }

    pub(crate) fn finish_volume(&mut self, volume: ironafs_proto::VolumeId) {
        self.reserved = None;
        self.handles.finish_volume(volume, &mut self.chains);
    }

    pub(crate) fn identity(&self, node: NodeId) -> Result<Identity, VfsError> {
        self.nodes.resolve(node, self.authority)
    }

    pub(crate) fn open_identity(
        &self,
        node: NodeId,
        kind: HandleKind,
    ) -> Result<Identity, VfsError> {
        let identity = self.identity(node)?;
        if node == Self::root() && kind == HandleKind::Directory {
            return Ok(identity);
        }
        let record = self.nodes.records.get(&node).ok_or(VfsError::Stale)?;
        if record.references == 0 || record.lookup != Some(self.authority) {
            return Err(VfsError::Stale);
        }
        Ok(identity)
    }

    pub(crate) fn replay(&self, chain: ChainId) -> Result<Vec<Edge>, VfsError> {
        self.chains.replay(chain)
    }

    pub(crate) fn prepare_entry(
        &mut self,
        prefix: ChainId,
        file: FileId,
        edge: Option<&Edge>,
    ) -> Result<NodeId, VfsError> {
        check_slot(self.reserved.as_ref())?;
        let edge = edge
            .map(|edge| self.chains.reserve_edge(prefix, edge))
            .transpose()?;
        let chain = edge.as_ref().map_or(prefix, |edge| edge.id);
        let update = self
            .nodes
            .prepare(Identity { file, chain }, self.authority)?;
        self.chains
            .reserve_users(chain, edge.as_ref(), update.new_user().is_some())?;
        let node = update.node;
        self.reserved = Some(ReservedStep::Lookup(update, edge));
        Ok(node)
    }

    /// Binds an original reply to the effect it offers to the driver.
    pub(crate) fn reserve_reply(
        &self,
        outcome: &Result<Reply, VfsError>,
    ) -> Result<Option<ReplyReservation>, VfsError> {
        match (self.reserved.as_ref(), outcome) {
            (Some(step), Ok(reply)) if step.matches(reply) => Ok(Some(step.identity())),
            (
                None,
                Ok(
                    Reply::Entry(_)
                    | Reply::Opened { .. }
                    | Reply::DirectoryOpened(_)
                    | Reply::Listing(_),
                ),
            )
            | (Some(_), _) => Err(VfsError::Protocol),
            (None, _) => Ok(None),
        }
    }

    pub(crate) fn reservation_matches(&self, reply: Option<ReplyReservation>) -> bool {
        self.reserved.as_ref().map(ReservedStep::identity) == reply
    }

    /// Settles only the effect of the original answer.
    pub(crate) fn settle_answer(
        &mut self,
        reply: Option<ReplyReservation>,
        entries: usize,
    ) -> Result<(), VfsError> {
        if !self.reservation_matches(reply) {
            self.reserved = None;
            return Err(VfsError::Protocol);
        }
        self.settle(Some(entries))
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
            (Some(ReservedStep::Lookup(update, edge)), Some(_)) => {
                if let Some(edge) = edge {
                    self.chains.record_edge(edge);
                }
                if let Some(chain) = update.new_user() {
                    self.chains.add_user(chain);
                }
                self.nodes.record(&update, self.authority);
            }
            (Some(ReservedStep::Open(update)), Some(_)) => {
                self.chains.add_user(update.chain());
                self.handles.record(update);
            }
            (Some(ReservedStep::Page { nonce, update }), Some(count)) => {
                self.handles.record_page(nonce, update, count);
            }
            _ => {}
        }
        Ok(())
    }

    pub(crate) fn reconcile_pins(
        &mut self,
        has_pin: impl FnMut(HandleId) -> bool,
        claim: Option<&mut HandleClaim>,
        continuation_ending: bool,
    ) {
        self.handles
            .reconcile_pins(has_pin, claim, continuation_ending);
    }

    /// Couples the checked Start reservation to the claimed pin.
    pub(crate) fn claim_page(
        &mut self,
        reservation: Option<ReplyReservation>,
        kept: bool,
    ) -> Result<Option<ReplyReservation>, VfsError> {
        if !self.reservation_matches(reservation) {
            return Err(VfsError::Stale);
        }
        if !kept {
            return Ok(reservation);
        }
        let reserved = self.reserved.as_mut().ok_or(VfsError::Protocol)?;
        let ReservedStep::Page { update, .. } = reserved else {
            return Err(VfsError::Protocol);
        };
        if !update.keep() {
            return Err(VfsError::Protocol);
        }
        Ok(Some(reserved.identity()))
    }

    /// Drops the pending effect and the supplied references, and counts excess.
    pub(crate) fn forget(&mut self, node: NodeId, count: u64) {
        self.reserved = None;
        let (excess, chain) = self.nodes.forget(node, count);
        self.chains.drop_user(chain);
        if excess {
            count_fault(&mut self.layer_faults);
        }
    }

    /// Checks for handle room before the runner starts an open's calls.
    ///
    /// # Errors
    ///
    /// Returns `Busy` if the table is full or the id counter is exhausted.
    pub(crate) fn check_open_room(&mut self) -> Result<HandleId, VfsError> {
        self.handles.check_room()
    }

    /// Reserves an open for which the runner obtained the current grant.
    ///
    /// # Errors
    ///
    /// Returns `Stale` for a missing or mismatched node or location,
    /// `Offline` for incomplete location evidence, or `Busy` if an effect
    /// is waiting or room, id
    /// or nonce is unavailable.
    #[cfg(test)]
    pub(crate) fn prepare_handle(
        &mut self,
        mint: &Mint,
        node: NodeId,
        kind: HandleKind,
        evidence: LocationEvidence,
        nonce: u128,
    ) -> Result<HandleCap, VfsError> {
        self.prepare_open(mint, node, kind, Locations::single(evidence)?, nonce)
    }

    pub(crate) fn prepare_open(
        &mut self,
        mint: &Mint,
        node: NodeId,
        kind: HandleKind,
        locations: Locations,
        nonce: u128,
    ) -> Result<HandleCap, VfsError> {
        check_slot(self.reserved.as_ref())?;
        let identity = self.identity(node)?;
        if self.caller.as_ref().is_some_and(|cap| cap.nonce() == nonce) {
            return Err(VfsError::Busy);
        }
        self.chains.reserve_users(identity.chain, None, true)?;
        let (cap, update) = self.handles.prepare(
            mint,
            (node, identity),
            kind,
            self.authority,
            locations,
            nonce,
        )?;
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
            &mut self.chains,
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
    ) -> Result<Option<HandleId>, VfsError> {
        let released = self.handles.release(
            self.authority.binding,
            kind,
            node,
            cap,
            &mut self.layer_faults,
        )?;
        self.reserved = None;
        Ok(released.map(|(chain, id)| {
            self.chains.drop_user(chain);
            id
        }))
    }
}

fn count_fault(faults: &mut u64) {
    *faults = faults.saturating_add(1);
}
