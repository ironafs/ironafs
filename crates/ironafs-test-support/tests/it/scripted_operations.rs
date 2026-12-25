// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests for the scripted core's state-change hooks during [`Core`]
//! operations: holding requests open, fencing replies at submission (5.9)
//! after revocation, breaks, generation retirement or `forget`, cancelling
//! one of several held requests, duplicate open request ids (5.2, point 1),
//! full request table (`Busy`), rights intersection (C13, point 2), stale
//! directory cookies, unlinked-while-open files, and `Core::purge_failed` /
//! `Core::acknowledge`.

use ironafs_test_support::{Evidence, Flag, ScriptedCore, SubmitOutcome};
use ironafs_vfs::{
    AccessMask, Ack, BindingId, ByteRange, CallerCap, Cookie, Core, Extensions, HandleCap,
    ListingBudget, NodeId, NodeKind, OpenTarget, PurgeFailed, Reply, RequestId, Scope, VfsError,
};

use crate::support::{
    ALICE, ALICE_BYTES, ALICE_CTX, DATA, FILE, ROOT, SUBDIR, attrs, envelope, envelope_with, name,
    node_event, open_read, overflow_event, populate_tree, take_err, take_ok,
};

fn setup(bound: usize) -> (ScriptedCore, BindingId, CallerCap) {
    let core = ScriptedCore::with_event_bound(9, bound);
    populate_tree(&core);
    let binding = core.attach();
    core.set_root(binding, ROOT).unwrap();
    let alice = core.mint_caller(binding, ALICE).unwrap();
    (core, binding, alice)
}

fn open_file(core: &ScriptedCore, binding: BindingId, alice: &CallerCap, req: u64) -> HandleCap {
    Core::open(
        core,
        envelope(binding, req),
        alice,
        open_read(OpenTarget::Entry {
            parent: ROOT,
            name: name(b"file"),
        }),
    );
    let next = |b| core.next_completion(b);
    let Reply::Opened { handle, .. } = take_ok(&next, binding, req).0 else {
        panic!("expected Opened");
    };
    handle
}

#[test]
fn held_read_fenced_when_handle_revoked_before_submission() {
    let (core, binding, alice) = setup(ScriptedCore::DEFAULT_EVENT_BOUND);
    let handle = open_file(&core, binding, &alice, 1);
    let mut exts = Extensions::new();
    exts.push(5, false, &[1]).unwrap();
    core.hold_requests(binding, true);
    Core::read(
        &core,
        envelope_with(binding, 2, exts, Flag::default()),
        &handle,
        ByteRange::new(0, 64).unwrap(),
    );
    assert!(core.next_completion(binding).is_none());

    // Revoke before submission: fence refuses the reply, bytes never served.
    core.revoke_handle(handle.handle());
    assert_eq!(
        core.submit_held(binding, RequestId(2)),
        SubmitOutcome::Fenced
    );
    let next = |b| core.next_completion(b);
    let (err, tags) = take_err(&next, binding, 2);
    assert_eq!(err, VfsError::Stale);
    assert_eq!(tags, vec![5]);
    assert!(core.next_completion(binding).is_none());
}

#[test]
fn held_read_fenced_when_generation_retired_before_submission() {
    let (core, binding, alice) = setup(ScriptedCore::DEFAULT_EVENT_BOUND);
    let handle = open_file(&core, binding, &alice, 1);
    core.hold_requests(binding, true);
    Core::read(
        &core,
        envelope(binding, 2),
        &handle,
        ByteRange::new(0, 16).unwrap(),
    );
    core.retire_generation(ALICE_CTX);
    assert_eq!(
        core.submit_held(binding, RequestId(2)),
        SubmitOutcome::Fenced
    );
    let next = |b| core.next_completion(b);
    assert_eq!(take_err(&next, binding, 2).0, VfsError::Stale);
}

#[test]
fn held_read_fenced_when_node_breaks_even_after_ack() {
    let (core, binding, alice) = setup(ScriptedCore::DEFAULT_EVENT_BOUND);
    let handle = open_file(&core, binding, &alice, 1);
    core.hold_requests(binding, true);
    Core::read(
        &core,
        envelope(binding, 2),
        &handle,
        ByteRange::new(0, 16).unwrap(),
    );
    // Break and acknowledge before submission: break counter still changed.
    core.break_node(FILE, Evidence::Weak, Scope::Object, &DATA);
    let event = node_event(&core, binding);
    Core::acknowledge(
        &core,
        binding,
        Ack::Node {
            node: FILE,
            revision: event.revision,
        },
    );
    assert!(!core.gated(binding, FILE));
    assert_eq!(
        core.submit_held(binding, RequestId(2)),
        SubmitOutcome::Fenced
    );
    let next = |b| core.next_completion(b);
    assert_eq!(take_err(&next, binding, 2).0, VfsError::Stale);
}

