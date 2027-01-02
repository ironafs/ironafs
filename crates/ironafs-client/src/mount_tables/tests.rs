// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Contract cases for the mount's retained state.

use ironafs_proto::{
    DataVersion, FileId, ServerUuid, Uniquifier, Vnode, VolumeId, directory::Directory,
};
use ironafs_test_support::wire::proto_fixture;
use ironafs_vfs::{
    Attestation, BindingId, ContextId, Cookie, CredentialGeneration, HandleCap, HandleId, Listing,
    ListingBudget, Mint, NodeId, VfsError,
};

use super::{
    Authority, LocationEvidence, MountTables,
    handles::{HandleKind, HandleState, HandleUse, KeptRight},
};

mod model;
mod reservations;

std::thread_local! {
    static PAGE_BUILT: std::cell::RefCell<Option<Box<dyn FnOnce()>>> = const { std::cell::RefCell::new(None) };
    static DROPPED_HOLDS: std::cell::Cell<Option<(usize, u64)>> =
        const { std::cell::Cell::new(None) };
}

impl Drop for super::handles::HandleRecord {
    fn drop(&mut self) {
        DROPPED_HOLDS.update(|counts| counts.map(|(handles, nodes)| (handles + 1, nodes)));
    }
}

impl Drop for super::nodes::NodeRecord {
    fn drop(&mut self) {
        DROPPED_HOLDS
            .update(|counts| counts.map(|(handles, nodes)| (handles, nodes + self.references)));
    }
}

pub(super) fn page_built() {
    let hook = PAGE_BUILT.take();
    if let Some(hook) = hook {
        hook();
    }
}

impl MountTables {
    pub(crate) fn during_page_build<T>(
        hook: impl FnOnce() + 'static,
        run: impl FnOnce() -> T,
    ) -> T {
        assert!(PAGE_BUILT.replace(Some(Box::new(hook))).is_none());
        let result = run();
        PAGE_BUILT.take();
        result
    }

    pub(crate) fn test_page_snapshots(&self) -> Vec<(HandleId, u64, usize, bool)> {
        self.handles
            .records
            .values()
            .filter_map(|record| {
                let HandleState::Directory(Some(snapshot)) = record.state else {
                    return None;
                };
                Some((
                    record.id,
                    snapshot.mark,
                    snapshot.furthest,
                    snapshot.source == super::listing::Source::Kept,
                ))
            })
            .collect()
    }

    pub(crate) fn observe_dropped_holds(drop_runner: impl FnOnce()) -> (usize, u64) {
        assert_eq!(DROPPED_HOLDS.replace(Some((0, 0))), None);
        drop_runner();
        DROPPED_HOLDS.take().unwrap()
    }

    /// Live handles and accepted lookup references, including any root references.
    pub(crate) fn test_holds(&self) -> (usize, u64) {
        (
            self.handles.records.len(),
            self.nodes
                .records
                .iter()
                .map(|(_, node)| node.references)
                .sum(),
        )
    }

    pub(crate) fn test_last_ids(&self) -> (u64, u64, u64) {
        (
            self.nodes.last_node,
            self.handles.last_handle,
            self.chains.test_last_id(),
        )
    }

    pub(crate) fn test_set_last_mark(&mut self, mark: u64) {
        self.handles.marks.last_mark = mark;
    }

    pub(crate) fn test_last_mark(&self) -> u64 {
        self.handles.marks.last_mark
    }

    /// Gets the effect of an answer constructed directly in a runner test.
    pub(crate) fn test_reservation(&self) -> Option<super::ReplyReservation> {
        self.reserved.as_ref().map(super::ReservedStep::identity)
    }
}

const BINDING: BindingId = BindingId(5);
const CONTEXT: ContextId = ContextId(6);
const GENERATION: CredentialGeneration = CredentialGeneration(7);
const UID: u32 = 1000;
const WHO: Attestation = Attestation::FuseUid { uid: UID };
const LOCATION: LocationEvidence = LocationEvidence {
    read_write_id: Some(VolumeId(4)),
    read_only_id: Some(VolumeId(8)),
    server: Some(ServerUuid([3; 16])),
};

pub(super) fn file(vnode: u32) -> FileId {
    FileId {
        volume: VolumeId(4),
        vnode: Vnode(vnode),
        uniquifier: Uniquifier(1),
    }
}

fn attach() -> MountTables {
    MountTables::attach(BINDING, CONTEXT, GENERATION, file(1), UID)
}

