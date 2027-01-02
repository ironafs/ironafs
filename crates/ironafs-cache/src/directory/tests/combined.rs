// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Combined directory fills, settlement, and name authority.

use super::*;
use crate::routes::{LiveRoute, RequestMode, Routes};
use ironafs_vfs::Name;

const INDEX: [IndexRecord; 1] = [IndexRecord {
    vnode: Vnode(70),
    uniquifier: Uniquifier(123),
    ..super::INDEX[0]
}];

const LIMITS: DirectoryLimits = DirectoryLimits {
    bytes: 249 * 1024,
    image_bytes: 51_200,
    records: 1_600,
    images: 2,
    opens: 8,
    pins: 4,
    first_send: CAP,
};

fn combined(
    account: &Account,
    limits: DirectoryLimits,
) -> (CombinedDirectories<'_>, Routes<'_, 'static, 1>) {
    let mut store = CombinedDirectories::new(account, key(), limits).unwrap();
    let mut routes = Routes::new(
        account,
        key().route_scope(),
        &["root"],
        current_fence().owner,
        core::net::SocketAddr::from(([192, 0, 2, 1], 7000)),
        BootDeadline::at(seconds(90)),
    )
    .unwrap();
    assert_eq!(
        store.observe_location(
            &mut routes,
            &route_live(seconds(4)),
            Some(&WORDS),
            true,
            false
        ),
        LocationUse::Kept
    );
    (store, routes)
}

fn combined_in_request(
    account: &Account,
) -> (CombinedDirectories<'_>, Routes<'_, 'static, 1>, LiveRoute) {
    let (mut store, mut routes) = combined(account, LIMITS);
    let current = route_live(seconds(4));
    store
        .begin_request(
            &mut routes,
            account.reserve(0).unwrap(),
            RequestMode::Serving,
            &current,
        )
        .unwrap();
    assert_eq!(
        store.observe_location(&mut routes, &current, Some(&WORDS), true, false),
        LocationUse::Kept
    );
    (store, routes, current)
}

fn route_live(now: BootInstant) -> LiveRoute {
    use crate::routes::{FileRouteLink, RouteLink};
    use ironafs_time::{AwakeInstant, Doubt, Stamp, WallTime};
    let fence = current_fence();
    let end = BootDeadline::at(seconds(90));
    LiveRoute {
        sample: Some(Stamp {
            boot: now,
            awake: AwakeInstant::from_nanos(0),
            wall: WallTime::UNIX_EPOCH,
            doubt: Doubt { boot: 0, awake: 0 },
            episodes: 0,
        }),
        scope: key().route_scope(),
        owner: fence.owner,
        endpoint: fence.endpoint,
        network: 0,
        fence: fence.fence,
        location: Some(RouteLink {
            identity: fence.location,
            expires: end,
        }),
        file: Some(FileRouteLink {
            link: RouteLink {
                identity: fence.file,
                expires: end,
            },
            server: ironafs_proto::ServerUuid([1; 16]),
            peer: core::net::SocketAddr::from(([192, 0, 2, 1], 7000)),
        }),
    }
}

fn checked(status: DirectoryStatus, listing: Decision, lookup: Decision) -> CheckedDirectoryStatus {
    CheckedDirectoryStatus {
        status,
        listing,
        lookup,
    }
}

fn parent(vnode: u32, version: u64) -> DirectoryStatus {
    let mut key = key();
    key.file.vnode = Vnode(vnode);
    status(key, version)
}

fn lookup_proof(status: DirectoryStatus, current: &LiveProofs) -> RetainedProof {
    let input = directory_evidence(status, true);
    RetainedProof::new(status.key, Operation::Lookup, input, CAP, current.now).unwrap()
}

fn limit_installed_lookup(store: &mut CombinedDirectories<'_>, parent: DirectoryStatus, end: u64) {
    let mut input = directory_evidence(parent, true);
    input.status.grant_end = ironafs_time::BootDeadline::at(seconds(end));
    store.state.images[0].as_mut().unwrap().proof =
        RetainedProof::new(parent.key, Operation::Lookup, input, CAP, seconds(4)).unwrap();
}

fn fill_reply(
    status: DirectoryStatus,
    operation: Operation,
    cap: Duration,
) -> CombinedFillReply<'static> {
    let live = live(status.key);
    let input = directory_evidence(status, true);
    CombinedFillReply {
        checked: checked(status, Decision::Granted, Decision::Granted),
        length: 2,
        index: &INDEX,
        proof: RetainedProof::new(status.key, operation, input, cap, live.now).unwrap(),
        fence: live.current.fence,
        live,
    }
}

fn lookup_reply(status: DirectoryStatus) -> CombinedFillReply<'static> {
    fill_reply(status, Operation::Lookup, CAP)
}

#[track_caller]
fn stage_lookup(
    store: &mut CombinedDirectories<'_>,
    routes: &mut Routes<'_, '_, 1>,
    reply: &CombinedFillReply<'_>,
    byte: u8,
) -> ObservationUse {
    assert!(store.begin_lookup_fill(reply.checked.status, &reply.live));
    store.fresh_bytes()[..reply.length].fill(byte);
    store.stage_fill(routes, reply, reply.index.len())
}

#[track_caller]
pub(crate) fn install_lookup(
    store: &mut CombinedDirectories<'_>,
    routes: &mut Routes<'_, '_, 1>,
    reply: &CombinedFillReply<'_>,
    byte: u8,
) {
    assert_eq!(
        stage_lookup(store, routes, reply, byte),
        ObservationUse::Proceed
    );
    assert!(store.check_fill(&reply.live));
    assert!(store.settle_fill(true));
    assert!(
        store
            .test_lookup_fill()
            .0
            .iter()
            .any(|(status, _, _)| *status == reply.checked.status)
    );
}

fn observe_earlier_lookup(
    store: &mut CombinedDirectories<'_>,
    routes: &mut Routes<'_, '_, 1>,
    fence: Fence,
) -> ObservationUse {
    store.observe_status(
        routes,
        checked(parent(1, 1), Decision::Granted, Decision::Granted),
        Operation::Lookup,
        fence,
    )
}

fn installed(store: &CombinedDirectories<'_>) -> Vec<(DirectoryStatus, u64, Vec<u8>)> {
    store
        .state
        .images
        .iter()
        .flatten()
        .map(|image| (image.status, image.age, image.view().bytes().to_vec()))
        .collect()
}

