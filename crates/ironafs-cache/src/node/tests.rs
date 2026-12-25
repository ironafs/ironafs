// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The node table's rules, one at a time (ADR 0004, C11; namespace
//! specification, 5.6.1 to 5.6.4).

use alloc::format;
use alloc::vec::Vec;

use ironafs_vfs::{BindingId, Name, NodeId};

use super::{
    DYNAMIC_ROOT, HOLD_BYTES, Limits, MAX_MOUNT_DEPTH, MAX_NODE_BYTES, MAX_PATH_DEPTH, MAX_WORK,
    MIN_ACCOUNT_BYTES, MIN_NODE_BYTES, NodeError, NodeKey, NodeTable, ObjectKind,
    PRESENTATION_BYTES, Payer, RECORD_BYTES,
};
use crate::identity::fixture::{CELL, file};
use crate::{AccountId, CellIndex, FileId, PathKind, Uniquifier, VolumeId};

const ROOT_CELL: VolumeId = VolumeId(100);
const MOUNTED: VolumeId = VolumeId(200);
const ALICE: Payer = Payer::Account(AccountId(1));
const BOB: Payer = Payer::Account(AccountId(2));
const LAYER: BindingId = BindingId(1);
const OTHER_LAYER: BindingId = BindingId(2);
const NO_NODES: [NodeId; 0] = [];
const NOT_SHOWN: [(NodeId, BindingId); 0] = [];
/// What a record with a name of one octet is charged.
const SMALL: u64 = RECORD_BYTES + 1;

fn name(text: &str) -> Name {
    Name::new(text.as_bytes()).unwrap()
}

fn root_of(volume: VolumeId) -> FileId {
    file(volume, 1)
}

fn table_of(bytes: u64, account_bytes: u64) -> NodeTable {
    NodeTable::new(Limits {
        bytes,
        account_bytes,
        pins: 8,
        account_pins: 6,
        work: MAX_WORK,
        account_work: MAX_WORK,
    })
    .unwrap()
}

fn table() -> NodeTable {
    table_of(MAX_NODE_BYTES, MAX_NODE_BYTES)
}

fn entry_key(text: &str) -> NodeKey {
    NodeKey::Entry {
        name: name(text),
        cell: CELL,
        path: PathKind::ReadOnly,
    }
}

fn entry(table: &mut NodeTable) -> NodeId {
    table.find_or_make(entry_key("c"), ALICE, 0).unwrap()
}

/// A name in the root directory of the volume `root` is in, entered through
/// `parent`.
fn crossed(parent: NodeId, text: &str, object: FileId, kind: ObjectKind, root: FileId) -> NodeKey {
    NodeKey::Object {
        parent,
        name: name(text),
        object,
        kind,
        crossed: Some(root),
    }
}

/// A name in the directory `parent`.
fn below(parent: NodeId, text: &str, object: FileId, kind: ObjectKind) -> NodeKey {
    NodeKey::Object {
        parent,
        name: name(text),
        object,
        kind,
        crossed: None,
    }
}

/// An entry node and, in its cell's root, a directory (vnode 3) and a mount
/// point (vnode 5).
fn cell(table: &mut NodeTable) -> (NodeId, NodeId, NodeId) {
    let entry = entry(table);
    let root = root_of(ROOT_CELL);
    let directory = table
        .find_or_make(
            crossed(entry, "d", file(ROOT_CELL, 3), ObjectKind::Directory, root),
            ALICE,
            0,
        )
        .unwrap();
    let mount = table
        .find_or_make(
            crossed(entry, "m", file(ROOT_CELL, 5), ObjectKind::MountPoint, root),
            ALICE,
            0,
        )
        .unwrap();
    (entry, directory, mount)
}

/// The mount point (vnode 5) in the root of volume `100 + depth`, below
/// `depth` crossed mount points.
fn nested_mount(table: &mut NodeTable, depth: u32) -> NodeId {
    let mut at = entry(table);
    for level in 0..=depth {
        let volume = VolumeId(ROOT_CELL.0 + level);
        at = table
            .find_or_make(
                crossed(
                    at,
                    "m",
                    file(volume, 5),
                    ObjectKind::MountPoint,
                    root_of(volume),
                ),
                ALICE,
                0,
            )
            .unwrap();
    }
    at
}

#[test]
fn new_holds_only_the_dynamic_root_charged_to_the_pool() {
    let table = table();
    assert_eq!(table.len(), 1);
    assert!(!table.is_empty());
    assert_eq!(table.key(DYNAMIC_ROOT), Some(&NodeKey::DynamicRoot));
    assert_eq!(table.parent(DYNAMIC_ROOT), Some(DYNAMIC_ROOT));
    assert_eq!(table.anchor(DYNAMIC_ROOT), None);
    assert_eq!(table.charged(Payer::Pool), RECORD_BYTES);
    assert_eq!(table.bytes(), RECORD_BYTES);
}

#[test]
fn new_refuses_limits_out_of_range() {
    let least = Limits {
        bytes: MIN_NODE_BYTES,
        account_bytes: MIN_ACCOUNT_BYTES,
        pins: 0,
        account_pins: 0,
        work: 1,
        account_work: 1,
    };
    assert!(NodeTable::new(least).is_ok());
    let most_work = Limits {
        work: MAX_WORK,
        ..least
    };
    assert!(NodeTable::new(most_work).is_ok());
    let changes: [fn(&mut Limits); 8] = [
        |limits| limits.bytes = MIN_NODE_BYTES - 1,
        |limits| limits.bytes = MAX_NODE_BYTES + 1,
        |limits| limits.account_bytes = MIN_ACCOUNT_BYTES - 1,
        |limits| limits.account_bytes = MIN_NODE_BYTES + 1,
        |limits| limits.account_pins = 1,
        |limits| limits.account_work = 0,
        |limits| limits.account_work = 2,
        |limits| limits.work = MAX_WORK + 1,
    ];
    for change in changes {
        let mut limits = least;
        change(&mut limits);
        assert_eq!(
            NodeTable::new(limits).unwrap_err(),
            NodeError::InvalidLimits,
            "{limits:?}"
        );
    }
}

#[test]
fn the_smallest_table_holds_one_node_of_any_name() {
    let mut table = table_of(MIN_NODE_BYTES, MIN_ACCOUNT_BYTES);
    let node = table
        .find_or_make(entry_key(&"n".repeat(255)), ALICE, 0)
        .unwrap();
    table.reference(LAYER, node, ALICE).unwrap();
    table
        .present(LAYER, node, root_of(ROOT_CELL), ALICE)
        .unwrap();
    assert_eq!(table.bytes(), MIN_NODE_BYTES);
}

