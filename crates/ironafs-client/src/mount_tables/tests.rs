// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Boundary cases for the two tables.

use ironafs_proto::{FileId, ObjectKind, Uniquifier, Vnode, VolumeId};
use ironafs_test_support::SplitMix64;
use ironafs_vfs::{
    AccessMode, BindingId, CallerCap, ContextId, CredentialGeneration, HandleCap, HandleId, Mint,
    NodeId, VfsError,
};

use super::{MountTables, ReadHandle};

const BINDING: BindingId = BindingId(5);
const CONTEXT: ContextId = ContextId(6);
const GENERATION: CredentialGeneration = CredentialGeneration(7);
const CALLER_NONCE: u128 = 0x1020_3040_5060_7080_90a0_b0c0_d0e0_f0ff;
const MODEL_SEED: u64 = 0x6e6f_6465_7461_626c;

fn file(vnode: u32) -> FileId {
    FileId {
        volume: VolumeId(4),
        vnode: Vnode(vnode),
        uniquifier: Uniquifier(9),
    }
}

fn attach(mint: &Mint) -> (MountTables, CallerCap) {
    MountTables::attach(mint, BINDING, CONTEXT, GENERATION, file(1), CALLER_NONCE)
}

#[test]
fn attached_root_outlives_all_lookup_references() {
    let (mut tables, _) = attach(&Mint::new());
    assert_eq!(tables.root(), NodeId(1));
    assert_eq!(tables.node(tables.root()), Ok(file(1)));
    let reference = tables.commit_lookup(file(1)).unwrap();
    assert_eq!(reference.node(), tables.root());
    tables.forget(tables.root(), 1);
    assert_eq!(tables.layer_faults(), 0);
    tables.forget(tables.root(), u64::MAX);
    assert_eq!(tables.layer_faults(), 1);
    assert_eq!(tables.node(tables.root()), Ok(file(1)));
    assert_eq!(tables.nodes[&NodeId(1)].references, 0);
}

#[test]
fn only_committed_lookups_add_references_and_ids_are_not_reused() {
    let (mut tables, _) = attach(&Mint::new());
    assert_eq!(tables.node(NodeId(0)), Err(VfsError::Stale));
    assert_eq!(tables.node(NodeId(2)), Err(VfsError::Stale));
    assert_eq!(tables.nodes.len(), 1);

    let node = tables.commit_lookup(file(2)).unwrap().node();
    assert_eq!(node, NodeId(2));
    assert_eq!(tables.node(node), Ok(file(2)));
    assert_eq!(tables.node(node), Ok(file(2)));
    assert_eq!(tables.nodes[&node].references, 1);
    assert_eq!(tables.commit_lookup(file(2)).unwrap().node(), node);
    tables.forget(node, 0);
    tables.forget(node, 1);
    assert_eq!(tables.node(node), Ok(file(2)));
    tables.forget(node, 1);
    assert_eq!(tables.node(node), Err(VfsError::Stale));
    assert_eq!(tables.layer_faults(), 0);
    assert_eq!(tables.commit_lookup(file(2)).unwrap().node(), NodeId(3));
}

#[test]
fn different_uniquifiers_get_different_nodes_and_other_volumes_are_refused() {
    let (mut tables, _) = attach(&Mint::new());
    let a = file(2);
    let b = FileId {
        uniquifier: Uniquifier(10),
        ..a
    };
    let foreign = FileId {
        volume: VolumeId(5),
        ..a
    };
    assert_eq!(
        tables.commit_lookup(foreign).map(|_| ()),
        Err(VfsError::CrossDevice)
    );
    assert_eq!(tables.commit_lookup(a).unwrap().node(), NodeId(2));
    assert_eq!(tables.commit_lookup(b).unwrap().node(), NodeId(3));
    assert_eq!(tables.node(NodeId(2)), Ok(a));
    assert_eq!(tables.node(NodeId(3)), Ok(b));
}

