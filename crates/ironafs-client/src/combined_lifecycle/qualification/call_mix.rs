// SPDX-FileCopyrightText: 2027 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Logical calls for two passes through the lab's long-listing mix.

use super::*;
use fill::VERSION;
use fixture::{STATUS_START, capture, data_body, status_body};
use ironafs_proto::{Vnode, fs::InlineBulkStatus};
use ironafs_vfs::{Cookie, ListingBudget, NodeId, NodeKind};

const STATUS: u32 = 132;
const FETCH: u32 = 65_537;
const SPAN: Duration = Duration::from_secs(20);

struct Calls<'a> {
    fixture: &'a TrialFixture,
    request: u64,
    file: u32,
}

impl Calls<'_> {
    fn next(&mut self) -> u64 {
        self.request += 1;
        self.request
    }

    fn queue(&mut self, bodies: &[&[u8]]) {
        file_replies(self.fixture, self.file, bodies);
        self.file += u32::try_from(bodies.len()).unwrap();
    }

    fn offer(&self, mount: &mut MountRunner<'_, '_, Script>, first: u64, vnode: u32) {
        self.offer_with_span(mount, first, vnode, SPAN);
    }

    fn offer_with_span(
        &self,
        mount: &mut MountRunner<'_, '_, Script>,
        first: u64,
        vnode: u32,
        span: Duration,
    ) {
        let handed = self.fixture.time.sample().unwrap().boot;
        let mut promises = fill::offers(handed, first, VERSION, span);
        for promise in &mut promises {
            promise.file.vnode = Vnode(vnode);
            if first == 3 && promise.data {
                promise.handed = BootDeadline::after(handed, Duration::from_millis(1))
                    .unwrap()
                    .instant();
            }
        }
        mount.test_owner().test_supply_promises(crate::combined_model::model_promise, promises);
    }

    fn lookup(
        &mut self,
        mount: &mut MountRunner<'_, '_, Script>,
        parent: NodeId,
        bytes: &[u8],
    ) -> NodeId {
        let Reply::Entry(entry) = fill::lookup_at(mount, self.next(), parent, bytes)
        .unwrap()
        else {
            panic!("expected an entry");
        };
        settle(mount, SettledReply::Accepted { entries: 0 });
        entry.node
    }

    fn kinds(&mut self, mount: &mut MountRunner<'_, '_, Script>, entries: usize) {
        for count in (0..entries).step_by(InlineBulkStatus::MAX_IDS) {
            let batch = (entries - count).min(InlineBulkStatus::MAX_IDS);
            self.queue(&[&fixture::bulk_reply(batch)]);
        }
        assert_eq!(mount.directory_kinds(entries), Ok(vec![Some(NodeKind::File); entries]));
    }

    fn page(
        &mut self,
        mount: &mut MountRunner<'_, '_, Script>,
        node: NodeId,
        cap: &HandleCap,
        cookie: Cookie,
    ) -> ironafs_vfs::Listing {
        let Reply::Listing(listing) = handle_answer(mount, self.next(), |_| {
            MountRequest::ReadDirectory {
                handle: cap,
                node,
                cookie,
                budget: ListingBudget::new(8192).unwrap(),
            }
        })
        .unwrap() else {
            panic!("expected a listing");
        };
        listing
    }

    fn pages(&mut self, mount: &mut MountRunner<'_, '_, Script>, node: NodeId, cap: &HandleCap) {
        let mut cookie = Cookie::START;
        for batch in 0..7 {
            let listing = self.page(mount, node, cap, cookie);
            let n = if batch < 6 { 128 } else { 0 };
            assert_eq!(listing.entries().len(), n);
            if let Some(last) = listing.entries().last() {
                cookie = last.next;
            } else {
                assert!(listing.ended());
            }
            drop(listing);
            if n != 0 {
                self.kinds(mount, n);
            }
            settle(mount, SettledReply::Accepted { entries: n });
        }
    }
}