fn lookup(tables: &mut MountTables, id: FileId) -> NodeId {
    let node = tables.prepare_lookup(id).unwrap();
    tables.settle(Some(0)).unwrap();
    node
}

fn open(
    tables: &mut MountTables,
    mint: &Mint,
    node: NodeId,
    kind: HandleKind,
    nonce: u128,
) -> HandleCap {
    let cap = tables
        .prepare_handle(mint, node, kind, LOCATION, nonce)
        .unwrap();
    tables.settle(Some(0)).unwrap();
    cap
}

fn handle<'a>(
    tables: &'a mut MountTables,
    cap: &HandleCap,
    node: NodeId,
) -> Result<HandleUse<'a>, VfsError> {
    tables.check_handle(cap)?.for_node(node)
}

fn directory_fixture() -> Vec<u8> {
    proto_fixture("directory/directory-3-files.page.hex")
}

pub(super) fn directory() -> Directory {
    Directory::decode(&directory_fixture(), file(1), true).unwrap()
}

fn empty_directory_page() -> [u8; 2048] {
    let mut bytes = [0; 2048];
    bytes[..4].copy_from_slice(&[0, 1, 4, 210]);
    bytes
}

fn empty_directory() -> Directory {
    Directory::decode(&empty_directory_page(), file(1), true).unwrap()
}

fn page(
    tables: &mut MountTables,
    cap: &HandleCap,
    cookie: Cookie,
    version: u64,
    directory: &Directory,
) -> Result<Listing, VfsError> {
    let root = MountTables::root();
    handle(tables, cap, root)?
        .prepare_page(
            cookie,
            DataVersion(version),
            directory,
            ListingBudget::new(280).unwrap(),
        )
        .map(|(page, _)| page)
}

fn start_listing(tables: &mut MountTables, cap: &HandleCap, content: &Directory) -> Cookie {
    let page = page(tables, cap, Cookie::START, 9, content).unwrap();
    let last = page.entries().last().unwrap().next;
    tables.settle(Some(page.entries().len())).unwrap();
    last
}

#[test]
fn refused_reply_records_nothing() {
    let mint = Mint::new();
    let mut tables = attach();
    let root = MountTables::root();

    let discarded = tables.prepare_lookup(file(2)).unwrap();
    tables.settle(None).unwrap();
    assert_eq!(tables.node(discarded), Err(VfsError::Stale));
    let node = lookup(&mut tables, file(2));
    assert_eq!(node, NodeId(discarded.0 + 1));
    assert_eq!(tables.prepare_lookup(file(2)), Ok(node));
    tables.settle(None).unwrap();
    tables.forget(node, 1);
    assert_eq!(tables.node(node), Err(VfsError::Stale));

    let abandoned = tables
        .prepare_handle(&mint, root, HandleKind::Directory, LOCATION, 11)
        .unwrap();
    tables.settle(None).unwrap();
    assert_eq!(
        handle(&mut tables, &abandoned, root).err(),
        Some(VfsError::Stale)
    );
    let cap = open(&mut tables, &mint, root, HandleKind::Directory, 11);
    assert_eq!(cap.handle(), HandleId(abandoned.handle().0 + 1));

    let content = directory();
    let old = start_listing(&mut tables, &cap, &content);
    let discarded = page(&mut tables, &cap, Cookie::START, 10, &content).unwrap();
    let discarded = discarded.entries()[0].next;
    tables.settle(None).unwrap();
    let use_handle = handle(&mut tables, &cap, root).unwrap();
    assert_eq!(use_handle.check_cookie(old), Ok(()));
    assert_eq!(use_handle.check_cookie(discarded), Err(VfsError::Stale));
    let next = page(&mut tables, &cap, Cookie::START, 10, &content).unwrap();
    assert_eq!(next.entries()[0].next.0 >> 16, (discarded.0 >> 16) + 1);
}