#[test]
fn an_entry_differs_by_name_cell_and_path() {
    let mut table = table();
    let first = entry(&mut table);
    assert_eq!(table.find_or_make(entry_key("c"), BOB, 0), Ok(first));
    assert_eq!(
        table.find_or_make(NodeKey::DynamicRoot, BOB, 0),
        Ok(DYNAMIC_ROOT)
    );
    for key in [
        entry_key("@cell"),
        NodeKey::Entry {
            name: name("c"),
            cell: CellIndex(2),
            path: PathKind::ReadOnly,
        },
        NodeKey::Entry {
            name: name("c"),
            cell: CELL,
            path: PathKind::ReadWrite,
        },
    ] {
        let other = table.find_or_make(key.clone(), ALICE, 0).unwrap();
        assert_ne!(other, first, "{key:?}");
        assert_eq!(table.parent(other), Some(DYNAMIC_ROOT));
        assert_eq!(table.anchor(other), None);
    }
}

#[test]
fn an_object_node_differs_by_every_part_of_its_key() {
    let mut table = table();
    let (entry, _, _) = cell(&mut table);
    let root = root_of(ROOT_CELL);
    let object = file(ROOT_CELL, 9);
    let key = crossed(entry, "f", object, ObjectKind::File, root);
    let first = table.find_or_make(key.clone(), ALICE, 0).unwrap();
    assert_eq!(table.find_or_make(key.clone(), BOB, 0), Ok(first));
    assert_eq!(table.find(&key), Some(first));
    let other_root = file(ROOT_CELL, 2);
    for key in [
        crossed(entry, "g", object, ObjectKind::File, root),
        crossed(entry, "f", file(ROOT_CELL, 10), ObjectKind::File, root),
        crossed(entry, "f", object, ObjectKind::SymbolicLink, root),
        crossed(entry, "f", object, ObjectKind::File, other_root),
    ] {
        let other = table.find_or_make(key.clone(), ALICE, 0).unwrap();
        assert_ne!(other, first, "{key:?}");
    }
}

#[test]
fn one_object_in_two_places_has_two_nodes_each_with_one_parent() {
    let mut table = table();
    let (entry, directory, _) = cell(&mut table);
    let object = file(ROOT_CELL, 7);
    let top = table
        .find_or_make(
            crossed(
                entry,
                "b",
                object,
                ObjectKind::Directory,
                root_of(ROOT_CELL),
            ),
            ALICE,
            0,
        )
        .unwrap();
    let nested = table
        .find_or_make(
            below(directory, "b", object, ObjectKind::Directory),
            ALICE,
            0,
        )
        .unwrap();
    assert_eq!(table.parent(top), Some(entry));
    assert_eq!(table.parent(nested), Some(directory));
    assert_eq!(table.aliases(&object), [top, nested]);
}

#[test]
fn the_anchor_is_the_node_the_volume_was_entered_through() {
    let mut table = table();
    let (entry, directory, mount) = cell(&mut table);
    let inside = table
        .find_or_make(
            crossed(
                mount,
                "e",
                file(MOUNTED, 3),
                ObjectKind::Directory,
                root_of(MOUNTED),
            ),
            ALICE,
            0,
        )
        .unwrap();
    let deeper = table
        .find_or_make(
            below(inside, "f", file(MOUNTED, 4), ObjectKind::File),
            ALICE,
            0,
        )
        .unwrap();
    assert_eq!(table.anchor(directory), Some(entry));
    assert_eq!(table.anchor(mount), Some(entry));
    assert_eq!(table.anchor(inside), Some(mount));
    assert_eq!(table.anchor(deeper), Some(mount));
    assert_eq!(table.parent(deeper), Some(inside));
}

#[test]
fn a_key_that_cannot_be_is_refused() {
    let mut table = table();
    let (entry, directory, mount) = cell(&mut table);
    let link = table
        .find_or_make(
            below(directory, "l", file(ROOT_CELL, 8), ObjectKind::SymbolicLink),
            ALICE,
            0,
        )
        .unwrap();
    let object = file(ROOT_CELL, 9);
    let root = root_of(ROOT_CELL);
    let elsewhere = FileId {
        cell: CellIndex(2),
        ..root
    };
    let file_kind = ObjectKind::File;
    let cases = [
        (
            below(NodeId(99), "f", object, file_kind),
            NodeError::UnknownNode,
        ),
        (
            below(DYNAMIC_ROOT, "f", object, file_kind),
            NodeError::NotADirectory,
        ),
        (
            below(entry, "f", object, file_kind),
            NodeError::NotADirectory,
        ),
        (
            below(mount, "f", object, file_kind),
            NodeError::NotADirectory,
        ),
        (
            below(link, "f", object, file_kind),
            NodeError::NotADirectory,
        ),
        (
            below(directory, "f", file(MOUNTED, 9), file_kind),
            NodeError::NotInVolume,
        ),
        (
            crossed(directory, "f", object, file_kind, root),
            NodeError::NotAnAnchor,
        ),
        (
            crossed(DYNAMIC_ROOT, "f", object, file_kind, root),
            NodeError::NotAnAnchor,
        ),
        (
            crossed(
                mount,
                "f",
                file(VolumeId(0), 9),
                file_kind,
                file(VolumeId(0), 1),
            ),
            NodeError::VersionAbsent,
        ),
        (
            crossed(entry, "f", elsewhere, file_kind, elsewhere),
            NodeError::CellMismatch,
        ),
        (
            crossed(mount, "f", object, file_kind, root_of(MOUNTED)),
            NodeError::NotInVolume,
        ),
        // The same volume id in another cell is another volume.
        (
            below(
                directory,
                "f",
                FileId {
                    cell: CellIndex(2),
                    ..object
                },
                file_kind,
            ),
            NodeError::NotInVolume,
        ),
        (
            crossed(mount, "f", object, file_kind, elsewhere),
            NodeError::NotInVolume,
        ),
    ];
    let len = table.len();
    for (key, error) in cases {
        assert_eq!(
            table.find_or_make(key.clone(), ALICE, 0),
            Err(error),
            "{key:?}"
        );
        assert_eq!(table.len(), len);
    }
}

#[test]
fn a_mount_point_may_lead_to_another_cell() {
    let mut table = table();
    let (_, _, mount) = cell(&mut table);
    let root = FileId {
        cell: CellIndex(2),
        ..root_of(MOUNTED)
    };
    let object = FileId {
        cell: CellIndex(2),
        ..file(MOUNTED, 9)
    };
    let key = crossed(mount, "f", object, ObjectKind::File, root);
    assert!(table.find_or_make(key, ALICE, 0).is_ok());
}

#[test]
fn a_directory_loop_is_refused() {
    let mut table = table();
    let (_, a, _) = cell(&mut table);
    let directory = ObjectKind::Directory;
    let b = table
        .find_or_make(below(a, "b", file(ROOT_CELL, 7), directory), ALICE, 0)
        .unwrap();
    let len = table.len();
    for (object, case) in [
        (file(ROOT_CELL, 7), "itself"),
        (file(ROOT_CELL, 3), "the directory above"),
        (root_of(ROOT_CELL), "the volume's root"),
    ] {
        assert_eq!(
            table.find_or_make(below(b, "back", object, directory), ALICE, 0),
            Err(NodeError::DirectoryCycle),
            "{case}"
        );
    }
    let entry = table.anchor(a).unwrap();
    let root = root_of(ROOT_CELL);
    assert_eq!(
        table.find_or_make(crossed(entry, "self", root, directory, root), ALICE, 0),
        Err(NodeError::DirectoryCycle)
    );
    assert_eq!(table.len(), len);
}