#[test]
fn the_768_name_mix_uses_two_fills_and_no_later_parent_fetches() {
    let fixture = TrialFixture::new();
    let random = SeededRng::new(42);
    let mut owner = fixture.trial_owner();
    let mut mount = started(&fixture, &mut owner, &random);
    let mut script = Calls { fixture: &fixture, request: 0, file: 2 };
    let root_bytes = capture("directory/model-root.hex");
    let many_bytes = capture("directory/model-many.hex");
    let parent = |length: usize| {
        let mut status = fill::parent_status(&fixture, VERSION, [8; 2]);
        patch(&mut status, 12, u32::try_from(length).unwrap());
        status
    };
    let root = mount.root();
    let root_status = parent(root_bytes.len());
    let many_status = parent(many_bytes.len());
    let file_status = status_body(&fixture.frames, 1, 1, [0; 2]);
    for cold in [true, false] {
        let before = procedures(&fixture).len();
        if cold {
            queue_plain_location(&fixture, 3);
            script.offer(&mut mount, 3, 1);
            script.queue(&[&root_status, &data_body(&root_bytes, &root_status), &many_status]);
        } else {
            script.queue(&[&many_status]);
        }
        let many = script.lookup(&mut mount, root, b"many");
        assert_eq!(fill::state(&mut mount).0.len(), if cold { 1 } else { 2 });
        script.offer(&mut mount, 1, 5);
        script.queue(&[&many_status]);
        let cap = open::opendir_at(&mut mount, script.next(), many).unwrap();
        settle(&mut mount, SettledReply::Accepted { entries: 0 });
        assert_eq!(open::retained(&mut mount), [cap.handle()]);
        if cold {
            script.offer(&mut mount, 1, 5);
            script.queue(&[&many_status, &data_body(&many_bytes, &many_status)]);
        }
        script.pages(&mut mount, many, &cap);
        assert!(page::pinned(&mut mount, &cap));
        assert_eq!(fill::state(&mut mount).0, [(21, true), (21, true)]);
        mount.release(HandleKind::Directory, many, &cap).unwrap();

        let names: Vec<_> = (0..768)
            .map(|index| format!("entry-{index:04}-abcdefghijklmnopqrstuvwxyz"))
            .collect();
        for name in names.iter().cycle().take(1542) {
            script.queue(&[&file_status]);
            let child = script.lookup(&mut mount, many, name.as_bytes());
            mount.forget(child, 1);
        }
        for _ in 0..770 {
            script.queue(&[&many_status]);
            assert!(matches!(
                answer(&mut mount, script.next(), |caller, _| MountRequest::GetAttributes {
                    caller,
                    node: many,
                }),
                Ok(Reply::Attributes(_))
            ));
            settle(&mut mount, SettledReply::Accepted { entries: 0 });
        }
        mount.forget(many, 1);
        let calls = procedures(&fixture);
        let call_mix = &calls[before..];
        assert_eq!(call_mix.len(), if cold { 2344 } else { 2338 });
        let expected: Vec<_> = (if cold {
            &[527, 533, STATUS, FETCH, STATUS, STATUS, STATUS, FETCH][..]
        } else {
            &[STATUS, STATUS]
        }).iter().copied()
            .chain([InlineBulkStatus::OPCODE; 24])
            .chain([STATUS; 1542 + 770])
            .collect();
        assert_eq!(call_mix, expected);
    }
}

#[test]
fn lookup_counts_each_prefix_on_a_cold_and_a_bare_route() {
    for present in [false, true] {
        let fixture = TrialFixture::new();
        let random = SeededRng::new(42);
        let mut owner = fixture.trial_owner();
        let mut mount = started(&fixture, &mut owner, &random);
        let root = fill::parent_status(&fixture, VERSION, [8; 2]);
        let bytes = &fixture.frames.replies[3][8..STATUS_START];
        let child = status_body(&fixture.frames, 1, 4, [0; 2]);
        let mut script = Calls { fixture: &fixture, request: 0, file: 2 };
        for cold in [true, false] {
            let before = procedures(&fixture).len();
            if cold {
                queue_plain_location(&fixture, 3);
            }
            let data = data_body(bytes, &root);
            if present {
                script.queue(&[&root, &data, &child]);
                let parent = mount.root();
                script.lookup(&mut mount, parent, b"small.txt");
            } else {
                script.queue(&[&root, &data]);
                assert_eq!(fill::lookup(&mut mount, script.next(), b"absent").unwrap_err(), VfsError::NotFound);
                settle(&mut mount, SettledReply::Accepted { entries: 0 });
            }
            let mut expected = if cold { vec![527, 533] } else { vec![] };
            expected.extend([STATUS, FETCH]);
            if present {
                expected.push(STATUS);
            }
            assert_eq!(&procedures(&fixture)[before..], expected);
        }
    }
}

