// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The table model extended with shared crossing prefixes and failed writes.

use super::*;
use crate::LocationEvidence;
use crate::mount_tables::tests::directory;
use crate::mount_tables::{
    MountTables,
    handles::{HandleKind, Locations},
};
use ironafs_proto::{DataVersion, ServerUuid, VolumeId};
use ironafs_test_support::SplitMix64;
use ironafs_vfs::{
    BindingId, ContextId, Cookie, CredentialGeneration, HandleCap, ListingBudget, Mint, NodeId,
};
use std::collections::{BTreeMap, BTreeSet};

const SEED: u64 = 0x594c_6966_6574_696d;

struct Node {
    id: NodeId,
    refs: u64,
    path: Vec<Edge>,
}

struct Open {
    cap: HandleCap,
    node: NodeId,
    path: Vec<Edge>,
    finished: bool,
    cookies: BTreeSet<Cookie>,
}

enum Pending {
    Node(Node),
    Open(Open),
    Page(usize, Vec<Cookie>),
}

struct Run {
    tables: MountTables,
    mint: Mint,
    nodes: Vec<Node>,
    opens: Vec<Open>,
    pending: Option<Pending>,
    nonce: u128,
    last_node: u64,
    failures: [usize; 3],
    full: ironafs_proto::directory::Directory,
    evidence: LocationEvidence,
}

impl Run {
    fn lookup(&mut self, action: usize, draw: usize, trace: &str) {
        let parent = self.nodes.get(draw % self.nodes.len().max(1));
        let (chain, mut path) = parent.map_or((ChainId::EMPTY, vec![]), |node| {
            (
                self.tables.identity(node.id).unwrap().chain,
                node.path.clone(),
            )
        });
        let extend = path.len() < 4 && action != 0;
        let next = edge(u32::try_from(100 + 3 * path.len() + draw % 3).unwrap());
        let result = self
            .tables
            .prepare_entry(chain, file(1), extend.then_some(&next));
        if self.pending.is_some() {
            assert_eq!(result, Err(VfsError::Busy), "{trace}");
        } else {
            if extend {
                path.push(next);
            }
            let existing = self.nodes.iter().find(|node| node.path == path);
            let id = if path.is_empty() {
                NodeId(1)
            } else if let Some(node) = existing {
                node.id
            } else {
                self.last_node += 1;
                NodeId(self.last_node)
            };
            assert_eq!(result, Ok(id), "{trace}");
            self.pending = Some(Pending::Node(Node {
                id,
                refs: existing.map_or(1, |node| node.refs + 1),
                path,
            }));
        }
    }
    fn forget(&mut self, draw: usize) {
        let index = draw % self.nodes.len();
        let node = &mut self.nodes[index];
        self.tables.forget(node.id, 1);
        self.pending = None;
        node.refs -= 1;
        if node.refs == 0 {
            self.nodes.remove(index);
        }
    }
    fn open(&mut self, draw: usize, trace: &str) {
        let node = &self.nodes[draw % self.nodes.len()];
        self.nonce += 1;
        let result = self.tables.prepare_open(
            &self.mint,
            node.id,
            HandleKind::Directory,
            Locations::single(self.evidence).unwrap(),
            self.nonce,
        );
        if self.pending.is_some() {
            assert_eq!(result.err(), Some(VfsError::Busy), "{trace}");
        } else {
            self.pending = Some(Pending::Open(Open {
                cap: result.unwrap(),
                node: node.id,
                path: node.path.clone(),
                finished: false,
                cookies: BTreeSet::new(),
            }));
        }
    }
    fn release(&mut self, draw: usize) {
        let open = self.opens.remove(draw % self.opens.len());
        self.tables
            .release(HandleKind::Directory, open.node, &open.cap)
            .unwrap();
        self.pending = None;
    }
    fn page(&mut self, draw: usize, trace: &str) {
        let index = draw % self.opens.len();
        let open = &mut self.opens[index];
        let active = self
            .tables
            .check_handle(&open.cap)
            .unwrap()
            .for_node(open.node);
        if open.finished {
            assert_eq!(active.err(), Some(VfsError::Stale), "{trace}");
        } else {
            let active = active.unwrap();
            let page = active.prepare_page(
                Cookie::START,
                DataVersion(9),
                &self.full,
                ListingBudget::new(4096).unwrap(),
            );
            if self.pending.is_some() {
                assert_eq!(page.err(), Some(VfsError::Busy), "{trace}");
            } else {
                self.pending = Some(Pending::Page(
                    index,
                    page.unwrap()
                        .0
                        .entries()
                        .iter()
                        .map(|entry| entry.next)
                        .collect(),
                ));
            }
        }
    }
    fn finish(&mut self, draw: usize) {
        let index = draw % self.opens.len();
        let open = &mut self.opens[index];
        if !open.finished {
            self.tables
                .check_handle(&open.cap)
                .unwrap()
                .for_node(open.node)
                .unwrap()
                .finish();
            open.finished = true;
            open.cookies.clear();
            self.pending = None;
        }
    }
    fn settle(&mut self, action: usize, draw: usize) {
        let accepted = action == 8;
        let held = self.pending.take();
        let offered = match &held {
            Some(Pending::Page(_, cookies)) => cookies.len(),
            _ => 0,
        };
        self.tables.settle(accepted.then_some(offered)).unwrap();
        if accepted {
            match held {
                Some(Pending::Node(node)) => {
                    if let Some(old) = self.nodes.iter_mut().find(|old| old.id == node.id) {
                        *old = node;
                    } else {
                        self.nodes.push(node);
                    }
                }
                Some(Pending::Open(open)) => self.opens.push(open),
                Some(Pending::Page(index, cookies)) => {
                    self.opens[index].cookies = cookies.into_iter().collect();
                }
                None => (),
            }
        } else {
            self.failures[draw % 3] += usize::from(held.is_some());
            // Failed claim, refused write and uncertain write all
            // abandon the effect. The runner separately owns stopping.
            self.tables.end_request();
        }
    }
    fn compare(&mut self, trace: &str) {
        assert_eq!(self.tables.nodes.last_node, self.last_node, "{trace}");
        let mut users: BTreeMap<Vec<u32>, usize> = BTreeMap::new();
        for path in self
            .nodes
            .iter()
            .filter(|node| node.id != NodeId(1))
            .map(|node| &node.path)
            .chain(
                self.opens
                    .iter()
                    .filter(|open| !open.finished)
                    .map(|open| &open.path),
            )
        {
            let key: Vec<_> = path.iter().map(|edge| edge.point.vnode.0).collect();
            if !key.is_empty() {
                *users.entry(key.clone()).or_default() += 1;
            }
            for length in 1..key.len() {
                users.entry(key[..length].to_vec()).or_default();
            }
        }
        let keys: Vec<_> = users.keys().cloned().collect();
        for key in &keys {
            if key.len() > 1 {
                *users.get_mut(&key[..key.len() - 1]).unwrap() += 1;
            }
        }
        assert_eq!(self.tables.chains.records.len(), users.len(), "{trace}");
        assert_eq!(self.tables.chains.by_edge.len(), users.len(), "{trace}");
        for (id, prefix, edge) in self
            .tables
            .chains
            .records
            .iter()
            .map(|(id, record)| (*id, record.prefix, record.edge))
            .collect::<Vec<_>>()
        {
            let repeat = self.tables.chains.reserve_edge(prefix, &edge).unwrap();
            assert_eq!(repeat.id, id, "{trace}");
            assert!(repeat.record.is_none(), "{trace}");
        }
        assert_eq!(
            self.tables.chains.users,
            users.values().sum::<usize>(),
            "{trace}"
        );
        for node in &self.nodes {
            let identity = self.tables.identity(node.id).unwrap();
            assert_eq!(
                self.tables.replay(identity.chain).unwrap(),
                node.path,
                "{trace}"
            );
            assert_eq!(
                self.tables.nodes.records.get(&node.id).unwrap().references,
                node.refs,
                "{trace}"
            );
        }
        for open in &self.opens {
            let active = self
                .tables
                .check_handle(&open.cap)
                .unwrap()
                .for_node(open.node);
            if open.finished {
                assert_eq!(active.err(), Some(VfsError::Stale), "{trace}");
            } else {
                let active = active.unwrap();
                assert_eq!(active.replay().unwrap(), open.path, "{trace}");
                for &cookie in &open.cookies {
                    assert_eq!(active.check_cookie(cookie), Ok(()), "{trace}");
                }
            }
        }
    }
}

