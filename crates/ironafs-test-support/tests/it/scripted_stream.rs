// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests for the scripted core's invalidation stream: events coalesce per
//! node and binding, an acknowledgement clears only the revision it
//! applied, and a binding past its byte bound overflows (ADR 0004, C17).

use ironafs_test_support::{Evidence, ScriptedCore};
use ironafs_vfs::{
    Ack, BindingId, ContextId, Effects, Entries, Event, Invalidation, Name, NodeId, Overflow,
    Revision, Rights, Scope, VfsError,
};

use crate::support::{DATA, FILE, ack_node, ack_overflow, node_event, overflow_event};

/// What a slot with no names counts toward the byte bound.
const SLOT_BYTES: usize = 64;

const DIRECTORY: NodeId = NodeId(20);

const ATTRIBUTES: Effects = Effects {
    attributes: true,
    ..Effects::NONE
};

fn entry(name: &[u8]) -> Effects {
    Effects {
        entries: Some(Entries::Name(Name::new(name).unwrap())),
        ..Effects::NONE
    }
}

fn rights(context: u64) -> Effects {
    Effects {
        rights: Some(Rights::Context(ContextId(context))),
        ..Effects::NONE
    }
}

fn holding(core: &ScriptedCore, nodes: &[NodeId]) -> BindingId {
    let binding = core.attach();
    for node in nodes {
        core.hold(binding, *node).unwrap();
    }
    binding
}

fn weak(core: &ScriptedCore, node: NodeId, effects: &Effects) {
    core.break_node(node, Evidence::Weak, Scope::Object, effects);
}

#[test]
fn break_reaches_every_binding_that_holds_the_node() {
    let core = ScriptedCore::new(1);
    let first = holding(&core, &[FILE]);
    let second = holding(&core, &[FILE]);
    let elsewhere = holding(&core, &[DIRECTORY]);
    weak(&core, FILE, &DATA);
    assert_eq!(node_event(&core, first).effects, DATA);
    assert_eq!(node_event(&core, second).effects, DATA);
    assert_eq!(core.next_event(elsewhere), None);
}

#[test]
fn events_on_one_node_coalesce_into_one_slot() {
    let core = ScriptedCore::new(1);
    let binding = holding(&core, &[FILE]);
    weak(&core, FILE, &DATA);
    core.break_node(FILE, Evidence::Weak, Scope::Volume, &ATTRIBUTES);
    let event = node_event(&core, binding);
    assert_eq!(
        event,
        Invalidation {
            node: FILE,
            scope: Scope::Volume,
            effects: Effects {
                data: true,
                attributes: true,
                entries: None,
                rights: None,
            },
            revision: Revision(2),
        }
    );
    // Delivered and not yet acknowledged: not delivered again.
    assert_eq!(core.next_event(binding), None);
}

#[test]
fn rights_and_entry_events_on_one_node_merge() {
    let core = ScriptedCore::new(1);
    let binding = holding(&core, &[DIRECTORY]);
    weak(&core, DIRECTORY, &rights(1));
    weak(&core, DIRECTORY, &entry(b"a"));
    weak(&core, DIRECTORY, &rights(2));
    weak(&core, DIRECTORY, &entry(b"b"));
    let effects = node_event(&core, binding).effects;
    assert_eq!(effects.rights, Some(Rights::All));
    assert_eq!(effects.entries, Some(Entries::All));
}

#[test]
fn ack_of_delivered_revision_clears_the_slot() {
    let core = ScriptedCore::new(1);
    let binding = holding(&core, &[FILE]);
    weak(&core, FILE, &DATA);
    let event = node_event(&core, binding);
    assert!(core.gated(binding, FILE));
    ack_node(&core, binding, FILE, event.revision);
    assert!(!core.gated(binding, FILE));
    assert_eq!(core.next_event(binding), None);
    assert_eq!(core.layer_faults(binding), 0);
}

#[test]
fn event_during_purge_stays_pending_under_higher_revision() {
    let core = ScriptedCore::new(1);
    let binding = holding(&core, &[DIRECTORY]);
    weak(&core, DIRECTORY, &rights(1));
    let applied = node_event(&core, binding);
    // The second event arrives while the layer applies the first purge.
    weak(&core, DIRECTORY, &entry(b"a"));
    ack_node(&core, binding, DIRECTORY, applied.revision);
    assert!(core.gated(binding, DIRECTORY));
    let pending = node_event(&core, binding);
    assert!(pending.revision > applied.revision);
    assert_eq!(pending.effects, entry(b"a"));
    ack_node(&core, binding, DIRECTORY, pending.revision);
    assert!(!core.gated(binding, DIRECTORY));
}

