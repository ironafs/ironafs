// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! A sorted vector map and a buffer share the ceiling during replacement.
//! A fixed prefix forces rare refusal paths before each generated script.

use std::cell::Cell;

use ironafs_budget::Account;
use ironafs_test_support::{Property, Source};

use super::allocation::{Attempt, BUSY, Injection, Observer, Refused, Row, Storage, replace};

const SEED: u64 = 0x0006_33a2;
pub(super) const CEILING: usize = 128;
const KEYS: usize = 16;

#[derive(Debug)]
enum Action {
    Buffer(usize, Injection),
    Put(u8, u8, Injection),
    Remove(u8),
    Compact(Injection),
    FreeBuffer,
}

fn script(source: &mut Source) -> Vec<Action> {
    source.mark_label("buffer and map script");
    (0..source.usize_in(1..=64))
        .map(|_| {
            let injection = match source.usize_in(0..=5) {
                0 => Injection::Fail,
                1 => Injection::Excess(source.usize_in(1..=8)),
                _ => Injection::Exact,
            };
            let key = u8::try_from(source.usize_in(0..=KEYS - 1)).unwrap();
            match source.usize_in(0..=5) {
                0 | 1 => Action::Buffer(source.usize_in(1..=48), injection),
                2 => Action::Put(key, source.u8(), injection),
                3 => Action::Remove(key),
                4 => Action::Compact(injection),
                _ => Action::FreeBuffer,
            }
        })
        .collect()
}

fn put<'a>(
    map: &mut Option<Storage<'a>>,
    observer: &'a Observer<'a>,
    row: Row,
    injection: Injection,
) -> Result<(), Refused> {
    let rows = map.as_ref().map_or(&[][..], Storage::rows);
    let index = match rows.binary_search_by_key(&row[0], |entry| entry[0]) {
        Ok(index) => {
            map.as_mut().unwrap().rows_mut()[index] = row;
            return Ok(());
        }
        Err(index) => index,
    };
    let capacity = map.as_ref().map_or(0, Storage::capacity);
    if rows.len() == capacity {
        replace(map, observer, (capacity * 2).clamp(1, KEYS), injection)?;
    }
    map.as_mut().unwrap().insert(index, row);
    Ok(())
}

#[track_caller]
fn forced_transitions<'a>(
    observer: &'a Observer<'a>,
    buffer: &mut Option<Storage<'a>>,
    map: &mut Option<Storage<'a>>,
) {
    replace(buffer, observer, 12, Injection::Excess(4)).unwrap();
    buffer.as_mut().unwrap().extend(&[[0, 42]]);
    assert!(matches!(
        observer.last.get(),
        Some(Attempt::Returned {
            requested: 24,
            capacity: 32..,
            excess_injected: 8
        })
    ));
    observer.reconciled();
    put(map, observer, [1, 7], Injection::Exact).unwrap();
    observer.reconciled();

    let before = observer.held.get();
    let attempts = observer.attempts.get();
    assert_eq!(replace(buffer, observer, 63, Injection::Exact), Err(BUSY));
    assert_eq!(
        observer.attempts.get(),
        attempts,
        "allocation after initial refusal"
    );
    observer.reconciled();

    assert_eq!(
        replace(buffer, observer, 20, Injection::Fail),
        Err(Refused::Allocation),
    );
    assert_eq!(observer.last.get(), Some(Attempt::Failed { requested: 40 }));
    assert_eq!(observer.held.get(), before);
    observer.reconciled();

    assert_eq!(
        replace(buffer, observer, 40, Injection::Excess(32)),
        Err(BUSY)
    );
    assert!(matches!(
        observer.last.get(),
        Some(Attempt::Returned {
            requested: 80,
            capacity: 144..,
            excess_injected: 64
        })
    ));
    assert_eq!(observer.held.get(), before);
    assert_eq!(buffer.as_ref().unwrap().rows(), &[[0, 42]]);
    observer.reconciled();

    assert_eq!(
        put(map, observer, [0, 6], Injection::Fail),
        Err(Refused::Allocation)
    );
    assert_eq!(map.as_ref().unwrap().rows(), &[[1, 7]]);
    put(map, observer, [0, 6], Injection::Exact).unwrap();
    assert_eq!(map.as_ref().unwrap().rows(), &[[0, 6], [1, 7]]);
    observer.reconciled();

    replace(buffer, observer, 20, Injection::Exact).unwrap();
    assert_eq!(buffer.as_ref().unwrap().rows(), &[[0, 42]]);
    observer.reconciled();
}

