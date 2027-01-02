// SPDX-FileCopyrightText: 2027 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Kept Start authority, delivery, and fallback.

use super::*;
use crate::ListingError;
use fill::{parent_status, queue_parent};
use fixture::STATUS_START;
use ironafs_vfs::{Cookie, HandleId, ListingBudget};

pub(super) fn seeded(
    fixture: &TrialFixture,
    mount: &mut MountRunner<'_, '_, Script>,
    image: Duration,
    open: Duration,
) -> HandleCap {
    name::seed_with_spans(fixture, mount, image, image);
    offered_open(fixture, mount, 3, 5, open)
}

pub(super) fn seed_page(
    fixture: &TrialFixture,
    mount: &mut MountRunner<'_, '_, Script>,
    span: Duration,
) -> HandleCap {
    let cap = seeded(fixture, mount, span, Duration::from_secs(10));
    start(mount, 4, &cap).unwrap();
    settle(mount, SettledReply::Accepted { entries: 2 });
    cap
}

pub(super) fn age_socket(fixture: &TrialFixture, mount: &mut MountRunner<'_, '_, Script>, reference: u64) {
    mount
        .test_owner()
        .test_count_reference(ironafs_time::BootInstant::from_nanos(reference));
    let clock = fixture.time.clone();
    fixture
        .io
        .during_next_read(move || clock.advance(Duration::from_secs(1)));
}

pub(super) fn offered_open(
    fixture: &TrialFixture,
    mount: &mut MountRunner<'_, '_, Script>,
    request: u64,
    call: u32,
    span: Duration,
) -> HandleCap {
    open::open_offer(fixture, mount, 1, span);
    file_replies(fixture, call, &[&parent_status(fixture, 21, [8; 2])]);
    let cap = open::opendir(mount, request).unwrap();
    settle(mount, SettledReply::Accepted { entries: 0 });
    cap
}

pub(super) fn start(
    mount: &mut MountRunner<'_, '_, Script>,
    request: u64,
    cap: &HandleCap,
) -> Result<ironafs_vfs::Listing, VfsError> {
    page_at(mount, request, cap, Cookie::START)
}

pub(super) fn page_at(
    mount: &mut MountRunner<'_, '_, Script>,
    request: u64,
    cap: &HandleCap,
    cookie: Cookie,
) -> Result<ironafs_vfs::Listing, VfsError> {
    let Reply::Listing(page) = handle_answer(mount, request, |node| MountRequest::ReadDirectory {
        handle: cap,
        node,
        cookie,
        budget: ListingBudget::new(4096).unwrap(),
    })?
    else {
        panic!("expected directory page")
    };
    Ok(page)
}

pub(super) fn pinned(mount: &mut MountRunner<'_, '_, Script>, cap: &HandleCap) -> bool {
    mount.test_owner().has_page_pin(cap.handle())
}

