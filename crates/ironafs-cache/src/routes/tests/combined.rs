// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Combined route and directory evidence and teardown.

use super::*;
use crate::directory::tests::install_lookup;
use crate::directory::{
    CheckedDirectoryStatus, CombinedDirectories, CombinedFillReply, DirectoryStatus, IndexRecord,
    LiveProofs, NameAnswer, ObservationUse,
};
use crate::location::{LOCATION_WORDS, LocationUse};
use crate::proof::tests::{bind_evidence, evidence, with_data};
use ironafs_proto::{DataVersion, Decision, FileId, ObjectKind, Operation, Uniquifier, Vnode};
use ironafs_vfs::Name;

// Route-only fixtures begin below the directory wrapper to isolate route rules.
fn start_combined_route_request<'r, 'a, 'names, const N: usize>(
    routes: &'r mut Routes<'a, 'names, N>,
    fresh: Reservation<'a>,
) -> Request<'r, 'a, 'names, N> {
    start_request_in(routes, fresh, RequestMode::Serving, true)
}

#[test]
fn combined_kept_dependency_uses_the_entry_handoff_fence() {
    let account = Account::new(10_000);
    let mut routes = routes(&account, 100 * SECOND);
    let mut request = start_combined_route_request(&mut routes, account.reserve(1).unwrap());
    let input = replies(ROOT, 1, SECOND);
    let original = live(SECOND);
    let serial = stage_combined_entry(&mut request, &input.entry, &original);
    let mut crossed = live(3 * SECOND);
    crossed.fence.count += 1;
    assert!(
        request
            .admit_directory(
                &input,
                &crossed,
                deadline(90 * SECOND),
                crate::location::LocationUse::Kept
            )
            .unwrap()
    );
    assert_eq!(
        request.select(
            input.entry.key,
            IdentityCheck::new(false),
            &crossed,
            deadline(90 * SECOND)
        ),
        Ok(Some(serial))
    );
    assert!(matches!(
        request.retained_route(serial, &crossed, deadline(90 * SECOND)),
        Err(VfsError::Stale)
    ));
    assert!(
        request
            .pair(input.entry.key, serial, &crossed, deadline(90 * SECOND))
            .is_ok()
    );
}

#[test]
fn combined_dependency_keeps_its_earliest_end_and_exact_serial() {
    let account = Account::new(10_000);
    let mut routes = routes(&account, 100 * SECOND);
    let mut current = live(3 * SECOND);
    let serial = install_combined_route(&account, &mut routes, &current, SECOND);
    let mut request = routes.request().unwrap();
    current.location.as_mut().unwrap().expires = deadline(8 * SECOND);
    assert!(matches!(
        request.retained_route(RouteSerial(99), &current, deadline(90 * SECOND)),
        Err(VfsError::Stale)
    ));
    let route = request
        .retained_route(serial, &current, deadline(90 * SECOND))
        .unwrap();
    assert_eq!(route.end(), deadline(8 * SECOND));
    current = live(8 * SECOND - 1);
    assert_eq!(
        request
            .retained_route(serial, &current, deadline(90 * SECOND))
            .unwrap()
            .end(),
        deadline(8 * SECOND)
    );
    current = live(8 * SECOND);
    assert!(matches!(
        request.retained_route(serial, &current, deadline(90 * SECOND)),
        Err(VfsError::Stale)
    ));
    assert!(matches!(
        request.retained_route(serial, &current, deadline(8 * SECOND)),
        Err(VfsError::TimedOut)
    ));
}

#[test]
fn a_later_request_builds_and_installs_a_proof_with_the_original_pair() {
    let account = Account::new(249 * 1024);
    let (mut dirs, mut routes) = combined_owner(&account);
    let first = live(3 * SECOND);
    let serial = keep_combined_route(&account, &mut dirs, &mut routes, &first);
    let route_key = key(ROOT);
    drop(dirs.end_request(&mut routes, &first));

    let current = live(5 * SECOND);
    let mut request = start_combined_route_request(&mut routes, account.reserve(1).unwrap());
    let token = request
        .retained_route(serial, &current, deadline(90 * SECOND))
        .unwrap();
    let (status, mut live_dir) = directory_evidence(&current, Some(token));
    let file = directory_file_proof(&live_dir, deadline(9 * SECOND));
    let early = request
        .bind_retained(
            route_key,
            serial,
            &current,
            deadline(90 * SECOND),
            FileProofInput {
                first_send_cap: Duration::from_secs(5),
                ..file
            },
        )
        .unwrap();
    assert_eq!(early.expires(), deadline(6 * SECOND));
    let proof = request
        .bind_retained(route_key, serial, &current, deadline(90 * SECOND), file)
        .unwrap();
    assert_eq!(proof.expires(), deadline(9 * SECOND));
    let mut shortened = current;
    shortened.file.as_mut().unwrap().link.expires = deadline(8 * SECOND);
    assert_eq!(
        request
            .bind_retained(route_key, serial, &shortened, deadline(90 * SECOND), file)
            .unwrap()
            .expires(),
        deadline(8 * SECOND),
    );
    live_dir.current.route = Some(
        request
            .retained_route(serial, &shortened, deadline(90 * SECOND))
            .unwrap(),
    );
    stage_image(
        &mut dirs,
        &mut routes,
        status,
        live_dir,
        &proof,
        &CHILD_INDEX,
        b'a',
    );
    let name = Name::new(b"a").unwrap();
    let child = child_file(status);
    assert!(matches!(
        dirs.kept_name(status.incarnation, &name, &live_dir),
        NameAnswer::Found(id, end) if id == child && end == deadline(8 * SECOND)
    ));

    let fresh = dirs.end_request(&mut routes, &shortened).unwrap();
    let mut request = start_combined_route_request(&mut routes, fresh);
    let edge = live(8 * SECOND - 1);
    assert_eq!(
        request
            .retained_route(serial, &edge, deadline(90 * SECOND))
            .unwrap()
            .end(),
        deadline(8 * SECOND)
    );
    drop(dirs.end_request(&mut routes, &edge));
    let at_end = live(8 * SECOND);
    let mut request = start_combined_route_request(&mut routes, account.reserve(1).unwrap());
    assert!(matches!(
        request.retained_route(serial, &at_end, deadline(90 * SECOND)),
        Err(VfsError::Stale)
    ));
    let (_, live_dir) = directory_evidence(&at_end, None);
    assert!(matches!(
        dirs.kept_name(status.incarnation, &name, &live_dir),
        NameAnswer::AskFresh
    ));
}

