// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Listing and acknowledgment semantics across real directory reads.

use super::*;
use ironafs_test_support::wire::read_fixture;
use ironafs_time::{Registration, Waker, Watch, WatchFull};
use std::sync::Mutex;

#[derive(Default)]
struct PageCancel(Mutex<Flag>);

impl PageCancel {
    fn fire(&self) {
        self.0.lock().unwrap().fire();
    }

    fn reset(&self) {
        *self.0.lock().unwrap() = Flag::default();
    }
}

impl Watch for PageCancel {
    fn is_set(&self) -> bool {
        self.0.lock().unwrap().is_set()
    }

    fn register(&self, waker: Arc<dyn Waker>) -> Result<Registration, WatchFull> {
        self.0.lock().unwrap().register(waker)
    }

    fn deregister(&self, registration: Registration) {
        self.0.lock().unwrap().deregister(registration);
    }
}

#[derive(Clone, Copy, Debug)]
enum KindEnd {
    Cancel,
    ClockFault,
    ClockDoubt,
    BeforeBatch,
}

#[track_caller]
fn kind_refusal_discards_page_and_next_request_works(two_volumes: bool, end: KindEnd) {
    let rig = Rig::new();
    rig.time.advance(Duration::from_millis(1));
    let mut owner = rig.owner();
    let cancel = Arc::new(PageCancel::default());
    let mut mount = if two_volumes {
        crossings::qualified_start(&rig);
        MountRunner::start_two_volumes(
            &mut owner,
            rig.mount_config(&[FILE]),
            crate::vl_fs::crossing::SECOND,
            Mint::new(),
            &rig.cap_draw,
            cancel.clone(),
        )
    } else {
        rig.queue(&[&rig.frames.replies[2]]);
        MountRunner::start(
            &mut owner,
            rig.mount_config(&FILE_ADDRESSES),
            Mint::new(),
            &rig.cap_draw,
            cancel.clone(),
        )
    }
    .unwrap();
    let dir = rig.open_directory(&mut mount);
    let (status, data) = rig.directory(21);
    rig.queue(&[&status, &data]);
    let page = listing(rig.page(&mut mount, &dir, ROOT, Cookie::START));
    let rejected = page.entries()[0].next;
    let before = rig.calls().len();
    let handed = !matches!(end, KindEnd::BeforeBatch);
    if handed {
        let time = rig.time.clone();
        let cancel = cancel.clone();
        rig.script.after_next_send(move || match end {
            KindEnd::Cancel => cancel.fire(),
            KindEnd::ClockFault => time.samples([None]),
            KindEnd::ClockDoubt => time.regress(Duration::from_nanos(1)),
            KindEnd::BeforeBatch => panic!("expected a handed-call fault"),
        });
    } else {
        rig.time.samples([None]);
    }

    let (held, error) = match mount.directory_kinds(1) {
        Ok(_) => (HeldReply::Answer, None),
        Err(error) => (HeldReply::Error, Some(error)),
    };
    assert_eq!(
        &rig.calls()[before..],
        if handed { &[65_536][..] } else { &[] }
    );
    let checked = mount.check(held);
    let error = checked.err().or(error);
    mount.settle(SettledReply::NotAccepted);
    assert_eq!(
        error,
        Some(if matches!(end, KindEnd::Cancel) {
            VfsError::Interrupted
        } else {
            VfsError::TimedOut
        }),
        "{end:?}, two volumes: {two_volumes}"
    );
    assert_eq!(held, HeldReply::Error);
    assert_eq!(
        checked,
        if matches!(end, KindEnd::ClockDoubt) {
            Err(VfsError::TimedOut)
        } else {
            Ok(())
        }
    );
    assert!(!mount.end());
    cancel.reset();

    if handed {
        rig.fs_connection.set(rig.fs_connection.get() + 4);
        rig.fs_call.set(0);
    }
    rig.queue(&[&status, &data]);
    let next = listing(rig.page(&mut mount, &dir, ROOT, Cookie::START));
    assert_eq!(next.entries().len(), page.entries().len());
    finish(
        &mut mount,
        HeldReply::Answer,
        SettledReply::Accepted {
            entries: next.entries().len(),
        },
    );
    let trace = requests_on_wire(&rig.script);
    assert_eq!(
        &trace.last().unwrap().0[4..8],
        &rig.fs_connection.get().to_be_bytes()
    );
    refused(rig.page(&mut mount, &dir, ROOT, rejected), VfsError::Stale);
    finish(&mut mount, HeldReply::Answer, ACCEPTED);
}

