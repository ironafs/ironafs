// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The node table against a reference model, over random operation
//! sequences and over every short sequence of a small domain.
//!
//! The model keeps every node the table returned with its key, and every
//! hold and presentation, in plain lists, and works each answer out from
//! them by walking whole paths (ADR 0004, C11; namespace specification,
//! 5.6.1, 5.6.2, point 6, and 5.6.4, point 2). After every operation:
//! - the answer is the model's, the exact refusal included; busy is
//!   expected exactly when what is held, with what the operation needs,
//!   passes a budget;
//! - an id returned for a new key is larger than every id before it;
//! - every node that something holds, and every node above it, is in the
//!   table; after a refusal for want of room in the table nothing else is,
//!   and after one for want of room in an account's budget, nothing else
//!   that the account is charged for;
//! - where the table has room, no account's need removes a record that is
//!   neither charged to it nor below one that is and can go; where it has
//!   none, not while the account has one that can go;
//! - the reverse index, the presentations, the parents, the anchors, the
//!   crossings refused and the charges are those of the nodes in the table.

use std::collections::{BTreeMap, BTreeSet};

use ironafs_cache::{
    AccountId, CellIndex, DYNAMIC_ROOT, FileId, HOLD_BYTES, Limits, MIN_ACCOUNT_BYTES,
    MIN_NODE_BYTES, NodeError, NodeKey, NodeTable, ObjectKind, PRESENTATION_BYTES, PathKind, Payer,
    RECORD_BYTES, Uniquifier,
};
use ironafs_test_support::{Exhaustive, Property, Source};
use ironafs_vfs::{BindingId, Name, NodeId};

use crate::fixture::file;

/// The operations' kinds, for counting what a run exercised.
const KINDS: usize = 13;

/// One operation; indices pick among the nodes in the table when it runs.
#[derive(Clone, Copy, Debug)]
enum Op {
    /// A reply that names an entry node.
    Entry {
        binding: u64,
        name: u8,
        cell: u32,
        payer: u64,
    },
    /// A reply that names an object found in the node picked.
    Object {
        found: Target,
        name: u8,
        vnode: u32,
        kind: ObjectKind,
        /// The root crossed into, where the parent is crossed.
        root: u32,
        fault: Fault,
        payer: u64,
    },
    Reference(Target, u64),
    Forget(Target, u64),
    Open(Target, u64),
    Close(Target),
    Pin(Target),
    Unpin(Target),
    BeginWork {
        pick: usize,
        payer: u64,
    },
    EndWork {
        pick: usize,
        payer: u64,
    },
    Present(Target, u32, u64),
    Release {
        binding: u64,
    },
    RemoveUnheld,
}

/// What is wrong with an object's key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Fault {
    None,
    /// The parent is crossed if and only if it cannot be.
    Crossing,
    /// The object is in another volume than its directory.
    Volume,
}

/// A binding and a node to pick.
#[derive(Clone, Copy, Debug)]
struct Target {
    binding: u64,
    pick: usize,
}

#[derive(Debug)]
struct Case {
    limits: Limits,
    ops: Vec<Op>,
}

/// What the operations are drawn from: the greatest value of each part.
#[derive(Clone, Copy)]
struct Domain {
    picks: usize,
    bindings: u64,
    names: u64,
    vnodes: u64,
    roots: u64,
    /// The payers drawn; 0 is the pool.
    payers: (u64, u64),
    /// How many extra shares of the operations make an object.
    more_objects: usize,
    /// How many draws of an object's key there are: from the second on, one
    /// for each fault, and the rest right.
    faults: u64,
}

fn small(source: &mut Source, greatest: u64) -> u32 {
    u32::try_from(source.u64_in(1..=greatest)).unwrap()
}

fn payer(source: &mut Source, domain: Domain) -> u64 {
    source.u64_in(domain.payers.0..=domain.payers.1)
}

fn target(source: &mut Source, domain: Domain) -> Target {
    Target {
        binding: source.u64_in(1..=domain.bindings),
        pick: source.usize_in(0..=domain.picks),
    }
}

fn object(source: &mut Source, domain: Domain) -> Op {
    Op::Object {
        found: target(source, domain),
        name: u8::try_from(small(source, domain.names)).unwrap(),
        vnode: small(source, domain.vnodes),
        kind: match source.usize_in(0..=2) {
            0 => ObjectKind::Directory,
            1 => ObjectKind::MountPoint,
            _ => ObjectKind::File,
        },
        root: small(source, domain.roots),
        fault: match source.u64_in(1..=domain.faults) {
            2 => Fault::Crossing,
            3 => Fault::Volume,
            _ => Fault::None,
        },
        payer: payer(source, domain),
    }
}

