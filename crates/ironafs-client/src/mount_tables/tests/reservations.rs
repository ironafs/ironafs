// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Reply settlement across separate calls and intervening state changes.

use ironafs_vfs::CallerCap;

use super::{
    Attestation, Cookie, DataVersion, Directory, HandleKind, LOCATION, ListingBudget, Mint,
    MountTables, NodeId, VfsError, WHO, attach, directory, empty_directory_page, file, handle,
    location_changes, lookup, open, page, start_listing,
};

#[test]
fn a_second_prepare_leaves_the_waiting_effect_unchanged() {
    let mint = Mint::new();
    let mut tables = attach();
    let root = MountTables::root();
    let cap = open(&mut tables, &mint, root, HandleKind::Directory, 1);
    let node = tables.prepare_lookup(file(2)).unwrap();
    assert_eq!(tables.prepare_lookup(file(3)), Err(VfsError::Busy));
    assert_eq!(
        tables
            .prepare_handle(&mint, root, HandleKind::Directory, LOCATION, 2)
            .err(),
        Some(VfsError::Busy),
    );
    assert_eq!(
        page(&mut tables, &cap, Cookie::START, 9, &directory()),
        Err(VfsError::Busy)
    );
    assert_eq!(tables.node(node), Err(VfsError::Stale));
    tables.settle(Some(0)).unwrap();
    assert_eq!(tables.node(node), Ok(file(2)));
    assert_eq!(tables.nodes.last_node, 2);
    assert_eq!(tables.handles.last_handle, 1);
    assert_eq!(tables.handles.marks.last_mark, 0);
}

#[test]
fn nonpage_and_empty_settlements_refuse_entries_and_consume_the_effect() {
    let mint = Mint::new();
    let mut tables = attach();
    let root = MountTables::root();
    assert_eq!(tables.settle(None), Ok(()));
    assert_eq!(tables.settle(Some(0)), Ok(()));
    assert_eq!(tables.settle(Some(1)), Err(VfsError::Protocol));

    let id = tables.prepare_lookup(file(2)).unwrap();
    assert_eq!(tables.settle(Some(1)), Err(VfsError::Protocol));
    assert_eq!(tables.settle(Some(0)), Ok(()));
    assert_eq!(tables.node(id), Err(VfsError::Stale));

    let cap = tables
        .prepare_handle(&mint, root, HandleKind::Directory, LOCATION, 1)
        .unwrap();
    assert_eq!(tables.settle(Some(usize::MAX)), Err(VfsError::Protocol));
    assert_eq!(tables.settle(Some(0)), Ok(()));
    assert_eq!(handle(&mut tables, &cap, root).err(), Some(VfsError::Stale));
}

#[test]
fn forget_invalidates_a_reserved_lookup_without_restoring_a_balance() {
    let mut tables = attach();
    let root = MountTables::root();
    assert_eq!(lookup(&mut tables, file(1)), root);
    assert_eq!(tables.prepare_lookup(file(1)), Ok(root));
    tables.forget(root, 1);
    tables.settle(Some(0)).unwrap();
    assert_eq!(tables.nodes.records[&root].references, 0);

    let node = lookup(&mut tables, file(2));
    assert_eq!(tables.prepare_lookup(file(2)), Ok(node));
    tables.forget(node, 1);
    tables.settle(Some(0)).unwrap();
    assert_eq!(tables.node(node), Err(VfsError::Stale));
    assert_ne!(lookup(&mut tables, file(2)), node);
}

#[test]
fn end_request_abandons_the_open_and_caller_without_recycling_the_id() {
    let mint = Mint::new();
    let mut tables = attach();
    let root = MountTables::root();
    let caller = tables.attest(&mint, WHO, 1).unwrap();
    let cap = tables
        .prepare_handle(&mint, root, HandleKind::Directory, LOCATION, 2)
        .unwrap();
    tables.end_request();
    tables.settle(Some(0)).unwrap();
    assert_eq!(tables.check_caller(&caller), Err(VfsError::Stale));
    assert_eq!(handle(&mut tables, &cap, root).err(), Some(VfsError::Stale));

    let next = tables
        .prepare_handle(&mint, root, HandleKind::Directory, LOCATION, 2)
        .unwrap();
    assert_ne!(next.handle(), cap.handle());
    tables.settle(Some(0)).unwrap();
    assert_eq!(handle(&mut tables, &next, root).unwrap().file(), file(1));
}

