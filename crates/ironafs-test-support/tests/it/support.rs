// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the scripted core's tests share: a caller, a node, an effect, and the calls a
//! layer makes on its invalidation stream.

use ironafs_test_support::ScriptedCore;
use ironafs_vfs::{
    Ack, Attestation, BindingId, Effects, Event, Invalidation, NodeId, Overflow, Revision,
};

pub(crate) const ALICE: Attestation = Attestation::FuseUid { uid: 1000 };
pub(crate) const FILE: NodeId = NodeId(10);

pub(crate) const DATA: Effects = Effects {
    data: true,
    ..Effects::NONE
};

#[track_caller]
pub(crate) fn node_event(core: &mut ScriptedCore, binding: BindingId) -> Invalidation {
    match core.next_event(binding) {
        Some(Event::Node(invalidation)) => invalidation,
        other => panic!("expected a node event, got {other:?}"),
    }
}

#[track_caller]
pub(crate) fn overflow_event(core: &mut ScriptedCore, binding: BindingId) -> Overflow {
    match core.next_event(binding) {
        Some(Event::Overflow(overflow)) => overflow,
        other => panic!("expected an overflow, got {other:?}"),
    }
}

pub(crate) fn ack_node(
    core: &mut ScriptedCore,
    binding: BindingId,
    node: NodeId,
    revision: Revision,
) {
    core.ack(binding, Ack::Node { node, revision });
}

pub(crate) fn ack_overflow(core: &mut ScriptedCore, binding: BindingId, revision: Revision) {
    core.ack(binding, Ack::Overflow { revision });
}