#[test]
fn kind_cancel_keeps_single_volume_mount() {
    kind_refusal_discards_page_and_next_request_works(false, KindEnd::Cancel);
}

#[test]
fn kind_cancel_keeps_two_volume_mount() {
    kind_refusal_discards_page_and_next_request_works(true, KindEnd::Cancel);
}

#[test]
fn kind_clock_fault_keeps_single_volume_mount() {
    kind_refusal_discards_page_and_next_request_works(false, KindEnd::ClockFault);
}

#[test]
fn kind_clock_fault_keeps_two_volume_mount() {
    kind_refusal_discards_page_and_next_request_works(true, KindEnd::ClockFault);
}

#[test]
fn kind_clock_doubt_keeps_single_volume_mount() {
    kind_refusal_discards_page_and_next_request_works(false, KindEnd::ClockDoubt);
}

#[test]
fn kind_clock_doubt_keeps_two_volume_mount() {
    kind_refusal_discards_page_and_next_request_works(true, KindEnd::ClockDoubt);
}

#[test]
fn kind_clock_fault_before_batch_still_fails_page() {
    kind_refusal_discards_page_and_next_request_works(false, KindEnd::BeforeBatch);
}

#[test]
fn f76_published_kind_hint_never_answers_lookup_attributes_or_access() {
    let rig = Rig::new();
    let mut owner = rig.owner();
    let mut mount = rig.mount(&mut owner);
    let dir = rig.open_directory(&mut mount);
    let (status, data) = rig.directory(21);
    rig.queue(&[&status, &data]);
    let page = listing(rig.page(&mut mount, &dir, ROOT, Cookie::START));
    assert_eq!(page.entries()[0].name.as_bytes(), b"small.txt");

    let fixtures =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../ironafs-proto/tests/fixtures");
    let mixed = read_fixture(&fixtures, "fs/fs-inline-bulk-mixed.reply.hex");
    let one = 1_u32.to_be_bytes();
    let kind = [
        one.as_slice(),
        &mixed[4..88],
        &one,
        &mixed[260..272],
        &mixed[296..320],
    ]
    .concat();
    rig.script.would_block();
    rig.fs(&kind);
    let before = rig.calls().len();
    assert_eq!(mount.directory_kinds(1), Ok(vec![Some(NodeKind::File)]));
    assert_eq!(&rig.calls()[before..], &[65_536]);
    finish(
        &mut mount,
        HeldReply::Answer,
        SettledReply::Accepted { entries: 1 },
    );

    let before = rig.calls().len();
    let Reply::Entry(child) = rig
        .lookup_with_status(&mut mount, b"small.txt", 21, &status)
        .outcome
        .unwrap()
    else {
        panic!("expected a fresh entry");
    };
    assert_eq!(child.kind, NodeKind::Directory);
    finish(&mut mount, HeldReply::Answer, ACCEPTED);
    assert_eq!(&rig.calls()[before..], &[527, 533, 132, 65_537, 132]);

    let before = rig.calls().len();
    let attributes = status_body(&rig.frames, 2, 4096, [8, 8]);
    rig.queue(&[&attributes]);
    let (env, caller) = rig.caller(&mut mount);
    let result = mount.answer(
        &env,
        MountRequest::GetAttributes {
            caller: &caller,
            node: child.node,
        },
    );
    let Reply::Attributes(attrs) = result.outcome.unwrap() else {
        panic!("expected fresh attributes");
    };
    assert_eq!(
        (attrs.kind, attrs.size.bytes()),
        (NodeKind::Directory, 4096)
    );
    finish(&mut mount, HeldReply::Answer, ACCEPTED);
    assert_eq!(&rig.calls()[before..], &[527, 533, 132]);

    let before = rig.calls().len();
    let denied = status_body(&rig.frames, 2, 4096, [0, 0]);
    rig.queue(&[&denied]);
    let (env, caller) = rig.caller(&mut mount);
    refused(
        mount.answer(
            &env,
            MountRequest::Access {
                caller: &caller,
                node: child.node,
                mask: AccessMask::from_bits(AccessMask::EXECUTE).unwrap(),
            },
        ),
        VfsError::Access,
    );
    finish(&mut mount, HeldReply::Answer, ACCEPTED);
    assert_eq!(&rig.calls()[before..], &[527, 533, 132]);
    let sent = requests_on_wire(&rig.script);
    assert_eq!(&sent.last().unwrap().0[36..40], &2_u32.to_be_bytes());
}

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