fn op(source: &mut Source, domain: Domain) -> Op {
    let which = source.usize_in(0..=KINDS - 1 + domain.more_objects);
    let target = |source: &mut Source| target(source, domain);
    let payer = |source: &mut Source| payer(source, domain);
    match which {
        0 => Op::Entry {
            binding: source.u64_in(1..=domain.bindings),
            name: u8::try_from(small(source, domain.names)).unwrap(),
            cell: small(source, 2),
            payer: payer(source),
        },
        2 => Op::Reference(target(source), payer(source)),
        3 => Op::Forget(target(source), source.u64_in(0..=2)),
        4 => Op::Open(target(source), payer(source)),
        5 => Op::Close(target(source)),
        6 => Op::Pin(target(source)),
        7 => Op::Unpin(target(source)),
        8 => Op::BeginWork {
            pick: source.usize_in(0..=domain.picks),
            payer: payer(source),
        },
        9 => Op::EndWork {
            pick: source.usize_in(0..=domain.picks),
            payer: payer(source),
        },
        10 => Op::Present(target(source), small(source, domain.roots), payer(source)),
        11 => Op::Release {
            binding: source.u64_in(1..=domain.bindings),
        },
        12 => Op::RemoveUnheld,
        _ => object(source, domain),
    }
}

impl Op {
    fn index(self) -> usize {
        match self {
            Self::Entry { .. } => 0,
            Self::Object { .. } => 1,
            Self::Reference(..) => 2,
            Self::Forget(..) => 3,
            Self::Open(..) => 4,
            Self::Close(..) => 5,
            Self::Pin(..) => 6,
            Self::Unpin(..) => 7,
            Self::BeginWork { .. } => 8,
            Self::EndWork { .. } => 9,
            Self::Present(..) => 10,
            Self::Release { .. } => 11,
            Self::RemoveUnheld => 12,
        }
    }
}

fn payer_of(id: u64) -> Payer {
    if id == 0 {
        Payer::Pool
    } else {
        Payer::Account(AccountId(id))
    }
}

/// A name whose length is its number.
fn name(number: u8) -> Name {
    Name::new(&vec![b'n'; usize::from(number)]).unwrap()
}

/// The domain's volume roots: 1 in volume 1, 2 and 3 both in volume 2, as
/// before and after a restore.
fn root_of(number: u32) -> FileId {
    FileId {
        uniquifier: Uniquifier(1 + number / 3),
        ..file(number.min(2), 1)
    }
}

/// References, handles and pins of a binding on a node, and who pays.
#[derive(Clone, Copy, Debug)]
struct Held {
    references: u64,
    handles: u64,
    pins: u64,
    payer: Payer,
}

#[derive(Clone, Debug)]
struct Node {
    id: NodeId,
    key: NodeKey,
    payer: Payer,
}

struct Model {
    limits: Limits,
    /// The nodes in the table, in id order.
    nodes: Vec<Node>,
    largest: NodeId,
    held: BTreeMap<(BindingId, NodeId), Held>,
    work: BTreeMap<(NodeId, Payer), u64>,
    shown: BTreeMap<(FileId, NodeId, BindingId), Payer>,
}

fn parent_of(key: &NodeKey) -> Option<NodeId> {
    match key {
        NodeKey::DynamicRoot => None,
        NodeKey::Entry { .. } => Some(DYNAMIC_ROOT),
        NodeKey::Object { parent, .. } => Some(*parent),
    }
}

fn crossed_root(key: &NodeKey) -> Option<FileId> {
    match key {
        NodeKey::Object { crossed, .. } => *crossed,
        NodeKey::DynamicRoot | NodeKey::Entry { .. } => None,
    }
}

fn is_kind(key: &NodeKey, wanted: ObjectKind) -> bool {
    matches!(key, NodeKey::Object { kind, .. } if *kind == wanted)
}

fn record_cost(key: &NodeKey) -> u64 {
    let length = match key {
        NodeKey::DynamicRoot => 0,
        NodeKey::Entry { name, .. } | NodeKey::Object { name, .. } => name.as_bytes().len(),
    };
    RECORD_BYTES + length as u64
}