#[test]
fn a_loop_through_the_anchor_is_no_directory_loop() {
    // Volume 200 names, under another name, the mount point it was entered
    // through: volume 100 mounted again inside it.
    let mut table = table();
    let (_, _, mount) = cell(&mut table);
    let root = root_of(ROOT_CELL);
    let key = crossed(
        mount,
        "again",
        file(ROOT_CELL, 5),
        ObjectKind::MountPoint,
        root,
    );
    let again = table.find_or_make(key, ALICE, 0).unwrap();
    assert_eq!(table.check_crossing(mount), Ok(()));
    assert_eq!(table.check_crossing(again), Err(NodeError::MountCycle));
}

#[test]
fn crossing_32_is_allowed_and_33_is_refused() {
    let deepest = u32::try_from(MAX_MOUNT_DEPTH).unwrap();
    let mut table = table();
    let last_allowed = nested_mount(&mut table, deepest - 1);
    assert_eq!(table.check_crossing(last_allowed), Ok(()));
    // The 33rd mount point is looked up, and not entered.
    let refused = nested_mount(&mut table, deepest);
    assert_eq!(
        table.check_crossing(refused),
        Err(NodeError::MountDepthExceeded)
    );
    let root = root_of(MOUNTED);
    let key = crossed(refused, "f", file(MOUNTED, 9), ObjectKind::File, root);
    assert_eq!(
        table.find_or_make(key, ALICE, 0),
        Err(NodeError::MountDepthExceeded)
    );
}

#[test]
fn depth_is_tested_before_a_repeat() {
    // The outermost mount point again, at the deepest crossing allowed and
    // at the one past it.
    let deepest = u32::try_from(MAX_MOUNT_DEPTH).unwrap();
    for (mounts, refusal) in [
        (deepest - 1, NodeError::MountCycle),
        (deepest, NodeError::MountDepthExceeded),
    ] {
        let mut table = table();
        let last = nested_mount(&mut table, mounts - 1);
        let object = file(ROOT_CELL, 5);
        let key = crossed(
            last,
            "again",
            object,
            ObjectKind::MountPoint,
            root_of(ROOT_CELL),
        );
        let again = table.publish(LAYER, key, ALICE).unwrap();
        assert_eq!(table.check_crossing(again), Err(refusal));
        // No root can be shown through it either.
        let bytes = table.bytes();
        assert_eq!(
            table.present(LAYER, again, root_of(MOUNTED), ALICE),
            Err(refusal)
        );
        assert_eq!(table.bytes(), bytes);
    }
}

#[test]
fn only_a_mount_point_or_an_entry_can_be_crossed() {
    let mut table = table();
    let (entry, directory, mount) = cell(&mut table);
    assert_eq!(table.check_crossing(entry), Ok(()));
    assert_eq!(table.check_crossing(mount), Ok(()));
    for node in [DYNAMIC_ROOT, directory] {
        assert_eq!(table.check_crossing(node), Err(NodeError::NotAnAnchor));
    }
    assert_eq!(
        table.check_crossing(NodeId(99)),
        Err(NodeError::UnknownNode)
    );
}

#[test]
fn a_path_of_255_components_is_made_and_of_256_refused() {
    let mut table = table();
    let (_, mut at, _) = cell(&mut table);
    // The entry is component 1 and the directory in its root component 2.
    for component in 3..=u32::from(MAX_PATH_DEPTH) {
        let key = below(
            at,
            "d",
            file(ROOT_CELL, 100 + component),
            ObjectKind::Directory,
        );
        at = table.find_or_make(key, ALICE, 0).unwrap();
    }
    let key = below(at, "f", file(ROOT_CELL, 99), ObjectKind::File);
    assert_eq!(
        table.find_or_make(key, ALICE, 0),
        Err(NodeError::PathDepthExceeded)
    );
}

#[test]
fn the_deepest_leaf_keeps_its_whole_path_and_then_gives_it_up() {
    let mut table = table_of(MAX_NODE_BYTES, 300 * MIN_ACCOUNT_BYTES);
    let (entry, mut at, _) = cell(&mut table);
    // The leaf, component 255, is Bob's; every node above it is Alice's.
    for component in 3..=u32::from(MAX_PATH_DEPTH) {
        let object = file(ROOT_CELL, 100 + component);
        let key = below(at, "d", object, ObjectKind::Directory);
        let last = component == u32::from(MAX_PATH_DEPTH);
        let payer = if last { BOB } else { ALICE };
        at = table.find_or_make(key, payer, 0).unwrap();
    }
    assert!(table.branches.contains(&(ALICE, entry)));
    table.reference(LAYER, at, BOB).unwrap();
    assert!(table.branches.is_empty(), "a held leaf keeps all above it");
    assert!(table.forget(LAYER, at, 1));
    assert!(table.branches.contains(&(ALICE, entry)));
    // Alice has no unheld leaf left once the mount point is gone, so her room
    // is found from the top of the path down to Bob's leaf.
    let budget = table.limits.account_bytes;
    table
        .find_or_make(entry_key("n"), ALICE, budget - SMALL)
        .unwrap();
    assert_eq!(table.len(), 2, "the dynamic root and the new node");
}

#[test]
fn volume_nodes_are_those_of_one_volume_of_one_cell() {
    let mut table = table();
    let (_, directory, mount) = cell(&mut table);
    let inside = table
        .find_or_make(
            crossed(
                mount,
                "f",
                file(MOUNTED, 9),
                ObjectKind::File,
                root_of(MOUNTED),
            ),
            ALICE,
            0,
        )
        .unwrap();
    assert_eq!(table.volume_nodes(CELL, ROOT_CELL), [directory, mount]);
    assert_eq!(table.volume_nodes(CELL, MOUNTED), [inside]);
    assert_eq!(table.volume_nodes(CellIndex(2), MOUNTED), NO_NODES);
}

#[test]
fn a_record_is_charged_once_to_who_first_made_it() {
    let mut table = table();
    let node = entry(&mut table);
    assert_eq!(table.find_or_make(entry_key("c"), BOB, 0), Ok(node));
    assert_eq!(table.charged(ALICE), SMALL);
    assert_eq!(table.charged(BOB), 0);
    // The first account's own release does not move the charge while
    // another party's hold keeps the record.
    table.reference(LAYER, node, ALICE).unwrap();
    table.reference(OTHER_LAYER, node, BOB).unwrap();
    assert!(table.forget(LAYER, node, 1));
    table.remove_unheld();
    assert_eq!(table.charged(ALICE), SMALL);
    assert_eq!(table.charged(BOB), HOLD_BYTES);
    assert!(table.forget(OTHER_LAYER, node, 1));
    assert_eq!(table.remove_unheld(), 1);
    assert_eq!(table.bytes(), RECORD_BYTES);
    assert_eq!(table.charged(ALICE), 0);
    // Nothing is kept for an account that has nothing.
    assert_eq!(table.bytes.by.len(), 1, "the pool alone");
}

