// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The continuity and break-order checks fail exactly on the orders ADR
//! 0004, O45, point 3, forbids.

use super::{BREAK_ORDER, Binding, BreakOrder, CONTINUITY, Continuity};
use crate::model::fixtures::{FS1, FS2, ME, PEER, big, small};

#[test]
fn a_stale_read_under_trust_passes_until_the_next_completed_call() {
    let mut check = Continuity::default();
    let stale = check.promise_granted(FS1, ME, small(), 1);
    check.read(stale, 2, true);
    check.break_failed(FS1, ME, small(), 1);
    check.read(stale, 2, true);
    assert_eq!(check.check(), Ok(()));
    check.call_completed(FS2, ME);
    check.read(stale, 2, true);
    assert_eq!(
        check.check(),
        Ok(()),
        "a call to another server changes nothing"
    );
    check.call_completed(FS1, ME);
    let fresh = check.promise_granted(FS1, ME, small(), 2);
    check.read(fresh, 2, true);
    check.read(stale, 2, false);
    assert_eq!(check.check(), Ok(()), "fresh, or stale without trust");
    check.read(stale, 2, true);
    assert_eq!(check.check(), Err(CONTINUITY));
}

#[test]
fn a_completed_call_before_any_failure_allows_nothing_new() {
    let mut check = Continuity::default();
    let promise = check.promise_granted(FS1, ME, small(), 1);
    check.call_completed(FS1, ME);
    check.break_failed(FS1, ME, small(), 1);
    check.read(promise, 2, true);
    assert_eq!(check.check(), Ok(()));
    check.call_completed(FS1, ME);
    check.read(promise, 3, true);
    assert_eq!(check.check(), Err(CONTINUITY));
}

#[test]
fn continuity_second_failure_preserves_completed_call_of_first() {
    let mut check = Continuity::default();
    let first = check.promise_granted(FS1, ME, small(), 1);
    check.break_failed(FS1, ME, small(), 1);
    check.call_completed(FS1, ME);
    let second = check.promise_granted(FS1, ME, big(), 1);
    check.break_failed(FS1, ME, big(), 1);
    check.read(second, 2, true);
    assert_eq!(
        check.check(),
        Ok(()),
        "no call has completed after the second failure"
    );
    check.read(first, 2, true);
    assert_eq!(check.check(), Err(CONTINUITY));
}

#[test]
fn continuity_fresh_promise_after_recovery_does_not_inherit_old_failure() {
    let mut check = Continuity::default();
    let _old = check.promise_granted(FS1, ME, small(), 1);
    check.break_failed(FS1, ME, small(), 1);
    check.call_completed(FS1, ME);
    let fresh = check.promise_granted(FS1, ME, small(), 2);
    // A new write moved the file to version 3 while its break is still in flight.
    check.read(fresh, 3, true);
    assert_eq!(check.check(), Ok(()));
    // Even if that new break fails, no call has completed since it failed.
    check.break_failed(FS1, ME, small(), 2);
    check.read(fresh, 3, true);
    assert_eq!(check.check(), Ok(()));
    check.call_completed(FS1, ME);
    check.read(fresh, 3, true);
    assert_eq!(check.check(), Err(CONTINUITY));
}

#[test]
fn continuity_promise_granted_before_the_next_completed_call_is_in_doubt_too() {
    let mut check = Continuity::default();
    let _broken = check.promise_granted(FS1, ME, small(), 1);
    check.break_failed(FS1, ME, small(), 1);
    // No call has completed since the failure, so the client has not
    // recovered when it gets this promise.
    let other = check.promise_granted(FS1, ME, big(), 1);
    check.read(other, 2, true);
    assert_eq!(check.check(), Ok(()));
    check.call_completed(FS1, ME);
    check.read(other, 2, true);
    assert_eq!(check.check(), Err(CONTINUITY));
}

