// SPDX-FileCopyrightText: 2027 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The open's own status, provisional proof, and first fresh page.

use ironafs_cache::directory::ObservationUse;
use ironafs_proto::Operation;
use ironafs_vfs::{Cookie, HandleId};

use super::*;
use fill::{offers, parent_status, queue_parent};
use fixture::{STATUS_START, status_body};

pub(super) fn retained(mount: &mut MountRunner<'_, '_, Script>) -> Vec<HandleId> {
    mount
        .test_owner()
        .test_with_combined_store(|directories, _, _, _, _| {
            directories
                .directories()
                .test_open_keys()
                .map(|(handle, _)| handle)
                .collect()
        })
        .unwrap()
}

pub(super) fn opendir(
    mount: &mut MountRunner<'_, '_, Script>,
    request: u64,
) -> Result<HandleCap, VfsError> {
    opendir_at(mount, request, mount.root())
}

pub(super) fn opendir_at(
    mount: &mut MountRunner<'_, '_, Script>,
    request: u64,
    node: ironafs_vfs::NodeId,
) -> Result<HandleCap, VfsError> {
    let Reply::DirectoryOpened(cap) = answer(mount, request, |caller, _| {
        MountRequest::OpenDirectory { caller, node }
    })?
    else {
        panic!("expected directory open");
    };
    Ok(cap)
}

pub(super) fn open_file(
    mount: &mut MountRunner<'_, '_, Script>,
    id: u64,
    node: ironafs_vfs::NodeId,
) -> Result<HandleCap, VfsError> {
    let Reply::Opened { handle, .. } = answer(mount, id, |caller, _| MountRequest::Open {
        caller, open: fixture::crossing::regular_open(node),
    })? else {
        panic!("expected an open file");
    };
    Ok(handle)
}

pub(super) fn read_file(
    mount: &mut MountRunner<'_, '_, Script>,
    id: u64,
    handle: &HandleCap,
    node: ironafs_vfs::NodeId,
    length: u64,
) -> Result<Reply, VfsError> {
    handle_answer(mount, id, |_| MountRequest::Read {
        handle,
        node,
        range: ironafs_vfs::ByteRange::new(0, length).unwrap(),
    })
}

#[test]
fn releasing_one_directory_open_preserves_its_live_siblings() {
    let fixture = TrialFixture::new();
    let mut owner = fixture.trial_owner();
    let random = SeededRng::new(42);
    let mut mount = started(&fixture, &mut owner, &random);
    routing::warm(&fixture, &mut mount);
    let root = mount.root();
    let mut caps = Vec::new();
    let mut ids = Vec::new();
    for number in 1..=9 {
        let cap = page::offered_open(&fixture, &mut mount, u64::from(number + 1), number + 2, Duration::from_secs(10));
        if number <= 8 {
            ids.push(cap.handle());
        }
        assert_eq!(retained(&mut mount), ids);
        caps.push(cap);
    }
    assert_eq!(
        mount.release(HandleKind::File, root, &caps[1]),
        Err(VfsError::Stale)
    );
    mount
        .release(HandleKind::Directory, root, &caps[8])
        .unwrap();
    assert_eq!(retained(&mut mount), ids);
    for _ in 0..2 {
        mount
            .release(HandleKind::Directory, root, &caps[1])
            .unwrap();
        ids.retain(|id| *id != caps[1].handle());
        assert_eq!(retained(&mut mount), ids);
    }
    open_offer(&fixture, &mut mount, 1, Duration::from_secs(10));
    file_replies(&fixture, 12, &[&parent_status(&fixture, 21, [8; 2])]);
    let pending = opendir(&mut mount, 11).unwrap();
    assert!(retained(&mut mount).contains(&pending.handle()));
    mount
        .release(HandleKind::Directory, root, &caps[2])
        .unwrap();
    ids.retain(|id| *id != caps[2].handle());
    assert_eq!(retained(&mut mount), ids);
}

