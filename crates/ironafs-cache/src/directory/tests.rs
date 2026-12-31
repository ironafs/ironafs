// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The trial's cache decisions with synthetic, checked evidence.

use super::*;
use crate::proof::tests::{evidence, key, seconds};
use ironafs_test_support::Source;
use ironafs_vfs::{BindingId, ContextId};

const HANDLE: HandleId = HandleId(1);
const WORDS: [u32; LOCATION_WORDS] = [7; LOCATION_WORDS];
const INDEX: [IndexRecord; 1] = [IndexRecord {
    offset: 0,
    length: 1,
    vnode: Vnode(1),
    uniquifier: Uniquifier(1),
}];

fn status(key: CacheKey, version: u64) -> DirectoryStatus {
    DirectoryStatus {
        key,
        incarnation: 1,
        kind: ObjectKind::Directory,
        extent: 2,
        version: DataVersion(version),
    }
}

fn proof(key: CacheKey, image: bool) -> RetainedProof {
    let mut input = evidence();
    input.data = image.then_some(input.status);
    RetainedProof::new(key, Operation::ReadDirectory, input, seconds(4)).unwrap()
}

fn live(key: CacheKey) -> LiveProofs {
    LiveProofs {
        key,
        open: proof(key, false).fence(),
        image: proof(key, true).fence(),
        now: seconds(4),
        open_right: true,
    }
}

fn store(account: &Account) -> DirectoryStore<'_> {
    let mut store = DirectoryStore::new(account, TRIAL_BYTES).unwrap();
    assert_eq!(
        store.observe_location(Some(&WORDS), true, false),
        LocationUse::Kept
    );
    store
}

fn observe(
    store: &mut DirectoryStore<'_>,
    status: DirectoryStatus,
    phase: StatusPhase,
    decision: Decision,
    wide: bool,
) -> ObservationUse {
    store.observe_status(status, phase, decision, wide)
}

fn stage(store: &mut DirectoryStore<'_>, status: DirectoryStatus, byte: u8) -> ObservationUse {
    store.fresh_bytes()[..2].fill(byte);
    store.fetched_for_start(&FillReply {
        status,
        decision: Decision::Granted,
        wide: false,
        length: 2,
        index: &INDEX,
        proof: proof(status.key, true),
        live: live(status.key),
    })
}

#[track_caller]
fn install(store: &mut DirectoryStore<'_>, handle: HandleId, status: DirectoryStatus, byte: u8) {
    assert!(store.admit_open(handle, status, proof(status.key, false), &live(status.key)));
    assert!(store.begin_fill(handle, &live(status.key)));
    assert_eq!(stage(store, status, byte), ObservationUse::Proceed);
    assert!(store.check_start(&live(status.key)));
    assert!(store.settle_start(true));
}

#[test]
fn accepted_start_fixes_directory_even_after_last_record_leaves() {
    let account = Account::new(TRIAL_BYTES);
    let mut store = store(&account);
    let first = status(key(), 1);
    let mut second = first;
    second.key.file.vnode = Vnode(11);

    assert!(store.admit_open(HANDLE, first, proof(first.key, false), &live(first.key)));
    assert!(store.begin_fill(HANDLE, &live(first.key)));
    assert_eq!(stage(&mut store, first, 1), ObservationUse::Proceed);
    assert!(!store.settle_start(false));
    assert_eq!(store.chosen(), None);
    assert!(store.admit_open(
        HandleId(2),
        second,
        proof(second.key, false),
        &live(second.key)
    ));
    store.release(HANDLE);
    install(&mut store, HANDLE, first, 1);
    assert_eq!(store.chosen(), Some(first.key.file));
    assert!(!store.begin_fill(HandleId(2), &live(second.key)));
    store.release(HANDLE);
    store.reclaim_expired(seconds(31));
    assert!(!store.has_location());
    assert_eq!(
        store.observe_location(Some(&WORDS), true, false),
        LocationUse::Kept
    );
    assert!(!store.admit_open(HANDLE, second, proof(second.key, false), &live(second.key)));
}

