// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Listing and acknowledgment semantics across real directory reads.

use super::*;
use ironafs_test_support::wire::read_fixture;

#[test]
fn names_need_grant() {
    let rig = Rig::new();
    let mut owner = rig.owner();
    let mut mount = rig.mount(&mut owner);
    let dir = rig.open_directory(&mut mount);
    let (status, data) = rig.directory(21);
    rig.queue(&[&status, &data]);
    let page = listing(rig.page(&mut mount, &dir, ROOT, Cookie::START));
    let end = page.entries().last().unwrap().next;
    finish(
        &mut mount,
        HeldReply::Answer,
        SettledReply::Accepted { entries: 3 },
    );
    for masks in [[0, 0], [0, 8]] {
        let planning = status_body(&rig.frames, 2, 2048, masks);
        rig.queue(&[&planning]);
        let (env, caller) = rig.caller(&mut mount);
        refused(
            mount.answer(
                &env,
                MountRequest::OpenDirectory {
                    caller: &caller,
                    node: ROOT,
                },
            ),
            VfsError::Access,
        );
        finish(&mut mount, HeldReply::Answer, ACCEPTED);
        let mut fetched = data.clone();
        patch(&mut fetched, STATUS_START + 28, masks[0]);
        patch(&mut fetched, STATUS_START + 32, masks[1]);
        for name in [b"small.txt".as_slice(), b"absent"] {
            rig.queue(&[&status, &fetched]);
            let (env, caller) = rig.caller(&mut mount);
            refused(
                mount.answer(
                    &env,
                    MountRequest::Lookup {
                        caller: &caller,
                        parent: ROOT,
                        name: Name::new(name).unwrap(),
                    },
                ),
                VfsError::Access,
            );
            finish(&mut mount, HeldReply::Answer, ACCEPTED);
        }
        for cookie in [Cookie::START, end] {
            rig.queue(&[&status, &fetched]);
            refused(rig.page(&mut mount, &dir, ROOT, cookie), VfsError::Access);
            finish(&mut mount, HeldReply::Answer, ACCEPTED);
        }
    }
    // An undecided planning status can be followed by a fresh grant.
    let undecided = status_body(&rig.frames, 2, 2048, [0, 8]);
    rig.queue(&[&undecided, &data]);
    assert_eq!(listing(rig.page(&mut mount, &dir, ROOT, end)).entries(), []);
    finish(&mut mount, HeldReply::Answer, ACCEPTED);
}

#[test]
fn later_page_is_compared() {
    let rig = Rig::new();
    let mut owner = rig.owner();
    let mut mount = rig.mount(&mut owner);
    let dir = rig.open_directory(&mut mount);
    let (status, data) = rig.directory(21);
    rig.queue(&[&status, &data]);
    let first = listing(rig.page(&mut mount, &dir, ROOT, Cookie::START));
    finish(
        &mut mount,
        HeldReply::Answer,
        SettledReply::Accepted { entries: 3 },
    );
    let (new_status, new_data) = rig.directory(22);
    let fixture_root =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../ironafs-proto/tests/fixtures");
    let fewer = read_fixture(&fixture_root, "directory/directory-17-octet-name.page.hex");
    let different_count = data_body(&fewer, &status);
    for cookie in [first.entries()[0].next, first.entries()[2].next] {
        for (status, body) in [(&new_status, &new_data), (&status, &different_count)] {
            rig.queue(&[status, body]);
            refused(rig.page(&mut mount, &dir, ROOT, cookie), VfsError::Stale);
            finish(&mut mount, HeldReply::Answer, ACCEPTED);
        }
    }
}

#[test]
fn foreign_cookies() {
    let rig = Rig::new();
    let mut owner = rig.owner();
    let mut mount = rig.mount(&mut owner);
    let dir = rig.open_directory(&mut mount);
    let foreign = rig.open_directory(&mut mount);
    let (status, data) = rig.directory(21);
    rig.queue(&[&status, &data]);
    let first = listing(rig.page(&mut mount, &dir, ROOT, Cookie::START));
    let old = first.entries()[0].next;
    finish(
        &mut mount,
        HeldReply::Answer,
        SettledReply::Accepted { entries: 3 },
    );
    let before = rig.calls();
    refused(rig.page(&mut mount, &foreign, ROOT, old), VfsError::Stale);
    finish(&mut mount, HeldReply::Answer, ACCEPTED);
    assert_eq!(rig.calls(), before);
    rig.queue(&[&status, &data]);
    let second = listing(rig.page(&mut mount, &dir, ROOT, Cookie::START));
    finish(
        &mut mount,
        HeldReply::Answer,
        SettledReply::Accepted { entries: 3 },
    );
    let now = second.entries()[0].next.0;
    let before = rig.calls();
    for cookie in [old, Cookie(now | (1 << 63)), Cookie(1), Cookie(65_535)] {
        refused(rig.page(&mut mount, &dir, ROOT, cookie), VfsError::Stale);
        finish(&mut mount, HeldReply::Answer, ACCEPTED);
    }
    assert_eq!(rig.calls(), before);
}