#[test]
fn over_forget_removes_a_node_and_counts_one_fault() {
    let (mut tables, _) = attach(&Mint::new());
    let node = tables.commit_lookup(file(2)).unwrap().node();
    let other = tables.commit_lookup(file(3)).unwrap().node();
    tables.forget(node, u64::MAX);
    assert_eq!(tables.node(node), Err(VfsError::Stale));
    assert_eq!(tables.node(other), Ok(file(3)));
    assert_eq!(tables.layer_faults(), 1);
    tables.forget(node, 0);
    assert_eq!(tables.layer_faults(), 1);
    tables.forget(node, 9);
    assert_eq!(tables.layer_faults(), 2);
    tables.layer_faults = u64::MAX;
    tables.forget(node, 9);
    assert_eq!(tables.layer_faults(), u64::MAX);
}

#[test]
fn exhaustion_refuses_without_wrapping_or_consuming_an_id() {
    let (mut tables, _) = attach(&Mint::new());
    tables.last_node = u64::MAX - 1;
    let last = tables.commit_lookup(file(2)).unwrap().node();
    assert_eq!(last, NodeId(u64::MAX));
    tables.forget(last, 1);
    assert_eq!(
        tables.commit_lookup(file(2)).map(|_| ()),
        Err(VfsError::Busy)
    );
    assert_eq!(tables.last_node, u64::MAX);
    assert_eq!(tables.nodes.len(), 1);
    assert_eq!(tables.by_file.len(), 1);
    assert_eq!(tables.commit_lookup(file(1)).unwrap().node(), tables.root());

    let mint = Mint::new();
    tables.last_handle = u64::MAX - 1;
    let last = tables
        .commit_handle(&mint, tables.root(), ObjectKind::Directory, 99)
        .unwrap();
    assert_eq!(last.handle(), HandleId(u64::MAX));
    tables.release(last);
    assert_eq!(
        tables
            .commit_handle(&mint, tables.root(), ObjectKind::Directory, 99)
            .map(|_| ()),
        Err(VfsError::Busy),
    );
    assert_eq!(tables.last_handle, u64::MAX);
    assert!(tables.handles.is_empty());
}

#[test]
fn a_reference_overflow_leaves_the_balance_intact() {
    let (mut tables, _) = attach(&Mint::new());
    let root = tables.root();
    tables.nodes.get_mut(&root).unwrap().references = u64::MAX;
    assert_eq!(
        tables.commit_lookup(file(1)).map(|_| ()),
        Err(VfsError::Busy)
    );
    assert_eq!(tables.nodes[&root].references, u64::MAX);
    assert_eq!(tables.last_node, 1);
    tables.forget(root, 1);
    let _ = tables.commit_lookup(file(1)).unwrap();
    assert_eq!(tables.nodes[&root].references, u64::MAX);
}

#[test]
fn caller_claims_must_match_the_attached_record() {
    let mint = Mint::new();
    let (mut tables, caller) = attach(&mint);
    assert_eq!(tables.check_caller(&caller), Ok(()));
    let guesses = [
        mint.caller(BINDING, CONTEXT, GENERATION, CALLER_NONCE ^ (1 << 127)),
        mint.caller(BINDING, CONTEXT, GENERATION, CALLER_NONCE ^ 1),
        mint.caller(BindingId(8), CONTEXT, GENERATION, CALLER_NONCE),
        mint.caller(BINDING, ContextId(8), GENERATION, CALLER_NONCE),
        mint.caller(BINDING, CONTEXT, CredentialGeneration(8), CALLER_NONCE),
    ];
    for guess in guesses {
        assert_eq!(tables.check_caller(&guess), Err(VfsError::Stale));
    }
    let (_, foreign) = MountTables::attach(&mint, BindingId(8), CONTEXT, GENERATION, file(1), 77);
    assert_eq!(tables.check_caller(&foreign), Err(VfsError::Stale));
    assert_eq!(tables.layer_faults(), 1);
    assert_eq!(tables.check_caller(&caller), Ok(()));
}