#[test]
fn held_lookup_fenced_when_parent_breaks_and_adds_no_reference() {
    let (core, binding, alice) = setup(ScriptedCore::DEFAULT_EVENT_BOUND);
    core.hold_requests(binding, true);
    Core::lookup(&core, envelope(binding, 1), &alice, ROOT, name(b"file"));
    core.break_node(ROOT, Evidence::Weak, Scope::Directory, &DATA);
    assert_eq!(
        core.submit_held(binding, RequestId(1)),
        SubmitOutcome::Fenced
    );
    let next = |b| core.next_completion(b);
    assert_eq!(take_err(&next, binding, 1).0, VfsError::Stale);
    // Fenced lookup committed no reference to FILE (Q10).
    assert_eq!(core.held_refs(binding, FILE), 0);
}

#[test]
fn held_open_by_node_fenced_when_forget_drops_last_reference() {
    let (core, binding, alice) = setup(ScriptedCore::DEFAULT_EVENT_BOUND);
    Core::lookup(&core, envelope(binding, 1), &alice, ROOT, name(b"file"));
    Core::lookup(&core, envelope(binding, 2), &alice, ROOT, name(b"dir"));
    let next = |b| core.next_completion(b);
    let _ = take_ok(&next, binding, 1);
    let _ = take_ok(&next, binding, 2);

    core.hold_requests(binding, true);
    Core::open(
        &core,
        envelope(binding, 3),
        &alice,
        open_read(OpenTarget::Node(FILE)),
    );
    Core::open_directory(&core, envelope(binding, 4), &alice, SUBDIR);
    Core::forget(&core, binding, FILE, 1);
    Core::forget(&core, binding, SUBDIR, 1);

    assert_eq!(
        core.submit_held(binding, RequestId(3)),
        SubmitOutcome::Fenced
    );
    assert_eq!(
        core.submit_held(binding, RequestId(4)),
        SubmitOutcome::Fenced
    );
    assert_eq!(take_err(&next, binding, 3).0, VfsError::Stale);
    assert_eq!(take_err(&next, binding, 4).0, VfsError::Stale);
}

#[test]
fn gated_node_and_overflow_fence_ops_until_acknowledged_but_never_release() {
    // Bound of 64 bytes: one slot fits, two overflow.
    let (core, binding, alice) = setup(64);
    let handle = open_file(&core, binding, &alice, 1);
    let next = |b| core.next_completion(b);

    // Gated FILE refuses read, while ungated ROOT still answers get_attributes.
    core.break_node(FILE, Evidence::Weak, Scope::Object, &DATA);
    Core::read(
        &core,
        envelope(binding, 2),
        &handle,
        ByteRange::new(0, 8).unwrap(),
    );
    assert_eq!(take_err(&next, binding, 2).0, VfsError::Stale);
    Core::get_attributes(&core, envelope(binding, 3), &alice, ROOT);
    assert!(matches!(take_ok(&next, binding, 3).0, Reply::Attributes(_)));

    // Second slot triggers overflow: ROOT is gated too, but release still works.
    core.break_node(ROOT, Evidence::Weak, Scope::Object, &DATA);
    let overflow = overflow_event(&core, binding);
    Core::get_attributes(&core, envelope(binding, 4), &alice, ROOT);
    assert_eq!(take_err(&next, binding, 4).0, VfsError::Stale);
    Core::release(&core, binding, RequestId(5), handle);
    assert!(matches!(take_ok(&next, binding, 5).0, Reply::Done));

    // Acknowledging the overflow lifts the gate.
    Core::acknowledge(
        &core,
        binding,
        Ack::Overflow {
            revision: overflow.revision,
        },
    );
    Core::get_attributes(&core, envelope(binding, 6), &alice, ROOT);
    assert!(matches!(take_ok(&next, binding, 6).0, Reply::Attributes(_)));
}