#[test]
fn full_tables_allow_existing_lookups_releases_and_continuations() {
    let mint = Mint::new();
    let mut tables = attach();
    let root = MountTables::root();
    for vnode in 2..=65_536 {
        assert_eq!(lookup(&mut tables, file(vnode)), NodeId(u64::from(vnode)));
    }
    assert_eq!(
        tables.prepare_lookup(file(65_537)).err(),
        Some(VfsError::Busy)
    );
    assert_eq!(lookup(&mut tables, file(65_536)), NodeId(65_536));
    assert_eq!(tables.nodes.full, 1);
    tables.forget(NodeId(2), 1);
    assert_eq!(lookup(&mut tables, file(65_537)), NodeId(65_537));

    let cap = open(&mut tables, &mint, root, HandleKind::Directory, 1);
    for nonce in 2..=1_024 {
        let _ = open(&mut tables, &mint, root, HandleKind::Directory, nonce);
    }
    assert_eq!(tables.check_open_room(), Err(VfsError::Busy));
    assert_eq!(
        tables
            .prepare_handle(&mint, root, HandleKind::Directory, LOCATION, 1_025)
            .err(),
        Some(VfsError::Busy)
    );
    assert_eq!(tables.handles.full, 2);
    assert_eq!(
        tables.release(
            HandleKind::Directory,
            root,
            &mint.handle(BINDING, HandleId(2), 2)
        ),
        Ok(Some(HandleId(2)))
    );
    assert_eq!(tables.check_open_room(), Ok(HandleId(1_025)));
    assert_eq!(
        open(&mut tables, &mint, root, HandleKind::Directory, 1_025).handle(),
        HandleId(1_025)
    );

    let content = directory();
    tables.handles.marks.last_mark = (1 << 47) - 2;
    let last = start_listing(&mut tables, &cap, &content);
    assert_eq!(last.0 >> 16, (1 << 47) - 1);
    assert_eq!(
        page(&mut tables, &cap, Cookie::START, 9, &content).err(),
        Some(VfsError::Busy)
    );
    let tail = page(&mut tables, &cap, last, 9, &content).unwrap();
    assert!(tail.ended());
    assert_eq!(tail.entries(), []);
    tables.settle(Some(0)).unwrap();
}

#[test]
fn node_lifetimes_are_independent_of_open_handles() {
    let mint = Mint::new();
    let mut tables = attach();
    let node = lookup(&mut tables, file(2));
    let cap = open(&mut tables, &mint, node, HandleKind::File, 1);
    tables.forget(node, 1);
    assert_eq!(tables.node(node), Err(VfsError::Stale));
    assert_eq!(lookup(&mut tables, file(2)), NodeId(node.0 + 1));
    let open = handle(&mut tables, &cap, node).unwrap();
    assert_eq!(open.file(), file(2));
    assert_eq!(open.kind(), HandleKind::File);
    assert_eq!(open.check_right(KeptRight::Read), Ok(()));
}

#[test]
fn root_and_counts_survive_forget_with_the_expected_faults() {
    let mut tables = attach();
    let root = MountTables::root();
    assert_eq!(root, NodeId(1));
    assert_eq!(tables.nodes.records.get(&root).unwrap().references, 0);
    assert_eq!(lookup(&mut tables, file(1)), root);
    assert_eq!(tables.nodes.records.get(&root).unwrap().references, 1);
    tables.forget(root, 1);
    assert_eq!(tables.nodes.records.get(&root).unwrap().references, 0);
    assert_eq!(tables.node(root), Ok(file(1)));
    assert_eq!(tables.layer_faults(), 0);

    let other = lookup(&mut tables, file(2));
    tables.forget(other, u64::MAX);
    assert_eq!(tables.node(other), Err(VfsError::Stale));
    tables.forget(root, u64::MAX);
    assert_eq!(tables.node(root), Ok(file(1)));
    assert_eq!(tables.layer_faults(), 2);
    tables.forget(other, 0);
    assert_eq!(tables.layer_faults(), 2);
    tables.forget(other, 1);
    assert_eq!(tables.layer_faults(), 3);
    tables.layer_faults = u64::MAX;
    tables.forget(root, 1);
    assert_eq!(tables.layer_faults(), u64::MAX);
}

#[test]
fn handle_and_node_must_match_for_every_use() {
    let mint = Mint::new();
    let mut tables = attach();
    let root = MountTables::root();
    let other = lookup(&mut tables, file(2));
    for (kind, expected, nonce) in [
        (HandleKind::File, other, 1),
        (HandleKind::Directory, root, 2),
    ] {
        let cap = open(&mut tables, &mint, expected, kind, nonce);
        let wrong = if expected == root { other } else { root };
        assert_eq!(
            handle(&mut tables, &cap, wrong).err(),
            Some(VfsError::Stale)
        );
        assert_eq!(handle(&mut tables, &cap, expected).unwrap().kind(), kind);
    }
}