#[test]
fn settlement_swaps_the_candidate_and_displaced_buffers() {
    let account = Account::new(LIMITS.bytes);
    let (mut store, mut routes) = combined(&account, LIMITS);
    let a = parent(1, 1);
    let b = parent(2, 1);
    let c = parent(3, 1);
    install_lookup(&mut store, &mut routes, &lookup_reply(a), 1);
    install_lookup(&mut store, &mut routes, &lookup_reply(b), 2);
    let original = installed(&store);
    let old_bytes = store.state.image(0).unwrap().bytes.storage.as_ptr();
    let old_index = store.state.image(0).unwrap().index.storage.as_ptr();

    let fresh_bytes = store.fresh_bytes().as_ptr();
    let fresh_index = store.staging.as_ref().unwrap().storage.as_ptr();
    assert_eq!(
        stage_lookup(&mut store, &mut routes, &lookup_reply(c), 3),
        ObservationUse::Proceed
    );
    assert_eq!(installed(&store), original);
    assert!(store.check_fill(&live(c.key)));
    assert_eq!(installed(&store), original);
    assert!(!store.settle_fill(false));
    assert_eq!(installed(&store), original);

    assert_eq!(
        stage_lookup(&mut store, &mut routes, &lookup_reply(c), 3),
        ObservationUse::Proceed
    );
    assert!(store.check_fill(&live(c.key)));
    let before = account.reserved();
    assert_eq!(before, size_of::<CombinedDirectories<'_>>() + 230_400);
    let remaining = account.reserve(account.ceiling() - before).unwrap();
    assert!(store.settle_fill(true));
    assert_eq!(account.reserved(), account.ceiling());
    assert!(!store.settle_fill(true));
    assert_eq!(
        installed(&store),
        [(c, 3, alloc::vec![3, 3]), original[1].clone()]
    );
    assert_eq!(
        store.state.image(0).unwrap().bytes.storage.as_ptr(),
        fresh_bytes
    );
    assert_eq!(store.fresh_bytes().as_ptr(), old_bytes);
    assert_eq!(
        store.state.image(0).unwrap().index.storage.as_ptr(),
        fresh_index
    );
    assert_eq!(store.staging.as_ref().unwrap().storage.as_ptr(), old_index);
    drop(remaining);
    drop(store);
    assert_eq!((account.reserved(), account.faults()), (0, 0));
}

#[test]
fn lookup_fill_protects_its_destination_through_settlement() {
    let account = Account::new(LIMITS.bytes);
    let (mut store, mut routes) = combined(&account, LIMITS);
    let original = parent(1, 1);
    let later = parent(1, 2);
    install_lookup(&mut store, &mut routes, &lookup_reply(original), 1);
    limit_installed_lookup(&mut store, original, 10);
    assert_eq!(
        stage_lookup(&mut store, &mut routes, &lookup_reply(later), 2),
        ObservationUse::Proceed
    );
    let other = parent(2, 1);
    assert!(!store.begin_lookup_fill(other, &live(other.key)));
    store.reclaim_expired(&mut routes, &route_live(seconds(10)), seconds(10));
    assert_eq!(installed(&store), [(original, 1, alloc::vec![1, 1])]);
    let mut claim = live(later.key);
    claim.now = seconds(10);
    assert!(store.check_fill(&claim));
    assert!(store.settle_fill(true));
    assert_eq!(installed(&store), [(later, 2, alloc::vec![2, 2])]);
}

#[test]
fn a_retry_or_failed_claim_cannot_install_the_candidate() {
    let account = Account::new(LIMITS.bytes);
    let (mut store, mut routes) = combined(&account, LIMITS);
    let a = parent(1, 1);
    let b = parent(2, 1);
    assert_eq!(
        stage_lookup(&mut store, &mut routes, &lookup_reply(a), 1),
        ObservationUse::Proceed
    );
    assert!(!store.settle_fill(true));
    assert_eq!(installed(&store), []);

    assert_eq!(
        stage_lookup(&mut store, &mut routes, &lookup_reply(a), 1),
        ObservationUse::Proceed
    );
    assert!(store.check_fill(&live(a.key)));
    store.fresh_bytes()[..2].fill(9);
    assert!(!store.settle_fill(true));
    assert_eq!(installed(&store), []);

    assert_eq!(
        stage_lookup(&mut store, &mut routes, &lookup_reply(b), 2),
        ObservationUse::Proceed
    );
    let mut end = live(b.key);
    end.now = BootInstant::from_nanos(30_999_999_999);
    assert!(store.check_fill(&end));
    end.now = seconds(31);
    assert!(!store.check_fill(&end));
    end.now = BootInstant::from_nanos(31_000_000_001);
    assert!(!store.check_fill(&end));
    assert!(!store.settle_fill(true));
    assert_eq!(installed(&store), []);
}

#[test]
fn comparison_workspace_is_funded_before_slot_room() {
    let fresh = size_of::<CombinedDirectories<'_>>() + LIMITS.image_bytes;
    let account = Account::new(fresh);
    let (mut store, _routes) = combined(&account, LIMITS);
    assert_eq!(store.fresh_bytes().len(), LIMITS.image_bytes);
    assert_eq!(account.reserved(), fresh);
    let first = parent(1, 1);
    assert!(!store.begin_lookup_fill(first, &live(first.key)));
    drop(store);
    assert_eq!((account.reserved(), account.faults()), (0, 0));
}

#[test]
fn staging_a_page_pins_it_only_after_the_accepted_write() {
    let account = Account::new(LIMITS.bytes);
    let (mut store, mut routes) = combined(&account, LIMITS);
    let a = parent(1, 1);
    let current = stage_listing_fill(&mut store, &mut routes, a, (CAP, CAP), [7, 7]);
    assert!(matches!(
        store.local_page_with(HANDLE, &current),
        LocalPage::Stale
    ));
    assert_eq!(store.staged_page(&current).unwrap().bytes(), &[7, 7]);
    assert!(!store.has_pin(HANDLE));
    assert!(store.check_fill(&current));
    assert!(store.settle_fill(true));
    assert!(store.has_pin(HANDLE));
    assert!(matches!(
        store.local_page_with(HANDLE, &current),
        LocalPage::Page(_)
    ));
    let mut expired = current;
    expired.now = seconds(31);
    assert!(matches!(
        store.local_page_with(HANDLE, &expired),
        LocalPage::Revalidate
    ));
    store.reclaim_expired(&mut routes, &route_live(expired.now), expired.now);
    assert_eq!(installed(&store), [(a, 1, alloc::vec![7, 7])]);
    store.release_handle(HANDLE);
    assert!(!store.has_pin(HANDLE));
    store.reclaim_expired(&mut routes, &route_live(expired.now), expired.now);
    assert_eq!(installed(&store), []);
}

#[test]
fn losing_a_comparison_while_fetching_refuses_installation() {
    let account = Account::new(LIMITS.bytes);
    let (mut store, mut routes) = combined(&account, LIMITS);
    let a = parent(1, 1);
    let b = parent(2, 1);
    install_lookup(&mut store, &mut routes, &lookup_reply(a), 1);
    install_lookup(&mut store, &mut routes, &lookup_reply(b), 2);
    limit_installed_lookup(&mut store, a, 10);
    let mut current = live(a.key);
    current.now = seconds(9);
    assert!(store.begin_lookup_fill(a, &current));
    store.reclaim_expired(&mut routes, &route_live(seconds(10)), seconds(10));
    current.now = seconds(10);
    store.fresh_bytes()[..2].fill(1);
    assert_eq!(
        store.stage_fill(
            &mut routes,
            &CombinedFillReply {
                proof: lookup_proof(a, &current),
                fence: current.current.fence,
                live: current,
                ..lookup_reply(a)
            },
            INDEX.len()
        ),
        ObservationUse::FreshOnly
    );
    assert!(!store.settle_fill(true));
}

#[test]
fn a_lower_status_removes_the_comparison_for_an_in_flight_fill() {
    let account = Account::new(LIMITS.bytes);
    let (mut store, mut routes) = combined(&account, LIMITS);
    let a = parent(1, 2);
    install_lookup(&mut store, &mut routes, &lookup_reply(a), 1);
    let current = live(a.key);
    assert!(store.begin_lookup_fill(a, &current));
    assert_eq!(
        observe_earlier_lookup(&mut store, &mut routes, current.current.fence),
        ObservationUse::FreshOnly
    );
    assert_eq!(installed(&store), []);
    store.fresh_bytes()[..2].fill(2);
    assert_eq!(
        store.stage_fill(&mut routes, &lookup_reply(a), INDEX.len()),
        ObservationUse::FreshOnly
    );
    assert_eq!(&store.fresh_bytes()[..2], &[2, 2]);
    assert!(!store.check_fill(&current));
    assert!(!store.settle_fill(true));
}

#[test]
fn kept_names_give_exact_identity_or_proven_absence() {
    let account = Account::new(LIMITS.bytes);
    let (mut store, mut routes) = combined(&account, LIMITS);
    let p = parent(1, 1);
    install_lookup(&mut store, &mut routes, &lookup_reply(p), b'a');
    let current = live(p.key);
    let name = Name::new(b"a").unwrap();
    let other = Name::new(b"A").unwrap();
    let child = FileId {
        vnode: INDEX[0].vnode,
        uniquifier: INDEX[0].uniquifier,
        ..p.key.file
    };
    assert!(
        matches!(store.kept_name_with(p.incarnation, &name, &current), NameAnswer::Found(id, end) if id == child && end == BootDeadline::at(seconds(31)))
    );
    assert!(store.check_name(p.incarnation, &name, &current));
    assert!(!store.check_name(p.incarnation, &other, &current));
    store.discard_fill();

    assert!(
        matches!(store.kept_name_with(p.incarnation, &other, &current), NameAnswer::Absent(proof, end) if proof.key() == p.key && end == BootDeadline::at(seconds(31)))
    );
    assert!(store.check_name(p.incarnation, &other, &current));
    let mut expired = current;
    expired.now = seconds(31);
    assert!(!store.check_name(p.incarnation, &other, &expired));
    store.discard_fill();
    let extension = Name::new(b"aa").unwrap();
    assert!(matches!(
        store.kept_name_with(p.incarnation, &extension, &current),
        NameAnswer::Absent(..)
    ));
}

#[test]
fn unavailable_lookup_proof_prevents_index_access() {
    use core::cell::Cell;

    let account = Account::new(LIMITS.bytes);
    let (mut store, mut routes) = combined(&account, LIMITS);
    let p = parent(1, 1);
    install_lookup(&mut store, &mut routes, &lookup_reply(p), b'a');
    let name = Name::new(b"a").unwrap();
    let accesses = Cell::new(0);
    let read = |_: &Image<'_>, _: &Name| {
        accesses.set(accesses.get() + 1);
        Ok(None)
    };
    let mut wrong = live(p.key);
    wrong.key.configuration[15] ^= 1;
    let mut expired = live(p.key);
    expired.now = seconds(31);
    for (incarnation, current) in [(2, live(p.key)), (1, wrong), (1, expired)] {
        assert!(matches!(
            store.name_with(incarnation, &name, &current, read),
            NameAnswer::AskFresh
        ));
        assert_eq!(accesses.get(), 0);
    }
    store.state.images[0].as_mut().unwrap().proof = proof(p, true);
    assert!(matches!(
        store.name_with(p.incarnation, &name, &live(p.key), read),
        NameAnswer::AskFresh
    ));
    assert_eq!(accesses.get(), 0);
    store.state.images[0].as_mut().unwrap().proof = lookup_proof(p, &live(p.key));
    store.state.images[0].as_mut().unwrap().defeated = true;
    assert!(matches!(
        store.name_with(p.incarnation, &name, &live(p.key), read),
        NameAnswer::AskFresh
    ));
    assert_eq!(accesses.get(), 0);
}