#[test]
fn kn1_kn4_f5_f7_f40_f45_kept_starts_settle_only_the_original_prefix() {
    for event in [
        "accepted",
        "replacement",
        "lost",
        "short write",
        "lost restart",
        "short restart",
        "excessive",
        "partial",
        "discard",
        "overlap",
    ] {
        let fixture = TrialFixture::new();
        let mut owner = fixture.trial_owner();
        let random = SeededRng::new(42);
        let mut mount = started(&fixture, &mut owner, &random);
        let cap = seeded(
            &fixture,
            &mut mount,
            Duration::from_secs(12),
            Duration::from_secs(10),
        );
        let before = procedures(&fixture);
        let page = start(&mut mount, 4, &cap).unwrap();
        assert_eq!(page.entries().len(), 3);
        let first_cookie = page.entries()[0].next;
        assert_eq!(first_cookie, Cookie(65_537));
        drop(page);
        assert_eq!(mount.directory_kinds(0), Err(VfsError::Protocol));
        assert_eq!(procedures(&fixture), before);
        assert!(!pinned(&mut mount, &cap));
        assert_eq!(
            mount
                .test_owner()
                .test_begin_start_error(|routes, mode| routes.test_combined_mode(mode)),
            Err(ListingError::Publish(crate::PublishError::Stale))
        );
        match event {
            "discard" => {
                mount.forget(mount.root(), 0);
            }
            "overlap" => {
                assert_eq!(mount.arrive(RequestId(5)).unwrap_err(), VfsError::Busy);
            }
            _ => {
                mount
                    .check(if event == "replacement" {
                        HeldReply::Error
                    } else {
                        HeldReply::Answer
                    })
                    .unwrap();
                assert!(!pinned(&mut mount, &cap));
                assert_eq!(
                    mount.test_owner().kept_page_active(),
                    event != "replacement"
                );
                mount.settle(if matches!(event, "replacement" | "lost" | "short write") {
                    SettledReply::NotAccepted
                } else {
                    SettledReply::Accepted {
                        entries: if event == "partial" {
                            1
                        } else if event == "excessive" {
                            4
                        } else {
                            3
                        },
                    }
                });
                assert_eq!(
                    pinned(&mut mount, &cap),
                    matches!(
                        event,
                        "accepted" | "partial" | "lost restart" | "short restart"
                    )
                );
                mount.end();
            }
        }
        if matches!(event, "accepted" | "lost restart" | "short restart") {
            let old = mount.test_page_snapshots();
            let second = start(&mut mount, 6, &cap).unwrap();
            assert_ne!(second.entries()[0].next, first_cookie);
            drop(second);
            assert_eq!(mount.test_page_snapshots(), old);
            if matches!(event, "lost restart" | "short restart") {
                mount.check(HeldReply::Answer).unwrap();
                mount.settle(SettledReply::NotAccepted);
                assert_eq!(mount.test_page_snapshots(), old);
                assert!(pinned(&mut mount, &cap));
                assert!(mount.end());
                continue;
            }
            mount.check(HeldReply::Error).unwrap();
            mount.settle(SettledReply::NotAccepted);
            mount.end();
            assert_eq!(mount.test_page_snapshots(), old);
            assert!(pinned(&mut mount, &cap));
            start(&mut mount, 7, &cap).unwrap();
            settle(&mut mount, SettledReply::Accepted { entries: 2 });
            assert_ne!(mount.test_page_snapshots(), old);
            assert_eq!(procedures(&fixture), before);
            assert_eq!(
                page_at(&mut mount, 8, &cap, first_cookie)
                .unwrap_err(),
                VfsError::Stale
            );
            settle(&mut mount, SettledReply::Accepted { entries: 0 });
            assert!(pinned(&mut mount, &cap));
            let prior = mount.test_page_snapshots();
            mount.test_exhaust_page_marks();
            assert_eq!(start(&mut mount, 9, &cap).unwrap_err(), VfsError::Busy);
            settle(&mut mount, SettledReply::Accepted { entries: 0 });
            assert_eq!(mount.test_page_snapshots(), prior);
            assert!(pinned(&mut mount, &cap));
        }
    }
}