#[test]
fn opendir_stat_and_start_use_their_own_fresh_status() {
    for cold in [false, true] {
        let fixture = TrialFixture::new();
        let random = SeededRng::new(42);
        let mut owner = fixture.trial_owner();
        let mut mount = started(&fixture, &mut owner, &random);
        let cap = open_directory(&fixture, &mut mount, 1, 3, 2);
        assert_eq!(&procedures(&fixture)[3..], [527, 533, STATUS]);
        let mut script = Calls { fixture: &fixture, request: 1, file: 3 };
        let root = fill::parent_status(&fixture, VERSION, [8; 2]);
        script.queue(&[&root]);
        assert!(matches!(information(&mut mount, script.next(), &cap), Ok(Reply::Attributes(_))));
        settle(&mut mount, SettledReply::Accepted { entries: 0 });
        assert_eq!(&procedures(&fixture)[6..], [STATUS]);

        if cold {
            name::age_route(&fixture, &mut mount);
            queue_plain_location(&fixture, 5);
        }
        let data = data_body(&fixture.frames.replies[3][8..STATUS_START], &root);
        script.queue(&[&root, &data]);
        assert_eq!(page::start(&mut mount, script.next(), &cap).unwrap().entries().len(), 3);
        settle(&mut mount, SettledReply::Accepted { entries: 3 });
        assert_eq!(
            &procedures(&fixture)[7..],
            if cold { &[527, 533, STATUS, FETCH][..] } else { &[STATUS, FETCH] }
        );
    }
}

#[test]
fn file_open_and_read_each_fetch_their_own_status_and_data() {
    for cold in [false, true] {
        let fixture = TrialFixture::new();
        let random = SeededRng::new(42);
        let mut owner = fixture.trial_owner();
        let mut mount = started(&fixture, &mut owner, &random);
        routing::warm(&fixture, &mut mount);
        let file = status_body(&fixture.frames, 1, 4, [0; 2]);
        let node = routing::lookup_file(&fixture, &mut mount, &file);
        let mut script = Calls { fixture: &fixture, request: 2, file: 6 };
        let mut before = procedures(&fixture).len();
        let expected = if cold { &[527, 533, STATUS, FETCH][..] } else { &[STATUS, FETCH] };
        if cold {
            name::age_route(&fixture, &mut mount);
            queue_plain_location(&fixture, 5);
        }
        script.queue(&[&file, &data_body(b"x", &file)]);
        let handle = open::open_file(&mut mount, script.next(), node).unwrap();
        settle(&mut mount, SettledReply::Accepted { entries: 0 });
        assert_eq!(&procedures(&fixture)[before..], expected);
        before = procedures(&fixture).len();
        if cold {
            name::age_route(&fixture, &mut mount);
            queue_plain_location(&fixture, 7);
        }
        script.queue(&[&file, &data_body(b"x", &file)]);
        assert!(matches!(handle_answer(&mut mount, script.next(), |_| MountRequest::Read {
            handle: &handle, node, range: ironafs_vfs::ByteRange::new(0, 1).unwrap(),
        }), Ok(Reply::Data(_))));
        settle(&mut mount, SettledReply::Accepted { entries: 0 });
        assert_eq!(&procedures(&fixture)[before..], expected);
    }
}