#[test]
fn a_failed_name_borrow_leaves_no_reservation() {
    let account = Account::new(LIMITS.bytes);
    let (mut store, mut routes) = combined(&account, LIMITS);
    let status = parent(1, 1);
    install_lookup(&mut store, &mut routes, &lookup_reply(status), b'a');
    let current = live(status.key);
    let name = Name::new(b"missing").unwrap();
    assert!(matches!(
        store.name_with_borrow(status.incarnation, &name, &current, || Err(VfsError::Stale)),
        Err(VfsError::Stale)
    ));
    assert!(!store.check_selection(status.incarnation, &name, &current, None));
    assert!(matches!(
        store.kept_name_with(status.incarnation, &name, &current),
        NameAnswer::Absent(..)
    ));
}

#[test]
fn a_prefix_index_cannot_make_a_name_answer() {
    let account = Account::new(LIMITS.bytes);
    let (mut store, mut routes) = combined(&account, LIMITS);
    let p = parent(1, 1);
    let current = live(p.key);
    assert!(store.begin_lookup_fill(p, &current));
    store.fresh_bytes()[..2].copy_from_slice(b"ab");
    assert_eq!(
        store.stage_fill(&mut routes, &lookup_reply(p), 2),
        ObservationUse::FreshOnly
    );
    let name = Name::new(b"b").unwrap();
    assert_eq!(store.staging.as_ref().unwrap().storage, []);
    assert!(!store.settle_fill(true));
    assert!(matches!(
        store.kept_name_with(p.incarnation, &name, &current),
        NameAnswer::AskFresh
    ));
}

#[test]
fn slice_fill_refuses_age_exhaustion_before_claim_and_uses_the_reply_fence() {
    let account = Account::new(LIMITS.bytes);
    let (mut store, mut routes) = combined(&account, LIMITS);
    let status = parent(1, 2);
    let mut reply = lookup_reply(status);
    store.state.age = u64::MAX;
    assert_eq!(
        stage_lookup(&mut store, &mut routes, &reply, b'a'),
        ObservationUse::FreshOnly
    );
    assert!(!store.fill_live(&reply.live));
    store.state.age = 0;
    install_lookup(&mut store, &mut routes, &reply, b'a');
    reply = lookup_reply(parent(1, 1));
    reply.live.current.fence = fence(true);
    assert_eq!(
        stage_lookup(&mut store, &mut routes, &reply, b'b'),
        ObservationUse::FreshOnly
    );
    assert!(store.has_location());
}

#[test]
fn a_reply_on_another_fence_cannot_install_with_live_slice_proof() {
    let account = Account::new(LIMITS.bytes);
    let (mut store, mut routes) = combined(&account, LIMITS);
    let mut reply = lookup_reply(parent(1, 1));
    reply.fence = fence(true);
    assert_eq!(
        stage_lookup(&mut store, &mut routes, &reply, b'a'),
        ObservationUse::FreshOnly
    );
    assert!(!store.fill_live(&reply.live));
}

#[test]
fn releasing_a_handle_discards_its_stage_and_leaves_other_work() {
    let account = Account::new(LIMITS.bytes);
    let (mut store, mut routes) = combined(&account, LIMITS);
    let status = parent(1, 1);
    let current = stage_listing_fill(&mut store, &mut routes, status, (CAP, CAP), *b"ab");
    store.release_handle(HandleId(2));
    assert!(store.check_fill(&current));
    store.release_handle(HANDLE);
    assert!(!store.settle_fill(true));
    assert!(!store.check_open(HANDLE, &current));
    assert!(!store.has_pin(HANDLE));
    assert!(store.has_location());
}

#[test]
fn sample_free_end_clears_work_and_defers_holder_cleanup() {
    let account = Account::new(LIMITS.bytes);
    let (mut store, mut routes, at) = combined_in_request(&account);
    let reply = lookup_reply(parent(1, 1));
    assert_eq!(
        stage_lookup(&mut store, &mut routes, &reply, b'a'),
        ObservationUse::Proceed
    );
    assert!(store.check_fill(&reply.live));
    let fresh = store.end_request(&mut routes, None).unwrap();
    assert!(routes.request().is_err());
    assert!(!store.settle_fill(true));
    assert!(store.has_location());
    assert!(store.end_request(&mut routes, Some(&at)).is_none());
    assert!(store.has_location());
    store
        .begin_request(&mut routes, fresh, RequestMode::Serving, &at)
        .unwrap();
    assert!(!store.has_location());
}

#[test]
fn combined_denial_defeats_only_its_operation_and_parent() {
    let account = Account::new(LIMITS.bytes);
    let (mut store, mut routes) = combined(&account, LIMITS);
    let a = parent(1, 1);
    let b = parent(2, 1);
    install_lookup(&mut store, &mut routes, &lookup_reply(a), b'a');
    install_lookup(&mut store, &mut routes, &lookup_reply(b), b'b');
    assert_eq!(
        store.observe_status(
            &mut routes,
            checked(a, Decision::Denied, Decision::Granted),
            Operation::ReadDirectory,
            fence(false)
        ),
        ObservationUse::Reject(VfsError::Access),
    );
    let name = Name::new(b"a").unwrap();
    assert!(matches!(
        store.kept_name_with(a.incarnation, &name, &live(a.key)),
        NameAnswer::Found(..)
    ));
    store.discard_fill();
    assert_eq!(
        store.observe_status(
            &mut routes,
            checked(a, Decision::Granted, Decision::Undecided),
            Operation::Lookup,
            fence(false)
        ),
        ObservationUse::Proceed,
    );
    assert!(matches!(
        store.kept_name_with(a.incarnation, &name, &live(a.key)),
        NameAnswer::AskFresh
    ));
    assert!(matches!(
        store.kept_name_with(b.incarnation, &name, &live(b.key)),
        NameAnswer::Absent(..)
    ));
}

