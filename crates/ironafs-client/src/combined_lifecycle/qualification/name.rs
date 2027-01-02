// SPDX-FileCopyrightText: 2027 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Selection, claims, and fallback for already installed directory images.

use super::*;
use fill::{lookup, offers, parent_status, queue_parent};
use fixture::{STATUS_START, status_body};
use ironafs_proto::Operation;

pub(super) fn seed(
    fixture: &TrialFixture,
    mount: &mut MountRunner<'_, '_, Script>,
    span: Duration,
) {
    seed_with_spans(fixture, mount, span, Duration::from_secs(30));
}

pub(super) fn seed_with_spans(
    fixture: &TrialFixture,
    mount: &mut MountRunner<'_, '_, Script>,
    lookup_span: Duration,
    listing_span: Duration,
) {
    routing::warm(fixture, mount);
    let handed = fixture.time.sample().unwrap().boot;
    let mut replies = offers(handed, 1, 21, Duration::from_secs(30));
    for reply in &mut replies {
        reply.span = if reply.operation == Operation::Lookup {
            lookup_span
        } else {
            listing_span
        };
    }
    mount
        .test_owner()
        .test_supply_promises(crate::combined_model::model_promise, replies);
    queue_parent(
        fixture,
        3,
        &parent_status(fixture, 21, [8; 2]),
        &fixture.frames.replies[3][8..STATUS_START],
    );
    assert_eq!(lookup(mount, 2, b"absent").unwrap_err(), VfsError::NotFound);
    settle(mount, SettledReply::Accepted { entries: 0 });
    assert_eq!(fill::state(mount), (vec![(21, true)], None));
}

#[test]
fn a_kept_absence_claim_checks_live_facts_without_file_tickets() {
    for case in [
        "success",
        "count",
        "network",
        "period",
        "endpoint",
        "location permit",
        "file permit",
        "doubt",
        "socket gap",
        "short drain",
        "full drain",
        "route end",
        "parent end",
        "deadline",
        "cancel",
        "lost write",
        "overlap",
    ] {
        let fixture = TrialFixture::new();
        let mut owner = fixture.trial_owner();
        let random = SeededRng::new(42);
        let cancel = Arc::new(Flag::default());
        let mut mount = started_with_cancel(&fixture, &mut owner, &random, cancel.clone());
        seed(
            &fixture,
            &mut mount,
            if matches!(case, "route end" | "socket gap") {
                Duration::from_secs(30)
            } else {
                Duration::from_millis(250)
            },
        );
        if case == "route end" {
            age_route(&fixture, &mut mount);
            for _ in 0..3 {
                fixture.time.advance(Duration::from_millis(500));
                mount.turn();
            }
        }
        let pressure = reserve_optional_room(&fixture);
        let resting = fixture.account.reserved();
        fixture.time.advance(Duration::from_millis(100));
        let old_ids = mount.test_last_ids();
        assert_eq!(
            lookup(&mut mount, 3, b"absent").unwrap_err(),
            VfsError::NotFound
        );
        assert!(mount.test_crossing_tickets().is_empty());
        assert_eq!(fixture.account.reserved(), fixture.account.ceiling());
        if case == "overlap" {
            assert_eq!(mount.arrive(RequestId(4)).unwrap_err(), VfsError::Busy);
            assert_eq!(fixture.account.reserved(), resting);
            continue;
        }
        if case == "doubt" {
            assert_claim_clock_doubt(&fixture, &mut mount);
            continue;
        }
        let reads = fixture.io.reads();
        if matches!(case, "short drain" | "full drain") {
            let packets = if case == "short drain" { 1_023 } else { 1_024 };
            queue_callback_drain(&fixture, packets);
        }
        let expected = match case {
            "full drain" => Err(VfsError::Stale),
            "count" => {
                fixture.io.read(fixture::suspect());
                Err(VfsError::Stale)
            }
            "network" | "period" | "endpoint" | "location permit" | "file permit" => {
                mount.test_owner().test_change_kept_fact(case);
                Err(VfsError::Stale)
            }
            "route end" => {
                fixture.time.advance(Duration::from_millis(900));
                Err(VfsError::Stale)
            }
            "socket gap" => {
                script_claim_socket_gap(&fixture, &mut mount, case, &cancel)
            }
            "parent end" => {
                fixture.time.advance(Duration::from_millis(150));
                Err(VfsError::Stale)
            }
            "deadline" => {
                fixture.time.advance(Duration::from_secs(20));
                Err(VfsError::TimedOut)
            }
            "cancel" => {
                cancel.fire();
                Err(VfsError::Interrupted)
            }
            _ => Ok(()),
        };
        assert_eq!(mount.check(HeldReply::Answer), expected, "{case}");
        if matches!(case, "short drain" | "full drain") {
            assert_eq!(fixture.io.reads() - reads, 1_024);
            assert_eq!(fixture.io.unread(), usize::from(case == "full drain"));
        }
        mount.settle(if expected.is_ok() && case != "lost write" {
            SettledReply::Accepted { entries: 0 }
        } else {
            SettledReply::NotAccepted
        });
        mount.end();
        assert_eq!(
            procedures(&fixture),
            [527, 533, 132, 527, 533, 132, 132, 65537],
            "{case}"
        );
        assert_eq!(mount.test_last_ids(), old_ids);
        let pair_gone = matches!(
            case,
            "network" | "period" | "endpoint" | "location permit" | "file permit" | "route end"
        );
        assert_eq!(
            fixture.account.reserved(),
            resting - usize::from(pair_gone) * routing::PAIR_BYTES,
            "{case}"
        );
        drop(pressure);
    }
}

