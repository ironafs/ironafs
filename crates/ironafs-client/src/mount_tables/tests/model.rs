// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! A slot model of nodes, opens and the exact set of delivered cookies.

use std::collections::BTreeSet;

use ironafs_test_support::SplitMix64;

use super::{
    BINDING, Cookie, Directory, HandleId, HandleKind, HandleState, LOCATION, LocationEvidence,
    Mint, MountTables, NodeId, VfsError, attach, directory, empty_directory, file, handle,
    location_changes, page,
};

const MODEL_SEED: u64 = 0x6e6f_6465_7461_626c;
const SLOTS: usize = 16;

#[derive(Clone, Copy, Default)]
struct Node {
    id: u64,
    refs: u64,
}

struct ListingModel {
    mark: u64,
    version: u64,
    count: usize,
    cookies: BTreeSet<u64>,
}

struct Open {
    id: u64,
    node: u64,
    vnode: u32,
    kind: HandleKind,
    finished: bool,
    listing: Option<ListingModel>,
}

enum Pending {
    Lookup {
        slot: usize,
        node: Node,
    },
    Open {
        slot: usize,
        open: Open,
    },
    Page {
        slot: usize,
        restart: Option<ListingModel>,
        cookies: Vec<u64>,
    },
}

impl Pending {
    const fn offered(&self) -> usize {
        match self {
            Self::Page { cookies, .. } => cookies.len(),
            _ => 0,
        }
    }
}

#[derive(Default)]
struct Model {
    nodes: [Node; SLOTS],
    handles: [Option<Open>; SLOTS],
    pending: Option<Pending>,
    last_node: u64,
    last_handle: u64,
    last_mark: u64,
    faults: u64,
}

impl Model {
    #[track_caller]
    fn compare(&self, tables: &mut MountTables, mint: &Mint, step: usize) {
        let trace = || format!("seed {MODEL_SEED:#x}, step {step}");
        assert_eq!(MountTables::root(), NodeId(1), "{}", trace());
        assert!(tables.caller.is_none(), "{}", trace());
        assert_eq!(
            tables.reserved.is_some(),
            self.pending.is_some(),
            "{}",
            trace()
        );
        assert_eq!(tables.layer_faults(), self.faults, "{}", trace());
        assert_eq!(tables.nodes.last_node, self.last_node, "{}", trace());
        assert_eq!(tables.handles.last_handle, self.last_handle, "{}", trace());
        assert_eq!(
            tables.handles.marks.last_mark,
            self.last_mark,
            "{}",
            trace()
        );
        let nodes = self.nodes.iter().filter(|node| node.id != 0).count();
        assert_eq!(tables.nodes.records.len(), nodes, "{}", trace());
        assert_eq!(tables.nodes.by_file.len(), nodes, "{}", trace());
        for (vnode, node) in (1..).zip(self.nodes).filter(|(_, node)| node.id != 0) {
            let id = NodeId(node.id);
            assert_eq!(tables.node(id), Ok(file(vnode)), "{}", trace());
            assert_eq!(
                tables.nodes.records.get(&id).unwrap().references,
                node.refs,
                "{}",
                trace()
            );
            assert!(
                tables.nodes.records.get(&id).unwrap().lookup
                    == (vnode != 1).then_some(tables.authority),
                "{}",
                trace()
            );
            assert_eq!(
                tables.nodes.by_file.get(&(
                    crate::mount_tables::chains::ChainId::EMPTY,
                    4,
                    vnode,
                    1
                )),
                Some(&id),
                "{}",
                trace()
            );
        }

        self.compare_handles(tables, mint, &trace());
    }