#[test]
fn combined_lower_denials_preserve_access_unless_wide_suspicion_retires() {
    for (wide, result) in [
        (false, ObservationUse::Reject(VfsError::Access)),
        (true, ObservationUse::Retire),
    ] {
        let account = Account::new(LIMITS.bytes);
        let (mut store, mut routes) = combined(&account, LIMITS);
        let a = parent(1, 2);
        let b = parent(2, 2);
        install_lookup(&mut store, &mut routes, &lookup_reply(a), 1);
        install_lookup(&mut store, &mut routes, &lookup_reply(b), 2);
        let lower = parent(1, 1);
        assert_eq!(
            store.observe_status(
                &mut routes,
                checked(lower, Decision::Granted, Decision::Denied),
                Operation::Lookup,
                fence(wide)
            ),
            result
        );
        let kept = installed(&store);
        if wide {
            assert_eq!(kept, []);
            assert!(!store.state.has_location());
        } else {
            assert_eq!(kept, [(b, 2, alloc::vec![2, 2])]);
        }
    }
}

#[test]
fn a_whole_fetch_compares_both_installed_and_staged_images() {
    for staged in [false, true] {
        let account = Account::new(LIMITS.bytes);
        let (mut store, mut routes) = combined(&account, LIMITS);
        let a = parent(1, 1);
        let b = parent(2, 1);
        install_lookup(&mut store, &mut routes, &lookup_reply(a), 1);
        if staged {
            assert_eq!(
                stage_lookup(&mut store, &mut routes, &lookup_reply(b), 2),
                ObservationUse::Proceed
            );
        } else {
            install_lookup(&mut store, &mut routes, &lookup_reply(b), 2);
        }
        assert_eq!(
            store.observe_fetch(
                &mut routes,
                checked(b, Decision::Granted, Decision::Granted),
                Operation::Lookup,
                fence(true),
                &[2, 2]
            ),
            ObservationUse::Proceed
        );
        assert_eq!(
            store.observe_fetch(
                &mut routes,
                checked(b, Decision::Granted, Decision::Granted),
                Operation::Lookup,
                fence(true),
                &[7, 7]
            ),
            ObservationUse::Retire
        );
        assert_eq!(installed(&store), []);
        assert!(!store.settle_fill(true));
    }
}

#[test]
fn an_independent_listing_proof_survives_a_lookup_defeat() {
    let account = Account::new(LIMITS.bytes);
    let (mut store, mut routes) = combined(&account, LIMITS);
    let a = parent(1, 1);
    let current = begin_listing_fill(&mut store, &mut routes, a, CAP);
    store.fresh_bytes()[..2].fill(b'a');
    let reply = fill_reply(a, Operation::ReadDirectory, CAP);
    assert_eq!(
        store.stage_fill_with(
            &mut routes,
            &reply,
            INDEX.len(),
            Some(lookup_proof(a, &current))
        ),
        ObservationUse::Proceed
    );
    assert!(store.check_fill(&current));
    assert!(store.settle_fill(true));
    let name = Name::new(b"a").unwrap();
    assert!(matches!(
        store.kept_name_with(a.incarnation, &name, &current),
        NameAnswer::Found(..)
    ));
    store.discard_fill();
    assert_eq!(
        store.observe_status(
            &mut routes,
            checked(a, Decision::Granted, Decision::Denied),
            Operation::Lookup,
            fence(false)
        ),
        ObservationUse::Reject(VfsError::Access)
    );
    assert!(matches!(
        store.local_page_with(HANDLE, &current),
        LocalPage::Page(_)
    ));
    assert!(matches!(
        store.kept_name_with(a.incarnation, &name, &current),
        NameAnswer::AskFresh
    ));
}

#[test]
fn seeded_combined_names_match_slot_model_and_fixed_charge() {
    const SEED: u64 = 2194;
    let mut source = Source::from_seed(SEED);
    let account = Account::new(LIMITS.bytes);
    let (mut store, mut routes) = combined(&account, LIMITS);
    let expected_charge = size_of::<CombinedDirectories<'_>>() + 230_400;
    let mut order = Vec::<(u8, bool)>::new();
    for step in 0..512 {
        let location = format_args!("seed {SEED}, step {step}");
        let id = 1 + u8::try_from(source.u32() % 4).unwrap();
        let p = parent(u32::from(id), 1);
        let current = live(p.key);
        let hit = order.iter().position(|&(prior, _)| prior == id);
        match source.u32() % 4 {
            0 | 1 => {
                assert_eq!(
                    stage_lookup(&mut store, &mut routes, &lookup_reply(p), id),
                    ObservationUse::Proceed,
                    "{location}"
                );
                assert!(store.check_fill(&current), "{location}");
                let accepted = source.u32().is_multiple_of(2);
                assert_eq!(store.settle_fill(accepted), accepted, "{location}");
                if accepted {
                    if let Some(hit) = hit {
                        order.remove(hit);
                    } else if order.len() == 2 {
                        let victim = order.iter().position(|&(_, live)| !live).unwrap_or(0);
                        order.remove(victim);
                    }
                    order.push((id, true));
                }
            }
            2 => {
                assert_eq!(
                    store.observe_status(
                        &mut routes,
                        checked(p, Decision::Granted, Decision::Denied),
                        Operation::Lookup,
                        fence(false)
                    ),
                    ObservationUse::Reject(VfsError::Access),
                    "{location}"
                );
                if let Some(hit) = hit {
                    order[hit].1 = false;
                }
            }
            _ => {
                let name = Name::new(&[id]).unwrap();
                // The fixture uses raw nonzero octets as its exact names.
                assert_eq!(
                    matches!(
                        store.kept_name_with(p.incarnation, &name, &current),
                        NameAnswer::Found(..)
                    ),
                    hit.is_some_and(|hit| order[hit].1),
                    "{location}"
                );
            }
        }
        store.discard_fill();
        let mut actual = installed(&store);
        actual.sort_by_key(|(_, age, _)| *age);
        assert_eq!(
            actual
                .iter()
                .map(|(_, _, bytes)| bytes[0])
                .collect::<Vec<_>>(),
            order.iter().map(|&(id, _)| id).collect::<Vec<_>>(),
            "{location}"
        );
        assert_eq!(
            (account.reserved(), account.faults()),
            (expected_charge, 0),
            "{location}"
        );
    }
    drop(store);
    assert_eq!(
        (account.reserved(), account.faults()),
        (0, 0),
        "seed {SEED}"
    );
}

#[test]
fn dropping_the_last_installed_image_preserves_another_staged_proof() {
    let account = Account::new(LIMITS.bytes);
    let (mut store, mut routes, current) = combined_in_request(&account);
    let a = parent(1, 2);
    let b = parent(2, 1);
    install_lookup(&mut store, &mut routes, &lookup_reply(a), 1);
    assert_eq!(
        stage_lookup(&mut store, &mut routes, &lookup_reply(b), 2),
        ObservationUse::Proceed
    );
    assert_eq!(
        observe_earlier_lookup(&mut store, &mut routes, fence(false)),
        ObservationUse::FreshOnly
    );
    assert_eq!(installed(&store), []);
    store.reclaim_expired(&mut routes, &current, seconds(4));
    assert!(store.check_fill(&live(b.key)));
    assert!(store.settle_fill(true));
    assert_eq!(installed(&store), [(b, 2, alloc::vec![2, 2])]);
}

