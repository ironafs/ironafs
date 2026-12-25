// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Contract tests written against [`Core`] so the same checks can run on
//! the real core as well as [`ScriptedCore`]. Each test checks a rule of
//! `docs/specs/vfs-contract.md` and fails for a core that breaks it.

use ironafs_test_support::{Flag, ScriptedCore};
use ironafs_vfs::{
    AccessMask, AccessMode, Ack, BindingId, ByteRange, CallerCap, Completion, Cookie, Core,
    Disposition, EntryName, Extensions, LinkTarget, ListingBudget, Mint, NodeId, NodeKind, Open,
    OpenFlags, OpenTarget, PurgeFailed, Reply, RequestId, Revision, ShareAccess, VfsError,
};

use crate::support::{
    ALICE, ALICE_BYTES, BOB, BOB_BYTES, DEVICE, FILE, LINK_TARGET, NO_READ_FILE, ROOT, SUBDIR,
    SUID_BYTES, SUID_FILE, SYMLINK, envelope, envelope_with, name, open_read, populate_tree,
    sample_statistics, take_err, take_ok,
};

/// A core under test and the bindings, callers and completion channel a
/// contract test drives through [`Core`] alone.
struct Harness<'a> {
    core: &'a dyn Core,
    next: &'a dyn Fn(BindingId) -> Option<(RequestId, Completion)>,
    faults: &'a dyn Fn(BindingId) -> u64,
    first: BindingId,
    second: BindingId,
    alice: CallerCap,
    bob: CallerCap,
    alice_second: CallerCap,
}