    #[track_caller]
    fn compare_handles(&self, tables: &mut MountTables, mint: &Mint, trace: &str) {
        assert_eq!(
            tables.handles.records.len(),
            self.handles.iter().flatten().count(),
            "{trace}"
        );
        for (nonce, expected) in (0..).zip(&self.handles) {
            let Some(expected) = expected else {
                assert!(tables.handles.records.get(&nonce).is_none(), "{trace}");
                continue;
            };
            let record = tables.handles.records.get(&nonce).unwrap();
            assert_eq!(record.id, HandleId(expected.id), "{trace}");
            assert_eq!(record.node, NodeId(expected.node), "{trace}");
            assert_eq!(
                record.identity.map(|identity| identity.file),
                (!expected.finished).then(|| file(expected.vnode)),
                "{trace}",
            );
            assert!(record.authority == tables.authority, "{trace}");
            match (&record.state, &expected.listing) {
                (HandleState::Finished(kind), None) => {
                    assert!(expected.finished, "{trace}");
                    assert_eq!(*kind, expected.kind, "{trace}");
                }
                (HandleState::Directory(Some(state)), Some(listing)) => {
                    assert!(!expected.finished, "{trace}");
                    assert_eq!(
                        (
                            state.mark,
                            match state.source {
                                super::super::listing::Source::Fresh { version, count } =>
                                    (version.0, count),
                                super::super::listing::Source::Kept =>
                                    panic!("unexpected kept snapshot"),
                            }
                        ),
                        (listing.mark, (listing.version, listing.count)),
                        "{trace}"
                    );
                    let furthest = listing.cookies.last().map_or(0, |cookie| cookie % 65_536);
                    assert_eq!(u64::try_from(state.furthest).unwrap(), furthest, "{trace}");
                }
                (HandleState::Directory(None), None) => {
                    assert!(!expected.finished, "{trace}");
                    assert_eq!(expected.kind, HandleKind::Directory, "{trace}");
                }
                (HandleState::File, None) => {
                    assert!(!expected.finished, "{trace}");
                    assert_eq!(expected.kind, HandleKind::File, "{trace}");
                }
                _ => panic!("{trace}"),
            }
            let cap = mint.handle(BINDING, HandleId(expected.id), nonce);
            let actual = handle(tables, &cap, NodeId(expected.node));
            if expected.finished {
                assert_eq!(actual.err(), Some(VfsError::Stale), "{trace}");
            } else {
                let mut active = actual.unwrap();
                assert_eq!(active.kind(), expected.kind, "{trace}");
                assert_eq!(active.check_location(LOCATION), Ok(()), "{trace}");
                if let Some(listing) = &expected.listing {
                    for bits in (1..=4).map(|position| listing.mark * 65_536 + position) {
                        assert_eq!(
                            active.check_cookie(Cookie(bits)),
                            if listing.cookies.contains(&bits) {
                                Ok(())
                            } else {
                                Err(VfsError::Stale)
                            },
                            "{trace}"
                        );
                    }
                }
            }
        }
    }
}

struct Run {
    tables: MountTables,
    mint: Mint,
    oracle: Model,
    full: Directory,
    empty: Directory,
}

impl Run {
    #[track_caller]
    fn lookup(&mut self, slot: usize, trace: &str) -> bool {
        let vnode = u32::try_from(slot).unwrap() + 1;
        let actual = self.tables.prepare_lookup(file(vnode));
        if self.oracle.pending.is_some() {
            assert_eq!(actual, Err(VfsError::Busy), "{trace}");
            return false;
        }
        let mut node = self.oracle.nodes[slot];
        if node.id == 0 {
            self.oracle.last_node += 1;
            node.id = self.oracle.last_node;
        }
        node.refs += 1;
        assert_eq!(actual, Ok(NodeId(node.id)), "{trace}");
        self.oracle.pending = Some(Pending::Lookup { slot, node });
        true
    }

    fn forget(&mut self, slot: usize, count: u64) {
        self.oracle.pending = None;
        let node = &mut self.oracle.nodes[slot];
        self.tables.forget(NodeId(node.id), count);
        if count > node.refs {
            self.oracle.faults += 1;
            node.refs = 0;
        } else {
            node.refs -= count;
        }
        if node.refs == 0 && slot != 0 {
            node.id = 0;
        }
    }

    #[track_caller]
    fn open(&mut self, slot: usize, handle_slot: usize, trace: &str) {
        let node = self.oracle.nodes[slot].id;
        let target = &self.oracle.handles[handle_slot];
        let nonce = u128::try_from(handle_slot).unwrap();
        let kind = if slot == 0 || slot % 2 == 1 {
            HandleKind::Directory
        } else {
            HandleKind::File
        };
        let actual = self
            .tables
            .prepare_handle(&self.mint, NodeId(node), kind, LOCATION, nonce);
        if self.oracle.pending.is_some() || node == 0 || target.is_some() {
            let expected = if self.oracle.pending.is_some() || node != 0 {
                VfsError::Busy
            } else {
                VfsError::Stale
            };
            assert_eq!(actual.err(), Some(expected), "{trace}");
            return;
        }
        let cap = actual.unwrap();
        self.oracle.last_handle += 1;
        assert_eq!(cap.handle(), HandleId(self.oracle.last_handle), "{trace}");
        assert_eq!(cap.nonce(), nonce, "{trace}");
        assert_eq!(cap.binding(), BINDING, "{trace}");
        self.oracle.pending = Some(Pending::Open {
            slot: handle_slot,
            open: Open {
                id: self.oracle.last_handle,
                node,
                vnode: u32::try_from(slot).unwrap() + 1,
                kind,
                finished: false,
                listing: None,
            },
        });
    }

