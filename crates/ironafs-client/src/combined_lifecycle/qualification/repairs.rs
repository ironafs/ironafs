// SPDX-FileCopyrightText: 2027 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Combined lookup comparison, claim and settlement boundaries.

use std::{cell::Cell, rc::Rc};

use ironafs_proto::Operation;

use super::*;
use crate::owner::{DirectoryEvent, during_directory_decodes};
use fill::{lookup, parent_status, queue_parent, supply};
use fixture::{STATUS_START, data_body, status_body};

#[test]
fn a_retiring_wrong_kind_fetch_still_unlinks_its_file_connection() {
    let fixture = TrialFixture::new();
    let mut owner = fixture.trial_owner();
    let random = SeededRng::new(42);
    let mut mount = started(&fixture, &mut owner, &random);
    name::seed(&fixture, &mut mount, Duration::from_secs(20));
    fixture.io.read(fixture::suspect());
    let plan = parent_status(&fixture, 21, [8; 2]);
    let mut wrong = status_body(&fixture.frames, 9, 2048, [8; 2]);
    patch(&mut wrong, 16, 20);
    file_replies(
        &fixture, 5, &[&plan, &data_body(&fixture.frames.replies[3][8..STATUS_START], &wrong)],
    );
    assert_eq!(
        lookup(&mut mount, 3, b"small.txt").unwrap_err(),
        VfsError::Stale
    );
    let observed = mount.test_crossing_check().test_files().last().unwrap().3;
    assert_eq!(
        observed,
        Some((
            Operation::Lookup,
            ironafs_cache::directory::ObservationUse::Retire
        ))
    );
    assert!(!mount.test_owner().test_combined_location(None));
    assert!(mount.test_owner().test_has_deferred_retirement());
    mount.check(HeldReply::Answer).unwrap();
    mount.settle(SettledReply::NotAccepted);
    assert_eq!(
        mount
            .test_owner()
            .test_with_combined_store(|_, _, _, at, _| at.file.is_none()),
        Some(true)
    );
}

#[test]
fn a_retry_compares_fresh_bytes_under_its_prior_bare_borrow() {
    for lost_location in [false, true] {
        let fixture = TrialFixture::new();
        let mut owner = fixture.trial_owner();
        let random = SeededRng::new(42);
        let mut mount = started(&fixture, &mut owner, &random);
        name::seed(&fixture, &mut mount, Duration::from_millis(49));
        fixture.io.would_block();
        queue_parent(
            &fixture,
            6,
            &parent_status(&fixture, 21, [8; 2]),
            &[0; 2048],
        );
        assert_eq!(
            lookup(&mut mount, 3, b"small.txt").unwrap_err(),
            VfsError::Stale
        );
        assert_eq!(&procedures(&fixture)[8..], [132, 65537]);
        assert!(!mount.test_owner().test_combined_location(None));
        if lost_location {
            mount.test_owner().test_change_kept_fact("location permit");
        }
        assert_eq!(
            mount.check(HeldReply::Answer),
            if lost_location {
                Err(VfsError::Stale)
            } else {
                Ok(())
            }
        );
        mount.settle(SettledReply::NotAccepted);
    }
}

