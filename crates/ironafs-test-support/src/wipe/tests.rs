// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Controls for recording and checking wipes over live synthetic slices.

use std::cell::Cell;
use std::panic::{AssertUnwindSafe, catch_unwind, panic_any};
use std::sync::Barrier;
use std::thread;

use super::{Report, Scope, TraceError, check, record};

thread_local! {
    static ERASE_CALLS: Cell<usize> = const { Cell::new(0) };
    static ERASED: Cell<Option<(usize, usize)>> = const { Cell::new(None) };
    static ENTRY_COUNT: Cell<Option<usize>> = const { Cell::new(None) };
}

#[track_caller]
fn assert_event(report: &Report, ordinal: usize, expected: (usize, usize)) {
    let event = &report.events[ordinal];
    assert!(event.address == expected.0, "wrong slice at wipe {ordinal}");
    assert_eq!(event.length, expected.1, "wrong length at wipe {ordinal}");
}

fn identity(bytes: &[u8]) -> (usize, usize) {
    (bytes.as_ptr().addr(), bytes.len())
}

fn fill(bytes: &mut [u8]) {
    ENTRY_COUNT.with(|seen| {
        seen.set(super::with_session(|session| Ok(session.report.events.len())).ok());
    });
    ERASE_CALLS.with(|calls| calls.set(calls.get() + 1));
    ERASED.with(|seen| seen.set(Some(identity(bytes))));
    super::zero(bytes);
}

fn no_op(_: &mut [u8]) {}

#[test]
fn recording_wipes_and_reports_live_slices_in_order() {
    let scope = Scope::recording(2).unwrap();
    let mut bytes = [0xa5; 8];
    let whole = identity(&bytes[1..7]);
    let empty = identity(&bytes[7..7]);

    record(&mut bytes[1..7]);
    assert_eq!(scope.count(), Ok(1));
    record(&mut bytes[7..7]);
    assert_eq!(scope.count(), Ok(2));
    assert_eq!(bytes, [0xa5, 0, 0, 0, 0, 0, 0, 0xa5]);

    let report = scope.report().unwrap();
    assert_eq!(report.events.len(), 2);
    assert_event(&report, 0, whole);
    assert_event(&report, 1, empty);
    assert_eq!(report.nonzero, []);
    assert_eq!(format!("{:?}", report.events[0]), "Event { .. }");
}

#[test]
fn checking_calls_the_bound_eraser_once_on_each_nonzero_slice() {
    let scope = Scope::checking(3, fill).unwrap();
    ERASE_CALLS.with(|calls| calls.set(0));
    let mut bytes = [0xa5; 64];
    for (ordinal, size) in [8, 32, 64].into_iter().enumerate() {
        bytes.fill(0xa5);
        let expected = identity(&bytes[..size]);
        check(&mut bytes[..size]);
        assert_eq!(scope.count(), Ok(ordinal + 1));
        ENTRY_COUNT.with(|seen| assert_eq!(seen.get(), Some(ordinal + 1)));
        ERASE_CALLS.with(|calls| assert_eq!(calls.get(), ordinal + 1));
        ERASED.with(|seen| assert!(seen.get() == Some(expected), "wrong erase argument"));
        assert_eq!(&bytes[..size], vec![0; size]);
        assert!(bytes[size..].iter().all(|&byte| byte == 0xa5));
    }
    let report = scope.report().unwrap();
    assert_eq!(report.events.len(), 3);
    for (ordinal, size) in [8, 32, 64].into_iter().enumerate() {
        assert_event(&report, ordinal, identity(&bytes[..size]));
    }
    assert_eq!(report.nonzero, []);
}

#[test]
fn checking_reports_the_last_nonzero_byte_without_repairing_it() {
    fn keep_last(bytes: &mut [u8]) {
        let (_, prefix) = bytes.split_last_mut().unwrap();
        prefix.fill(0);
    }
    let scope = Scope::checking(2, keep_last).unwrap();
    let mut zero = [0; 8];
    let mut bytes = [0xa5; 8];
    check(&mut zero);
    check(&mut bytes);

    let report = scope.report().unwrap();
    assert_eq!(report.nonzero, [1]);
    assert_eq!(report.events.len(), 2);
    assert_eq!(bytes, [0, 0, 0, 0, 0, 0, 0, 0xa5]);
}

#[test]
fn checking_reports_each_no_op_on_nonzero_data() {
    let scope = Scope::checking(4, no_op).unwrap();
    let mut bytes = [0x5a; 64];
    check(&mut []);
    for size in [8, 32, 64] {
        check(&mut bytes[..size]);
    }

    let report = scope.report().unwrap();
    assert_eq!(report.nonzero, [1, 2, 3]);
    assert_eq!(report.events.len(), 4);
    assert_eq!(bytes, [0x5a; 64]);
}

#[test]
fn scope_rejects_nesting_without_replacing_the_active_session() {
    let scope = Scope::recording(1).unwrap();
    assert_eq!(Scope::checking(1, no_op).unwrap_err(), TraceError::Nested);
    record(&mut [0x5a]);
    assert_eq!(scope.report().unwrap().events.len(), 1);
}