#[test]
fn an_expired_parent_refuses_a_claim_while_the_child_still_lives() {
    let account = Account::new(249 * 1024);
    let (mut dirs, mut routes) = combined_owner(&account);
    let mut later = live(5 * SECOND);
    let serial = keep_combined_route(&account, &mut dirs, &mut routes, &later);

    let (status, mut child_live, file, proof) =
        bind_lookup_slot(&mut routes, &later, serial, deadline(9 * SECOND));
    stage_image(
        &mut dirs,
        &mut routes,
        status,
        child_live,
        &proof,
        &CHILD_INDEX,
        b'a',
    );
    let name = Name::new(b"a").unwrap();
    assert!(matches!(
        dirs.kept_name(status.incarnation, &name, &child_live),
        NameAnswer::Found(..)
    ));
    let child_status = Observation {
        ticket: TicketIdentity {
            call: 53,
            ..file.status.observation.ticket
        },
        ..file.status.observation
    };
    assert_eq!(
        dirs.record_child(
            &mut routes,
            undecided_child(status),
            child_status,
            None,
            &child_live
        ),
        ObservationUse::Proceed
    );
    let mut request = routes.request().unwrap();
    for (now, expected) in [
        (9 * SECOND - 1, Ok(deadline(9 * SECOND))),
        (9 * SECOND, Err(VfsError::Stale)),
    ] {
        later = live(now);
        child_live.now = later.sample.unwrap().boot;
        child_live.current.route = Some(
            request
                .retained_route(serial, &later, deadline(90 * SECOND))
                .unwrap(),
        );
        assert!(
            child_status
                .live_end(&child_live.current, child_live.now, AGE, true)
                .is_some()
        );
        assert_eq!(
            dirs.claim_name(
                status.incarnation,
                &name,
                &child_live,
                deadline(90 * SECOND),
                false
            ),
            expected
        );
    }
}

#[test]
fn an_installed_route_bound_image_refuses_a_replaced_serial() {
    let account = Account::new(249 * 1024);
    let (mut dirs, mut routes) = combined_owner(&account);
    let current = live(4 * SECOND);
    let serial = keep_combined_route(&account, &mut dirs, &mut routes, &current);

    let (status, live_dir, _, proof) =
        bind_lookup_slot(&mut routes, &current, serial, deadline(90 * SECOND));
    stage_image(&mut dirs, &mut routes, status, live_dir, &proof, &[], b'a');
    let name = Name::new(b"a").unwrap();
    assert!(matches!(
        dirs.kept_name(status.incarnation, &name, &live_dir),
        NameAnswer::Absent(..)
    ));
    drop(dirs.end_request(&mut routes, &current));

    let later = live(8 * SECOND);
    let replacement = install_combined_route(&account, &mut routes, &later, 6 * SECOND);
    let mut request = routes.request().unwrap();
    assert_ne!(replacement, serial);
    assert!(matches!(
        request.retained_route(serial, &later, deadline(90 * SECOND)),
        Err(VfsError::Stale)
    ));
    let token = request
        .retained_route(replacement, &later, deadline(90 * SECOND))
        .unwrap();
    let (_, live_dir) = directory_evidence(&later, Some(token));
    assert!(matches!(
        dirs.kept_name(status.incarnation, &name, &live_dir),
        NameAnswer::AskFresh
    ));
}

#[test]
fn a_selected_child_route_only_needs_to_be_live_at_handoff() {
    let account = Account::new(249 * 1024);
    let (mut dirs, mut routes) = combined_owner(&account);
    let current = live(28 * SECOND);
    let serial = keep_combined_route(&account, &mut dirs, &mut routes, &current);

    let (status, live_dir, file, proof) =
        bind_lookup_slot(&mut routes, &current, serial, deadline(90 * SECOND));
    stage_image(
        &mut dirs,
        &mut routes,
        status,
        live_dir,
        &proof,
        &CHILD_INDEX,
        b'a',
    );
    let name = Name::new(b"a").unwrap();
    assert!(matches!(
        dirs.kept_name(status.incarnation, &name, &live_dir),
        NameAnswer::Found(..)
    ));
    assert_eq!(
        select_combined_root(&mut dirs, &mut routes, &current),
        Ok(Some(serial))
    );

    let later = live(28 * SECOND + 1);
    let mut request = routes.request().unwrap();
    let token = request
        .retained_route(serial, &later, deadline(90 * SECOND))
        .unwrap();
    let (_, live_dir) = directory_evidence(&later, Some(token));
    assert_eq!(
        dirs.record_child(
            &mut routes,
            undecided_child(status),
            Observation {
                first_sent: live_dir.now,
                ..file.status.observation
            },
            None,
            &live_dir
        ),
        ObservationUse::Proceed
    );
    assert_eq!(
        dirs.claim_name(
            status.incarnation,
            &name,
            &live_dir,
            deadline(90 * SECOND),
            false
        ),
        Ok(deadline(31 * SECOND))
    );
}

fn combined_owner(
    account: &Account,
) -> (
    crate::directory::CombinedDirectories<'_>,
    Routes<'_, 'static, 1>,
) {
    use crate::directory::{CombinedDirectories, DirectoryLimits};
    let scope = scope();
    let key = directory_key(scope, Vnode(1), Uniquifier(1));
    let directories = CombinedDirectories::new(
        account,
        key,
        DirectoryLimits {
            bytes: 249 * 1024,
            image_bytes: 64,
            records: 4,
            images: 2,
            opens: 2,
            pins: 2,
            first_send: AGE,
        },
    )
    .unwrap();
    let routes = Routes::new(account, scope, &[ROOT], 10, PEER, deadline(90 * SECOND)).unwrap();
    (directories, routes)
}