#[test]
fn an_entry_finding_checks_the_borrow_left_by_retry() {
    let mut verdicts = Vec::new();
    for lost in ["none", "file permit", "server"] {
        let fixture = TrialFixture::new();
        let mut owner = fixture.trial_owner();
        let random = SeededRng::new(42);
        let mut mount = started(&fixture, &mut owner, &random);
        name::seed(&fixture, &mut mount, Duration::from_millis(27_549));
        name::age_route(&fixture, &mut mount);
        fixture.io.would_block();
        let [mut entry, _] = crossing_entries(&fixture.frames);
        patch(&mut entry, 1044, 17);
        if lost == "server" {
            patch(&mut entry, 264, 0x1234_5678);
        }
        let io = fixture.io.clone();
        fixture
            .io
            .after_next_send(move || queue_body(&io, 6, endpoint(0), &entry));
        assert_eq!(
            lookup(&mut mount, 3, b"small.txt").unwrap_err(),
            VfsError::Stale
        );
        assert_eq!(&procedures(&fixture)[8..], [527]);
        assert_eq!(mount.test_owner().suspect_count(), 1);
        assert_eq!(
            mount
                .test_owner()
                .test_with_combined_store(|_, routes, _, live, _| {
                    assert!(routes.request().unwrap().borrowed_serial().is_some());
                    live.file.is_none()
                }),
            Some(lost == "server")
        );
        if lost == "file permit" {
            mount.test_owner().test_change_kept_fact(lost);
        }
        verdicts.push(mount.check(HeldReply::Answer));
        mount.settle(SettledReply::NotAccepted);
    }
    assert_eq!(
        verdicts,
        [Ok(()), Err(VfsError::Stale), Err(VfsError::Stale)]
    );
}

#[test]
fn an_optional_parent_fill_cannot_change_a_child_retirement_claim() {
    use ironafs_proto::{FileId, Uniquifier, Vnode, VolumeId};

    for admit_with_parent in [false, true] {
        for offer in [false, true] {
            let fixture = TrialFixture::new();
            let mut owner = fixture.trial_owner();
            let random = SeededRng::new(42);
            let mut mount = started(&fixture, &mut owner, &random);
            routing::warm(&fixture, &mut mount);
            let parent = parent_status(&fixture, 21, [8; 2]);
            let node = routing::lookup_file(&fixture, &mut mount, &parent);
            let child = FileId {
                volume: VolumeId(VOLUME),
                vnode: Vnode(2),
                uniquifier: Uniquifier(2),
            };
            let mut page = fixture.frames.replies[3][8..STATUS_START].to_vec();
            patch(&mut page, 13 * 32 + 4, child.vnode.0);
            patch(&mut page, 13 * 32 + 8, child.uniquifier.0);
            patch(&mut page, 15 * 32 + 4, 8);
            let handed = fixture.time.sample().unwrap().boot;
            let mut promises = fill::offers(handed, 1, 21, Duration::from_secs(30));
            for promise in &mut promises {
                promise.file = child;
            }
            mount
                .test_owner()
                .test_supply_promises(crate::combined_model::model_promise, promises);
            queue_parent(&fixture, 6, &parent, &page);
            assert_eq!(
                fill::lookup_at(&mut mount, 3, node, b"absent")
                .unwrap_err(),
                VfsError::NotFound
            );
            settle(&mut mount, SettledReply::Accepted { entries: 0 });
            assert_eq!(fill::state(&mut mount), (vec![(21, true)], None));

            name::age_route(&fixture, &mut mount);
            fixture.io.read(fixture::suspect());
            queue_plain_location(&fixture, 5);
            let (request, first) = if admit_with_parent {
                (4, 8)
            } else {
                queue_body(&fixture.io, 8, endpoint(2), &parent);
                status(&mut mount, 4).unwrap();
                settle(&mut mount, SettledReply::Accepted { entries: 0 });
                (5, 9)
            };
            if offer {
                supply(
                    &fixture,
                    &mut mount,
                    if admit_with_parent { 3 } else { 1 },
                    21,
                    Duration::from_secs(20),
                );
            }
            // The initial receive above drains suspect. Queue the parent after the
            // route replies when this request itself admits the replacement pair.
            if !admit_with_parent {
                fixture.io.would_block();
            }
            queue_body(&fixture.io, first, endpoint(2), &parent);
            queue_body(
                &fixture.io,
                first + 1,
                endpoint(2),
                &data_body(&fixture.frames.replies[3][8..STATUS_START], &parent),
            );
            queue_body(
                &fixture.io,
                first + 2,
                endpoint(2),
                &parent_status(&fixture, 20, [8; 2]),
            );
            assert_eq!(
                lookup(&mut mount, request, b"small.txt").unwrap_err(),
                VfsError::Stale,
                "{admit_with_parent} {offer}"
            );
            assert_eq!(
                mount.test_crossing_check().test_files().last().unwrap().3,
                Some((
                    Operation::ReadDirectory,
                    ironafs_cache::directory::ObservationUse::Retire
                ))
            );
            assert_eq!(mount.test_owner().suspect_count(), 2);
            assert_eq!(
                borrowed_serial(&mut mount).map(|serial| serial.is_some()),
                Some(!admit_with_parent)
            );
            if !admit_with_parent {
                mount
                    .test_owner()
                    .test_with_combined_store(|directories, routes, key, at, _| {
                        let serial = routes.request().unwrap().borrowed_serial().unwrap();
                        let cutoff = ironafs_time::BootDeadline::after(
                            at.sample.unwrap().boot,
                            Duration::from_secs(1),
                        )
                        .unwrap();
                        directories
                            .directories()
                            .check_retired_borrow(routes, key, serial, None, at, cutoff)
                            .unwrap();
                    })
                    .unwrap();
            }
            mount.check(HeldReply::Answer).unwrap();
            mount.settle(SettledReply::NotAccepted);
        }
    }
}

