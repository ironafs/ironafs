// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests for the scripted core's state-change hooks during [`Core`]
//! operations: holding requests open, fencing replies at submission (5.9)
//! after revocation, breaks, generation retirement or `forget`, cancelling
//! one of several held requests, duplicate open request ids (5.2, point 1),
//! full request table (`Busy`), rights intersection (C13, point 2), stale
//! directory cookies, unlinked-while-open files, and `Core::purge_failed` /
//! `Core::acknowledge`.

use std::sync::mpsc;
use std::thread;

use ironafs_test_support::{Evidence, Flag, ScriptedCore, SubmitOutcome};
use ironafs_vfs::{
    AccessMask, Ack, Attestation, BindingId, ByteRange, CallerCap, Cookie, Core, Extensions,
    HandleCap, ListingBudget, Mint, NodeId, NodeKind, OpenTarget, PurgeFailed, Reply, RequestId,
    Scope, VfsError,
};

use crate::support::{
    ALICE, ALICE_BYTES, ALICE_CTX, BOB, BOB_CTX, DATA, FILE, ROOT, SECRET_FILE, SUBDIR, ack_node,
    ack_overflow, attrs, completions, envelope, envelope_with, name, node_event, open_read,
    overflow_event, populate_tree, take_err, take_ok,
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
    let next = completions(core);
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
    let next = completions(&core);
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
    let next = completions(&core);
    assert_eq!(take_err(&next, binding, 2).0, VfsError::Stale);
    assert_eq!(core.check_handle(binding, &handle), Err(VfsError::Stale));
    assert_eq!(core.open_handles(binding), 1);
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
    let next = completions(&core);
    assert_eq!(take_err(&next, binding, 2).0, VfsError::Stale);
    assert_eq!(core.check_handle(binding, &handle), Ok(FILE));
    assert_eq!(core.open_handles(binding), 1);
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
    let next = completions(&core);
    assert_eq!(take_err(&next, binding, 1).0, VfsError::Stale);
    // Fenced lookup committed no reference to FILE (Q10).
    assert_eq!(core.held_refs(binding, FILE), 0);
}

#[test]
fn held_open_by_node_fenced_when_forget_drops_last_reference() {
    let (core, binding, alice) = setup(ScriptedCore::DEFAULT_EVENT_BOUND);
    Core::lookup(&core, envelope(binding, 1), &alice, ROOT, name(b"file"));
    Core::lookup(&core, envelope(binding, 2), &alice, ROOT, name(b"dir"));
    let next = completions(&core);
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
    assert_eq!(core.held_refs(binding, FILE), 0);
    assert_eq!(core.held_refs(binding, SUBDIR), 0);
    assert_eq!(core.open_handles(binding), 0);
    assert_eq!(core.open_requests(binding), []);
}

#[test]
fn gated_node_and_overflow_fence_ops_until_acknowledged_but_never_release() {
    // Bound of 64 bytes: one slot fits, two overflow.
    let (core, binding, alice) = setup(64);
    let handle = open_file(&core, binding, &alice, 1);
    let next = completions(&core);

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
    let next = completions(&core);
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
    let probe = Mint::new().handle(binding, other_h.handle(), other_h.nonce());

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
    let next = completions(&core);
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
    let other = core.attach();
    let other_alice = core.mint_caller(other, ALICE).unwrap();
    let handle = open_file(&core, binding, &alice, 1);
    core.set_max_open_requests(2);
    core.hold_requests(binding, true);

    Core::get_attributes(&core, envelope(binding, 2), &alice, ROOT);
    Core::get_attributes(&core, envelope(binding, 3), &alice, ROOT);

    let next = completions(&core);
    // Capability and extension checks precede the table-full Busy refusal.
    Core::get_attributes(&core, envelope(binding, 4), &other_alice, ROOT);
    assert_eq!(take_err(&next, binding, 4).0, VfsError::Stale);
    assert_eq!(core.layer_faults(binding), 1);
    assert_eq!(core.busy_refusals(binding), 0);

    let mut bad_exts = Extensions::new();
    bad_exts.push(7, false, &[]).unwrap();
    bad_exts.push(99, true, &[1]).unwrap();
    Core::get_attributes(
        &core,
        envelope_with(binding, 5, bad_exts, Flag::default()),
        &alice,
        ROOT,
    );
    let (err, tags) = take_err(&next, binding, 5);
    assert_eq!(err, VfsError::NotSupported);
    assert_eq!(tags, vec![7]);
    assert_eq!(core.busy_refusals(binding), 0);

    // An otherwise valid request hits Busy and echoes ignored non-critical tags.
    let mut non_crit = Extensions::new();
    non_crit.push(11, false, &[]).unwrap();
    Core::get_attributes(
        &core,
        envelope_with(binding, 6, non_crit, Flag::default()),
        &alice,
        ROOT,
    );
    let (err, tags) = take_err(&next, binding, 6);
    assert_eq!(err, VfsError::Busy);
    assert_eq!(tags, vec![11]);
    assert_eq!(core.busy_refusals(binding), 1);

    // Release has no table entry and completes even while the table is full.
    Core::release(&core, binding, RequestId(7), handle);
    assert!(matches!(take_ok(&next, binding, 7).0, Reply::Done));
}