#[test]
fn release_checks_first_and_can_remove_a_finished_open() {
    let mint = Mint::new();
    let mut tables = attach();
    let node = lookup(&mut tables, file(2));
    let cap = open(&mut tables, &mint, node, HandleKind::File, 1);
    let foreign = BindingId(80);
    for (faults, wrong) in (1..).zip([
        mint.handle(BINDING, cap.handle(), 10),
        mint.handle(foreign, cap.handle(), cap.nonce()),
        mint.handle(BINDING, HandleId(80), cap.nonce()),
    ]) {
        assert_eq!(tables.release(HandleKind::File, node, &wrong), Ok(None));
        assert_eq!(tables.layer_faults(), faults);
        assert_eq!(
            handle(&mut tables, &cap, node)
                .unwrap()
                .check_right(KeptRight::Read),
            Ok(())
        );
    }
    let record = tables.handles.records.get_mut(&cap.nonce()).unwrap();
    record.authority.binding = foreign;
    assert_eq!(tables.release(HandleKind::File, node, &cap), Ok(None));
    assert_eq!(tables.layer_faults(), 4);
    tables
        .handles
        .records
        .get_mut(&cap.nonce())
        .unwrap()
        .authority
        .binding = BINDING;
    assert_eq!(
        handle(&mut tables, &cap, node)
            .unwrap()
            .check_right(KeptRight::Read),
        Ok(())
    );
    assert_eq!(
        tables.release(HandleKind::Directory, node, &cap),
        Err(VfsError::Stale)
    );
    assert_eq!(
        tables.release(HandleKind::File, MountTables::root(), &cap),
        Err(VfsError::Stale)
    );
    let mut active = handle(&mut tables, &cap, node).unwrap();
    assert_eq!(active.check_right(KeptRight::Read), Ok(()));
    assert_eq!(
        active.check_location(location_changes()[0]),
        Err(VfsError::Stale)
    );
    assert_eq!(
        tables.release(HandleKind::File, node, &cap),
        Ok(Some(cap.handle()))
    );
    assert_eq!(tables.handles.records.len(), 0);
    assert_eq!(tables.layer_faults(), 4);
}

#[test]
fn records_are_compared_for_capabilities_lookups_and_handles() {
    let mint = Mint::new();
    let mut tables = attach();
    let root = MountTables::root();
    let old = tables.attest(&mint, WHO, || Ok(31)).unwrap();
    tables.end_request();
    let caller = tables.attest(&mint, WHO, || Ok(32)).unwrap();
    let node = lookup(&mut tables, file(2));
    let cap = open(&mut tables, &mint, node, HandleKind::File, 11);
    let current = tables.authority;
    let different = [
        Authority {
            binding: BindingId(50),
            ..current
        },
        Authority {
            context: ContextId(60),
            ..current
        },
        Authority {
            generation: CredentialGeneration(70),
            ..current
        },
    ];
    let unknown = mint.caller(BINDING, CONTEXT, GENERATION, 99);
    for guess in [&old, &unknown] {
        assert_eq!(tables.check_caller(guess), Err(VfsError::Stale));
    }
    for authority in different {
        let mint_caller = |nonce| {
            mint.caller(
                authority.binding,
                authority.context,
                authority.generation,
                nonce,
            )
        };
        assert_eq!(tables.check_caller(&mint_caller(32)), Err(VfsError::Stale));
        tables.caller = Some(mint_caller(32));
        assert_eq!(tables.check_caller(&mint_caller(32)), Err(VfsError::Stale));
        tables.caller = Some(caller.clone());

        tables.nodes.records.get_mut(&node).unwrap().lookup = Some(authority);
        assert_eq!(tables.node(node), Err(VfsError::Stale));
        assert_eq!(tables.prepare_lookup(file(2)).err(), Some(VfsError::Stale));
        assert_eq!(tables.node(root), Ok(file(1)));
        tables.nodes.records.get_mut(&node).unwrap().lookup = Some(current);

        tables.handles.records.get_mut(&11).unwrap().authority = authority;
        assert_eq!(handle(&mut tables, &cap, node).err(), Some(VfsError::Stale));
        tables.handles.records.get_mut(&11).unwrap().authority = current;
    }
    for guess in [
        mint.handle(BindingId(80), cap.handle(), 11),
        mint.handle(BINDING, HandleId(70), 11),
        mint.handle(BINDING, cap.handle(), 12),
    ] {
        assert_eq!(tables.check_handle(&guess).err(), Some(VfsError::Stale));
    }
    assert_eq!(tables.layer_faults(), 5);
    assert_eq!(tables.check_caller(&caller), Ok(()));
    assert_eq!(tables.nodes.records.get(&node).unwrap().references, 1);
    assert_eq!(handle(&mut tables, &cap, node).unwrap().file(), file(2));
}