#[test]
fn combined_startup_claim_checks_cancellation_before_socket_evidence() {
    for (gap, stop, expected) in [
        (Duration::ZERO, false, VfsError::Interrupted),
        (Duration::from_secs(1), false, VfsError::Interrupted),
        (Duration::from_secs(1), true, VfsError::Stale),
        (Duration::from_secs(20), false, VfsError::TimedOut),
    ] {
        let fixture = TrialFixture::new();
        let mut owner = fixture.trial_owner();
        let random = SeededRng::new(42);
        let cancel = Arc::new(Flag::default());
        let flag = if stop {
            let stopping = Arc::new(Flag::default());
            owner.test_kept_stop_watch(stopping.clone());
            stopping
        } else {
            cancel.clone()
        };
        queue_start(&fixture.io, &fixture.frames, 1, &fixture.frames.replies[2]);
        let time = fixture.time.clone();
        fixture.io.after_queued_reads(move || {
            time.samples([Some(Duration::ZERO); 2]);
            time.scripted([Sample::Fire(gap, flag)]);
        });
        assert_eq!(
            start(&fixture, &mut owner, &NAMES[..1], 1000, &random, cancel).unwrap_err(),
            expected,
            "{gap:?}, stop={stop}"
        );
        assert!(!owner.has_trial());
        if stop {
            assert_eq!(owner.stopped(), Some(OwnerStop::Signal));
        }
        assert_eq!(procedures(&fixture), [527, 533, 132]);
    }
}

#[test]
fn an_unfresh_selection_uses_the_fresh_handoff_guard() {
    for kept in [false, true] {
        let fixture = TrialFixture::new();
        let mut owner = fixture.trial_owner();
        let random = SeededRng::new(42);
        let mut mount = started(&fixture, &mut owner, &random);
        let (request, call) = if kept {
            name::seed(&fixture, &mut mount, Duration::from_secs(20));
            (3, 5)
        } else {
            routing::warm(&fixture, &mut mount);
            (2, 3)
        };
        let before = procedures(&fixture).len();
        page::age_socket(&fixture, &mut mount, 1_000_000_000);
        fixture.io.would_block();
        let io = fixture.io.clone();
        let denied = parent_status(&fixture, 21, [0; 2]);
        fixture
            .io
            .after_next_send(move || queue_body(&io, call, endpoint(2), &denied));
        assert_eq!(
            lookup(&mut mount, request, b"absent").unwrap_err(),
            VfsError::Access,
            "kept={kept}"
        );
        assert_eq!(mount.test_owner().suspect_count(), 0);
        assert_eq!(&procedures(&fixture)[before..], [132]);
        settle(&mut mount, SettledReply::Accepted { entries: 0 });
    }
}

