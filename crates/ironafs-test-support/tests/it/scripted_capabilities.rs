// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests for the scripted core's capability table: each capability acts
//! only on the binding it was minted for, only while its generation and
//! handle are live, and only if the core recorded it (ADR 0004, C8,
//! point 2; C13; C14, point 3).

use ironafs_test_support::ScriptedCore;
use ironafs_vfs::{
    Attestation, BindingId, CallerCap, ContextId, CredentialGeneration, HandleCap, HandleId, Mint,
    Reply, VfsError,
};

use crate::support::{ALICE, FILE};

const ALICE_CONTEXT: ContextId = ContextId(1);

/// A core with two bindings and one scripted caller.
fn core() -> (ScriptedCore, BindingId, BindingId) {
    let core = ScriptedCore::new(7);
    let first = core.attach();
    let second = core.attach();
    core.script_context(ALICE, ALICE_CONTEXT);
    (core, first, second)
}

fn caller(core: &ScriptedCore, binding: BindingId) -> CallerCap {
    core.mint_caller(binding, ALICE).unwrap()
}

fn handle(core: &ScriptedCore, binding: BindingId) -> HandleCap {
    let cap = caller(core, binding);
    core.open_handle(binding, &cap, FILE).unwrap()
}

#[test]
fn caller_acts_on_its_own_binding() {
    let (core, first, _) = core();
    let cap = caller(&core, first);
    assert_eq!(cap.binding(), first);
    assert_eq!(core.check_caller(first, &cap), Ok(ALICE_CONTEXT));
}

#[test]
fn caller_minted_for_one_binding_is_refused_on_another() {
    let (core, first, second) = core();
    let cap = caller(&core, first);
    assert_eq!(core.check_caller(second, &cap), Err(VfsError::Stale));
    // A capability recorded for another binding is a fault of the binding
    // that presented it, and of no other.
    assert_eq!(core.layer_faults(second), 1);
    assert_eq!(core.layer_faults(first), 0);
}

#[test]
fn caller_from_a_foreign_mint_is_refused() {
    let (core, first, _) = core();
    let real = caller(&core, first);
    // Every visible field but the nonce is the real one's: refused only if
    // the core looks the nonce up in its own table.
    let forged = Mint::new().caller(first, ALICE_CONTEXT, real.generation(), real.nonce() ^ 1);
    assert_eq!(core.check_caller(first, &forged), Err(VfsError::Stale));
    assert_eq!(core.layer_faults(first), 0);
}

#[test]
fn caller_acts_as_recorded_whatever_it_reports_of_itself() {
    let (core, first, _) = core();
    let real = caller(&core, first);
    let altered = Mint::new().caller(first, ContextId(2), CredentialGeneration(9), real.nonce());
    assert_eq!(core.check_caller(first, &altered), Ok(ALICE_CONTEXT));
    // A handle opened with it carries the recorded authority too.
    let opened = core.open_handle(first, &altered, FILE).unwrap();
    core.retire_generation(ContextId(2));
    assert_eq!(core.check_handle(first, &opened), Ok(FILE));
    core.retire_generation(ALICE_CONTEXT);
    assert_eq!(core.check_handle(first, &opened), Err(VfsError::Stale));
}

#[test]
fn capability_naming_another_binding_than_its_record_is_refused() {
    let (core, first, second) = core();
    let real = caller(&core, first);
    let moved = Mint::new().caller(second, ALICE_CONTEXT, real.generation(), real.nonce());
    assert_eq!(core.check_caller(first, &moved), Err(VfsError::Stale));
    let real = handle(&core, first);
    let moved = Mint::new().handle(second, real.handle(), real.nonce());
    assert_eq!(core.check_handle(first, &moved), Err(VfsError::Stale));
    // The record is this binding's, so neither is a fault.
    assert_eq!(core.layer_faults(first), 0);
}

#[test]
fn caller_of_a_retired_generation_is_stale() {
    let (core, first, _) = core();
    let old = caller(&core, first);
    core.retire_generation(ALICE_CONTEXT);
    assert_eq!(core.check_caller(first, &old), Err(VfsError::Stale));
    let new = caller(&core, first);
    assert_eq!(new.generation(), CredentialGeneration(2));
    assert_eq!(core.check_caller(first, &new), Ok(ALICE_CONTEXT));
}

