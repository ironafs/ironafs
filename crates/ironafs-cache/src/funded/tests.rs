// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The exact-capacity rule for mount cache storage.

use super::*;

#[test]
fn refuses_excess_even_with_room_to_charge_it() {
    let account = Account::new(64);
    let (storage, charge) = account.fixed_vec::<u64>(2).unwrap();
    assert_eq!(account.reserved(), 16);
    assert_eq!(
        Funded::exact(storage, charge, 1).unwrap_err(),
        ReserveError::Busy
    );
    assert_eq!(account.reserved(), 0);
    assert_eq!(account.faults(), 0);
}

#[test]
fn a_held_capacity_charge_outlives_its_elements() {
    use core::{cell::Cell, mem::size_of};

    struct Observer<'a> {
        account: &'a Account,
        at_drop: &'a Cell<usize>,
    }

    impl Drop for Observer<'_> {
        fn drop(&mut self) {
            self.at_drop.set(self.account.reserved());
        }
    }

    let account = Account::new(128);
    let at_drop = Cell::new(0);
    let mut funded = Funded::new(&account, 1).unwrap();
    funded.storage.push(Observer {
        account: &account,
        at_drop: &at_drop,
    });
    drop(funded);
    assert_eq!(at_drop.get(), size_of::<Observer<'_>>());
    assert_eq!(account.reserved(), 0);
}