#[test]
fn seeded_crossing_lifetimes_match_reference_after_every_transition() {
    let mut random = SplitMix64::new(SEED);
    let mut run = Run {
        tables: MountTables::attach(
            BindingId(5),
            ContextId(6),
            CredentialGeneration(7),
            file(1),
            1000,
        ),
        mint: Mint::new(),
        nodes: Vec::new(),
        opens: Vec::new(),
        pending: None,
        nonce: 0,
        last_node: 1,
        failures: [0; 3],
        full: directory(),
        evidence: LocationEvidence {
            read_write_id: Some(VolumeId(4)),
            read_only_id: Some(VolumeId(5)),
            server: Some(ServerUuid([1; 16])),
        },
    };
    let mut counts = [0; 10];
    for step in 0..20_000 {
        let action = usize::try_from(random.next_u64() % 10).unwrap();
        let draw = usize::try_from(random.next_u64() % 65_536).unwrap();
        let trace = format!("seed {SEED:#x}, step {step}, action {action}");
        counts[action] += 1;
        match action {
            0..=2 => run.lookup(action, draw, &trace),
            3 if !run.nodes.is_empty() => run.forget(draw),
            4 if !run.nodes.is_empty() => run.open(draw, &trace),
            5 if !run.opens.is_empty() => run.release(draw),
            6 if !run.opens.is_empty() => run.page(draw, &trace),
            7 if !run.opens.is_empty() => run.finish(draw),
            _ => run.settle(action, draw),
        }
        run.compare(&trace);
    }
    assert!(counts.iter().all(|&count| count > 0));
    assert!(
        run.failures.iter().all(|&count| count > 0),
        "{:?}",
        run.failures
    );
}