#[test]
fn unscripted_uid_on_a_shared_binding_gets_a_context_of_its_own() {
    let (core, first, second) = core();
    // A shared binding finds or creates the uid's context (contract
    // specification, 5.3, point 1): the same uid finds the same context on
    // any binding, and no scripted context is reused.
    let root = core
        .mint_caller(first, Attestation::FuseUid { uid: 0 })
        .unwrap();
    let again = core
        .mint_caller(second, Attestation::FuseUid { uid: 0 })
        .unwrap();
    let other = core
        .mint_caller(first, Attestation::FskitUid { uid: 0 })
        .unwrap();
    assert_eq!(root.context(), again.context());
    assert_ne!(root.context(), ALICE_CONTEXT);
    assert_eq!(core.check_caller(first, &other), Ok(other.context()));
    assert_eq!(core.check_caller(first, &root), Ok(root.context()));
    assert_eq!(core.layer_faults(first), 0);
}

#[test]
fn caller_on_an_unknown_binding_is_refused() {
    let (core, _, _) = core();
    assert_eq!(
        core.mint_caller(BindingId(99), ALICE)
            .map(|cap| cap.context()),
        Err(VfsError::Stale)
    );
}

#[test]
fn nonces_differ_between_capabilities() {
    let (core, first, _) = core();
    let one = caller(&core, first);
    let two = caller(&core, first);
    assert_ne!(one.nonce(), two.nonce());
    assert_eq!(core.check_caller(first, &one), Ok(ALICE_CONTEXT));
    assert_eq!(core.check_caller(first, &two), Ok(ALICE_CONTEXT));
}

#[test]
fn handle_acts_on_its_own_binding() {
    let (core, first, _) = core();
    let cap = handle(&core, first);
    assert_eq!(core.check_handle(first, &cap), Ok(FILE));
}

#[test]
fn handle_minted_for_one_binding_is_refused_on_another() {
    let (core, first, second) = core();
    let cap = handle(&core, first);
    assert_eq!(core.check_handle(second, &cap), Err(VfsError::Stale));
    assert_eq!(core.layer_faults(second), 1);
    assert_eq!(core.layer_faults(first), 0);
}

#[test]
fn handle_from_a_foreign_mint_is_refused() {
    let (core, first, _) = core();
    let real = handle(&core, first);
    let forged = Mint::new().handle(first, real.handle(), real.nonce() ^ 1);
    assert_eq!(core.check_handle(first, &forged), Err(VfsError::Stale));
    assert_eq!(core.layer_faults(first), 0);
}

#[test]
fn open_with_a_caller_of_another_binding_is_refused() {
    let (core, first, second) = core();
    let cap = caller(&core, first);
    assert_eq!(
        core.open_handle(second, &cap, FILE).map(|cap| cap.handle()),
        Err(VfsError::Stale)
    );
    assert_eq!(core.layer_faults(second), 1);
    assert_eq!(core.layer_faults(first), 0);
}

#[test]
fn revoked_handle_is_stale() {
    let (core, first, _) = core();
    let cap = handle(&core, first);
    let other = handle(&core, first);
    core.revoke_handle(cap.handle());
    assert_eq!(core.check_handle(first, &cap), Err(VfsError::Stale));
    assert_eq!(core.check_handle(first, &other), Ok(FILE));
}

#[test]
fn handle_of_a_retired_generation_is_stale() {
    let (core, first, _) = core();
    let cap = handle(&core, first);
    core.retire_generation(ALICE_CONTEXT);
    assert_eq!(core.check_handle(first, &cap), Err(VfsError::Stale));
}