#[test]
fn kn2_kn3_f5_f6_ticketless_claim_checks_each_live_fact_and_ends() {
    for fact in [
        "none",
        "claim boundary",
        "count",
        "network",
        "period",
        "endpoint",
        "location permit",
        "file permit",
        "image end",
        "open end",
        "socket gap",
        "deadline",
        "cancel",
        "stop",
        "cancel and gap",
        "deadline and gap",
        "released open",
        "defeated open",
        "wrong right",
        "wrong file",
        "serial",
        "context",
        "credential",
        "configuration low",
        "configuration high",
        "owner",
        "location link",
        "file link",
        "policy",
        "service",
        "doubt",
    ] {
        let fixture = TrialFixture::new();
        let mut owner = fixture.trial_owner();
        let random = SeededRng::new(42);
        let cancel = Arc::new(Flag::default());
        let stop = Arc::new(Flag::default());
        let mut mount = started_with_cancel(&fixture, &mut owner, &random, cancel.clone());
        mount.test_owner().test_kept_stop_watch(stop.clone());
        let cap = seeded(
            &fixture,
            &mut mount,
            if matches!(fact, "image end" | "claim boundary") {
                Duration::from_millis(250)
            } else {
                Duration::from_secs(12)
            },
            if fact == "open end" {
                Duration::from_millis(250)
            } else {
                Duration::from_secs(10)
            },
        );
        let before = procedures(&fixture);
        let pressure = reserve_optional_room(&fixture);
        let charge = fixture.account.reserved();
        start(&mut mount, 4, &cap).unwrap();
        assert_eq!(fixture.account.reserved(), fixture.account.ceiling());
        assert_eq!(mount.test_crossing_tickets().len(), 0);
        assert_eq!(
            mount.test_owner().test_route_end(),
            Some(
                BootDeadline::after(
                    ironafs_time::BootInstant::from_nanos(0),
                    if matches!(fact, "image end" | "open end" | "claim boundary") {
                        Duration::from_millis(250)
                    } else {
                        Duration::from_secs(10)
                    }
                )
                .unwrap()
            )
        );
        if fact == "doubt" {
            assert_claim_clock_doubt(&fixture, &mut mount);
            continue;
        }
        let expected = match fact {
            "claim boundary" => {
                fixture.time.advance(Duration::from_millis(249));
                advance_on_sample(&fixture.time, 5, Duration::from_millis(1));
                Ok(())
            }
            "count" => {
                fixture.io.read(fixture::suspect());
                Err(VfsError::Stale)
            }
            "network" | "period" | "endpoint" | "location permit" | "file permit" | "context"
            | "credential" | "configuration low" | "configuration high" | "owner"
            | "location link" | "file link" | "policy" | "service" => {
                mount.test_owner().test_change_kept_fact(fact);
                Err(
                    if matches!(
                        fact,
                        "context"
                            | "credential"
                            | "configuration low"
                            | "configuration high"
                            | "owner"
                    ) {
                        VfsError::Interrupted
                    } else {
                        VfsError::Stale
                    },
                )
            }
            "image end" | "open end" => {
                fixture.time.advance(Duration::from_millis(250));
                Err(VfsError::Stale)
            }
            "released open" => {
                mount
                    .test_owner()
                    .test_with_combined_store(|directories, _, _, _, _| {
                        directories.directories().release_handle(cap.handle())
                    })
                    .unwrap();
                Err(VfsError::Stale)
            }
            "defeated open" => {
                mount
                    .test_owner()
                    .test_with_combined_store(|directories, routes, _, at, _| {
                        let dirs = directories.directories();
                        let mut status = dirs.test_lookup_fill().0[0].0;
                        status.version = ironafs_proto::DataVersion(22);
                        assert_eq!(
                            dirs.observe_status(
                                routes,
                                ironafs_cache::directory::CheckedDirectoryStatus {
                                    status,
                                    lookup: ironafs_proto::Decision::Granted,
                                    listing: ironafs_proto::Decision::Granted
                                },
                                ironafs_proto::Operation::ReadDirectory,
                                at.fence
                            ),
                            ironafs_cache::directory::ObservationUse::Proceed
                        );
                    })
                    .unwrap();
                Err(VfsError::Stale)
            }
            "serial" => {
                let other = mount
                    .test_owner()
                    .test_with_combined_store(|_, routes, _, _, _| routes.test_other_serial())
                    .unwrap();
                assert!(mount.test_owner().test_replace_start_serial(Some(other)));
                Err(VfsError::Stale)
            }
            "wrong file" => {
                assert!(mount.test_change_page_file());
                Err(VfsError::Stale)
            }
            "wrong right" => {
                let touched = std::cell::Cell::new(false);
                assert_eq!(
                    mount
                        .test_owner()
                        .with_kept_page(None, cancel.as_ref(), |view, _| {
                            touched.set(true);
                            view.bytes().len()
                        }),
                    Err(crate::PublishError::Rights)
                );
                assert!(!touched.get());
                Ok(())
            }
            "socket gap" | "cancel and gap" | "deadline and gap" => {
                script_claim_socket_gap(&fixture, &mut mount, fact, &cancel)
            }
            "deadline" => {
                fixture.time.advance(Duration::from_secs(20));
                Err(VfsError::TimedOut)
            }
            "cancel" => {
                cancel.fire();
                Err(VfsError::Interrupted)
            }
            "stop" => {
                stop.fire();
                Err(VfsError::Stale)
            }
            _ => Ok(()),
        };
        assert_eq!(mount.check(HeldReply::Answer), expected, "{fact}");
        if expected.is_err() {
            assert_eq!(mount.test_page_snapshots(), []);
        }
        mount.settle(if expected.is_ok() {
            SettledReply::Accepted {
                entries: if fact == "claim boundary" { 0 } else { 2 },
            }
        } else {
            SettledReply::NotAccepted
        });
        assert_eq!(pinned(&mut mount, &cap), expected.is_ok(), "{fact}");
        mount.end();
        assert_eq!(procedures(&fixture), before, "{fact}");
        assert!(fixture.account.reserved() <= charge);
        drop(pressure);
    }
}