#[test]
fn claim_cancellation_precedes_socket_freshness() {
    for name in [b"small.txt".as_slice(), b"absent"] {
        let fixture = TrialFixture::new();
        let mut owner = fixture.trial_owner();
        let random = SeededRng::new(42);
        let cancelled = Arc::new(Flag::default());
        let mut mount = started_with_cancel(&fixture, &mut owner, &random, cancelled.clone());
        name::seed(&fixture, &mut mount, Duration::from_secs(20));
        if name == b"small.txt" {
            file_replies(&fixture, 5, &[&status_body(&fixture.frames, 1, 4, [0; 2])]);
            assert!(matches!(lookup(&mut mount, 3, name), Ok(Reply::Entry(_))));
        } else {
            assert_eq!(lookup(&mut mount, 3, name).unwrap_err(), VfsError::NotFound);
        }
        fixture.time.samples([Some(Duration::ZERO); 4]);
        fixture
            .time
            .scripted([Sample::Fire(Duration::from_secs(1), cancelled)]);
        assert_eq!(mount.check(HeldReply::Answer), Err(VfsError::Interrupted));
        mount.settle(SettledReply::NotAccepted);
    }
}

fn queue_offered_parent(fixture: &TrialFixture, mount: &mut MountRunner<'_, '_, Script>) {
    routing::warm(fixture, mount);
    supply(fixture, mount, 1, 21, Duration::from_secs(20));
    queue_parent(fixture, 3, &parent_status(fixture, 21, [8; 2]), &fixture.frames.replies[3][8..STATUS_START]);
}

#[test]
fn fresh_names_are_guarded_after_their_only_decode() {
    for crossed in [false, true] {
        let fixture = TrialFixture::new();
        let mut owner = fixture.trial_owner();
        let random = SeededRng::new(42);
        let cancel = Arc::new(Flag::default());
        let mut mount = started_with_cancel(&fixture, &mut owner, &random, cancel.clone());
        queue_offered_parent(&fixture, &mut mount);
        let count = Rc::new(Cell::new(0));
        let decodes = count.clone();
        let clock = fixture.time.clone();
        let answer = during_directory_decodes(
            move |event| {
                if event != DirectoryEvent::Decoded {
                    return;
                }
                decodes.set(decodes.get() + 1);
                if crossed {
                    clock.scripted([Sample::Fire(Duration::ZERO, cancel.clone())]);
                }
            },
            || lookup(&mut mount, 2, b"absent"),
        );
        assert_eq!(count.get(), 1);
        assert_eq!(
            answer.unwrap_err(),
            if crossed {
                VfsError::Interrupted
            } else {
                VfsError::NotFound
            }
        );
        assert_eq!(&procedures(&fixture)[6..], [132, 65537]);
        if crossed {
            assert_eq!(fill::state(&mut mount), (vec![], None));
        } else {
            settle(&mut mount, SettledReply::Accepted { entries: 0 });
        }
    }
}

#[test]
fn the_fresh_decoder_drops_before_child_handoff() {
    let fixture = TrialFixture::new();
    let mut owner = fixture.trial_owner();
    let random = SeededRng::new(42);
    let mut mount = started(&fixture, &mut owner, &random);
    queue_offered_parent(&fixture, &mut mount);
    queue_body(
        &fixture.io,
        5,
        endpoint(2),
        &status_body(&fixture.frames, 1, 4, [0; 2]),
    );
    let io = fixture.io.clone();
    let observed = Rc::new(Cell::new(false));
    let disposed = observed.clone();
    let sent = Rc::new(Cell::new(false));
    let child_sent = sent.clone();
    let answer = during_directory_decodes(
        move |event| match event {
            DirectoryEvent::Decoded => {
                let disposed = disposed.clone();
                let child_sent = child_sent.clone();
                io.during_next_send(move || {
                    assert!(
                        disposed.get(),
                        "decoded directory still held at child hand-off"
                    );
                    child_sent.set(true);
                });
            }
            DirectoryEvent::Dropped => disposed.set(true),
        },
        || lookup(&mut mount, 2, b"small.txt"),
    );
    assert!(matches!(answer, Ok(Reply::Entry(_))));
    assert!(observed.get() && sent.get());
    assert_eq!(&procedures(&fixture)[6..], [132, 65537, 132]);
    settle(&mut mount, SettledReply::Accepted { entries: 0 });
}