#[test]
fn handles_keep_file_kind_and_read_access_after_forget() {
    let mint = Mint::new();
    let (mut tables, _) = attach(&mint);
    for (vnode, kind) in [(2, ObjectKind::File), (3, ObjectKind::Directory)] {
        let node = tables.commit_lookup(file(vnode)).unwrap().node();
        let cap = tables
            .commit_handle(&mint, node, kind, u128::from(vnode))
            .unwrap();
        assert_eq!(tables.nodes[&node].references, 1);
        tables.forget(node, 1);
        assert_eq!(tables.node(node), Err(VfsError::Stale));
        assert_eq!(
            tables.check_handle(&cap),
            Ok(ReadHandle {
                file: file(vnode),
                kind,
                access: AccessMode::Read
            }),
        );
        tables.release(cap);
    }
    assert!(tables.handles.is_empty());
}

#[test]
fn handle_checks_match_nonce_binding_and_id_and_release_consumes() {
    let mint = Mint::new();
    let (mut tables, _) = attach(&mint);
    let cap = tables
        .commit_handle(&mint, tables.root(), ObjectKind::Directory, 11)
        .unwrap();
    let id = cap.handle();
    let guesses = [
        mint.handle(BINDING, id, 0x0b ^ (1 << 127)),
        mint.handle(BINDING, id, 10),
        mint.handle(BindingId(8), id, 11),
        mint.handle(BINDING, HandleId(id.0 + 1), 11),
    ];
    for guess in guesses {
        assert_eq!(tables.check_handle(&guess), Err(VfsError::Stale));
        tables.release(guess);
        assert!(tables.check_handle(&cap).is_ok());
    }
    assert_eq!(tables.layer_faults(), 6);
    tables.release(cap);
    let equal = mint.handle(BINDING, id, 11);
    assert_eq!(tables.check_handle(&equal), Err(VfsError::Stale));
    let next = tables
        .commit_handle(&mint, tables.root(), ObjectKind::Directory, 11)
        .unwrap();
    assert_ne!(next.handle(), id);
    tables.release(equal);
    assert_eq!(tables.layer_faults(), 7);
    assert!(tables.check_handle(&next).is_ok());
    assert_eq!(tables.handles.len(), 1);
}

#[test]
fn handle_refusals_leave_both_tables_and_the_id_counter_intact() {
    let mint = Mint::new();
    let (mut tables, caller) = attach(&mint);
    let root = tables.root();
    let node = tables.commit_lookup(file(2)).unwrap().node();
    tables.forget(node, 1);
    for (id, kind, nonce, error) in [
        (node, ObjectKind::File, 12, VfsError::Stale),
        (root, ObjectKind::Link, 12, VfsError::NotSupported),
        (root, ObjectKind::File, 12, VfsError::IsADirectory),
        (
            root,
            ObjectKind::Directory,
            CALLER_NONCE,
            VfsError::Conflict,
        ),
    ] {
        assert_eq!(
            tables.commit_handle(&mint, id, kind, nonce).map(|_| ()),
            Err(error)
        );
        assert!(tables.handles.is_empty());
        assert_eq!(tables.last_handle, 0);
        assert_eq!(tables.nodes.len(), 1);
        assert_eq!(tables.nodes[&root].references, 0);
    }
    let cap = tables
        .commit_handle(&mint, root, ObjectKind::Directory, 12)
        .unwrap();
    assert_eq!(
        tables
            .commit_handle(&mint, root, ObjectKind::Directory, 12)
            .map(|_| ()),
        Err(VfsError::Conflict),
    );
    assert_eq!(tables.last_handle, 1);
    assert_eq!(tables.handles.len(), 1);
    assert!(tables.check_handle(&cap).is_ok());
    assert_eq!(tables.check_caller(&caller), Ok(()));
}