#[test]
fn continuity_failed_break_puts_other_files_on_same_server_in_doubt() {
    let mut check = Continuity::default();
    let _small = check.promise_granted(FS1, ME, small(), 1);
    let other = check.promise_granted(FS1, ME, big(), 1);
    check.break_failed(FS1, ME, small(), 1);
    check.call_completed(FS1, ME);
    check.read(other, 1, true);
    assert_eq!(check.check(), Ok(()), "an unchanged file is not stale");
    check.read(other, 2, true);
    assert_eq!(check.check(), Err(CONTINUITY));
}

#[test]
fn continuity_second_client_events_do_not_affect_first_client() {
    let mut check = Continuity::default();
    let mine = check.promise_granted(FS1, ME, small(), 1);
    let peer = check.promise_granted(FS1, PEER, small(), 1);
    check.break_failed(FS1, ME, small(), 1);
    check.call_completed(FS1, PEER);
    check.read(mine, 2, true);
    assert_eq!(
        check.check(),
        Ok(()),
        "another client's completed call does not close mine"
    );
    check.call_completed(FS1, ME);
    check.read(peer, 2, true);
    assert_eq!(
        check.check(),
        Ok(()),
        "my failed break does not taint another client"
    );
    check.read(mine, 2, true);
    assert_eq!(check.check(), Err(CONTINUITY));
}

#[test]
fn continuity_break_of_an_older_version_spares_the_file_fetched_since() {
    // Version 2 was fetched after the write that ended version 1's promise,
    // and before the delivery of that break failed.
    let mut check = Continuity::default();
    let current = check.promise_granted(FS1, ME, small(), 2);
    check.break_failed(FS1, ME, small(), 1);
    check.call_completed(FS1, ME);
    check.read(current, 2, true);
    assert_eq!(check.check(), Ok(()));
}

#[test]
fn continuity_restore_with_lower_or_repeated_version_uses_promise_identity() {
    // Restore lowers the numeric version: the old promise is still stale.
    let mut lower = Continuity::default();
    let old = lower.promise_granted(FS1, ME, small(), 5);
    lower.break_failed(FS1, ME, small(), 5);
    lower.call_completed(FS1, ME);
    lower.read(old, 2, true);
    assert_eq!(lower.check(), Err(CONTINUITY));

    // A fresh promise obtained at the lower post-restore version is not tainted.
    let mut recovered = Continuity::default();
    let _before = recovered.promise_granted(FS1, ME, small(), 5);
    recovered.break_failed(FS1, ME, small(), 5);
    recovered.call_completed(FS1, ME);
    let after = recovered.promise_granted(FS1, ME, small(), 2);
    recovered.read(after, 3, true);
    assert_eq!(recovered.check(), Ok(()));

    // Restore repeats the broken numeric version: the fresh promise passes,
    // while serving the old broken promise still fails.
    let mut repeated = Continuity::default();
    let stale = repeated.promise_granted(FS1, ME, small(), 1);
    repeated.break_failed(FS1, ME, small(), 1);
    repeated.call_completed(FS1, ME);
    let current = repeated.promise_granted(FS1, ME, small(), 1);
    repeated.read(current, 1, true);
    repeated.read(current, 2, true);
    assert_eq!(repeated.check(), Ok(()));
    repeated.read(stale, 1, true);
    assert_eq!(repeated.check(), Err(CONTINUITY));
}

#[test]
fn a_reply_submitted_after_its_break_is_effective_breaks_the_order() {
    for binding in [Binding::InProcess, Binding::FrontEnd] {
        let mut order = BreakOrder::default();
        order.submitted(binding, small(), 1);
        order.effective(binding, small(), 1);
        order.submitted(binding, small(), 2);
        assert_eq!(order.check(), Ok(()), "{binding:?}");
        order.submitted(binding, small(), 1);
        assert_eq!(order.check(), Err(BREAK_ORDER), "{binding:?}");
    }
}

#[test]
fn a_break_effective_at_one_binding_does_not_bind_the_other() {
    let mut order = BreakOrder::default();
    order.effective(Binding::InProcess, small(), 1);
    order.submitted(Binding::FrontEnd, small(), 1);
    order.submitted(Binding::InProcess, big(), 1);
    assert_eq!(order.check(), Ok(()));
}