#[test]
fn an_accepted_nonroot_open_can_outlive_its_lookup() {
    let fixture = TrialFixture::new();
    let mut owner = fixture.trial_owner();
    let random = SeededRng::new(42);
    let mut mount = started(&fixture, &mut owner, &random);
    routing::warm(&fixture, &mut mount);
    let status = parent_status(&fixture, 21, [8; 2]);
    let node = routing::lookup_file(&fixture, &mut mount, &status);
    let root = mount.root();
    let mut promises = offers(
        fixture.time.sample().unwrap().boot,
        1,
        21,
        Duration::from_secs(10),
    );
    promises.retain(|reply| reply.operation == Operation::ReadDirectory && !reply.data);
    for promise in &mut promises {
        promise.file.vnode = ironafs_proto::Vnode(2);
        promise.file.uniquifier = ironafs_proto::Uniquifier(2);
    }
    mount
        .test_owner()
        .test_supply_promises(crate::combined_model::model_promise, promises);
    file_replies(&fixture, 6, &[&status]);
    let cap = opendir_at(&mut mount, 3, node).unwrap();
    settle(&mut mount, SettledReply::Accepted { entries: 0 });
    mount.forget(node, 1);
    assert_eq!(
        mount.release(HandleKind::Directory, root, &cap),
        Err(VfsError::Stale)
    );
    assert_eq!(retained(&mut mount), [cap.handle()]);
    mount.release(HandleKind::Directory, node, &cap).unwrap();
    assert!(retained(&mut mount).is_empty());
}

pub(super) fn open_offer(
    fixture: &TrialFixture,
    mount: &mut MountRunner<'_, '_, Script>,
    first: u64,
    span: Duration,
) {
    let mut promises = offers(fixture.time.sample().unwrap().boot, first, 21, span);
    promises.retain(|reply| reply.operation == Operation::ReadDirectory && !reply.data);
    mount
        .test_owner()
        .test_supply_promises(crate::combined_model::model_promise, promises);
}

#[test]
fn opendir_observes_its_status_before_kind_size_and_grant_replay() {
    let fixture = TrialFixture::new();
    let mut owner = fixture.trial_owner();
    let random = SeededRng::new(42);
    let mut mount = started(&fixture, &mut owner, &random);
    routing::warm(&fixture, &mut mount);
    for (index, (kind, extent, upper, rights, error)) in [
        (2, 2_048, 0, [8, 0], VfsError::Access),
        (2, 2_048, 0, [0, 0], VfsError::Access),
        (2, 51_201, 0, [8, 0], VfsError::Protocol),
        (9, 2_048, 0, [8, 0], VfsError::NotSupported),
        (9, 2_048, 1, [8, 0], VfsError::Protocol),
        (1, 2_147_221_505, 0, [8, 0], VfsError::NotSupported),
    ]
    .into_iter()
    .enumerate()
    {
        let mut status = status_body(&fixture.frames, kind, extent, rights);
        patch(&mut status, 64, upper);
        file_replies(&fixture, u32::try_from(index).unwrap() + 3, &[&status]);
        assert_eq!(opendir(&mut mount, index as u64 + 2).unwrap_err(), error);
        assert_eq!(mount.test_crossing_tickets().len(), 1);
        assert_eq!(
            mount.test_crossing_check().test_files().last().unwrap().3,
            (upper == 0).then_some((
                Operation::ReadDirectory,
                ObservationUse::Reject(VfsError::Access)
            ))
        );
        assert!(retained(&mut mount).is_empty());
        settle(&mut mount, SettledReply::Accepted { entries: 0 });
    }
    assert_eq!(&procedures(&fixture)[6..], [132; 6]);
    file_replies(&fixture, 9, &[&parent_status(&fixture, 21, [8; 2])]);
    assert_eq!(opendir(&mut mount, 8).unwrap().handle(), HandleId(1));
    settle(&mut mount, SettledReply::Accepted { entries: 0 });
}