#[test]
fn the_active_record_outlasts_its_last_comparable_image() {
    let account = Account::new(LIMITS.bytes);
    let (mut store, mut routes, current) = combined_in_request(&account);
    let status = parent(1, 2);
    install_lookup(&mut store, &mut routes, &lookup_reply(status), 1);
    assert_eq!(
        observe_earlier_lookup(&mut store, &mut routes, fence(false)),
        ObservationUse::FreshOnly
    );
    assert_eq!(installed(&store), []);
    store.reclaim_expired(&mut routes, &current, seconds(4));

    assert_active_record_retires_then_keeps(&mut store, &mut routes, &current);
}

pub(crate) fn assert_active_record_retires_then_keeps<'a>(
    store: &mut CombinedDirectories<'a>,
    routes: &mut Routes<'a, '_, 1>,
    current: &LiveRoute,
) {
    let mut changed = WORDS;
    changed[crate::location::LOCATION_WORDS - 1] ^= 1;
    assert_eq!(
        store.observe_location(routes, current, Some(&changed), true, false),
        LocationUse::Retire
    );
    let fresh = store.end_request(routes, Some(current)).unwrap();
    store
        .begin_request(routes, fresh, RequestMode::Serving, current)
        .unwrap();
    assert_eq!(
        store.observe_location(routes, current, Some(&changed), true, false),
        LocationUse::Kept
    );
}

fn child_key(parent: CacheKey) -> CacheKey {
    CacheKey {
        file: FileId {
            vnode: INDEX[0].vnode,
            uniquifier: INDEX[0].uniquifier,
            ..parent.file
        },
        ..parent
    }
}

#[track_caller]
fn select_child(
    store: &mut CombinedDirectories<'_>,
    parent: DirectoryStatus,
    name: &Name,
    live: &LiveProofs,
) -> FileId {
    let NameAnswer::Found(child, _) = store.kept_name_with(parent.incarnation, name, live) else {
        panic!("expected a hit");
    };
    child
}

fn child_evidence() -> ProofInput {
    let mut input = evidence();
    input.entry.first_sent = seconds(4);
    input.address.first_sent = seconds(5);
    input.status.observation.first_sent = seconds(6);
    input
}

#[test]
fn a_name_claim_needs_the_selected_parent_and_its_own_child() {
    use crate::proof::Observation;
    use ironafs_time::BootDeadline;

    let account = Account::new(LIMITS.bytes);
    let (mut store, mut routes) = combined(&account, LIMITS);
    let p = parent(1, 1);
    install_lookup(&mut store, &mut routes, &lookup_reply(p), b'a');
    let name = Name::new(b"a").unwrap();
    let mut current = live(p.key);
    let child = select_child(&mut store, p, &name, &current);
    let deadline = BootDeadline::at(seconds(50));
    assert_eq!(
        store.claim_name(p.incarnation, &name, &current, deadline, false),
        Err(VfsError::Stale)
    );

    let mut input = child_evidence();
    input.address.permit_end = BootDeadline::at(seconds(19));
    let child_reply = Observation {
        first_sent: seconds(6),
        permit_end: BootDeadline::at(seconds(20)),
        ..input.status.observation
    };
    current.now = seconds(7);
    let child_status = |file| {
        checked(
            DirectoryStatus {
                key: CacheKey { file, ..p.key },
                kind: Some(ObjectKind::File),
                ..p
            },
            Decision::Undecided,
            Decision::Undecided,
        )
    };
    let wrong = FileId {
        vnode: Vnode(801),
        ..child
    };
    let mut crossed = child_reply;
    crossed.fence.count += 1;
    let refused = ObservationUse::Reject(VfsError::Stale);
    let later = Observation {
        permit_end: deadline,
        ..child_reply
    };
    for (file, observation, expected) in [
        (wrong, child_reply, refused),
        (child, crossed, refused),
        (child, child_reply, ObservationUse::Proceed),
        (child, later, refused),
    ] {
        assert_eq!(
            store.record_child(
                &mut routes,
                child_status(file),
                observation,
                Some([input.entry, input.address]),
                &current
            ),
            expected
        );
    }
    assert_eq!(
        store.claim_name(p.incarnation, &name, &current, deadline, false),
        Ok(BootDeadline::at(seconds(19)))
    );
    assert_eq!(store.test_child_location(), Some(true));
    current.now = BootInstant::from_nanos(18_999_999_999);
    assert!(
        store
            .claim_name(p.incarnation, &name, &current, deadline, false)
            .is_ok()
    );
    current.now = seconds(19);
    assert_eq!(
        store.claim_name(p.incarnation, &name, &current, deadline, false),
        Err(VfsError::Stale)
    );
    assert_eq!(
        store.claim_name(p.incarnation, &name, &current, deadline, true),
        Err(VfsError::Interrupted)
    );
    assert_eq!(
        store.claim_name(
            p.incarnation,
            &name,
            &current,
            BootDeadline::at(seconds(19)),
            true
        ),
        Err(VfsError::TimedOut)
    );
}

#[test]
fn checked_absence_claims_the_parent_alone_at_its_original_end() {
    use ironafs_time::BootDeadline;

    let account = Account::new(LIMITS.bytes);
    let (mut store, mut routes) = combined(&account, LIMITS);
    let p = parent(1, 1);
    install_lookup(&mut store, &mut routes, &lookup_reply(p), b'a');
    let missing = Name::new(b"missing").unwrap();
    let mut current = live(p.key);
    assert!(matches!(
        store.kept_name_with(p.incarnation, &missing, &current),
        NameAnswer::Absent(..)
    ));
    let deadline = BootDeadline::at(seconds(50));
    assert_eq!(
        store.record_child(
            &mut routes,
            checked(p, Decision::Granted, Decision::Granted),
            evidence().status.observation,
            None,
            &current
        ),
        ObservationUse::Reject(VfsError::Stale)
    );
    assert_eq!(
        store.claim_name(p.incarnation, &missing, &current, deadline, false),
        Ok(BootDeadline::at(seconds(31)))
    );
    current.now = seconds(31);
    assert_eq!(
        store.claim_name(p.incarnation, &missing, &current, deadline, false),
        Err(VfsError::Stale)
    );
}

#[track_caller]
fn admit_listing_open(
    store: &mut CombinedDirectories<'_>,
    routes: &mut Routes<'_, '_, 1>,
    handle: HandleId,
    status: DirectoryStatus,
    cap: Duration,
) -> LiveProofs {
    let current = live(status.key);
    assert_eq!(
        store.admit_open_with(
            handle,
            checked(status, Decision::Granted, Decision::Granted),
            routes,
            current.current.fence,
            Some(&proof_at(status, &current, false, cap)),
            &current,
        ),
        ObservationUse::Proceed
    );
    current
}

#[track_caller]
fn stage_listing_fill(
    store: &mut CombinedDirectories<'_>,
    routes: &mut Routes<'_, '_, 1>,
    status: DirectoryStatus,
    (open_cap, image_cap): (Duration, Duration),
    bytes: [u8; 2],
) -> LiveProofs {
    let current = begin_listing_fill(store, routes, status, open_cap);
    store.fresh_bytes()[..2].copy_from_slice(&bytes);
    assert_eq!(
        store.stage_fill(
            routes,
            &fill_reply(status, Operation::ReadDirectory, image_cap),
            INDEX.len()
        ),
        ObservationUse::Proceed
    );
    current
}

fn begin_listing_fill(
    store: &mut CombinedDirectories<'_>,
    routes: &mut Routes<'_, '_, 1>,
    status: DirectoryStatus,
    cap: Duration,
) -> LiveProofs {
    let live = admit_listing_open(store, routes, HANDLE, status, cap);
    assert!(store.begin_page_fill(HANDLE, &live));
    live
}