#[test]
fn kn2_kn4_f40_start_retries_once_after_build_without_reusing_the_mark() {
    for expire_open in [false, true] {
        let fixture = TrialFixture::new();
        let mut owner = fixture.trial_owner();
        let random = SeededRng::new(42);
        let mut mount = started(&fixture, &mut owner, &random);
        let cap = seeded(
            &fixture,
            &mut mount,
            Duration::from_millis(250),
            if expire_open {
                Duration::from_millis(250)
            } else {
                Duration::from_secs(10)
            },
        );
        let handed = BootDeadline::after(
            fixture.time.sample().unwrap().boot,
            Duration::from_millis(250),
        )
        .unwrap()
        .instant();
        mount.test_owner().test_supply_promises(
            crate::combined_model::model_promise,
            fill::offers(handed, 1, 21, Duration::from_secs(5)),
        );
        let status = parent_status(&fixture, 21, [8; 2]);
        continuation::directory_revalidation(&fixture, 6, status, true);
        let clock = fixture.time.clone();
        let page = crate::mount_tables::MountTables::during_page_build(
            move || {
                clock.advance(Duration::from_millis(250));
                if expire_open {
                    clock.samples([Some(Duration::from_nanos(1)); 256]);
                }
            },
            || start(&mut mount, 4, &cap),
        )
        .unwrap();
        assert_eq!(page.entries()[0].next, Cookie(131_073));
        assert_eq!(mount.test_page_effect(), (2, true));
        assert_eq!(&procedures(&fixture)[9..], [132, 65537]);
        drop(page);
        settle(&mut mount, SettledReply::Accepted { entries: 2 });
        if expire_open {
            assert_eq!(
                fixture.time.sample().unwrap().boot,
                ironafs_time::BootInstant::from_nanos(250_000_055)
            );
            fixture.time.clear();
        }
        assert_eq!(pinned(&mut mount, &cap), !expire_open);
        assert_eq!(mount.test_page_snapshots()[0].3, !expire_open);
    }
}

#[test]
fn kn4_kn5_f41_f45_full_pins_serve_fresh_and_retire_together() {
    let fixture = TrialFixture::new();
    let mut owner = fixture.trial_owner();
    let random = SeededRng::new(42);
    let mut mount = started(&fixture, &mut owner, &random);
    let first = seed_page(&fixture, &mut mount, Duration::from_secs(12),);
    let mut caps = vec![first];
    for number in 2..=5 {
        let request = 2 * u64::from(number) + 1;
        let cap = offered_open(
            &fixture,
            &mut mount,
            request,
            number + 4,
            Duration::from_secs(10),
        );
        if number == 5 {
            queue_parent(
                &fixture,
                10,
                &parent_status(&fixture, 21, [8; 2]),
                &fixture.frames.replies[3][8..STATUS_START],
            );
        }
        let before = procedures(&fixture).len();
        start(&mut mount, request + 1, &cap).unwrap();
        assert_eq!(
            procedures(&fixture).len() - before,
            if number == 5 { 2 } else { 0 }
        );
        settle(&mut mount, SettledReply::Accepted { entries: 2 });
        assert_eq!(pinned(&mut mount, &cap), number < 5);
        caps.push(cap);
    }
    assert_eq!(
        mount
            .test_page_snapshots()
            .iter()
            .filter(|snapshot| snapshot.3)
            .count(),
        4
    );
    fixture.io.read(fixture::suspect());
    file_replies(&fixture, 12, &[&parent_status(&fixture, 20, [8; 2])]);
    assert_eq!(
        information(&mut mount, 14, &caps[4]).unwrap_err(),
        VfsError::Stale
    );
    assert_eq!(mount.test_owner().suspect_count(), 2);
    assert_eq!(mount.test_page_snapshots(), []);
    for cap in &caps {
        assert!(!pinned(&mut mount, cap));
    }
    settle(&mut mount, SettledReply::Accepted { entries: 0 });
    let before = procedures(&fixture);
    for (index, cap) in caps.iter().enumerate() {
        assert_eq!(
            information(&mut mount, 15 + u64::try_from(index).unwrap(), cap).unwrap_err(),
            VfsError::Stale
        );
        settle(&mut mount, SettledReply::Accepted { entries: 0 });
        mount
            .release(HandleKind::Directory, mount.root(), cap)
            .unwrap();
    }
    assert_eq!(procedures(&fixture), before);
}