#[test]
fn one_caller_record_is_cleared_at_every_request_end() {
    let mint = Mint::new();
    let mut root_only = MountTables::attach(BINDING, CONTEXT, GENERATION, file(1), 0);
    assert_eq!(
        root_only
            .attest(&mint, Attestation::FuseUid { uid: 0 }, || Ok(1))
            .err(),
        Some(VfsError::Access)
    );
    assert!(root_only.caller.is_none());

    let mut tables = attach();
    for nonce in 1..=128 {
        for who in [
            Attestation::FuseUid { uid: 0 },
            Attestation::FuseUid { uid: UID + 1 },
            Attestation::FskitUid { uid: UID },
            Attestation::SmbSession { session: 1 },
        ] {
            assert_eq!(
                tables.attest(&mint, who, || Ok(nonce)).err(),
                Some(VfsError::Access)
            );
            assert!(tables.caller.is_none());
        }
        let cap = tables.attest(&mint, WHO, || Ok(nonce)).unwrap();
        assert_eq!(
            tables.attest(&mint, WHO, || Ok(nonce + 10_000)).err(),
            Some(VfsError::Busy)
        );
        if nonce % 3 == 0 {
            assert_eq!(tables.check_caller(&cap), Ok(()));
        } else if nonce % 3 == 1 {
            assert_eq!(tables.node(NodeId(u64::MAX)), Err(VfsError::Stale));
        }
        tables.end_request();
        assert!(tables.caller.is_none());
        assert_eq!(tables.check_caller(&cap), Err(VfsError::Stale));
    }
}

#[test]
fn kept_right_narrows_data_access_but_does_not_gate_attributes() {
    let mint = Mint::new();
    let mut tables = attach();
    let root = MountTables::root();
    let dir = open(&mut tables, &mint, root, HandleKind::Directory, 1);
    let read = handle(&mut tables, &dir, root).unwrap();
    assert_eq!(read.check_right(KeptRight::Read), Err(VfsError::Access));
    assert_eq!(read.check_right(KeptRight::List), Ok(()));
    let mut attrs = handle(&mut tables, &dir, root).unwrap();
    assert_eq!(attrs.file(), file(1));
    assert_eq!(attrs.check_location(LOCATION), Ok(()));

    let node = lookup(&mut tables, file(2));
    let cap = open(&mut tables, &mint, node, HandleKind::File, 2);
    let mut read = handle(&mut tables, &cap, node).unwrap();
    assert_eq!(read.file(), file(2));
    assert_eq!(read.check_location(LOCATION), Ok(()));
    assert_eq!(read.check_right(KeptRight::List), Err(VfsError::Access));
    let content = directory();
    let budget = ListingBudget::new(280).unwrap();
    for cookie in [Cookie::START, Cookie(1)] {
        let read = handle(&mut tables, &cap, node).unwrap();
        assert_eq!(read.check_cookie(cookie), Err(VfsError::Access));
        assert_eq!(
            read.prepare_page(cookie, DataVersion(9), &content, budget),
            Err(VfsError::Access)
        );
    }
}

fn location_changes() -> [LocationEvidence; 3] {
    [
        LocationEvidence {
            read_write_id: Some(VolumeId(88)),
            ..LOCATION
        },
        LocationEvidence {
            read_only_id: Some(VolumeId(89)),
            ..LOCATION
        },
        LocationEvidence {
            server: Some(ServerUuid([90; 16])),
            ..LOCATION
        },
    ]
}

#[test]
fn location_difference_ends_only_that_handle_and_its_cookies() {
    let mint = Mint::new();
    let mut tables = attach();
    let root = MountTables::root();
    let node = lookup(&mut tables, file(2));
    let directory = directory();
    let other = open(&mut tables, &mint, root, HandleKind::Directory, 500);
    let other_cookie = start_listing(&mut tables, &other, &directory);
    for (offset, changed) in (0..).zip(location_changes()) {
        for scenario in 0..5 {
            let (kind, node) = if scenario == 0 {
                (HandleKind::File, node)
            } else {
                (HandleKind::Directory, root)
            };
            let nonce = offset * 10 + scenario;
            let cap = open(&mut tables, &mint, node, kind, nonce);
            let cookie = if scenario >= 2 {
                start_listing(&mut tables, &cap, &directory)
            } else {
                Cookie::START
            };
            let mut active = handle(&mut tables, &cap, node).unwrap();
            match scenario {
                0 => assert_eq!(active.check_right(KeptRight::Read), Ok(())),
                1 | 2 => assert_eq!(active.check_cookie(Cookie::START), Ok(())),
                3 => assert_eq!(active.check_cookie(cookie), Ok(())),
                _ => assert_eq!(active.file(), file(1)),
            }
            assert_eq!(active.check_location(changed), Err(VfsError::Stale));
            assert_eq!(active.check_location(LOCATION), Err(VfsError::Stale));
            assert_eq!(active.check_cookie(cookie), Err(VfsError::Stale));
            assert!(
                matches!(tables.handles.records.get(&nonce).unwrap().state, HandleState::Finished(k) if k == kind)
            );
            assert_eq!(handle(&mut tables, &cap, node).err(), Some(VfsError::Stale));
            assert_eq!(
                tables.node(node),
                Ok(if kind == HandleKind::File {
                    file(2)
                } else {
                    file(1)
                })
            );
            let replacement = open(&mut tables, &mint, node, kind, nonce + 100);
            assert_eq!(
                handle(&mut tables, &replacement, node)
                    .unwrap()
                    .check_location(LOCATION),
                Ok(())
            );
        }
    }
    assert_eq!(
        handle(&mut tables, &other, root)
            .unwrap()
            .check_cookie(other_cookie),
        Ok(())
    );
}