#[test]
fn an_account_at_its_budget_is_busy_and_another_is_not() {
    let budget = 2 * MIN_ACCOUNT_BYTES;
    let mut table = table_of(MAX_NODE_BYTES, budget);
    let mut made = 0;
    let refused = loop {
        match table.find_or_make(entry_key(&format!("{made:04}")), ALICE, 0) {
            Ok(node) => table.begin_work(node, ALICE).unwrap(),
            Err(error) => break error,
        }
        made += 1;
    };
    assert_eq!(refused, NodeError::Busy);
    assert_eq!(made, budget / (RECORD_BYTES + 4));
    let (len, bytes) = (table.len(), table.bytes());
    assert_eq!(
        table.find_or_make(entry_key("more"), ALICE, 0),
        Err(NodeError::Busy)
    );
    assert_eq!((table.len(), table.bytes()), (len, bytes));
    assert!(table.find_or_make(entry_key("more"), BOB, 0).is_ok());
}

#[test]
fn a_full_table_removes_every_unheld_record_before_it_refuses() {
    // Room for four names of one octet, one of them held; what is asked for
    // takes the room of all four.
    let bytes = RECORD_BYTES + MIN_ACCOUNT_BYTES.max(4 * SMALL);
    let mut table = table_of(bytes, bytes);
    let [held, _, last] = [("a", ALICE), ("b", BOB), ("c", ALICE)]
        .map(|(text, payer)| table.find_or_make(entry_key(text), payer, 0).unwrap());
    table.begin_work(held, ALICE).unwrap();
    let refused = table.find_or_make(entry_key("e"), BOB, bytes - RECORD_BYTES - SMALL);
    assert_eq!(refused, Err(NodeError::Busy));
    assert_eq!(table.len(), 2, "the dynamic root and the held node");
    assert!(table.key(held).is_some());
    let made = table.find_or_make(entry_key("e"), BOB, 0).unwrap();
    assert!(made > last, "an id is never reused");
}

#[test]
fn an_account_at_its_budget_removes_no_other_accounts_records() {
    let budget = MIN_ACCOUNT_BYTES;
    let mut table = table_of(MAX_NODE_BYTES, budget);
    let bobs = table.find_or_make(entry_key("b"), BOB, 0).unwrap();
    // A branch of Bob's, with a leaf of Alice's below it.
    let leaf = crossed(
        bobs,
        "f",
        file(ROOT_CELL, 9),
        ObjectKind::File,
        root_of(ROOT_CELL),
    );
    let leaf = table.find_or_make(leaf, ALICE, 0).unwrap();
    let other = table.find_or_make(entry_key("other"), BOB, 0).unwrap();
    let refused = table.find_or_make(entry_key("a"), ALICE, budget);
    assert_eq!(refused, Err(NodeError::Busy));
    assert!(table.key(leaf).is_none(), "the account's own goes");
    for node in [bobs, other] {
        assert!(
            table.key(node).is_some(),
            "{node:?} would give Alice nothing"
        );
    }
}

#[test]
fn a_branch_with_something_held_below_it_stays() {
    // Alice has three entries, each with one leaf of Bob's: held, not
    // held, and named for the next node.
    let mut table = table_of(MAX_NODE_BYTES, MIN_ACCOUNT_BYTES.max(3 * SMALL));
    let root = root_of(ROOT_CELL);
    let mut branch = |text| {
        let top = table.find_or_make(entry_key(text), ALICE, 0).unwrap();
        let key = crossed(top, "f", file(ROOT_CELL, 9), ObjectKind::Directory, root);
        (top, table.find_or_make(key, BOB, 0).unwrap())
    };
    let (held, free, parent) = (branch("h"), branch("f"), branch("p"));
    table.begin_work(held.1, ALICE).unwrap();
    let key = below(parent.1, "n", file(ROOT_CELL, 10), ObjectKind::File);
    let refused = table.find_or_make(key, ALICE, table.limits.account_bytes);
    assert_eq!(refused, Err(NodeError::Busy));
    for node in [held.0, held.1, parent.0, parent.1] {
        assert!(table.key(node).is_some(), "{node:?}");
    }
    for node in [free.0, free.1] {
        assert!(table.key(node).is_none(), "{node:?}");
    }
}

#[test]
fn publish_makes_a_node_with_its_reference_or_neither() {
    let budget = 2 * MIN_ACCOUNT_BYTES;
    let mut table = table_of(MAX_NODE_BYTES, budget);
    let first = table.publish(LAYER, entry_key("a"), ALICE).unwrap();
    assert!(table.holds(LAYER, first));
    assert_eq!(table.charged(ALICE), SMALL + HOLD_BYTES);
    // Room is left for a record of this name, one byte short of its hold.
    table.charge(ALICE, budget - 2 * (SMALL + HOLD_BYTES) + 1);
    let (next, bytes) = (table.next_id, table.bytes());
    let refused = table.publish(LAYER, entry_key("b"), ALICE);
    assert_eq!(refused, Err(NodeError::Busy));
    assert_eq!(table.find(&entry_key("b")), None);
    assert_eq!((table.next_id, table.bytes()), (next, bytes));
    // Another account's is charged to it alone.
    let bobs = table.publish(LAYER, entry_key("b"), BOB).unwrap();
    assert!(table.holds(LAYER, bobs));
    assert_eq!(table.charged(BOB), SMALL + HOLD_BYTES);
    // A node that is there gets one reference more.
    assert_eq!(table.publish(LAYER, entry_key("a"), BOB), Ok(first));
    assert!(table.forget(LAYER, first, 2));
    assert!(!table.holds(LAYER, first));
}

/// A table whose own bound is reached before any account's budget: the
/// dynamic root and `records` records with names of one octet fit.
fn full_after(records: u64) -> NodeTable {
    let filler = MIN_ACCOUNT_BYTES;
    let bytes = RECORD_BYTES + filler + records * SMALL;
    let mut table = table_of(bytes, bytes);
    table.charge(Payer::Pool, filler);
    table
}

#[test]
fn in_a_full_table_the_payers_own_records_go_first() {
    // Alice's record comes first in every order but this rule's.
    let mut table = full_after(3);
    let alices = table.find_or_make(entry_key("a"), ALICE, 0).unwrap();
    // Bob's own unheld record goes first, then his branch, with the leaf of
    // Alice's that keeps it.
    let branch = table.find_or_make(entry_key("b"), BOB, 0).unwrap();
    let object = file(ROOT_CELL, 9);
    let leaf = crossed(branch, "f", object, ObjectKind::File, root_of(ROOT_CELL));
    let leaf = table.find_or_make(leaf, ALICE, 0).unwrap();
    let made = table.find_or_make(entry_key("c"), BOB, SMALL).unwrap();
    assert!(table.key(leaf).is_none() && table.key(branch).is_none());
    assert!(table.key(alices).is_some());
    table.find_or_make(entry_key("d"), BOB, SMALL).unwrap();
    assert!(table.key(made).is_none());
    assert!(table.key(alices).is_some());
}