#[test]
fn kn2_f5_f6_guard_after_build_preserves_the_previous_snapshot_on_refusal() {
    for event in [
        "cancel",
        "deadline",
        "stop",
        "break at Q",
        "cancel at Q",
        "deadline at Q",
    ] {
        let fixture = TrialFixture::new();
        let mut owner = fixture.trial_owner();
        let random = SeededRng::new(42);
        let cancel = Arc::new(Flag::default());
        let stop = Arc::new(Flag::default());
        let mut mount = started_with_cancel(&fixture, &mut owner, &random, cancel.clone());
        mount.test_owner().test_kept_stop_watch(stop.clone());
        let cap = seed_page(&fixture, &mut mount, Duration::from_secs(12),);
        let prior = mount.test_page_snapshots();
        let before = procedures(&fixture);
        let clock = fixture.time.clone();
        let trigger_cancel = cancel.clone();
        let result = if event.ends_with("at Q") {
            start(&mut mount, 5, &cap)
        } else {
            crate::mount_tables::MountTables::during_page_build(
                move || match event {
                    "cancel" => trigger_cancel.fire(),
                    "stop" => stop.fire(),
                    "deadline" => clock.advance(Duration::from_secs(20)),
                    _ => unreachable!(),
                },
                || start(&mut mount, 5, &cap),
            )
        };
        if event.ends_with("at Q") {
            result.unwrap();
            let expected = match event {
                "break at Q" => {
                    fixture.io.read(fixture::suspect());
                    VfsError::Stale
                }
                "cancel at Q" => {
                    cancel.fire();
                    VfsError::Interrupted
                }
                _ => {
                    fixture.time.advance(Duration::from_secs(20));
                    VfsError::TimedOut
                }
            };
            assert_eq!(mount.check(HeldReply::Answer), Err(expected));
            mount.settle(SettledReply::NotAccepted);
        } else {
            assert_eq!(
                result.unwrap_err(),
                match event {
                    "cancel" => VfsError::Interrupted,
                    "stop" => VfsError::Stale,
                    _ => VfsError::TimedOut,
                }
            );
            assert_eq!(mount.test_page_effect(), (2, false));
        }
        assert_eq!(
            mount.test_page_snapshots(),
            if event == "stop" { vec![] } else { prior },
            "{event}"
        );
        assert_eq!(pinned(&mut mount, &cap), event != "stop", "{event}");
        assert_eq!(procedures(&fixture), before);
    }
}

#[test]
fn kn1_kn2_kn3_start_misses_before_reading_without_socket_or_either_proof() {
    for cause in ["socket", "image", "open"] {
        let fixture = TrialFixture::new();
        let mut owner = fixture.trial_owner();
        let random = SeededRng::new(42);
        let mut mount = started(&fixture, &mut owner, &random);
        let cap = seeded(
            &fixture,
            &mut mount,
            if cause == "image" {
                Duration::from_millis(250)
            } else {
                Duration::from_secs(12)
            },
            if cause == "open" {
                Duration::from_millis(250)
            } else {
                Duration::from_secs(10)
            },
        );
        if cause == "socket" {
            age_socket(&fixture, &mut mount, 1_100_000_000);
        } else {
            fixture.time.advance(Duration::from_millis(250));
        }
        let status = parent_status(&fixture, 21, [8; 2]);
        continuation::directory_revalidation(&fixture, 6, status, true);
        start(&mut mount, 4, &cap).unwrap();
        assert_eq!(&procedures(&fixture)[9..], [132, 65537], "{cause}");
        assert_eq!(mount.test_owner().suspect_count(), 0);
        settle(&mut mount, SettledReply::Accepted { entries: 1 });
        assert_eq!(mount.test_page_snapshots()[0].3, false);
        assert!(!pinned(&mut mount, &cap));
    }
}