#[test]
fn handle_rights_intersection_refuses_lost_right_but_keeps_handle_live() {
    let (core, binding, alice) = setup(ScriptedCore::DEFAULT_EVENT_BOUND);
    let handle = open_file(&core, binding, &alice, 1);
    let next = completions(&core);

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
    assert_eq!(core.check_handle(binding, &handle), Ok(FILE));
    assert_eq!(core.open_handles(binding), 1);
}

#[track_caller]
fn open_directory_with_cookie(
    core: &ScriptedCore,
    binding: BindingId,
    caller: &CallerCap,
) -> (HandleCap, Cookie) {
    let next = completions(core);
    Core::open_directory(core, envelope(binding, 1), caller, ROOT);
    let Reply::DirectoryOpened(dir_h) = take_ok(&next, binding, 1).0 else {
        panic!("expected DirectoryOpened");
    };
    Core::read_directory(
        core,
        envelope(binding, 2),
        &dir_h,
        Cookie::START,
        ListingBudget::new(32).unwrap(),
    );
    let Reply::Listing(first_page) = take_ok(&next, binding, 2).0 else {
        panic!("expected Listing");
    };
    let old_cookie = first_page.entries().last().unwrap().next;
    (dir_h, old_cookie)
}

#[test]
fn directory_change_stales_existing_cookies_and_start_reads_new_entries() {
    let (core, binding, alice) = setup(ScriptedCore::DEFAULT_EVENT_BOUND);
    let next = completions(&core);
    let (dir_h, old_cookie) = open_directory_with_cookie(&core, binding, &alice);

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
    let next = completions(&core);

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
    let next = completions(&core);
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
    let next = completions(&core);
    assert_eq!(take_err(&next, binding, 1).0, VfsError::Unreachable);
}