#[test]
fn detach_makes_its_handles_and_callers_stale() {
    let (core, first, second) = core();
    let gone_caller = caller(&core, first);
    let gone_handle = handle(&core, first);
    let kept = handle(&core, second);
    assert_eq!(core.open_handles(first), 1);
    assert_eq!(core.open_handles(second), 1);
    core.detach(first);
    assert_eq!(core.open_handles(first), 0);
    assert_eq!(core.open_handles(second), 1);
    assert_eq!(core.check_caller(first, &gone_caller), Err(VfsError::Stale));
    assert_eq!(core.check_handle(first, &gone_handle), Err(VfsError::Stale));
    // Records of the detached binding are removed, so presenting them on
    // another binding finds no record and counts no cross-binding fault.
    assert_eq!(
        core.check_caller(second, &gone_caller),
        Err(VfsError::Stale)
    );
    assert_eq!(
        core.check_handle(second, &gone_handle),
        Err(VfsError::Stale)
    );
    assert_eq!(core.layer_faults(second), 0);
    assert_eq!(core.check_handle(second, &kept), Ok(FILE));
}

#[test]
fn release_ends_the_handle() {
    let (core, first, _) = core();
    let cap = handle(&core, first);
    let kept = handle(&core, first);
    // The same id and nonce, so the probe passes while the handle lives.
    let probe = Mint::new().handle(first, cap.handle(), cap.nonce());
    assert_eq!(core.check_handle(first, &probe), Ok(FILE));
    let _ = core.release(first, cap);
    assert_eq!(core.check_handle(first, &probe), Err(VfsError::Stale));
    assert_eq!(core.check_handle(first, &kept), Ok(FILE));
    assert_eq!(core.layer_faults(first), 0);
}

#[test]
fn release_on_another_binding_leaves_the_handle_live() {
    let (core, first, second) = core();
    let cap = handle(&core, first);
    // Each copy has the live handle's id and nonce. The presenting binding,
    // the one the copy names and the recorded one must all agree, or
    // nothing is released. Each case breaks the agreement differently.
    for (presenting, named) in [(second, first), (second, second), (first, second)] {
        let faults = core.layer_faults(presenting);
        let copy = Mint::new().handle(named, cap.handle(), cap.nonce());
        let _ = core.release(presenting, copy);
        assert_eq!(core.check_handle(first, &cap), Ok(FILE));
        // Release still answers success; a capability with no record for
        // the presenting binding is that binding's fault (5.6, point 2).
        assert_eq!(core.layer_faults(presenting), faults + 1);
    }
    assert_eq!(core.layer_faults(second), 2);
    assert_eq!(core.layer_faults(first), 1);
}

#[test]
fn release_of_a_dead_handle_is_not_a_fault() {
    let (core, first, _) = core();
    let revoked = handle(&core, first);
    let retired = handle(&core, first);
    core.revoke_handle(revoked.handle());
    let _ = core.release(first, revoked);
    core.retire_generation(ALICE_CONTEXT);
    let _ = core.release(first, retired);
    assert_eq!(core.layer_faults(first), 0);
}

#[test]
fn release_completes_with_success_even_when_it_is_a_fault() {
    let (core, first, _) = core();
    let cap = handle(&core, first);
    let again = Mint::new().handle(first, cap.handle(), cap.nonce());
    for (released, faults) in [(cap, 0), (again, 1)] {
        let completion = core.release(first, released).unwrap();
        assert!(matches!(completion.outcome, Ok(Reply::Done)));
        assert_eq!(completion.ignored_extensions.tags(), []);
        assert_eq!(core.layer_faults(first), faults);
    }
}

#[test]
fn release_after_detach_gets_no_completion_and_is_not_a_fault() {
    let (core, first, _) = core();
    let cap = handle(&core, first);
    let probe = Mint::new().handle(first, cap.handle(), cap.nonce());
    core.detach(first);
    // The teardown ended the handle before its release arrived.
    assert_eq!(core.check_handle(first, &probe), Err(VfsError::Stale));
    assert!(core.release(first, cap).is_none());
    assert_eq!(core.layer_faults(first), 0);
}

#[test]
fn release_of_an_already_released_handle_is_a_fault() {
    let (core, first, _) = core();
    let cap = handle(&core, first);
    let again = Mint::new().handle(first, cap.handle(), cap.nonce());
    let _ = core.release(first, cap);
    let _ = core.release(first, again);
    assert_eq!(core.layer_faults(first), 1);
}