impl Model {
    fn new(limits: Limits) -> Self {
        Self {
            limits,
            nodes: vec![Node {
                id: DYNAMIC_ROOT,
                key: NodeKey::DynamicRoot,
                payer: Payer::Pool,
            }],
            largest: DYNAMIC_ROOT,
            held: BTreeMap::new(),
            work: BTreeMap::new(),
            shown: BTreeMap::new(),
        }
    }

    fn pick(&self, index: usize) -> &Node {
        &self.nodes[index % self.nodes.len()]
    }

    fn node(&self, id: NodeId) -> &Node {
        self.nodes.iter().find(|node| node.id == id).unwrap()
    }

    fn key(&self, id: NodeId) -> &NodeKey {
        &self.node(id).key
    }

    /// The keys from `id` up to the dynamic root, `id` first.
    fn path(&self, id: NodeId) -> Vec<(NodeId, &NodeKey)> {
        let mut path = vec![(id, self.key(id))];
        while let Some(parent) = path.last().and_then(|(_, key)| parent_of(key)) {
            path.push((parent, self.key(parent)));
        }
        path
    }

    /// The node the volume `id` stands in was entered through.
    fn anchor(&self, id: NodeId) -> Option<NodeId> {
        self.path(id)
            .iter()
            .find(|(_, key)| crossed_root(key).is_some())
            .and_then(|(_, key)| parent_of(key))
    }

    /// The mount points crossed to reach `id`.
    fn chain(&self, id: NodeId) -> Vec<FileId> {
        self.path(id)
            .iter()
            .filter(|(_, key)| crossed_root(key).is_some())
            .filter_map(|(_, key)| self.key(parent_of(key)?).object())
            .collect()
    }

    /// Why the volume behind `id` may not be entered, if so.
    fn crossing(&self, id: NodeId) -> Result<(), NodeError> {
        let key = self.key(id);
        if matches!(key, NodeKey::Entry { .. }) {
            return Ok(());
        }
        let mount = key.object();
        match mount.filter(|_| is_kind(key, ObjectKind::MountPoint)) {
            None => Err(NodeError::NotAnAnchor),
            Some(mount) if self.chain(id).contains(&mount) => Err(NodeError::MountCycle),
            Some(_) => Ok(()),
        }
    }

    /// Why `root` cannot be the root behind `id`, if so.
    fn root_refusal(&self, id: NodeId, root: &FileId) -> Result<(), NodeError> {
        match self.key(id) {
            NodeKey::Entry { cell, .. } if *cell != root.cell => Err(NodeError::CellMismatch),
            NodeKey::Entry { .. } => Ok(()),
            key if is_kind(key, ObjectKind::MountPoint) => Ok(()),
            _ => Err(NodeError::NotAnAnchor),
        }
    }

    /// Why a node with `key` may not be, if so.
    fn refusal(&self, key: &NodeKey) -> Option<NodeError> {
        let NodeKey::Object {
            parent,
            object,
            crossed,
            ..
        } = key
        else {
            return None;
        };
        let above = self.key(*parent);
        let volume = |id: &FileId| (id.cell, id.volume);
        let Some(root) = crossed else {
            if !is_kind(above, ObjectKind::Directory) {
                return Some(NodeError::NotADirectory);
            }
            if above.object().as_ref().map(volume) != Some(volume(object)) {
                return Some(NodeError::NotInVolume);
            }
            let anchor = self.anchor(*parent);
            let looped = self
                .path(*parent)
                .iter()
                .take_while(|(id, _)| Some(*id) != anchor)
                .any(|(_, key)| {
                    key.object() == Some(*object) || crossed_root(key) == Some(*object)
                });
            return looped.then_some(NodeError::DirectoryCycle);
        };
        if let Err(error) = self.root_refusal(*parent, root) {
            return Some(error);
        }
        if volume(object) != volume(root) {
            return Some(NodeError::NotInVolume);
        }
        if let Err(error) = self.crossing(*parent) {
            return Some(error);
        }
        (object == root).then_some(NodeError::DirectoryCycle)
    }

    /// The nodes something holds, `also`, and every node above them.
    fn kept(&self, also: Option<NodeId>) -> BTreeSet<NodeId> {
        self.held
            .keys()
            .map(|&(_, id)| id)
            .chain(self.work.keys().map(|&(id, _)| id))
            .chain(also)
            .chain([DYNAMIC_ROOT])
            .flat_map(|id| self.path(id).into_iter().map(|(id, _)| id))
            .collect()
    }

