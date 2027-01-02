// SPDX-FileCopyrightText: 2027 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Pinned continuation authority and fresh revalidation of that same cookie.

use super::*;
use fill::parent_status;
use fixture::STATUS_START;
use ironafs_vfs::Cookie;
use page::{page_at, pinned, seed_page, start};

pub(super) fn revalidation(
    fixture: &TrialFixture,
    call: u32,
    status: Vec<u8>,
    data: Option<Vec<u8>>,
) {
    fixture.io.would_block();
    let io = fixture.io.clone();
    fixture.io.after_next_send(move || {
        queue_body(&io, call, endpoint(2), &status);
        if let Some(data) = data {
            let reply_io = io.clone();
            io.after_next_send(move || queue_body(&reply_io, call + 1, endpoint(2), &data));
        }
    });
}

pub(super) fn directory_revalidation(fixture: &TrialFixture, call: u32, status: Vec<u8>, fetch: bool) {
    let data = fetch.then(|| fixture::data_body(&fixture.frames.replies[3][8..STATUS_START], &status));
    revalidation(fixture, call, status, data);
}

#[test]
fn kn1_kn4_f41_f45_local_pages_keep_the_cookie_pin_and_delivered_prefix() {
    for event in [
        "all",
        "zero",
        "partial",
        "replacement",
        "lost",
        "overlap",
        "release",
        "discard",
    ] {
        let fixture = TrialFixture::new();
        let mut owner = fixture.trial_owner();
        let random = SeededRng::new(42);
        let mut mount = started(&fixture, &mut owner, &random);
        let cap = seed_page(&fixture, &mut mount, Duration::from_secs(12));
        let before = procedures(&fixture);
        let old = mount.test_page_snapshots();
        let page = page_at(&mut mount, 5, &cap, Cookie(65_537)).unwrap();
        assert_eq!(page.entries().len(), 2);
        assert_eq!(page.entries()[0].next, Cookie(65_538));
        assert_eq!(mount.test_page_effect(), (1, true));
        assert_eq!(mount.test_page_snapshots(), old);
        assert_eq!(mount.test_crossing_tickets().len(), 0);
        drop(page);
        match event {
            "overlap" => {
                assert_eq!(mount.arrive(RequestId(6)).unwrap_err(), VfsError::Busy);
            }
            "release" => {
                mount
                    .release(HandleKind::Directory, mount.root(), &cap)
                    .unwrap();
            }
            "discard" => {
                mount.forget(mount.root(), 0);
            }
            _ => {
                mount
                    .check(if event == "replacement" {
                        HeldReply::Error
                    } else {
                        HeldReply::Answer
                    })
                    .unwrap();
                mount.settle(if matches!(event, "lost" | "replacement") {
                    SettledReply::NotAccepted
                } else {
                    SettledReply::Accepted {
                        entries: match event {
                            "zero" => 0,
                            "partial" => 1,
                            _ => 2,
                        },
                    }
                });
                let expected = if event == "all" { 3 } else { 2 };
                assert_eq!(mount.test_page_snapshots()[0].2, expected);
                assert!(pinned(&mut mount, &cap));
                let terminal = mount.end();
                assert_eq!(terminal, matches!(event, "lost" | "ended lost"));
                if event == "all" {
                    let eof = page_at(&mut mount, 7, &cap, Cookie(65_539)).unwrap();
                    assert!(eof.entries().is_empty());
                    assert!(eof.ended());
                    settle(&mut mount, SettledReply::Accepted { entries: 0 });
                    assert_eq!(mount.test_page_snapshots()[0].2, 3);
                }
            }
        }
        assert_eq!(procedures(&fixture), before);
        if event == "release" {
            assert!(!pinned(&mut mount, &cap));
            assert!(mount.test_page_snapshots().is_empty());
        } else {
            assert!(pinned(&mut mount, &cap));
        }
    }
}