#[test]
fn unlinked_while_open_file_refuses_open_by_node_with_stale() {
    let (core, binding, alice) = setup(ScriptedCore::DEFAULT_EVENT_BOUND);
    let handle = open_file(&core, binding, &alice, 1);
    core.script_unlinked_while_open(FILE, true).unwrap();
    let next = completions(&core);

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
    let next = completions(&core);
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

#[test]
fn the_root_stays_held_and_every_caller_lists_it_by_its_own_right() {
    let (core, binding, alice) = setup(ScriptedCore::DEFAULT_EVENT_BOUND);
    let next = completions(&core);

    // Rights check still applies on the root exception.
    core.script_access(
        ROOT,
        ALICE_CTX,
        AccessMask::from_bits(AccessMask::EXECUTE).unwrap(),
    );
    Core::open_directory(&core, envelope(binding, 1), &alice, ROOT);
    assert_eq!(take_err(&next, binding, 1).0, VfsError::Access);
    core.script_access(
        ROOT,
        ALICE_CTX,
        AccessMask::from_bits(AccessMask::READ | AccessMask::EXECUTE).unwrap(),
    );

    // forget of zero changes neither held references nor layer faults.
    Core::forget(&core, binding, ROOT, 0);
    assert_eq!(core.held_refs(binding, ROOT), 1);
    assert_eq!(core.layer_faults(binding), 0);

    // forget never drops the reference that attaching gave: no lookup gave
    // one, so each count is over what the layer holds.
    Core::forget(&core, binding, ROOT, 1);
    assert_eq!(core.held_refs(binding, ROOT), 1);
    assert_eq!(core.layer_faults(binding), 1);
    Core::forget(&core, binding, ROOT, 5);
    assert_eq!(core.held_refs(binding, ROOT), 1);
    assert_eq!(core.layer_faults(binding), 2);

    Core::open_directory(&core, envelope(binding, 2), &alice, ROOT);
    let Reply::DirectoryOpened(dir_h) = take_ok(&next, binding, 2).0 else {
        panic!("expected DirectoryOpened");
    };
    Core::release_directory(&core, binding, RequestId(3), dir_h);
    assert!(matches!(take_ok(&next, binding, 3).0, Reply::Done));

    // A second caller needs no lookup either, but its own right.
    let bob = core.mint_caller(binding, BOB).unwrap();
    Core::open_directory(&core, envelope(binding, 4), &bob, ROOT);
    let Reply::DirectoryOpened(bob_h) = take_ok(&next, binding, 4).0 else {
        panic!("expected DirectoryOpened");
    };
    Core::release_directory(&core, binding, RequestId(5), bob_h);
    assert!(matches!(take_ok(&next, binding, 5).0, Reply::Done));
    core.script_access(ROOT, BOB_CTX, AccessMask::from_bits(0).unwrap());
    Core::open_directory(&core, envelope(binding, 6), &bob, ROOT);
    assert_eq!(take_err(&next, binding, 6).0, VfsError::Access);

    // An unscripted user (a context without a login) lists the root too.
    let guest = core
        .mint_caller(binding, Attestation::FuseUid { uid: 2000 })
        .unwrap();
    Core::open_directory(&core, envelope(binding, 7), &guest, ROOT);
    let Reply::DirectoryOpened(guest_h) = take_ok(&next, binding, 7).0 else {
        panic!("expected DirectoryOpened");
    };
    assert_eq!(core.check_handle(binding, &guest_h), Ok(ROOT));
    Core::release_directory(&core, binding, RequestId(8), guest_h);
    assert!(matches!(take_ok(&next, binding, 8).0, Reply::Done));

    // The root reference remains pinned for ordinary lookups.
    Core::lookup(&core, envelope(binding, 9), &alice, ROOT, name(b"file"));
    assert!(matches!(take_ok(&next, binding, 9).0, Reply::Entry(_)));
}

#[test]
fn root_refuses_open_by_node_other_binding_failed_purge_and_detach() {
    let (core, binding, alice) = setup(ScriptedCore::DEFAULT_EVENT_BOUND);
    let next = completions(&core);

    // `open` (not `open_directory`) by node of the root still needs a lookup.
    Core::open(
        &core,
        envelope(binding, 1),
        &alice,
        open_read(OpenTarget::Node(ROOT)),
    );
    assert_eq!(take_err(&next, binding, 1).0, VfsError::Stale);
    assert_eq!(core.open_handles(binding), 0);

    // A second binding whose root is another directory refuses open_directory
    // of ROOT without a lookup, even if it holds a reference to ROOT.
    let second = core.attach();
    core.set_root(second, SUBDIR).unwrap();
    let second_alice = core.mint_caller(second, ALICE).unwrap();
    Core::open_directory(&core, envelope(second, 1), &second_alice, ROOT);
    assert_eq!(take_err(&next, second, 1).0, VfsError::Stale);
    core.hold(second, ROOT).unwrap();
    Core::open_directory(&core, envelope(second, 2), &second_alice, ROOT);
    assert_eq!(take_err(&next, second, 2).0, VfsError::Stale);
    assert_eq!(core.open_handles(second), 0);

    // After a failed purge of the root, open_directory of the root gives
    // Stale, even on another binding whose own break was acknowledged.
    let peer = core.attach();
    core.set_root(peer, ROOT).unwrap();
    let peer_alice = core.mint_caller(peer, ALICE).unwrap();
    core.break_node(ROOT, Evidence::Weak, Scope::Object, &DATA);
    let root_ev = node_event(&core, binding);
    assert_eq!(root_ev.node, ROOT);
    let peer_ev = node_event(&core, peer);
    ack_node(&core, peer, ROOT, peer_ev.revision);
    assert!(!core.gated(peer, ROOT));
    Core::purge_failed(
        &core,
        binding,
        PurgeFailed::Node {
            node: ROOT,
            revision: root_ev.revision,
        },
    );
    assert!(core.node_stale(ROOT));
    Core::open_directory(&core, envelope(binding, 2), &alice, ROOT);
    assert_eq!(take_err(&next, binding, 2).0, VfsError::Stale);
    Core::open_directory(&core, envelope(peer, 1), &peer_alice, ROOT);
    assert_eq!(take_err(&next, peer, 1).0, VfsError::Stale);
    assert_eq!(core.open_handles(binding), 0);
    assert_eq!(core.open_handles(peer), 0);

    // After detach, open_directory of the root delivers no completion, opens
    // no handle and holds no reference.
    core.detach(binding);
    assert_eq!(core.held_refs(binding, ROOT), 0);
    Core::open_directory(&core, envelope(binding, 3), &alice, ROOT);
    assert!(core.next_completion(binding).is_none());
    assert_eq!(core.open_handles(binding), 0);
    assert_eq!(core.held_refs(binding, ROOT), 0);
}

#[test]
fn forget_after_failed_purge_ends_staleness_and_allows_other_binding() {
    let (core, first, alice1) = setup(ScriptedCore::DEFAULT_EVENT_BOUND);
    let second = core.attach();
    core.set_root(second, ROOT).unwrap();
    let alice2 = core.mint_caller(second, ALICE).unwrap();
    let next = completions(&core);

    Core::lookup(&core, envelope(first, 1), &alice1, ROOT, name(b"file"));
    let _ = take_ok(&next, first, 1);
    Core::lookup(&core, envelope(second, 1), &alice2, ROOT, name(b"file"));
    let _ = take_ok(&next, second, 1);

    core.break_node(FILE, Evidence::Weak, Scope::Object, &DATA);
    let ev_first = node_event(&core, first);
    let ev_second = node_event(&core, second);
    Core::purge_failed(
        &core,
        first,
        PurgeFailed::Node {
            node: FILE,
            revision: ev_first.revision,
        },
    );
    ack_node(&core, second, FILE, ev_second.revision);
    assert!(core.node_stale(FILE));

    Core::forget(&core, first, FILE, 1);
    assert!(!core.node_stale(FILE));
    assert_eq!(core.next_event(first), None);

    let handle = open_file(&core, second, &alice2, 2);
    Core::read(
        &core,
        envelope(second, 3),
        &handle,
        ByteRange::new(0, 64).unwrap(),
    );
    match take_ok(&next, second, 3).0 {
        Reply::Data(data) => assert_eq!(data.as_bytes(), ALICE_BYTES),
        other => panic!("expected Data, got {other:?}"),
    }
}

#[test]
fn forget_before_overflow_purge_failed_does_not_orphan_staleness() {
    let (core, first, alice1) = setup(64);
    let second = core.attach();
    core.set_root(second, ROOT).unwrap();
    let alice2 = core.mint_caller(second, ALICE).unwrap();
    let next = completions(&core);

    Core::lookup(&core, envelope(first, 1), &alice1, ROOT, name(b"file"));
    let _ = take_ok(&next, first, 1);
    let second_handle = open_file(&core, second, &alice2, 1);

    core.break_node(FILE, Evidence::Weak, Scope::Object, &DATA);
    core.break_node(ROOT, Evidence::Weak, Scope::Object, &DATA);
    let ov_first = overflow_event(&core, first);
    let ov_second = overflow_event(&core, second);
    ack_overflow(&core, second, ov_second.revision);

    Core::forget(&core, first, FILE, 1);
    Core::purge_failed(
        &core,
        first,
        PurgeFailed::OverflowNode {
            node: FILE,
            revision: ov_first.revision,
        },
    );
    assert_eq!(core.layer_faults(first), 0);
    assert!(!core.node_stale(FILE));
    assert_eq!(
        core.check_handle(second, &second_handle),
        Err(VfsError::Stale)
    );

    let fresh = open_file(&core, second, &alice2, 2);
    Core::read(
        &core,
        envelope(second, 3),
        &fresh,
        ByteRange::new(0, 64).unwrap(),
    );
    match take_ok(&next, second, 3).0 {
        Reply::Data(data) => assert_eq!(data.as_bytes(), ALICE_BYTES),
        other => panic!("expected Data, got {other:?}"),
    }
}

#[test]
fn held_open_by_name_fenced_when_parent_forgotten_or_loses_execute() {
    let (core, binding, alice) = setup(ScriptedCore::DEFAULT_EVENT_BOUND);
    let next = completions(&core);

    Core::lookup(&core, envelope(binding, 1), &alice, ROOT, name(b"dir"));
    let _ = take_ok(&next, binding, 1);

    let target = OpenTarget::Entry {
        parent: SUBDIR,
        name: name(b"secret"),
    };
    core.hold_requests(binding, true);
    Core::open(
        &core,
        envelope(binding, 2),
        &alice,
        open_read(target.clone()),
    );
    core.script_access(
        SUBDIR,
        ALICE_CTX,
        AccessMask::from_bits(AccessMask::READ).unwrap(),
    );
    assert_eq!(
        core.submit_held(binding, RequestId(2)),
        SubmitOutcome::Fenced
    );
    assert_eq!(take_err(&next, binding, 2).0, VfsError::Access);
    assert_eq!(core.held_refs(binding, SECRET_FILE), 0);
    assert_eq!(core.open_handles(binding), 0);

    core.script_access(
        SUBDIR,
        ALICE_CTX,
        AccessMask::from_bits(AccessMask::READ | AccessMask::EXECUTE).unwrap(),
    );
    Core::open(&core, envelope(binding, 3), &alice, open_read(target));
    Core::forget(&core, binding, SUBDIR, 1);
    assert_eq!(
        core.submit_held(binding, RequestId(3)),
        SubmitOutcome::Fenced
    );
    assert_eq!(take_err(&next, binding, 3).0, VfsError::Stale);
    assert_eq!(core.held_refs(binding, SUBDIR), 0);
    assert_eq!(core.held_refs(binding, SECRET_FILE), 0);
    assert_eq!(core.open_handles(binding), 0);
}

#[test]
fn wait_completion_wakes_on_delivery_and_returns_none_on_detach() {
    let (core, binding, alice) = setup(ScriptedCore::DEFAULT_EVENT_BOUND);
    core.hold_requests(binding, true);
    Core::get_attributes(&core, envelope(binding, 1), &alice, ROOT);

    let (tx, rx) = mpsc::channel();
    thread::scope(|scope| {
        let waiter = scope.spawn(|| {
            tx.send(()).unwrap();
            let first = core.wait_completion(binding).expect("expected completion");
            tx.send(()).unwrap();
            let ended = core.wait_completion(binding);
            (first, ended)
        });
        rx.recv().unwrap();
        assert_eq!(
            core.submit_held(binding, RequestId(1)),
            SubmitOutcome::Delivered
        );
        rx.recv().unwrap();
        core.detach(binding);
        let ((id, completion), ended) = waiter.join().unwrap();
        assert_eq!(id, RequestId(1));
        assert!(matches!(completion.outcome, Ok(Reply::Attributes(_))));
        assert!(ended.is_none());
    });
}

#[test]
fn replacing_directory_stales_existing_cookies() {
    let (core, binding, alice) = setup(ScriptedCore::DEFAULT_EVENT_BOUND);
    let next = completions(&core);

    let (dir_h, old_cookie) = open_directory_with_cookie(&core, binding, &alice);

    core.script_directory(attrs(ROOT, NodeKind::Directory, 0o755, 0))
        .unwrap();
    Core::read_directory(
        &core,
        envelope(binding, 3),
        &dir_h,
        old_cookie,
        ListingBudget::new(4096).unwrap(),
    );
    assert_eq!(take_err(&next, binding, 3).0, VfsError::Stale);
}

#[test]
fn caller_of_another_binding_cannot_look_up_or_open_by_name() {
    let (core, _, alice) = setup(ScriptedCore::DEFAULT_EVENT_BOUND);
    let second = core.attach();
    core.set_root(second, ROOT).unwrap();
    let next = completions(&core);

    Core::lookup(&core, envelope(second, 1), &alice, ROOT, name(b"file"));
    assert_eq!(take_err(&next, second, 1).0, VfsError::Stale);
    assert_eq!(core.held_refs(second, FILE), 0);

    Core::open(
        &core,
        envelope(second, 2),
        &alice,
        open_read(OpenTarget::Entry {
            parent: ROOT,
            name: name(b"file"),
        }),
    );
    assert_eq!(take_err(&next, second, 2).0, VfsError::Stale);
    assert_eq!(core.held_refs(second, FILE), 0);
    assert_eq!(core.open_handles(second), 0);
}

#[test]
fn guest_lookup_does_not_authorize_another_callers_open_by_node() {
    let (core, binding, alice) = setup(ScriptedCore::DEFAULT_EVENT_BOUND);
    let guest = core
        .mint_caller(binding, Attestation::FuseUid { uid: 2000 })
        .unwrap();
    let next = completions(&core);

    Core::lookup(&core, envelope(binding, 1), &guest, ROOT, name(b"file"));
    assert!(matches!(take_ok(&next, binding, 1).0, Reply::Entry(entry) if entry.node == FILE));
    assert_eq!(core.held_refs(binding, FILE), 1);

    Core::open(
        &core,
        envelope(binding, 2),
        &alice,
        open_read(OpenTarget::Node(FILE)),
    );
    assert_eq!(take_err(&next, binding, 2).0, VfsError::Stale);
    assert_eq!(core.open_handles(binding), 0);
    assert_eq!(core.held_refs(binding, FILE), 1);

    Core::lookup(&core, envelope(binding, 3), &alice, ROOT, name(b"file"));
    assert!(matches!(take_ok(&next, binding, 3).0, Reply::Entry(entry) if entry.node == FILE));
    Core::open(
        &core,
        envelope(binding, 4),
        &alice,
        open_read(OpenTarget::Node(FILE)),
    );
    assert!(matches!(take_ok(&next, binding, 4).0, Reply::Opened { .. }));
}