#[test]
fn only_a_checked_and_accepted_opendir_keeps_its_own_record() {
    for case in [
        "accepted",
        "no offer",
        "expired",
        "claim boundary",
        "unproved right",
        "other right",
        "break",
        "cancel",
        "stop",
        "deadline",
        "lost",
        "replacement",
        "overlap",
        "end",
        "bad write",
    ] {
        let fixture = TrialFixture::new();
        let mut owner = fixture.trial_owner();
        let random = SeededRng::new(42);
        let cancel = Arc::new(Flag::default());
        let stop = Arc::new(Flag::default());
        let mut mount = started_with_cancel(&fixture, &mut owner, &random, cancel.clone());
        mount.test_owner().test_kept_stop_watch(stop.clone());
        routing::warm(&fixture, &mut mount);
        let pressure = reserve_optional_room(&fixture);
        let resting = fixture.account.reserved();
        if case != "no offer" {
            open_offer(&fixture, &mut mount, 1, Duration::from_millis(250));
        }
        file_replies(&fixture, 3, &[&parent_status(&fixture, 21, [8; 2])]);
        let cap = opendir(&mut mount, 2).unwrap();
        assert_eq!(&procedures(&fixture)[6..], [132]);
        assert_eq!(cap.handle(), HandleId(1));
        assert_eq!(
            retained(&mut mount),
            (case != "no offer")
                .then_some(cap.handle())
                .into_iter()
                .collect::<Vec<_>>(),
            "{case}"
        );
        assert_eq!(fixture.account.reserved(), fixture.account.ceiling());
        match case {
            "end" => {
                mount.end();
            }
            "overlap" => {
                assert_eq!(mount.arrive(RequestId(3)).unwrap_err(), VfsError::Busy);
            }
            "replacement" => {
                mount.check(HeldReply::Error).unwrap();
                assert!(retained(&mut mount).is_empty());
                mount.settle(SettledReply::NotAccepted);
                assert_eq!(fixture.account.reserved(), fixture.account.ceiling());
                assert_eq!(
                    borrowed_serial(&mut mount).map(|serial| serial.is_some()),
                    Some(true)
                );
                mount.end();
            }
            _ => {
                let expected = match case {
                    "claim boundary" => {
                        advance_on_sample(&fixture.time, 5, Duration::from_millis(250));
                        Ok(())
                    }
                    "unproved right" | "other right" => {
                        mount
                            .test_owner()
                            .test_claim_open_right((case == "other right").then_some(HandleId(2)));
                        assert!(retained(&mut mount).is_empty(), "{case}");
                        Ok(())
                    }
                    "expired" => {
                        fixture.time.advance(Duration::from_millis(250));
                        Ok(())
                    }
                    "break" => {
                        fixture.io.read(fixture::suspect());
                        Err(VfsError::Stale)
                    }
                    "cancel" => {
                        cancel.fire();
                        Err(VfsError::Interrupted)
                    }
                    "stop" => {
                        stop.fire();
                        Err(VfsError::Stale)
                    }
                    "deadline" => {
                        fixture.time.advance(Duration::from_secs(20));
                        Err(VfsError::TimedOut)
                    }
                    _ => Ok(()),
                };
                assert_eq!(mount.check(HeldReply::Answer), expected, "{case}");
                if case == "expired" || expected.is_err() && case != "stop" {
                    assert!(retained(&mut mount).is_empty(), "{case}");
                }
                if matches!(case, "accepted" | "lost" | "bad write") {
                    assert_eq!(retained(&mut mount), [cap.handle()]);
                }
                mount.settle(if expected.is_err() || case == "lost" {
                    SettledReply::NotAccepted
                } else {
                    SettledReply::Accepted {
                        entries: usize::from(case == "bad write"),
                    }
                });
                mount.end();
            }
        }
        if case == "stop" {
            assert_eq!(mount.stopped(), Some(OwnerStop::Signal));
        } else {
            assert_eq!(
                retained(&mut mount),
                if matches!(case, "accepted" | "claim boundary") {
                    vec![cap.handle()]
                } else {
                    vec![]
                },
                "{case}"
            );
        }
        assert!(fixture.account.reserved() <= resting, "{case}");
        if matches!(case, "accepted" | "expired" | "no offer") {
            let root = mount.root();
            let wrong = Mint::new().handle(BINDING, cap.handle(), 0);
            mount.release(HandleKind::Directory, root, &wrong).unwrap();
            assert_eq!(retained(&mut mount).len(), usize::from(case == "accepted"));
            mount.release(HandleKind::Directory, root, &cap).unwrap();
            assert!(retained(&mut mount).is_empty());
        }
        drop(pressure);
    }
}