    /// The bytes charged for the nodes of `nodes`, and for every hold and
    /// presentation: in all, and to `payer`.
    fn charges(&self, nodes: &BTreeSet<NodeId>, payer: Payer) -> (u64, u64) {
        let records = self
            .nodes
            .iter()
            .filter(|node| nodes.contains(&node.id))
            .map(|node| (node.payer, record_cost(&node.key)));
        let holds = self.held.values().map(|held| (held.payer, HOLD_BYTES));
        let shown = self.shown.values().map(|&by| (by, PRESENTATION_BYTES));
        let mut totals = (0, 0);
        for (by, cost) in records.chain(holds).chain(shown) {
            totals.0 += cost;
            if by == payer {
                totals.1 += cost;
            }
        }
        totals
    }

    /// Whether `cost` more fits once everything but what is held, and
    /// `also`, is gone.
    fn fits(&self, payer: Payer, cost: u64, also: Option<NodeId>) -> bool {
        let (all, _) = self.charges(&self.kept(also), payer);
        all + cost <= self.limits.bytes && self.fits_account(payer, cost, also)
    }

    /// The same for the budget of `payer` alone; the pool has none.
    fn fits_account(&self, payer: Payer, cost: u64, also: Option<NodeId>) -> bool {
        let (_, own) = self.charges(&self.kept(also), payer);
        payer == Payer::Pool || own + cost <= self.limits.account_bytes
    }

    /// Whether one more of what `counts` lists, who it counts for and how
    /// many, is within `all` and, for an account, within `account`.
    fn one_more(
        counts: impl Iterator<Item = (Payer, u64)>,
        payer: Payer,
        (all, account): (u64, u64),
    ) -> bool {
        let (mut total, mut own) = (0, 0);
        for (by, count) in counts {
            total += count;
            own += if by == payer { count } else { 0 };
        }
        total < all && (payer == Payer::Pool || own < account)
    }

    /// Drops what `binding` has on `id` if no count is left.
    fn settle(&mut self, binding: BindingId, id: NodeId) {
        let gone = self
            .held
            .get(&(binding, id))
            .is_some_and(|held| held.references + held.handles + held.pins == 0);
        if gone {
            self.let_go(binding, id);
        }
    }

    /// What `binding` holds on `id`, charged to `payer` if it is new.
    fn hold(&mut self, binding: BindingId, id: NodeId, payer: Payer) -> &mut Held {
        self.held.entry((binding, id)).or_insert(Held {
            references: 0,
            handles: 0,
            pins: 0,
            payer,
        })
    }

    fn let_go(&mut self, binding: BindingId, id: NodeId) {
        self.held.remove(&(binding, id));
        self.shown
            .retain(|&(_, node, by), _| (by, node) != (binding, id));
    }

    /// Forgets the nodes the table removed, after checking that it might.
    fn follow(&mut self, table: &NodeTable) -> Result<(), String> {
        if let Some(lost) = self.kept(None).iter().find(|id| table.key(**id).is_none()) {
            return Err(format!("{lost:?} is held and gone"));
        }
        self.nodes.retain(|node| table.key(node.id).is_some());
        Ok(())
    }

    /// Checks what an operation on `about` that needed `cost` bytes of
    /// `payer`'s removed, before the model follows it: enough before a
    /// refusal for want of room, and no other account's records for nothing.
    fn check_removed(
        &self,
        table: &NodeTable,
        got: Result<(), NodeError>,
        (payer, cost): (Payer, u64),
        about: Option<NodeId>,
    ) -> Result<(), String> {
        let all_there = self.nodes.iter().all(|node| table.key(node.id).is_some());
        if got != Err(NodeError::Busy) && all_there {
            return Ok(());
        }
        let kept = self.kept(about);
        let own_fits = self.fits_account(payer, cost, about);
        let ids = self.nodes.iter().map(|node| node.id).collect();
        let had_room = self.charges(&ids, payer).0 + cost <= self.limits.bytes;
        let own_left = self.nodes.iter().any(|node| {
            node.payer == payer && !kept.contains(&node.id) && table.key(node.id).is_some()
        });
        for node in &self.nodes {
            let there = table.key(node.id).is_some();
            let must_go = !kept.contains(&node.id) && (own_fits || node.payer == payer);
            if got == Err(NodeError::Busy) && there && must_go {
                return Err(format!("refused for room with {node:?} left"));
            }
            let concerns = self
                .path(node.id)
                .iter()
                .any(|(id, _)| self.node(*id).payer == payer && !kept.contains(id));
            if !there && !concerns && (had_room || !own_fits) {
                return Err(format!("{node:?} was removed for nothing"));
            }
            if !there && !concerns && own_left {
                return Err(format!("{node:?} was removed before the payer's own"));
            }
        }
        Ok(())
    }