#[test]
fn in_a_full_table_then_whoever_is_charged_most_gives() {
    let carol = Payer::Account(AccountId(3));
    // Whichever of the two has the lesser id.
    for (least, most) in [(ALICE, BOB), (BOB, ALICE)] {
        let mut table = full_after(3);
        let one = table.find_or_make(entry_key("a"), least, 0).unwrap();
        let two = ["b", "c"].map(|text| table.find_or_make(entry_key(text), most, 0).unwrap());
        table.find_or_make(entry_key("d"), carol, 0).unwrap();
        assert!(table.key(one).is_some(), "{most:?} is charged most");
        assert_eq!(two.map(|node| table.key(node).is_some()), [false, true]);
    }
}

#[test]
fn a_branch_that_cannot_go_costs_no_other_account_its_records() {
    // Below a record of Alice's, one of Bob's is held; what sorts before and
    // after it, and what is below that, is not.
    let mut table = table_of(MAX_NODE_BYTES, 8 * MIN_ACCOUNT_BYTES);
    let top = table.publish(LAYER, entry_key("c"), ALICE).unwrap();
    assert!(table.forget(LAYER, top, 1));
    let root = root_of(ROOT_CELL);
    let mut bobs = |text, vnode| {
        let key = crossed(
            top,
            text,
            file(ROOT_CELL, vnode),
            ObjectKind::Directory,
            root,
        );
        let node = table.publish(OTHER_LAYER, key, BOB).unwrap();
        let key = below(node, "n", file(ROOT_CELL, vnode + 1), ObjectKind::File);
        let leaf = table.publish(OTHER_LAYER, key, BOB).unwrap();
        [node, leaf]
    };
    let (first, held, last) = (bobs("a", 10), bobs("m", 20), bobs("z", 30));
    for node in [first, last].concat() {
        assert!(table.forget(OTHER_LAYER, node, 1));
    }
    assert!(table.forget(OTHER_LAYER, held[0], 1));
    let budget = table.limits.account_bytes;
    let ask = |table: &mut NodeTable| table.find_or_make(entry_key("more"), ALICE, budget);
    assert_eq!(ask(&mut table), Err(NodeError::Busy));
    for node in [first, held, last].concat() {
        assert!(table.key(node).is_some(), "{node:?} went for nothing");
    }
    // Once nothing below it is held the branch can go, with all of them.
    assert!(table.forget(OTHER_LAYER, held[1], 1));
    assert_eq!(ask(&mut table), Err(NodeError::Busy));
    assert_eq!(table.len(), 1);
}

#[test]
fn another_accounts_leaf_does_not_keep_an_unheld_parent() {
    let mut table = table_of(MAX_NODE_BYTES, 2 * MIN_ACCOUNT_BYTES);
    let parent = entry(&mut table);
    let root = root_of(ROOT_CELL);
    let leaf = table
        .find_or_make(
            crossed(parent, "f", file(ROOT_CELL, 9), ObjectKind::File, root),
            BOB,
            0,
        )
        .unwrap();
    let per_record = RECORD_BYTES + 4;
    let fit = (2 * MIN_ACCOUNT_BYTES) / per_record;
    for index in 0..fit {
        let node = table
            .find_or_make(entry_key(&format!("{index:04}")), ALICE, 0)
            .unwrap();
        table.begin_work(node, ALICE).unwrap();
    }
    assert!(table.key(leaf).is_none());
    assert!(table.key(parent).is_none());
}

#[test]
fn a_new_node_does_not_push_out_its_own_parent() {
    let bytes = (RECORD_BYTES + SMALL).max(MIN_NODE_BYTES);
    let long = "n".repeat(200);
    let mut table = table_of(bytes, bytes);
    let parent = table.find_or_make(entry_key(&long), ALICE, 0).unwrap();
    let mut index = 0;
    // Fill the room that is left with nodes in the entry's root.
    let error = loop {
        let key = crossed(
            parent,
            &format!("{index:0200}"),
            file(ROOT_CELL, 10 + index),
            ObjectKind::File,
            root_of(ROOT_CELL),
        );
        match table.find_or_make(key, ALICE, 0) {
            Ok(node) => table.begin_work(node, ALICE).unwrap(),
            Err(error) => break error,
        }
        index += 1;
    };
    assert_eq!(error, NodeError::Busy);
    assert!(table.key(parent).is_some());
}

#[test]
fn a_node_named_by_a_held_one_stays_and_goes_after_it() {
    let mut table = table();
    let (entry, directory, mount) = cell(&mut table);
    table.reference(LAYER, directory, ALICE).unwrap();
    assert_eq!(table.remove_unheld(), 1, "the mount point alone");
    assert!(table.key(mount).is_none());
    assert!(table.key(entry).is_some());
    assert!(table.forget(LAYER, directory, 1));
    assert_eq!(table.remove_unheld(), 2);
    assert_eq!(table.len(), 1);
}

#[test]
fn opposite_orders_make_four_nodes_and_leave_none() {
    let mut table = table();
    let entry = entry(&mut table);
    let (p, q) = (file(ROOT_CELL, 3), file(ROOT_CELL, 5));
    let root = root_of(ROOT_CELL);
    let mut held = Vec::new();
    for (outer, inner) in [(p, q), (q, p)] {
        let kind = ObjectKind::Directory;
        let top = table
            .find_or_make(crossed(entry, "x", outer, kind, root), ALICE, 0)
            .unwrap();
        let nested = table
            .find_or_make(below(top, "y", inner, kind), ALICE, 0)
            .unwrap();
        held.extend([top, nested]);
    }
    assert_eq!(table.len(), 6);
    for &node in &held {
        table.reference(LAYER, node, ALICE).unwrap();
    }
    for &node in &held {
        assert!(table.forget(LAYER, node, 1));
    }
    table.remove_unheld();
    assert_eq!(table.len(), 1);
}

#[test]
fn a_hold_is_charged_once_per_binding_and_node() {
    let mut table = table();
    let node = entry(&mut table);
    table.reference(LAYER, node, BOB).unwrap();
    table.reference(LAYER, node, ALICE).unwrap();
    table.open_handle(LAYER, node, ALICE).unwrap();
    table.pin(LAYER, node).unwrap();
    assert_eq!(table.charged(BOB), HOLD_BYTES);
    assert_eq!(table.charged(ALICE), SMALL);
    table.reference(OTHER_LAYER, node, ALICE).unwrap();
    assert_eq!(table.charged(ALICE), SMALL + HOLD_BYTES);
    assert_eq!(table.holders(node), [LAYER, OTHER_LAYER]);
}