#[test]
fn local_page_needs_both_live_proofs_and_equal_fetch_does_not_renew() {
    let account = Account::new(TRIAL_BYTES);
    let mut store = store(&account);
    let status = status(key(), 1);
    install(&mut store, HANDLE, status, 1);
    let current = live(status.key);
    let image = store.local_page(HANDLE, &current).unwrap();
    assert_eq!(image.bytes(), &[1, 1]);
    assert_eq!(image.index(), &INDEX);
    let mut changed = current;
    changed.open.fence.count += 1;
    assert!(store.local_page(HANDLE, &changed).is_none());
    changed = current;
    changed.image.fence.period += 1;
    assert!(store.local_page(HANDLE, &changed).is_none());
    changed = current;
    changed.open_right = false;
    assert!(store.local_page(HANDLE, &changed).is_none());
    changed = current;
    changed.now = seconds(31);
    assert!(store.local_page(HANDLE, &changed).is_none());
    store.fresh_bytes()[..2].fill(1);
    assert_eq!(
        store.fetched_for_page(HANDLE, status, Decision::Granted, false, 2),
        ObservationUse::Proceed
    );
    assert!(store.local_page(HANDLE, &changed).is_none());
    assert_eq!(
        observe(
            &mut store,
            status,
            StatusPhase::Planning(Some(HANDLE)),
            Decision::Granted,
            false
        ),
        ObservationUse::Proceed
    );
}

#[test]
fn listing_access_follows_retirement_and_precedes_file_staleness() {
    let account = Account::new(TRIAL_BYTES);
    let mut store = store(&account);
    let first = status(key(), 10);
    install(&mut store, HANDLE, first, 1);
    let continuation = StatusPhase::Planning(Some(HANDLE));
    let upper = status(key(), 11);
    assert_eq!(
        observe(&mut store, first, continuation, Decision::Denied, false),
        ObservationUse::Reject(VfsError::Access)
    );
    assert!(store.local_page(HANDLE, &live(key())).is_none());
    assert_eq!(
        observe(&mut store, first, continuation, Decision::Undecided, false),
        ObservationUse::Proceed
    );
    assert_eq!(
        store.fetched_for_page(HANDLE, first, Decision::Undecided, false, 2),
        ObservationUse::Reject(VfsError::Access)
    );
    assert_eq!(
        observe(&mut store, upper, continuation, Decision::Denied, false),
        ObservationUse::Reject(VfsError::Access)
    );
    assert_eq!(
        observe(&mut store, first, continuation, Decision::Granted, false),
        ObservationUse::Reject(VfsError::Stale)
    );
    let lower = status(key(), 9);
    assert_eq!(
        observe(
            &mut store,
            lower,
            StatusPhase::Planning(None),
            Decision::Denied,
            true
        ),
        ObservationUse::Retire
    );
    assert!(!store.has_location());
}

#[test]
fn lower_version_without_wide_suspicion_drops_images_and_pins() {
    let account = Account::new(TRIAL_BYTES);
    let mut store = store(&account);
    let first = status(key(), 10);
    install(&mut store, HANDLE, first, 1);
    let lower = status(key(), 9);
    assert_eq!(
        observe(
            &mut store,
            lower,
            StatusPhase::Planning(None),
            Decision::Denied,
            false
        ),
        ObservationUse::Reject(VfsError::Access)
    );
    assert_eq!(
        store.fetched_for_page(HANDLE, first, Decision::Granted, false, 2),
        ObservationUse::Reject(VfsError::Stale)
    );
    assert_eq!(
        observe(
            &mut store,
            lower,
            StatusPhase::Planning(None),
            Decision::Granted,
            true
        ),
        ObservationUse::Proceed
    );
}

#[test]
fn checked_fetch_compares_expired_defeated_and_staged_images() {
    let account = Account::new(TRIAL_BYTES);
    let first = status(key(), 1);
    for staged in [false, true] {
        let mut store = store(&account);
        if staged {
            assert!(store.admit_open(HANDLE, first, proof(first.key, false), &live(first.key)));
            assert!(store.begin_fill(HANDLE, &live(first.key)));
            assert_eq!(stage(&mut store, first, 1), ObservationUse::Proceed);
        } else {
            install(&mut store, HANDLE, first, 1);
            store.release(HANDLE);
        }
        assert_eq!(
            observe(
                &mut store,
                first,
                StatusPhase::Planning(None),
                Decision::Denied,
                false
            ),
            ObservationUse::Reject(VfsError::Access)
        );
        store.fresh_bytes()[..2].fill(2);
        assert_eq!(
            store.fetched(first, Operation::Lookup, Decision::Granted, false, 2),
            ObservationUse::Retire
        );
        assert!(!store.has_location());
    }
}