pub(super) fn age_route(fixture: &TrialFixture, mount: &mut MountRunner<'_, '_, Script>) {
    for _ in 0..55 {
        fixture.time.advance(Duration::from_millis(500));
        mount.turn();
    }
}

#[test]
fn a_kept_child_requires_its_own_status_and_route() {
    for near_end in [false, true] {
        let fixture = TrialFixture::new();
        let mut owner = fixture.trial_owner();
        let random = SeededRng::new(42);
        let mut mount = started(&fixture, &mut owner, &random);
        seed(&fixture, &mut mount, Duration::from_secs(30));
        fixture.io.would_block();
        if near_end {
            age_route(&fixture, &mut mount);
            queue_plain_location(&fixture, 5);
        }
        queue_body(
            &fixture.io,
            5,
            endpoint(2),
            &status_body(&fixture.frames, 1, 4, [0; 2]),
        );
        assert!(matches!(
            lookup(&mut mount, 3, b"small.txt"),
            Ok(Reply::Entry(_))
        ));
        let tickets = mount.test_crossing_tickets();
        assert_eq!(tickets.len(), if near_end { 3 } else { 1 });
        let found = mount.test_crossing_check().test_files().next().unwrap().0;
        let directory = fill::root_directory(&fixture);
        assert_eq!(found, directory.lookup(b"small.txt").unwrap().unwrap().id);
        let fresh = child_recorded(&mut mount);
        assert_eq!(fresh, Some(near_end));
        assert_eq!(
            &procedures(&fixture)[8..],
            if near_end {
                &[527, 533, 132][..]
            } else {
                &[132]
            }
        );
        settle(&mut mount, SettledReply::Accepted { entries: 0 });
    }
}

pub(super) fn aged_entry(
    fixture: &TrialFixture,
    mount: &mut MountRunner<'_, '_, Script>,
    changed: bool,
) -> Vec<u8> {
    seed(fixture, mount, Duration::from_secs(30));
    age_route(fixture, mount);
    fixture.io.would_block();
    let [mut entry, _] = crossing_entries(&fixture.frames);
    if changed {
        patch(&mut entry, 1044, 17);
    }
    queue_body(&fixture.io, 5, endpoint(0), &entry);
    entry
}

#[test]
fn an_ended_parent_pair_can_only_witness_the_checked_refusal() {
    for after in ["none", "break", "file permit", "other component"] {
        let fixture = TrialFixture::new();
        let mut owner = fixture.trial_owner();
        let random = SeededRng::new(42);
        let mut mount = started(&fixture, &mut owner, &random);
        aged_entry(&fixture, &mut mount, true);
        assert_eq!(
            lookup(&mut mount, 3, b"small.txt").unwrap_err(),
            VfsError::Stale
        );
        assert_eq!(mount.test_crossing_tickets().len(), 1);
        assert_eq!(&procedures(&fixture)[8..], [527]);
        assert_eq!(fill::state(&mut mount), (vec![], None));
        assert!(!mount.test_owner().test_combined_location(None));
        match after {
            "break" => fixture.io.read(fixture::suspect()),
            "file permit" => mount.test_owner().test_change_kept_fact(after),
            "other component" => mount.test_replace_crossing_component(b"mid.bin"),
            _ => {}
        }
        assert_eq!(
            mount.check(HeldReply::Answer),
            if after == "none" {
                Ok(())
            } else {
                Err(VfsError::Stale)
            },
            "{after}"
        );
        mount.settle(SettledReply::NotAccepted);
    }
}