#[test]
fn a_restart_keeps_its_pin_on_access_and_claims_an_observed_ending() {
    for retry in [false, true] {
        for (version, granted) in [(21, false), (20, true), (20, false)] {
            let fixture = TrialFixture::new();
            let mut owner = fixture.trial_owner();
            let random = SeededRng::new(42);
            let mut mount = started(&fixture, &mut owner, &random);
            let cap = seed_page(&fixture, &mut mount, if retry {
                    Duration::from_millis(250)
                } else {
                    Duration::from_secs(12)
                },);
            let prior = mount.test_page_snapshots();
            assert!(pinned(&mut mount, &cap));
            if !retry {
                // Age only socket freshness so Start must observe fresh replies.
                age_socket(&fixture, &mut mount, 1_100_000_000);
            }
            let status = parent_status(&fixture, version, if granted { [8; 2] } else { [0; 2] });
            continuation::directory_revalidation(&fixture, 6, status, granted);
            let before = procedures(&fixture).len();
            let restarted = if retry {
                let clock = fixture.time.clone();
                crate::mount_tables::MountTables::during_page_build(
                    move || clock.advance(Duration::from_millis(250)),
                    || start(&mut mount, 5, &cap),
                )
            } else {
                start(&mut mount, 5, &cap)
            };
            if granted {
                drop(restarted.unwrap());
            } else {
                assert_eq!(restarted.unwrap_err(), VfsError::Access);
            }
            assert_eq!(
                &procedures(&fixture)[before..],
                if granted {
                    &[132, 65537][..]
                } else {
                    &[132][..]
                }
            );
            assert_eq!(mount.test_owner().suspect_count(), 0);
            assert_eq!(pinned(&mut mount, &cap), version == 21);
            assert_eq!(
                mount.test_page_snapshots(),
                if version == 21 { prior.clone() } else { vec![] }
            );
            mount.check(HeldReply::Answer).unwrap();
            mount.settle(SettledReply::Accepted { entries: 0 });
            assert_eq!(pinned(&mut mount, &cap), version == 21);
            let after = mount.test_page_snapshots();
            if version == 21 {
                assert_eq!(after, prior);
            } else if granted {
                assert_eq!(after.len(), 1);
                assert_eq!((after[0].2, after[0].3), (0, false));
                assert_ne!(after[0].1, prior[0].1);
            } else {
                assert!(after.is_empty());
            }
            assert!(!mount.end());
        }
    }
}

#[test]
fn a_zero_delivery_start_keeps_its_own_pin_until_live_release() {
    let fixture = TrialFixture::new();
    let mut owner = fixture.trial_owner();
    let random = SeededRng::new(42);
    let mut mount = started(&fixture, &mut owner, &random);
    let first = seed_page(&fixture, &mut mount, Duration::from_secs(12),);
    let second = offered_open(&fixture, &mut mount, 5, 6, Duration::from_secs(10));
    assert_eq!(second.handle(), HandleId(2));
    start(&mut mount, 6, &second).unwrap();
    mount.check(HeldReply::Answer).unwrap();
    mount.settle(SettledReply::Accepted { entries: 0 });
    assert!(pinned(&mut mount, &first));
    assert!(pinned(&mut mount, &second));
    let snapshots = mount.test_page_snapshots();
    assert_eq!(snapshots.len(), 2);
    assert_eq!(
        (snapshots[1].0, snapshots[1].2, snapshots[1].3),
        (second.handle(), 0, true)
    );
    assert!(!mount.end());
    file_replies(&fixture, 7, &[&parent_status(&fixture, 21, [8; 2])]);
    information(&mut mount, 7, &first).unwrap();
    assert_eq!(mount.test_page_snapshots(), snapshots);
    assert!(pinned(&mut mount, &second));
    settle(&mut mount, SettledReply::Accepted { entries: 0 });
    mount
        .release(HandleKind::Directory, mount.root(), &second)
        .unwrap();
    assert!(!pinned(&mut mount, &second));
    assert!(pinned(&mut mount, &first));
    assert_eq!(mount.test_page_snapshots(), snapshots[..1]);
}