#[test]
fn attestation_refuses_every_waiting_effect_without_changing_it() {
    let mint = Mint::new();
    let mut tables = attach();
    let root = MountTables::root();

    let node = tables.prepare_lookup(file(2)).unwrap();
    assert_eq!(tables.attest(&mint, WHO, 20).err(), Some(VfsError::Busy));
    assert_eq!(
        tables
            .attest(&mint, Attestation::FuseUid { uid: 0 }, 21)
            .err(),
        Some(VfsError::Access)
    );
    assert!(tables.caller.is_none());
    assert_eq!(tables.node(node), Err(VfsError::Stale));
    tables.settle(Some(0)).unwrap();
    assert_eq!(tables.node(node), Ok(file(2)));

    let cap = tables
        .prepare_handle(&mint, root, HandleKind::Directory, LOCATION, 1)
        .unwrap();
    assert_eq!(tables.attest(&mint, WHO, 22).err(), Some(VfsError::Busy));
    assert!(tables.caller.is_none());
    assert_eq!(handle(&mut tables, &cap, root).err(), Some(VfsError::Stale));
    tables.settle(Some(0)).unwrap();

    let content = directory();
    let old = start_listing(&mut tables, &cap, &content);
    let next = page(&mut tables, &cap, Cookie::START, 10, &content).unwrap();
    let new = next.entries()[0].next;
    assert_eq!(tables.attest(&mint, WHO, 23).err(), Some(VfsError::Busy));
    assert!(tables.caller.is_none());
    let active = handle(&mut tables, &cap, root).unwrap();
    assert_eq!(active.check_cookie(old), Ok(()));
    assert_eq!(active.check_cookie(new), Err(VfsError::Stale));
    tables.settle(Some(1)).unwrap();
    let active = handle(&mut tables, &cap, root).unwrap();
    assert_eq!(active.check_cookie(old), Err(VfsError::Stale));
    assert_eq!(active.check_cookie(new), Ok(()));
    assert_eq!(tables.layer_faults(), 0);
    assert_eq!(tables.attest(&mint, WHO, 24).unwrap().nonce(), 24);
}

#[test]
fn release_invalidates_a_reserved_page_only_after_release_validation() {
    let mint = Mint::new();
    let mut tables = attach();
    let root = MountTables::root();
    let cap = open(&mut tables, &mint, root, HandleKind::Directory, 1);
    let content = directory();
    let first = page(&mut tables, &cap, Cookie::START, 9, &content).unwrap();
    assert_eq!(
        tables.release(HandleKind::File, root, &cap),
        Err(VfsError::Stale)
    );
    tables.settle(Some(1)).unwrap();
    assert_eq!(
        handle(&mut tables, &cap, root)
            .unwrap()
            .check_cookie(first.entries()[0].next),
        Ok(())
    );

    let waiting = page(&mut tables, &cap, Cookie::START, 9, &content).unwrap();
    tables.release(HandleKind::Directory, root, &cap).unwrap();
    assert_eq!(tables.settle(Some(1)), Err(VfsError::Protocol));
    assert_eq!(handle(&mut tables, &cap, root).err(), Some(VfsError::Stale));
    let replacement = open(&mut tables, &mint, root, HandleKind::Directory, 1);
    assert_eq!(
        handle(&mut tables, &replacement, root)
            .unwrap()
            .check_cookie(waiting.entries()[0].next),
        Err(VfsError::Stale)
    );
    let next = page(&mut tables, &replacement, Cookie::START, 9, &content).unwrap();
    assert_ne!(next.entries()[0].next, waiting.entries()[0].next);
}

#[test]
fn finishing_invalidates_a_reserved_page_and_does_not_restore_its_cookies() {
    let mint = Mint::new();
    let mut tables = attach();
    let root = MountTables::root();
    let cap = open(&mut tables, &mint, root, HandleKind::Directory, 1);
    let content = directory();
    let old = start_listing(&mut tables, &cap, &content);
    let _ = page(&mut tables, &cap, Cookie::START, 10, &content).unwrap();
    let mut active = handle(&mut tables, &cap, root).unwrap();
    assert_eq!(active.check_location(LOCATION), Ok(()));
    assert_eq!(
        active.check_location(location_changes()[0]),
        Err(VfsError::Stale)
    );
    assert_eq!(tables.settle(Some(1)), Err(VfsError::Protocol));
    assert_eq!(tables.settle(Some(0)), Ok(()));
    assert_eq!(handle(&mut tables, &cap, root).err(), Some(VfsError::Stale));
    let replacement = open(&mut tables, &mint, root, HandleKind::Directory, 2);
    assert_eq!(
        handle(&mut tables, &replacement, root)
            .unwrap()
            .check_cookie(old),
        Err(VfsError::Stale)
    );
}