fn admit_and_fill_both(
    store: &mut CombinedDirectories<'_>,
    routes: &mut Routes<'_, '_, 1>,
    p: DirectoryStatus,
    pin: bool,
) -> LiveProofs {
    let current = admit_listing_open(store, routes, HANDLE, p, CAP);
    assert!(store.begin_lookup_fill(p, &current));
    store.fresh_bytes()[..2].fill(b'a');
    let reply = lookup_reply(p);
    assert_eq!(
        store.stage_fill_with(routes, &reply, INDEX.len(), Some(proof(p, true))),
        ObservationUse::Proceed
    );
    assert!(store.check_fill(&current));
    assert!(store.settle_fill(true));
    if pin {
        assert!(store.begin_page_reuse_with(HANDLE, &current));
        assert!(store.check_fill(&current));
        assert!(store.settle_fill(true));
    }
    current
}

#[test]
fn start_reuses_a_lookup_image_only_with_listing_and_accepted_write() {
    let account = Account::new(LIMITS.bytes);
    let (mut store, mut routes) = combined(&account, LIMITS);
    let p = parent(1, 1);
    let current = admit_and_fill_both(&mut store, &mut routes, p, false);
    let other = HandleId(2);
    admit_listing_open(&mut store, &mut routes, other, p, CAP);
    let age = store.state.image(0).unwrap().age;

    assert!(store.begin_page_reuse_with(HANDLE, &current));
    assert_eq!(store.staged_page(&current).unwrap().bytes(), b"aa");
    assert!(store.check_fill(&current));
    assert!(store.settle_fill(true));
    assert!(store.begin_page_reuse_with(other, &current));
    assert!(store.check_fill(&current));
    assert!(!store.settle_fill(false));
    assert!(matches!(
        store.local_page_with(other, &current),
        LocalPage::Stale
    ));
    assert!(matches!(
        store.local_page_with(HANDLE, &current),
        LocalPage::Page(_)
    ));
    assert_eq!(store.state.image(0).unwrap().age, age);
    let mut no_right = current;
    no_right.open_right = false;
    assert!(!store.begin_page_reuse_with(HANDLE, &no_right));
    assert!(matches!(
        store.local_page_with(HANDLE, &no_right),
        LocalPage::Revalidate
    ));

    assert_eq!(
        store.observe_status(
            &mut routes,
            checked(p, Decision::Denied, Decision::Granted),
            Operation::ReadDirectory,
            fence(false)
        ),
        ObservationUse::Reject(VfsError::Access)
    );
    // Restore only the open's own proof. The image still lacks listing.
    store.release_handle(other);
    admit_listing_open(&mut store, &mut routes, other, p, CAP);
    assert!(!store.begin_page_reuse_with(other, &current));
}

#[test]
fn revalidation_serves_one_page_with_no_renewal_even_at_eof() {
    let account = Account::new(LIMITS.bytes);
    let (mut store, mut routes) = combined(&account, LIMITS);
    let p = parent(1, 1);
    let mut current = admit_and_fill_both(&mut store, &mut routes, p, true);
    current.now = seconds(31);
    assert!(matches!(
        store.local_page_with(HANDLE, &current),
        LocalPage::Revalidate
    ));
    assert_eq!(
        store.revalidate_page(
            HANDLE,
            checked(p, Decision::Undecided, Decision::Granted),
            &mut routes,
            fence(false),
            None
        ),
        ObservationUse::Proceed
    );
    assert_eq!(
        store.revalidate_page(
            HANDLE,
            checked(p, Decision::Granted, Decision::Granted),
            &mut routes,
            fence(false),
            Some(b"aa")
        ),
        ObservationUse::Proceed
    );
    assert!(matches!(
        store.local_page_with(HANDLE, &current),
        LocalPage::Revalidate
    ));
    assert_eq!(
        store.revalidate_page(
            HANDLE,
            checked(p, Decision::Undecided, Decision::Granted),
            &mut routes,
            fence(false),
            Some(b"aa")
        ),
        ObservationUse::Reject(VfsError::Access)
    );
    assert!(matches!(
        store.local_page_with(HANDLE, &current),
        LocalPage::Revalidate
    ));

    let newer = DirectoryStatus {
        version: DataVersion(2),
        ..p
    };
    assert_eq!(
        store.revalidate_page(
            HANDLE,
            checked(newer, Decision::Granted, Decision::Granted),
            &mut routes,
            fence(false),
            None
        ),
        ObservationUse::Reject(VfsError::Stale)
    );
    assert!(matches!(
        store.local_page_with(HANDLE, &current),
        LocalPage::Stale
    ));
    assert_eq!(
        store.revalidate_page(
            HANDLE,
            checked(p, Decision::Granted, Decision::Granted),
            &mut routes,
            fence(false),
            Some(b"zz")
        ),
        ObservationUse::Retire
    );
}

#[test]
fn location_record_outlives_an_eligible_open_or_an_expired_pin() {
    let account = Account::new(LIMITS.bytes);
    let (mut store, mut routes, at) = combined_in_request(&account);
    let p = parent(1, 1);
    let _current = admit_listing_open(&mut store, &mut routes, HANDLE, p, CAP);
    drop(store.end_request(&mut routes, Some(&at)));
    assert!(store.has_location());
    store.reclaim_expired(&mut routes, &route_live(seconds(31)), seconds(31));
    assert!(!store.has_location());
    drop(store);

    let (mut store, mut routes, _) = combined_in_request(&account);
    admit_and_fill_both(&mut store, &mut routes, p, true);
    let expired = route_live(seconds(31));
    store.reclaim_expired(&mut routes, &expired, seconds(31));
    drop(store.end_request(&mut routes, Some(&expired)));
    assert!(store.has_location());
    store.release_handle(HANDLE);
    store.reclaim_expired(&mut routes, &route_live(seconds(31)), seconds(31));
    assert!(!store.has_location());
}

#[derive(Clone, Copy, Debug)]
enum StatusUse {
    Open,
    Planning,
    Data,
    Revalidation,
    Lookup,
    Fill,
}

#[test]
fn every_checked_reply_applies_both_rights() {
    use Decision::{Denied, Granted, Undecided};
    for operation in [
        StatusUse::Open,
        StatusUse::Planning,
        StatusUse::Data,
        StatusUse::Revalidation,
        StatusUse::Lookup,
        StatusUse::Fill,
    ] {
        let own = if matches!(operation, StatusUse::Lookup) {
            Operation::Lookup
        } else {
            Operation::ReadDirectory
        };
        let (listing, lookup) = if own == Operation::Lookup {
            (Denied, Granted)
        } else {
            (Granted, Denied)
        };
        for (listing, lookup) in [(Denied, Denied), (listing, lookup), (Undecided, Undecided)] {
            let account = Account::new(LIMITS.bytes);
            let (mut store, mut routes) = combined(&account, LIMITS);
            let a = parent(1, 1);
            let current = admit_and_fill_both(&mut store, &mut routes, a, true);

            let checked = checked(a, listing, lookup);
            let result = match operation {
                StatusUse::Open => store.admit_open_with(
                    HandleId(2),
                    checked,
                    &mut routes,
                    current.current.fence,
                    Some(&proof(a, false)),
                    &current,
                ),
                StatusUse::Planning | StatusUse::Lookup => {
                    store.observe_status(&mut routes, checked, own, current.current.fence)
                }
                StatusUse::Data => {
                    store.observe_fetch(&mut routes, checked, own, current.current.fence, b"aa")
                }
                StatusUse::Revalidation => store.revalidate_page(
                    HANDLE,
                    checked,
                    &mut routes,
                    current.current.fence,
                    Some(b"aa"),
                ),
                StatusUse::Fill => {
                    assert!(store.begin_page_fill(HANDLE, &current));
                    store.fresh_bytes()[..2].copy_from_slice(b"aa");
                    store.stage_fill(
                        &mut routes,
                        &CombinedFillReply {
                            checked,
                            ..fill_reply(a, Operation::ReadDirectory, CAP)
                        },
                        INDEX.len(),
                    )
                }
            };
            if matches!(operation, StatusUse::Open) {
                assert_eq!(
                    result,
                    if listing == Granted {
                        ObservationUse::Proceed
                    } else {
                        ObservationUse::Reject(VfsError::Access)
                    }
                );
            }
            assert_eq!(
                matches!(store.local_page_with(HANDLE, &current), LocalPage::Page(_)),
                listing == Granted,
                "{operation:?}: {checked:?}"
            );
            assert_eq!(
                matches!(
                    store.kept_name_with(a.incarnation, &Name::new(b"a").unwrap(), &current),
                    NameAnswer::Found(..)
                ),
                lookup == Granted,
                "{operation:?}: {checked:?}"
            );
        }
    }
}