fn lab_status(fixture: &TrialFixture, words: [u32; 3], file: bool) -> Vec<u8> {
    let mut status = if file {
        let mut status = status_body(&fixture.frames, 1, 1, [9; 2]);
        patch(&mut status, 8, 1);
        patch(&mut status, 36, 0o644);
        status
    } else {
        let mut status = fill::parent_status(fixture, VERSION, [9; 2]);
        patch(&mut status, 36, 0o755);
        status
    };
    for (offset, word) in [84, 88, 92].into_iter().zip(words) {
        patch(&mut status, offset, word);
    }
    status
}

#[test]
fn identical_lab_directory_bytes_keep_nothing_without_the_private_promise() {
    for (words, scripted) in ironafs_test_support::wire::DIRECTORY_PROMISE_WORDS.into_iter().flat_map(|words| {
        [false, true].map(|scripted| (words, scripted))
    }) {
        let fixture = TrialFixture::new();
        let random = SeededRng::new(42);
        let mut owner = fixture.trial_owner();
        let mut mount = started(&fixture, &mut owner, &random);
        let root_bytes = capture("directory/model-root.hex");
        let status = lab_status(&fixture, words, false);
        let child = lab_status(&fixture, words, true);
        let data = data_body(&root_bytes, &status);
        let mut script = Calls { fixture: &fixture, request: 0, file: 2 };
        let root = mount.root();
        queue_plain_location(&fixture, 3);
        if scripted {
            script.offer(&mut mount, 3, 1);
        }
        script.queue(&[&status, &data, &child]);
        let node = script.lookup(&mut mount, root, b"one");
        assert_eq!(fill::state(&mut mount).0.len(), usize::from(scripted));
        if scripted {
            script.queue(&[&child]);
        } else {
            script.queue(&[&status, &data, &child]);
        }
        assert_eq!(script.lookup(&mut mount, root, b"one"), node);
        for _ in 0..2 {
            if !scripted {
                script.queue(&[&status, &data]);
            }
            assert_eq!(fill::lookup(&mut mount, script.next(), b"absent").unwrap_err(), VfsError::NotFound);
            settle(&mut mount, SettledReply::Accepted { entries: 0 });
        }
        if scripted {
            script.offer(&mut mount, 1, 1);
        }
        script.queue(&[&status]);
        let cap = open::opendir(&mut mount, script.next()).unwrap();
        settle(&mut mount, SettledReply::Accepted { entries: 0 });
        assert_eq!(open::retained(&mut mount).len(), usize::from(scripted));

        for _ in 0..2 {
            if !scripted {
                script.queue(&[&status, &data]);
            }
            let listing = page::start(&mut mount, script.next(), &cap).unwrap();
            assert_eq!(listing.entries().len(), 10);
            drop(listing);
            script.kinds(&mut mount, 10);
            settle(&mut mount, SettledReply::Accepted { entries: 10 });
            assert_eq!(page::pinned(&mut mount, &cap), scripted);
        }
        assert_eq!(fill::state(&mut mount).0.len(), usize::from(scripted));

        let file_data = data_body(&[1], &child);
        script.queue(&[&child, &file_data]);
        let handle = open::open_file(&mut mount, script.next(), node).unwrap();
        settle(&mut mount, SettledReply::Accepted { entries: 0 });
        script.queue(&[&child, &file_data]);
        assert!(matches!(handle_answer(&mut mount, script.next(), |_| MountRequest::Read {
            handle: &handle, node, range: ironafs_vfs::ByteRange::new(0, 1).unwrap(),
        }), Ok(Reply::Data(_))));
        settle(&mut mount, SettledReply::Accepted { entries: 0 });

        let bulk = InlineBulkStatus::OPCODE;
        let mut expected = vec![527, 533, STATUS, 527, 533, STATUS, FETCH, STATUS];
        if scripted {
            expected.extend([STATUS, STATUS, bulk, bulk]);
        } else {
            expected.extend([STATUS, FETCH, STATUS, STATUS, FETCH, STATUS, FETCH, STATUS,
                STATUS, FETCH, bulk, STATUS, FETCH, bulk]);
        }
        expected.extend([STATUS, FETCH, STATUS, FETCH]);
        assert_eq!(procedures(&fixture), expected);
    }
}