fn with_scripted(run: impl FnOnce(&Harness<'_>)) {
    let core = ScriptedCore::new(42);
    populate_tree(&core);
    let first = core.attach();
    let second = core.attach();
    core.set_root(first, ROOT).unwrap();
    core.set_root(second, ROOT).unwrap();
    let alice = core.mint_caller(first, ALICE).unwrap();
    let bob = core.mint_caller(first, BOB).unwrap();
    let alice_second = core.mint_caller(second, ALICE).unwrap();
    let next = |binding| core.next_completion(binding);
    let faults = |binding| core.layer_faults(binding);
    let harness = Harness {
        core: &core,
        next: &next,
        faults: &faults,
        first,
        second,
        alice,
        bob,
        alice_second,
    };
    run(&harness);
}

fn lookup_node(h: &Harness<'_>, caller: &CallerCap, req: u64, parent: NodeId, entry: &[u8]) {
    h.core
        .lookup(envelope(caller.binding(), req), caller, parent, name(entry));
}

fn check_lookup_and_tree_kinds(h: &Harness<'_>) {
    // Directories, files, set-uid file, symlink and device entry.
    for (req, entry, expected_node, expected_kind, expected_mode) in [
        (1, &b"dir"[..], SUBDIR, NodeKind::Directory, 0o755),
        (2, &b"file"[..], FILE, NodeKind::File, 0o644),
        (3, &b"suid"[..], SUID_FILE, NodeKind::File, 0o4755),
        (4, &b"link"[..], SYMLINK, NodeKind::SymbolicLink, 0o777),
        (5, &b"dev"[..], DEVICE, NodeKind::Special, 0o600),
    ] {
        lookup_node(h, &h.alice, req, ROOT, entry);
        let (reply, tags) = take_ok(h.next, h.first, req);
        assert_eq!(tags, [] as [u32; 0]);
        match reply {
            Reply::Entry(attrs) => {
                assert_eq!(attrs.node, expected_node);
                assert_eq!(attrs.kind, expected_kind);
                assert_eq!(u32::from(attrs.mode.bits()), expected_mode);
            }
            other => panic!("expected Entry, got {other:?}"),
        }
    }
    // Missing name, non-directory parent, unheld parent, denied search right.
    lookup_node(h, &h.alice, 6, ROOT, b"missing");
    assert_eq!(take_err(h.next, h.first, 6).0, VfsError::NotFound);
    lookup_node(h, &h.alice, 7, FILE, b"child");
    assert_eq!(take_err(h.next, h.first, 7).0, VfsError::NotADirectory);
    lookup_node(h, &h.alice, 8, NodeId(999), b"x");
    assert_eq!(take_err(h.next, h.first, 8).0, VfsError::Stale);
    lookup_node(h, &h.bob, 9, SUBDIR, b"secret");
    assert_eq!(take_err(h.next, h.first, 9).0, VfsError::Access);
    assert!((h.next)(h.first).is_none());
}

fn check_get_attributes_and_get_information(h: &Harness<'_>) {
    lookup_node(h, &h.alice, 1, ROOT, b"suid");
    let _ = take_ok(h.next, h.first, 1);
    lookup_node(h, &h.alice, 2, ROOT, b"dev");
    let _ = take_ok(h.next, h.first, 2);

    h.core
        .get_attributes(envelope(h.first, 3), &h.alice, SUID_FILE);
    match take_ok(h.next, h.first, 3).0 {
        Reply::Attributes(attrs) => {
            assert_eq!(attrs.node, SUID_FILE);
            assert_eq!(attrs.mode.bits(), 0o4755);
            assert_eq!(attrs.size.bytes(), u64::try_from(SUID_BYTES.len()).unwrap());
        }
        other => panic!("expected Attributes, got {other:?}"),
    }

    h.core
        .get_attributes(envelope(h.first, 4), &h.alice, DEVICE);
    match take_ok(h.next, h.first, 4).0 {
        Reply::Attributes(attrs) => {
            assert_eq!(attrs.node, DEVICE);
            assert_eq!(attrs.kind, NodeKind::Special);
        }
        other => panic!("expected Attributes, got {other:?}"),
    }

    h.core
        .get_attributes(envelope(h.first, 5), &h.alice, NodeId(999));
    assert_eq!(take_err(h.next, h.first, 5).0, VfsError::Stale);

    h.core.open(
        envelope(h.first, 6),
        &h.alice,
        open_read(OpenTarget::Node(SUID_FILE)),
    );
    let Reply::Opened { handle, .. } = take_ok(h.next, h.first, 6).0 else {
        panic!("expected Opened");
    };
    h.core.get_information(envelope(h.first, 7), &handle);
    match take_ok(h.next, h.first, 7).0 {
        Reply::Attributes(attrs) => assert_eq!(attrs.mode.bits(), 0o4755),
        other => panic!("expected Attributes, got {other:?}"),
    }
    h.core.release(h.first, RequestId(8), handle);
    assert!(matches!(take_ok(h.next, h.first, 8).0, Reply::Done));
}

fn check_access_rights(h: &Harness<'_>) {
    lookup_node(h, &h.alice, 1, ROOT, b"dir");
    let _ = take_ok(h.next, h.first, 1);
    let empty = AccessMask::from_bits(0).unwrap();
    let read = AccessMask::from_bits(AccessMask::READ).unwrap();
    let write = AccessMask::from_bits(AccessMask::WRITE).unwrap();

    h.core.access(envelope(h.first, 2), &h.alice, SUBDIR, empty);
    assert!(matches!(take_ok(h.next, h.first, 2).0, Reply::Done));
    h.core.access(envelope(h.first, 3), &h.alice, SUBDIR, read);
    assert!(matches!(take_ok(h.next, h.first, 3).0, Reply::Done));
    h.core.access(envelope(h.first, 4), &h.alice, SUBDIR, write);
    assert_eq!(take_err(h.next, h.first, 4).0, VfsError::Access);
    h.core.access(envelope(h.first, 5), &h.bob, SUBDIR, read);
    assert_eq!(take_err(h.next, h.first, 5).0, VfsError::Access);
    h.core
        .access(envelope(h.first, 6), &h.alice, NodeId(999), empty);
    assert_eq!(take_err(h.next, h.first, 6).0, VfsError::Stale);
}

fn check_read_per_context_and_eof(h: &Harness<'_>) {
    let target = OpenTarget::Entry {
        parent: ROOT,
        name: name(b"file"),
    };
    h.core
        .open(envelope(h.first, 1), &h.alice, open_read(target.clone()));
    let Reply::Opened {
        handle: alice_h,
        entry: alice_entry,
        created,
    } = take_ok(h.next, h.first, 1).0
    else {
        panic!("expected Opened");
    };
    assert!(!created);
    assert_eq!(
        alice_entry.size.bytes(),
        u64::try_from(ALICE_BYTES.len()).unwrap()
    );

    h.core.open(envelope(h.first, 2), &h.bob, open_read(target));
    let Reply::Opened {
        handle: bob_h,
        entry: bob_entry,
        ..
    } = take_ok(h.next, h.first, 2).0
    else {
        panic!("expected Opened");
    };
    assert_eq!(
        bob_entry.size.bytes(),
        u64::try_from(BOB_BYTES.len()).unwrap()
    );

    // Each context reads its own bytes; reads past EOF return only the tail.
    h.core.read(
        envelope(h.first, 3),
        &alice_h,
        ByteRange::new(0, 100).unwrap(),
    );
    match take_ok(h.next, h.first, 3).0 {
        Reply::Data(data) => assert_eq!(data.as_bytes(), ALICE_BYTES),
        other => panic!("expected Data, got {other:?}"),
    }
    h.core.read(
        envelope(h.first, 4),
        &bob_h,
        ByteRange::new(4, 100).unwrap(),
    );
    match take_ok(h.next, h.first, 4).0 {
        Reply::Data(data) => assert_eq!(data.as_bytes(), &BOB_BYTES[4..]),
        other => panic!("expected Data, got {other:?}"),
    }
    h.core.read(
        envelope(h.first, 5),
        &bob_h,
        ByteRange::new(500, 16).unwrap(),
    );
    match take_ok(h.next, h.first, 5).0 {
        Reply::Data(data) => assert_eq!(data.as_bytes(), []),
        other => panic!("expected empty Data, got {other:?}"),
    }

    // AttributesOnly handle cannot read.
    let attrs_only = Open {
        access: AccessMode::AttributesOnly,
        ..open_read(OpenTarget::Node(FILE))
    };
    h.core.open(envelope(h.first, 6), &h.alice, attrs_only);
    let Reply::Opened { handle: meta_h, .. } = take_ok(h.next, h.first, 6).0 else {
        panic!("expected Opened");
    };
    h.core
        .read(envelope(h.first, 7), &meta_h, ByteRange::new(0, 4).unwrap());
    assert_eq!(take_err(h.next, h.first, 7).0, VfsError::Access);

    h.core.release(h.first, RequestId(8), alice_h);
    h.core.release(h.first, RequestId(9), bob_h);
    h.core.release(h.first, RequestId(10), meta_h);
    for req in 8..=10 {
        assert!(matches!(take_ok(h.next, h.first, req).0, Reply::Done));
    }
}

fn check_read_link_and_statistics(h: &Harness<'_>) {
    lookup_node(h, &h.alice, 1, ROOT, b"link");
    let _ = take_ok(h.next, h.first, 1);
    lookup_node(h, &h.alice, 2, ROOT, b"file");
    let _ = take_ok(h.next, h.first, 2);

    h.core.read_link(envelope(h.first, 3), &h.alice, SYMLINK);
    match take_ok(h.next, h.first, 3).0 {
        Reply::LinkTarget(target) => assert_eq!(target, LinkTarget::new(LINK_TARGET).unwrap()),
        other => panic!("expected LinkTarget, got {other:?}"),
    }
    h.core.read_link(envelope(h.first, 4), &h.alice, FILE);
    assert_eq!(take_err(h.next, h.first, 4).0, VfsError::OutOfRange);
    h.core
        .read_link(envelope(h.first, 5), &h.alice, NodeId(999));
    assert_eq!(take_err(h.next, h.first, 5).0, VfsError::Stale);

    h.core.statistics(envelope(h.first, 6), &h.alice, ROOT);
    match take_ok(h.next, h.first, 6).0 {
        Reply::Statistics(stats) => assert_eq!(stats, sample_statistics()),
        other => panic!("expected Statistics, got {other:?}"),
    }
    h.core
        .statistics(envelope(h.first, 7), &h.alice, NodeId(999));
    assert_eq!(take_err(h.next, h.first, 7).0, VfsError::Stale);
}

fn check_open_refusals_and_node_target(h: &Harness<'_>) {
    // Open::refusal applies before target lookup: even an unheld node
    // gets OutOfRange for non-Open disposition or TRUNCATE.
    let bad_disp = Open {
        disposition: Disposition::Create,
        ..open_read(OpenTarget::Node(NodeId(999)))
    };
    h.core.open(envelope(h.first, 1), &h.alice, bad_disp);
    assert_eq!(take_err(h.next, h.first, 1).0, VfsError::OutOfRange);

    let bad_trunc = Open {
        flags: OpenFlags::from_bits(OpenFlags::TRUNCATE).unwrap(),
        ..open_read(OpenTarget::Node(NodeId(999)))
    };
    h.core.open(envelope(h.first, 2), &h.alice, bad_trunc);
    assert_eq!(take_err(h.next, h.first, 2).0, VfsError::OutOfRange);

    // Reserved named stream -> NotSupported.
    let with_stream = Open {
        stream: Some(name(b"ads")),
        ..open_read(OpenTarget::Entry {
            parent: ROOT,
            name: name(b"file"),
        })
    };
    h.core.open(envelope(h.first, 3), &h.alice, with_stream);
    assert_eq!(take_err(h.next, h.first, 3).0, VfsError::NotSupported);

    // Alice looks up FILE on binding 1 (1 ref). Bob did not look it up.
    lookup_node(h, &h.alice, 4, ROOT, b"file");
    let _ = take_ok(h.next, h.first, 4);
    // Binding 2 does not hold FILE -> Stale.
    h.core.open(
        envelope(h.second, 5),
        &h.alice_second,
        open_read(OpenTarget::Node(FILE)),
    );
    assert_eq!(take_err(h.next, h.second, 5).0, VfsError::Stale);
    // Bob never looked up FILE on binding 1 -> Stale (5.4, point 6).
    h.core.open(
        envelope(h.first, 6),
        &h.bob,
        open_read(OpenTarget::Node(FILE)),
    );
    assert_eq!(take_err(h.next, h.first, 6).0, VfsError::Stale);

    // Alice opens by node: succeeds and adds no extra reference.
    h.core.open(
        envelope(h.first, 7),
        &h.alice,
        open_read(OpenTarget::Node(FILE)),
    );
    let Reply::Opened { handle, .. } = take_ok(h.next, h.first, 7).0 else {
        panic!("expected Opened");
    };
    h.core.release(h.first, RequestId(8), handle);
    assert!(matches!(take_ok(h.next, h.first, 8).0, Reply::Done));
    // One forget drops the single reference from lookup -> second open by
    // node fails with Stale.
    h.core.forget(h.first, FILE, 1);
    h.core.open(
        envelope(h.first, 9),
        &h.alice,
        open_read(OpenTarget::Node(FILE)),
    );
    assert_eq!(take_err(h.next, h.first, 9).0, VfsError::Stale);
}

fn check_open_kinds_and_read_only(h: &Harness<'_>) {
    let entry = |parent, item| OpenTarget::Entry {
        parent,
        name: name(item),
    };
    let dir = entry(ROOT, b"dir");
    let file = entry(ROOT, b"file");

    // Directory opened with Core::open (with or without NON_DIRECTORY) -> IsADirectory.
    let dir_open = open_read(dir.clone());
    h.core.open(envelope(h.first, 1), &h.alice, dir_open);
    assert_eq!(take_err(h.next, h.first, 1).0, VfsError::IsADirectory);
    let non_dir_on_dir = Open {
        flags: OpenFlags::from_bits(OpenFlags::NON_DIRECTORY).unwrap(),
        ..open_read(dir.clone())
    };
    h.core.open(envelope(h.first, 2), &h.alice, non_dir_on_dir);
    assert_eq!(take_err(h.next, h.first, 2).0, VfsError::IsADirectory);

    // DIRECTORY flag on a file -> NotADirectory.
    let dir_flag_on_file = Open {
        flags: OpenFlags::from_bits(OpenFlags::DIRECTORY).unwrap(),
        ..open_read(file.clone())
    };
    h.core
        .open(envelope(h.first, 3), &h.alice, dir_flag_on_file);
    assert_eq!(take_err(h.next, h.first, 3).0, VfsError::NotADirectory);

    // Read-only refusal applies before target resolution for every
    // non-Open disposition, write access mode and write flag.
    let write = |target, access| Open {
        access,
        ..open_read(target)
    };
    let with_disp = |target, disposition| Open {
        disposition,
        ..open_read(target)
    };
    let with_flag = |target, bits| Open {
        flags: OpenFlags::from_bits(bits).unwrap(),
        ..open_read(target)
    };
    let missing = entry(ROOT, b"missing");
    let unheld = entry(NodeId(999), b"missing");
    let secret = entry(SUBDIR, b"secret");
    let link = entry(ROOT, b"link");
    let read_only_cases = [
        (&h.alice, write(file.clone(), AccessMode::Write)),
        (&h.alice, write(file.clone(), AccessMode::ReadWrite)),
        (&h.alice, write(link, AccessMode::Write)),
        (&h.alice, with_disp(missing.clone(), Disposition::Create)),
        (&h.alice, with_disp(dir, Disposition::Create)),
        (&h.alice, with_disp(unheld, Disposition::Create)),
        (&h.bob, with_disp(secret, Disposition::Create)),
        (&h.alice, with_disp(missing, Disposition::Overwrite)),
        (&h.alice, with_flag(file.clone(), OpenFlags::TRUNCATE)),
        (&h.alice, with_flag(file.clone(), OpenFlags::APPEND)),
        (&h.alice, with_flag(file, OpenFlags::WRITE_THROUGH)),
    ];
    let mut req = 10_u64;
    for (caller, open) in read_only_cases {
        h.core.open(envelope(h.first, req), caller, open);
        assert_eq!(take_err(h.next, h.first, req).0, VfsError::ReadOnly);
        req += 1;
    }

    // Bob looks up NO_READ_FILE, then opens by node without read right -> Access.
    lookup_node(h, &h.bob, req, ROOT, b"noread");
    let _ = take_ok(h.next, h.first, req);
    req += 1;
    h.core.open(
        envelope(h.first, req),
        &h.bob,
        open_read(OpenTarget::Node(NO_READ_FILE)),
    );
    assert_eq!(take_err(h.next, h.first, req).0, VfsError::Access);
}

fn check_directory_paginated_listing(h: &Harness<'_>) {
    h.core
        .open_directory(envelope(h.second, 1), &h.alice_second, ROOT);
    let Reply::DirectoryOpened(dir_h) = take_ok(h.next, h.second, 1).0 else {
        panic!("expected DirectoryOpened");
    };
    // Budget smaller than one entry (28 bytes): empty page, not ended.
    h.core.read_directory(
        envelope(h.second, 2),
        &dir_h,
        Cookie::START,
        ListingBudget::new(10).unwrap(),
    );
    match take_ok(h.next, h.second, 2).0 {
        Reply::Listing(page) => {
            assert_eq!(page.entries(), []);
            assert!(!page.ended());
        }
        other => panic!("expected Listing, got {other:?}"),
    }

    // Paginate with a budget of 60 bytes (at most two 28-byte entries per page).
    let mut cookie = Cookie::START;
    let mut names = Vec::new();
    let mut req = 10_u64;
    loop {
        h.core.read_directory(
            envelope(h.second, req),
            &dir_h,
            cookie,
            ListingBudget::new(60).unwrap(),
        );
        let Reply::Listing(page) = take_ok(h.next, h.second, req).0 else {
            panic!("expected Listing");
        };
        assert_ne!(page.entries(), []);
        let counted: usize = page
            .entries()
            .iter()
            .map(ironafs_vfs::DirectoryEntry::counted_bytes)
            .sum();
        assert!(counted <= 60);
        for entry in page.entries() {
            names.push(entry.name.clone());
            cookie = entry.next;
        }
        req += 1;
        if page.ended() {
            break;
        }
    }
    assert_eq!(
        names,
        vec![
            EntryName::Dot,
            EntryName::DotDot,
            EntryName::Name(name(b"dev")),
            EntryName::Name(name(b"dir")),
            EntryName::Name(name(b"file")),
            EntryName::Name(name(b"link")),
            EntryName::Name(name(b"noread")),
            EntryName::Name(name(b"suid")),
        ]
    );
    h.core.release_directory(h.second, RequestId(30), dir_h);
    assert!(matches!(take_ok(h.next, h.second, 30).0, Reply::Done));
}

fn check_open_directory_and_cookie_errors(h: &Harness<'_>) {
    h.core
        .open_directory(envelope(h.second, 1), &h.alice_second, ROOT);
    let Reply::DirectoryOpened(dir_h) = take_ok(h.next, h.second, 1).0 else {
        panic!("expected DirectoryOpened");
    };
    // Forged cookie -> Stale.
    h.core.read_directory(
        envelope(h.second, 2),
        &dir_h,
        Cookie(999_999),
        ListingBudget::new(4096).unwrap(),
    );
    assert_eq!(take_err(h.next, h.second, 2).0, VfsError::Stale);
    // Reading a directory handle as a file -> IsADirectory.
    h.core
        .read(envelope(h.second, 3), &dir_h, ByteRange::new(0, 4).unwrap());
    assert_eq!(take_err(h.next, h.second, 3).0, VfsError::IsADirectory);

    // Cookie issued to one directory handle is Stale on a second handle.
    h.core.read_directory(
        envelope(h.second, 4),
        &dir_h,
        Cookie::START,
        ListingBudget::new(32).unwrap(),
    );
    let Reply::Listing(page) = take_ok(h.next, h.second, 4).0 else {
        panic!("expected Listing");
    };
    let handle_cookie = page.entries().last().unwrap().next;
    h.core
        .open_directory(envelope(h.second, 5), &h.alice_second, ROOT);
    let Reply::DirectoryOpened(other_dir_h) = take_ok(h.next, h.second, 5).0 else {
        panic!("expected DirectoryOpened");
    };
    h.core.read_directory(
        envelope(h.second, 6),
        &other_dir_h,
        handle_cookie,
        ListingBudget::new(280).unwrap(),
    );
    assert_eq!(take_err(h.next, h.second, 6).0, VfsError::Stale);
    h.core
        .release_directory(h.second, RequestId(7), other_dir_h);
    assert!(matches!(take_ok(h.next, h.second, 7).0, Reply::Done));
    h.core.release_directory(h.second, RequestId(8), dir_h);
    assert!(matches!(take_ok(h.next, h.second, 8).0, Reply::Done));

    // read_directory on a file handle -> NotADirectory.
    h.core.open(
        envelope(h.first, 9),
        &h.alice,
        open_read(OpenTarget::Entry {
            parent: ROOT,
            name: name(b"file"),
        }),
    );
    let Reply::Opened { handle: file_h, .. } = take_ok(h.next, h.first, 9).0 else {
        panic!("expected Opened");
    };
    h.core.read_directory(
        envelope(h.first, 10),
        &file_h,
        Cookie::START,
        ListingBudget::new(280).unwrap(),
    );
    assert_eq!(take_err(h.next, h.first, 10).0, VfsError::NotADirectory);
    h.core.release(h.first, RequestId(11), file_h);
    assert!(matches!(take_ok(h.next, h.first, 11).0, Reply::Done));

    // open_directory on non-directory -> NotADirectory; without read right
    // -> Access; without caller lookup -> Stale (10.5, point 19). The
    // binding's root needs no lookup.
    h.core.open_directory(envelope(h.first, 12), &h.alice, FILE);
    assert_eq!(take_err(h.next, h.first, 12).0, VfsError::NotADirectory);
    lookup_node(h, &h.bob, 13, ROOT, b"dir");
    let _ = take_ok(h.next, h.first, 13);
    h.core.open_directory(envelope(h.first, 14), &h.bob, SUBDIR);
    assert_eq!(take_err(h.next, h.first, 14).0, VfsError::Access);
    h.core
        .open_directory(envelope(h.first, 15), &h.alice, SUBDIR);
    assert_eq!(take_err(h.next, h.first, 15).0, VfsError::Stale);
    h.core.open_directory(envelope(h.first, 16), &h.alice, ROOT);
    let Reply::DirectoryOpened(root_h) = take_ok(h.next, h.first, 16).0 else {
        panic!("expected DirectoryOpened");
    };
    h.core.release_directory(h.first, RequestId(17), root_h);
    assert!(matches!(take_ok(h.next, h.first, 17).0, Reply::Done));
}

fn check_cross_binding_refusal(h: &Harness<'_>) {
    // Caller minted for binding 1 presented on binding 2: every caller op
    // refuses with Stale and counts a layer fault on binding 2 (C8, point 2).
    h.core
        .lookup(envelope(h.second, 1), &h.alice, ROOT, name(b"file"));
    h.core.get_attributes(envelope(h.second, 2), &h.alice, ROOT);
    h.core.access(
        envelope(h.second, 3),
        &h.alice,
        ROOT,
        AccessMask::from_bits(0).unwrap(),
    );
    h.core.open(
        envelope(h.second, 4),
        &h.alice,
        open_read(OpenTarget::Entry {
            parent: ROOT,
            name: name(b"file"),
        }),
    );
    h.core.open_directory(envelope(h.second, 5), &h.alice, ROOT);
    h.core.read_link(envelope(h.second, 6), &h.alice, ROOT);
    h.core.statistics(envelope(h.second, 7), &h.alice, ROOT);
    for req in 1..=7 {
        assert_eq!(take_err(h.next, h.second, req).0, VfsError::Stale);
    }
    assert_eq!((h.faults)(h.second), 7);
    assert_eq!((h.faults)(h.first), 0);

    // Handle opened on binding 1 presented on binding 2: Stale + fault.
    h.core.open(
        envelope(h.first, 8),
        &h.alice,
        open_read(OpenTarget::Entry {
            parent: ROOT,
            name: name(b"file"),
        }),
    );
    let Reply::Opened { handle, .. } = take_ok(h.next, h.first, 8).0 else {
        panic!("expected Opened");
    };
    h.core.read(
        envelope(h.second, 9),
        &handle,
        ByteRange::new(0, 4).unwrap(),
    );
    h.core.read_directory(
        envelope(h.second, 10),
        &handle,
        Cookie::START,
        ListingBudget::new(280).unwrap(),
    );
    h.core.get_information(envelope(h.second, 11), &handle);
    for req in 9..=11 {
        assert_eq!(take_err(h.next, h.second, req).0, VfsError::Stale);
    }
    assert_eq!((h.faults)(h.second), 10);

    // Foreign Mint capability is refused with Stale (no fault, not recorded).
    let forged = Mint::new().caller(
        h.first,
        h.alice.context(),
        h.alice.generation(),
        h.alice.nonce() ^ 1,
    );
    h.core.get_attributes(envelope(h.first, 12), &forged, ROOT);
    assert_eq!(take_err(h.next, h.first, 12).0, VfsError::Stale);
    assert_eq!((h.faults)(h.first), 0);

    h.core.release(h.first, RequestId(13), handle);
    assert!(matches!(take_ok(h.next, h.first, 13).0, Reply::Done));
}

fn check_extensions_rules(h: &Harness<'_>) {
    // Non-critical unknown extensions echoed in order on success and on error.
    let mut non_crit = Extensions::new();
    non_crit.push(9, false, &[1]).unwrap();
    non_crit.push(4, false, &[2]).unwrap();
    h.core.lookup(
        envelope_with(h.first, 1, non_crit.clone(), Flag::default()),
        &h.alice,
        ROOT,
        name(b"file"),
    );
    assert_eq!(take_ok(h.next, h.first, 1).1, vec![9, 4]);

    h.core.lookup(
        envelope_with(h.first, 2, non_crit, Flag::default()),
        &h.alice,
        ROOT,
        name(b"absent"),
    );
    let (err, tags) = take_err(h.next, h.first, 2);
    assert_eq!(err, VfsError::NotFound);
    assert_eq!(tags, vec![9, 4]);

    // Unknown critical extension refuses whole with NotSupported and still
    // reports non-critical ignored tags (N41, point 4; 10.5, point 18).
    let mut mixed = Extensions::new();
    mixed.push(7, false, &[]).unwrap();
    mixed.push(99, true, &[1, 2]).unwrap();
    h.core.open(
        envelope_with(h.first, 3, mixed, Flag::default()),
        &h.alice,
        open_read(OpenTarget::Entry {
            parent: ROOT,
            name: name(b"file"),
        }),
    );
    let (err, tags) = take_err(h.next, h.first, 3);
    assert_eq!(err, VfsError::NotSupported);
    assert_eq!(tags, vec![7]);

    // Pre-cancelled envelope returns Interrupted and names ignored tags.
    let mut with_tag = Extensions::new();
    with_tag.push(11, false, &[]).unwrap();
    h.core.get_attributes(
        envelope_with(h.first, 4, with_tag, Flag::set()),
        &h.alice,
        ROOT,
    );
    let (err, tags) = take_err(h.next, h.first, 4);
    assert_eq!(err, VfsError::Interrupted);
    assert_eq!(tags, vec![11]);
}

fn check_binding_ops_and_no_reply_ops(h: &Harness<'_>) {
    // forget, cancel, acknowledge and purge_failed produce NO completion.
    lookup_node(h, &h.alice, 1, ROOT, b"file");
    let _ = take_ok(h.next, h.first, 1);

    h.core.cancel(h.first, RequestId(999));
    h.core.acknowledge(
        h.first,
        Ack::Node {
            node: FILE,
            revision: Revision(1),
        },
    );
    h.core.purge_failed(
        h.first,
        PurgeFailed::Node {
            node: FILE,
            revision: Revision(1),
        },
    );
    // Excess forget drops all refs, counts a fault, and emits no completion.
    let before = (h.faults)(h.first);
    h.core.forget(h.first, FILE, 5);
    assert_eq!((h.faults)(h.first), before + 1);
    assert!((h.next)(h.first).is_none());

    // FILE is now unheld: get_attributes returns Stale.
    h.core.get_attributes(envelope(h.first, 2), &h.alice, FILE);
    assert_eq!(take_err(h.next, h.first, 2).0, VfsError::Stale);

    // release never fails, even for a forged handle (counts fault, returns Done).
    let forged = Mint::new().handle(h.first, ironafs_vfs::HandleId(77), 12345);
    let faults_before = (h.faults)(h.first);
    h.core.release(h.first, RequestId(3), forged);
    let (reply, tags) = take_ok(h.next, h.first, 3);
    assert!(matches!(reply, Reply::Done));
    assert_eq!(tags, [] as [u32; 0]);
    assert_eq!((h.faults)(h.first), faults_before + 1);
}

#[test]
fn contract_lookup_and_tree_kinds() {
    with_scripted(check_lookup_and_tree_kinds);
}

#[test]
fn contract_get_attributes_and_get_information() {
    with_scripted(check_get_attributes_and_get_information);
}

#[test]
fn contract_access_rights() {
    with_scripted(check_access_rights);
}

#[test]
fn contract_read_per_context_and_eof() {
    with_scripted(check_read_per_context_and_eof);
}

#[test]
fn contract_read_link_and_statistics() {
    with_scripted(check_read_link_and_statistics);
}

#[test]
fn contract_open_refusals_and_node_target() {
    with_scripted(check_open_refusals_and_node_target);
}

#[test]
fn contract_open_kinds_and_read_only() {
    with_scripted(check_open_kinds_and_read_only);
}

#[test]
fn contract_directory_paginated_listing() {
    with_scripted(check_directory_paginated_listing);
}

#[test]
fn contract_open_directory_and_cookie_errors() {
    with_scripted(check_open_directory_and_cookie_errors);
}

#[test]
fn contract_cross_binding_refusal() {
    with_scripted(check_cross_binding_refusal);
}

#[test]
fn contract_extensions_rules() {
    with_scripted(check_extensions_rules);
}

#[test]
fn contract_binding_ops_and_no_reply_ops() {
    with_scripted(check_binding_ops_and_no_reply_ops);
}

#[test]
fn contract_open_with_share_access_variants_is_accepted_on_read_only_open() {
    with_scripted(|h| {
        let mut req = 1_u64;
        for bits in 0..=ShareAccess::ALL {
            let open = Open {
                share: ShareAccess::from_bits(bits).unwrap(),
                ..open_read(OpenTarget::Entry {
                    parent: ROOT,
                    name: name(b"file"),
                })
            };
            h.core.open(envelope(h.first, req), &h.alice, open);
            let Reply::Opened { handle, .. } = take_ok(h.next, h.first, req).0 else {
                panic!("expected Opened");
            };
            req += 1;
            h.core.release(h.first, RequestId(req), handle);
            assert!(matches!(take_ok(h.next, h.first, req).0, Reply::Done));
            req += 1;
        }
    });
}