#[test]
fn a_bare_route_holds_the_raw_record_even_after_a_count_advance() {
    let account = Account::new(249 * 1024);
    let (mut dirs, mut routes) = combined_owner(&account);
    let current = live(3 * SECOND);
    keep_combined_route(&account, &mut dirs, &mut routes, &current);

    assert!(dirs.end_request(&mut routes, &current).is_some());
    assert!(matches!(routes.request(), Err(VfsError::Stale)));

    let mut later = live(4 * SECOND);
    later.fence.count += 1;
    dirs.end_request(&mut routes, &later);
    assert!(dirs.has_location());
    later = live(31 * SECOND);
    dirs.end_request(&mut routes, &later);
    assert!(!dirs.has_location());
}

#[test]
fn checked_location_difference_retires_the_route_before_any_settlement() {
    let account = Account::new(249 * 1024);
    let (mut dirs, mut routes) = combined_owner(&account);
    let mut changed = [7; LOCATION_WORDS];
    changed[LOCATION_WORDS - 1] ^= 1;
    let input = replies(ROOT, 1, SECOND);
    let current = live(3 * SECOND);
    keep_combined_route(&account, &mut dirs, &mut routes, &current);

    let mut request = routes.request().unwrap();
    assert!(
        request
            .select(
                input.entry.key,
                IdentityCheck::new(false),
                &current,
                deadline(90 * SECOND)
            )
            .unwrap()
            .is_some()
    );
    assert!(request.stage());
    assert_eq!(
        dirs.observe_location(&mut routes, &current, Some(&changed), false, false),
        LocationUse::Retire
    );
    assert!(!dirs.has_location());
    let mut request = routes.request().unwrap();
    assert!(!request.stage());
    assert_eq!(
        request.check(&current, deadline(90 * SECOND)),
        Err(VfsError::Stale)
    );
    assert_eq!(
        dirs.observe_location(&mut routes, &current, Some(&changed), true, false),
        LocationUse::Fresh
    );
    drop(dirs.end_request(&mut routes, &current));

    let mut request = start_combined_route_request(&mut routes, account.reserve(1).unwrap());
    assert_eq!(
        request.select(
            key(ROOT),
            IdentityCheck::new(false),
            &current,
            deadline(90 * SECOND)
        ),
        Ok(None)
    );
    assert_eq!(
        dirs.observe_location(&mut routes, &current, Some(&changed), true, false),
        LocationUse::Kept
    );
}

#[test]
fn combined_route_admission_requires_the_checked_location_record() {
    use crate::location::LocationUse;
    let account = Account::new(249 * 1024);
    let (_, mut routes) = combined_owner(&account);
    let input = replies(ROOT, 1, SECOND);
    let current = live(3 * SECOND);
    let mut request = start_combined_route_request(&mut routes, account.reserve(1).unwrap());
    stage_combined_entry(&mut request, &input.entry, &current);
    assert!(
        !request
            .admit_directory(&input, &current, deadline(90 * SECOND), LocationUse::Fresh)
            .unwrap()
    );
    assert_eq!(
        request.select(
            key(ROOT),
            IdentityCheck::new(false),
            &current,
            deadline(90 * SECOND)
        ),
        Ok(None)
    );
}

#[test]
fn t7_and_t8_retire_the_route_in_the_finding_request() {
    for lower in [false, true] {
        let account = Account::new(249 * 1024);
        let (mut dirs, mut routes) = combined_owner(&account);
        let current = live(4 * SECOND);
        keep_combined_route(&account, &mut dirs, &mut routes, &current);

        let status = install_combined_test_image(&mut dirs, &mut routes, &current);
        let mut later = live(5 * SECOND);
        let result = if lower {
            later.fence.count += 1;
            dirs.observe_status(
                &mut routes,
                CheckedDirectoryStatus {
                    status: DirectoryStatus {
                        version: DataVersion(0),
                        ..status
                    },
                    listing: Decision::Granted,
                    lookup: Decision::Denied,
                },
                Operation::Lookup,
                later.fence,
            )
        } else {
            dirs.observe_fetch(
                &mut routes,
                allowed_directory(status),
                Operation::Lookup,
                later.fence,
                &[8, 8],
            )
        };
        assert_eq!(result, ObservationUse::Retire);
        if lower {
            assert_eq!(
                routes
                    .request()
                    .unwrap()
                    .check(&later, deadline(90 * SECOND)),
                Err(VfsError::Stale)
            );
        }
        assert!(!dirs.settle_fill(false));
        assert!(!dirs.has_location());
        let fresh = dirs.end_request(&mut routes, &later).unwrap();
        let mut next = start_combined_route_request(&mut routes, fresh);
        assert_eq!(
            next.select(
                key(ROOT),
                IdentityCheck::new(false),
                &later,
                deadline(90 * SECOND)
            ),
            Ok(None)
        );
    }
}

fn select_combined_root(
    dirs: &mut CombinedDirectories<'_>,
    routes: &mut Routes<'_, '_, 1>,
    live: &LiveRoute,
) -> Result<Option<RouteSerial>, RouteError> {
    dirs.select_route(
        routes,
        key(ROOT),
        IdentityCheck::new(false),
        live,
        deadline(90 * SECOND),
    )
}

fn keep_combined_route<'a>(
    account: &'a Account,
    dirs: &mut CombinedDirectories<'_>,
    routes: &mut Routes<'a, '_, 1>,
    current: &LiveRoute,
) -> RouteSerial {
    assert_eq!(
        dirs.observe_location(routes, current, Some(&[7; LOCATION_WORDS]), true, false),
        LocationUse::Kept
    );
    install_combined_route(account, routes, current, SECOND)
}

#[track_caller]
fn stage_combined_entry<const N: usize>(
    request: &mut Request<'_, '_, '_, N>,
    entry: &Entry<'_>,
    live: &LiveRoute,
) -> RouteSerial {
    assert!(request.stage());
    request
        .first_send_with_fence(entry.key, &entry.call, live)
        .unwrap()
        .unwrap()
}

fn install_combined_route<'a, const N: usize>(
    account: &'a Account,
    routes: &mut Routes<'a, '_, N>,
    current: &LiveRoute,
    sent: u64,
) -> RouteSerial {
    let input = replies(ROOT, 1, sent);
    let mut request = start_combined_route_request(routes, account.reserve(1).unwrap());
    let serial = stage_combined_entry(&mut request, &input.entry, current);
    assert!(
        request
            .admit_directory(&input, current, deadline(90 * SECOND), LocationUse::Kept)
            .unwrap()
    );
    serial
}