#[test]
fn revalidation_fetches_fresh_evidence_under_a_hit_or_a_new_pair() {
    for cold in [false, true] {
        let fixture = TrialFixture::new();
        let random = SeededRng::new(42);
        let mut owner = fixture.trial_owner();
        let mut mount = started(&fixture, &mut owner, &random);
        let span = Duration::from_millis(250);
        let cap = page::seed_page(&fixture, &mut mount, span);
        let before = procedures(&fixture).len();
        if cold {
            name::age_route(&fixture, &mut mount);
            queue_plain_location(&fixture, 5);
        } else {
            fixture.time.advance(span);
        }
        let mut script = Calls { fixture: &fixture, request: 4, file: 6 };
        let parent = fill::parent_status(&fixture, VERSION, [8; 2]);
        let data = data_body(&fixture.frames.replies[3][8..STATUS_START], &parent);
        script.queue(&[&parent, &data]);
        let listing = page::page_at(&mut mount, script.next(), &cap, Cookie(65_537)).unwrap();
        assert_eq!(listing.entries().len(), 2);
        settle(&mut mount, SettledReply::Accepted { entries: 2 });
        assert!(page::pinned(&mut mount, &cap));
        assert_eq!(
            &procedures(&fixture)[before..],
            if cold { &[527, 533, STATUS, FETCH][..] } else { &[STATUS, FETCH] }
        );
    }
}


type DirectoryBodies = [(Vec<u8>, Vec<u8>); 2];

fn warm_many<'a>(
    fixture: &'a TrialFixture,
    mount: &mut MountRunner<'_, '_, Script>,
    parent_span: Option<Duration>,
) -> (Calls<'a>, [NodeId; 2], DirectoryBodies) {
    routing::warm(fixture, mount);
    let mut calls = Calls { fixture, request: 1, file: 3 };
    let root = mount.root();
    let root_bytes = capture("directory/model-root.hex");
    let many_bytes = capture("directory/model-many.hex");
    let root_status = fill::parent_status(fixture, VERSION, [8; 2]);
    let mut many_status = root_status.clone();
    patch(&mut many_status, 12, u32::try_from(many_bytes.len()).unwrap());
    if let Some(span) = parent_span {
        calls.offer_with_span(mount, 1, 1, span);
    }
    calls.queue(&[&root_status, &data_body(&root_bytes, &root_status), &many_status]);
    let many = calls.lookup(mount, root, b"many");
    (calls, [root, many], [(root_bytes, root_status), (many_bytes, many_status)])
}

#[test]
fn the_subdirectory_and_root_each_keep_their_accepted_fill() {
    use ironafs_proto::{FileId, Uniquifier, VolumeId};

    let fixture = TrialFixture::new();
    let random = SeededRng::new(42);
    let mut owner = fixture.trial_owner();
    let mut mount = started(&fixture, &mut owner, &random);
    let (mut script, [root, many], [(root_bytes, root_status), (many_bytes, many_status)]) =
        warm_many(&fixture, &mut mount, None);

    let resident = |mount: &mut MountRunner<'_, '_, Script>| {
        mount.test_owner().test_with_combined_store(|directories, _, _, _, _| {
            let (images, staged) = directories.directories().test_lookup_fill();
            let files = images.into_iter().map(|(status, _, _)| status.key.file).collect::<Vec<_>>();
            (files, staged)
        }).unwrap()
    };
    let mut installed = Vec::new();
    for (node, vnode, status, bytes, entries) in [
        (many, 5, &many_status, &many_bytes, 768),
        (root, 1, &root_status, &root_bytes, 10),
    ] {
        script.offer(&mut mount, 1, vnode);
        script.queue(&[status]);
        let cap = open::opendir_at(&mut mount, script.next(), node).unwrap();
        settle(&mut mount, SettledReply::Accepted { entries: 0 });
        script.offer(&mut mount, 1, vnode);
        script.queue(&[status, &data_body(bytes, status)]);
        let listing = script.page(&mut mount, node, &cap, Cookie::START);
        let visible = entries.min(128);
        assert_eq!(listing.entries().len(), visible);
        drop(listing);
        script.kinds(&mut mount, visible);
        assert_eq!(resident(&mut mount), (installed.clone(), Some((entries + 2, false))));
        assert!(!page::pinned(&mut mount, &cap));
        mount.check(HeldReply::Answer).unwrap();
        assert_eq!(resident(&mut mount), (installed.clone(), Some((entries + 2, true))));
        mount.settle(SettledReply::Accepted { entries: visible });
        installed.push(FileId {
            volume: VolumeId(VOLUME),
            vnode: Vnode(vnode),
            uniquifier: Uniquifier(1),
        });
        assert_eq!(resident(&mut mount), (installed.clone(), None));
        assert!(page::pinned(&mut mount, &cap));
        assert!(!mount.end());
        mount.release(HandleKind::Directory, node, &cap).unwrap();
        assert!(!page::pinned(&mut mount, &cap));
    }
    assert_eq!(&procedures(&fixture)[6..], [
        STATUS, FETCH, STATUS,
        STATUS, STATUS, FETCH, InlineBulkStatus::OPCODE, InlineBulkStatus::OPCODE,
        InlineBulkStatus::OPCODE, InlineBulkStatus::OPCODE,
        STATUS, STATUS, FETCH, InlineBulkStatus::OPCODE,
    ]);
}