    fn check(&self, table: &NodeTable) -> Result<(), String> {
        let same = |what: &str, same: bool| {
            if same {
                Ok(())
            } else {
                Err(format!("{what} differ"))
            }
        };
        same("record counts", table.len() == self.nodes.len())?;
        let ids: BTreeSet<NodeId> = self.nodes.iter().map(|node| node.id).collect();
        for node in &self.nodes {
            let id = node.id;
            same("keys", table.key(id) == Some(&node.key))?;
            same("finds", table.find(&node.key) == Some(id))?;
            let parent = parent_of(&node.key).unwrap_or(DYNAMIC_ROOT);
            same("parents", table.parent(id) == Some(parent))?;
            same("anchors", table.anchor(id) == self.anchor(id))?;
            let holders: Vec<BindingId> = self
                .held
                .keys()
                .filter(|(_, held)| *held == id)
                .map(|&(binding, _)| binding)
                .collect();
            same("holders", table.holders(id) == holders)?;
            for binding in (1..=2).map(BindingId) {
                let held = holders.contains(&binding);
                same("holds", table.holds(binding, id) == held)?;
            }
            same("crossings", table.check_crossing(id) == self.crossing(id))?;
            if let Some(object) = node.key.object() {
                let aliases: Vec<NodeId> = self
                    .nodes
                    .iter()
                    .filter(|other| other.key.object() == Some(object))
                    .map(|other| other.id)
                    .collect();
                same("aliases", table.aliases(&object) == aliases)?;
            }
        }
        for number in 1..=3 {
            let root = root_of(number);
            let shown: Vec<(NodeId, BindingId)> = self
                .shown
                .keys()
                .filter(|(shown, ..)| *shown == root)
                .map(|&(_, node, binding)| (node, binding))
                .collect();
            same("presentations", table.showing(&root) == shown)?;
            // Each node and binding once, in order.
            let in_volume = |id: &FileId| (id.cell, id.volume) == (root.cell, root.volume);
            let shown: BTreeSet<(NodeId, BindingId)> = self
                .shown
                .keys()
                .filter(|(shown, ..)| in_volume(shown))
                .map(|&(_, node, binding)| (node, binding))
                .collect();
            let volume_shown = table.volume_showing(root.cell, root.volume);
            same("volume presentations", volume_shown.iter().eq(&shown))?;
            let nodes: BTreeSet<(FileId, NodeId)> = self
                .nodes
                .iter()
                .filter_map(|node| Some((node.key.object()?, node.id)))
                .filter(|(object, _)| in_volume(object))
                .collect();
            let volume_nodes = table.volume_nodes(root.cell, root.volume);
            same(
                "volume nodes",
                volume_nodes.iter().eq(nodes.iter().map(|(_, id)| id)),
            )?;
        }
        for payer in (0..=2).map(payer_of) {
            let (all, own) = self.charges(&ids, payer);
            same("bytes", table.bytes() == all)?;
            same("charges", table.charged(payer) == own)?;
            same(
                "budgets",
                all <= self.limits.bytes
                    && (payer == Payer::Pool || own <= self.limits.account_bytes),
            )?;
        }
        Ok(())
    }
}

#[expect(
    clippy::needless_pass_by_value,
    reason = "every caller compares two values it has just made"
)]
fn agree<T: PartialEq + std::fmt::Debug>(got: T, expected: T) -> Result<T, String> {
    if got == expected {
        Ok(got)
    } else {
        Err(format!("gave {got:?}, expected {expected:?}"))
    }
}

/// Whether the pool is named for another node than the dynamic root, which
/// is refused before anything changes.
fn pool_refused(id: Option<NodeId>, payer: Payer) -> bool {
    payer == Payer::Pool && id != Some(DYNAMIC_ROOT)
}

/// Checks that `got` is that refusal and that every node is still there.
fn refused(
    table: &NodeTable,
    model: &Model,
    got: Result<(), NodeError>,
) -> Result<Result<(), NodeError>, String> {
    let got = agree(got, Err(NodeError::PoolNotPayer))?;
    agree(table.len(), model.nodes.len())?;
    Ok(got)
}

