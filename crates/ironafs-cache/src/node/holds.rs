// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! What keeps a node in the table besides the nodes below it, and the
//! presentations that lead from a volume's root to the nodes that show it
//! (namespace specification, 5.6.1, point 8, and 5.6.2, point 6).
//!
//! - **A binding holds a node** by the references its replies gave the
//!   layer, by the layer's pins, and by the handles it opened through the
//!   node. The three are counted apart and end apart; the binding lets go of
//!   the node when all are gone.
//! - **A request at work** holds the records it reads, for no binding. The
//!   hold is counted for the payer the request works for.
//! - **A presentation** says that a reply to a binding showed a volume's
//!   root through a mount-point or entry node. It is used to send
//!   invalidations and proves nothing. It ends when the binding lets go of
//!   the node. Ending it any sooner is not offered here, so a change of a
//!   root may reach a node that no longer shows it, never miss one that
//!   does.
//! - **Releases** need no room, and give back what they release at once. One
//!   that names more than is held releases what is held and says so: the
//!   caller counts a layer's fault (contract specification, 5.6, point 4).

use alloc::vec::Vec;

use ironafs_vfs::{BindingId, NodeId};

use crate::{CellIndex, FileId, VolumeId};

use super::{
    DYNAMIC_ROOT, HOLD_BYTES, NodeError, NodeTable, PRESENTATION_BYTES, Payer, volume_range, within,
};

/// What one binding holds on one node: never all zero in the table.
#[derive(Clone, Copy, Debug)]
pub(super) struct Hold {
    references: u64,
    pins: u64,
    handles: u64,
    payer: Payer,
}

/// Which of a hold's counts an operation changes.
#[derive(Clone, Copy, Debug)]
enum Count {
    References,
    Pins,
    Handles,
}

impl Hold {
    const fn new(payer: Payer) -> Self {
        Self {
            references: 0,
            pins: 0,
            handles: 0,
            payer,
        }
    }

    const fn count(&mut self, count: Count) -> &mut u64 {
        match count {
            Count::References => &mut self.references,
            Count::Pins => &mut self.pins,
            Count::Handles => &mut self.handles,
        }
    }

    /// What the pins of this hold, which is on `node`, count towards the
    /// limits: one, however many there are, and nothing on the dynamic root,
    /// which stays without them.
    fn counted_pins(&self, node: NodeId) -> u64 {
        u64::from(self.pins > 0 && node != DYNAMIC_ROOT)
    }

    /// Every count at its maximum.
    #[cfg(test)]
    pub(super) const fn fill(&mut self) {
        self.references = u64::MAX;
        self.pins = u64::MAX;
        self.handles = u64::MAX;
    }

    const fn is_empty(&self) -> bool {
        self.references == 0 && self.pins == 0 && self.handles == 0
    }
}

impl NodeTable {
    /// Gives `binding` one reference on `node`: a reply named the node to
    /// the layer. The first hold of a binding on a node is charged to
    /// `payer` until the binding lets go of the node.
    ///
    /// # Errors
    ///
    /// [`NodeError::PoolNotPayer`], tested first; [`NodeError::UnknownNode`];
    /// [`NodeError::Busy`] without room, or at the count's maximum.
    pub fn reference(
        &mut self,
        binding: BindingId,
        node: NodeId,
        payer: Payer,
    ) -> Result<(), NodeError> {
        self.add(binding, node, payer, Count::References)
    }

    /// Takes `count` references of `binding` on `node` back. Returns
    /// whether the binding held the node with that many; if not, it now
    /// holds none. A count of 0 takes nothing, and is refused like any other
    /// for a node the binding does not hold.
    pub fn forget(&mut self, binding: BindingId, node: NodeId, count: u64) -> bool {
        self.subtract(binding, node, Count::References, count)
    }

    /// Records a handle that `binding` opened through `node`, charged as
    /// [`NodeTable::reference`] is.
    ///
    /// # Errors
    ///
    /// As [`NodeTable::reference`].
    pub fn open_handle(
        &mut self,
        binding: BindingId,
        node: NodeId,
        payer: Payer,
    ) -> Result<(), NodeError> {
        self.add(binding, node, payer, Count::Handles)
    }

    /// Ends one handle's hold. Returns whether there was one.
    pub fn close_handle(&mut self, binding: BindingId, node: NodeId) -> bool {
        self.subtract(binding, node, Count::Handles, 1)
    }