#[test]
fn kn2_kn5_f22_f23_f40_revalidation_keeps_observation_order_and_endings() {
    for (event, eof) in [
        "same",
        "socket",
        "denied",
        "changed",
        "changed denied",
        "ended lost",
        "ended cancel",
        "undecided",
        "undecided denied",
        "bound",
        "bound granted",
        "bytes",
        "data denied",
        "kind",
        "kind bound",
        "unknown",
        "lost",
        "cancel",
    ]
    .into_iter()
    .flat_map(|event| [(event, false), (event, true)])
    {
        let fixture = TrialFixture::new();
        let mut owner = fixture.trial_owner();
        let random = SeededRng::new(42);
        let cancel = Arc::new(Flag::default());
        let mut mount = started_with_cancel(&fixture, &mut owner, &random, cancel.clone());
        let cap = seed_page(
            &fixture,
            &mut mount,
            if event == "socket" {
                Duration::from_secs(12)
            } else {
                Duration::from_millis(250)
            },
        );
        if eof {
            page_at(&mut mount, 5, &cap, Cookie(65_538)).unwrap();
            settle(&mut mount, SettledReply::Accepted { entries: 1 });
        }
        let old = mount.test_page_snapshots();
        if event == "socket" {
            page::age_socket(&fixture, &mut mount, 1_100_000_000);
        } else {
            fixture.time.advance(Duration::from_millis(250));
        }
        let version = if matches!(
            event,
            "changed"
                | "changed denied"
                | "ended lost"
                | "ended cancel"
                | "undecided"
                | "undecided denied"
                | "bound"
                | "bound granted"
        ) {
            22
        } else {
            21
        };
        let masks = if matches!(event, "denied" | "changed denied" | "bound") {
            [0; 2]
        } else if matches!(event, "undecided" | "undecided denied") {
            [8, 0]
        } else {
            [8; 2]
        };
        let mut status = parent_status(&fixture, version, masks);
        if matches!(event, "kind" | "kind bound") {
            patch(&mut status, 4, 1);
        }
        if event == "unknown" {
            patch(&mut status, 4, 42);
        }
        if matches!(event, "bound" | "bound granted") {
            patch(&mut status, 12, 51_201);
        }
        if event == "kind bound" {
            patch(&mut status, 12, 2_147_221_505);
        }
        let fetch = !matches!(
            event,
            "denied"
                | "changed"
                | "changed denied"
                | "ended lost"
                | "ended cancel"
                | "bound"
                | "bound granted"
                | "kind"
                | "kind bound"
                | "unknown"
        );
        let mut bytes = fixture.frames.replies[3][8..STATUS_START].to_vec();
        if matches!(event, "bytes" | "undecided denied") {
            bytes[0] ^= 1;
        }
        let data_status = parent_status(
            &fixture,
            version,
            if matches!(event, "data denied" | "undecided denied") {
                [0; 2]
            } else {
                [8; 2]
            },
        );
        revalidation(
            &fixture,
            6,
            status,
            fetch.then(|| fixture::data_body(&bytes, &data_status)),
        );
        let before = procedures(&fixture).len();
        let result = page_at(
            &mut mount,
            6,
            &cap,
            Cookie(if eof { 65_539 } else { 65_537 }),
        );
        let expected = match event {
            "denied" | "changed denied" | "data denied" | "undecided denied" => {
                Some(VfsError::Access)
            }
            "changed" | "ended lost" | "ended cancel" | "undecided" | "bytes" | "kind"
            | "kind bound" => Some(VfsError::Stale),
            "unknown" => Some(VfsError::NotSupported),
            "bound" | "bound granted" => Some(VfsError::Protocol),
            _ => None,
        };
        if let Some(error) = expected {
            assert_eq!(result.unwrap_err(), error, "{event}");
        } else {
            let page = result.unwrap();
            if eof {
                assert!(page.entries().is_empty());
                assert!(page.ended());
            } else {
                assert_eq!(page.entries()[0].next, Cookie(65_538));
            }
        }
        assert_eq!(
            &procedures(&fixture)[before..],
            if fetch { &[132, 65537][..] } else { &[132][..] },
            "{event}"
        );
        let ended = matches!(
            event,
            "changed"
                | "changed denied"
                | "ended lost"
                | "ended cancel"
                | "undecided"
                | "undecided denied"
                | "bound"
                | "bound granted"
                | "bytes"
        );
        assert_eq!(pinned(&mut mount, &cap), !ended, "{event}");
        assert_eq!(
            mount.test_page_snapshots(),
            if ended { vec![] } else { old.clone() },
            "{event}"
        );
        if matches!(event, "cancel" | "ended cancel") {
            cancel.fire();
            assert_eq!(mount.check(HeldReply::Answer), Err(VfsError::Interrupted));
            mount.settle(SettledReply::NotAccepted);
        } else {
            mount.check(HeldReply::Answer).unwrap();
            mount.settle(if matches!(event, "lost" | "ended lost") {
                SettledReply::NotAccepted
            } else {
                SettledReply::Accepted {
                    entries: if expected.is_none() && !eof { 2 } else { 0 },
                }
            });
        }
        assert_eq!(pinned(&mut mount, &cap), !ended);
        let terminal = mount.end();
        assert_eq!(terminal, matches!(event, "lost" | "ended lost"));
        if event == "same" {
            revalidation(
                &fixture,
                8,
                parent_status(&fixture, 21, [8; 2]),
                Some(fixture::data_body(&bytes, &data_status)),
            );
            let eof = page_at(&mut mount, 10, &cap, Cookie(65_539)).unwrap();
            assert!(eof.entries().is_empty());
            settle(&mut mount, SettledReply::Accepted { entries: 0 });
            assert_eq!(&procedures(&fixture)[before..], [132, 65537, 132, 65537]);
        }
    }
}