#[test]
fn only_delivered_cookies() {
    let rig = Rig::new();
    let mut owner = rig.owner();
    let mut mount = rig.mount(&mut owner);
    let dir = rig.open_directory(&mut mount);
    let (status, data) = rig.directory(21);
    rig.queue(&[&status, &data]);
    let first = listing(rig.page(&mut mount, &dir, ROOT, Cookie::START));
    assert_eq!(
        first
            .entries()
            .iter()
            .map(|entry| (entry.name.as_bytes(), entry.display, entry.kind))
            .collect::<Vec<_>>(),
        [
            (b"small.txt".as_slice(), 2, None),
            (b"mid.bin", 4, None),
            (b"big.bin", 6, None)
        ]
    );
    let head = first.entries()[0].next;
    let last = first.entries()[2].next;
    finish(
        &mut mount,
        HeldReply::Answer,
        SettledReply::Accepted { entries: 1 },
    );
    let before = rig.calls();
    refused(rig.page(&mut mount, &dir, ROOT, last), VfsError::Stale);
    finish(&mut mount, HeldReply::Answer, ACCEPTED);
    assert_eq!(rig.calls(), before);
    rig.queue(&[&status, &data]);
    let next = listing(rig.page(&mut mount, &dir, ROOT, head));
    assert_eq!(next.entries()[0].name.as_bytes(), b"mid.bin");
    finish(
        &mut mount,
        HeldReply::Answer,
        SettledReply::Accepted { entries: 2 },
    );
    rig.queue(&[&status, &data]);
    let _ = listing(rig.page(&mut mount, &dir, ROOT, head));
    finish(
        &mut mount,
        HeldReply::Answer,
        SettledReply::Accepted { entries: 1 },
    );
    rig.queue(&[&status, &data]);
    let empty = listing(rig.page(&mut mount, &dir, ROOT, last));
    assert!(empty.ended());
    assert_eq!(empty.entries(), []);
    assert_eq!(mount.check(HeldReply::Answer), Ok(()));
    mount.settle(SettledReply::Accepted { entries: 1 });
    assert!(mount.end());
}

#[test]
fn start_begins_anew() {
    let rig = Rig::new();
    let mut owner = rig.owner();
    let mut mount = rig.mount(&mut owner);
    let dir = rig.open_directory(&mut mount);
    let (status, data) = rig.directory(21);
    rig.queue(&[&status, &data]);
    let first = listing(rig.page(&mut mount, &dir, ROOT, Cookie::START));
    let old = first.entries()[0].next;
    finish(
        &mut mount,
        HeldReply::Answer,
        SettledReply::Accepted { entries: 3 },
    );
    let (status, mut data) = rig.directory(22);
    // Keep the page header and remove all allocated records.
    data[12..STATUS_START].fill(0);
    rig.queue(&[&status, &data]);
    let second = listing(rig.page(&mut mount, &dir, ROOT, Cookie::START));
    assert_eq!(second.entries(), []);
    assert!(second.ended());
    finish(&mut mount, HeldReply::Answer, ACCEPTED);
    let not_delivered = Cookie((((old.0 >> 16) + 1) << 16) | 1);
    let before = rig.calls();
    for cookie in [old, not_delivered] {
        refused(rig.page(&mut mount, &dir, ROOT, cookie), VfsError::Stale);
        finish(&mut mount, HeldReply::Answer, ACCEPTED);
    }
    assert_eq!(rig.calls(), before);
}

#[test]
fn refused_reply_records_nothing() {
    let rig = Rig::new();
    let mut owner = rig.owner();
    let mut mount = rig.mount(&mut owner);
    let dir = rig.open_directory(&mut mount);
    let (status, data) = rig.directory(21);
    rig.queue(&[&status, &data]);
    let first = listing(rig.page(&mut mount, &dir, ROOT, Cookie::START));
    let old = first.entries()[0].next;
    finish(
        &mut mount,
        HeldReply::Answer,
        SettledReply::Accepted { entries: 3 },
    );
    rig.queue(&[&status, &data]);
    let replaced = listing(rig.page(&mut mount, &dir, ROOT, Cookie::START));
    let replacement_cookie = replaced.entries()[0].next;
    finish(&mut mount, HeldReply::Error, SettledReply::NotAccepted);
    refused(
        rig.page(&mut mount, &dir, ROOT, replacement_cookie),
        VfsError::Stale,
    );
    finish(&mut mount, HeldReply::Answer, ACCEPTED);
    rig.queue(&[&status, &data]);
    assert_eq!(
        listing(rig.page(&mut mount, &dir, ROOT, old))
            .entries()
            .len(),
        2
    );
    finish(
        &mut mount,
        HeldReply::Answer,
        SettledReply::Accepted { entries: 2 },
    );

    let discarded = entry(rig.lookup(&mut mount, b"small.txt", 21));
    finish(&mut mount, HeldReply::Error, SettledReply::NotAccepted);
    let recorded = rig.add_file(&mut mount);
    assert_ne!(discarded, recorded);
    let held = entry(rig.lookup(&mut mount, b"small.txt", 21));
    assert_eq!(held, recorded);
    finish(&mut mount, HeldReply::Error, SettledReply::NotAccepted);
    mount.forget(recorded, 1);
    let (env, caller) = rig.caller(&mut mount);
    refused(
        mount.answer(
            &env,
            MountRequest::GetAttributes {
                caller: &caller,
                node: recorded,
            },
        ),
        VfsError::Stale,
    );
    finish(&mut mount, HeldReply::Answer, ACCEPTED);

    rig.queue(&[&status]);
    let (env, caller) = rig.caller(&mut mount);
    let Reply::DirectoryOpened(unaccepted) = mount
        .answer(
            &env,
            MountRequest::OpenDirectory {
                caller: &caller,
                node: ROOT,
            },
        )
        .outcome
        .unwrap()
    else {
        panic!("expected an open reservation");
    };
    assert_eq!(mount.check(HeldReply::Answer), Ok(()));
    mount.settle(SettledReply::NotAccepted);
    assert!(mount.end());
    assert_eq!(
        mount.release(HandleKind::Directory, ROOT, &unaccepted),
        Ok(())
    );
}