#[test]
fn missing_location_is_offline_unless_a_known_value_differs() {
    let mint = Mint::new();
    let mut tables = attach();
    let root = MountTables::root();
    let cap = open(&mut tables, &mint, root, HandleKind::Directory, 1);
    let cookie = start_listing(&mut tables, &cap, &directory());
    let mut active = handle(&mut tables, &cap, root).unwrap();
    for evidence in [
        LocationEvidence {
            read_write_id: None,
            ..LOCATION
        },
        LocationEvidence {
            read_only_id: None,
            ..LOCATION
        },
        LocationEvidence {
            server: None,
            ..LOCATION
        },
    ] {
        assert_eq!(active.check_location(evidence), Err(VfsError::Offline));
        assert_eq!(active.check_cookie(cookie), Ok(()));
        assert_eq!(active.check_location(LOCATION), Ok(()));
    }
    assert_eq!(
        active.check_location(LocationEvidence {
            read_write_id: None,
            ..location_changes()[2]
        }),
        Err(VfsError::Stale)
    );
    assert_eq!(active.check_cookie(cookie), Err(VfsError::Stale));
}

#[test]
fn later_page_is_compared_even_at_the_empty_tail() {
    let mint = Mint::new();
    let mut tables = attach();
    let root = MountTables::root();
    let cap = open(&mut tables, &mint, root, HandleKind::Directory, 1);
    let content = directory();
    let smaller = empty_directory();
    let first = page(&mut tables, &cap, Cookie::START, 9, &content).unwrap();
    assert_eq!(first.entries().len(), 3);
    tables.settle(Some(3)).unwrap();
    for cookie in [first.entries()[0].next, first.entries()[2].next] {
        assert_eq!(
            page(&mut tables, &cap, cookie, 10, &content).err(),
            Some(VfsError::Stale)
        );
        assert_eq!(
            page(&mut tables, &cap, cookie, 9, &smaller).err(),
            Some(VfsError::Stale)
        );
    }
    let tail = page(&mut tables, &cap, first.entries()[2].next, 9, &content).unwrap();
    assert_eq!(tail.entries(), []);
    assert!(tail.ended());
    tables.settle(Some(0)).unwrap();
}

#[test]
fn foreign_cookies_and_high_bit_are_stale_before_fetching() {
    let mint = Mint::new();
    let mut tables = attach();
    let root = MountTables::root();
    let one = open(&mut tables, &mint, root, HandleKind::Directory, 1);
    let two = open(&mut tables, &mint, root, HandleKind::Directory, 2);
    let content = directory();
    let foreign = start_listing(&mut tables, &one, &content);
    let old = start_listing(&mut tables, &two, &content);
    let good = start_listing(&mut tables, &two, &content);
    let active = handle(&mut tables, &two, root).unwrap();
    assert_eq!(active.check_cookie(good), Ok(()));
    for bad in [
        foreign,
        old,
        Cookie(good.0 | (1 << 63)),
        Cookie(good.0 & !0xffff),
    ] {
        assert_eq!(active.check_cookie(bad), Err(VfsError::Stale));
    }
    for bits in 1..=65_535 {
        assert_eq!(
            active.check_cookie(Cookie(bits)),
            Err(VfsError::Stale),
            "cookie {bits}"
        );
    }
}