struct Runner {
    tables: MountTables,
}

impl Runner {
    fn answer(&mut self) -> Result<NodeId, VfsError> {
        self.tables.prepare_lookup(file(2))
    }

    fn check(&mut self, cap: &CallerCap) -> Result<(), VfsError> {
        self.tables.check_caller(cap)
    }

    fn settle(&mut self, accepted: bool) -> Result<(), VfsError> {
        self.tables.settle(accepted.then_some(0))
    }
}

#[test]
fn runner_owns_the_reservation_across_answer_check_and_settle() {
    let mint = Mint::new();
    let mut runner = Runner { tables: attach() };
    let caller = runner.tables.attest(&mint, WHO, 1).unwrap();
    let discarded = runner.answer().unwrap();
    assert_eq!(runner.check(&caller), Ok(()));
    assert_eq!(runner.tables.node(discarded), Err(VfsError::Stale));
    runner.settle(false).unwrap();
    runner.tables.end_request();
    assert_eq!(runner.tables.node(discarded), Err(VfsError::Stale));

    let caller = runner.tables.attest(&mint, WHO, 2).unwrap();
    let given = runner.answer().unwrap();
    assert_ne!(given, discarded);
    assert_eq!(runner.check(&caller), Ok(()));
    assert_eq!(runner.tables.node(given), Err(VfsError::Stale));
    runner.settle(true).unwrap();
    assert_eq!(runner.tables.node(given), Ok(file(2)));
}

fn ten_short_names() -> Directory {
    let mut bytes = empty_directory_page();
    // These one-byte names occupy their own buckets and single records.
    for (record, name) in (13_u16..).zip(b'a'..=b'j') {
        let bucket = 160 + 2 * usize::from(name);
        bytes[bucket..bucket + 2].copy_from_slice(&record.to_be_bytes());
        let offset = 32 * usize::from(record);
        bytes[offset + 4..offset + 8].copy_from_slice(&u32::from(record).to_be_bytes());
        bytes[offset + 11] = 1;
        bytes[offset + 12] = name;
    }
    Directory::decode(&bytes, file(1), true).unwrap()
}

#[test]
fn only_delivered_cookies_are_good_and_the_high_water_mark_never_recedes() {
    let mint = Mint::new();
    let mut tables = attach();
    let root = MountTables::root();
    let cap = open(&mut tables, &mint, root, HandleKind::Directory, 1);
    let content = ten_short_names();
    let first = page(&mut tables, &cap, Cookie::START, 9, &content).unwrap();
    assert_eq!(first.entries().len(), 10);
    assert!(first.ended());
    let entries = first.entries();
    tables.settle(Some(4)).unwrap();
    for index in [4, 9] {
        assert_eq!(
            handle(&mut tables, &cap, root)
                .unwrap()
                .check_cookie(entries[index].next),
            Err(VfsError::Stale)
        );
    }
    let rest = page(&mut tables, &cap, entries[3].next, 9, &content).unwrap();
    assert_eq!(rest.entries()[0].name.as_bytes(), b"e");
    assert_eq!(rest.entries().len(), 6);
    tables.settle(Some(6)).unwrap();

    let short = handle(&mut tables, &cap, root)
        .unwrap()
        .prepare_page(
            entries[0].next,
            DataVersion(9),
            &content,
            ListingBudget::new(28).unwrap(),
        )
        .unwrap();
    assert_eq!(short.entries().len(), 1);
    assert!(!short.ended());
    tables.settle(Some(1)).unwrap();
    let last = entries[9].next;
    assert_eq!(
        handle(&mut tables, &cap, root).unwrap().check_cookie(last),
        Ok(())
    );

    for cookie in [Cookie::START, entries[0].next] {
        let built = page(&mut tables, &cap, cookie, 9, &content).unwrap();
        assert_eq!(
            tables.settle(Some(built.entries().len() + 1)),
            Err(VfsError::Protocol)
        );
        assert_eq!(tables.settle(Some(1)), Err(VfsError::Protocol));
        assert_eq!(
            handle(&mut tables, &cap, root).unwrap().check_cookie(last),
            Ok(())
        );
    }
}