#[test]
fn fill_cannot_install_if_comparison_image_was_reclaimed() {
    let account = Account::new(TRIAL_BYTES);
    let mut store = store(&account);
    let first = status(key(), 1);
    install(&mut store, HANDLE, first, 1);
    store.release(HANDLE);
    assert!(store.admit_open(HANDLE, first, proof(first.key, false), &live(first.key)));
    assert!(store.begin_fill(HANDLE, &live(first.key)));
    store.reclaim_expired(seconds(31));
    assert_eq!(stage(&mut store, first, 1), ObservationUse::FreshOnly);
    assert!(!store.check_start(&live(first.key)));
}

#[test]
fn newest_pins_survive_pressure_and_fresh_room_is_funded_first() {
    let limited = Account::new(MAX_IMAGE_BYTES - 1);
    assert_eq!(
        DirectoryStore::new(&limited, TRIAL_BYTES).unwrap_err(),
        VfsError::Busy
    );
    assert_eq!(limited.reserved(), 0);
    let account = Account::new(TRIAL_BYTES);
    let mut store = store(&account);
    let first = status(key(), 1);
    install(&mut store, HANDLE, first, 1);
    let later = status(key(), 2);
    install(&mut store, HandleId(2), later, 2);
    assert!(store.admit_open(
        HandleId(3),
        later,
        proof(later.key, false),
        &live(later.key)
    ));
    assert!(!store.begin_fill(HandleId(3), &live(later.key)));
    for id in [3, 4] {
        let handle = HandleId(id);
        if id == 4 {
            assert!(store.admit_open(handle, later, proof(later.key, false), &live(later.key)));
        }
        assert!(store.begin_reuse(handle, &live(later.key)));
        assert!(store.check_start(&live(later.key)));
        assert!(store.settle_start(true));
    }
    assert!(store.admit_open(
        HandleId(5),
        later,
        proof(later.key, false),
        &live(later.key)
    ));
    assert!(!store.begin_reuse(HandleId(5), &live(later.key)));
    assert!(!store.begin_fill(HandleId(5), &live(later.key)));
    assert_eq!(
        store
            .local_page(HandleId(4), &live(later.key))
            .unwrap()
            .bytes(),
        &[2, 2]
    );
    assert!(store.pin(HANDLE).is_some());
    store.fresh_bytes()[..2].fill(9);
    assert_eq!(
        store.fetched_for_page(HANDLE, first, Decision::Granted, false, 2),
        ObservationUse::Retire
    );
}

#[test]
fn open_and_image_authority_stays_with_their_reader_and_binding() {
    let account = Account::new(TRIAL_BYTES);
    let mut store = store(&account);
    let first = status(key(), 1);
    install(&mut store, HANDLE, first, 1);
    for key in [
        CacheKey {
            context: ContextId(20),
            ..key()
        },
        CacheKey {
            binding: BindingId(20),
            ..key()
        },
    ] {
        store.release(HandleId(2));
        let other = status(key, 1);
        assert!(store.local_page(HANDLE, &live(key)).is_none());
        assert!(store.admit_open(HandleId(2), other, proof(key, false), &live(key)));
        assert!(!store.begin_reuse(HandleId(2), &live(key)));
        store.fresh_bytes()[..2].fill(2);
        assert_eq!(
            store.fetched(other, Operation::Lookup, Decision::Granted, false, 2),
            ObservationUse::Proceed
        );
    }
}