    /// Pins `node`, which `binding` holds. A pin makes no record and takes no
    /// bytes. The binding's first pin on the node counts for who is charged
    /// for the hold; further ones, and any on the dynamic root, count for
    /// nobody.
    ///
    /// # Errors
    ///
    /// [`NodeError::NotHeld`]; [`NodeError::Busy`] for a pin that counts, at
    /// the account's limit or the table's, or for any at the count's maximum.
    pub fn pin(&mut self, binding: BindingId, node: NodeId) -> Result<(), NodeError> {
        let hold = self
            .holds
            .get_mut(&(node, binding))
            .ok_or(NodeError::NotHeld)?;
        let mut pinned = *hold;
        pinned.pins = hold.pins.checked_add(1).ok_or(NodeError::Busy)?;
        if pinned.counted_pins(node) > hold.counted_pins(node) {
            if !within(self.pins.all, 1, self.limits.pins)
                || !(self.pins).account_has_room(hold.payer, 1, self.limits.account_pins)
            {
                return Err(NodeError::Busy);
            }
            self.pins.add(hold.payer, 1);
        }
        *hold = pinned;
        Ok(())
    }

    /// Ends one pin of `binding` on `node`. Returns whether there was one.
    pub fn unpin(&mut self, binding: BindingId, node: NodeId) -> bool {
        self.subtract(binding, node, Count::Pins, 1)
    }

    /// Whether `binding` holds `node`.
    #[must_use]
    pub fn holds(&self, binding: BindingId, node: NodeId) -> bool {
        self.holds.contains_key(&(node, binding))
    }

    /// The bindings that hold `node`, in id order: where an event for the
    /// node is sent.
    #[must_use]
    pub fn holders(&self, node: NodeId) -> Vec<BindingId> {
        self.holds
            .range((node, BindingId(0))..=(node, BindingId(u64::MAX)))
            .map(|(&(_, binding), _)| binding)
            .collect()
    }

    /// Ends everything `binding` holds: it is gone.
    pub fn release_binding(&mut self, binding: BindingId) {
        let nodes: Vec<NodeId> = self
            .held
            .range((binding, NodeId(0))..=(binding, NodeId(u64::MAX)))
            .map(|&(_, node)| node)
            .collect();
        for node in nodes {
            self.let_go(binding, node);
        }
    }

    /// Holds `node` for a request at work for `payer`.
    ///
    /// # Errors
    ///
    /// [`NodeError::PoolNotPayer`], tested first; [`NodeError::UnknownNode`];
    /// [`NodeError::Busy`] at the account's limit on such holds or the
    /// table's, or at the count's maximum.
    pub fn begin_work(&mut self, node: NodeId, payer: Payer) -> Result<(), NodeError> {
        Self::check_payer(Some(node), payer)?;
        if !self.records.contains_key(&node) {
            return Err(NodeError::UnknownNode);
        }
        if !within(self.work.all, 1, self.limits.work)
            || !(self.work).account_has_room(payer, 1, self.limits.account_work)
            || !self.count_work(node, 1)
        {
            return Err(NodeError::Busy);
        }
        // At most the record's own count, which has just been raised.
        let own = self.workers.entry((node, payer)).or_insert(0);
        *own = own.saturating_add(1);
        self.work.add(payer, 1);
        Ok(())
    }

    /// Ends one hold of a request at work for `payer`. Returns whether there
    /// was one.
    pub fn end_work(&mut self, node: NodeId, payer: Payer) -> bool {
        let Some(own) = self.workers.get_mut(&(node, payer)) else {
            return false;
        };
        *own = own.saturating_sub(1);
        if *own == 0 {
            self.workers.remove(&(node, payer));
        }
        self.work.take(payer, 1);
        self.count_work(node, -1)
    }

    /// Records that a reply to `binding` showed the volume root `root`
    /// through `node`, once for the three, charged to `payer` until it ends.
    ///
    /// # Errors
    ///
    /// [`NodeError::PoolNotPayer`], tested first; [`NodeError::UnknownNode`];
    /// [`NodeError::NotAnAnchor`], [`NodeError::VersionAbsent`] or [`NodeError::CellMismatch`] if no
    /// such root can be behind the node; what
    /// [`NodeTable::check_crossing`] refuses; [`NodeError::NotHeld`];
    /// [`NodeError::Busy`] without room.
    pub fn present(
        &mut self,
        binding: BindingId,
        node: NodeId,
        root: FileId,
        payer: Payer,
    ) -> Result<(), NodeError> {
        Self::check_payer(Some(node), payer)?;
        let through = self.key(node).ok_or(NodeError::UnknownNode)?;
        Self::check_root(through, &root)?;
        self.check_crossing(node)?;
        if !self.holds(binding, node) {
            return Err(NodeError::NotHeld);
        }
        if self.presentations.contains_key(&(node, binding, root)) {
            return Ok(());
        }
        self.make_room(payer, PRESENTATION_BYTES, None)?;
        self.charge(payer, PRESENTATION_BYTES);
        self.presentations.insert((node, binding, root), payer);
        self.shown.insert((root, node, binding));
        Ok(())
    }