#[test]
fn ack_of_a_revision_never_issued_clears_nothing() {
    let core = ScriptedCore::new(1);
    let binding = holding(&core, &[FILE]);
    weak(&core, FILE, &DATA);
    let event = node_event(&core, binding);
    // Above the latest delivered, and an overflow never delivered (at any
    // revision, zero included): faults. Revision zero for a node that had
    // a delivery is at or below its latest: a repeat, not a fault (5.10,
    // point 6).
    ack_node(&core, binding, FILE, Revision(event.revision.0 + 1));
    assert_eq!(core.layer_faults(binding), 1);
    ack_node(&core, binding, FILE, Revision(0));
    assert_eq!(core.layer_faults(binding), 1);
    ack_overflow(&core, binding, Revision(u64::MAX));
    assert_eq!(core.layer_faults(binding), 2);
    ack_overflow(&core, binding, Revision(0));
    assert_eq!(core.layer_faults(binding), 3);
    assert!(core.gated(binding, FILE));
}

#[test]
fn ack_of_an_undelivered_revision_clears_nothing() {
    let core = ScriptedCore::new(1);
    let binding = holding(&core, &[FILE]);
    weak(&core, FILE, &DATA);
    // Issued but never delivered: the layer cannot have applied it.
    ack_node(&core, binding, FILE, Revision(1));
    assert_eq!(core.layer_faults(binding), 1);
    assert!(core.gated(binding, FILE));
    assert_eq!(node_event(&core, binding).effects, DATA);
}

#[test]
fn repeated_ack_changes_nothing() {
    let core = ScriptedCore::new(1);
    let binding = holding(&core, &[FILE]);
    weak(&core, FILE, &DATA);
    let first = node_event(&core, binding);
    weak(&core, FILE, &ATTRIBUTES);
    let ack = Ack::Node {
        node: FILE,
        revision: first.revision,
    };
    core.ack(binding, ack);
    let second = node_event(&core, binding);
    // The first acknowledgement again: a repeat, ignored and never a
    // fault; the later effect stays pending.
    core.ack(binding, ack);
    assert!(core.gated(binding, FILE));
    assert_eq!(core.layer_faults(binding), 0);
    ack_node(&core, binding, FILE, second.revision);
    assert!(!core.gated(binding, FILE));
}

#[test]
fn ack_on_another_binding_clears_nothing() {
    let core = ScriptedCore::new(1);
    let first = holding(&core, &[FILE]);
    let second = holding(&core, &[FILE]);
    weak(&core, FILE, &DATA);
    let event = node_event(&core, first);
    let _ = node_event(&core, second);
    ack_node(&core, second, FILE, event.revision);
    assert!(core.gated(first, FILE));
    assert!(!core.gated(second, FILE));
}

#[test]
fn pending_bytes_over_bound_overflow() {
    let core = ScriptedCore::with_event_bound(1, SLOT_BYTES);
    let binding = holding(&core, &[FILE, DIRECTORY]);
    weak(&core, FILE, &DATA);
    weak(&core, DIRECTORY, &DATA);
    assert_eq!(
        core.next_event(binding),
        Some(Event::Overflow(Overflow {
            revision: Revision(2),
        }))
    );
    assert!(core.gated(binding, FILE));
    assert!(core.gated(binding, DIRECTORY));
    ack_overflow(&core, binding, Revision(2));
    assert!(!core.gated(binding, FILE));
    assert!(!core.gated(binding, DIRECTORY));
    assert_eq!(core.next_event(binding), None);
}

#[test]
fn names_count_toward_the_bound() {
    let core = ScriptedCore::with_event_bound(1, SLOT_BYTES);
    let binding = holding(&core, &[DIRECTORY]);
    weak(&core, DIRECTORY, &entry(b"a"));
    assert_eq!(
        core.next_event(binding),
        Some(Event::Overflow(Overflow {
            revision: Revision(1),
        }))
    );
}

#[test]
fn event_after_overflow_sweep_stays_pending_after_overflow_ack() {
    let core = ScriptedCore::with_event_bound(1, SLOT_BYTES);
    let binding = holding(&core, &[FILE, DIRECTORY]);
    weak(&core, FILE, &DATA);
    weak(&core, DIRECTORY, &DATA);
    let overflow = overflow_event(&core, binding);
    // The layer has swept FILE; a new event arrives before the overflow's
    // acknowledgement.
    weak(&core, FILE, &ATTRIBUTES);
    ack_overflow(&core, binding, overflow.revision);
    assert!(core.gated(binding, FILE));
    assert!(!core.gated(binding, DIRECTORY));
    let pending = node_event(&core, binding);
    assert!(pending.revision > overflow.revision);
    assert_eq!(pending.effects, ATTRIBUTES);
    ack_node(&core, binding, FILE, pending.revision);
    assert!(!core.gated(binding, FILE));
}