#[test]
fn each_kind_of_hold_keeps_the_node_until_all_are_gone() {
    let mut table = table();
    let node = entry(&mut table);
    table.reference(LAYER, node, ALICE).unwrap();
    table.pin(LAYER, node).unwrap();
    table.open_handle(LAYER, node, ALICE).unwrap();
    table.begin_work(node, ALICE).unwrap();
    assert!(table.forget(LAYER, node, 1));
    assert_eq!(table.remove_unheld(), 0, "pinned");
    assert!(table.unpin(LAYER, node));
    assert_eq!(table.remove_unheld(), 0, "open");
    assert!(table.close_handle(LAYER, node));
    assert!(!table.holds(LAYER, node));
    assert_eq!(table.remove_unheld(), 0, "at work");
    assert!(table.end_work(node, ALICE));
    assert_eq!(table.remove_unheld(), 1);
}

#[test]
fn a_forget_of_more_than_is_held_drops_all_and_says_so() {
    let mut table = table();
    let node = entry(&mut table);
    for _ in 0..3 {
        table.reference(LAYER, node, ALICE).unwrap();
    }
    assert!(table.forget(LAYER, node, 1));
    assert!(!table.forget(LAYER, node, 3));
    assert!(!table.holds(LAYER, node));
    assert!(!table.forget(LAYER, node, 1));
    assert_eq!(table.charged(ALICE), SMALL);
}

#[test]
fn a_release_of_what_is_not_held_changes_nothing() {
    let mut table = table();
    let node = entry(&mut table);
    table.reference(LAYER, node, ALICE).unwrap();
    assert!(!table.unpin(LAYER, node));
    assert!(!table.close_handle(LAYER, node));
    assert!(!table.end_work(node, ALICE));
    // A forget of none is refused too, for a node the binding does not hold.
    for count in [0, 1] {
        assert!(!table.forget(OTHER_LAYER, node, count));
        assert!(!table.forget(LAYER, NodeId(99), count));
    }
    assert!(table.forget(LAYER, node, 0));
    assert!(table.holds(LAYER, node));
    assert!(
        table.forget(LAYER, node, 1),
        "the reference was still there"
    );
}

#[test]
fn a_pin_needs_a_held_node_and_takes_no_bytes() {
    let mut table = table();
    let node = entry(&mut table);
    assert_eq!(table.pin(LAYER, node), Err(NodeError::NotHeld));
    table.reference(LAYER, node, ALICE).unwrap();
    let bytes = table.bytes();
    table.pin(LAYER, node).unwrap();
    assert_eq!(table.bytes(), bytes);
}

/// `count` entry nodes, each held by `binding` for `payer`.
fn held_entries(
    table: &mut NodeTable,
    binding: BindingId,
    payer: Payer,
    count: usize,
) -> Vec<NodeId> {
    (0..count)
        .map(|index| table.publish(binding, entry_key(&format!("{index}")), payer))
        .collect::<Result<_, _>>()
        .unwrap()
}

#[test]
fn a_node_counts_once_however_often_a_binding_pins_it() {
    let mut table = table();
    let nodes = held_entries(&mut table, LAYER, ALICE, 7);
    // Far more pins than either limit, on one node.
    for _ in 0..20 {
        table.pin(LAYER, nodes[0]).unwrap();
    }
    assert_eq!((table.pins.all, table.pins.of(ALICE)), (1, 1));
    for &node in &nodes[1..6] {
        table.pin(LAYER, node).unwrap();
    }
    assert_eq!(table.pin(LAYER, nodes[6]), Err(NodeError::Busy));
    table.pin(LAYER, nodes[0]).unwrap();
    // The last unpin alone gives the place back, and one more is refused.
    for _ in 0..20 {
        assert!(table.unpin(LAYER, nodes[0]));
    }
    assert_eq!(table.pin(LAYER, nodes[6]), Err(NodeError::Busy));
    assert!(table.unpin(LAYER, nodes[0]));
    assert!(!table.unpin(LAYER, nodes[0]));
    assert_eq!(table.pins.of(ALICE), 5);
    table.pin(LAYER, nodes[6]).unwrap();
}

#[test]
fn a_pin_counts_for_the_payer_of_the_hold_until_the_hold_ends() {
    let mut table = table();
    let node = entry(&mut table);
    table.reference(LAYER, node, ALICE).unwrap();
    table.reference(LAYER, node, BOB).unwrap();
    // One reference goes; the other keeps the hold, and Alice pays for it.
    assert!(table.forget(LAYER, node, 1));
    table.pin(LAYER, node).unwrap();
    table.pin(LAYER, node).unwrap();
    assert_eq!((table.pins.of(ALICE), table.pins.of(BOB)), (1, 0));
    assert_eq!(table.charged(ALICE), SMALL + HOLD_BYTES);
    table.release_binding(LAYER);
    assert_eq!(table.pins.all, 0);
    // The next hold is Bob's, and so is its pin.
    table.reference(LAYER, node, BOB).unwrap();
    table.pin(LAYER, node).unwrap();
    assert_eq!((table.pins.of(ALICE), table.pins.of(BOB)), (0, 1));
}

#[test]
fn pins_in_all_are_bounded_and_given_back() {
    let mut table = table();
    let alices = held_entries(&mut table, LAYER, ALICE, 6);
    let bobs = held_entries(&mut table, OTHER_LAYER, BOB, 6);
    assert_eq!(alices, bobs, "one node counts for each binding");
    for &node in &alices {
        table.pin(LAYER, node).unwrap();
    }
    for &node in &bobs[..2] {
        table.pin(OTHER_LAYER, node).unwrap();
    }
    assert_eq!(table.pins.all, 8);
    assert_eq!(table.pin(OTHER_LAYER, bobs[2]), Err(NodeError::Busy));
    assert!(table.unpin(LAYER, alices[0]));
    table.pin(OTHER_LAYER, bobs[2]).unwrap();
    // A binding that goes gives all its pins back.
    table.release_binding(LAYER);
    assert_eq!((table.pins.all, table.pins.of(BOB)), (3, 3));
}

#[test]
fn one_accounts_pins_leave_room_for_anothers() {
    let mut table = table();
    let alices = held_entries(&mut table, LAYER, ALICE, 7);
    let bobs = held_entries(&mut table, OTHER_LAYER, BOB, 1);
    for &node in &alices[..6] {
        table.pin(LAYER, node).unwrap();
    }
    assert_eq!(table.pin(LAYER, alices[6]), Err(NodeError::Busy));
    table.pin(OTHER_LAYER, bobs[0]).unwrap();
}

#[test]
fn pins_on_the_dynamic_root_count_for_nobody() {
    let mut table = table();
    (table.limits.pins, table.limits.account_pins) = (0, 0);
    assert_eq!(table.pin(LAYER, DYNAMIC_ROOT), Err(NodeError::NotHeld));
    for (binding, payer) in [(LAYER, Payer::Pool), (OTHER_LAYER, ALICE)] {
        table.reference(binding, DYNAMIC_ROOT, payer).unwrap();
        for _ in 0..3 {
            table.pin(binding, DYNAMIC_ROOT).unwrap();
        }
        assert_eq!(table.pins.all, 0, "{payer:?}");
    }
    assert!(table.unpin(LAYER, DYNAMIC_ROOT));
    table.release_binding(LAYER);
    table.release_binding(OTHER_LAYER);
    assert_eq!(table.pins.all, 0);
    assert!(table.key(DYNAMIC_ROOT).is_some());
}