#[test]
fn an_expiring_parent_cannot_hide_the_childs_checked_status() {
    for samples in 1..64 {
        let fixture = TrialFixture::new();
        let random = SeededRng::new(42);
        let mut owner = fixture.trial_owner();
        let mut mount = started(&fixture, &mut owner, &random);
        let parent_span = Duration::from_millis(250);
        let (mut script, [_, many], [_, (many_bytes, many_status)]) =
            warm_many(&fixture, &mut mount, Some(parent_span));

        script.offer_with_span(&mut mount, 1, 5, Duration::from_secs(30));
        script.queue(&[&many_status, &data_body(&many_bytes, &many_status)]);
        assert_eq!(fill::lookup_at(&mut mount, script.next(), many, b"absent").unwrap_err(), VfsError::NotFound);
        settle(&mut mount, SettledReply::Accepted { entries: 0 });
        assert_eq!(fill::state(&mut mount), (vec![(21, true); 2], None));

        let before = procedures(&fixture).len();
        let denied_root = fill::parent_status(&fixture, VERSION, [0; 2]);
        let mut contradicted =
            status_body(&fixture.frames, 2, u32::try_from(many_bytes.len()).unwrap(), [0; 2]);
        patch(&mut contradicted, 16, VERSION + 1);
        script.queue(&[&contradicted]);
        script.queue(&[&denied_root]);
        let clock = fixture.time.clone();
        fixture.io.before_read(fixture.io.reads() + 2, move || {
            advance_on_sample(&clock, samples, parent_span);
        });
        let found = fill::lookup(&mut mount, script.next(), b"many");
        fixture.time.clear();
        if found.is_ok() {
            // The first unused sample is after observation. The status
            // still defeats the child even when the name can be answered.
            assert!(samples > 1);
            settle(&mut mount, SettledReply::Accepted { entries: 0 });
            assert_eq!(&procedures(&fixture)[before..], [STATUS]);
            return;
        }
        assert_eq!(found.unwrap_err(), VfsError::Access, "sample {samples}");
        assert_eq!(&procedures(&fixture)[before..], [STATUS, STATUS]);
        settle(&mut mount, SettledReply::Accepted { entries: 0 });
        script.queue(&[&contradicted]);
        let follow = fill::lookup_at(&mut mount, script.next(), many, b"absent").map(|_| ());
        assert_eq!(
            follow,
            Err(VfsError::Access),
            "sample {samples}, calls {:?}",
            &procedures(&fixture)[before..]
        );
        assert_eq!(&procedures(&fixture)[before..], [STATUS, STATUS, STATUS]);
        settle(&mut mount, SettledReply::Accepted { entries: 0 });
    }
    panic!("did not finish walking the reply samples");
}