#[test]
fn seeded_store_matches_open_pin_and_charge_model() {
    let account = Account::new(TRIAL_BYTES);
    let mut store = store(&account);
    let base = account.reserved();
    let first = status(key(), 1);
    let mut source = Source::from_seed(934);
    let mut opens = [false; 6];
    let mut pins = [false; 6];
    let mut image = false;
    let mut aborted_fills = 0;
    for _ in 0..512 {
        let index = source.u32() as usize % opens.len();
        let handle = HandleId(index as u64);
        match source.u32() % 6 {
            0 => {
                if !image && !opens.iter().any(|&open| open) {
                    assert_eq!(
                        store.observe_location(Some(&WORDS), true, false),
                        LocationUse::Kept
                    );
                }
                assert_eq!(
                    store.admit_open(handle, first, proof(first.key, false), &live(first.key)),
                    !opens[index]
                );
                opens[index] = true;
            }
            1 => {
                store.release(handle);
                opens[index] = false;
                pins[index] = false;
            }
            2 | 3 => {
                let accepted = source.u32().is_multiple_of(2);
                let expected =
                    opens[index] && (pins[index] || pins.iter().filter(|&&pin| pin).count() < 4);
                if image {
                    assert_eq!(store.begin_reuse(handle, &live(first.key)), expected);
                } else {
                    assert_eq!(store.begin_fill(handle, &live(first.key)), expected);
                    if expected {
                        aborted_fills += usize::from(!accepted);
                        assert_eq!(stage(&mut store, first, 1), ObservationUse::Proceed);
                        assert_eq!(
                            account.reserved(),
                            base + MAX_IMAGE_BYTES + MAX_INDEX * size_of::<IndexRecord>()
                        );
                    }
                }
                if expected {
                    assert!(store.check_start(&live(first.key)));
                }
                assert_eq!(
                    store.settle_start(expected && accepted),
                    expected && accepted
                );
                if expected && accepted {
                    pins[index] = true;
                    image = true;
                }
            }
            4 => {
                store.end_snapshot(handle);
                pins[index] = false;
            }
            _ => {
                store.retire();
                store.end_request();
                opens.fill(false);
                pins.fill(false);
                image = false;
            }
        }
        for (index, pin) in pins.iter().enumerate() {
            assert_eq!(
                store
                    .local_page(HandleId(index as u64), &live(first.key))
                    .is_some(),
                *pin
            );
        }
        let image_charge = MAX_IMAGE_BYTES + MAX_INDEX * size_of::<IndexRecord>();
        assert_eq!(
            account.reserved(),
            base + if image { image_charge } else { 0 }
        );
        assert_eq!(account.faults(), 0);
    }
    assert!(aborted_fills > 0);
    drop(store);
    assert_eq!(account.reserved(), 0);
}

#[test]
fn image_allocation_refusal_refunds_the_partial_fill() {
    let base = MAX_IMAGE_BYTES + size_of::<DirectoryStore<'_>>();
    let account = Account::new(base + IMAGE_BYTES - 1);
    let mut store = store(&account);
    let first = status(key(), 1);
    assert!(store.admit_open(HANDLE, first, proof(first.key, false), &live(first.key)));
    assert!(store.begin_fill(HANDLE, &live(first.key)));
    assert_eq!(stage(&mut store, first, 1), ObservationUse::FreshOnly);
    assert_eq!(account.reserved(), base);
    assert_eq!(account.faults(), 0);
    assert_eq!(&store.fresh_bytes()[..2], &[1, 1]);
}