#[test]
fn a_lost_kept_grant_retries_once_and_preserves_the_request() {
    for case in [
        "retry", "margin", "cancel", "stop", "deadline", "break", "abort",
    ] {
        let fixture = TrialFixture::new();
        let mut owner = fixture.trial_owner();
        let random = SeededRng::new(42);
        let cancel = Arc::new(Flag::default());
        let stopping = Arc::new(Flag::default());
        let mut mount = started_with_cancel(&fixture, &mut owner, &random, cancel.clone());
        mount.test_owner().test_kept_stop_watch(stopping.clone());
        seed(
            &fixture,
            &mut mount,
            Duration::from_millis(if case == "margin" { 49 } else { 50 }),
        );
        let pressure = reserve_optional_room(&fixture);
        fixture.io.would_block();
        if matches!(case, "retry" | "cancel" | "stop" | "deadline") {
            fixture.io.send_result(crate::Io::WouldBlock);
        }
        let io = fixture.io.clone();
        let time = fixture.time.clone();
        if case != "margin" {
            fixture.io.after_next_send(move || {
                match case {
                    "retry" | "cancel" => time.advance(Duration::from_millis(50)),
                    "deadline" => time.advance(Duration::from_secs(20)),
                    "break" => io.read(fixture::suspect()),
                    _ => {}
                }
                if case != "abort" {
                    io.would_block();
                }
                if case == "cancel" {
                    cancel.fire();
                }
                if case == "stop" {
                    stopping.fire();
                }
            });
        }
        if matches!(case, "retry" | "margin") {
            file_replies(&fixture, 6, &[&parent_status(&fixture, 21, [0; 2])]);
        } else if case == "abort" {
            routing::queue_abort(&fixture, 5);
        }
        let expected = match case {
            "retry" | "margin" => VfsError::Access,
            "cancel" => VfsError::Interrupted,
            "deadline" => VfsError::TimedOut,
            "abort" => VfsError::Protocol,
            _ => VfsError::Stale,
        };
        assert_eq!(
            lookup(&mut mount, 3, b"small.txt").unwrap_err(),
            expected,
            "{case}"
        );
        assert_eq!(
            fixture.account.reserved(),
            fixture.account.ceiling()
                - usize::from(matches!(case, "stop" | "break")) * routing::PAIR_BYTES,
            "{case}"
        );
        assert_eq!(
            &procedures(&fixture)[8..],
            if case == "retry" {
                &[132, 132][..]
            } else {
                &[132]
            },
            "{case}"
        );
        if matches!(case, "retry" | "margin") {
            assert_eq!(mount.test_crossing_tickets().len(), 1);
            assert_eq!(mount.check(HeldReply::Answer), Ok(()));
        }
        mount.settle(SettledReply::NotAccepted);
        mount.end();
        drop(pressure);
    }
}

#[test]
fn a_refused_resend_preserves_a_live_kept_name_until_its_end() {
    for outcome in ["timely", "expires", "resend"] {
        let fixture = TrialFixture::new();
        let mut owner = fixture.trial_owner();
        let random = SeededRng::new(42);
        let mut mount = started(&fixture, &mut owner, &random);
        seed(
            &fixture,
            &mut mount,
            Duration::from_millis(if outcome == "resend" { 2_000 } else { 1_049 }),
        );
        mount
            .test_owner()
            .test_count_reference(ironafs_time::BootInstant::from_nanos(1_000_000_000));
        fixture.io.would_block();
        let io = fixture.io.clone();
        let clock = fixture.time.clone();
        let timely = status_body(&fixture.frames, 1, 4, [0; 2]);
        let denied = parent_status(&fixture, 21, [0; 2]);
        fixture.io.after_next_send(move || {
            let io = io.clone();
            io.clone().during_next_read(move || {
                clock.advance(Duration::from_millis(950));
                io.clone().during_next_read(move || {
                    clock.advance(Duration::from_millis(50));
                    if outcome == "expires" {
                        io.clone().during_next_read(move || {
                            clock.advance(Duration::from_millis(49));
                        });
                    } else {
                        if outcome == "resend" {
                            let reply_io = io.clone();
                            io.after_next_send(move || {
                                queue_body(&reply_io, 5, endpoint(2), &timely)
                            });
                        } else {
                            queue_body(&io, 5, endpoint(2), &timely);
                            let reply_io = io.clone();
                            io.after_next_send(move || {
                                queue_body(&reply_io, 6, endpoint(2), &denied)
                            });
                        }
                    }
                });
            });
        });
        let result = lookup(&mut mount, 3, b"small.txt");
        assert_eq!(
            mount.test_owner().outgoing_counts().request_retransmits,
            u64::from(outcome == "resend")
        );
        if outcome == "expires" {
            assert_eq!(result.unwrap_err(), VfsError::Stale);
            assert_eq!(&procedures(&fixture)[8..], [132]);
        } else {
            assert!(matches!(result, Ok(Reply::Entry(_))), "{result:?}");
            assert_eq!(&procedures(&fixture)[8..], [132]);
        }
        settle(&mut mount, SettledReply::Accepted { entries: 0 });
    }
}