#[test]
fn undo_removes_only_its_commit() {
    let mint = Mint::new();
    let (mut tables, _) = attach(&mint);
    let node = tables.commit_lookup(file(2)).unwrap().node();
    let extra = tables.commit_lookup(file(2)).unwrap();
    tables.undo_lookup(extra);
    assert_eq!(
        tables.nodes.get(&node).map(|record| record.references),
        Some(1)
    );
    let abandoned = tables.commit_lookup(file(3)).unwrap();
    let abandoned_id = abandoned.node();
    tables.undo_lookup(abandoned);
    assert_eq!(tables.node(abandoned_id), Err(VfsError::Stale));
    assert_eq!(tables.commit_lookup(file(3)).unwrap().node(), NodeId(4));

    let keep = tables
        .commit_handle(&mint, node, ObjectKind::File, 9)
        .unwrap();
    let undo = tables
        .commit_handle(&mint, node, ObjectKind::File, 10)
        .unwrap();
    let duplicate = mint.handle(BINDING, undo.handle(), undo.nonce());
    tables.undo_handle(undo);
    let replacement = tables
        .commit_handle(&mint, node, ObjectKind::File, 10)
        .unwrap();
    tables.undo_handle(duplicate);
    assert!(tables.check_handle(&keep).is_ok());
    assert!(tables.check_handle(&replacement).is_ok());
    assert_eq!(tables.nodes[&node].references, 1);
    assert_eq!(tables.layer_faults(), 0);
}

#[test]
fn full_node_table_is_usable_after_a_forget() {
    let (mut tables, _) = attach(&Mint::new());
    for vnode in 2..=65_536 {
        assert_eq!(
            tables.commit_lookup(file(vnode)).unwrap().node(),
            NodeId(u64::from(vnode))
        );
    }
    assert_eq!(tables.nodes.len(), 65_536);
    assert_eq!(
        tables.commit_lookup(file(65_537)).map(|_| ()),
        Err(VfsError::Busy)
    );
    assert_eq!(tables.by_file.len(), 65_536);
    assert_eq!(tables.last_node, 65_536);
    assert_eq!(
        tables.commit_lookup(file(65_536)).unwrap().node(),
        NodeId(65_536)
    );
    tables.forget(NodeId(2), 1);
    assert_eq!(
        tables.commit_lookup(file(65_537)).unwrap().node(),
        NodeId(65_537)
    );
    assert_eq!(tables.node(NodeId(2)), Err(VfsError::Stale));
}

#[test]
fn full_handle_table_is_usable_after_a_release() {
    let mint = Mint::new();
    let (mut tables, _) = attach(&mint);
    let root = tables.root();
    let first = tables
        .commit_handle(&mint, root, ObjectKind::Directory, 1)
        .unwrap();
    for nonce in 2..=1_024 {
        let _ = tables
            .commit_handle(&mint, root, ObjectKind::Directory, nonce)
            .unwrap();
    }
    assert_eq!(
        tables
            .commit_handle(&mint, root, ObjectKind::Directory, 1_025)
            .map(|_| ()),
        Err(VfsError::Busy),
    );
    assert_eq!(tables.handles.len(), 1_024);
    assert_eq!(tables.last_handle, 1_024);
    tables.release(first);
    let next = tables
        .commit_handle(&mint, root, ObjectKind::Directory, 1_025)
        .unwrap();
    assert_eq!(next.handle(), HandleId(1_025));
}

#[test]
fn a_foreign_undo_leaves_the_local_reference_intact() {
    let mint = Mint::new();
    let (mut tables, _) = attach(&mint);
    let (mut foreign, _) = MountTables::attach(
        &mint,
        BindingId(9),
        CONTEXT,
        GENERATION,
        file(1),
        CALLER_NONCE,
    );
    let local = tables.commit_lookup(file(2)).unwrap().node();
    let undo = foreign.commit_lookup(file(2)).unwrap();
    assert_eq!(undo.node(), local);
    tables.undo_lookup(undo);
    assert_eq!(
        tables.nodes.get(&local).map(|record| record.references),
        Some(1)
    );
    assert_eq!(tables.layer_faults(), 0);
}

/// Each file has a slot even when it has no node id.
#[derive(Clone, Copy, Default)]
struct ModelNode {
    id: u64,
    references: u64,
}