fn directory_key(scope: RouteScope, vnode: Vnode, uniquifier: Uniquifier) -> CacheKey {
    CacheKey {
        context: scope.context,
        credential: scope.credential,
        binding: scope.binding,
        cell: scope.cell.cell,
        protocol: scope.cell.protocol,
        configuration: scope.cell.configuration,
        security: scope.security,
        file: FileId {
            volume: VolumeId(1),
            vnode,
            uniquifier,
        },
    }
}

fn directory_evidence(
    current: &LiveRoute,
    route: Option<RetainedRoute>,
) -> (DirectoryStatus, LiveProofs) {
    let location = current.location.unwrap().identity;
    let file = current.file.unwrap().link.identity;
    let key = directory_key(current.scope, Vnode(2), Uniquifier(9));
    let live_dir = LiveProofs {
        key,
        current: LiveFence {
            fence: current.fence,
            owner: current.owner,
            endpoint: current.endpoint,
            location,
            file,
            route,
        },
        now: current.sample.unwrap().boot,
        open_right: true,
    };
    let status = DirectoryStatus {
        key,
        incarnation: 1,
        kind: Some(ObjectKind::Directory),
        extent: 2,
        version: DataVersion(1),
    };
    (status, live_dir)
}

const CHILD_INDEX: [IndexRecord; 1] = [IndexRecord {
    offset: 0,
    length: 1,
    vnode: Vnode(3),
    uniquifier: Uniquifier(4),
}];

fn child_file(status: DirectoryStatus) -> FileId {
    FileId {
        vnode: CHILD_INDEX[0].vnode,
        uniquifier: CHILD_INDEX[0].uniquifier,
        ..status.key.file
    }
}

fn child_directory(parent: DirectoryStatus) -> DirectoryStatus {
    DirectoryStatus {
        key: CacheKey {
            file: child_file(parent),
            ..parent.key
        },
        ..parent
    }
}

fn undecided_child(parent: DirectoryStatus) -> CheckedDirectoryStatus {
    CheckedDirectoryStatus {
        status: child_directory(parent),
        listing: Decision::Undecided,
        lookup: Decision::Undecided,
    }
}

fn directory_file_proof(live: &LiveProofs, grant_end: BootDeadline) -> FileProofInput {
    let mut input = with_data(evidence());
    input.status.grant_end = grant_end;
    input.status.observation = Observation {
        first_sent: live.now,
        fence: live.current.fence,
        ticket: TicketIdentity {
            call: 51,
            owner: live.current.owner,
            endpoint: live.current.endpoint,
            link: live.current.file,
        },
        permit_end: deadline(90 * SECOND),
    };
    input.data.as_mut().unwrap().observation = Observation {
        ticket: TicketIdentity {
            call: 52,
            ..input.status.observation.ticket
        },
        ..input.status.observation
    };
    FileProofInput {
        key: live.key,
        operation: Operation::Lookup,
        status: input.status,
        data: input.data,
        run_end: None,
        first_send_cap: AGE,
    }
}

fn install_combined_test_image(
    dirs: &mut CombinedDirectories<'_>,
    routes: &mut Routes<'_, '_, 1>,
    current: &LiveRoute,
) -> DirectoryStatus {
    let (status, live_dir) = directory_evidence(current, None);
    let proof = fresh_image_proof(&live_dir);
    stage_image(dirs, routes, status, live_dir, &proof, &[], 7);
    status
}

fn fresh_image_proof(live_dir: &LiveProofs) -> RetainedProof {
    fresh_directory_proof(live_dir, Operation::Lookup, true)
}

fn fresh_directory_proof(live_dir: &LiveProofs, operation: Operation, data: bool) -> RetainedProof {
    let mut sent = with_data(evidence());
    bind_evidence(&mut sent, &live_dir.current, Duration::ZERO);
    if !data {
        sent.data = None;
    }
    RetainedProof::new(live_dir.key, operation, sent, AGE, live_dir.now).unwrap()
}

fn stage_image(
    dirs: &mut CombinedDirectories<'_>,
    routes: &mut Routes<'_, '_, 1>,
    status: DirectoryStatus,
    live: LiveProofs,
    proof: &RetainedProof,
    index: &[IndexRecord],
    byte: u8,
) {
    install_lookup(
        dirs,
        routes,
        &CombinedFillReply {
            checked: allowed_directory(status),
            length: 2,
            index,
            proof: *proof,
            live,
        },
        byte,
    );
}

#[test]
fn a_live_borrowed_route_cannot_observe_a_child_past_its_first_send_cap() {
    use crate::directory::LocalPage;
    use ironafs_vfs::HandleId;

    let account = Account::new(249 * 1024);
    let (mut dirs, mut routes) = combined_owner(&account);
    let current = live(4 * SECOND);
    let serial = keep_combined_route(&account, &mut dirs, &mut routes, &current);

    let (parent, parent_live) = directory_evidence(&current, None);
    stage_image(
        &mut dirs,
        &mut routes,
        parent,
        parent_live,
        &fresh_image_proof(&parent_live),
        &CHILD_INDEX,
        b'a',
    );
    let child = child_directory(parent);
    let child_live = LiveProofs {
        key: child.key,
        ..parent_live
    };
    let allowed = allowed_directory(child);
    let handle = HandleId(1);
    let operation = Operation::ReadDirectory;
    stage_listing_image(
        &mut dirs,
        &mut routes,
        handle,
        &fresh_directory_proof(&child_live, operation, false),
        &CombinedFillReply {
            checked: allowed,
            length: 2,
            index: &[],
            proof: fresh_directory_proof(&child_live, operation, true),
            live: child_live,
        },
        None,
    );
    assert!(matches!(
        dirs.kept_name(parent.incarnation, &Name::new(b"a").unwrap(), &parent_live),
        NameAnswer::Found(..)
    ));

    let end = live(30 * SECOND);
    let route = routes
        .request()
        .unwrap()
        .retained_route(serial, &end, deadline(90 * SECOND))
        .unwrap();
    let (_, parent_live) = directory_evidence(&end, Some(route));
    let status = Observation {
        first_sent: BootInstant::from_nanos(0),
        ..directory_file_proof(&parent_live, deadline(90 * SECOND))
            .status
            .observation
    };
    assert_eq!(
        dirs.record_child(
            &mut routes,
            CheckedDirectoryStatus {
                listing: Decision::Denied,
                ..allowed
            },
            status,
            None,
            &parent_live
        ),
        ObservationUse::Reject(VfsError::Stale)
    );
    assert!(matches!(
        dirs.local_page(
            handle,
            &LiveProofs {
                now: parent_live.now,
                ..child_live
            }
        ),
        LocalPage::Page(_)
    ));
}