/// Finds or makes `key`, with a reference of `binding`.
fn publish(
    table: &mut NodeTable,
    model: &mut Model,
    binding: BindingId,
    key: NodeKey,
    payer: Payer,
) -> Result<Result<(), NodeError>, String> {
    let known = model.nodes.iter().find(|node| node.key == key);
    let id = known.map(|node| node.id);
    if pool_refused(id, payer) {
        let got = table.publish(binding, key, payer);
        return refused(table, model, got.map(|_| ()));
    }
    let about = id.or(parent_of(&key));
    let cost = HOLD_BYTES + if id.is_some() { 0 } else { record_cost(&key) };
    let held = id.is_some_and(|id| model.held.contains_key(&(binding, id)));
    let refusal = if id.is_some() {
        None
    } else {
        model.refusal(&key)
    };
    let expected = if let Some(error) = refusal {
        Err(error)
    } else if held || model.fits(payer, cost, about) {
        Ok(id)
    } else {
        Err(NodeError::Busy)
    };
    let got = table.publish(binding, key.clone(), payer);
    model.check_removed(table, got.map(|_| ()), (payer, cost), about)?;
    match (got, expected) {
        (Ok(id), Ok(None)) => {
            if id <= model.largest {
                return Err(format!("{id:?} is not fresh"));
            }
            model.largest = id;
            // What made room is gone.
            model.nodes.retain(|node| table.key(node.id).is_some());
            model.nodes.push(Node { id, key, payer });
        }
        (got, expected) => {
            if let Err(error) = agree(got.map(Some), expected)? {
                return Ok(Err(error));
            }
        }
    }
    let id = got.map_err(|error| error.to_string())?;
    model.hold(binding, id, payer).references += 1;
    Ok(Ok(()))
}

/// Adds a reference or a handle.
fn hold(
    table: &mut NodeTable,
    model: &mut Model,
    target: Target,
    payer: Payer,
    handle: bool,
) -> Result<Result<(), NodeError>, String> {
    let (binding, id) = (BindingId(target.binding), model.pick(target.pick).id);
    let known = model.held.contains_key(&(binding, id));
    let expected = if known || model.fits(payer, HOLD_BYTES, Some(id)) {
        Ok(())
    } else {
        Err(NodeError::Busy)
    };
    let got = if handle {
        table.open_handle(binding, id, payer)
    } else {
        table.reference(binding, id, payer)
    };
    if pool_refused(Some(id), payer) {
        return refused(table, model, got);
    }
    let got = agree(got, expected)?;
    model.check_removed(table, got, (payer, HOLD_BYTES), Some(id))?;
    if got.is_ok() {
        let held = model.hold(binding, id, payer);
        if handle {
            held.handles += 1;
        } else {
            held.references += 1;
        }
    }
    Ok(got)
}

/// Takes `by` from the count `part` gives. Returns whether it was there.
fn give_back(
    model: &mut Model,
    target: Target,
    by: u64,
    part: impl Fn(&mut Held) -> &mut u64,
    release: impl FnOnce(BindingId, NodeId) -> bool,
) -> Result<bool, String> {
    let (binding, id) = (BindingId(target.binding), model.pick(target.pick).id);
    let mut enough = false;
    if let Some(held) = model.held.get_mut(&(binding, id)) {
        let count = part(held);
        enough = *count >= by;
        *count = count.saturating_sub(by);
    }
    model.settle(binding, id);
    agree(release(binding, id), enough)
}

