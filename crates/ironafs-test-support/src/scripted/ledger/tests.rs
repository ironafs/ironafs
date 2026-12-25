// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Unit tests for the scripted core's capability ledger.

use ironafs_vfs::{Attestation, ContextId, NodeId};

use super::Ledger;

#[test]
fn detach_removes_binding_caller_and_handle_records() {
    let mut ledger = Ledger::new(7);
    let alice = Attestation::FuseUid { uid: 1000 };
    ledger.script_context(alice, ContextId(1));
    let first = ledger.attach();
    let second = ledger.attach();

    let caller_first = ledger.mint_caller(first, alice).unwrap();
    let caller_second = ledger.mint_caller(second, alice).unwrap();
    let handle_first = ledger.open_handle(first, &caller_first, NodeId(1)).unwrap();
    let _handle_second = ledger
        .open_handle(second, &caller_second, NodeId(1))
        .unwrap();
    let cookie = ledger.fresh_cookie();
    ledger.commit_cookies(handle_first.nonce(), &[(cookie, 1, 1)]);
    ledger.fault(first);

    assert_eq!(ledger.callers.len(), 2);
    assert_eq!(ledger.handles.len(), 2);
    assert_eq!(ledger.open_handles(first), 1);

    ledger.detach(first);

    assert_eq!(ledger.callers.len(), 1);
    assert_eq!(ledger.handles.len(), 1);
    assert_eq!(ledger.open_handles(first), 0);
    assert_eq!(ledger.open_handles(second), 1);
    assert_eq!(ledger.faults(first), 1);
    assert!(ledger.lookup_cookie(handle_first.nonce(), cookie).is_none());
}