#[test]
fn held_requests_fill_workers_and_cancel_ends_only_the_named_one() {
    let (core, binding, alice) = setup(ScriptedCore::DEFAULT_EVENT_BOUND);
    core.hold_requests(binding, true);
    let mut exts = Extensions::new();
    exts.push(13, false, &[]).unwrap();

    Core::get_attributes(&core, envelope(binding, 1), &alice, ROOT);
    Core::get_attributes(
        &core,
        envelope_with(binding, 2, exts, Flag::default()),
        &alice,
        ROOT,
    );
    Core::get_attributes(&core, envelope(binding, 3), &alice, ROOT);
    assert_eq!(
        core.open_requests(binding),
        vec![RequestId(1), RequestId(2), RequestId(3)]
    );

    // Cancel only request 2: completes once with Interrupted and its tags.
    Core::cancel(&core, binding, RequestId(2));
    assert_eq!(
        core.open_requests(binding),
        vec![RequestId(1), RequestId(3)]
    );
    let next = |b| core.next_completion(b);
    let (err, tags) = take_err(&next, binding, 2);
    assert_eq!(err, VfsError::Interrupted);
    assert_eq!(tags, vec![13]);
    // Late submission or repeated cancel produces no second completion.
    assert_eq!(core.submit_held(binding, RequestId(2)), SubmitOutcome::Late);
    Core::cancel(&core, binding, RequestId(2));
    assert!(core.next_completion(binding).is_none());

    // Remaining requests submit and deliver normally.
    assert_eq!(
        core.submit_all_held(binding),
        vec![
            (RequestId(1), SubmitOutcome::Delivered),
            (RequestId(3), SubmitOutcome::Delivered),
        ]
    );
    assert!(matches!(take_ok(&next, binding, 1).0, Reply::Attributes(_)));
    assert!(matches!(take_ok(&next, binding, 3).0, Reply::Attributes(_)));
    assert!(core.next_completion(binding).is_none());
}

#[test]
fn duplicate_open_request_id_dropped_for_ops_and_still_ends_handle_on_release() {
    let (core, binding, alice) = setup(ScriptedCore::DEFAULT_EVENT_BOUND);
    let read_h = open_file(&core, binding, &alice, 1);
    let other_h = open_file(&core, binding, &alice, 2);
    let probe = ironafs_vfs::Mint::new().handle(binding, other_h.handle(), other_h.nonce());

    core.hold_requests(binding, true);
    let mut exts = Extensions::new();
    exts.push(9, false, &[]).unwrap();
    Core::read(
        &core,
        envelope_with(binding, 10, exts, Flag::default()),
        &read_h,
        ByteRange::new(0, 64).unwrap(),
    );

    // Duplicate op under open RequestId(10): dropped, fault counted, no completion.
    Core::get_attributes(&core, envelope(binding, 10), &alice, ROOT);
    assert_eq!(core.layer_faults(binding), 1);
    assert!(core.next_completion(binding).is_none());

    // Release under open RequestId(10): fault counted, no completion, handle ENDED.
    Core::release(&core, binding, RequestId(10), other_h);
    assert_eq!(core.layer_faults(binding), 2);
    assert!(core.next_completion(binding).is_none());
    assert_eq!(core.check_handle(binding, &probe), Err(VfsError::Stale));

    // Original RequestId(10) still completes once with its data and ignored tag.
    assert_eq!(
        core.submit_held(binding, RequestId(10)),
        SubmitOutcome::Delivered
    );
    let next = |b| core.next_completion(b);
    let (reply, tags) = take_ok(&next, binding, 10);
    assert_eq!(tags, vec![9]);
    match reply {
        Reply::Data(data) => assert_eq!(data.as_bytes(), ALICE_BYTES),
        other => panic!("expected Data, got {other:?}"),
    }
    // Id 10 is free again after claim (5.8, point 1).
    core.hold_requests(binding, false);
    Core::get_attributes(&core, envelope(binding, 10), &alice, ROOT);
    assert!(matches!(
        take_ok(&next, binding, 10).0,
        Reply::Attributes(_)
    ));
}

#[test]
fn full_request_table_returns_busy_and_counts_while_release_still_completes() {
    let (core, binding, alice) = setup(ScriptedCore::DEFAULT_EVENT_BOUND);
    let handle = open_file(&core, binding, &alice, 1);
    core.set_max_open_requests(2);
    core.hold_requests(binding, true);

    Core::get_attributes(&core, envelope(binding, 2), &alice, ROOT);
    Core::get_attributes(&core, envelope(binding, 3), &alice, ROOT);
    Core::get_attributes(&core, envelope(binding, 4), &alice, ROOT);

    let next = |b| core.next_completion(b);
    assert_eq!(take_err(&next, binding, 4).0, VfsError::Busy);
    assert_eq!(core.busy_refusals(binding), 1);

    // Release has no table entry and completes even while the table is full.
    Core::release(&core, binding, RequestId(5), handle);
    assert!(matches!(take_ok(&next, binding, 5).0, Reply::Done));
}

