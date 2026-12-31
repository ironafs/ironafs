// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The trial's cache decisions with synthetic, checked evidence.

use super::*;
use crate::proof::tests::{CAP, current_fence, evidence, key, seconds, with_data};
use core::time::Duration;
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
    proof_at(&live(key), image, CAP)
}

fn proof_at(live: &LiveProofs, image: bool, cap: Duration) -> RetainedProof {
    let mut input = evidence();
    if image {
        input = with_data(input);
    }
    for observation in [
        Some(&mut input.entry),
        Some(&mut input.address),
        Some(&mut input.status.observation),
        input.data.as_mut().map(|data| &mut data.observation),
    ]
    .into_iter()
    .flatten()
    {
        observation.fence = live.current.fence;
    }
    RetainedProof::new(live.key, Operation::ReadDirectory, input, cap, live.now).unwrap()
}

fn live(key: CacheKey) -> LiveProofs {
    LiveProofs {
        key,
        current: current_fence(),
        now: seconds(4),
        open_right: true,
    }
}

fn fence(advanced: bool) -> Fence {
    let mut fence = current_fence().fence;
    fence.count += u64::from(advanced);
    fence
}

fn store_in(
    account: &Account,
    ceiling: usize,
    key: CacheKey,
) -> Result<DirectoryStore<'_>, VfsError> {
    DirectoryStore::new(account, ceiling, key.context, key.binding)
}

fn store(account: &Account) -> DirectoryStore<'_> {
    let mut store = store_in(account, TRIAL_BYTES, key()).unwrap();
    assert_eq!(
        store.observe_location(Some(&WORDS), true, false),
        LocationUse::Kept
    );
    store
}

fn observe(
    store: &mut DirectoryStore<'_>,
    status: DirectoryStatus,
    handle: Option<HandleId>,
    decision: Decision,
    advanced: bool,
) -> ObservationUse {
    store.observe_status(status, handle, decision, fence(advanced))
}

fn stage(store: &mut DirectoryStore<'_>, status: DirectoryStatus, byte: u8) -> ObservationUse {
    stage_at(store, status, byte, &live(status.key), CAP)
}

fn stage_at(
    store: &mut DirectoryStore<'_>,
    status: DirectoryStatus,
    byte: u8,
    live: &LiveProofs,
    cap: Duration,
) -> ObservationUse {
    store.fresh_bytes()[..2].fill(byte);
    store.fetched_for_start(&FillReply {
        status,
        decision: Decision::Granted,
        length: 2,
        index: &INDEX,
        proof: proof_at(live, true, cap),
        live: *live,
    })
}

#[track_caller]
fn install(store: &mut DirectoryStore<'_>, handle: HandleId, status: DirectoryStatus, byte: u8) {
    install_at(store, handle, status, byte, &live(status.key));
}

#[track_caller]
fn install_at(
    store: &mut DirectoryStore<'_>,
    handle: HandleId,
    status: DirectoryStatus,
    byte: u8,
    live: &LiveProofs,
) {
    assert!(store.admit_open(handle, status, proof_at(live, false, CAP), live));
    assert!(store.begin_fill(handle, live));
    assert_eq!(
        stage_at(store, status, byte, live, CAP),
        ObservationUse::Proceed
    );
    assert!(store.check_start(live));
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
    changed.current.fence.count += 1;
    assert!(store.local_page(HANDLE, &changed).is_none());
    changed = current;
    changed.current.fence.period += 1;
    assert!(store.local_page(HANDLE, &changed).is_none());
    changed = current;
    changed.open_right = false;
    assert!(store.local_page(HANDLE, &changed).is_none());
    changed = current;
    changed.now = seconds(31);
    assert!(store.local_page(HANDLE, &changed).is_none());
    store.fresh_bytes()[..2].fill(1);
    assert_eq!(
        store.fetched_for_page(HANDLE, status, Decision::Granted, fence(false), 2),
        ObservationUse::Proceed
    );
    assert!(store.local_page(HANDLE, &changed).is_none());
    assert_eq!(
        observe(&mut store, status, Some(HANDLE), Decision::Granted, false),
        ObservationUse::Proceed
    );
}