#[test]
fn kept_claim_checks_request_id_and_holds_the_name_until_settlement() {
    for mismatched in [false, true] {
        let fixture = TrialFixture::new();
        let mut owner = fixture.trial_owner();
        let random = SeededRng::new(42);
        let mut mount = started(&fixture, &mut owner, &random);
        name::seed(&fixture, &mut mount, Duration::from_secs(20));
        file_replies(&fixture, 5, &[&status_body(&fixture.frames, 1, 4, [0; 2])]);
        assert!(matches!(
            lookup(&mut mount, 3, b"small.txt"),
            Ok(Reply::Entry(_))
        ));
        if mismatched {
            mount.test_replace_request_id(RequestId(4));
        }
        assert_eq!(
            mount.check(HeldReply::Answer),
            if mismatched {
                Err(VfsError::Stale)
            } else {
                Ok(())
            }
        );
        assert_eq!(child_recorded(&mut mount), (!mismatched).then_some(false));
        mount.settle(if mismatched {
            SettledReply::NotAccepted
        } else {
            SettledReply::Accepted { entries: 0 }
        });
        assert_eq!(child_recorded(&mut mount), None);
    }
}

#[test]
fn a_false_fill_settlement_ends_serving() {
    let fixture = TrialFixture::new();
    let mut owner = fixture.trial_owner();
    let random = SeededRng::new(42);
    let mut mount = started(&fixture, &mut owner, &random);
    queue_offered_parent(&fixture, &mut mount);
    assert_eq!(
        lookup(&mut mount, 2, b"absent").unwrap_err(),
        VfsError::NotFound
    );
    mount.check(HeldReply::Answer).unwrap();
    assert_eq!(fill::state(&mut mount), (vec![], Some((5, true))));
    mount
        .test_owner()
        .test_with_combined_store(|directories, _, _, _, _| {
            directories.directories().discard_fill();
        })
        .unwrap();
    mount.settle(SettledReply::Accepted { entries: 0 });
    assert!(mount.settlement_failed());
    assert!(mount.end());
    assert_eq!(mount.arrive(RequestId(3)).unwrap_err(), VfsError::Stale);
}

#[test]
fn a_crossed_parent_cannot_witness_an_independent_raw_retirement() {
    // The receive-return sample checks an outstanding call before Rx
    // accepts its reply. Start with the next sample, on the completed path.
    for jump in [Duration::from_secs(1), Duration::from_secs(20)] {
        for samples in 1..64 {
            let fixture = TrialFixture::new();
            let mut owner = fixture.trial_owner();
            let random = SeededRng::new(42);
            let mut mount = started(&fixture, &mut owner, &random);
            name::aged_entry(&fixture, &mut mount, true);
            if jump == Duration::from_secs(1) {
                queue_plain_location(&fixture, 6);
                queue_parent(
                    &fixture,
                    5,
                    &parent_status(&fixture, 21, [8; 2]),
                    &fixture.frames.replies[3][8..STATUS_START],
                );
                queue_body(&fixture.io, 7, endpoint(2), &status_body(&fixture.frames, 1, 4, [0; 2]));
            }
            let clock = fixture.time.clone();
            let boot = clock.boot().unwrap();
            fixture.io.before_read(fixture.io.reads() + 2, move || {
                advance_on_sample(&clock, samples, jump);
            });
            let answer = lookup(&mut mount, 3, b"small.txt");
            let jumped = fixture.time.boot().unwrap() >= boot.checked_add(jump).unwrap();
            let expired = jumped && jump == Duration::from_secs(20);
            assert_eq!(&procedures(&fixture)[8..], [527], "{answer:?}");
            assert_eq!(answer.unwrap_err(), if expired { VfsError::TimedOut } else { VfsError::Stale });
            assert_eq!(mount.test_owner().test_combined_location(None), expired, "sample {samples}");
            let count = mount.test_owner().suspect_count();
            assert_eq!(mount.test_owner().test_kept_parent_vetoed(), jumped && !expired);
            assert_eq!(count, if jumped && !expired { 2 } else { 1 }, "sample {samples}");
            if !expired {
                assert_eq!(
                    mount.check(HeldReply::Answer),
                    Err(if jump == Duration::from_secs(20) {
                        VfsError::TimedOut
                    } else {
                        VfsError::Stale
                    }),
                );
            }
            mount.settle(SettledReply::NotAccepted);
            // The first unused sample belongs to claim or settlement.
            if !jumped {
                assert!(samples > 1);
                break;
            }
            assert!(samples < 63, "did not finish walking the reply samples");
        }
    }
}