#[test]
fn the_pool_pays_for_no_node_but_the_dynamic_root() {
    let mut table = table();
    let (entry, directory, mount) = cell(&mut table);
    let root = root_of(ROOT_CELL);
    table.reference(LAYER, entry, ALICE).unwrap();
    let state = |table: &NodeTable| {
        let amounts = (table.len(), table.bytes(), table.next_id);
        (amounts, table.pins.all, table.work.all)
    };
    let before = state(&table);
    let refused = Err(NodeError::PoolNotPayer);
    // The first is held already, by an account.
    for node in [entry, directory, mount, NodeId(99)] {
        assert_eq!(table.reference(LAYER, node, Payer::Pool), refused);
        assert_eq!(table.open_handle(LAYER, node, Payer::Pool), refused);
        assert_eq!(table.begin_work(node, Payer::Pool), refused);
        assert_eq!(table.present(LAYER, node, root, Payer::Pool), refused);
    }
    for text in ["c", "new"] {
        let made = table.publish(LAYER, entry_key(text), Payer::Pool);
        assert_eq!(made, Err(NodeError::PoolNotPayer));
    }
    // So no hold of the pool's is there to pin.
    assert_eq!(table.pin(LAYER, directory), Err(NodeError::NotHeld));
    assert_eq!(state(&table), before);
    assert!(table.forget(LAYER, entry, 1));
    assert!(!table.holds(LAYER, entry), "one reference, as before");
    let made = table.publish(LAYER, NodeKey::DynamicRoot, Payer::Pool);
    assert_eq!(made, Ok(DYNAMIC_ROOT));
}

#[test]
fn requests_at_work_are_bounded_per_account_and_in_all() {
    let mut table = table();
    (table.limits.work, table.limits.account_work) = (3, 2);
    let (node, directory, _) = cell(&mut table);
    let bytes = table.bytes();
    table.begin_work(node, ALICE).unwrap();
    table.begin_work(directory, ALICE).unwrap();
    assert_eq!(table.begin_work(node, ALICE), Err(NodeError::Busy));
    table.begin_work(node, BOB).unwrap();
    assert_eq!(table.begin_work(node, BOB), Err(NodeError::Busy));
    let root = DYNAMIC_ROOT;
    assert_eq!(table.begin_work(root, Payer::Pool), Err(NodeError::Busy));
    assert_eq!(table.bytes(), bytes);
    // Only who has a hold on the node can end one, and that makes room.
    assert!(!table.end_work(directory, BOB));
    assert!(!table.end_work(root, Payer::Pool));
    assert!(table.end_work(node, ALICE));
    assert!(!table.end_work(node, ALICE));
    table.begin_work(root, Payer::Pool).unwrap();
    assert!(table.end_work(directory, ALICE));
    assert!(table.end_work(node, BOB));
    // The pool may take all of them.
    for _ in 0..2 {
        table.begin_work(root, Payer::Pool).unwrap();
    }
    assert_eq!(table.begin_work(node, BOB), Err(NodeError::Busy));
}

#[test]
fn a_hold_on_a_node_that_is_not_there_is_refused() {
    let mut table = table();
    let node = NodeId(99);
    let unknown = Err(NodeError::UnknownNode);
    assert_eq!(table.reference(LAYER, node, ALICE), unknown);
    assert_eq!(table.open_handle(LAYER, node, ALICE), unknown);
    assert_eq!(table.begin_work(node, ALICE), unknown);
    assert!(!table.end_work(node, ALICE));
    assert_eq!(table.bytes(), RECORD_BYTES);
    assert_eq!((table.work.all, table.workers.len()), (0, 0));
}

#[test]
fn a_count_at_its_maximum_is_busy() {
    let mut table = table();
    let node = entry(&mut table);
    table.reference(LAYER, node, ALICE).unwrap();
    table.begin_work(node, ALICE).unwrap();
    table.holds.get_mut(&(node, LAYER)).unwrap().fill();
    table.records.get_mut(&node).unwrap().work = u32::MAX;
    assert_eq!(table.reference(LAYER, node, ALICE), Err(NodeError::Busy));
    assert_eq!(table.open_handle(LAYER, node, ALICE), Err(NodeError::Busy));
    assert_eq!(table.pin(LAYER, node), Err(NodeError::Busy));
    assert_eq!(table.begin_work(node, ALICE), Err(NodeError::Busy));
}

#[test]
fn making_room_leaves_a_full_count_of_work_as_it_is() {
    let budget = MIN_ACCOUNT_BYTES;
    let mut table = table_of(MAX_NODE_BYTES, budget);
    let node = table.find_or_make(entry_key("c"), BOB, 0).unwrap();
    let unheld = table.find_or_make(entry_key("a"), ALICE, 0).unwrap();
    table.begin_work(node, BOB).unwrap();
    table.records.get_mut(&node).unwrap().work = u32::MAX;
    table.charge(ALICE, budget - SMALL);
    table.reference(LAYER, node, ALICE).unwrap();
    assert!(table.key(unheld).is_none(), "room was made");
    assert_eq!(table.records[&node].work, u32::MAX);
}

#[test]
fn a_full_count_is_refused_before_anything_is_removed() {
    let budget = MIN_ACCOUNT_BYTES;
    let mut table = table_of(MAX_NODE_BYTES, budget);
    let node = table.find_or_make(entry_key("c"), BOB, 0).unwrap();
    let unheld = table.find_or_make(entry_key("a"), ALICE, 0).unwrap();
    let record = table.records.get_mut(&node).unwrap();
    (record.named_by, record.bindings) = (u32::MAX, u32::MAX);
    let object = file(ROOT_CELL, 9);
    let key = crossed(node, "f", object, ObjectKind::File, root_of(ROOT_CELL));
    // Each would need the room the unheld record takes.
    assert_eq!(
        table.find_or_make(key, ALICE, budget - SMALL),
        Err(NodeError::Busy)
    );
    table.charge(ALICE, budget - SMALL);
    assert_eq!(table.reference(LAYER, node, ALICE), Err(NodeError::Busy));
    assert!(table.key(unheld).is_some());
}

#[test]
fn release_binding_ends_that_bindings_holds_alone() {
    let mut table = table();
    let (entry, directory, _) = cell(&mut table);
    table.reference(LAYER, directory, ALICE).unwrap();
    table.open_handle(LAYER, entry, ALICE).unwrap();
    table.reference(OTHER_LAYER, entry, ALICE).unwrap();
    table.release_binding(LAYER);
    assert!(!table.holds(LAYER, directory));
    assert_eq!(table.holders(entry), [OTHER_LAYER]);
    table.remove_unheld();
    assert!(table.key(directory).is_none());
    assert!(table.key(entry).is_some());
}