#[test]
fn weak_break_marks_node_suspect_authoritative_does_not() {
    let core = ScriptedCore::new(1);
    let binding = holding(&core, &[FILE, DIRECTORY]);
    core.break_node(DIRECTORY, Evidence::Authoritative, Scope::Object, &DATA);
    assert!(!core.suspect(DIRECTORY));
    weak(&core, FILE, &DATA);
    assert!(core.suspect(FILE));
    // Both reach the binding all the same.
    assert_eq!(node_event(&core, binding).node, FILE);
    assert_eq!(node_event(&core, binding).node, DIRECTORY);
}

#[test]
fn ack_of_a_delivery_folded_into_an_overflow_answers_it() {
    let core = ScriptedCore::with_event_bound(1, SLOT_BYTES);
    let binding = holding(&core, &[FILE, DIRECTORY]);
    weak(&core, FILE, &DATA);
    let delivered = node_event(&core, binding);
    // The next event folds FILE's delivered slot into an overflow; the
    // delivery is still unanswered, so its acknowledgement is valid.
    weak(&core, DIRECTORY, &DATA);
    let ack = Ack::Node {
        node: FILE,
        revision: delivered.revision,
    };
    core.ack(binding, ack);
    assert_eq!(core.layer_faults(binding), 0);
    // The overflow still gates the node.
    assert!(core.gated(binding, FILE));
    // A second answer is a repeat.
    core.ack(binding, ack);
    assert_eq!(core.layer_faults(binding), 0);
}

#[test]
fn ack_for_a_node_not_held_is_a_fault() {
    let core = ScriptedCore::new(1);
    let binding = holding(&core, &[FILE]);
    weak(&core, FILE, &DATA);
    let event = node_event(&core, binding);
    ack_node(&core, binding, DIRECTORY, event.revision);
    assert_eq!(core.layer_faults(binding), 1);
    assert!(core.gated(binding, FILE));
}

#[test]
fn hold_on_an_unknown_binding_is_stale() {
    let core = ScriptedCore::new(1);
    assert_eq!(core.hold(BindingId(99), FILE), Err(VfsError::Stale));
    ack_overflow(&core, BindingId(99), Revision(1));
    // No binding to count it against.
    assert_eq!(core.layer_faults(BindingId(99)), 0);
}

#[test]
fn default_event_bound_is_the_spec_figure() {
    assert_eq!(ScriptedCore::DEFAULT_EVENT_BOUND, 1024 * 1024);
}

#[test]
fn overflow_is_delivered_once_and_a_second_waits_until_it_is_acknowledged() {
    let core = ScriptedCore::with_event_bound(1, SLOT_BYTES);
    let binding = holding(&core, &[FILE, DIRECTORY]);
    weak(&core, FILE, &DATA);
    weak(&core, DIRECTORY, &DATA);
    let first = overflow_event(&core, binding);
    // While it is open, the binding overflows again.
    weak(&core, FILE, &DATA);
    weak(&core, DIRECTORY, &DATA);
    assert_eq!(core.next_event(binding), None);
    ack_overflow(&core, binding, first.revision);
    let second = overflow_event(&core, binding);
    assert!(second.revision > first.revision);
    assert!(core.gated(binding, FILE));
    ack_overflow(&core, binding, second.revision);
    assert!(!core.gated(binding, FILE));
    assert_eq!(core.layer_faults(binding), 0);
}

#[test]
fn faults_count_against_the_reporting_binding_only() {
    let core = ScriptedCore::new(1);
    let first = holding(&core, &[FILE]);
    let second = holding(&core, &[FILE]);
    weak(&core, FILE, &DATA);
    let event = node_event(&core, first);
    ack_node(&core, first, FILE, Revision(event.revision.0 + 1));
    assert_eq!(core.layer_faults(first), 1);
    assert_eq!(core.layer_faults(second), 0);
}

#[test]
fn slot_keeps_its_widest_scope() {
    let core = ScriptedCore::new(1);
    let binding = holding(&core, &[FILE]);
    core.break_node(FILE, Evidence::Weak, Scope::Volume, &DATA);
    weak(&core, FILE, &DATA);
    assert_eq!(node_event(&core, binding).scope, Scope::Volume);
}

#[test]
fn effect_merged_again_during_its_purge_stays_pending() {
    let core = ScriptedCore::new(1);
    let binding = holding(&core, &[FILE]);
    let every = Effects {
        data: true,
        attributes: true,
        entries: Some(Entries::All),
        rights: Some(Rights::All),
    };
    weak(&core, FILE, &every);
    let applied = node_event(&core, binding);
    weak(&core, FILE, &every);
    ack_node(&core, binding, FILE, applied.revision);
    let pending = node_event(&core, binding);
    assert_eq!(pending.effects, every);
    ack_node(&core, binding, FILE, pending.revision);
    assert!(!core.gated(binding, FILE));
}