#[test]
fn an_unchanged_entry_propagates_the_crossed_parent_before_retry() {
    for retire in [false, true] {
        let fixture = TrialFixture::new();
        let mut owner = fixture.trial_owner();
        let random = SeededRng::new(42);
        let mut mount = started(&fixture, &mut owner, &random);
        let entry = name::aged_entry(&fixture, &mut mount, false);
        fixture.io.would_block();
        if retire {
            let mut changed = entry;
            patch(&mut changed, 1044, 17);
            queue_body(&fixture.io, 6, endpoint(0), &changed);
        } else {
            queue_location(&fixture.io, &fixture.frames, &entry, 6);
        }
        queue_body(
            &fixture.io,
            5,
            endpoint(2),
            &parent_status(&fixture, 21, [0; 2]),
        );
        let before = fixture.time.sample().unwrap().boot;
        let clock = fixture.time.clone();
        fixture.io.before_read(fixture.io.reads() + 2, move || {
            advance_on_sample(&clock, 8, Duration::from_secs(1));
            clock.samples([Some(Duration::from_nanos(1)); 100]);
        });
        assert_eq!(
            lookup(&mut mount, 3, b"small.txt").unwrap_err(),
            if retire {
                VfsError::Stale
            } else {
                VfsError::Access
            }
        );
        if retire {
            assert_eq!(&procedures(&fixture)[8..], [527, 527]);
            assert_eq!(mount.test_owner().suspect_count(), 2);
            fixture.time.clear();
            mount.check(HeldReply::Answer).unwrap();
            mount.settle(SettledReply::NotAccepted);
            continue;
        }
        assert_eq!(&procedures(&fixture)[8..], [527, 527, 533, 132]);
        let elapsed = fixture
            .time
            .sample()
            .unwrap()
            .boot
            .checked_duration_since(before)
            .unwrap();
        assert_eq!(elapsed, Duration::from_nanos(1_000_000_064));
        fixture.time.clear();
        settle(&mut mount, SettledReply::Accepted { entries: 0 });
    }
}