#[test]
fn cancellation_at_the_kept_byte_sample_precedes_construction() {
    for exhausted in [false, true] {
        let fixture = TrialFixture::new();
        let mut owner = fixture.trial_owner();
        let random = SeededRng::new(42);
        let cancel = Arc::new(Flag::default());
        let mut mount = started_with_cancel(&fixture, &mut owner, &random, cancel.clone());
        let cap = seeded(
            &fixture,
            &mut mount,
            Duration::from_secs(12),
            Duration::from_secs(10),
        );
        if exhausted {
            mount.test_exhaust_page_marks();
        }
        let before = procedures(&fixture);
        // Arrival and deadline, drain, begin, selection precede the byte sample.
        fire_on_sample(&fixture.time, 8, cancel);
        assert_eq!(
            start(&mut mount, 4, &cap).unwrap_err(),
            VfsError::Interrupted
        );
        assert_eq!(
            mount.test_page_effect(),
            (if exhausted { (1 << 47) - 1 } else { 0 }, false)
        );
        mount.check(HeldReply::Answer).unwrap();
        mount.settle(SettledReply::Accepted { entries: 0 });
        assert!(!pinned(&mut mount, &cap));
        assert_eq!(procedures(&fixture), before);
    }
}

#[test]
fn a_count_only_loss_retries_under_the_original_borrow_and_can_end_the_old_snapshot() {
    for prior in [false, true] {
        for version in [21, 20] {
            let fixture = TrialFixture::new();
            let mut owner = fixture.trial_owner();
            let random = SeededRng::new(42);
            let mut mount = started(&fixture, &mut owner, &random);
            let cap = seeded(
                &fixture,
                &mut mount,
                Duration::from_secs(12),
                Duration::from_secs(10),
            );
            if prior {
                start(&mut mount, 4, &cap).unwrap();
                settle(&mut mount, SettledReply::Accepted { entries: 2 });
            }
            let before = procedures(&fixture).len();
            let status = parent_status(&fixture, version, [8; 2]);
            continuation::directory_revalidation(&fixture, 6, status, version == 21);
            let clock = fixture.time.clone();
            let result = crate::mount_tables::MountTables::during_page_build(
                move || clock.advance(Duration::from_millis(1_100)),
                || start(&mut mount, if prior { 5 } else { 4 }, &cap),
            );
            if version == 21 {
                let page = result.unwrap();
                assert_eq!(
                    page.entries()[0].next,
                    Cookie(if prior { 196_609 } else { 131_073 })
                );
                assert_eq!(mount.test_page_effect(), (if prior { 3 } else { 2 }, true));
                drop(page);
            } else {
                assert_eq!(result.unwrap_err(), VfsError::Stale);
                assert!(mount.test_page_snapshots().is_empty());
                assert!(!pinned(&mut mount, &cap));
            }
            assert_eq!(
                &procedures(&fixture)[before..],
                if version == 21 {
                    &[132, 65537][..]
                } else {
                    &[132][..]
                }
            );
            assert_eq!(
                mount.test_owner().suspect_count(),
                if version == 21 { 1 } else { 2 }
            );
            mount.check(HeldReply::Answer).unwrap();
            mount.settle(SettledReply::Accepted { entries: 0 });
            assert!(!pinned(&mut mount, &cap));
            if version == 21 {
                assert!(!mount.test_page_snapshots()[0].3);
            }
            assert!(!mount.end());
        }
    }
}

#[test]
fn an_ended_borrow_cannot_fund_a_fresh_start_attempt() {
    let fixture = TrialFixture::new();
    let mut owner = fixture.trial_owner();
    let random = SeededRng::new(42);
    let mut mount = started(&fixture, &mut owner, &random);
    let cap = seeded(
        &fixture,
        &mut mount,
        Duration::from_secs(30),
        Duration::from_secs(30),
    );
    mount
        .test_owner()
        .test_count_reference(ironafs_time::BootInstant::from_nanos(30_000_000_000));
    fixture.time.advance(Duration::from_secs(29));
    let before = procedures(&fixture);
    let clock = fixture.time.clone();
    assert_eq!(
        crate::mount_tables::MountTables::during_page_build(
            move || clock.advance(Duration::from_secs(1)),
            || start(&mut mount, 4, &cap),
        )
        .unwrap_err(),
        VfsError::Stale
    );
    assert_eq!(mount.test_page_effect(), (1, false));
    assert_eq!(procedures(&fixture), before);
    assert_eq!(mount.test_owner().suspect_count(), 0);
}