fn allowed_directory(status: DirectoryStatus) -> CheckedDirectoryStatus {
    CheckedDirectoryStatus {
        status,
        listing: Decision::Granted,
        lookup: Decision::Granted,
    }
}

fn stage_listing_image(
    dirs: &mut CombinedDirectories<'_>,
    routes: &mut Routes<'_, '_, 1>,
    handle: ironafs_vfs::HandleId,
    open: &RetainedProof,
    reply: &CombinedFillReply<'_>,
    other: Option<&RetainedProof>,
) {
    assert_eq!(
        dirs.admit_open(handle, reply.checked, routes, Some(*open), &reply.live),
        ObservationUse::Proceed
    );
    assert!(dirs.begin_page_fill(handle, &reply.live));
    dirs.fresh_bytes()[..reply.length].fill(b'b');
    assert_eq!(
        dirs.stage_fill_with(routes, reply, reply.index.len(), other.copied()),
        ObservationUse::Proceed
    );
    assert!(dirs.check_fill(&reply.live));
    assert!(dirs.settle_fill(true));
}

fn bind_lookup_slot(
    routes: &mut Routes<'_, '_, 1>,
    current: &LiveRoute,
    serial: RouteSerial,
    grant_end: BootDeadline,
) -> (DirectoryStatus, LiveProofs, FileProofInput, RetainedProof) {
    let mut request = routes.request().unwrap();
    let cutoff = deadline(90 * SECOND);
    let token = request.retained_route(serial, current, cutoff).unwrap();
    let (status, live) = directory_evidence(current, Some(token));
    let file = directory_file_proof(&live, grant_end);
    let proof = request
        .bind_retained(key(ROOT), serial, current, cutoff, file)
        .unwrap();
    (status, live, file, proof)
}

fn install_route_bound_slot(
    dirs: &mut CombinedDirectories<'_>,
    routes: &mut Routes<'_, '_, 1>,
    current: &LiveRoute,
    serial: RouteSerial,
    supplemental: bool,
) {
    let deadline = deadline(90 * SECOND);
    let (status, live, file, lookup) = bind_lookup_slot(routes, current, serial, deadline);
    if !supplemental {
        stage_image(dirs, routes, status, live, &lookup, &[], b'a');
        return;
    }
    let mut request = routes.request().unwrap();
    let file = FileProofInput {
        operation: Operation::ReadDirectory,
        ..file
    };
    let open = request
        .bind_retained(
            key(ROOT),
            serial,
            current,
            deadline,
            FileProofInput { data: None, ..file },
        )
        .unwrap();
    let image = request
        .bind_retained(key(ROOT), serial, current, deadline, file)
        .unwrap();
    let handle = ironafs_vfs::HandleId(1);
    let checked = allowed_directory(status);
    stage_listing_image(
        dirs,
        routes,
        handle,
        &open,
        &CombinedFillReply {
            checked,
            length: 2,
            index: &[],
            proof: image,
            live,
        },
        Some(&lookup),
    );
    dirs.release(handle, routes, current);
    assert_eq!(
        dirs.observe_status(
            routes,
            CheckedDirectoryStatus {
                listing: Decision::Denied,
                ..checked
            },
            Operation::Lookup,
            current.fence
        ),
        ObservationUse::Proceed
    );
}

#[test]
fn fresh_fill_orders_route_bound_images_by_their_own_proofs() {
    for (defeat_fresh, supplemental) in [(true, false), (false, false), (true, true)] {
        let account = Account::new(249 * 1024);
        let (mut dirs, mut routes) = combined_owner(&account);
        let current = live(4 * SECOND);
        let serial = keep_combined_route(&account, &mut dirs, &mut routes, &current);

        let (bound, mut fresh_live) = directory_evidence(&current, None);
        let mut fresh = bound;
        fresh.key.file.vnode = Vnode(8);
        fresh_live.key = fresh.key;
        let install_fresh = |dirs: &mut CombinedDirectories<'_>, routes: &mut Routes<'_, '_, 1>| {
            stage_image(
                dirs,
                routes,
                fresh,
                fresh_live,
                &fresh_image_proof(&fresh_live),
                &[],
                b'b',
            );
        };

        if !defeat_fresh {
            install_fresh(&mut dirs, &mut routes);
        }
        install_route_bound_slot(&mut dirs, &mut routes, &current, serial, supplemental);
        if defeat_fresh {
            install_fresh(&mut dirs, &mut routes);
            dirs.observe_status(
                &mut routes,
                CheckedDirectoryStatus {
                    lookup: Decision::Denied,
                    ..allowed_directory(fresh)
                },
                Operation::Lookup,
                current.fence,
            );
        }
        drop(dirs.end_request(&mut routes, &current));

        let near = live(29 * SECOND);
        dirs.begin_request(
            &mut routes,
            account.reserve(1).unwrap(),
            RequestMode::Serving,
            &near,
        )
        .unwrap();
        assert_eq!(
            select_combined_root(&mut dirs, &mut routes, &near),
            Ok(None)
        );
        let mut candidate = fresh;
        candidate.key.file.vnode = Vnode(9);
        let candidate_live = LiveProofs {
            key: candidate.key,
            now: near.sample.unwrap().boot,
            ..fresh_live
        };
        stage_image(
            &mut dirs,
            &mut routes,
            candidate,
            candidate_live,
            &fresh_image_proof(&candidate_live),
            &[],
            b'c',
        );

        let token = routes
            .request()
            .unwrap()
            .retained_route(serial, &near, deadline(90 * SECOND))
            .unwrap();
        let (_, bound_live) = directory_evidence(&near, Some(token));
        let name = Name::new(b"a").unwrap();
        assert!(
            matches!(
                dirs.kept_name(bound.incarnation, &name, &bound_live),
                NameAnswer::Absent(..)
            ),
            "defeated fresh: {defeat_fresh}, supplemental: {supplemental}"
        );
    }
}