#[test]
fn kn2_kn4_f40_continuation_retry_revalidates_the_surviving_cookie() {
    for changed in [false, true] {
        let fixture = TrialFixture::new();
        let mut owner = fixture.trial_owner();
        let random = SeededRng::new(42);
        let mut mount = started(&fixture, &mut owner, &random);
        let cap = seed_page(&fixture, &mut mount, Duration::from_millis(250));
        let status = parent_status(
            &fixture,
            if changed { 22 } else { 21 },
            if changed { [8, 0] } else { [8; 2] },
        );
        let data_status = parent_status(
            &fixture,
            if changed { 22 } else { 21 },
            if changed { [0; 2] } else { [8; 2] },
        );
        revalidation(
            &fixture,
            6,
            status,
            Some(fixture::data_body(
                &fixture.frames.replies[3][8..STATUS_START],
                &data_status,
            )),
        );
        let before = procedures(&fixture).len();
        let clock = fixture.time.clone();
        let result = crate::mount_tables::MountTables::during_page_build(
            move || clock.advance(Duration::from_millis(250)),
            || page_at(&mut mount, 5, &cap, Cookie(65_537)),
        );
        if changed {
            assert_eq!(result.unwrap_err(), VfsError::Access);
            assert_eq!(mount.directory_kinds(1), Err(VfsError::Protocol));
        } else {
            assert_eq!(result.unwrap().entries()[0].next, Cookie(65_538));
        }
        assert_eq!(mount.test_page_effect().0, 1);
        assert_eq!(&procedures(&fixture)[before..], [132, 65537]);
        assert_eq!(pinned(&mut mount, &cap), !changed);
        mount.check(HeldReply::Answer).unwrap();
        mount.settle(SettledReply::Accepted {
            entries: if changed { 0 } else { 2 },
        });
        assert_eq!(pinned(&mut mount, &cap), !changed);
        assert!(!mount.end());
    }
}