/// Runs `op` on both. `Ok(Ok(_))` says whether it took effect.
#[expect(
    clippy::too_many_lines,
    reason = "one arm per operation, each applying it to the table and the model"
)]
fn apply(
    table: &mut NodeTable,
    model: &mut Model,
    op: Op,
) -> Result<Result<bool, NodeError>, String> {
    let done = |result: Result<(), NodeError>| result.map(|()| true);
    Ok(match op {
        Op::Entry {
            binding,
            name: number,
            cell,
            payer,
        } => {
            let key = NodeKey::Entry {
                name: name(number),
                cell: CellIndex(cell),
                path: PathKind::ReadOnly,
            };
            let binding = BindingId(binding);
            done(publish(table, model, binding, key, payer_of(payer))?)
        }
        Op::Object {
            found,
            name: number,
            vnode,
            kind,
            root,
            fault,
            payer,
        } => {
            let parent = model.pick(found.pick);
            let anchor = matches!(parent.key, NodeKey::Entry { .. })
                || is_kind(&parent.key, ObjectKind::MountPoint);
            let own_volume = parent.key.object().map_or(1, |object| object.volume.0);
            let crossed = (anchor != (fault == Fault::Crossing)).then(|| root_of(root));
            let volume = crossed.map_or(own_volume, |root| root.volume.0);
            let elsewhere = u32::from(fault == Fault::Volume);
            let key = NodeKey::Object {
                parent: parent.id,
                name: name(number),
                object: file(volume + elsewhere, vnode),
                kind,
                crossed,
            };
            let binding = BindingId(found.binding);
            done(publish(table, model, binding, key, payer_of(payer))?)
        }
        Op::Reference(target, payer) => done(hold(table, model, target, payer_of(payer), false)?),
        Op::Open(target, payer) => done(hold(table, model, target, payer_of(payer), true)?),
        Op::Forget(target, count) => Ok(give_back(
            model,
            target,
            count,
            |held| &mut held.references,
            |binding, id| table.forget(binding, id, count),
        )?),
        Op::Close(target) => Ok(give_back(
            model,
            target,
            1,
            |held| &mut held.handles,
            |binding, id| table.close_handle(binding, id),
        )?),
        Op::Unpin(target) => Ok(give_back(
            model,
            target,
            1,
            |held| &mut held.pins,
            |binding, id| table.unpin(binding, id),
        )?),
        Op::Pin(target) => {
            let (binding, id) = (BindingId(target.binding), model.pick(target.pick).id);
            let limits = (model.limits.pins, model.limits.account_pins);
            // Each pinned node counts once for a binding, the dynamic root never.
            let pins: Vec<(Payer, u64)> = model
                .held
                .iter()
                .filter(|((_, id), held)| *id != DYNAMIC_ROOT && held.pins > 0)
                .map(|(_, held)| (held.payer, 1))
                .collect();
            let expected = match model.held.get_mut(&(binding, id)) {
                None => Err(NodeError::NotHeld),
                Some(held)
                    if id == DYNAMIC_ROOT
                        || held.pins > 0
                        || Model::one_more(pins.into_iter(), held.payer, limits) =>
                {
                    held.pins += 1;
                    Ok(())
                }
                Some(_) => Err(NodeError::Busy),
            };
            done(agree(table.pin(binding, id), expected)?)
        }
        Op::BeginWork { pick, payer } => {
            let (id, payer) = (model.pick(pick).id, payer_of(payer));
            let limits = (model.limits.work, model.limits.account_work);
            let work = model.work.iter().map(|(&(_, by), &count)| (by, count));
            let expected = if pool_refused(Some(id), payer) {
                Err(NodeError::PoolNotPayer)
            } else if Model::one_more(work, payer, limits) {
                *model.work.entry((id, payer)).or_insert(0) += 1;
                Ok(())
            } else {
                Err(NodeError::Busy)
            };
            done(agree(table.begin_work(id, payer), expected)?)
        }
        Op::EndWork { pick, payer } => {
            let (id, payer) = (model.pick(pick).id, payer_of(payer));
            let count = model.work.remove(&(id, payer)).unwrap_or(0);
            if count > 1 {
                model.work.insert((id, payer), count - 1);
            }
            Ok(agree(table.end_work(id, payer), count > 0)?)
        }
        Op::Present(target, number, payer) => {
            let (binding, id) = (BindingId(target.binding), model.pick(target.pick).id);
            let (root, payer) = (root_of(number), payer_of(payer));
            if pool_refused(Some(id), payer) {
                let got = table.present(binding, id, root, payer);
                return Ok(done(refused(table, model, got)?));
            }
            let refusal = model
                .root_refusal(id, &root)
                .and_then(|()| model.crossing(id));
            let expected = if refusal.is_err() {
                refusal
            } else if !model.held.contains_key(&(binding, id)) {
                Err(NodeError::NotHeld)
            } else if model.shown.contains_key(&(root, id, binding))
                || model.fits(payer, PRESENTATION_BYTES, None)
            {
                Ok(())
            } else {
                Err(NodeError::Busy)
            };
            let got = agree(table.present(binding, id, root, payer), expected)?;
            model.check_removed(table, got, (payer, PRESENTATION_BYTES), None)?;
            if got.is_ok() {
                model.shown.entry((root, id, binding)).or_insert(payer);
            }
            done(got)
        }
        Op::Release { binding } => {
            let binding = BindingId(binding);
            let nodes: Vec<NodeId> = model
                .held
                .keys()
                .filter(|(by, _)| *by == binding)
                .map(|&(_, id)| id)
                .collect();
            for &id in &nodes {
                model.let_go(binding, id);
            }
            table.release_binding(binding);
            Ok(!nodes.is_empty())
        }
        Op::RemoveUnheld => {
            let removed = agree(
                table.remove_unheld(),
                model.nodes.len() - model.kept(None).len(),
            )?;
            Ok(removed > 0)
        }
    })
}