#[test]
fn checking_an_old_dependency_does_not_select_it_for_a_new_child() {
    let account = Account::new(10_000);
    let mut routes = routes(&account, 100 * SECOND);
    let current = live(4 * SECOND);
    let serial = install_combined_route(&account, &mut routes, &current, SECOND);
    let mut request = routes.request().unwrap();
    let near = live(29 * SECOND);
    assert!(
        request
            .retained_route(serial, &near, deadline(90 * SECOND))
            .is_ok()
    );
    assert_eq!(
        request.select(
            key(ROOT),
            IdentityCheck::new(false),
            &near,
            deadline(90 * SECOND)
        ),
        Ok(None)
    );
}

#[test]
fn a_recorded_id_difference_on_a_borrowed_hit_retires_both_stores() {
    let account = Account::new(249 * 1024);
    let (mut dirs, mut routes) = combined_owner(&account);
    let current = live(4 * SECOND);
    let serial = keep_combined_route(&account, &mut dirs, &mut routes, &current);

    let status = install_combined_test_image(&mut dirs, &mut routes, &current);
    let (_, dir_live) = directory_evidence(&current, None);
    assert!(matches!(
        dirs.kept_name(status.incarnation, &Name::new(b"miss").unwrap(), &dir_live),
        NameAnswer::Absent(..)
    ));
    assert_eq!(
        select_combined_root(&mut dirs, &mut routes, &current),
        Ok(Some(serial))
    );
    let different = IdentityCheck {
        recorded: &[VolumeId(99)],
        ..IdentityCheck::new(false)
    };
    assert_eq!(
        dirs.select_route(
            &mut routes,
            key(ROOT),
            different,
            &current,
            deadline(90 * SECOND)
        ),
        Err(RouteError::Identity(IdentityRefusal::Recorded))
    );
    assert!(!dirs.has_location());
    assert!(matches!(
        dirs.kept_name(status.incarnation, &Name::new(b"miss").unwrap(), &dir_live),
        NameAnswer::AskFresh
    ));
    assert_eq!(
        routes
            .request()
            .unwrap()
            .check(&current, deadline(90 * SECOND)),
        Ok(deadline(31 * SECOND))
    );
    let fresh = dirs.end_request(&mut routes, &current).unwrap();
    start_combined_route_request(&mut routes, fresh);
    assert_eq!(
        select_combined_root(&mut dirs, &mut routes, &current),
        Ok(None)
    );
}

#[test]
fn an_expired_route_cannot_leave_a_record_for_the_next_entry_comparison() {
    for reap in [false, true] {
        let account = Account::new(249 * 1024);
        let (mut dirs, mut routes) = combined_owner(&account);
        let current = live(4 * SECOND);
        dirs.begin_request(
            &mut routes,
            account.reserve(1).unwrap(),
            RequestMode::Serving,
            &current,
        )
        .unwrap();
        let record = dirs.observe_location(
            &mut routes,
            &current,
            Some(&[7; LOCATION_WORDS]),
            true,
            false,
        );
        assert_eq!(record, LocationUse::Kept);
        let mut request = routes.request().unwrap();
        let replies = replies(ROOT, 1, SECOND);
        stage_combined_entry(&mut request, &replies.entry, &current);
        assert!(
            request
                .admit_directory(&replies, &current, deadline(90 * SECOND), record)
                .unwrap()
        );
        let fresh = dirs.end_request(&mut routes, &current).unwrap();
        assert!(dirs.has_location());
        let expired = live(31 * SECOND);
        if reap {
            routes.reap(&expired);
        }
        dirs.begin_request(&mut routes, fresh, RequestMode::Serving, &expired)
            .unwrap();
        assert!(!dirs.has_location());
        assert_eq!(
            dirs.observe_location(
                &mut routes,
                &expired,
                Some(&[8; LOCATION_WORDS]),
                true,
                false
            ),
            LocationUse::Kept
        );
        assert_eq!(
            dirs.observe_location(
                &mut routes,
                &expired,
                Some(&[9; LOCATION_WORDS]),
                true,
                false
            ),
            LocationUse::Retire
        );
    }
}

#[test]
fn new_route_work_respects_an_earlier_request_bound() {
    let account = Account::new(249 * 1024);
    let (_, mut routes) = combined_owner(&account);
    let current = live(10 * SECOND);
    let serial = install_combined_route(&account, &mut routes, &current, SECOND);
    let mut request = routes.request().unwrap();
    request.active.end = Some(deadline(12 * SECOND));
    assert_eq!(
        request
            .retained_route(serial, &current, deadline(90 * SECOND))
            .unwrap()
            .end(),
        deadline(12 * SECOND)
    );
    assert_eq!(
        request.select(
            key(ROOT),
            IdentityCheck::new(false),
            &current,
            deadline(90 * SECOND)
        ),
        Ok(None)
    );
}

#[test]
fn binding_refuses_wrong_scope_volume_and_out_of_order_file_statuses() {
    let account = Account::new(249 * 1024);
    let (_, mut routes) = combined_owner(&account);
    let current = live(5 * SECOND);
    let serial = install_combined_route(&account, &mut routes, &current, SECOND);
    let mut request = routes.request().unwrap();
    let (_, live_dir) = directory_evidence(&current, None);
    let file = directory_file_proof(&live_dir, deadline(90 * SECOND));
    let mut scope = file;
    scope.key.configuration[15] ^= 1;
    let mut volume = file;
    volume.key.file.volume = VolumeId(99);
    let mut status = file;
    status.status.observation.first_sent = stamp(2 * SECOND - 1).boot;
    let mut data = file;
    data.data.as_mut().unwrap().observation.first_sent = stamp(4 * SECOND).boot;
    for (input, reason) in [
        (scope, "scope"),
        (volume, "volume"),
        (status, "status order"),
        (data, "data order"),
    ] {
        assert!(
            matches!(
                request.bind_retained(key(ROOT), serial, &current, deadline(90 * SECOND), input),
                Err(VfsError::Stale)
            ),
            "{reason}"
        );
    }
    assert!(
        request
            .bind_retained(key(ROOT), serial, &current, deadline(90 * SECOND), file)
            .is_ok()
    );
}

