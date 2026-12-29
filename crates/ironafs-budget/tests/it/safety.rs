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
    Suspect,
}

const START: [Row; 6] = [[1, 0], [1, 0], [0, 0], [1, 0], [1, 0], [0, 0]];
const CONTROL_START: [Row; 4] = [[0, 0]; 4];

#[derive(Clone, Copy)]
enum Control {
    AuditQueue,
    AuditGap,
    Epoch,
    Terminal,
}

struct Owner<'a> {
    state: Storage<'a>,
    control: Storage<'a>,
}

impl<'a> Owner<'a> {
    fn start(
        observer: &'a Observer<'a>,
        state_injection: Injection,
        control_injection: Injection,
    ) -> Result<Self, Refused> {
        let mut state = Storage::allocate(observer, START.len(), state_injection)?;
        state.extend(&START);
        let mut control = Storage::allocate(observer, CONTROL_START.len(), control_injection)?;
        control.extend(&CONTROL_START);
        Ok(Self { state, control })
    }

    fn control(&self, slot: Control) -> Row {
        self.control.rows()[slot as usize]
    }

    fn control_mut(&mut self, slot: Control) -> &mut Row {
        &mut self.control.rows_mut()[slot as usize]
    }

    fn audit(&mut self) {
        if self.control(Control::AuditQueue)[0] == 0 {
            self.control_mut(Control::AuditQueue)[0] = 1;
        } else {
            self.control_mut(Control::AuditGap)[0] += 1;
        }
    }

    fn advance_epoch(&mut self) {
        self.control_mut(Control::Epoch)[0] += 1;
    }

    fn record_fallback_suspicion(&mut self, server: Option<usize>) {
        let suspect = &mut self.state.rows_mut()[State::Suspect as usize];
        if let Some(server) = server {
            suspect[server] = 1;
        } else {
            suspect.fill(1);
        }
    }

    fn suspects(&self) -> Row {
        self.state(State::Suspect)
    }

    fn send_ack(&mut self) {
        self.control_mut(Control::Terminal)[0] = 1;
    }

    fn send_refusal(&mut self) {
        self.control_mut(Control::Terminal)[1] = 1;
    }

    fn state(&self, state: State) -> Row {
        self.state.rows()[state as usize]
    }

    fn forget(&mut self) {
        self.state.rows_mut()[State::Node as usize] = [0, 0];
    }

    fn close(&mut self) {
        self.state.rows_mut()[State::Handle as usize] = [0, 0];
    }

    fn record_break(&mut self) {
        self.state.rows_mut()[State::Break as usize][0] = 1;
        self.acknowledge_break();
    }

    fn acknowledge_break(&mut self) {
        let state = &mut self.state.rows_mut()[State::Break as usize];
        assert_eq!(
            state[0], 1,
            "break acknowledged before suspicion was recorded"
        );
        state[1] = 1;
    }

    fn cancel(&mut self) {
        self.state.rows_mut()[State::Request as usize] = [0, 0];
    }

    fn shutdown(&mut self) {
        self.forget();
        self.close();
        self.cancel();
        self.state.rows_mut()[State::Service as usize] = [0, 0];
    }
}

#[track_caller]
fn at_ceiling(action: impl FnOnce(&mut Owner<'_>)) {
    let account =
        Account::new(size_of_val(&START) + size_of_val(&CONTROL_START) + 5 * size_of::<Row>());
    let observer = Observer::new(&account, &|_| {});
    let mut owner = Owner::start(&observer, Injection::Exact, Injection::Exact).unwrap();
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
    let account = Account::new(size_of_val(&START) - 1);
    let observer = Observer::new(&account, &|_| {});
    assert_eq!(
        Owner::start(&observer, Injection::Exact, Injection::Exact).err(),
        Some(BUSY)
    );
    assert_eq!(observer.attempts.get(), 0);
    observer.reconciled();

    let account = Account::new(size_of_val(&START));
    let observer = Observer::new(&account, &|_| {});
    assert_eq!(
        Owner::start(&observer, Injection::Fail, Injection::Exact).err(),
        Some(Refused::Allocation)
    );
    assert_eq!(observer.attempts.get(), 1);
    observer.reconciled();
}

#[test]
fn full_audit_queue_records_gap_at_ceiling() {
    at_ceiling(|owner| {
        owner.audit();
        assert_eq!(owner.control(Control::AuditQueue), [1, 0]);
        assert_eq!(owner.control(Control::AuditGap), [0, 0]);
        owner.audit();
        owner.audit();
        assert_eq!(owner.control(Control::AuditGap), [2, 0]);
    });
}

#[test]
fn epoch_advances_at_ceiling() {
    at_ceiling(|owner| {
        owner.advance_epoch();
        assert_eq!(owner.control(Control::Epoch), [1, 0]);
    });
}

#[test]
fn unstaged_break_marks_suspicion_in_place_at_ceiling() {
    at_ceiling(|owner| {
        owner.record_fallback_suspicion(Some(1));
        assert_eq!(owner.suspects(), [0, 1]);
        owner.record_fallback_suspicion(None);
        assert_eq!(owner.suspects(), [1, 1]);
    });
}

#[test]
fn transport_ack_uses_startup_room_at_ceiling() {
    at_ceiling(|owner| {
        owner.send_ack();
        assert_eq!(owner.control(Control::Terminal), [1, 0]);
    });
}

#[test]
fn refusal_uses_startup_room_at_ceiling() {
    at_ceiling(|owner| {
        owner.send_refusal();
        assert_eq!(owner.control(Control::Terminal), [0, 1]);
    });
}

#[test]
fn second_workspace_failure_returns_the_first_workspace_charge() {
    let startup_bytes = size_of_val(&START) + size_of_val(&CONTROL_START);
    let account = Account::new(startup_bytes - 1);
    let observer = Observer::new(&account, &|_| {});
    assert_eq!(
        Owner::start(&observer, Injection::Exact, Injection::Exact).err(),
        Some(BUSY),
    );
    assert_eq!(observer.attempts.get(), 1);
    assert_eq!(account.reserved(), 0);
    observer.reconciled();

    let account = Account::new(startup_bytes);
    let observer = Observer::new(&account, &|_| {});
    assert_eq!(
        Owner::start(&observer, Injection::Exact, Injection::Fail).err(),
        Some(Refused::Allocation),
    );
    assert_eq!(observer.attempts.get(), 2);
    assert_eq!(account.reserved(), 0);
    observer.reconciled();
}