#[test]
fn decoded_page_omits_interleaved_dots_and_record_gaps() {
    let original = directory_fixture();
    let mut bytes = original.clone();
    bytes[13 * 32..21 * 32].fill(0);
    // Rearrange the fixture's five records and retarget its four bucket
    // heads. The one chain link still points to record 16. Leave gaps between occupied records.
    for (old, new) in [(15, 13), (13, 15), (16, 16), (14, 18), (17, 20)] {
        bytes[new * 32..(new + 1) * 32].copy_from_slice(&original[old * 32..(old + 1) * 32]);
    }
    for (bucket, head) in [(9, 20_u16), (46, 15), (68, 18), (101, 13)] {
        let offset = 160 + 2 * bucket;
        bytes[offset..offset + 2].copy_from_slice(&head.to_be_bytes());
    }
    let content = Directory::decode(&bytes, file(1), true).unwrap();
    let mint = Mint::new();
    let mut tables = attach();
    let cap = open(&mut tables, &mint, NodeId(1), HandleKind::Directory, 1);
    let observed = std::rc::Rc::new(std::cell::Cell::new(false));
    let signal = observed.clone();
    let built = MountTables::during_page_build(
        move || signal.set(true),
        || page(&mut tables, &cap, Cookie::START, 9, &content),
    )
    .unwrap();
    assert!(observed.get());
    assert_eq!(
        built
            .entries()
            .iter()
            .map(|entry| (entry.name.as_bytes(), entry.display, entry.next))
            .collect::<Vec<_>>(),
        [
            (b"small.txt".as_slice(), 2, Cookie(65_537)),
            (b"mid.bin".as_slice(), 4, Cookie(65_538)),
            (b"big.bin".as_slice(), 6, Cookie(65_539)),
        ]
    );
    tables.settle(Some(3)).unwrap();
    let HandleState::Directory(Some(snapshot)) = tables.handles.records.get(&1).unwrap().state
    else {
        panic!("accepted directory page has no snapshot");
    };
    assert!(matches!(
        snapshot.source,
        super::listing::Source::Fresh { count: 5, .. }
    ));
}

#[test]
fn start_begins_anew_even_when_the_accepted_page_is_empty() {
    let mint = Mint::new();
    let mut tables = attach();
    let root = MountTables::root();
    let cap = open(&mut tables, &mint, root, HandleKind::Directory, 1);
    let content = directory();
    let old = start_listing(&mut tables, &cap, &content);
    let new = page(&mut tables, &cap, Cookie::START, 10, &content).unwrap();
    assert_eq!(new.entries().len(), 3);
    let new_cookie = new.entries()[0].next;
    tables.settle(Some(3)).unwrap();
    assert_eq!(
        handle(&mut tables, &cap, root).unwrap().check_cookie(old),
        Err(VfsError::Stale)
    );

    let fresh_empty = empty_directory();
    let empty = page(&mut tables, &cap, Cookie::START, 11, &fresh_empty).unwrap();
    assert!(empty.ended());
    assert_eq!(empty.entries().len(), 0);
    tables.settle(Some(0)).unwrap();
    let empty_cookie = Cookie(((new_cookie.0 >> 16) + 1) * 65_536 + 1);
    let active = handle(&mut tables, &cap, root).unwrap();
    assert_eq!(active.check_cookie(new_cookie), Err(VfsError::Stale));
    assert_eq!(active.check_cookie(empty_cookie), Err(VfsError::Stale));
}

#[test]
fn full_counts_and_ids_refuse_without_wrapping() {
    let mint = Mint::new();
    let mut tables = attach();
    let root = MountTables::root();
    tables.nodes.records.get_mut(&root).unwrap().references = u64::MAX;
    assert_eq!(tables.prepare_lookup(file(1)).err(), Some(VfsError::Busy));
    assert_eq!(
        tables.nodes.records.get(&root).unwrap().references,
        u64::MAX
    );
    tables.forget(root, 1);
    assert_eq!(lookup(&mut tables, file(1)), root);
    assert_eq!(
        tables.nodes.records.get(&root).unwrap().references,
        u64::MAX
    );

    tables.nodes.last_node = u64::MAX - 1;
    assert_eq!(tables.prepare_lookup(file(2)).unwrap(), NodeId(u64::MAX));
    tables.settle(None).unwrap();
    assert_eq!(tables.prepare_lookup(file(2)).err(), Some(VfsError::Busy));
    assert_eq!(tables.node(NodeId(u64::MAX)), Err(VfsError::Stale));

    tables.handles.last_handle = u64::MAX - 1;
    let last = tables
        .prepare_handle(&mint, root, HandleKind::Directory, LOCATION, 1)
        .unwrap();
    assert_eq!(last.handle(), HandleId(u64::MAX));
    assert_eq!(tables.check_open_room(), Err(VfsError::Busy));
    assert_eq!(tables.handles.records.len(), 0);
}

