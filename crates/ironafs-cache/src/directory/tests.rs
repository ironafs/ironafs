// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The trial's cache decisions with synthetic, checked evidence.

use super::*;
use crate::proof::{
    ProofInput,
    tests::{CAP, bind_evidence, current_fence, evidence, key, seconds, with_data},
};
use alloc::vec::Vec;
use core::time::Duration;
use ironafs_proto::ErrorKind;
use ironafs_proto::fs::{FetchPlan, StatusRecord};
use ironafs_test_support::Source;
use ironafs_vfs::{BindingId, ContextId, CredentialGeneration};

mod combined;
pub(crate) use combined::{assert_active_record_retires_then_keeps, install_lookup};

const HANDLE: HandleId = HandleId(1);
const WORDS: [u32; LOCATION_WORDS] = [7; LOCATION_WORDS];
const INDEX: [IndexRecord; 1] = [IndexRecord {
    offset: 0,
    length: 1,
    vnode: Vnode(1),
    uniquifier: Uniquifier(1),
}];

#[test]
fn index_entry_requires_a_nonempty_bounded_name() {
    let volume = VolumeId(9);
    let [record] = INDEX;
    let entry = record.entry(b"ab", volume).unwrap();
    assert_eq!(entry.name, b"a");
    assert_eq!(
        entry.id,
        FileId {
            volume,
            vnode: record.vnode,
            uniquifier: record.uniquifier
        }
    );
    for invalid in [
        IndexRecord {
            length: 0,
            ..record
        },
        IndexRecord {
            length: 3,
            ..record
        },
        IndexRecord {
            offset: u32::MAX,
            ..record
        },
    ] {
        assert!(invalid.entry(b"ab", volume).is_none());
    }
}

fn status(key: CacheKey, version: u64) -> DirectoryStatus {
    DirectoryStatus {
        key,
        incarnation: 1,
        kind: Some(ObjectKind::Directory),
        extent: 2,
        version: DataVersion(version),
    }
}

fn proof(status: DirectoryStatus, image: bool) -> RetainedProof {
    proof_at(status, &live(status.key), image, CAP)
}

fn proof_at(
    status: DirectoryStatus,
    live: &LiveProofs,
    image: bool,
    cap: Duration,
) -> RetainedProof {
    let mut input = directory_evidence(status, image);
    let elapsed = live.now.checked_duration_since(seconds(4)).unwrap();
    bind_evidence(&mut input, &live.current, elapsed);
    RetainedProof::new(live.key, Operation::ReadDirectory, input, cap, live.now).unwrap()
}

fn directory_evidence(status: DirectoryStatus, image: bool) -> ProofInput {
    let mut input = evidence();
    input.status.incarnation = status.incarnation;
    input.status.version = status.version;
    if image { with_data(input) } else { input }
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
    store_with_location(account, TRIAL_BYTES)
}

fn one_slot_store(account: &Account) -> DirectoryStore<'_> {
    store_with_location(
        account,
        MAX_IMAGE_BYTES + size_of::<DirectoryStore<'_>>() + IMAGE_BYTES,
    )
}

fn store_with_location(account: &Account, ceiling: usize) -> DirectoryStore<'_> {
    let mut store = store_in(account, ceiling, key()).unwrap();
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
    let length = usize::try_from(status.extent).unwrap();
    store.fresh_bytes()[..length].fill(byte);
    store.fetched_for_start(&FillReply {
        status,
        decision: Decision::Granted,
        length,
        index: &INDEX,
        proof: proof_at(status, live, true, cap),
        live: *live,
    })
}

#[track_caller]
fn install(store: &mut DirectoryStore<'_>, handle: HandleId, status: DirectoryStatus, byte: u8) {
    install_with_cap(store, handle, status, byte, &live(status.key), CAP);
}

#[track_caller]
fn install_with_cap(
    store: &mut DirectoryStore<'_>,
    handle: HandleId,
    status: DirectoryStatus,
    byte: u8,
    live: &LiveProofs,
    image_cap: Duration,
) {
    admit(store, handle, status, live);
    assert!(store.begin_fill(handle, live));
    assert_eq!(
        stage_at(store, status, byte, live, image_cap),
        ObservationUse::Proceed
    );
    assert!(store.check_start(live));
    assert!(store.settle_start(true));
}

#[track_caller]
fn admit(
    store: &mut DirectoryStore<'_>,
    handle: HandleId,
    status: DirectoryStatus,
    live: &LiveProofs,
) {
    assert_eq!(
        store.admit_open(
            handle,
            status,
            Some(proof_at(status, live, false, CAP)),
            live
        ),
        ObservationUse::Proceed
    );
}

#[track_caller]
fn page<'a>(store: &'a DirectoryStore<'_>, handle: HandleId, live: &LiveProofs) -> ImageView<'a> {
    let LocalPage::Page(image) = store.local_page(handle, live) else {
        panic!("expected an eligible local page");
    };
    image
}

#[test]
fn accepted_start_fixes_directory_even_after_last_record_leaves() {
    let account = Account::new(TRIAL_BYTES);
    let mut store = store(&account);
    let first = status(key(), 1);
    let mut second = first;
    second.key.file.vnode = Vnode(11);

    admit(&mut store, HANDLE, first, &live(first.key));
    assert!(store.begin_fill(HANDLE, &live(first.key)));
    assert_eq!(stage(&mut store, first, 1), ObservationUse::Proceed);
    assert!(!store.settle_start(false));
    assert_eq!(store.chosen(), None);
    admit(&mut store, HandleId(2), second, &live(second.key));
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
    assert_eq!(
        store.admit_open(
            HANDLE,
            second,
            Some(proof(second, false)),
            &live(second.key)
        ),
        ObservationUse::FreshOnly
    );
}