#[track_caller]
fn exercise(actions: &[Action], resident_rows: usize, on_admitted: &dyn Fn(usize)) -> usize {
    let account = Account::new(CEILING + resident_rows * size_of::<Row>());
    let observer = Observer::new(&account, on_admitted);
    let resident = (resident_rows != 0).then(|| {
        let mut storage = Storage::allocate(&observer, resident_rows, Injection::Exact).unwrap();
        storage.fill_to_capacity([1, 1]);
        std::hint::black_box(storage.rows());
        storage
    });
    let (mut buffer, mut map) = (None, None);
    forced_transitions(&observer, &mut buffer, &mut map);
    let mut expected = [None; KEYS];
    expected[0] = Some(6);
    expected[1] = Some(7);

    for action in actions {
        let before = observer.held.get();
        let result = match *action {
            Action::Buffer(slots, injection) => {
                let result = replace(&mut buffer, &observer, slots, injection);
                if let (Ok(()), Some(buffer)) = (result, &mut buffer)
                    && buffer.rows().is_empty()
                {
                    buffer.extend(&[[0, 42]]);
                }
                result
            }
            Action::Put(key, value, injection) => {
                let result = put(&mut map, &observer, [key, value], injection);
                if result.is_ok() {
                    expected[usize::from(key)] = Some(value);
                }
                result
            }
            Action::Remove(key) => {
                if let Some(map) = &mut map
                    && let Ok(index) = map.rows().binary_search_by_key(&key, |row| row[0])
                {
                    map.remove(index);
                }
                expected[usize::from(key)] = None;
                Ok(())
            }
            Action::Compact(injection) => {
                let slots = map.as_ref().map_or(0, |map| map.rows().len());
                if slots == 0 {
                    // The empty map can release its whole allocation.
                    map = None;
                    Ok(())
                } else {
                    replace(&mut map, &observer, slots, injection)
                }
            }
            Action::FreeBuffer => {
                buffer = None;
                Ok(())
            }
        };
        if matches!(result, Err(Refused::Allocation | BUSY)) {
            assert_eq!(
                observer.held.get(),
                before,
                "refusal changed retained capacity"
            );
        } else {
            assert_eq!(result, Ok(()));
        }
        observer.reconciled();
        let mut rows = map.iter().flat_map(Storage::rows);
        for (key, value) in (0u8..).zip(expected) {
            if let Some(value) = value {
                assert_eq!(rows.next(), Some(&[key, value]));
            }
        }
        assert_eq!(rows.next(), None);
        if let Some(buffer) = &buffer {
            assert_eq!(buffer.rows(), &[[0, 42]]);
        }
    }
    drop((buffer, map, resident));
    observer.reconciled();
    assert_eq!(account.reserved(), 0);
    assert_eq!(account.faults(), 0);
    observer.peak_unreconciled.get()
}

pub(super) fn run(resident_rows: usize, on_admitted: &dyn Fn(usize)) -> usize {
    let peak_unreconciled = Cell::new(0);
    Property::new("process byte account buffer and map")
        .seed(SEED)
        .require_label("buffer and map script", 1)
        .check(script, |actions| {
            let peak = exercise(actions, resident_rows, on_admitted);
            peak_unreconciled.set(peak_unreconciled.get().max(peak));
        });
    peak_unreconciled.get()
}

#[test]
fn seeded_buffer_and_map_keep_usable_capacity_charged() {
    assert!(run(0, &|_| {}) > CEILING);
}