#[test]
fn a_retained_open_still_builds_a_fresh_page_from_its_own_replies() {
    let fixture = TrialFixture::new();
    let mut owner = fixture.trial_owner();
    let random = SeededRng::new(42);
    let mut mount = started(&fixture, &mut owner, &random);
    routing::warm(&fixture, &mut mount);
    open_offer(&fixture, &mut mount, 1, Duration::from_secs(10));
    let status = parent_status(&fixture, 21, [8; 2]);
    file_replies(&fixture, 3, &[&status]);
    let cap = opendir(&mut mount, 2).unwrap();
    let right = cap.handle();
    mount
        .test_owner()
        .test_with_combined_store(|directories, routes, binding, at, _| {
            let serial = routes.request().unwrap().borrowed_serial().unwrap();
            let deadline =
                BootDeadline::after(at.sample.unwrap().boot, Duration::from_secs(10)).unwrap();
            let (_, key) = directories
                .directories()
                .test_open_keys()
                .find(|(id, _)| *id == right)
                .unwrap();
            for id in [None, Some(HandleId(right.0 + 1)), Some(right)] {
                assert_eq!(
                    directories.directories().check_offered_open(
                        right,
                        routes,
                        (binding, serial, key),
                        at,
                        deadline,
                        id
                    ),
                    id == Some(right)
                );
            }
        })
        .unwrap();
    settle(&mut mount, SettledReply::Accepted { entries: 0 });
    assert_eq!(retained(&mut mount), [right]);
    for (request, first, cookie, names) in [
        (
            3,
            4,
            Cookie::START,
            &[
                (b"small.txt".as_slice(), 2, Cookie(65_537)),
                (b"mid.bin", 4, Cookie(65_538)),
                (b"big.bin", 6, Cookie(65_539)),
            ][..],
        ),
        (
            4,
            6,
            Cookie(65_537),
            &[
                (b"mid.bin".as_slice(), 4, Cookie(65_538)),
                (b"big.bin", 6, Cookie(65_539)),
            ][..],
        ),
    ] {
        queue_parent(
            &fixture,
            first,
            &status,
            &fixture.frames.replies[3][8..STATUS_START],
        );
        let listing = page::page_at(&mut mount, request, &cap, cookie).unwrap();
        assert_eq!(
            listing
                .entries()
                .iter()
                .map(|entry| (entry.name.as_bytes(), entry.display, entry.next))
                .collect::<Vec<_>>(),
            names
        );
        settle(&mut mount, SettledReply::Accepted { entries: 1 });
    }
    assert_eq!(&procedures(&fixture)[6..], [132, 132, 65537, 132, 65537]);
}

#[test]
fn opendir_retirement_wins_over_the_undecided_grant() {
    let fixture = TrialFixture::new();
    let mut owner = fixture.trial_owner();
    let random = SeededRng::new(42);
    let mut mount = started(&fixture, &mut owner, &random);
    name::seed(&fixture, &mut mount, Duration::from_secs(20));
    let cap = page::offered_open(&fixture, &mut mount, 3, 5, Duration::from_secs(10));
    assert_eq!(retained(&mut mount), [cap.handle()]);
    fixture.io.read(fixture::suspect());
    file_replies(&fixture, 6, &[&parent_status(&fixture, 20, [8, 0])]);
    assert_eq!(opendir(&mut mount, 4).unwrap_err(), VfsError::Stale);
    assert_eq!(mount.test_owner().suspect_count(), 2);
    assert_eq!(
        mount.test_crossing_check().test_files().last().unwrap().3,
        Some((Operation::ReadDirectory, ObservationUse::Retire))
    );
    assert_eq!(&procedures(&fixture)[8..], [132, 132]);
    assert!(retained(&mut mount).is_empty());
    settle(&mut mount, SettledReply::Accepted { entries: 0 });
    assert_eq!(
        information(&mut mount, 5, &cap).unwrap_err(),
        VfsError::Stale
    );
    assert_eq!(&procedures(&fixture)[8..], [132, 132]);
    mount
        .release(HandleKind::Directory, mount.root(), &cap)
        .unwrap();
}