#[test]
fn a_held_capacity_charge_outlives_its_elements() {
    use core::cell::Cell;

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

#[test]
fn retention_refuses_the_ninth_eligible_open() {
    let account = Account::new(TRIAL_BYTES);
    let mut store = store(&account);
    let first = status(key(), 1);
    for id in 0..8 {
        assert!(store.admit_open(
            HandleId(id),
            first,
            proof(first.key, false),
            &live(first.key)
        ));
    }
    assert!(!store.admit_open(
        HandleId(8),
        first,
        proof(first.key, false),
        &live(first.key)
    ));
    store.release(HandleId(0));
    assert!(store.admit_open(
        HandleId(8),
        first,
        proof(first.key, false),
        &live(first.key)
    ));
}

#[test]
fn chosen_directory_includes_cell_protocol_and_configuration() {
    let account = Account::new(TRIAL_BYTES);
    let mut store = store(&account);
    let first = status(key(), 1);
    install(&mut store, HANDLE, first, 1);
    for other in [
        CacheKey { cell: 99, ..key() },
        CacheKey {
            protocol: 99,
            ..key()
        },
        CacheKey {
            configuration: [99; 16],
            ..key()
        },
    ] {
        assert!(!store.admit_open(
            HandleId(2),
            status(other, 1),
            proof(other, false),
            &live(other)
        ));
    }
}

#[test]
fn location_difference_retires_all_open_proofs_and_pins() {
    let account = Account::new(TRIAL_BYTES);
    let mut store = store(&account);
    let base = account.reserved();
    let first = status(key(), 1);
    install(&mut store, HANDLE, first, 1);
    let second = HandleId(2);
    assert!(store.admit_open(second, first, proof(first.key, false), &live(first.key)));
    assert!(store.begin_reuse(second, &live(first.key)));
    assert!(store.check_start(&live(first.key)));
    assert!(store.settle_start(true));
    assert_eq!(
        store.observe_location(Some(&[0; LOCATION_WORDS]), false, false),
        LocationUse::Retire
    );
    assert_eq!(account.reserved(), base);
    for handle in [HANDLE, second] {
        assert!(store.pin(handle).is_none());
        assert!(!store.begin_fill(handle, &live(first.key)));
    }
    assert_eq!(
        store.observe_location(Some(&WORDS), true, false),
        LocationUse::Fresh
    );
    store.end_request();
    assert_eq!(
        store.observe_location(Some(&WORDS), true, false),
        LocationUse::Kept
    );
}

#[test]
fn failed_claim_and_unaccepted_replacement_preserve_the_old_pin() {
    let account = Account::new(TRIAL_BYTES);
    let mut store = store(&account);
    let first = status(key(), 1);
    install(&mut store, HANDLE, first, 1);
    let original = store.pin(HANDLE).unwrap().slot;
    assert!(store.begin_reuse(HANDLE, &live(key())));
    let mut changed = live(key());
    changed.image.fence.period += 1;
    assert!(!store.check_start(&changed));
    assert!(!store.settle_start(true));
    assert_eq!(store.pin(HANDLE).unwrap().slot, original);
    assert!(store.local_page(HANDLE, &live(key())).is_some());
}

#[test]
fn same_version_changed_extent_needs_bytes_before_retirement() {
    let account = Account::new(TRIAL_BYTES);
    let mut store = store(&account);
    let first = status(key(), 1);
    install(&mut store, HANDLE, first, 1);
    let different = DirectoryStatus { extent: 3, ..first };
    assert_eq!(
        observe(
            &mut store,
            different,
            StatusPhase::Planning(None),
            Decision::Granted,
            false
        ),
        ObservationUse::Proceed
    );
    assert!(store.pin(HANDLE).is_some());
    store.fresh_bytes()[..3].fill(1);
    assert_eq!(
        store.fetched(different, Operation::Lookup, Decision::Granted, false, 3),
        ObservationUse::Retire
    );
}

#[test]
fn newest_eligible_image_is_used_and_a_small_share_leaves_fresh_work() {
    let account = Account::new(TRIAL_BYTES);
    let mut store = store(&account);
    let first = status(key(), 1);
    install(&mut store, HANDLE, first, 1);
    install(&mut store, HandleId(2), first, 1);
    let newest = store.pin(HandleId(2)).unwrap().slot;
    assert_ne!(store.pin(HANDLE).unwrap().slot, newest);
    assert!(store.begin_reuse(HANDLE, &live(key())));
    assert!(store.check_start(&live(key())));
    assert!(store.settle_start(true));
    assert_eq!(store.pin(HANDLE).unwrap().slot, newest);
    drop(store);

    let mut store =
        DirectoryStore::new(&account, MAX_IMAGE_BYTES + size_of::<DirectoryStore<'_>>()).unwrap();
    assert_eq!(
        store.observe_location(Some(&WORDS), true, false),
        LocationUse::Kept
    );
    assert!(store.admit_open(HANDLE, first, proof(first.key, false), &live(key())));
    assert!(!store.begin_fill(HANDLE, &live(key())));
    assert_eq!(store.fresh_bytes().len(), MAX_IMAGE_BYTES);
}