    /// Every node that shows the volume root `root`, with the binding it
    /// shows it in, in node id order.
    #[must_use]
    pub fn showing(&self, root: &FileId) -> Vec<(NodeId, BindingId)> {
        self.shown_between(*root, *root)
    }

    /// The same for every root in `volume` of `cell`: each node and binding
    /// once, however many of the roots the node shows in it.
    #[must_use]
    pub fn volume_showing(&self, cell: CellIndex, volume: VolumeId) -> Vec<(NodeId, BindingId)> {
        let (first, last) = volume_range(cell, volume);
        let mut shown = self.shown_between(first, last);
        shown.sort_unstable();
        shown.dedup();
        shown
    }

    fn shown_between(&self, first: FileId, last: FileId) -> Vec<(NodeId, BindingId)> {
        self.shown
            .range((first, NodeId(0), BindingId(0))..=(last, NodeId(u64::MAX), BindingId(u64::MAX)))
            .map(|&(_, node, binding)| (node, binding))
            .collect()
    }

    /// Adds one to a count of `binding` on `node`.
    fn add(
        &mut self,
        binding: BindingId,
        node: NodeId,
        payer: Payer,
        count: Count,
    ) -> Result<(), NodeError> {
        Self::check_payer(Some(node), payer)?;
        if let Some(hold) = self.holds.get_mut(&(node, binding)) {
            let value = hold.count(count);
            *value = value.checked_add(1).ok_or(NodeError::Busy)?;
            return Ok(());
        }
        let record = self.records.get(&node).ok_or(NodeError::UnknownNode)?;
        let bindings = record.bindings.checked_add(1).ok_or(NodeError::Busy)?;
        self.make_room(payer, HOLD_BYTES, Some(node))?;
        if let Some(record) = self.records.get_mut(&node) {
            record.bindings = bindings;
        }
        self.charge(payer, HOLD_BYTES);
        let mut hold = Hold::new(payer);
        *hold.count(count) = 1;
        self.holds.insert((node, binding), hold);
        self.held.insert((binding, node));
        self.settle(node);
        Ok(())
    }

    /// Takes `by` from a count of `binding` on `node`, or all of it if it is
    /// less, and returns whether it was not.
    fn subtract(&mut self, binding: BindingId, node: NodeId, count: Count, by: u64) -> bool {
        let Some(hold) = self.holds.get_mut(&(node, binding)) else {
            return false;
        };
        let counted = hold.counted_pins(node);
        let value = hold.count(count);
        let before = *value;
        *value = before.saturating_sub(by);
        let ended = counted.saturating_sub(hold.counted_pins(node));
        self.pins.take(hold.payer, ended);
        if hold.is_empty() {
            self.let_go(binding, node);
        }
        by <= before
    }

    /// Ends what `binding` holds on `node`, and what the node shows in it.
    fn let_go(&mut self, binding: BindingId, node: NodeId) {
        let Some(hold) = self.holds.remove(&(node, binding)) else {
            return;
        };
        self.held.remove(&(binding, node));
        self.pins.take(hold.payer, hold.counted_pins(node));
        self.discharge(hold.payer, HOLD_BYTES);
        let shown: Vec<(FileId, Payer)> = self
            .presentations
            .range((node, binding, FileId::default())..)
            .take_while(|&(&(of, by, _), _)| (of, by) == (node, binding))
            .map(|(&(_, _, root), &payer)| (root, payer))
            .collect();
        for (root, payer) in shown {
            self.presentations.remove(&(node, binding, root));
            self.shown.remove(&(root, node, binding));
            self.discharge(payer, PRESENTATION_BYTES);
        }
        if let Some(record) = self.records.get_mut(&node) {
            record.bindings = record.bindings.saturating_sub(1);
        }
        self.settle(node);
    }
}