#[test]
fn a_checked_address_retires_the_old_link_after_the_parent_crosses() {
    for samples in 1..64 {
        let fixture = TrialFixture::new();
        let mut owner = fixture.trial_owner();
        let random = SeededRng::new(42);
        let mut mount = started(&fixture, &mut owner, &random);
        name::aged_entry(&fixture, &mut mount, false);
        let mut address = fixture.frames.replies[1].clone();
        patch(&mut address, 56, u32::from_be_bytes([192, 0, 2, 18]));
        queue_body(&fixture.io, 6, endpoint(0), &address);
        let clock = fixture.time.clone();
        fixture.io.before_read(fixture.io.reads() + 3, move || {
            advance_on_sample(&clock, samples, Duration::from_secs(1));
        });

        let answer = lookup(&mut mount, 3, b"small.txt").unwrap_err();
        let crossed = mount.test_owner().suspect_count() != 0;
        fixture.time.clear();
        assert_eq!(&procedures(&fixture)[8..], [527, 533]);
        assert_eq!(
            mount.test_owner().test_with_combined_store(|_, _, _, live, _| live.file.is_none()),
            Some(true),
            "sample {samples}, error {answer:?}"
        );
        assert!(mount.test_owner().test_combined_location(None));
        if crossed {
            assert_eq!(answer, VfsError::Stale);
        }
        mount.settle(SettledReply::NotAccepted);
        if !crossed {
            assert!(samples > 1);
            return;
        }
    }
    panic!("did not finish walking the reply samples");
}

#[test]
fn fresh_attempts_compare_before_refusing_the_abandoned_route_bound() {
    use ironafs_vfs::Cookie;

    for (page, whole, gap) in [
        (false, false, false),
        (false, true, false),
        (true, false, false),
        (true, true, false),
        (false, true, true),
    ] {
        for samples in 1..64 {
            let fixture = TrialFixture::new();
            let mut owner = fixture.trial_owner();
            let random = SeededRng::new(42);
            let mut mount = started(&fixture, &mut owner, &random);
            let span = Duration::from_millis(29_549);
            let cap = if page {
                let cap = page::seeded(&fixture, &mut mount, span, Duration::from_secs(30));
                page::start(&mut mount, 4, &cap).unwrap();
                settle(&mut mount, SettledReply::Accepted { entries: 2 });
                Some(cap)
            } else {
                name::seed(&fixture, &mut mount, span);
                None
            };
            name::age_route(&fixture, &mut mount);
            for _ in 0..4 {
                fixture.time.advance(Duration::from_millis(500));
                mount.turn();
            }
            let before = procedures(&fixture).len();
            let jump = if gap { Duration::from_secs(1) } else { Duration::from_millis(500) };
            let boot = fixture.time.boot().unwrap();
            let status = if whole {
                parent_status(&fixture, 21, [8; 2])
            } else {
                parent_status(&fixture, if page { 22 } else { 20 }, [0; 2])
            };
            let fetch = whole.then(|| data_body(&[0; 2048], &status));
            let [entry, _] = crossing_entries(&fixture.frames);
            let address = fixture.frames.replies[1].clone();
            fixture.io.would_block();
            let io = fixture.io.clone();
            let clock = fixture.time.clone();
            fixture.io.after_next_send(move || {
                let location_call = if page { 5 } else { 6 };
                let file_call = if page { 6 } else { 5 };
                queue_body(&io, location_call, endpoint(0), &entry);
                queue_body(&io, location_call + 1, endpoint(0), &address);
                queue_body(&io, file_call, endpoint(2), &status);
                let mut packets = 3;
                if let Some(fetch) = fetch {
                    queue_body(&io, file_call + 1, endpoint(2), &fetch);
                    packets += fetch.len().div_ceil(1416);
                }
                io.before_read(io.reads() + packets, move || {
                    advance_on_sample(&clock, samples, jump);
                });
            });

            let answer = if let Some(cap) = &cap {
                let clock = fixture.time.clone();
                crate::mount_tables::MountTables::during_page_build(
                    move || clock.advance(Duration::from_millis(49)),
                    || page::page_at(&mut mount, 5, cap, Cookie(65_537)),
                )
                .map(|_| ())
            } else {
                lookup(&mut mount, 3, b"small.txt").map(|_| ())
            };
            let jumped = fixture.time.boot().unwrap() >= boot.checked_add(jump).unwrap();
            fixture.time.clear();
            let calls = procedures(&fixture);
            assert_eq!(
                &calls[before..],
                if whole { &[527, 533, 132, 65537][..] } else { &[527, 533, 132][..] },
                "{page} {whole} sample {samples}"
            );
            assert_eq!(
                answer.unwrap_err(),
                if whole || jumped { VfsError::Stale } else { VfsError::Access },
                "{page} {whole} sample {samples}"
            );
            if gap && jumped {
                assert_eq!(mount.test_owner().suspect_count(), 1);
                assert!(mount.test_owner().test_combined_location(None));
                assert_eq!(fill::state(&mut mount), (vec![(21, true)], None));
            } else if whole {
                assert_eq!(mount.test_owner().suspect_count(), 1);
                assert!(!mount.test_owner().test_combined_location(None));
                assert_eq!(
                    mount.test_crossing_check().test_files().last().unwrap().3,
                    Some((if page { Operation::ReadDirectory } else { Operation::Lookup },
                          ironafs_cache::directory::ObservationUse::Retire)),
                );
            } else if !page {
                assert_eq!(fill::state(&mut mount), (vec![], None));
            }
            if let Some(cap) = &cap {
                assert!(!page::pinned(&mut mount, cap));
            }
            mount.settle(SettledReply::NotAccepted);
            if !jumped {
                assert!(samples > 1);
                break;
            }
            assert!(samples < 63, "did not finish walking the reply samples");
        }
    }
}