#[test]
fn handle_rights_intersection_refuses_lost_right_but_keeps_handle_live() {
    let (core, binding, alice) = setup(ScriptedCore::DEFAULT_EVENT_BOUND);
    let handle = open_file(&core, binding, &alice, 1);
    let next = |b| core.next_completion(b);

    // Lose READ while keeping EXECUTE: read -> Access, get_information -> Ok.
    core.script_access(
        FILE,
        ALICE_CTX,
        AccessMask::from_bits(AccessMask::EXECUTE).unwrap(),
    );
    Core::read(
        &core,
        envelope(binding, 2),
        &handle,
        ByteRange::new(0, 8).unwrap(),
    );
    assert_eq!(take_err(&next, binding, 2).0, VfsError::Access);
    Core::get_information(&core, envelope(binding, 3), &handle);
    assert!(matches!(take_ok(&next, binding, 3).0, Reply::Attributes(_)));

    // Restore READ, hold a read open, then lose READ before submission -> Fenced(Access).
    core.script_access(
        FILE,
        ALICE_CTX,
        AccessMask::from_bits(AccessMask::READ).unwrap(),
    );
    core.hold_requests(binding, true);
    Core::read(
        &core,
        envelope(binding, 4),
        &handle,
        ByteRange::new(0, 8).unwrap(),
    );
    core.script_access(FILE, ALICE_CTX, AccessMask::from_bits(0).unwrap());
    assert_eq!(
        core.submit_held(binding, RequestId(4)),
        SubmitOutcome::Fenced
    );
    assert_eq!(take_err(&next, binding, 4).0, VfsError::Access);
}

#[test]
fn directory_change_stales_existing_cookies_and_start_reads_new_entries() {
    let (core, binding, alice) = setup(ScriptedCore::DEFAULT_EVENT_BOUND);
    let next = |b| core.next_completion(b);
    Core::open_directory(&core, envelope(binding, 1), &alice, ROOT);
    let Reply::DirectoryOpened(dir_h) = take_ok(&next, binding, 1).0 else {
        panic!("expected DirectoryOpened");
    };
    Core::read_directory(
        &core,
        envelope(binding, 2),
        &dir_h,
        Cookie::START,
        ListingBudget::new(32).unwrap(),
    );
    let Reply::Listing(first_page) = take_ok(&next, binding, 2).0 else {
        panic!("expected Listing");
    };
    let old_cookie = first_page.entries().last().unwrap().next;

    // Mutate the directory in the tree: previously issued cookie is now stale.
    let added = NodeId(50);
    core.script_file(attrs(added, NodeKind::File, 0o644, 0), b"new".to_vec())
        .unwrap();
    core.script_link(ROOT, name(b"zz-new"), added).unwrap();

    Core::read_directory(
        &core,
        envelope(binding, 3),
        &dir_h,
        old_cookie,
        ListingBudget::new(4096).unwrap(),
    );
    assert_eq!(take_err(&next, binding, 3).0, VfsError::Stale);

    // Starting over from Cookie::START succeeds and sees the new entry.
    Core::read_directory(
        &core,
        envelope(binding, 4),
        &dir_h,
        Cookie::START,
        ListingBudget::new(4096).unwrap(),
    );
    let Reply::Listing(updated) = take_ok(&next, binding, 4).0 else {
        panic!("expected Listing");
    };
    assert!(updated.ended());
    assert!(
        updated
            .entries()
            .iter()
            .any(|entry| entry.name.as_bytes() == b"zz-new")
    );
}

#[test]
fn core_purge_failed_and_acknowledge_round_trip_through_core_trait() {
    let (core, binding, alice) = setup(ScriptedCore::DEFAULT_EVENT_BOUND);
    let handle = open_file(&core, binding, &alice, 1);
    let next = |b| core.next_completion(b);

    core.break_node(FILE, Evidence::Weak, Scope::Object, &DATA);
    let event = node_event(&core, binding);
    Core::purge_failed(
        &core,
        binding,
        PurgeFailed::Node {
            node: FILE,
            revision: event.revision,
        },
    );
    assert!(core.node_stale(FILE));
    Core::read(
        &core,
        envelope(binding, 2),
        &handle,
        ByteRange::new(0, 8).unwrap(),
    );
    assert_eq!(take_err(&next, binding, 2).0, VfsError::Stale);

    let reoffer = node_event(&core, binding);
    Core::acknowledge(
        &core,
        binding,
        Ack::Node {
            node: FILE,
            revision: reoffer.revision,
        },
    );
    assert!(!core.node_stale(FILE));
    let fresh = open_file(&core, binding, &alice, 3);
    Core::read(
        &core,
        envelope(binding, 4),
        &fresh,
        ByteRange::new(0, 64).unwrap(),
    );
    match take_ok(&next, binding, 4).0 {
        Reply::Data(data) => assert_eq!(data.as_bytes(), ALICE_BYTES),
        other => panic!("expected Data, got {other:?}"),
    }
}