#[test]
fn a_data_reply_cannot_install_an_independent_grant_it_refuses() {
    for decision in [Decision::Denied, Decision::Undecided] {
        let account = Account::new(LIMITS.bytes);
        let (mut store, mut routes) = combined(&account, LIMITS);
        let a = parent(1, 1);
        let current = live(a.key);
        assert!(store.begin_lookup_fill(a, &current));
        store.fresh_bytes()[..2].copy_from_slice(b"aa");
        assert_eq!(
            store.stage_fill_with(
                &mut routes,
                &CombinedFillReply {
                    checked: checked(a, decision, Decision::Granted),
                    ..lookup_reply(a)
                },
                INDEX.len(),
                Some(proof(a, true)),
            ),
            ObservationUse::Proceed
        );
        assert!(store.check_fill(&current));
        assert!(store.settle_fill(true));
        admit_listing_open(&mut store, &mut routes, HANDLE, a, CAP);
        assert!(!store.begin_page_reuse_with(HANDLE, &current));
        assert!(matches!(
            store.kept_name_with(a.incarnation, &Name::new(b"a").unwrap(), &current),
            NameAnswer::Found(..)
        ));
    }
}

#[test]
fn staged_and_local_pages_return_the_earlier_of_their_own_grants() {
    for (open_cap, image_cap) in [(6, 10), (10, 6)] {
        let account = Account::new(LIMITS.bytes);
        let (mut store, mut routes) = combined(&account, LIMITS);
        let a = parent(1, 1);
        let current = stage_listing_fill(
            &mut store,
            &mut routes,
            a,
            (
                Duration::from_secs(open_cap),
                Duration::from_secs(image_cap),
            ),
            *b"aa",
        );
        let expected = BootDeadline::at(seconds(7));
        assert_eq!(store.staged_page(&current).unwrap().end(), expected);
        assert!(store.check_fill(&current));
        assert!(store.settle_fill(true));
        let LocalPage::Page(page) = store.local_page_with(HANDLE, &current) else {
            panic!("kept page");
        };
        assert_eq!(page.end(), expected);
        assert!(store.begin_page_reuse_with(HANDLE, &current));
        assert_eq!(store.staged_page(&current).unwrap().end(), expected);
        let mut expired = current;
        expired.now = seconds(7);
        assert!(store.staged_page(&expired).is_none());
        assert!(matches!(
            store.local_page_with(HANDLE, &expired),
            LocalPage::Revalidate
        ));
    }
}

#[test]
fn a_lower_version_returns_the_funded_buffers_to_the_spare_slot() {
    let account = Account::new(LIMITS.bytes);
    let (mut store, mut routes) = combined(&account, LIMITS);
    let a = parent(1, 2);
    install_lookup(&mut store, &mut routes, &lookup_reply(a), 1);
    install_lookup(&mut store, &mut routes, &lookup_reply(parent(2, 2)), 2);
    let old = store.state.image(0).unwrap();
    let (bytes, index) = (old.bytes.storage.as_ptr(), old.index.storage.as_ptr());
    let full = account.reserve(LIMITS.bytes - account.reserved()).unwrap();
    let charge = account.reserved();
    assert_eq!(
        observe_earlier_lookup(&mut store, &mut routes, fence(false)),
        ObservationUse::FreshOnly
    );
    assert_eq!(account.reserved(), charge);
    install_lookup(&mut store, &mut routes, &lookup_reply(parent(3, 2)), 3);
    assert_eq!(store.fresh_bytes().as_ptr(), bytes);
    assert_eq!(store.staging.as_ref().unwrap().storage.as_ptr(), index);
    assert_eq!((account.reserved(), account.faults()), (charge, 0));
    drop(full);
}

#[test]
fn a_combined_cap_above_thirty_seconds_is_refused_before_funding() {
    let account = Account::new(LIMITS.bytes);
    let limits = DirectoryLimits {
        first_send: Duration::from_secs(30) + Duration::from_nanos(1),
        ..LIMITS
    };
    assert!(matches!(
        CombinedDirectories::new(&account, key(), limits),
        Err(VfsError::OutOfRange)
    ));
    assert_eq!(account.reserved(), 0);
}

#[test]
fn an_undecided_open_refuses_a_lower_version_unless_t8_retires() {
    for wide in [false, true] {
        let account = Account::new(LIMITS.bytes);
        let (mut store, mut routes) = combined(&account, LIMITS);
        let current = admit_and_fill_both(&mut store, &mut routes, parent(1, 2), false);
        let mut later = current;
        later.current.fence = fence(wide);
        assert_eq!(
            store.admit_open(
                HandleId(2),
                checked(parent(1, 1), Decision::Undecided, Decision::Granted),
                &mut routes,
                later.current.fence,
                &route_live(later.now),
                None,
            ),
            if wide {
                ObservationUse::Retire
            } else {
                ObservationUse::Reject(VfsError::Access)
            },
        );
    }
}

#[test]
fn a_fresh_child_status_defeats_its_own_kept_grants() {
    for kind in [ObjectKind::Directory, ObjectKind::File] {
        let account = Account::new(LIMITS.bytes);
        let (mut store, mut routes) = combined(&account, LIMITS);
        let p = parent(1, 1);
        let kid = status(child_key(p.key), 1);
        install_lookup(&mut store, &mut routes, &lookup_reply(p), b'a');
        install_lookup(&mut store, &mut routes, &lookup_reply(kid), b'b');
        let mut current = live(p.key);
        let child = select_child(&mut store, p, &Name::new(b"a").unwrap(), &current);
        assert_eq!(child, kid.key.file);
        let input = child_evidence();
        current.now = seconds(7);
        let lookup = if kind == ObjectKind::Directory {
            Decision::Denied
        } else {
            Decision::Granted
        };
        let status = checked(
            DirectoryStatus {
                kind: Some(kind),
                ..kid
            },
            Decision::Granted,
            lookup,
        );
        assert_eq!(
            store.record_child(
                &mut routes,
                status,
                input.status.observation,
                Some([input.entry, input.address]),
                &current
            ),
            ObservationUse::Proceed
        );
        assert!(
            store
                .claim_name(
                    p.incarnation,
                    &Name::new(b"a").unwrap(),
                    &current,
                    BootDeadline::at(seconds(80)),
                    false
                )
                .is_ok()
        );
        store.discard_fill();
        current.key = kid.key;
        assert!(matches!(
            store.kept_name_with(kid.incarnation, &Name::new(b"b").unwrap(), &current),
            NameAnswer::AskFresh
        ));
    }
}

#[test]
fn only_a_ticket_valid_child_reply_can_remove_a_pinned_comparison() {
    use crate::proof::Observation;

    let input = child_evidence();
    let reply = input.status.observation;
    let mut cases = Vec::new();
    let mut bad = reply;
    bad.fence.count += 1;
    cases.push(("count", bad));
    bad = reply;
    bad.fence.period += 1;
    cases.push(("period", bad));
    bad = reply;
    bad.ticket.owner += 1;
    cases.push(("owner", bad));
    bad = reply;
    bad.ticket.endpoint += 1;
    cases.push(("endpoint", bad));
    bad = reply;
    bad.ticket.link.connection += 1;
    cases.push(("connection", bad));
    bad = reply;
    bad.ticket.link.peer += 1;
    cases.push(("peer", bad));
    bad = reply;
    bad.ticket.link.permit += 1;
    cases.push(("permit", bad));
    bad = reply;
    bad.permit_end = BootDeadline::at(seconds(7));
    cases.push(("permit end", bad));
    bad = reply;
    bad.first_sent = seconds(8);
    cases.push(("future send", bad));
    let location = Some([input.entry, input.address]);
    let bad_entry = Observation {
        permit_end: BootDeadline::at(seconds(7)),
        ..input.entry
    };
    let bad_address = Observation {
        first_sent: seconds(3),
        ..input.address
    };
    let cases = cases
        .into_iter()
        .map(|(case, reply)| (case, reply, location))
        .chain([
            ("entry end", reply, Some([bad_entry, input.address])),
            (
                "address before entry",
                reply,
                Some([input.entry, bad_address]),
            ),
            ("missing route", reply, None),
            ("wrong child", reply, location),
        ]);
    for (case, observation, location) in cases {
        check_child_observation(case, observation, location);
    }
}