#[test]
fn local_page_needs_both_live_proofs_and_equal_fetch_does_not_renew() {
    let account = Account::new(TRIAL_BYTES);
    let mut store = store(&account);
    let status = status(key(), 1);
    install(&mut store, HANDLE, status, 1);
    let current = live(status.key);
    let image = page(&store, HANDLE, &current);
    assert_eq!(image.bytes(), &[1, 1]);
    assert_eq!(image.index(), &INDEX);
    let mut changed = current;
    changed.current.fence.count += 1;
    assert!(!matches!(
        store.local_page(HANDLE, &changed),
        LocalPage::Page(_)
    ));
    changed = current;
    changed.current.fence.period += 1;
    assert!(!matches!(
        store.local_page(HANDLE, &changed),
        LocalPage::Page(_)
    ));
    changed = current;
    changed.open_right = false;
    assert!(!matches!(
        store.local_page(HANDLE, &changed),
        LocalPage::Page(_)
    ));
    changed = current;
    changed.now = seconds(31);
    assert!(!matches!(
        store.local_page(HANDLE, &changed),
        LocalPage::Page(_)
    ));
    store.fresh_bytes()[..2].fill(1);
    assert_eq!(
        store.fetched_for_page(HANDLE, status, Decision::Granted, fence(false), 2),
        ObservationUse::Proceed
    );
    assert!(!matches!(
        store.local_page(HANDLE, &changed),
        LocalPage::Page(_)
    ));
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
    assert!(!matches!(
        store.local_page(HANDLE, &live(key())),
        LocalPage::Page(_)
    ));
    assert_eq!(
        observe(&mut store, first, continuation, Decision::Undecided, false),
        ObservationUse::Proceed
    );
    store.fresh_bytes()[..2].fill(1);
    assert_eq!(
        store.fetched_for_page(HANDLE, first, Decision::Granted, fence(false), 2),
        ObservationUse::Proceed
    );
    assert!(!matches!(
        store.local_page(HANDLE, &live(key())),
        LocalPage::Page(_)
    ));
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
fn checked_fetch_compares_defeated_and_staged_images() {
    let account = Account::new(TRIAL_BYTES);
    let first = status(key(), 1);
    for staged in [false, true] {
        let mut store = store(&account);
        if staged {
            admit(&mut store, HANDLE, first, &live(first.key));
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

#[track_caller]
fn begin_fill_then_reclaim_expired_image(
    store: &mut DirectoryStore<'_>,
    first: DirectoryStatus,
    plan: DirectoryStatus,
) -> (LiveProofs, usize, usize) {
    let mut live = live(first.key);
    install_with_cap(store, HANDLE, first, 1, &live, Duration::from_secs(8));
    assert_eq!(
        observe(store, first, None, Decision::Denied, false),
        ObservationUse::Reject(VfsError::Access)
    );
    store.release(HANDLE);
    live.now = seconds(8);
    admit(store, HANDLE, plan, &live);
    assert!(!store.begin_reuse(HANDLE, &live));
    assert!(store.begin_fill(HANDLE, &live));
    let before_reclaim = store.account.reserved();
    live.now = seconds(9);
    store.reclaim_expired(live.now);
    (live, before_reclaim, store.account.reserved())
}

#[test]
fn fill_cannot_install_if_comparison_image_was_reclaimed() {
    let account = Account::new(TRIAL_BYTES);
    let mut store = store(&account);
    let first = status(key(), 1);
    let (live, ..) = begin_fill_then_reclaim_expired_image(&mut store, first, first);
    assert!(!store.settle_start(false));
    assert!(!store.begin_fill(HANDLE, &live));
    assert_eq!(
        stage_at(&mut store, first, 1, &live, CAP),
        ObservationUse::FreshOnly
    );
    assert!(!store.check_start(&live));
    assert!(store.begin_fill(HANDLE, &live));
}

#[test]
fn fill_can_install_after_a_different_version_was_reclaimed() {
    let account = Account::new(TRIAL_BYTES);
    let mut store = one_slot_store(&account);
    let plan = status(key(), 2);
    let (live, ..) = begin_fill_then_reclaim_expired_image(&mut store, status(key(), 1), plan);
    assert_eq!(
        stage_at(&mut store, plan, 2, &live, CAP),
        ObservationUse::Proceed
    );
    assert!(store.check_start(&live));
    assert!(store.settle_start(true));
    assert_eq!(page(&store, HANDLE, &live).bytes(), &[2, 2]);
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
    admit(&mut store, HandleId(3), later, &live(later.key));
    assert!(!store.begin_fill(HandleId(3), &live(later.key)));
    for id in [3, 4] {
        let handle = HandleId(id);
        if id == 4 {
            admit(&mut store, handle, later, &live(later.key));
        }
        assert!(store.begin_reuse(handle, &live(later.key)));
        assert!(store.check_start(&live(later.key)));
        assert!(store.settle_start(true));
    }
    admit(&mut store, HandleId(5), later, &live(later.key));
    assert!(!store.begin_reuse(HandleId(5), &live(later.key)));
    assert!(!store.begin_fill(HandleId(5), &live(later.key)));
    assert_eq!(page(&store, HandleId(4), &live(later.key)).bytes(), &[2, 2]);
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
        assert!(!matches!(
            store.local_page(HANDLE, &live(key)),
            LocalPage::Page(_)
        ));
        assert_eq!(
            store.admit_open(HandleId(2), other, Some(proof(other, false)), &live(key)),
            ObservationUse::FreshOnly
        );
        let other_account = Account::new(TRIAL_BYTES);
        let mut other_store = store_in(&other_account, TRIAL_BYTES, key).unwrap();
        assert_eq!(
            other_store.observe_location(Some(&WORDS), true, false),
            LocationUse::Kept
        );
        install(&mut other_store, HandleId(2), other, 2);
        assert_eq!(page(&other_store, HandleId(2), &live(key)).bytes(), &[2, 2]);
        assert!(!store.begin_reuse(HandleId(2), &live(key)));
        store.fresh_bytes()[..2].fill(2);
        assert_eq!(
            store.fetched(other, Operation::Lookup, Decision::Granted, fence(false), 2),
            ObservationUse::Proceed
        );
    }
}

#[test]
fn reuse_requires_the_admitted_open_to_match_the_image_status() {
    let account = Account::new(TRIAL_BYTES);
    let mut store = store(&account);
    let first = status(key(), 1);
    install(&mut store, HANDLE, first, 1);
    let second = HandleId(2);
    for (field, other) in [
        (
            "incarnation",
            DirectoryStatus {
                incarnation: 2,
                ..first
            },
        ),
        (
            "credential generation",
            DirectoryStatus {
                key: CacheKey {
                    credential: CredentialGeneration(20),
                    ..first.key
                },
                ..first
            },
        ),
        (
            "security identity",
            DirectoryStatus {
                key: CacheKey {
                    security: 20,
                    ..first.key
                },
                ..first
            },
        ),
    ] {
        let current = live(other.key);
        admit(&mut store, second, other, &current);
        let reused = store.begin_reuse(second, &current);
        if reused {
            assert!(store.check_start(&current), "{field}");
            assert!(store.settle_start(true), "{field}");
        }
        let served = matches!(store.local_page(second, &current), LocalPage::Page(_));
        assert_eq!((reused, served), (false, false), "{field}");
        store.release(second);
    }
    assert_eq!(page(&store, HANDLE, &live(first.key)).bytes(), &[1, 1]);
}

#[test]
fn seeded_store_matches_open_pin_and_charge_model() {
    const SEED: u64 = 934;
    const OPERATIONS: usize = 512;
    let account = Account::new(TRIAL_BYTES);
    let mut store = store(&account);
    let base = account.reserved();
    let first = status(key(), 1);
    let current = live(first.key);
    let mut source = Source::from_seed(SEED);
    let mut opens = [false; 6];
    let mut pins = [false; 6];
    let mut image = false;
    let mut aborted_fills = 0;
    for operation in 1..=OPERATIONS {
        let step = format_args!("seed {SEED}, operation {operation}");
        let index = source.u32() as usize % opens.len();
        let handle = HandleId(index as u64);
        match source.u32() % 6 {
            0 => {
                if !image && !opens.iter().any(|&open| open) {
                    assert_eq!(
                        store.observe_location(Some(&WORDS), true, false),
                        LocationUse::Kept,
                        "{step}"
                    );
                }
                let expected = if opens[index] {
                    ObservationUse::FreshOnly
                } else {
                    ObservationUse::Proceed
                };
                let used = store.admit_open(handle, first, Some(proof(first, false)), &current);
                assert_eq!(used, expected, "{step}");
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
                let prepared = if image {
                    store.begin_reuse(handle, &current)
                } else {
                    store.begin_fill(handle, &current)
                };
                assert_eq!(prepared, expected, "{step}");
                if expected && !image {
                    aborted_fills += usize::from(!accepted);
                    let used = stage(&mut store, first, 1);
                    assert_eq!(used, ObservationUse::Proceed, "{step}");
                    assert_eq!(account.reserved(), base + IMAGE_BYTES, "{step}");
                }
                if expected {
                    assert!(store.check_start(&current), "{step}");
                }
                let kept = expected && accepted;
                assert_eq!(store.settle_start(kept), kept, "{step}");
                if kept {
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
            let page = store.local_page(HandleId(index as u64), &current);
            assert_eq!(
                matches!(page, LocalPage::Page(_)),
                *pin,
                "{step}, handle {index}"
            );
        }
        let expected_charge = base + if image { IMAGE_BYTES } else { 0 };
        assert_eq!(account.reserved(), expected_charge, "{step}");
        assert_eq!(account.faults(), 0, "{step}");
    }
    let finished = format_args!("seed {SEED}, after operation {OPERATIONS}");
    assert!(aborted_fills > 0, "{finished}");
    drop(store);
    assert_eq!(account.reserved(), 0, "{finished}");
}

#[test]
fn image_allocation_refusal_refunds_the_partial_fill() {
    let base = MAX_IMAGE_BYTES + size_of::<DirectoryStore<'_>>();
    let account = Account::new(base + IMAGE_BYTES);
    let _other = account.reserve(1).unwrap();
    let mut store = store(&account);
    let first = status(key(), 1);
    admit(&mut store, HANDLE, first, &live(first.key));
    assert!(store.begin_fill(HANDLE, &live(first.key)));
    assert_eq!(stage(&mut store, first, 1), ObservationUse::FreshOnly);
    assert_eq!(account.reserved(), base + 1);
    assert_eq!(account.faults(), 0);
    assert_eq!(&store.fresh_bytes()[..2], &[1, 1]);
}

#[test]
fn retention_refuses_the_ninth_eligible_open() {
    let account = Account::new(TRIAL_BYTES);
    let mut store = store(&account);
    let first = status(key(), 1);
    for id in 0..8 {
        admit(&mut store, HandleId(id), first, &live(first.key));
    }
    assert_eq!(
        store.admit_open(
            HandleId(8),
            first,
            Some(proof(first, false)),
            &live(first.key)
        ),
        ObservationUse::FreshOnly
    );
    store.release(HandleId(0));
    admit(&mut store, HandleId(8), first, &live(first.key));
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
        assert_eq!(
            store.admit_open(
                HandleId(2),
                status(other, 1),
                Some(proof(status(other, 1), false)),
                &live(other)
            ),
            ObservationUse::FreshOnly
        );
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
    admit(&mut store, second, first, &live(first.key));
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
    assert!(matches!(
        store.local_page(HANDLE, &live(key())),
        LocalPage::Page(_)
    ));
}

#[test]
fn settlement_refuses_an_image_defeated_after_claim() {
    let account = Account::new(TRIAL_BYTES);
    let mut store = store(&account);
    let first = status(key(), 1);
    install(&mut store, HANDLE, first, 1);
    let current = live(first.key);
    assert!(store.begin_reuse(HANDLE, &current));
    assert!(store.check_start(&current));
    assert_eq!(
        observe(&mut store, first, None, Decision::Denied, false),
        ObservationUse::Reject(VfsError::Access)
    );
    assert!(!store.settle_start(true));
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
            assert!(!matches!(
                store.local_page(HANDLE, &live(key())),
                LocalPage::Page(_)
            ));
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
fn a_higher_image_makes_the_matching_older_continuation_stale() {
    let account = Account::new(TRIAL_BYTES);
    let first = status(key(), 5);
    for data in [false, true] {
        let mut store = store(&account);
        install(&mut store, HANDLE, first, 1);
        install(&mut store, HandleId(2), status(first.key, 10), 2);
        let result = if data {
            store.fresh_bytes()[..2].fill(1);
            store.fetched_for_page(HANDLE, first, Decision::Granted, fence(false), 2)
        } else {
            observe(&mut store, first, Some(HANDLE), Decision::Granted, false)
        };
        assert_eq!(
            result,
            ObservationUse::Reject(VfsError::Stale),
            "data: {data}"
        );
        assert!(store.pin(HANDLE).is_none());
        assert!(store.pin(HandleId(2)).is_none());
    }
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
    assert_eq!(
        store.admit_open(HANDLE, first, Some(proof(first, false)), &live(key())),
        ObservationUse::FreshOnly
    );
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
            assert!(!matches!(
                store.local_page(HANDLE, &live(key())),
                LocalPage::Page(_)
            ));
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
    let mut store = one_slot_store(&account);
    let first = status(key(), 1);
    install(&mut store, HANDLE, first, 1);
    assert_eq!(
        observe(&mut store, first, None, Decision::Denied, false),
        ObservationUse::Reject(VfsError::Access)
    );
    store.release(HANDLE);
    admit(&mut store, HANDLE, first, &live(first.key));
    assert!(store.begin_fill(HANDLE, &live(first.key)));
    assert_eq!(stage(&mut store, first, 2), ObservationUse::Retire);
}

#[test]
fn an_occupied_slot_serves_the_replacement_image_and_proof() {
    let account = Account::new(TRIAL_BYTES);
    let mut store = one_slot_store(&account);
    let first = status(key(), 1);
    let mut current = live(first.key);
    install_with_cap(
        &mut store,
        HANDLE,
        first,
        1,
        &current,
        Duration::from_secs(8),
    );
    let slot = store.pin(HANDLE).unwrap().slot;
    let first_expiry = store.image(slot).unwrap().proof.expires().instant();
    store.release(HANDLE);

    let second = status(first.key, 2);
    current.now = seconds(5);
    install_with_cap(&mut store, HANDLE, second, 2, &current, CAP);
    assert_eq!(store.pin(HANDLE).unwrap().slot, slot);
    let replacement = store.image(slot).unwrap();
    assert_eq!(replacement.status, second);
    assert!(!replacement.defeated);
    let expiry = replacement.proof.expires().instant();
    assert_eq!(expiry, seconds(32));
    assert!(expiry > first_expiry);
    current.now = first_expiry;
    let view = page(&store, HANDLE, &current);
    assert_eq!(view.bytes(), &[2, 2]);
    assert_eq!(view.index(), &INDEX);
}

#[test]
fn fill_replaces_the_oldest_unpinned_dead_image_and_updates_its_age() {
    let account = Account::new(TRIAL_BYTES);
    let mut store = store(&account);
    let first = status(key(), 1);
    let second = HandleId(2);
    install(&mut store, HANDLE, first, 1);
    install(&mut store, second, first, 1);
    let oldest = store.pin(HANDLE).unwrap().slot;
    let newest = store.pin(second).unwrap().slot;
    assert_ne!(oldest, newest);
    store.release(HANDLE);
    store.release(second);

    // Each higher version defeats both prior images before the fill chooses.
    install(&mut store, HANDLE, status(first.key, 2), 2);
    assert_eq!(store.pin(HANDLE).unwrap().slot, oldest);
    store.release(HANDLE);
    install(&mut store, HANDLE, status(first.key, 3), 3);
    assert_eq!(store.pin(HANDLE).unwrap().slot, newest);
}

#[test]
fn a_granted_whole_directory_reply_requires_exact_length_and_a_listing_operation() {
    let account = Account::new(TRIAL_BYTES);
    let mut store = store(&account);
    let first = status(key(), 1);
    for (operation, length) in [(Operation::ReadDirectory, 1), (Operation::Read, 2)] {
        assert_eq!(
            store.fetched(first, operation, Decision::Granted, fence(false), length),
            ObservationUse::Reject(VfsError::Protocol),
            "{operation:?}, length {length}"
        );
    }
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
        assert!(!matches!(
            store.local_page(HANDLE, &live(key())),
            LocalPage::Page(_)
        ));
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
    assert_eq!(
        observe(&mut store, other, Some(HANDLE), Decision::Granted, false),
        ObservationUse::Reject(VfsError::Stale)
    );
    assert!(matches!(
        store.local_page(HANDLE, &live(key())),
        LocalPage::Page(_)
    ));
}

#[test]
fn fill_refuses_invalid_indexes_and_an_open_proof() {
    let account = Account::new(TRIAL_BYTES);
    let mut store = store(&account);
    let first = status(key(), 1);
    admit(&mut store, HANDLE, first, &live(first.key));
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
                proof: proof(first, image),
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
            kind: None,
            ..first
        },
        DirectoryStatus {
            kind: Some(ObjectKind::File),
            ..first
        },
        DirectoryStatus {
            extent: MAX_IMAGE_BYTES as u64 + 1,
            ..first
        },
    ] {
        assert_eq!(
            store.admit_open(HANDLE, invalid, Some(proof(first, false)), &live(first.key)),
            ObservationUse::FreshOnly
        );
    }
    let fits = DirectoryStatus {
        extent: MAX_IMAGE_BYTES as u64,
        ..first
    };
    admit(&mut store, HANDLE, fits, &live(first.key));
}

fn short_fetch(kind: u32, extent: u32, mask: u32) -> [u8; 8 + 2048 + 120] {
    let mut frame = [0; 8 + 2048 + 120];
    frame[4..8].copy_from_slice(&2048_u32.to_be_bytes());
    let tail = &mut frame[8 + 2048..];
    for (word, value) in [(1, kind), (3, extent), (4, 1), (7, mask), (8, mask)] {
        tail[word * 4..][..4].copy_from_slice(&value.to_be_bytes());
    }
    frame
}

#[test]
fn inconsistent_fetch_is_refused_before_grant_or_kind() {
    let plan = FetchPlan::new(key().file, ObjectKind::Directory, 4096, 0).unwrap();
    for (mask, decision) in [(0, Decision::Denied), (8, Decision::Granted)] {
        let frame = short_fetch(2, 2048, mask);
        let (_, StatusRecord::Known(reply)) = plan.frame(&frame).unwrap() else {
            panic!("expected a framed directory");
        };
        assert_eq!(
            reply.status.grants().decision(Operation::ReadDirectory),
            decision
        );
        let error = plan.decode(&frame).unwrap_err();
        assert_eq!(
            (error.kind, error.field),
            (ErrorKind::FetchLengthMismatch, "length")
        );
    }
    let frame = short_fetch(1, 2049, 8);
    let error = plan.decode(&frame).unwrap_err();
    assert_eq!(
        (error.kind, error.field),
        (ErrorKind::FetchLengthMismatch, "length")
    );
}

#[test]
fn changed_kind_in_a_whole_reply_defeats_proof_and_gives_stale() {
    let account = Account::new(TRIAL_BYTES);
    let first = DirectoryStatus {
        extent: 4096,
        ..status(key(), 1)
    };
    let mut store = store(&account);
    install(&mut store, HANDLE, first, 1);
    let pin = store.pin(HANDLE).unwrap();

    let plan = FetchPlan::new(first.key.file, ObjectKind::Directory, first.extent, 0).unwrap();
    let frame = short_fetch(1, 2048, 8);
    let (data, StatusRecord::Known(reply)) = plan.frame(&frame).unwrap() else {
        panic!("expected a framed file");
    };
    let error = plan.decode(&frame).unwrap_err();
    assert_eq!(
        (error.kind, error.field),
        (ErrorKind::FetchObjectMismatch, "kind")
    );
    let (extent, version) = reply.status.extent().unwrap();
    let decision = reply.status.grants().decision(Operation::ReadDirectory);
    assert_eq!(decision, Decision::Undecided);

    let changed = DirectoryStatus {
        kind: Some(reply.status.kind()),
        extent,
        version,
        ..first
    };
    store.fresh_bytes()[..data.len()].copy_from_slice(data);
    assert_eq!(
        store.fetched_for_page(HANDLE, changed, decision, fence(false), data.len()),
        ObservationUse::Reject(VfsError::Stale),
    );
    assert!(store.image(pin.slot).unwrap().defeated);
    assert!(
        store
            .opens
            .iter()
            .flatten()
            .find(|open| open.handle == HANDLE)
            .unwrap()
            .defeated
    );
    assert!(matches!(
        store.local_page(HANDLE, &live(first.key)),
        LocalPage::Revalidate
    ));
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
                let image = store.images[slot].as_mut().unwrap();
                image.proof = proof_at(image.status, &current, true, CAP);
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
    assert_eq!(
        store.admit_open(
            HANDLE,
            first,
            Some(proof_at(first, &current, false, cap)),
            &current
        ),
        ObservationUse::Proceed
    );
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
        assert_eq!(
            store.admit_open(
                HANDLE,
                first,
                Some(proof_at(first, &current, false, open_cap)),
                &current
            ),
            ObservationUse::Proceed
        );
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
            !matches!(store.local_page(HANDLE, &expired), LocalPage::Page(_)),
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
    assert_eq!(
        store.admit_open(HANDLE, first, Some(proof(first, false)), &live(first.key)),
        ObservationUse::FreshOnly
    );
    assert_eq!(account.reserved(), base);
}

#[test]
fn fresh_open_observes_granted_status_even_without_retention() {
    let account = Account::new(TRIAL_BYTES);
    let first = status(key(), 10);
    let handle = HandleId(2);
    for retain in [true, false] {
        let mut store = store(&account);
        install(&mut store, HANDLE, first, 1);
        let later = status(key(), 11);
        let current = LiveProofs {
            now: seconds(5),
            ..live(first.key)
        };
        let proof = retain.then(|| proof_at(later, &current, false, CAP));
        let expected = if retain {
            ObservationUse::Proceed
        } else {
            ObservationUse::FreshOnly
        };
        assert_eq!(store.admit_open(handle, later, proof, &current), expected);
        assert!(
            matches!(store.local_page(HANDLE, &current), LocalPage::Revalidate),
            "retain: {retain}"
        );
    }
}

#[test]
fn grant_on_fresh_open_applies_t8_before_refusing_retention() {
    let account = Account::new(TRIAL_BYTES);
    let first = status(key(), 10);
    let lower = status(key(), 9);
    for advanced in [false, true] {
        let mut store = store(&account);
        install(&mut store, HANDLE, first, 1);
        let mut current = live(first.key);
        current.current.fence = fence(advanced);
        current.now = seconds(5);
        let expected = if advanced {
            ObservationUse::Retire
        } else {
            ObservationUse::FreshOnly
        };
        assert_eq!(
            store.admit_open(
                HandleId(2),
                lower,
                Some(proof_at(lower, &current, false, CAP)),
                &current
            ),
            expected,
        );
        assert!(matches!(
            store.local_page(HANDLE, &current),
            LocalPage::Stale
        ));
        assert!(!store.begin_fill(HandleId(2), &current));
    }
}

#[test]
fn open_and_fill_refuse_a_proof_for_another_version_or_incarnation() {
    let account = Account::new(TRIAL_BYTES);
    let mut store = store(&account);
    let first = status(key(), 1);
    let current = live(first.key);
    let wrong = [
        DirectoryStatus {
            incarnation: 2,
            ..first
        },
        status(first.key, 2),
    ];
    for other in wrong {
        assert_eq!(
            store.admit_open(HANDLE, first, Some(proof(other, false)), &current),
            ObservationUse::FreshOnly,
            "{other:?}",
        );
    }
    admit(&mut store, HANDLE, first, &current);
    store.fresh_bytes()[..2].fill(1);
    for other in wrong {
        assert!(store.begin_fill(HANDLE, &current));
        assert_eq!(
            store.fetched_for_start(&FillReply {
                status: first,
                decision: Decision::Granted,
                length: 2,
                index: &INDEX,
                proof: proof(other, true),
                live: current,
            }),
            ObservationUse::FreshOnly,
            "{other:?}",
        );
    }
}

#[test]
fn open_admission_checks_location_right_and_proof() {
    let account = Account::new(TRIAL_BYTES);
    let first = status(key(), 1);
    let current = live(first.key);
    let open = proof(first, false);
    let other = DirectoryStatus {
        key: CacheKey {
            file: FileId {
                vnode: Vnode(20),
                ..first.key.file
            },
            ..first.key
        },
        ..first
    };
    let no_right = LiveProofs {
        open_right: false,
        ..current
    };
    let advanced = LiveProofs {
        current: LiveFence {
            fence: fence(true),
            ..current.current
        },
        ..current
    };
    for (case, location, status, proof, live) in [
        ("control", true, first, open, current),
        ("no location", false, first, open, current),
        ("no right", true, first, open, no_right),
        ("data proof", true, first, proof(first, true), current),
        ("different status key", true, other, open, current),
        ("different live fence", true, first, open, advanced),
    ] {
        let mut store = store_in(&account, TRIAL_BYTES, first.key).unwrap();
        if location {
            assert_eq!(
                store.observe_location(Some(&WORDS), true, false),
                LocationUse::Kept
            );
        }
        let expected = if case == "control" {
            ObservationUse::Proceed
        } else {
            ObservationUse::FreshOnly
        };
        assert_eq!(
            store.admit_open(HANDLE, status, Some(proof), &live),
            expected,
            "{case}"
        );
    }
}

#[test]
fn fill_staging_checks_open_and_image_proof() {
    let account = Account::new(TRIAL_BYTES);
    let first = status(key(), 1);
    let current = live(first.key);
    let granted = FillReply {
        status: first,
        decision: Decision::Granted,
        length: 2,
        index: &INDEX,
        proof: proof(first, true),
        live: current,
    };
    let other_fence = LiveProofs {
        current: LiveFence {
            fence: fence(true),
            ..current.current
        },
        ..current
    };
    let mut incarnation_reply = granted;
    incarnation_reply.status.incarnation = 2;
    incarnation_reply.proof = proof(incarnation_reply.status, true);
    let mut vnode_reply = granted;
    vnode_reply.status.key.file.vnode = Vnode(20);
    let later = status(first.key, 2);
    for (case, reply, readmit, expected) in [
        ("control", granted, false, ObservationUse::Proceed),
        (
            "open right lost",
            FillReply {
                live: LiveProofs {
                    open_right: false,
                    ..current
                },
                ..granted
            },
            false,
            ObservationUse::FreshOnly,
        ),
        (
            "proof on a different fence",
            FillReply {
                proof: proof_at(first, &other_fence, true, CAP),
                ..granted
            },
            false,
            ObservationUse::FreshOnly,
        ),
        (
            "reply and proof for another incarnation",
            incarnation_reply,
            false,
            ObservationUse::FreshOnly,
        ),
        (
            "reply status for another vnode",
            vnode_reply,
            false,
            ObservationUse::FreshOnly,
        ),
        (
            "reply for the re-admitted open",
            FillReply {
                status: later,
                proof: proof(later, true),
                ..granted
            },
            true,
            ObservationUse::FreshOnly,
        ),
    ] {
        let mut store = store(&account);
        admit(&mut store, HANDLE, first, &current);
        assert!(store.begin_fill(HANDLE, &current));
        if readmit {
            store.release(HANDLE);
            // Releasing the last open also drops the location record.
            assert_eq!(
                store.observe_location(Some(&WORDS), true, false),
                LocationUse::Kept
            );
            admit(&mut store, HANDLE, later, &current);
        }
        store.fresh_bytes()[..2].fill(1);
        let charge = account.reserved();
        assert_eq!(store.fetched_for_start(&reply), expected, "{case}");
        if expected == ObservationUse::FreshOnly {
            assert!(store.start_page(&reply.live).is_none(), "{case}");
            assert_eq!(account.reserved(), charge, "{case}");
        }
    }
}

#[test]
fn request_end_drops_an_unused_location() {
    let account = Account::new(TRIAL_BYTES);
    let mut store = store(&account);
    assert!(store.has_location());
    store.end_request();
    assert!(!store.has_location());
}

#[track_caller]
fn stage_unsettled_start(store: &mut DirectoryStore<'_>) -> (LiveProofs, usize) {
    let first = status(key(), 1);
    let current = live(first.key);
    admit(store, HANDLE, first, &current);
    let base = store.account.reserved();
    assert!(store.begin_fill(HANDLE, &current));
    assert_eq!(
        stage_at(store, first, 1, &current, Duration::from_secs(8)),
        ObservationUse::Proceed
    );
    assert_eq!(store.account.reserved(), base + IMAGE_BYTES);
    (current, base)
}

#[test]
fn request_end_refunds_an_unsettled_start() {
    let account = Account::new(TRIAL_BYTES);
    let mut store = store(&account);
    let (current, base) = stage_unsettled_start(&mut store);
    store.end_request();
    assert_eq!(account.reserved(), base);
    assert!(store.begin_fill(HANDLE, &current));
}

#[test]
fn reclaim_preserves_an_unpinned_start_until_release_refunds_it() {
    let account = Account::new(TRIAL_BYTES);
    let mut store = store(&account);
    let (_, base) = stage_unsettled_start(&mut store);
    store.reclaim_expired(seconds(9));
    assert_eq!(account.reserved(), base + IMAGE_BYTES);
    store.release(HANDLE);
    assert_eq!(account.reserved(), base);
    assert!(!store.has_location());
}

#[test]
fn request_end_unblocks_start_after_an_unfinished_fill() {
    let account = Account::new(TRIAL_BYTES);
    let first = status(key(), 1);
    for reclaim in [false, true] {
        let mut store = store(&account);
        let live = if reclaim {
            let base = account.reserved();
            let (live, before_reclaim, after_reclaim) =
                begin_fill_then_reclaim_expired_image(&mut store, first, first);
            assert_eq!(before_reclaim, base + IMAGE_BYTES);
            assert_eq!(after_reclaim, base);
            live
        } else {
            let live = live(first.key);
            admit(&mut store, HANDLE, first, &live);
            assert!(!store.begin_reuse(HANDLE, &live));
            assert!(store.begin_fill(HANDLE, &live));
            live
        };
        assert!(!store.begin_fill(HANDLE, &live), "reclaimed: {reclaim}");
        store.end_request();
        assert!(store.begin_fill(HANDLE, &live), "reclaimed: {reclaim}");
        assert_eq!(
            stage_at(&mut store, first, 1, &live, CAP),
            ObservationUse::Proceed
        );
    }
}

#[test]
fn checked_unknown_kind_defeats_proofs_and_takes_part_in_t8() {
    let account = Account::new(TRIAL_BYTES);
    let first = status(key(), 10);
    let unknown = DirectoryStatus {
        kind: None,
        ..first
    };
    let mut store = store(&account);
    install(&mut store, HANDLE, first, 1);
    assert_eq!(
        observe(&mut store, unknown, None, Decision::Undecided, false),
        ObservationUse::Proceed,
    );
    let pin = store.pin(HANDLE).unwrap();
    assert!(store.image(pin.slot).unwrap().defeated);
    assert!(store.opens.iter().flatten().next().unwrap().defeated);
    assert_eq!(
        observe(
            &mut store,
            DirectoryStatus {
                version: DataVersion(9),
                ..unknown
            },
            None,
            Decision::Undecided,
            true
        ),
        ObservationUse::Retire,
    );
}

#[test]
fn continuation_kind_refusal_precedes_the_listing_decision() {
    let account = Account::new(TRIAL_BYTES);
    let first = status(key(), 10);
    for (kind, planning_error) in [
        (None, VfsError::NotSupported),
        (Some(ObjectKind::File), VfsError::Stale),
    ] {
        let changed = DirectoryStatus { kind, ..first };
        for decision in [Decision::Undecided, Decision::Denied] {
            for data in [false, true] {
                let mut store = store(&account);
                install(&mut store, HANDLE, first, 1);
                let pin = store.pin(HANDLE).unwrap();
                let (result, error) = if data {
                    store.fresh_bytes()[..2].fill(1);
                    (
                        store.fetched_for_page(HANDLE, changed, decision, fence(false), 2),
                        VfsError::Stale,
                    )
                } else {
                    (
                        observe(&mut store, changed, Some(HANDLE), decision, false),
                        planning_error,
                    )
                };
                assert_eq!(
                    result,
                    ObservationUse::Reject(error),
                    "{kind:?}, {decision:?}, data: {data}"
                );
                assert!(store.image(pin.slot).unwrap().defeated);
                assert!(store.opens.iter().flatten().next().unwrap().defeated);
            }
        }
    }
}

#[test]
fn local_page_distinguishes_defeated_proof_from_an_ended_snapshot() {
    let account = Account::new(TRIAL_BYTES);
    let current = live(key());
    let first = status(key(), 10);
    for version in [9, 11] {
        let mut store = store(&account);
        install(&mut store, HANDLE, first, 1);
        assert!(matches!(
            store.local_page(HandleId(2), &current),
            LocalPage::Stale
        ));
        assert_eq!(
            observe(&mut store, first, Some(HANDLE), Decision::Denied, false),
            ObservationUse::Reject(VfsError::Access)
        );
        assert!(matches!(
            store.local_page(HANDLE, &current),
            LocalPage::Revalidate
        ));
        assert_eq!(
            observe(
                &mut store,
                status(key(), version),
                Some(HANDLE),
                Decision::Denied,
                false
            ),
            ObservationUse::Reject(VfsError::Access)
        );
        assert!(
            matches!(store.local_page(HANDLE, &current), LocalPage::Stale),
            "version: {version}"
        );
    }
}

#[test]
fn fill_reserves_unpinned_slots_with_obsolete_live_proof_without_dropping_bytes() {
    let account = Account::new(TRIAL_BYTES);
    let first = status(key(), 1);
    let original = current_fence();
    let fresh = [
        LiveFence {
            fence: fence(true),
            ..original
        },
        LiveFence {
            fence: Fence {
                period: original.fence.period + 1,
                ..original.fence
            },
            ..original
        },
        LiveFence {
            location: crate::proof::LinkIdentity {
                connection: original.location.connection + 1,
                ..original.location
            },
            ..original
        },
        LiveFence {
            file: crate::proof::LinkIdentity {
                permit: original.file.permit + 1,
                ..original.file
            },
            ..original
        },
    ];
    for current in fresh {
        let mut store = one_slot_store(&account);
        install(&mut store, HANDLE, first, 1);
        store.release(HANDLE);

        let mut other = first;
        other.key.security += 1;
        let live = LiveProofs {
            now: seconds(5),
            ..live(other.key)
        };
        admit(&mut store, HANDLE, other, &live);
        assert!(!store.begin_fill(HANDLE, &live));
        store.release(HANDLE);

        let live = LiveProofs {
            current,
            key: first.key,
            now: seconds(6),
            ..live
        };
        admit(&mut store, HANDLE, first, &live);
        assert!(store.begin_fill(HANDLE, &live), "{current:?}");
        assert_eq!(
            stage_at(&mut store, first, 2, &live, CAP),
            ObservationUse::Retire
        );
    }
}

#[test]
fn t7_compares_expired_images_and_images_from_an_older_fence() {
    let account = Account::new(TRIAL_BYTES);
    let first = status(key(), 1);
    for expired in [true, false] {
        let mut store = store(&account);
        let mut live = live(first.key);
        let image_cap = Duration::from_secs(if expired { 8 } else { 20 });
        install_with_cap(&mut store, HANDLE, first, 1, &live, image_cap);
        store.release(HANDLE);

        live.now = seconds(9);
        live.current.fence = fence(!expired);
        admit(&mut store, HANDLE, first, &live);
        assert!(store.begin_fill(HANDLE, &live));
        assert_eq!(
            stage_at(&mut store, first, 2, &live, CAP),
            ObservationUse::Retire,
            "expired: {expired}"
        );
    }
}

#[test]
fn defeated_image_cannot_serve_a_newly_admitted_open() {
    let account = Account::new(TRIAL_BYTES);
    let mut store = store(&account);
    let first = status(key(), 1);
    install(&mut store, HANDLE, first, 1);
    assert_eq!(
        observe(&mut store, first, None, Decision::Denied, false),
        ObservationUse::Reject(VfsError::Access)
    );

    let second = HandleId(2);
    let current = LiveProofs {
        now: seconds(5),
        ..live(first.key)
    };
    admit(&mut store, second, first, &current);
    assert!(!store.begin_reuse(second, &current));
}

#[test]
fn reclaim_expired_preserves_a_pinned_image() {
    let account = Account::new(TRIAL_BYTES);
    let mut store = store(&account);
    let first = status(key(), 1);
    let mut current = live(first.key);
    install_with_cap(
        &mut store,
        HANDLE,
        first,
        1,
        &current,
        Duration::from_secs(8),
    );
    let reserved = account.reserved();
    current.now = seconds(9);
    store.reclaim_expired(current.now);
    assert_eq!(account.reserved(), reserved);
    assert!(matches!(
        store.local_page(HANDLE, &current),
        LocalPage::Revalidate
    ));
    store.end_snapshot(HANDLE);
    store.reclaim_expired(current.now);
    assert_eq!(account.reserved(), reserved - IMAGE_BYTES);
}

#[test]
fn combined_replaces_full_key_before_taking_a_free_slot() {
    let account = Account::new(TRIAL_BYTES);
    let mut store = store(&account);
    let mut first = status(key(), 1);
    first.key.security = CacheKey::protection_code(1, 2, 3);
    install(&mut store, HANDLE, first, 1);
    store.end_snapshot(HANDLE);

    assert_eq!(
        store.fill_slot(first, &live(first.key), true, &[], None),
        Some(0)
    );
    let changed = DirectoryStatus {
        version: DataVersion(2),
        extent: 3,
        ..first
    };
    assert_eq!(
        store.fill_slot(changed, &live(first.key), true, &[], None),
        Some(0)
    );

    let mut variants = Vec::new();
    let mut different = |change: fn(&mut DirectoryStatus)| {
        let mut other = first;
        change(&mut other);
        variants.push(other);
    };
    different(|other| other.key.context = ContextId(9));
    different(|other| other.key.credential = CredentialGeneration(9));
    different(|other| other.key.binding = BindingId(9));
    different(|other| other.key.cell = 9);
    different(|other| other.key.protocol = 9);
    different(|other| other.key.security = CacheKey::protection_code(9, 2, 3));
    different(|other| other.key.security = CacheKey::protection_code(1, 9, 3));
    different(|other| other.key.security = CacheKey::protection_code(1, 2, 9));
    different(|other| other.key.file.volume.0 = 9);
    different(|other| other.key.file.vnode = Vnode(9));
    different(|other| other.key.file.uniquifier = Uniquifier(10));
    different(|other| other.incarnation = 9);
    for octet in 0..16 {
        let mut other = first;
        other.key.configuration[octet] ^= 1;
        variants.push(other);
    }
    for other in variants {
        assert_eq!(
            store.fill_slot(other, &live(other.key), true, &[], None),
            Some(1),
            "{other:?}"
        );
    }
}

#[test]
fn combined_refuses_to_replace_a_protected_matching_slot() {
    let account = Account::new(TRIAL_BYTES);
    let mut store = store(&account);
    let first = status(key(), 1);
    install(&mut store, HANDLE, first, 1);
    let current = live(first.key);

    assert_eq!(store.fill_slot(first, &current, true, &[], None), None);
    store.end_snapshot(HANDLE);
    assert!(store.begin_reuse(HANDLE, &current));
    assert_eq!(store.fill_slot(first, &current, true, &[], None), None);
}

#[test]
fn combined_prefers_defeated_or_expired_then_the_oldest_eligible_slot() {
    let account = Account::new(TRIAL_BYTES);
    let mut store = store(&account);
    let first = status(key(), 1);
    install(&mut store, HANDLE, first, 1);
    store.end_snapshot(HANDLE);

    let mut other = first;
    other.key.file.vnode = Vnode(99);
    assert_eq!(
        store.fill_slot(other, &live(other.key), true, &[], None),
        Some(1)
    );

    // Use a second copy of the key for the separate store's existing
    // fill path, then vary its metadata to exercise the combined choice.
    let current = live(first.key);
    assert!(store.begin_fill(HANDLE, &current));
    assert_eq!(
        stage_at(&mut store, first, 1, &current, Duration::from_secs(10)),
        ObservationUse::Proceed
    );
    assert!(store.check_start(&current));
    assert!(store.settle_start(true));
    store.end_snapshot(HANDLE);
    let second = store.images[1].as_mut().unwrap();
    second.status.key.file.vnode = Vnode(98);
    second.proof = proof_at(
        second.status,
        &live(second.status.key),
        true,
        Duration::from_secs(10),
    );

    assert!(store.begin_reuse(HANDLE, &current));
    assert!(store.check_start(&current));
    assert!(store.settle_start(true));
    store.end_snapshot(HANDLE);

    let mut current = live(other.key);
    current.now = BootInstant::from_nanos(10_999_999_999);
    assert_eq!(store.fill_slot(other, &current, true, &[], None), Some(0));
    current.now = seconds(11);
    assert_eq!(store.fill_slot(other, &current, true, &[], None), Some(1));
    current.now = seconds(11).checked_add(Duration::from_nanos(1)).unwrap();
    assert_eq!(store.fill_slot(other, &current, true, &[], None), Some(1));

    store.images[0].as_mut().unwrap().defeated = true;
    assert_eq!(store.fill_slot(other, &current, true, &[], None), Some(0));
}

#[test]
fn combined_refuses_a_new_key_when_every_slot_is_protected() {
    let account = Account::new(TRIAL_BYTES);
    let mut store = store(&account);
    let first = status(key(), 1);
    install(&mut store, HANDLE, first, 1);
    install(&mut store, HandleId(2), first, 1);
    assert_eq!(store.pin(HANDLE).unwrap().slot, 0);
    assert_eq!(store.pin(HandleId(2)).unwrap().slot, 1);

    let mut other = first;
    other.key.file.vnode = Vnode(99);
    assert_eq!(
        store.fill_slot(other, &live(other.key), true, &[], None),
        None
    );
}