#[test]
fn a_built_fresh_page_is_guarded_before_returning() {
    use crate::owner::{DirectoryEvent, during_directory_decodes};

    let fixture = TrialFixture::new();
    let mut owner = fixture.trial_owner();
    let random = SeededRng::new(42);
    let cancel = Arc::new(Flag::default());
    let mut mount = started_with_cancel(&fixture, &mut owner, &random, cancel.clone());
    routing::warm(&fixture, &mut mount);
    let status = parent_status(&fixture, 21, [8; 2]);
    file_replies(&fixture, 3, &[&status]);
    let cap = opendir(&mut mount, 2).unwrap();
    settle(&mut mount, SettledReply::Accepted { entries: 0 });
    queue_parent(
        &fixture,
        4,
        &status,
        &fixture.frames.replies[3][8..STATUS_START],
    );
    let clock = fixture.time.clone();
    let outcome = during_directory_decodes(
        move |event| {
            if event == DirectoryEvent::Decoded {
                fire_on_sample(&clock, 1, cancel.clone());
            }
        },
        || page::start(&mut mount, 3, &cap),
    );
    assert_eq!(outcome.unwrap_err(), VfsError::Interrupted);
    assert_eq!(mount.test_page_effect(), (1, false));
    assert_eq!(&procedures(&fixture)[6..], [132, 132, 65537]);
    settle(&mut mount, SettledReply::Accepted { entries: 0 });
}

#[test]
fn a_cold_opendir_can_keep_its_offer_without_borrowing() {
    let fixture = TrialFixture::new();
    let mut owner = fixture.trial_owner();
    let random = SeededRng::new(42);
    let mut mount = started(&fixture, &mut owner, &random);
    open_offer(&fixture, &mut mount, 3, Duration::from_secs(10));
    queue_plain_location(&fixture, 3);
    queue_body(
        &fixture.io,
        2,
        endpoint(2),
        &parent_status(&fixture, 21, [8; 2]),
    );
    let cap = opendir(&mut mount, 1).unwrap();
    assert_eq!(retained(&mut mount), [cap.handle()]);
    assert_eq!(borrowed_serial(&mut mount), Some(None));
    mount.check(HeldReply::Answer).unwrap();
    assert_eq!(borrowed_serial(&mut mount), Some(None));
    mount.settle(SettledReply::Accepted { entries: 0 });
    assert!(!mount.end());
    assert_eq!(retained(&mut mount), [cap.handle()]);
    assert_eq!(&procedures(&fixture)[3..], [527, 533, 132]);
}