#[test]
fn identity_and_open_refusals_leave_reservation_counters_intact() {
    let mint = Mint::new();
    let mut tables = attach();
    let root = MountTables::root();
    let foreign = FileId {
        volume: VolumeId(40),
        ..file(2)
    };
    assert_eq!(
        tables.prepare_lookup(foreign).err(),
        Some(VfsError::CrossDevice)
    );
    assert_eq!(lookup(&mut tables, file(2)), NodeId(2));
    assert_eq!(
        lookup(
            &mut tables,
            FileId {
                uniquifier: Uniquifier(2),
                ..file(2)
            }
        ),
        NodeId(3)
    );
    let caller = tables.attest(&mint, WHO, || Ok(1)).unwrap();
    for (node, kind, evidence, nonce, expected) in [
        (
            NodeId(9),
            HandleKind::Directory,
            LOCATION,
            2,
            VfsError::Stale,
        ),
        (
            root,
            HandleKind::Directory,
            LOCATION,
            caller.nonce(),
            VfsError::Busy,
        ),
        (
            root,
            HandleKind::Directory,
            LocationEvidence {
                read_only_id: None,
                ..LOCATION
            },
            2,
            VfsError::Offline,
        ),
        (
            root,
            HandleKind::Directory,
            location_changes()[0],
            2,
            VfsError::Stale,
        ),
    ] {
        assert_eq!(
            tables
                .prepare_handle(&mint, node, kind, evidence, nonce)
                .err(),
            Some(expected)
        );
        assert_eq!(tables.handles.last_handle, 0);
    }
    let cap = open(&mut tables, &mint, root, HandleKind::Directory, 2);
    assert_eq!(
        tables
            .prepare_handle(&mint, root, HandleKind::Directory, LOCATION, 2)
            .err(),
        Some(VfsError::Busy)
    );
    assert_eq!(tables.handles.last_handle, 1);
    tables.end_request();
    assert_eq!(
        tables.attest(&mint, WHO, || Ok(2)).err(),
        Some(VfsError::Busy)
    );
    assert_eq!(handle(&mut tables, &cap, root).unwrap().file(), file(1));
}

#[test]
fn pin_reconciliation_ends_every_kept_mark_and_preserves_fresh_marks() {
    let mint = Mint::new();
    let mut tables = attach();
    let root = MountTables::root();
    let content = directory();
    let mut caps = Vec::new();
    let mut cookies = Vec::new();
    for id in 1..=4 {
        let cap = open(&mut tables, &mint, root, HandleKind::Directory, id);
        let built = page(&mut tables, &cap, Cookie::START, 9, &content).unwrap();
        cookies.push(built.entries()[0].next);
        let reservation = tables
            .claim_page(tables.test_reservation(), id != 3)
            .unwrap();
        assert!(tables.reservation_matches(reservation));
        tables.settle(Some(1)).unwrap();
        let record = tables
            .handles
            .records
            .values()
            .find(|record| record.id == cap.handle())
            .unwrap();
        assert!(
            matches!(record.state, HandleState::Directory(Some(snapshot)) if (snapshot.source == super::listing::Source::Kept) == (id != 3))
        );
        caps.push(cap);
    }
    tables.reconcile_pins(|id| id == HandleId(4), None, false);
    for (cap, cookie) in caps.iter().zip(cookies) {
        assert_eq!(
            handle(&mut tables, cap, root).unwrap().check_cookie(cookie),
            if matches!(cap.handle(), HandleId(3 | 4)) {
                Ok(())
            } else {
                Err(VfsError::Stale)
            }
        );
    }
}

#[test]
fn exhausted_marks_preserve_the_accepted_snapshot() {
    let mint = Mint::new();
    let mut tables = attach();
    let cap = open(
        &mut tables,
        &mint,
        MountTables::root(),
        HandleKind::Directory,
        1,
    );
    let content = directory();
    let old = start_listing(&mut tables, &cap, &content);
    tables.test_set_last_mark((1 << 47) - 1);
    assert_eq!(
        page(&mut tables, &cap, Cookie::START, 9, &content).unwrap_err(),
        VfsError::Busy
    );
    assert_eq!(
        handle(&mut tables, &cap, MountTables::root())
            .unwrap()
            .check_cookie(old),
        Ok(())
    );
}