fn check_child_observation(
    case: &str,
    observation: crate::proof::Observation,
    location: Option<[crate::proof::Observation; 2]>,
) {
    let wrong_child = case == "wrong child";
    let account = Account::new(LIMITS.bytes);
    let (mut store, mut routes) = combined(&account, LIMITS);
    let p = parent(1, 1);
    let mut key = child_key(p.key);
    if wrong_child {
        key.file.vnode = Vnode(801);
    }
    let child = status(key, 2);
    install_lookup(&mut store, &mut routes, &lookup_reply(p), b'a');
    let child_live = admit_and_fill_both(&mut store, &mut routes, child, true);

    let mut current = live(p.key);
    select_child(&mut store, p, &Name::new(b"a").unwrap(), &current);
    current.now = seconds(7);
    let lower = DirectoryStatus {
        version: DataVersion(1),
        ..child
    };
    assert_eq!(
        store.record_child(
            &mut routes,
            checked(lower, Decision::Granted, Decision::Granted),
            observation,
            location,
            &current
        ),
        ObservationUse::Reject(VfsError::Stale),
        "{case}"
    );
    assert!(store.has_location(), "{case}");
    assert_eq!(
        matches!(
            store.local_page_with(
                HANDLE,
                &LiveProofs {
                    now: current.now,
                    ..child_live
                }
            ),
            LocalPage::Page(_)
        ),
        !wrong_child,
        "{case}"
    );
    assert_eq!(
        installed(&store).len(),
        if wrong_child { 1 } else { 2 },
        "{case}"
    );
}

#[test]
fn a_checked_child_cannot_claim_a_parent_from_another_incarnation() {
    let account = Account::new(LIMITS.bytes);
    let (mut store, mut routes) = combined(&account, LIMITS);
    let p = parent(1, 1);
    install_lookup(&mut store, &mut routes, &lookup_reply(p), b'a');
    let child = DirectoryStatus {
        key: child_key(p.key),
        incarnation: p.incarnation + 1,
        ..p
    };
    install_lookup(
        &mut store,
        &mut routes,
        &lookup_reply(DirectoryStatus {
            version: DataVersion(2),
            ..child
        }),
        b'b',
    );
    let name = Name::new(b"a").unwrap();
    let mut current = live(p.key);
    let file = select_child(&mut store, p, &name, &current);
    assert_eq!(file, child.key.file);
    let input = child_evidence();
    current.now = seconds(7);
    assert_eq!(
        store.record_child(
            &mut routes,
            checked(child, Decision::Granted, Decision::Granted),
            input.status.observation,
            Some([input.entry, input.address]),
            &current
        ),
        ObservationUse::Reject(VfsError::Stale)
    );
    assert_eq!(installed(&store).len(), 1);
    assert_eq!(
        store.claim_name(
            p.incarnation,
            &name,
            &current,
            BootDeadline::at(seconds(50)),
            false
        ),
        Err(VfsError::Stale)
    );
}

#[test]
fn open_claim_checks_that_the_admitted_grant_is_still_held() {
    let account = Account::new(LIMITS.bytes);
    let (mut store, mut routes) = combined(&account, LIMITS);
    let a = parent(1, 1);
    let current = live(a.key);
    assert!(!store.check_open(HANDLE, &current));
    admit_listing_open(&mut store, &mut routes, HANDLE, a, CAP);
    assert_eq!(
        store.test_open_keys().collect::<Vec<_>>(),
        [(HANDLE, a.key)]
    );
    assert!(store.check_open(HANDLE, &current));
    assert_eq!(
        store.observe_status(
            &mut routes,
            checked(a, Decision::Denied, Decision::Granted),
            Operation::ReadDirectory,
            current.current.fence
        ),
        ObservationUse::Reject(VfsError::Access)
    );
    assert!(!store.check_open(HANDLE, &current));
}

#[test]
fn a_checked_child_t8_is_the_name_requests_retirement() {
    let account = Account::new(LIMITS.bytes);
    let (mut store, mut routes) = combined(&account, LIMITS);
    let p = parent(1, 1);
    let key = child_key(p.key);
    let child = status(key, 2);
    install_lookup(&mut store, &mut routes, &lookup_reply(p), b'a');
    install_lookup(&mut store, &mut routes, &lookup_reply(child), b'b');

    let mut current = live(p.key);
    let old = store
        .state
        .images
        .iter_mut()
        .flatten()
        .find(|image| image.status == child)
        .unwrap();
    let mut proof = directory_evidence(child, true);
    let mut old_fence = current.current;
    old_fence.fence.count -= 1;
    bind_evidence(&mut proof, &old_fence, Duration::ZERO);
    old.proof = RetainedProof::new(key, Operation::Lookup, proof, CAP, current.now).unwrap();

    let name = Name::new(b"a").unwrap();
    select_child(&mut store, p, &name, &current);
    let input = child_evidence();
    current.now = seconds(7);
    assert_eq!(
        store.record_child(
            &mut routes,
            checked(status(key, 1), Decision::Granted, Decision::Denied),
            input.status.observation,
            Some([input.entry, input.address]),
            &current
        ),
        ObservationUse::Retire
    );
    assert!(!store.has_location());
}

#[test]
fn active_reclaim_keeps_the_record_for_the_next_entry() {
    let account = Account::new(LIMITS.bytes);
    let (mut store, mut routes, current) = combined_in_request(&account);
    store.reclaim_expired(&mut routes, &current, seconds(4));
    let other = [8; LOCATION_WORDS];
    assert_eq!(
        store.observe_location(&mut routes, &current, Some(&other), true, false),
        LocationUse::Retire
    );
    assert!(!store.has_location());
}

#[test]
fn releasing_the_last_open_inside_a_request_keeps_the_record_until_end() {
    let account = Account::new(LIMITS.bytes);
    let (mut store, mut routes, current) = combined_in_request(&account);
    let p = parent(1, 1);
    admit_listing_open(&mut store, &mut routes, HANDLE, p, CAP);
    store.release_handle(HANDLE);
    assert!(!store.check_open(HANDLE, &live(p.key)));
    assert!(store.has_location());
    drop(store.end_request(&mut routes, Some(&current)));
    assert!(!store.has_location());
}

#[test]
fn idle_reclaim_drops_a_record_with_no_holder() {
    let account = Account::new(LIMITS.bytes);
    let (mut store, mut routes, current) = combined_in_request(&account);
    install_lookup(&mut store, &mut routes, &lookup_reply(parent(1, 1)), b'a');
    drop(store.end_request(&mut routes, Some(&current)));
    assert!(store.has_location());
    store.reclaim_expired(&mut routes, &route_live(seconds(31)), seconds(31));
    assert_eq!(installed(&store), []);
    assert!(!store.has_location());
}

#[test]
fn close_drops_the_location_record_during_a_request() {
    let account = Account::new(LIMITS.bytes);
    let (mut store, mut routes, current) = combined_in_request(&account);
    store.close(&mut routes);
    assert!(!store.has_location());
    assert_eq!(
        routes
            .request()
            .unwrap()
            .check(&current, BootDeadline::at(seconds(90))),
        Err(VfsError::Interrupted)
    );
}