#[test]
fn unknown_smb_session_is_refused_and_counted() {
    let (core, first, _) = core();
    assert_eq!(
        core.mint_caller(first, Attestation::SmbSession { session: 9 })
            .map(|cap| cap.context()),
        Err(VfsError::Access)
    );
    assert_eq!(core.layer_faults(first), 1);
}

#[test]
fn faults_of_a_binding_not_attached_are_not_counted() {
    let (core, first, second) = core();
    let caller = caller(&core, first);
    let foreign = handle(&core, first);
    assert_eq!(core.check_caller(second, &caller), Err(VfsError::Stale));
    core.detach(second);
    assert_eq!(core.check_caller(second, &caller), Err(VfsError::Stale));
    assert_eq!(core.check_handle(second, &foreign), Err(VfsError::Stale));
    let _ = core.release(second, foreign);
    // Detaching keeps what was counted while the binding was attached.
    assert_eq!(core.layer_faults(second), 1);
}

#[test]
fn seed_fixes_the_nonces() {
    let nonce = |seed| {
        let core = ScriptedCore::new(seed);
        let binding = core.attach();
        caller(&core, binding).nonce()
    };
    assert_eq!(nonce(7), nonce(7));
    assert_ne!(nonce(7), nonce(8));
}

#[test]
fn handle_id_other_than_the_recorded_one_is_a_fault() {
    let (core, first, second) = core();
    let real = handle(&core, first);
    let other = HandleId(real.handle().0 + 1);
    // The nonce finds the record, whose handle is not the one supplied.
    let wrong = Mint::new().handle(first, other, real.nonce());
    assert_eq!(core.check_handle(first, &wrong), Err(VfsError::Stale));
    assert_eq!(core.layer_faults(first), 1);
    // The same nonce presented on another binding is that binding's fault.
    let wrong = Mint::new().handle(second, other, real.nonce());
    assert_eq!(core.check_handle(second, &wrong), Err(VfsError::Stale));
    assert_eq!(core.layer_faults(second), 1);
    assert_eq!(core.layer_faults(first), 1);
    assert_eq!(core.check_handle(first, &real), Ok(FILE));
}

#[test]
fn release_not_matching_the_record_is_a_fault_and_ends_nothing() {
    let (core, first, _) = core();
    let real = handle(&core, first);
    let nonce = Mint::new().handle(first, real.handle(), real.nonce() ^ 1);
    let _ = core.release(first, nonce);
    assert_eq!(core.layer_faults(first), 1);
    let id = Mint::new().handle(first, HandleId(real.handle().0 + 1), real.nonce());
    let _ = core.release(first, id);
    assert_eq!(core.layer_faults(first), 2);
    assert_eq!(core.check_handle(first, &real), Ok(FILE));
}

#[test]
fn created_context_is_none_a_test_named() {
    // Learn the id the core creates first, then name it, and the next one,
    // in a new core.
    let unscripted = Attestation::FuseUid { uid: 1001 };
    let core = ScriptedCore::new(7);
    let binding = core.attach();
    let created = core.mint_caller(binding, unscripted).unwrap().context();
    let next = ContextId(created.0 + 1);

    let core = ScriptedCore::new(7);
    let binding = core.attach();
    core.script_context(ALICE, created);
    core.retire_generation(next);
    let cap = core.mint_caller(binding, unscripted).unwrap();
    assert_ne!(cap.context(), created);
    assert_ne!(cap.context(), next);
    core.retire_generation(created);
    assert_eq!(core.check_caller(binding, &cap), Ok(cap.context()));
}

#[test]
fn scripted_smb_session_gets_its_context() {
    let (core, first, _) = core();
    let session = Attestation::SmbSession { session: 9 };
    core.script_context(session, ContextId(3));
    let cap = core.mint_caller(first, session).unwrap();
    assert_eq!(core.check_caller(first, &cap), Ok(ContextId(3)));
    assert_eq!(core.layer_faults(first), 0);
}