/// What a run exercised: each kind of operation that took effect, and the
/// refusals met.
#[derive(Default)]
struct Seen {
    done: [u64; KINDS],
    refusals: BTreeMap<String, u64>,
}

fn run(case: &Case, seen: &mut Seen) -> Result<(), String> {
    let mut table = NodeTable::new(case.limits).map_err(|error| error.to_string())?;
    let mut model = Model::new(case.limits);
    for (step, &op) in case.ops.iter().enumerate() {
        let at = |error: String| format!("step {step} {op:?}: {error}");
        let outcome = apply(&mut table, &mut model, op).map_err(at)?;
        match outcome {
            Ok(true) => seen.done[op.index()] += 1,
            Ok(false) => {}
            Err(error) => *seen.refusals.entry(format!("{error:?}")).or_insert(0) += 1,
        }
        model.follow(&table).map_err(at)?;
        model.check(&table).map_err(at)?;
    }
    Ok(())
}

#[track_caller]
fn assert_exercised(seen: &Seen, refusals: &[NodeError]) {
    assert!(
        seen.done.iter().all(|&count| count > 0),
        "an operation never took effect: {:?}",
        seen.done
    );
    for refusal in refusals {
        let name = format!("{refusal:?}");
        assert!(
            seen.refusals.contains_key(&name),
            "{name} was never met: {:?}",
            seen.refusals
        );
    }
}

/// Budgets of a few records above the smallest.
fn limits(source: &mut Source) -> Limits {
    let account_bytes = MIN_ACCOUNT_BYTES + source.u64_in(0..=6) * RECORD_BYTES;
    let (account_pins, account_work) = (source.u64_in(1..=3), source.u64_in(1..=3));
    Limits {
        bytes: MIN_NODE_BYTES.max(account_bytes) + source.u64_in(0..=6) * RECORD_BYTES,
        account_bytes,
        pins: account_pins + source.u64_in(0..=2),
        account_pins,
        work: account_work + source.u64_in(0..=2),
        account_work,
    }
}

#[test]
fn node_table_matches_its_reference_model() {
    let mut seen = Seen::default();
    let domain = Domain {
        picks: 15,
        bindings: 2,
        names: 3,
        vnodes: 4,
        roots: 3,
        payers: (0, 2),
        more_objects: 7,
        faults: 10,
    };
    Property::new("node table matches its reference model")
        .cases(2_048)
        .check(
            |source| Case {
                limits: limits(source),
                ops: source.vec_of(0..=64, |source| op(source, domain)),
            },
            |case| run(case, &mut seen),
        );
    assert_exercised(
        &seen,
        &[
            NodeError::Busy,
            NodeError::MountCycle,
            NodeError::DirectoryCycle,
            NodeError::NotAnAnchor,
            NodeError::NotADirectory,
            NodeError::CellMismatch,
            NodeError::NotInVolume,
            NodeError::NotHeld,
            NodeError::PoolNotPayer,
        ],
    );
}

#[test]
fn node_table_matches_its_reference_model_on_every_short_sequence() {
    // Every sequence of three operations over one binding, name, account
    // and volume, two vnodes and two picks, below an entry node, in a table
    // with room for two nodes that are held; the sweep prints how many it
    // ran and the bound.
    let mut seen = Seen::default();
    let domain = Domain {
        picks: 1,
        bindings: 1,
        names: 1,
        vnodes: 2,
        roots: 1,
        payers: (1, 1),
        more_objects: 0,
        faults: 1,
    };
    let entry = Op::Entry {
        binding: 1,
        name: 1,
        cell: 1,
        payer: 1,
    };
    Exhaustive::new("node table, every three-operation sequence", 500_000).check(
        |source| Case {
            limits: Limits {
                bytes: MIN_NODE_BYTES + RECORD_BYTES + HOLD_BYTES,
                account_bytes: MIN_ACCOUNT_BYTES + RECORD_BYTES + HOLD_BYTES,
                pins: 1,
                account_pins: 1,
                work: 2,
                account_work: 2,
            },
            ops: std::iter::once(entry)
                .chain((0..3).map(|_| op(source, domain)))
                .collect(),
        },
        |case| run(case, &mut seen),
    );
    assert_exercised(&seen, &[NodeError::NotHeld, NodeError::DirectoryCycle]);
}