fn retire_on_first_combined_hit<'a>(
    account: &'a Account,
    dirs: &mut CombinedDirectories<'_>,
    routes: &mut Routes<'a, '_, 1>,
    case: Option<(IdentityCheck<'_>, IdentityRefusal)>,
) -> RouteSerial {
    let current = live(4 * SECOND);
    let serial = keep_combined_route(account, dirs, routes, &current);

    let (identity, refusal) = case.unwrap_or_else(|| {
        let (status, _) = directory_evidence(&current, None);
        assert_eq!(routes.location_holder(status.key, &current), Some(serial));
        (
            IdentityCheck {
                recorded: &[VolumeId(99)],
                ..IdentityCheck::new(false)
            },
            IdentityRefusal::Recorded,
        )
    });
    assert_eq!(
        dirs.select_route(routes, key(ROOT), identity, &current, deadline(90 * SECOND)),
        Err(RouteError::Identity(refusal))
    );
    serial
}

#[test]
fn retired_refusal_pair_only_supports_claim_until_teardown() {
    let account = Account::new(249 * 1024);
    let (mut dirs, mut routes) = combined_owner(&account);
    let serial = retire_on_first_combined_hit(&account, &mut dirs, &mut routes, None);
    let live = live(5 * SECOND);
    let cutoff = deadline(90 * SECOND);
    let (status, directory) = directory_evidence(&live, None);
    let mut request = routes.request().unwrap();
    assert_eq!(request.check(&live, cutoff), Ok(deadline(31 * SECOND)));
    assert_eq!(
        request.select(key(ROOT), IdentityCheck::new(false), &live, cutoff),
        Err(RouteError::Request(VfsError::Stale))
    );
    assert!(matches!(
        request.retained_route(serial, &live, cutoff),
        Err(VfsError::Stale)
    ));
    assert!(matches!(
        request.pair(key(ROOT), serial, &live, cutoff),
        Err(VfsError::Stale)
    ));
    let file = directory_file_proof(&directory, cutoff);
    assert!(matches!(
        request.bind_retained(key(ROOT), serial, &live, cutoff, file),
        Err(VfsError::Stale)
    ));
    assert!(!request.stage());
    assert_eq!(routes.location_holder(status.key, &live), None);
    assert!(routes.store.places.first().unwrap().pair().is_some());
    assert_eq!(
        routes.request().unwrap().check(&live, cutoff),
        Ok(deadline(31 * SECOND))
    );
    let held_bytes = account.reserved();
    let fresh = dirs.end_request(&mut routes, &live).unwrap();
    assert!(routes.store.places.first().unwrap().pair().is_none());
    assert_eq!(account.reserved(), held_bytes - SLOT_BYTES);
    let mut later = start_combined_route_request(&mut routes, fresh);
    assert_eq!(
        later.select(key(ROOT), IdentityCheck::new(false), &live, cutoff),
        Ok(None)
    );
}

#[test]
fn a_retired_refusal_loses_its_proof_at_expiry_or_permit_loss() {
    let cutoff = deadline(90 * SECOND);
    let mut short = live(6 * SECOND);
    short.file.as_mut().unwrap().link.expires = deadline(7 * SECOND);
    let mut lost = live(7 * SECOND);
    lost.location = None;
    let mut changed = live(7 * SECOND);
    changed.file.as_mut().unwrap().link.identity.permit += 1;
    for (earlier, invalid, restored) in [
        (None, live(31 * SECOND), live(32 * SECOND)),
        (Some(short), live(7 * SECOND), live(8 * SECOND)),
        (None, lost, live(8 * SECOND)),
        (None, changed, live(8 * SECOND)),
    ] {
        let account = Account::new(249 * 1024);
        let (mut dirs, mut routes) = combined_owner(&account);
        retire_on_first_combined_hit(&account, &mut dirs, &mut routes, None);
        let mut request = routes.request().unwrap();
        if let Some(earlier) = earlier {
            assert_eq!(request.check(&earlier, cutoff), Ok(deadline(7 * SECOND)));
        }
        assert_eq!(request.check(&invalid, cutoff), Err(VfsError::Stale));
        assert_eq!(request.check(&restored, cutoff), Err(VfsError::Stale));
    }
}

#[test]
fn close_releases_a_retired_refusal_pair() {
    let account = Account::new(249 * 1024);
    let (mut dirs, mut routes) = combined_owner(&account);
    retire_on_first_combined_hit(&account, &mut dirs, &mut routes, None);
    let current = live(5 * SECOND);
    let receipt_end = deadline(90 * SECOND);
    let held_bytes = account.reserved();
    assert_eq!(
        routes.request().unwrap().check(&current, receipt_end),
        Ok(deadline(31 * SECOND))
    );
    routes.close();
    assert!(routes.store.places.first().unwrap().pair().is_none());
    assert_eq!(account.reserved(), held_bytes - SLOT_BYTES);
    let mut request = routes.request().unwrap();
    assert_eq!(
        request.check(&current, receipt_end),
        Err(VfsError::Interrupted)
    );
    assert_eq!(
        request.check(&current, BootDeadline::at(current.sample.unwrap().boot)),
        Err(VfsError::TimedOut)
    );
}