#[test]
fn listing_access_follows_retirement_and_precedes_file_staleness() {
    let account = Account::new(TRIAL_BYTES);
    let mut store = store(&account);
    let first = status(key(), 10);
    install(&mut store, HANDLE, first, 1);
    let continuation = Some(HANDLE);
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
    store.fresh_bytes()[..2].fill(1);
    assert_eq!(
        store.fetched_for_page(HANDLE, first, Decision::Granted, fence(false), 2),
        ObservationUse::Proceed
    );
    assert!(store.local_page(HANDLE, &live(key())).is_none());
    assert_eq!(
        store.fetched_for_page(HANDLE, first, Decision::Undecided, fence(false), 2),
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
        observe(&mut store, lower, None, Decision::Denied, true),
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
        observe(&mut store, lower, None, Decision::Denied, false),
        ObservationUse::Reject(VfsError::Access)
    );
    assert_eq!(
        store.fetched_for_page(HANDLE, first, Decision::Granted, fence(false), 2),
        ObservationUse::Reject(VfsError::Stale)
    );
    assert_eq!(
        observe(&mut store, lower, None, Decision::Granted, true),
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
            observe(&mut store, first, None, Decision::Denied, false),
            ObservationUse::Reject(VfsError::Access)
        );
        store.fresh_bytes()[..2].fill(2);
        assert_eq!(
            store.fetched(first, Operation::Lookup, Decision::Granted, fence(false), 2),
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
        store_in(&limited, TRIAL_BYTES, key()).unwrap_err(),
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
        store.fetched_for_page(HANDLE, first, Decision::Granted, fence(false), 2),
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
        let other = status(key, 1);
        assert!(store.local_page(HANDLE, &live(key)).is_none());
        assert!(!store.admit_open(HandleId(2), other, proof(key, false), &live(key)));
        let other_account = Account::new(TRIAL_BYTES);
        let mut other_store = store_in(&other_account, TRIAL_BYTES, key).unwrap();
        assert_eq!(
            other_store.observe_location(Some(&WORDS), true, false),
            LocationUse::Kept
        );
        install(&mut other_store, HandleId(2), other, 2);
        assert_eq!(
            other_store
                .local_page(HandleId(2), &live(key))
                .unwrap()
                .bytes(),
            &[2, 2]
        );
        assert!(!store.begin_reuse(HandleId(2), &live(key)));
        store.fresh_bytes()[..2].fill(2);
        assert_eq!(
            store.fetched(other, Operation::Lookup, Decision::Granted, fence(false), 2),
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
    let account = Account::new(base + IMAGE_BYTES);
    let _other = account.reserve(1).unwrap();
    let mut store = store(&account);
    let first = status(key(), 1);
    assert!(store.admit_open(HANDLE, first, proof(first.key, false), &live(first.key)));
    assert!(store.begin_fill(HANDLE, &live(first.key)));
    assert_eq!(stage(&mut store, first, 1), ObservationUse::FreshOnly);
    assert_eq!(account.reserved(), base + 1);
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
    assert_eq!(
        store.observe_location(Some(&WORDS), true, true),
        LocationUse::Retire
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
    changed.current.fence.period += 1;
    assert!(!store.check_start(&changed));
    assert!(!store.settle_start(true));
    assert_eq!(store.pin(HANDLE).unwrap().slot, original);
    assert!(store.local_page(HANDLE, &live(key())).is_some());
}

#[test]
fn same_version_changed_extent_needs_bytes_before_retirement() {
    let account = Account::new(TRIAL_BYTES);
    let first = status(key(), 1);
    let different = DirectoryStatus { extent: 3, ..first };
    for planning in [Decision::Granted, Decision::Undecided] {
        for (data, expected) in [
            (Decision::Granted, ObservationUse::Retire),
            (Decision::Denied, ObservationUse::Reject(VfsError::Access)),
        ] {
            let mut store = store(&account);
            install(&mut store, HANDLE, first, 1);
            assert_eq!(
                store.observe_status(different, Some(HANDLE), planning, fence(false)),
                ObservationUse::Proceed
            );
            assert!(store.pin(HANDLE).is_some());
            assert!(store.local_page(HANDLE, &live(key())).is_none());
            store.fresh_bytes()[..3].fill(1);
            assert_eq!(
                store.fetched_for_page(HANDLE, different, data, fence(false), 3),
                expected
            );
        }
    }
}

#[test]
fn changed_extent_still_needs_a_grant_after_a_lower_status_drops_images() {
    let account = Account::new(TRIAL_BYTES);
    let mut store = store(&account);
    let first = status(key(), 5);
    install(&mut store, HANDLE, first, 1);
    install(&mut store, HandleId(2), status(key(), 10), 2);
    let changed = DirectoryStatus { extent: 3, ..first };
    assert_eq!(
        store.observe_status(changed, Some(HANDLE), Decision::Granted, fence(false)),
        ObservationUse::Proceed
    );
    assert!(store.pin(HANDLE).is_none());
    assert!(store.pin(HandleId(2)).is_none());
    assert_eq!(
        store.fetched_for_page(HANDLE, changed, Decision::Denied, fence(false), 3),
        ObservationUse::Reject(VfsError::Access)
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

    let mut store = store_in(
        &account,
        MAX_IMAGE_BYTES + size_of::<DirectoryStore<'_>>(),
        key(),
    )
    .unwrap();
    assert_eq!(
        store.observe_location(Some(&WORDS), true, false),
        LocationUse::Kept
    );
    assert!(!store.admit_open(HANDLE, first, proof(first.key, false), &live(key())));
    assert!(!store.begin_fill(HANDLE, &live(key())));
    assert_eq!(store.fresh_bytes().len(), MAX_IMAGE_BYTES);
}

#[test]
fn undecided_planning_defeats_and_ends_but_leaves_the_fetch_to_decide() {
    let account = Account::new(TRIAL_BYTES);
    let first = status(key(), 10);
    for version in [9, 11] {
        for (decision, error) in [
            (Decision::Denied, VfsError::Access),
            (Decision::Undecided, VfsError::Access),
            (Decision::Granted, VfsError::Stale),
        ] {
            let mut store = store(&account);
            install(&mut store, HANDLE, first, 1);
            let changed = status(key(), version);
            assert_eq!(
                observe(
                    &mut store,
                    changed,
                    Some(HANDLE),
                    Decision::Undecided,
                    false
                ),
                ObservationUse::Proceed
            );
            assert!(store.pin(HANDLE).is_none());
            assert!(store.local_page(HANDLE, &live(key())).is_none());
            assert!(!store.begin_fill(HANDLE, &live(key())));
            store.fresh_bytes()[..2].fill(1);
            assert_eq!(
                store.fetched_for_page(HANDLE, changed, decision, fence(false), 2),
                ObservationUse::Reject(error)
            );
        }
    }
}

#[test]
fn fill_compares_the_reserved_unpinned_slot_before_replacing_it() {
    let account = Account::new(TRIAL_BYTES);
    let mut store = store_in(
        &account,
        MAX_IMAGE_BYTES + size_of::<DirectoryStore<'_>>() + IMAGE_BYTES,
        key(),
    )
    .unwrap();
    store.observe_location(Some(&WORDS), true, false);
    let first = status(key(), 1);
    install(&mut store, HANDLE, first, 1);
    assert_eq!(
        observe(&mut store, first, None, Decision::Denied, false),
        ObservationUse::Reject(VfsError::Access)
    );
    store.release(HANDLE);
    assert!(store.admit_open(HANDLE, first, proof(first.key, false), &live(first.key)));
    assert!(store.begin_fill(HANDLE, &live(first.key)));
    assert_eq!(stage(&mut store, first, 2), ObservationUse::Retire);
}

#[test]
fn ungranted_fetch_defeats_proofs_without_retiring_on_different_bytes() {
    let account = Account::new(TRIAL_BYTES);
    let first = status(key(), 1);
    for decision in [Decision::Denied, Decision::Undecided] {
        let mut store = store(&account);
        install(&mut store, HANDLE, first, 1);
        store.fresh_bytes()[..2].fill(2);
        assert_eq!(
            store.fetched_for_page(HANDLE, first, decision, fence(false), 2),
            ObservationUse::Reject(VfsError::Access)
        );
        assert!(store.pin(HANDLE).is_some());
        assert!(store.local_page(HANDLE, &live(key())).is_none());
    }
}

#[test]
fn status_and_whole_fetch_ignore_images_from_another_incarnation() {
    let account = Account::new(TRIAL_BYTES);
    let mut store = store(&account);
    let first = status(key(), 10);
    install(&mut store, HANDLE, first, 1);
    let other = DirectoryStatus {
        incarnation: 2,
        ..first
    };
    assert_eq!(
        observe(
            &mut store,
            DirectoryStatus {
                version: DataVersion(9),
                ..other
            },
            None,
            Decision::Denied,
            true
        ),
        ObservationUse::Reject(VfsError::Access)
    );
    store.fresh_bytes()[..2].fill(2);
    assert_eq!(
        store.fetched(other, Operation::Lookup, Decision::Granted, fence(false), 2),
        ObservationUse::Proceed
    );
    assert!(store.local_page(HANDLE, &live(key())).is_some());
}

#[test]
fn fill_refuses_invalid_indexes_and_an_open_proof() {
    let account = Account::new(TRIAL_BYTES);
    let mut store = store(&account);
    let first = status(key(), 1);
    assert!(store.admit_open(HANDLE, first, proof(first.key, false), &live(first.key)));
    let base = account.reserved();
    let beyond = [IndexRecord {
        offset: 2,
        ..INDEX[0]
    }];
    let empty_name = [IndexRecord {
        length: 0,
        ..INDEX[0]
    }];
    let overflowing = [IndexRecord {
        offset: u32::MAX,
        ..INDEX[0]
    }];
    let too_many = alloc::vec![INDEX[0]; MAX_INDEX + 1];
    store.fresh_bytes()[..2].fill(1);
    for (index, image) in [
        (&beyond[..], true),
        (&empty_name[..], true),
        (&overflowing[..], true),
        (&too_many[..], true),
        (&INDEX[..], false),
    ] {
        assert!(store.begin_fill(HANDLE, &live(first.key)));
        assert_eq!(
            store.fetched_for_start(&FillReply {
                status: first,
                decision: Decision::Granted,
                length: 2,
                index,
                proof: proof(first.key, image),
                live: live(first.key),
            }),
            ObservationUse::FreshOnly,
            "{}, {:?}, {image}",
            index.len(),
            index.first()
        );
        assert!(!store.check_start(&live(first.key)));
        assert_eq!(account.reserved(), base);
    }
}

#[test]
fn lower_status_drops_the_location_when_it_drops_the_last_image() {
    let account = Account::new(TRIAL_BYTES);
    let mut store = store(&account);
    let first = status(key(), 10);
    install(&mut store, HANDLE, first, 1);
    store.release(HANDLE);
    assert!(store.has_location());
    assert_eq!(
        observe(&mut store, status(key(), 9), None, Decision::Granted, false),
        ObservationUse::FreshOnly
    );
    assert!(!store.has_location());
}

#[test]
fn share_refusal_precedes_the_fresh_buffer_reservation() {
    let account = Account::new(usize::MAX);
    let _charge = account.reserve(usize::MAX).unwrap();
    assert_eq!(
        store_in(&account, MAX_IMAGE_BYTES - 1, key()).unwrap_err(),
        VfsError::Busy
    );
}

#[test]
fn open_refuses_non_directory_and_extent_over_the_image_cap() {
    let account = Account::new(TRIAL_BYTES);
    let mut store = store(&account);
    let first = status(key(), 1);
    for invalid in [
        DirectoryStatus {
            kind: ObjectKind::File,
            ..first
        },
        DirectoryStatus {
            extent: MAX_IMAGE_BYTES as u64 + 1,
            ..first
        },
    ] {
        assert!(!store.admit_open(HANDLE, invalid, proof(first.key, false), &live(first.key)));
    }
    let fits = DirectoryStatus {
        extent: MAX_IMAGE_BYTES as u64,
        ..first
    };
    assert!(store.admit_open(HANDLE, fits, proof(first.key, false), &live(first.key)));
}

#[test]
fn changed_kind_in_a_whole_reply_defeats_proof_and_gives_stale() {
    let account = Account::new(TRIAL_BYTES);
    let first = status(key(), 1);
    for extent in [first.extent, first.extent + 1] {
        let mut store = store(&account);
        install(&mut store, HANDLE, first, 1);
        let pin = store.pin(HANDLE).unwrap();
        let changed = DirectoryStatus {
            kind: ObjectKind::File,
            extent,
            ..first
        };
        assert_eq!(
            store.fetched_for_page(HANDLE, changed, Decision::Granted, fence(false), 2),
            ObservationUse::Reject(VfsError::Stale),
            "reply extent {extent}"
        );
        assert!(store.image(pin.slot).unwrap().defeated);
        assert!(store.local_page(HANDLE, &live(first.key)).is_none());
    }
}

#[test]
fn lower_status_and_data_check_suspicion_on_each_image() {
    let account = Account::new(TRIAL_BYTES);
    for (older, newer, expected) in [
        (5, 10, ObservationUse::Reject(VfsError::Access)),
        (10, 5, ObservationUse::Retire),
    ] {
        for period in [false, true] {
            for data in [false, true] {
                let mut store = store(&account);
                install(&mut store, HANDLE, status(key(), 5), 1);
                install(&mut store, HandleId(2), status(key(), 10), 1);
                let mut current = live(key());
                if period {
                    current.current.fence.period += 1;
                } else {
                    current.current.fence.count += 1;
                }
                // Seed the current proof directly. A lower fill that sees
                // the older higher image would itself decide T8.
                let current_handle = if newer == 5 { HANDLE } else { HandleId(2) };
                let slot = store.pin(current_handle).unwrap().slot;
                store.images[slot].as_mut().unwrap().proof = proof_at(&current, true, CAP);
                // Both images are held, and only the lower-than image decides T8.
                assert!(store.pin(HANDLE).is_some());
                assert!(store.pin(HandleId(2)).is_some());
                let reply = status(key(), 8);
                let result = if data {
                    store.fetched(
                        reply,
                        Operation::Lookup,
                        Decision::Denied,
                        current.current.fence,
                        2,
                    )
                } else {
                    store.observe_status(reply, None, Decision::Denied, current.current.fence)
                };
                assert_eq!(
                    result, expected,
                    "older={older}, newer={newer}, data={data}, period={period}"
                );
            }
        }
    }
}

#[test]
fn open_and_image_are_capped_by_the_trial_even_with_longer_input_proofs() {
    let account = Account::new(TRIAL_BYTES);
    let mut store = store(&account);
    let first = status(key(), 1);
    let current = live(first.key);
    let cap = Duration::from_secs(60);
    assert!(store.admit_open(HANDLE, first, proof_at(&current, false, cap), &current));
    assert!(store.begin_fill(HANDLE, &current));
    assert_eq!(
        stage_at(&mut store, first, 1, &current, cap),
        ObservationUse::Proceed
    );
    let open = store.opens.iter().flatten().next().unwrap();
    assert_eq!(open.proof.expires().instant(), seconds(31));
    assert_eq!(
        store.image(0).unwrap().proof.expires().instant(),
        seconds(31)
    );
}

#[test]
fn local_page_and_start_claim_require_each_proof_on_its_own() {
    let account = Account::new(TRIAL_BYTES);
    let first = status(key(), 1);
    let early = Duration::from_secs(8);
    let usual = CAP;
    for (open_cap, image_cap) in [(early, usual), (usual, early)] {
        let mut store = store(&account);
        let current = live(first.key);
        assert!(store.admit_open(HANDLE, first, proof_at(&current, false, open_cap), &current));
        assert!(store.begin_fill(HANDLE, &current));
        assert_eq!(
            stage_at(&mut store, first, 1, &current, image_cap),
            ObservationUse::Proceed
        );
        assert!(store.check_start(&current));
        assert!(store.settle_start(true));
        assert!(store.begin_reuse(HANDLE, &current));
        let expired = LiveProofs {
            now: seconds(9),
            ..current
        };
        assert!(!store.check_start(&expired), "open cap {open_cap:?}");
        assert!(
            store.local_page(HANDLE, &expired).is_none(),
            "open cap {open_cap:?}"
        );
    }
}

#[test]
fn whole_fetch_can_retire_after_undecided_planning_ends_a_snapshot() {
    let account = Account::new(TRIAL_BYTES);
    let mut store = store(&account);
    let first = status(key(), 10);
    let later = status(key(), 11);
    install(&mut store, HANDLE, first, 1);
    install(&mut store, HandleId(2), later, 2);
    assert_eq!(
        store.observe_status(later, Some(HANDLE), Decision::Undecided, fence(false)),
        ObservationUse::Proceed
    );
    assert!(store.pin(HANDLE).is_none());
    store.fresh_bytes()[..2].fill(3);
    assert_eq!(
        store.fetched_for_page(HANDLE, later, Decision::Granted, fence(false), 2),
        ObservationUse::Retire
    );
    assert!(store.pin(HandleId(2)).is_none());
}

#[test]
fn account_ceiling_with_no_room_for_an_image_keeps_no_open() {
    let base = MAX_IMAGE_BYTES + size_of::<DirectoryStore<'_>>();
    let account = Account::new(base + IMAGE_BYTES - 1);
    let mut store = store(&account);
    let first = status(key(), 1);
    assert!(!store.admit_open(HANDLE, first, proof(first.key, false), &live(first.key)));
    assert_eq!(account.reserved(), base);
}