#[test]
fn a_handle_reply_on_its_own_ended_route_cannot_compare() {
    for samples in 1..64 {
        let fixture = TrialFixture::new();
        let mut owner = fixture.trial_owner();
        let random = SeededRng::new(42);
        let mut mount = started(&fixture, &mut owner, &random);
        let cap = page::seed_page(&fixture, &mut mount, Duration::from_secs(30));
        let [entry, _] = crossing_entries(&fixture.frames);
        let entry = decode_entry(&fixture, &entry);
        let span = Duration::from_secs(3);
        seed_pair(&mut mount, &entry, span);
        let boot = fixture.time.boot().unwrap();
        let end = boot.checked_add(span).unwrap();
        // Keep the count fixed so the file ticket still passes its own fence.
        mount.test_owner().test_count_reference(end);
        let before = procedures(&fixture).len();
        file_replies(&fixture, 6, &[&parent_status(&fixture, 20, [8; 2])]);
        let clock = fixture.time.clone();
        fixture.io.before_read(fixture.io.reads() + 2, move || {
            advance_on_sample(&clock, samples, span);
        });

        let result = information(&mut mount, 5, &cap).map(|_| ());
        let expired = fixture.time.boot().unwrap() >= end;
        fixture.time.clear();
        assert_eq!(&procedures(&fixture)[before..], [132], "sample {samples}");
        assert_eq!(mount.test_owner().suspect_count(), 0);
        assert_eq!(result, if expired { Err(VfsError::Stale) } else { Ok(()) });
        assert_eq!(page::pinned(&mut mount, &cap), expired, "sample {samples}");
        mount.settle(SettledReply::NotAccepted);
        if !expired {
            assert!(samples > 1);
            return;
        }
    }
    panic!("did not finish walking the reply samples");
}

#[test]
fn a_discard_clears_the_component_before_returning_fresh_room() {
    let fixture = TrialFixture::new();
    let mut owner = fixture.trial_owner();
    let random = SeededRng::new(42);
    let mut mount = started(&fixture, &mut owner, &random);
    name::seed(&fixture, &mut mount, Duration::from_secs(20));
    let pressure = reserve_optional_room(&fixture);
    let resting = fixture.account.reserved();
    assert_eq!(
        lookup(&mut mount, 3, b"absent").unwrap_err(),
        VfsError::NotFound
    );
    let (receipt, kept) = mount.test_finish_with_receipt();
    assert!(!kept);
    assert_eq!(fixture.account.reserved(), fixture.account.ceiling());
    drop(receipt.unwrap());
    assert_eq!(fixture.account.reserved(), resting);
    drop(pressure);
}