#[derive(Default)]
struct Model {
    nodes: [ModelNode; 16],
    handles: [Option<(u64, FileId, ObjectKind)>; 16],
    last_node: u64,
    last_handle: u64,
    faults: u64,
}

impl Model {
    #[track_caller]
    fn commit_handle(
        &mut self,
        tables: &mut MountTables,
        mint: &Mint,
        file_slot: usize,
        handle_slot: usize,
        step: u32,
    ) -> Option<HandleCap> {
        let node = self.nodes[file_slot];
        let nonce = u128::try_from(handle_slot).unwrap();
        let kind = if file_slot.is_multiple_of(2) {
            ObjectKind::Directory
        } else {
            ObjectKind::File
        };
        let actual = tables.commit_handle(mint, NodeId(node.id), kind, nonce);
        let refusal = if node.id == 0 {
            Some(VfsError::Stale)
        } else if self.handles[handle_slot].is_some() {
            Some(VfsError::Conflict)
        } else {
            None
        };
        if let Some(error) = refusal {
            assert_eq!(
                actual.map(|_| ()),
                Err(error),
                "seed {MODEL_SEED:#x}, step {step}"
            );
            return None;
        }

        let cap = actual.unwrap();
        let file = file(u32::try_from(file_slot).unwrap() + 1);
        self.last_handle += 1;
        self.handles[handle_slot] = Some((self.last_handle, file, kind));
        assert_eq!(
            cap.handle(),
            HandleId(self.last_handle),
            "seed {MODEL_SEED:#x}, step {step}"
        );
        assert_eq!(cap.binding(), BINDING, "seed {MODEL_SEED:#x}, step {step}");
        assert_eq!(cap.nonce(), nonce, "seed {MODEL_SEED:#x}, step {step}");
        Some(cap)
    }

    #[track_caller]
    fn compare(&self, tables: &mut MountTables, mint: &Mint, caller: &CallerCap, step: u32) {
        assert_eq!(
            tables.check_caller(caller),
            Ok(()),
            "seed {MODEL_SEED:#x}, step {step}"
        );
        assert_eq!(
            tables.root(),
            NodeId(1),
            "seed {MODEL_SEED:#x}, step {step}"
        );
        assert_eq!(
            tables.layer_faults(),
            self.faults,
            "seed {MODEL_SEED:#x}, step {step}"
        );
        assert_eq!(
            tables.last_node, self.last_node,
            "seed {MODEL_SEED:#x}, step {step}"
        );
        assert_eq!(
            tables.last_handle, self.last_handle,
            "seed {MODEL_SEED:#x}, step {step}"
        );

        let live_nodes = self.nodes.iter().filter(|node| node.id != 0).count();
        assert_eq!(
            tables.nodes.len(),
            live_nodes,
            "seed {MODEL_SEED:#x}, step {step}"
        );
        assert_eq!(
            tables.by_file.len(),
            live_nodes,
            "seed {MODEL_SEED:#x}, step {step}"
        );
        for (slot, node) in (1..).zip(self.nodes) {
            if node.id != 0 {
                let file = file(slot);
                let id = NodeId(node.id);
                assert_eq!(
                    tables.node(id),
                    Ok(file),
                    "seed {MODEL_SEED:#x}, step {step}"
                );
                assert_eq!(
                    tables.nodes[&id].references, node.references,
                    "seed {MODEL_SEED:#x}, step {step}"
                );
                assert_eq!(
                    tables
                        .by_file
                        .get(&(file.volume.0, slot, file.uniquifier.0)),
                    Some(&id),
                    "seed {MODEL_SEED:#x}, step {step}",
                );
            }
        }

        assert_eq!(
            tables.handles.len(),
            self.handles.iter().flatten().count(),
            "seed {MODEL_SEED:#x}, step {step}",
        );
        for (nonce, handle) in (0..).zip(self.handles) {
            match handle {
                Some((id, file, kind)) => {
                    let cap = mint.handle(BINDING, HandleId(id), nonce);
                    assert_eq!(
                        tables.check_handle(&cap),
                        Ok(ReadHandle {
                            file,
                            kind,
                            access: AccessMode::Read
                        }),
                        "seed {MODEL_SEED:#x}, step {step}",
                    );
                }
                None => assert!(
                    !tables.handles.contains_key(&nonce),
                    "seed {MODEL_SEED:#x}, step {step}"
                ),
            }
        }
    }
}