#[test]
fn a_start_fill_keeps_its_pin_only_with_the_accepted_page() {
    for event in [
        "accepted",
        "lost",
        "replacement",
        "optional expiry",
        "no open",
        "expired open",
        "unproved page right",
        "other page right",
        "retirement",
    ] {
        let fixture = TrialFixture::new();
        let mut owner = fixture.trial_owner();
        let random = SeededRng::new(42);
        let mut mount = started(&fixture, &mut owner, &random);
        routing::warm(&fixture, &mut mount);
        if event != "no open" {
            open_offer(
                &fixture,
                &mut mount,
                1,
                if event == "expired open" {
                    Duration::from_millis(250)
                } else {
                    Duration::from_secs(10)
                },
            );
        }
        let status = parent_status(&fixture, 21, [8; 2]);
        file_replies(&fixture, 3, &[&status]);
        let cap = opendir(&mut mount, 2).unwrap();
        settle(&mut mount, SettledReply::Accepted { entries: 0 });
        if event == "expired open" {
            fixture.time.advance(Duration::from_millis(250));
        }
        fill::supply(&fixture, &mut mount, 1, 21, Duration::from_millis(250));
        queue_parent(
            &fixture,
            4,
            &status,
            &fixture.frames.replies[3][8..STATUS_START],
        );
        let page = page::start(&mut mount, 3, &cap).unwrap();
        assert_eq!(page.entries().len(), 3);
        assert_eq!(
            fill::state(&mut mount).1.is_some(),
            !matches!(event, "no open" | "expired open"),
            "{event}"
        );
        if matches!(event, "unproved page right" | "other page right") {
            mount
                .test_owner()
                .test_claim_open_right((event == "other page right").then_some(HandleId(2)));
            assert_eq!(fill::state(&mut mount).1, None);
        }
        if event == "optional expiry" {
            fixture.time.advance(Duration::from_millis(250));
        }
        mount
            .check(if event == "replacement" {
                HeldReply::Error
            } else {
                HeldReply::Answer
            })
            .unwrap();
        mount.settle(if matches!(event, "replacement" | "lost") {
            SettledReply::NotAccepted
        } else {
            SettledReply::Accepted { entries: 2 }
        });
        let pinned = page::pinned(&mut mount, &cap);
        assert_eq!(
            pinned,
            matches!(event, "accepted" | "retirement"),
            "{event}"
        );
        mount.end();
        if event == "retirement" {
            fixture.io.read(fixture::suspect());
            file_replies(&fixture, 6, &[&parent_status(&fixture, 20, [8; 2])]);
            assert_eq!(
                information(&mut mount, 4, &cap).unwrap_err(),
                VfsError::Stale
            );
            assert_eq!(mount.test_owner().suspect_count(), 2);
            assert!(!mount.test_owner().has_page_pin(cap.handle()));
            assert!(retained(&mut mount).is_empty());
            settle(&mut mount, SettledReply::Accepted { entries: 0 });
            assert_eq!(
                information(&mut mount, 5, &cap).unwrap_err(),
                VfsError::Stale
            );
            settle(&mut mount, SettledReply::Accepted { entries: 0 });
            mount
                .release(HandleKind::Directory, mount.root(), &cap)
                .unwrap();
            continue;
        }
        if pinned {
            let before = procedures(&fixture);
            page::page_at(&mut mount, 4, &cap, page.entries()[0].next).unwrap();
            assert_eq!(procedures(&fixture), before);
            settle(&mut mount, SettledReply::Accepted { entries: 0 });
            fixture.time.advance(Duration::from_millis(250));
            for (request, first, accepted) in [(5, 6, false), (6, 8, true)] {
                queue_parent(
                    &fixture,
                    first,
                    &status,
                    &fixture.frames.replies[3][8..STATUS_START],
                );
                let restarted = page::start(&mut mount, request, &cap).unwrap();
                assert_ne!(restarted.entries()[0].next, page.entries()[0].next);
                mount
                    .check(if accepted {
                        HeldReply::Answer
                    } else {
                        HeldReply::Error
                    })
                    .unwrap();
                mount.settle(if accepted {
                    SettledReply::Accepted { entries: 1 }
                } else {
                    SettledReply::NotAccepted
                });
                assert_eq!(mount.test_owner().has_page_pin(cap.handle()), !accepted);
                mount.end();
            }
            mount
                .release(HandleKind::Directory, mount.root(), &cap)
                .unwrap();
            assert!(
                !mount
                    .test_owner()
                    .test_with_combined_store(|directories, _, _, _, _| directories
                        .directories()
                        .has_pin(cap.handle()))
                    .unwrap()
            );
        }
    }
}

#[test]
fn a_start_qualifies_listing_and_lookup_promises_independently() {
    for missing in [None, Some(0), Some(1), Some(2), Some(3)] {
        let fixture = TrialFixture::new();
        let mut owner = fixture.trial_owner();
        let random = SeededRng::new(42);
        let mut mount = started(&fixture, &mut owner, &random);
        routing::warm(&fixture, &mut mount);
        let cap = page::offered_open(&fixture, &mut mount, 2, 3, Duration::from_secs(10));
        let status = parent_status(&fixture, 21, [8; 2]);
        let promises = offers(
            fixture.time.sample().unwrap().boot,
            1,
            21,
            Duration::from_secs(10),
        )
        .into_iter()
        .enumerate()
        .filter_map(|(index, promise)| (Some(index) != missing).then_some(promise))
        .collect();
        mount
            .test_owner()
            .test_supply_promises(crate::combined_model::model_promise, promises);
        queue_parent(
            &fixture,
            4,
            &status,
            &fixture.frames.replies[3][8..STATUS_START],
        );
        page::start(&mut mount, 3, &cap).unwrap();
        settle(&mut mount, SettledReply::Accepted { entries: 0 });
        let listing = !matches!(missing, Some(1 | 3));
        assert_eq!(
            mount.test_owner().has_page_pin(cap.handle()),
            listing,
            "{missing:?}"
        );
        assert_eq!(
            fill::state(&mut mount),
            (
                if listing {
                    vec![(21, missing.is_none())]
                } else {
                    vec![]
                },
                None
            ),
            "{missing:?}"
        );
    }
}