#[test]
fn a_hold_without_room_is_busy_and_keeps_the_node() {
    let budget = MIN_ACCOUNT_BYTES;
    let mut table = table_of(MAX_NODE_BYTES, budget);
    let node = entry(&mut table);
    table.charge(ALICE, budget - SMALL);
    // The node is the one record that could go, and it is what is held.
    assert_eq!(table.reference(LAYER, node, ALICE), Err(NodeError::Busy));
    assert_eq!(table.open_handle(LAYER, node, ALICE), Err(NodeError::Busy));
    assert!(table.key(node).is_some());
    assert!(!table.holds(LAYER, node));
    table.discharge(ALICE, HOLD_BYTES);
    table.reference(LAYER, node, ALICE).unwrap();
    // A release needs no room and makes some.
    assert_eq!(
        table.reference(OTHER_LAYER, node, ALICE),
        Err(NodeError::Busy)
    );
    assert!(table.forget(LAYER, node, 1));
    table.reference(OTHER_LAYER, node, ALICE).unwrap();
}

#[test]
fn a_presentation_without_room_is_busy() {
    let budget = MIN_ACCOUNT_BYTES;
    let mut table = table_of(MAX_NODE_BYTES, budget);
    let node = table.publish(LAYER, entry_key("c"), ALICE).unwrap();
    let root = root_of(ROOT_CELL);
    table.charge(
        ALICE,
        budget - table.charged(ALICE) - PRESENTATION_BYTES + 1,
    );
    assert_eq!(
        table.present(LAYER, node, root, ALICE),
        Err(NodeError::Busy)
    );
    assert_eq!(table.showing(&root), NOT_SHOWN);
    table.discharge(ALICE, 1);
    table.present(LAYER, node, root, ALICE).unwrap();
    assert_eq!(table.charged(ALICE), budget);
}

#[test]
fn the_pool_is_bounded_by_the_table_alone() {
    let mut table = table_of(MIN_NODE_BYTES, MIN_ACCOUNT_BYTES);
    // The pool's charge passes an account's budget before the table's.
    table.charge(Payer::Pool, MIN_NODE_BYTES - table.bytes() - HOLD_BYTES);
    table.reference(LAYER, DYNAMIC_ROOT, Payer::Pool).unwrap();
    assert!(table.charged(Payer::Pool) > MIN_ACCOUNT_BYTES);
    assert_eq!(
        table.reference(OTHER_LAYER, DYNAMIC_ROOT, Payer::Pool),
        Err(NodeError::Busy)
    );
}

#[test]
fn a_presentation_leads_from_the_root_and_the_volume_to_the_node() {
    let mut table = table();
    let (entry, _, mount) = cell(&mut table);
    let root = root_of(MOUNTED);
    table.reference(LAYER, mount, ALICE).unwrap();
    table.reference(LAYER, entry, ALICE).unwrap();
    table.reference(OTHER_LAYER, mount, ALICE).unwrap();
    table.present(LAYER, mount, root, ALICE).unwrap();
    table.present(OTHER_LAYER, mount, root, ALICE).unwrap();
    table
        .present(LAYER, entry, root_of(ROOT_CELL), ALICE)
        .unwrap();
    assert_eq!(table.showing(&root), [(mount, LAYER), (mount, OTHER_LAYER)]);
    assert_eq!(table.volume_showing(CELL, ROOT_CELL), [(entry, LAYER)]);
    assert_eq!(table.volume_showing(CellIndex(2), ROOT_CELL), NOT_SHOWN);
    assert_eq!(table.aliases(&root), NO_NODES, "a root has no node");
}

#[test]
fn a_volumes_presentations_are_each_node_and_binding_once_in_order() {
    // Two roots of one volume id, as after a restore: the later node shows
    // both, the earlier one the greater.
    let mut table = table();
    let (entry, _, mount) = cell(&mut table);
    let old = root_of(ROOT_CELL);
    let new = FileId {
        uniquifier: Uniquifier(2),
        ..old
    };
    for (node, root) in [(mount, old), (entry, new), (mount, new)] {
        table.reference(LAYER, node, ALICE).unwrap();
        table.present(LAYER, node, root, ALICE).unwrap();
    }
    assert_eq!(
        table.volume_showing(CELL, ROOT_CELL),
        [(entry, LAYER), (mount, LAYER)]
    );
    assert_eq!(table.showing(&old), [(mount, LAYER)]);
}

#[test]
fn a_presentation_is_made_once_and_ends_when_the_binding_lets_go() {
    let mut table = table();
    let (_, _, mount) = cell(&mut table);
    let (old, new) = (root_of(MOUNTED), root_of(VolumeId(201)));
    table.reference(LAYER, mount, ALICE).unwrap();
    table.reference(OTHER_LAYER, mount, ALICE).unwrap();
    table.open_handle(LAYER, mount, ALICE).unwrap();
    for root in [old, old, new] {
        table.present(LAYER, mount, root, BOB).unwrap();
    }
    table.present(OTHER_LAYER, mount, old, ALICE).unwrap();
    assert_eq!(table.charged(BOB), 2 * PRESENTATION_BYTES);
    // The open handle keeps both, the older root's too.
    assert!(table.forget(LAYER, mount, 1));
    assert_eq!(table.showing(&new), [(mount, LAYER)]);
    assert!(table.showing(&old).contains(&(mount, LAYER)));
    assert!(table.close_handle(LAYER, mount));
    assert_eq!(table.showing(&new), NOT_SHOWN);
    assert_eq!(table.showing(&old), [(mount, OTHER_LAYER)]);
    assert_eq!(table.charged(BOB), 0);
}

#[test]
fn a_presentation_that_cannot_be_is_refused() {
    let mut table = table();
    let (entry, directory, mount) = cell(&mut table);
    let root = root_of(MOUNTED);
    table.reference(LAYER, directory, ALICE).unwrap();
    table.reference(LAYER, entry, ALICE).unwrap();
    let elsewhere = FileId {
        cell: CellIndex(2),
        ..root
    };
    for (node, shown, error) in [
        (NodeId(99), root, NodeError::UnknownNode),
        (directory, root, NodeError::NotAnAnchor),
        (mount, root, NodeError::NotHeld),
        (entry, elsewhere, NodeError::CellMismatch),
        (entry, file(VolumeId(0), 1), NodeError::VersionAbsent),
    ] {
        assert_eq!(table.present(LAYER, node, shown, ALICE), Err(error));
    }
}

#[test]
fn ids_are_refused_once_exhausted() {
    let mut table = table();
    table.next_id = Some(u64::MAX);
    let last = entry(&mut table);
    assert_eq!(last, NodeId(u64::MAX));
    assert_eq!(
        table.find_or_make(entry_key("z"), ALICE, 0),
        Err(NodeError::IdsExhausted)
    );
    assert_eq!(table.find_or_make(entry_key("c"), ALICE, 0), Ok(last));
}
