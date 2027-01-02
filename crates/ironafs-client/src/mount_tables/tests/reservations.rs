// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Reply settlement across separate calls and intervening state changes.

use super::{
    Attestation, Cookie, DataVersion, Directory, HandleKind, LOCATION, ListingBudget, Mint,
    MountTables, VfsError, WHO, attach, directory, empty_directory_page, file, handle,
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
fn the_open_reply_matches_the_reserved_capability() {
    use ironafs_vfs::Reply;

    let mint = Mint::new();
    let mut tables = attach();
    let cap = tables
        .prepare_handle(
            &mint,
            MountTables::root(),
            HandleKind::Directory,
            LOCATION,
            1,
        )
        .unwrap();
    let other = mint.handle(cap.binding(), cap.handle(), 2);
    assert!(
        tables
            .reserve_reply(&Ok(Reply::DirectoryOpened(cap)))
            .unwrap()
            .is_some()
    );
    assert_eq!(
        tables
            .reserve_reply(&Ok(Reply::DirectoryOpened(other)))
            .err(),
        Some(VfsError::Protocol)
    );
}

#[test]
fn the_page_reply_matches_the_reserved_cookie_positions() {
    use ironafs_vfs::{Listing, Reply};

    let mint = Mint::new();
    let mut tables = attach();
    let cap = open(
        &mut tables,
        &mint,
        MountTables::root(),
        HandleKind::Directory,
        1,
    );
    let listing = page(&mut tables, &cap, Cookie::START, 9, &directory()).unwrap();
    let mut entries = listing.entries().to_vec();
    entries.first_mut().unwrap().next.0 += 1;
    let other = Listing::new(entries, listing.ended()).unwrap();
    assert!(
        tables
            .reserve_reply(&Ok(Reply::Listing(listing)))
            .unwrap()
            .is_some()
    );
    assert_eq!(
        tables.reserve_reply(&Ok(Reply::Listing(other))).err(),
        Some(VfsError::Protocol)
    );
    let empty = Listing::new(Vec::new(), true).unwrap();
    assert_eq!(
        tables.reserve_reply(&Ok(Reply::Listing(empty))).err(),
        Some(VfsError::Protocol)
    );
}

#[test]
fn a_page_claim_rechecks_the_admitted_snapshot_even_at_the_same_cookie() {
    use crate::mount_tables::handles::HandleState;
    let mint = Mint::new();
    let mut tables = attach();
    let root = MountTables::root();
    let cap = open(&mut tables, &mint, root, HandleKind::Directory, 1);
    let content = directory();
    let first = page(&mut tables, &cap, Cookie::START, 9, &content).unwrap();
    let cookie = first.entries().first().unwrap().next;
    tables.settle(Some(1)).unwrap();
    let held = handle(&mut tables, &cap, root).unwrap();
    let basic_claim = held.claim();
    let claim = held.claim_page(cookie).unwrap();
    assert_eq!(tables.check_handle_claim(&claim, false), Ok(()));
    let record = tables.handles.records.get_mut(&cap.nonce()).unwrap();
    let original = core::mem::replace(&mut record.state, HandleState::File);
    assert_eq!(
        tables.check_handle_claim(&basic_claim, false),
        Err(VfsError::Stale)
    );
    tables.handles.records.get_mut(&cap.nonce()).unwrap().state = original;
    page(&mut tables, &cap, cookie, 9, &content).unwrap();
    tables.settle(Some(1)).unwrap();
    handle(&mut tables, &cap, root)
        .unwrap()
        .check_cookie(cookie)
        .unwrap();
    assert_eq!(
        tables.check_handle_claim(&claim, false),
        Err(VfsError::Stale)
    );
}

#[test]
fn forget_invalidates_a_reserved_lookup_without_restoring_a_balance() {
    let mut tables = attach();
    let root = MountTables::root();
    assert_eq!(lookup(&mut tables, file(1)), root);
    assert_eq!(tables.prepare_lookup(file(1)), Ok(root));
    tables.forget(root, 1);
    tables.settle(Some(0)).unwrap();
    assert_eq!(tables.nodes.records.get(&root).unwrap().references, 0);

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
    let caller = tables.attest(&mint, WHO, || Ok(1)).unwrap();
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
    assert_eq!(
        tables.attest(&mint, WHO, || Ok(20)).err(),
        Some(VfsError::Busy)
    );
    assert_eq!(
        tables
            .attest(&mint, Attestation::FuseUid { uid: 0 }, || Ok(21))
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
    assert_eq!(
        tables.attest(&mint, WHO, || Ok(22)).err(),
        Some(VfsError::Busy)
    );
    assert!(tables.caller.is_none());
    assert_eq!(handle(&mut tables, &cap, root).err(), Some(VfsError::Stale));
    tables.settle(Some(0)).unwrap();

    let content = directory();
    let old = start_listing(&mut tables, &cap, &content);
    let next = page(&mut tables, &cap, Cookie::START, 10, &content).unwrap();
    let new = next.entries()[0].next;
    assert_eq!(
        tables.attest(&mint, WHO, || Ok(23)).err(),
        Some(VfsError::Busy)
    );
    assert!(tables.caller.is_none());
    let active = handle(&mut tables, &cap, root).unwrap();
    assert_eq!(active.check_cookie(old), Ok(()));
    assert_eq!(active.check_cookie(new), Err(VfsError::Stale));
    tables.settle(Some(1)).unwrap();
    let active = handle(&mut tables, &cap, root).unwrap();
    assert_eq!(active.check_cookie(old), Err(VfsError::Stale));
    assert_eq!(active.check_cookie(new), Ok(()));
    assert_eq!(tables.layer_faults(), 0);
    assert_eq!(tables.attest(&mint, WHO, || Ok(24)).unwrap().nonce(), 24);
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

    let (short, _) = handle(&mut tables, &cap, root)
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

#[test]
fn a_page_claim_accepts_only_its_recorded_snapshot_ending() {
    for change in [
        "ending",
        "other handle",
        "other snapshot",
        "later snapshot",
        "unrecorded",
        "continuation",
        "unjustified continuation",
    ] {
        let mint = Mint::new();
        let mut tables = attach();
        let root = MountTables::root();
        let content = directory();
        let first = open(&mut tables, &mint, root, HandleKind::Directory, 1);
        let second = open(&mut tables, &mint, root, HandleKind::Directory, 2);
        for cap in [&first, &second] {
            page(&mut tables, cap, Cookie::START, 9, &content).unwrap();
            tables.claim_page(tables.test_reservation(), true).unwrap();
            tables.settle(Some(1)).unwrap();
        }
        let mut claim = handle(&mut tables, &first, root)
            .unwrap()
            .claim_page(if change.ends_with("continuation") {
                Cookie(65_537)
            } else {
                Cookie::START
            })
            .unwrap();
        if change == "other snapshot" {
            page(&mut tables, &first, Cookie::START, 9, &content).unwrap();
            tables.claim_page(tables.test_reservation(), true).unwrap();
            tables.settle(Some(1)).unwrap();
        }
        if change == "unrecorded" {
            tables
                .handles
                .records
                .get_mut(&first.nonce())
                .unwrap()
                .state = super::HandleState::Directory(None);
        } else {
            tables.reconcile_pins(
                |id| change == "other handle" && id == first.handle(),
                Some(&mut claim),
                change == "continuation",
            );
        }
        if matches!(change, "later snapshot" | "other handle") {
            page(&mut tables, &first, Cookie::START, 9, &content).unwrap();
            tables.settle(Some(1)).unwrap();
        }
        assert_eq!(
            tables.check_handle_claim(&claim, false),
            if matches!(change, "ending" | "continuation") {
                Ok(())
            } else {
                Err(VfsError::Stale)
            },
            "{change}"
        );
    }
}