#[test]
fn detach_completes_all_held_requests_with_interrupted_once() {
    let (core, binding, alice) = setup(ScriptedCore::DEFAULT_EVENT_BOUND);
    core.hold_requests(binding, true);
    let mut exts = Extensions::new();
    exts.push(21, false, &[]).unwrap();
    Core::get_attributes(
        &core,
        envelope_with(binding, 1, exts, Flag::default()),
        &alice,
        ROOT,
    );
    Core::get_attributes(&core, envelope(binding, 2), &alice, ROOT);

    core.detach(binding);
    let next = |b| core.next_completion(b);
    let (err1, tags1) = take_err(&next, binding, 1);
    assert_eq!(err1, VfsError::Interrupted);
    assert_eq!(tags1, vec![21]);
    assert_eq!(take_err(&next, binding, 2).0, VfsError::Interrupted);
    assert_eq!(core.submit_held(binding, RequestId(1)), SubmitOutcome::Late);
    assert!(core.next_completion(binding).is_none());
}

#[test]
fn statistics_without_scripted_figures_fails_rather_than_inventing_zeros() {
    let core = ScriptedCore::new(1);
    core.script_context(ALICE, ALICE_CTX);
    core.script_directory(attrs(ROOT, NodeKind::Directory, 0o755, 0))
        .unwrap();
    let binding = core.attach();
    core.set_root(binding, ROOT).unwrap();
    let alice = core.mint_caller(binding, ALICE).unwrap();
    Core::statistics(&core, envelope(binding, 1), &alice, ROOT);
    let next = |b| core.next_completion(b);
    assert_eq!(take_err(&next, binding, 1).0, VfsError::Unreachable);
}

#[test]
fn unlinked_while_open_file_refuses_open_by_node_with_stale() {
    let (core, binding, alice) = setup(ScriptedCore::DEFAULT_EVENT_BOUND);
    let handle = open_file(&core, binding, &alice, 1);
    core.script_unlinked_while_open(FILE, true).unwrap();
    let next = |b| core.next_completion(b);

    Core::open(
        &core,
        envelope(binding, 2),
        &alice,
        open_read(OpenTarget::Node(FILE)),
    );
    assert_eq!(take_err(&next, binding, 2).0, VfsError::Stale);
    // The already-open handle still reads.
    Core::read(
        &core,
        envelope(binding, 3),
        &handle,
        ByteRange::new(0, 64).unwrap(),
    );
    match take_ok(&next, binding, 3).0 {
        Reply::Data(data) => assert_eq!(data.as_bytes(), ALICE_BYTES),
        other => panic!("expected Data, got {other:?}"),
    }
}

#[test]
fn open_by_node_after_generation_retire_requires_fresh_lookup() {
    let (core, binding, alice) = setup(ScriptedCore::DEFAULT_EVENT_BOUND);
    let next = |b| core.next_completion(b);
    Core::lookup(&core, envelope(binding, 1), &alice, ROOT, name(b"file"));
    let _ = take_ok(&next, binding, 1);

    core.retire_generation(ALICE_CTX);
    let alice_gen2 = core.mint_caller(binding, ALICE).unwrap();
    Core::open(
        &core,
        envelope(binding, 2),
        &alice_gen2,
        open_read(OpenTarget::Node(FILE)),
    );
    assert_eq!(take_err(&next, binding, 2).0, VfsError::Stale);

    Core::lookup(
        &core,
        envelope(binding, 3),
        &alice_gen2,
        ROOT,
        name(b"file"),
    );
    let _ = take_ok(&next, binding, 3);
    Core::open(
        &core,
        envelope(binding, 4),
        &alice_gen2,
        open_read(OpenTarget::Node(FILE)),
    );
    assert!(matches!(take_ok(&next, binding, 4).0, Reply::Opened { .. }));
}