#[test]
fn scope_surfaces_a_callback_without_a_session() {
    let mut bytes = [0x5a];
    record(&mut bytes);
    assert_eq!(Scope::recording(1).unwrap_err(), TraceError::MissingSession);
    check(&mut bytes);
    assert_eq!(
        Scope::checking(1, no_op).unwrap_err(),
        TraceError::MissingSession
    );
    let fresh = Scope::recording(0).unwrap();
    assert_eq!(fresh.report().unwrap().events.len(), 0);
}

#[test]
fn scope_rejects_the_wrong_mode() {
    let scope = Scope::recording(1).unwrap();
    check(&mut [0x5a]);
    assert_eq!(scope.report().unwrap_err(), TraceError::WrongMode);

    let scope = Scope::checking(1, no_op).unwrap();
    record(&mut [0x5a]);
    assert_eq!(scope.report().unwrap_err(), TraceError::WrongMode);
}

#[test]
fn scope_reports_an_extra_event_even_during_unwind() {
    let scope = Scope::recording(1).unwrap();
    record(&mut [0x5a]);
    let mut extra = [0xa5];
    let panic = catch_unwind(AssertUnwindSafe(|| {
        let _owner = Owner(&mut extra);
        panic_any(Marker);
    }));
    assert!(panic.unwrap_err().is::<Marker>());
    assert_eq!(scope.report().unwrap_err(), TraceError::ExcessEvents);
    let fresh = Scope::recording(0).unwrap();
    assert_eq!(fresh.report().unwrap().events.len(), 0);
}

#[test]
fn scope_latches_a_borrow_conflict() {
    let scope = Scope::recording(1).unwrap();
    super::SESSION.with(|slot| {
        let _borrow = slot.borrow_mut();
        record(&mut [0xa5]);
    });
    assert_eq!(scope.report().unwrap_err(), TraceError::Borrowed);
}

#[test]
fn scope_rejects_a_reentrant_callback() {
    fn reenter(bytes: &mut [u8]) {
        record(&mut [0xa5]);
        super::zero(bytes);
    }
    let scope = Scope::checking(2, reenter).unwrap();
    check(&mut [0x5a]);
    assert_eq!(scope.report().unwrap_err(), TraceError::Reentrant);
}

#[test]
fn scope_rejects_a_callback_that_unwinds_before_the_read_back() {
    let scope = Scope::checking(1, |_| panic_any(Marker)).unwrap();
    let panic = catch_unwind(|| check(&mut [0xa5; 8]));

    assert!(panic.unwrap_err().is::<Marker>());
    assert_eq!(scope.report().unwrap_err(), TraceError::Reentrant);
}

struct Marker;

struct Owner<'a>(&'a mut [u8]);

impl Drop for Owner<'_> {
    fn drop(&mut self) {
        record(self.0);
    }
}

#[test]
fn recording_keeps_drop_order_when_an_owner_unwinds() {
    let scope = Scope::recording(2).unwrap();
    let mut first = [0xa5; 8];
    let mut second = [0x5a; 32];
    let panic = catch_unwind(AssertUnwindSafe(|| {
        let _owner = Owner(&mut second);
        record(&mut first);
        panic_any(Marker);
    }));

    assert!(panic.unwrap_err().is::<Marker>());
    assert_eq!(first, [0; 8]);
    assert_eq!(second, [0; 32]);
    let report = scope.report().unwrap();
    assert_eq!(report.events.len(), 2);
    assert_event(&report, 0, identity(&first));
    assert_event(&report, 1, identity(&second));
}

#[test]
fn dropping_a_scope_on_return_or_unwind_clears_the_session() {
    drop(Scope::recording(1).unwrap());
    let panic = catch_unwind(|| {
        let _scope = Scope::recording(1).unwrap();
        record(&mut [0xa5]);
        panic_any(Marker);
    });
    assert!(panic.unwrap_err().is::<Marker>());
    assert_eq!(
        Scope::recording(0).unwrap().report().unwrap().events.len(),
        0
    );
}

#[test]
fn concurrent_threads_keep_their_modes_and_logs_isolated() {
    let barrier = Barrier::new(2);
    thread::scope(|threads| {
        let a = threads.spawn(|| {
            let scope = Scope::recording(1);
            barrier.wait();
            let scope = scope.unwrap();
            let mut bytes = [0xa5; 8];
            record(&mut bytes);
            let report = scope.report().unwrap();
            assert_eq!(bytes, [0; 8]);
            assert_eq!(report.events.len(), 1);
            assert_event(&report, 0, identity(&bytes));
            assert_eq!(report.nonzero, []);
        });
        let b = threads.spawn(|| {
            let scope = Scope::checking(1, no_op);
            barrier.wait();
            let scope = scope.unwrap();
            let mut bytes = [0x5a; 32];
            check(&mut bytes);
            let report = scope.report().unwrap();
            assert_eq!(bytes, [0x5a; 32]);
            assert_eq!(report.events.len(), 1);
            assert_event(&report, 0, identity(&bytes));
            assert_eq!(report.nonzero, [0]);
        });
        a.join().unwrap();
        b.join().unwrap();
    });
}