#[test]
fn seeded_transitions_agree_with_a_slot_model() {
    let mint = Mint::new();
    let (mut tables, caller) = attach(&mint);
    let mut random = SplitMix64::new(MODEL_SEED);
    let mut model = Model {
        last_node: 1,
        ..Model::default()
    };
    model.nodes[0].id = 1;
    let mut covered = [0; 10];

    for step in 0..20_000 {
        let slot = usize::try_from(random.next_u64() % 16).unwrap();
        let file = file(u32::try_from(slot).unwrap() + 1);
        let handle_slot = usize::try_from(random.next_u64() % 16).unwrap();
        let nonce = u128::try_from(handle_slot).unwrap();
        let mut node = model.nodes[slot];
        let handle = model.handles[handle_slot];
        let action = usize::try_from(random.next_u64() % 8).unwrap();
        covered[action] += 1;
        match action {
            0..=2 => {
                if node.id == 0 {
                    model.last_node += 1;
                    node.id = model.last_node;
                }
                let reference = tables.commit_lookup(file).unwrap();
                assert_eq!(
                    reference.node(),
                    NodeId(node.id),
                    "seed {MODEL_SEED:#x}, step {step}"
                );
                node.references += 1;
                model.nodes[slot] = node;
                if action == 2 {
                    model.compare(&mut tables, &mint, &caller, step);
                    tables.undo_lookup(reference);
                    node.references -= 1;
                    if node.references == 0 && slot != 0 {
                        node.id = 0;
                    }
                }
            }
            3 | 4 => {
                let count = if action == 3 { 1 } else { 3 };
                let id = NodeId(node.id);
                tables.forget(id, count);
                if count > node.references {
                    model.faults += 1;
                    node.references = 0;
                } else {
                    node.references -= count;
                }
                if node.references == 0 && slot != 0 {
                    node.id = 0;
                    assert_eq!(
                        tables.node(id),
                        Err(VfsError::Stale),
                        "seed {MODEL_SEED:#x}, step {step}"
                    );
                }
            }
            5 | 6 => {
                let cap = model.commit_handle(&mut tables, &mint, slot, handle_slot, step);
                if let Some(cap) = cap
                    && action == 6
                {
                    covered[8] += 1;
                    model.compare(&mut tables, &mint, &caller, step);
                    tables.undo_handle(cap);
                    model.handles[handle_slot] = None;
                }
            }
            _ => {
                let id = if let Some((id, _, _)) = handle {
                    covered[9] += 1;
                    model.handles[handle_slot] = None;
                    HandleId(id)
                } else {
                    model.faults += 1;
                    HandleId(0)
                };
                tables.release(mint.handle(BINDING, id, nonce));
                assert_eq!(
                    tables.check_handle(&mint.handle(BINDING, id, nonce)),
                    Err(VfsError::Stale),
                    "seed {MODEL_SEED:#x}, step {step}",
                );
            }
        }
        model.nodes[slot] = node;
        model.compare(&mut tables, &mint, &caller, step);
    }
    assert!(
        !covered.contains(&0),
        "seed {MODEL_SEED:#x}, exercise counts {covered:?}"
    );
}

#[test]
fn table_debug_keeps_nonces_private() {
    let mint = Mint::new();
    let (mut tables, _) = attach(&mint);
    let nonce = 950_188_771_264_587_u128;
    let _ = tables
        .commit_handle(&mint, tables.root(), ObjectKind::Directory, nonce)
        .unwrap();
    let shown = format!("{tables:?}");
    assert!(!shown.contains(&CALLER_NONCE.to_string()));
    assert!(!shown.contains(&nonce.to_string()));
}