#[test]
fn kn2_local_continuation_claim_checks_each_dependency_without_tickets() {
    for fact in [
        "none",
        "admission pin",
        "byte cancel",
        "count",
        "network",
        "endpoint",
        "period",
        "location link",
        "file link",
        "location permit",
        "file permit",
        "image end",
        "open end",
        "pin",
        "wrong file",
        "wrong cookie",
        "wrong serial",
        "cancel",
        "deadline",
        "stop",
        "service",
        "socket",
        "cancel and gap",
        "deadline and gap",
    ] {
        let fixture = TrialFixture::new();
        let mut owner = fixture.trial_owner();
        let random = SeededRng::new(42);
        let cancel = Arc::new(Flag::default());
        let stop = Arc::new(Flag::default());
        let mut mount = started_with_cancel(&fixture, &mut owner, &random, cancel.clone());
        mount.test_owner().test_kept_stop_watch(stop.clone());
        let cap = seed_page(
            &fixture,
            &mut mount,
            if fact == "image end" {
                Duration::from_millis(250)
            } else {
                Duration::from_secs(12)
            },
        );
        if fact == "admission pin" {
            mount
                .test_owner()
                .test_with_combined_store(|dirs, _, _, _, _| {
                    dirs.directories().end_snapshot(cap.handle())
                })
                .unwrap();
            let resting = fixture.account.reserved();
            let calls = procedures(&fixture);
            assert_eq!(
                page_at(&mut mount, 5, &cap, Cookie(65_537)).unwrap_err(),
                VfsError::Stale
            );
            assert_eq!(fixture.account.reserved(), resting);
            assert_eq!(procedures(&fixture), calls);
            continue;
        }
        if fact == "byte cancel" {
            fire_on_sample(&fixture.time, 8, cancel.clone());
            assert_eq!(
                page_at(&mut mount, 5, &cap, Cookie(65_537)).unwrap_err(),
                VfsError::Interrupted
            );
            assert_eq!(mount.test_page_effect(), (1, false));
            assert!(pinned(&mut mount, &cap));
            continue;
        }
        let before = procedures(&fixture);
        let prior = mount.test_page_snapshots();
        let pressure = reserve_optional_room(&fixture);
        page_at(&mut mount, 5, &cap, Cookie(65_537)).unwrap();
        assert_eq!(fixture.account.reserved(), fixture.account.ceiling());
        assert_eq!(mount.test_crossing_tickets().len(), 0);
        let expected = match fact {
            "none" => Ok(()),
            "count" => {
                fixture.io.read(fixture::suspect());
                Err(VfsError::Stale)
            }
            "image end" => {
                fixture.time.advance(Duration::from_millis(250));
                Err(VfsError::Stale)
            }
            "open end" => {
                mount
                    .test_owner()
                    .test_count_reference(ironafs_time::BootInstant::from_nanos(10_100_000_000));
                fixture.time.advance(Duration::from_secs(10));
                Err(VfsError::Stale)
            }
            "pin" => {
                mount
                    .test_owner()
                    .test_with_combined_store(|dirs, _, _, _, _| {
                        dirs.directories().end_snapshot(cap.handle())
                    })
                    .unwrap();
                Err(VfsError::Stale)
            }
            "wrong cookie" => {
                assert!(mount.test_owner().test_replace_page_cookie(Cookie(65_538)));
                Err(VfsError::Stale)
            }
            "wrong serial" => {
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
            "cancel" => {
                cancel.fire();
                Err(VfsError::Interrupted)
            }
            "deadline" => {
                fixture.time.advance(Duration::from_secs(20));
                Err(VfsError::TimedOut)
            }
            "stop" => {
                stop.fire();
                Err(VfsError::Stale)
            }
            "socket" | "cancel and gap" | "deadline and gap" => {
                script_claim_socket_gap(&fixture, &mut mount, fact, &cancel)
            }
            _ => {
                mount.test_owner().test_change_kept_fact(fact);
                Err(VfsError::Stale)
            }
        };
        assert_eq!(mount.check(HeldReply::Answer), expected, "{fact}");
        mount.settle(if expected.is_ok() {
            SettledReply::Accepted { entries: 0 }
        } else {
            SettledReply::NotAccepted
        });
        if !matches!(fact, "stop" | "service") {
            assert_eq!(mount.test_page_snapshots(), prior, "{fact}");
        }
        assert_eq!(procedures(&fixture), before);
        drop(pressure);
    }
}

#[test]
fn kn5_other_operations_end_all_affected_pins_before_the_next_continuation() {
    for lookup in [false, true] {
        let fixture = TrialFixture::new();
        let mut owner = fixture.trial_owner();
        let random = SeededRng::new(42);
        let mut mount = started(&fixture, &mut owner, &random);
        let first = seed_page(&fixture, &mut mount, Duration::from_millis(250));
        let second = page::offered_open(&fixture, &mut mount, 5, 6, Duration::from_secs(10));
        start(&mut mount, 6, &second).unwrap();
        settle(&mut mount, SettledReply::Accepted { entries: 2 });
        assert_eq!(mount.test_page_snapshots().len(), 2);
        let local_calls = procedures(&fixture);
        page_at(&mut mount, 7, &second, Cookie(131_073)).unwrap();
        settle(&mut mount, SettledReply::Accepted { entries: 0 });
        assert_eq!(procedures(&fixture), local_calls);

        fixture.time.advance(Duration::from_millis(250));
        revalidation(
            &fixture,
            7,
            parent_status(&fixture, 20, if lookup { [0; 2] } else { [8; 2] }),
            None,
        );
        if lookup {
            assert_eq!(
                fill::lookup(&mut mount, 8, b"absent").unwrap_err(),
                VfsError::Access
            );
        } else {
            information(&mut mount, 8, &first).unwrap();
        }
        assert!(mount.test_page_snapshots().is_empty());
        assert!(!pinned(&mut mount, &first));
        assert!(!pinned(&mut mount, &second));
        assert_eq!(mount.test_owner().suspect_count(), 0);
        settle(&mut mount, SettledReply::Accepted { entries: 0 });
        let before = procedures(&fixture);
        for (id, cap) in [(9, &first), (10, &second)] {
            assert_eq!(
                page_at(
                    &mut mount,
                    id,
                    cap,
                    Cookie(if id == 9 { 65_537 } else { 131_073 })
                )
                .unwrap_err(),
                VfsError::Stale
            );
            settle(&mut mount, SettledReply::Accepted { entries: 0 });
        }
        assert_eq!(procedures(&fixture), before);
    }
}