    #[track_caller]
    fn release(&mut self, slot: usize, trace: &str) -> bool {
        self.oracle.pending = None;
        let live = self.oracle.handles[slot].take();
        let (id, node, kind) = if let Some(ref open) = live {
            (open.id, open.node, open.kind)
        } else {
            self.oracle.faults += 1;
            (0, 1, HandleKind::Directory)
        };
        let cap = self
            .mint
            .handle(BINDING, HandleId(id), u128::try_from(slot).unwrap());
        assert_eq!(
            self.tables.release(kind, NodeId(node), &cap),
            Ok(live.as_ref().map(|open| HandleId(open.id))),
            "{trace}"
        );
        live.is_some()
    }

    #[track_caller]
    fn location(&mut self, slot: usize, draw: u64, trace: &str) -> Option<usize> {
        let open = self.oracle.handles[slot].as_mut()?;
        let cap = self
            .mint
            .handle(BINDING, HandleId(open.id), u128::try_from(slot).unwrap());
        let active = handle(&mut self.tables, &cap, NodeId(open.node));
        if open.finished {
            assert_eq!(active.err(), Some(VfsError::Stale), "{trace}");
            return Some(0);
        }
        let (branch, evidence, expected) = match draw % 5 {
            0 => (1, LOCATION, Ok(())),
            1 => (
                2,
                LocationEvidence {
                    server: None,
                    ..LOCATION
                },
                Err(VfsError::Offline),
            ),
            n => {
                self.oracle.pending = None;
                open.finished = true;
                open.listing = None;
                let index = usize::try_from(n - 2).unwrap();
                (index + 3, location_changes()[index], Err(VfsError::Stale))
            }
        };
        assert_eq!(
            active.unwrap().check_location(evidence),
            expected,
            "{trace}"
        );
        Some(branch)
    }

    #[track_caller]
    fn listing(&mut self, slot: usize, draw: u64, trace: &str) -> Option<usize> {
        let open = self.oracle.handles[slot].as_mut()?;
        if open.kind != HandleKind::Directory || open.node != 1 || open.finished {
            return None;
        }
        let cap = self
            .mint
            .handle(BINDING, HandleId(open.id), u128::try_from(slot).unwrap());
        let version = if draw.is_multiple_of(5) { 10 } else { 9 };
        let (names, directory): (&[&[u8]], _) = if draw.is_multiple_of(7) {
            (&[], &self.empty)
        } else {
            (&[b"small.txt", b"mid.bin", b"big.bin"], &self.full)
        };
        let count = if names.is_empty() { 0 } else { 5 };
        let start = draw.is_multiple_of(3);
        let prior = open.listing.as_ref();
        let cookie = if start {
            0
        } else if !draw.is_multiple_of(4) {
            prior
                .and_then(|listing| listing.cookies.last())
                .copied()
                .unwrap_or(1)
        } else {
            self.oracle.last_mark * 65_536 + 4
        };
        let actual = page(&mut self.tables, &cap, Cookie(cookie), version, directory);
        if self.oracle.pending.is_some() {
            assert_eq!(actual, Err(VfsError::Busy), "{trace}");
            return Some(1);
        }
        let (mark, pos) = if start {
            self.oracle.last_mark += 1;
            (self.oracle.last_mark, 0)
        } else if let Some(listing) = prior
            && listing.cookies.contains(&cookie)
            && listing.version == version
            && listing.count == count
        {
            (listing.mark, usize::try_from(cookie % 65_536).unwrap())
        } else {
            assert_eq!(actual.err(), Some(VfsError::Stale), "{trace}");
            return Some(0);
        };
        let page = actual.unwrap();
        let expected: Vec<_> = names.iter().skip(pos).copied().collect();
        assert!(page.ended(), "{trace}");
        assert_eq!(
            page.entries()
                .iter()
                .map(|entry| entry.name.as_bytes())
                .collect::<Vec<_>>(),
            expected,
            "{trace}"
        );
        let cookies: Vec<_> = (1..=expected.len())
            .map(|index| mark * 65_536 + u64::try_from(pos + index).unwrap())
            .collect();
        assert_eq!(
            page.entries()
                .iter()
                .map(|entry| entry.next.0)
                .collect::<Vec<_>>(),
            cookies,
            "{trace}"
        );
        self.oracle.pending = Some(Pending::Page {
            slot,
            restart: start.then(|| ListingModel {
                mark,
                version,
                count,
                cookies: BTreeSet::new(),
            }),
            cookies,
        });
        Some(if start { 2 } else { 3 })
    }

