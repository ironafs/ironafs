// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! A test-only owner with fixed safety storage and competing consumers.

use ironafs_budget::Account;

use super::allocation::{BUSY, Injection, Observer, Refused, Row, Storage};

#[derive(Clone, Copy)]
enum State {
    Node,
    Handle,
    Break,
    Request,
    Service,
}

const START: [Row; 5] = [[1, 0], [1, 0], [0, 0], [1, 0], [1, 0]];

struct Owner<'a>(Storage<'a>);

impl<'a> Owner<'a> {
    fn start(observer: &'a Observer<'a>, injection: Injection) -> Result<Self, Refused> {
        let mut storage = Storage::allocate(observer, START.len(), injection)?;
        storage.rows_mut().extend_from_slice(&START);
        Ok(Self(storage))
    }

    fn state(&self, state: State) -> Row {
        self.0.rows()[state as usize]
    }

    fn forget(&mut self) {
        self.0.rows_mut()[State::Node as usize] = [0, 0];
    }

    fn close(&mut self) {
        self.0.rows_mut()[State::Handle as usize] = [0, 0];
    }

    fn record_break(&mut self) {
        self.0.rows_mut()[State::Break as usize][0] = 1;
        self.acknowledge_break();
    }

    fn acknowledge_break(&mut self) {
        let state = &mut self.0.rows_mut()[State::Break as usize];
        assert_eq!(
            state[0], 1,
            "break acknowledged before suspicion was recorded"
        );
        state[1] = 1;
    }

    fn cancel(&mut self) {
        self.0.rows_mut()[State::Request as usize] = [0, 0];
    }

    fn shutdown(&mut self) {
        self.forget();
        self.close();
        self.cancel();
        self.0.rows_mut()[State::Service as usize] = [0, 0];
    }
}

#[track_caller]
fn at_ceiling(action: impl FnOnce(&mut Owner<'_>)) {
    let account = Account::new(20);
    let observer = Observer::new(&account, &|_| {});
    let mut owner = Owner::start(&observer, Injection::Exact).unwrap();
    let first = Storage::allocate(&observer, 2, Injection::Exact).unwrap();
    let second = Storage::allocate(&observer, 3, Injection::Exact).unwrap();
    observer.reconciled();
    assert_eq!(account.reserved(), account.ceiling());
    let attempts = observer.attempts.get();
    assert_eq!(
        Storage::allocate(&observer, 1, Injection::Exact).err(),
        Some(BUSY)
    );
    assert_eq!(
        owner.state(State::Node),
        [1, 0],
        "pressure evicted the pinned node"
    );
    action(&mut owner);
    assert_eq!(
        observer.attempts.get(),
        attempts,
        "safety path tried to allocate"
    );
    assert_eq!(account.reserved(), account.ceiling());
    observer.reconciled();
    drop((owner, first, second));
    observer.reconciled();
    assert_eq!(account.faults(), 0);
}

#[test]
fn forget_at_ceiling_releases_node() {
    at_ceiling(|owner| {
        owner.forget();
        assert_eq!(owner.state(State::Node), [0, 0]);
    });
}

#[test]
fn close_at_ceiling_releases_handle() {
    at_ceiling(|owner| {
        owner.close();
        assert_eq!(owner.state(State::Handle), [0, 0]);
    });
}

#[test]
fn break_at_ceiling_records_suspicion_before_acknowledging() {
    at_ceiling(|owner| {
        owner.record_break();
        assert_eq!(owner.state(State::Break), [1, 1]);
    });
}

#[test]
fn cancel_at_ceiling_clears_request() {
    at_ceiling(|owner| {
        owner.cancel();
        assert_eq!(owner.state(State::Request), [0, 0]);
    });
}

#[test]
fn shutdown_at_ceiling_drains_existing_state() {
    at_ceiling(|owner| {
        owner.shutdown();
        for state in [State::Node, State::Handle, State::Request, State::Service] {
            assert_eq!(owner.state(state), [0, 0]);
        }
    });
}

#[test]
fn startup_refusal_leaves_no_safety_charge() {
    let account = Account::new(9);
    let observer = Observer::new(&account, &|_| {});
    assert_eq!(Owner::start(&observer, Injection::Exact).err(), Some(BUSY));
    assert_eq!(observer.attempts.get(), 0);
    observer.reconciled();

    let account = Account::new(10);
    let observer = Observer::new(&account, &|_| {});
    assert_eq!(
        Owner::start(&observer, Injection::Fail).err(),
        Some(Refused::Allocation)
    );
    assert_eq!(observer.attempts.get(), 1);
    observer.reconciled();
}