#[test]
fn combined_admission_carries_forward_the_first_short_bound() {
    for short_at in 0..5 {
        for replacing in [false, true] {
            let account = Account::new(249 * 1024);
            let (mut dirs, mut routes) = combined_owner(&account);
            let original = replacing.then(|| {
                let serial =
                    install_combined_route(&account, &mut routes, &live(3 * SECOND), SECOND);
                drop(routes.finish_request());
                serial
            });
            let input = replies(ROOT, 1, 4 * SECOND);
            let mut request =
                start_combined_route_request(&mut routes, account.reserve(1).unwrap());
            let mut handoff = live(4 * SECOND);
            let mut wait = live(5 * SECOND);
            let mut admission = live(6 * SECOND);
            let mut maintenance = wait;
            // Sweep both permit sources and each checked qualification sample.
            let short = match short_at {
                0 => &mut handoff,
                1 => &mut wait,
                2 => &mut admission,
                _ => &mut maintenance,
            };
            if replacing {
                short.file.as_mut().unwrap().link.expires = deadline(8 * SECOND);
            } else {
                short.location.as_mut().unwrap().expires = deadline(8 * SECOND);
            }
            let serial = stage_combined_entry(&mut request, &input.entry, &handoff);
            assert_ne!(original, Some(serial));
            assert!(request.check(&wait, deadline(90 * SECOND)).is_ok());
            if short_at == 3 {
                let now = maintenance.sample.unwrap().boot;
                dirs.reclaim_expired(&mut routes, &maintenance, now);
            }
            if short_at == 4 {
                routes.reap(&maintenance);
            }
            let mut request = routes.request().unwrap();
            assert!(
                request
                    .admit_directory(&input, &admission, deadline(90 * SECOND), LocationUse::Kept)
                    .unwrap()
            );
            let fresh = routes.finish_request().unwrap();
            let mut request = start_combined_route_request(&mut routes, fresh);
            let current = live(7 * SECOND);
            let (_, proof_live) = directory_evidence(&current, None);
            let file = directory_file_proof(&proof_live, deadline(90 * SECOND));
            let proof = request
                .bind_retained(key(ROOT), serial, &current, deadline(90 * SECOND), file)
                .unwrap();
            assert_eq!(
                proof.expires(),
                deadline(8 * SECOND),
                "sample {short_at}, replacing {replacing}"
            );
            assert!(matches!(
                request.retained_route(serial, &live(8 * SECOND), deadline(90 * SECOND)),
                Err(VfsError::Stale)
            ));
        }
    }
}

#[test]
fn open_and_earlier_entry_differences_retire_a_combined_hit() {
    let differs = [values(99)];
    for (identity, refusal) in [
        (
            IdentityCheck {
                open: Some(values(99)),
                ..IdentityCheck::new(false)
            },
            IdentityRefusal::Open,
        ),
        (
            IdentityCheck {
                earlier: &differs,
                ..IdentityCheck::new(false)
            },
            IdentityRefusal::Earlier,
        ),
    ] {
        let account = Account::new(249 * 1024);
        let (mut dirs, mut routes) = combined_owner(&account);
        let current = live(4 * SECOND);
        let serial = retire_on_first_combined_hit(
            &account,
            &mut dirs,
            &mut routes,
            Some((identity, refusal)),
        );
        assert!(!dirs.has_location());
        assert!(matches!(
            routes
                .request()
                .unwrap()
                .retained_route(serial, &current, deadline(90 * SECOND)),
            Err(VfsError::Stale)
        ));
    }
}

#[test]
fn the_plain_begin_cannot_supply_a_combined_request() {
    let account = Account::new(249 * 1024);
    let (mut dirs, mut routes) = combined_owner(&account);
    let current = live(4 * SECOND);
    super::start_request(
        &mut routes,
        account.reserve(1).unwrap(),
        RequestMode::Serving,
    );
    assert_eq!(
        select_combined_root(&mut dirs, &mut routes, &current),
        Err(RouteError::Request(VfsError::Stale))
    );
    let mut request = routes.request().unwrap();
    assert!(request.stage());
    let input = replies(ROOT, 1, SECOND);
    assert_eq!(
        request.first_send_with_fence(input.entry.key, &input.entry.call, &current),
        Err(VfsError::Stale)
    );
    let fresh = routes.finish_request().unwrap();
    dirs.begin_request(&mut routes, fresh, RequestMode::Serving, &current)
        .unwrap();
    let mut request = routes.request().unwrap();
    stage_combined_entry(&mut request, &input.entry, &current);
}

#[test]
fn combined_replacement_keeps_its_own_entry_handoff_fence() {
    let account = Account::new(249 * 1024);
    let (_, mut routes) = combined_owner(&account);
    let old = install_combined_route(&account, &mut routes, &live(3 * SECOND), SECOND);
    let fresh = routes.finish_request().unwrap();
    let mut request = start_combined_route_request(&mut routes, fresh);

    let mut handoff = live(28 * SECOND);
    handoff.fence.count += 1;
    let input = replies(ROOT, 1, 28 * SECOND);
    let serial = stage_combined_entry(&mut request, &input.entry, &handoff);
    assert_ne!(serial, old);

    let mut crossed = live(30 * SECOND);
    crossed.fence.count = handoff.fence.count + 1;
    let cutoff = deadline(90 * SECOND);
    assert!(
        request
            .admit_directory(&input, &crossed, cutoff, LocationUse::Kept)
            .unwrap()
    );
    assert_eq!(
        request.select(input.entry.key, IdentityCheck::new(false), &crossed, cutoff),
        Ok(Some(serial))
    );
    assert!(matches!(
        request.retained_route(serial, &crossed, cutoff),
        Err(VfsError::Stale)
    ));
    let kept = request
        .routes
        .places
        .first()
        .unwrap()
        .kept
        .as_ref()
        .unwrap();
    assert_eq!(kept.first_fence, Some(handoff.fence));
}

#[test]
fn populated_route_slots_refuse_the_other_request_mode() {
    for combined in [false, true] {
        let account = Account::new(249 * 1024);
        let (_, mut routes) = combined_owner(&account);
        let current = live(4 * SECOND);
        let cutoff = deadline(90 * SECOND);
        let serial = if combined {
            install_combined_route(&account, &mut routes, &current, SECOND)
        } else {
            let mut request = start_request(
                &mut routes,
                account.reserve(1).unwrap(),
                RequestMode::Serving,
            );
            install(&mut request, &replies(ROOT, 1, SECOND), &current)
                .unwrap()
                .unwrap()
        };
        let mut request = routes.request().unwrap();
        assert_eq!(
            request.select(key(ROOT), IdentityCheck::new(false), &current, cutoff),
            Ok(Some(serial))
        );
        let fresh = routes.finish_request().unwrap();
        let mut request = if combined {
            start_request(&mut routes, fresh, RequestMode::Serving)
        } else {
            start_combined_route_request(&mut routes, fresh)
        };
        assert!(
            matches!(
                request.retained_route(serial, &current, cutoff),
                Err(VfsError::Stale)
            ),
            "combined pair: {combined}"
        );
        assert_eq!(
            request.select(key(ROOT), IdentityCheck::new(false), &current, cutoff),
            Ok(None),
            "combined pair: {combined}"
        );
    }
}