    #[track_caller]
    fn settle(&mut self, draw: u64, trace: &str) -> usize {
        let pending = self.oracle.pending.take();
        let offered = pending.as_ref().map_or(0, Pending::offered);
        let delivered = match draw % 8 {
            0 => None,
            1 => Some(offered + 1),
            2 => Some(offered.min(1)),
            _ => Some(offered),
        };
        let expected = if delivered.is_some_and(|count| count > offered) {
            Err(VfsError::Protocol)
        } else {
            Ok(())
        };
        assert_eq!(self.tables.settle(delivered), expected, "{trace}");
        if delivered.is_none() {
            return usize::from(pending.is_none());
        }
        if expected == Err(VfsError::Protocol) {
            return if pending.is_some() { 2 } else { 3 };
        }

        match pending {
            None => 4,
            Some(Pending::Lookup { slot, node }) => {
                self.oracle.nodes[slot] = node;
                5
            }
            Some(Pending::Open { slot, open }) => {
                self.oracle.handles[slot] = Some(open);
                6
            }
            Some(Pending::Page {
                slot,
                restart,
                cookies,
            }) => {
                let handle = self.oracle.handles[slot].as_mut().unwrap();
                if restart.is_some() {
                    handle.listing = restart;
                }
                handle
                    .listing
                    .as_mut()
                    .unwrap()
                    .cookies
                    .extend(cookies.into_iter().take(delivered.unwrap()));
                7
            }
        }
    }
}

#[test]
fn seeded_transitions_agree_with_a_slot_model_after_every_step() {
    let mut run = Run {
        tables: attach(),
        mint: Mint::new(),
        oracle: Model {
            last_node: 1,
            ..Model::default()
        },
        full: directory(),
        empty: empty_directory(),
    };
    run.oracle.nodes[0].id = 1;
    let mut random = SplitMix64::new(MODEL_SEED);
    let mut actions = [0; 16];
    let mut locations = [0; 6];
    let mut listings = [0; 4];
    let mut settlements = [0; 8];
    let mut invalidations = [0; 3];
    let mut busy_lookups = 0;
    let mut successful_releases = 0;
    for step in 0..20_000 {
        let trace = format!("seed {MODEL_SEED:#x}, step {step}");
        let choose_slot = |draw| usize::try_from(draw).unwrap() % SLOTS;
        let slot = choose_slot(random.next_u64() % 32);
        let handle_slot = choose_slot(random.next_u64() % 32);
        let action = usize::try_from(random.next_u64() % 16).unwrap();
        let draw = random.next_u64();
        let waiting = run.oracle.pending.is_some();
        actions[action] += 1;
        match action {
            0 | 1 => busy_lookups += usize::from(!run.lookup(slot, &trace)),
            2 => {
                run.forget(slot, if draw.is_multiple_of(2) { 1 } else { 3 });
                invalidations[0] += usize::from(waiting);
            }
            3 | 4 => {
                run.open(if action == 3 { 0 } else { slot }, handle_slot, &trace);
            }
            5 => {
                successful_releases += usize::from(run.release(handle_slot, &trace));
                invalidations[1] += usize::from(waiting);
            }
            6 => {
                if let Some(branch) = run.location(handle_slot, draw, &trace) {
                    locations[branch] += 1;
                }
            }
            7..=10 => {
                if let Some(branch) = run.listing(handle_slot, draw, &trace) {
                    listings[branch] += 1;
                }
            }
            11 => {
                run.tables.end_request();
                run.oracle.pending = None;
                invalidations[2] += usize::from(waiting);
            }
            _ => settlements[run.settle(draw, &trace)] += 1,
        }
        run.oracle.compare(&mut run.tables, &run.mint, step);
    }
    assert!(
        successful_releases > 0
            && busy_lookups > 0
            && actions
                .iter()
                .chain(&locations)
                .chain(&listings)
                .chain(&settlements)
                .chain(&invalidations)
                .all(|&count| count > 0),
        "seed {MODEL_SEED:#x}: actions {actions:?}, busy lookups {busy_lookups}, releases {successful_releases}, locations {locations:?}, listings {listings:?}, settlements {settlements:?}, invalidations {invalidations:?}"
    );
}