#[test]
fn overflow_ack_of_another_revision_leaves_it_open() {
    let core = ScriptedCore::with_event_bound(1, SLOT_BYTES);
    let binding = holding(&core, &[FILE, DIRECTORY]);
    weak(&core, FILE, &DATA);
    weak(&core, DIRECTORY, &DATA);
    let overflow = overflow_event(&core, binding);
    // Below the latest delivered: a repeat. Above it: a fault.
    ack_overflow(&core, binding, Revision(overflow.revision.0 - 1));
    assert_eq!(core.layer_faults(binding), 0);
    ack_overflow(&core, binding, Revision(overflow.revision.0 + 1));
    assert_eq!(core.layer_faults(binding), 1);
    assert!(core.gated(binding, FILE));
}

#[test]
fn delivery_unanswered_after_the_overflow_ack_still_gates_its_node() {
    let core = ScriptedCore::with_event_bound(1, SLOT_BYTES);
    let binding = holding(&core, &[FILE, DIRECTORY]);
    weak(&core, FILE, &DATA);
    let delivered = node_event(&core, binding);
    weak(&core, DIRECTORY, &DATA);
    let overflow = overflow_event(&core, binding);
    ack_overflow(&core, binding, overflow.revision);
    assert!(core.gated(binding, FILE));
    assert!(!core.gated(binding, DIRECTORY));
    ack_node(&core, binding, FILE, delivered.revision);
    assert!(!core.gated(binding, FILE));
}

#[test]
fn rename_counts_both_names_toward_the_bound() {
    let rename = Effects {
        entries: Some(Entries::Rename {
            from: Name::new(b"ab").unwrap(),
            to: Name::new(b"cde").unwrap(),
        }),
        ..Effects::NONE
    };
    // Five bytes of names: they fit exactly, and one byte less overflows.
    let core = ScriptedCore::with_event_bound(1, SLOT_BYTES + 5);
    let binding = holding(&core, &[DIRECTORY]);
    weak(&core, DIRECTORY, &rename);
    assert_eq!(node_event(&core, binding).effects, rename);
    let core = ScriptedCore::with_event_bound(1, SLOT_BYTES + 4);
    let binding = holding(&core, &[DIRECTORY]);
    weak(&core, DIRECTORY, &rename);
    assert_eq!(overflow_event(&core, binding).revision, Revision(1));
}

#[test]
fn ack_of_a_lower_revision_delivered_to_another_node_is_a_repeat() {
    let core = ScriptedCore::new(1);
    let binding = holding(&core, &[FILE, DIRECTORY]);
    weak(&core, FILE, &DATA);
    weak(&core, DIRECTORY, &DATA);
    let file = node_event(&core, binding);
    let directory = node_event(&core, binding);
    assert!(file.revision < directory.revision);
    ack_node(&core, binding, DIRECTORY, file.revision);
    assert_eq!(core.layer_faults(binding), 0);
    assert!(core.gated(binding, DIRECTORY));
    assert!(core.gated(binding, FILE));
}

#[test]
fn node_event_waits_for_the_overflow_queued_before_it() {
    let core = ScriptedCore::with_event_bound(1, SLOT_BYTES);
    let binding = holding(&core, &[FILE, DIRECTORY]);
    let overflow = |core: &ScriptedCore| {
        weak(core, FILE, &DATA);
        weak(core, DIRECTORY, &DATA);
    };
    overflow(&core);
    let open = overflow_event(&core, binding);
    // A second overflow queues behind the open one, then FILE changes.
    overflow(&core);
    weak(&core, FILE, &ATTRIBUTES);
    assert_eq!(core.next_event(binding), None);
    ack_overflow(&core, binding, open.revision);
    let queued = overflow_event(&core, binding);
    let later = node_event(&core, binding);
    assert_eq!(later.effects, ATTRIBUTES);
    assert!(open.revision < queued.revision && queued.revision < later.revision);
}

#[test]
fn break_with_no_effect_changes_nothing() {
    let core = ScriptedCore::with_event_bound(1, SLOT_BYTES);
    let binding = holding(&core, &[FILE, DIRECTORY]);
    weak(&core, FILE, &Effects::NONE);
    weak(&core, DIRECTORY, &Effects::NONE);
    assert!(!core.gated(binding, FILE));
    assert!(!core.suspect(FILE));
    assert_eq!(core.next_event(binding), None);
    weak(&core, FILE, &DATA);
    assert_eq!(node_event(&core, binding).revision, Revision(1));
}
