// SPDX-FileCopyrightText: 2027 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Fitted work under retained and fresh directory evidence.

use ironafs_proto::fs::InlineBulkStatus;
use ironafs_vfs::{Cookie, NodeKind};

use super::*;
use continuation::directory_revalidation;
use fill::{parent_status, queue_parent};
use fixture::{STATUS_START, one_reply, requests_on_wire};
use page::{offered_open, page_at, pinned, seed_page, seeded, start};

fn next_kind(fixture: &TrialFixture, call: u32, body: Vec<u8>) {
    let io = fixture.io.clone();
    fixture
        .io
        .after_next_send(move || queue_body(&io, call, endpoint(2), &body));
}

#[test]
fn fitted_local_starts_and_continuations_use_only_the_fitted_ids() {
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
    let directory = fill::root_directory(&fixture);
    let ids = directory
        .indexed_entries()
        .map(|entry| entry.unwrap().0)
        .filter(|entry| !matches!(entry.name, b"." | b".."))
        .map(|entry| entry.id)
        .collect::<Vec<_>>();
    for (request, call, cookie, index) in [(4, 6, Cookie::START, 0), (5, 7, Cookie(65_537), 1)] {
        let before = procedures(&fixture);
        assert!(
            !page_at(&mut mount, request, &cap, cookie)
                .unwrap()
                .entries()
                .is_empty()
        );
        assert!(mount.test_crossing_tickets().is_empty());
        assert_eq!(mount.directory_kinds(0), Err(VfsError::Protocol));
        next_kind(&fixture, call, one_reply());
        assert_eq!(mount.directory_kinds(1), Ok(vec![Some(NodeKind::File)]));
        assert_eq!(mount.directory_kinds(1), Err(VfsError::Protocol));
        assert_eq!(&procedures(&fixture)[before.len()..], [InlineBulkStatus::OPCODE]);
        let request = ironafs_proto::fs::InlineBulkStatus::new(&ids[index..index + 1])
            .unwrap()
            .encode()
            .unwrap();
        assert_eq!(
            &requests_on_wire(&fixture.io).last().unwrap().0[28..],
            request
        );
        settle(&mut mount, SettledReply::Accepted { entries: 1 });
        assert!(pinned(&mut mount, &cap));
    }
    let calls = procedures(&fixture);
    page_at(&mut mount, 6, &cap, Cookie(65_538)).unwrap();
    let deadline = mount.test_deadline();
    let other = mount
        .test_owner()
        .test_with_combined_store(|_, routes, _, _, _| routes.test_other_serial())
        .unwrap();
    let cancel: ironafs_time::WatchRef = Arc::new(Flag::default());
    assert_eq!(
        mount.test_owner().page_kinds(
            &ids[2..3],
            crate::owner::PageEvidence::Local(cap.handle(), other),
            deadline,
            &cancel,
        ),
        (vec![None], None)
    );
    assert_eq!(procedures(&fixture), calls);
    assert_eq!(mount.check(HeldReply::Answer), Err(VfsError::Stale));
    mount.settle(SettledReply::NotAccepted);
    assert!(!mount.end());
}

#[test]
fn fits_kinds_under_required_and_optional_page_ends() {
    for mode in ["local", "offered", "offered expires"] {
        let local = mode == "local";
        let expires = mode == "offered expires";
        let fixture = TrialFixture::new();
        let mut owner = fixture.trial_owner();
        let random = SeededRng::new(42);
        let mut mount = started(&fixture, &mut owner, &random);
        let span = Duration::from_millis(1_750);
        let (cap, request, call) = if local {
            (
                seeded(&fixture, &mut mount, span, Duration::from_secs(10)),
                4,
                6,
            )
        } else {
            routing::warm(&fixture, &mut mount);
            let cap = offered_open(&fixture, &mut mount, 2, 3, span);
            fill::supply(&fixture, &mut mount, 1, 21, Duration::from_secs(12));
            queue_parent(
                &fixture,
                4,
                &parent_status(&fixture, 21, [8; 2]),
                &fixture.frames.replies[3][8..STATUS_START],
            );
            (cap, 3, 6)
        };
        start(&mut mount, request, &cap).unwrap();
        mount
            .test_owner()
            .test_count_reference(ironafs_time::BootInstant::from_nanos(3_000_000_000));
        let before = procedures(&fixture);
        let io = fixture.io.clone();
        let time = fixture.time.clone();
        fixture.io.after_next_send(move || {
            io.clone().during_next_read(move || {
                time.advance(Duration::from_millis(if expires { 1_800 } else { 800 }));
            });
            queue_body(&io, call, endpoint(2), &one_reply());
        });
        assert_eq!(mount.directory_kinds(1), Ok(vec![None]), "{mode}");
        assert_eq!(&procedures(&fixture)[before.len()..], [InlineBulkStatus::OPCODE]);
        assert_eq!(mount.check(HeldReply::Answer), Ok(()), "{mode}");
        mount.settle(SettledReply::Accepted { entries: 1 });
        assert!(!mount.end());
        assert_eq!(pinned(&mut mount, &cap), !expires, "{mode}");
    }
}

fn queue_revalidation(fixture: &TrialFixture, call: u32) {
    directory_revalidation(fixture, call, parent_status(fixture, 21, [8; 2]), true);
}

#[test]
fn revalidated_and_empty_pages_keep_their_original_kind_evidence() {
    let fixture = TrialFixture::new();
    let mut owner = fixture.trial_owner();
    let random = SeededRng::new(42);
    let mut mount = started(&fixture, &mut owner, &random);
    let cap = seed_kind_page(&fixture, &mut mount, true);
    let before = procedures(&fixture).len();
    page_at(&mut mount, 5, &cap, Cookie(65_538)).unwrap();
    assert_eq!(mount.test_crossing_tickets().len(), 2);
    next_kind(&fixture, 8, one_reply());
    assert_eq!(mount.directory_kinds(1), Ok(vec![Some(NodeKind::File)]));
    settle(&mut mount, SettledReply::Accepted { entries: 1 });
    queue_revalidation(&fixture, 9);
    let page = page_at(&mut mount, 6, &cap, Cookie(65_539)).unwrap();
    assert!(page.entries().is_empty());
    assert_eq!(mount.directory_kinds(0), Err(VfsError::Protocol));
    assert_eq!(
        &procedures(&fixture)[before..],
        [132, 65_537, InlineBulkStatus::OPCODE, 132, 65_537]
    );
    settle(&mut mount, SettledReply::Accepted { entries: 0 });
}

fn seed_kind_page(
    fixture: &TrialFixture,
    mount: &mut MountRunner<'_, '_, Script>,
    fresh: bool,
) -> HandleCap {
    let span = if fresh { Duration::from_millis(250) } else { Duration::from_secs(12) };
    let cap = seed_page(fixture, mount, span);
    if fresh {
        fixture.time.advance(span);
        queue_revalidation(fixture, 6);
    }
    cap
}

#[test]
fn interrupted_kind_send_repeats_only_through_half_the_window() {
    for fresh in [false, true] {
        for offset in [0, 1] {
            let fixture = TrialFixture::new();
            let mut owner = fixture.trial_owner();
            let random = SeededRng::new(42);
            let mut mount = started(&fixture, &mut owner, &random);
            let cap = seed_kind_page(&fixture, &mut mount, fresh);
            page_at(&mut mount, 5, &cap, Cookie(65_538)).unwrap();
            assert_eq!(
                mount.test_crossing_tickets().len(),
                if fresh { 2 } else { 0 }
            );
            let before = procedures(&fixture).len();
            fixture
                .io
                .send_result(crate::Io::Error(ErrorKind::Interrupted));
            let io = fixture.io.clone();
            let clock = fixture.time.clone();
            fixture.io.after_next_send(move || {
                clock.advance(Duration::from_nanos(500_000_000 + offset));
                queue_body(&io, if fresh { 8 } else { 6 }, endpoint(2), &one_reply());
            });
            let expected = (offset == 0).then_some(NodeKind::File);
            assert_eq!(
                mount.directory_kinds(1),
                Ok(vec![expected]),
                "{fresh} {offset}"
            );
            let requests = requests_on_wire(&fixture.io);
            let attempts = &requests[before..];
            assert_eq!(attempts.len(), if offset == 0 { 2 } else { 1 });
            if let [first, repeat] = attempts {
                assert_eq!(&first.0[8..12], &repeat.0[8..12]);
            }
            assert_eq!(mount.test_owner().test_kind_state(), (0, 0, offset != 0));
            settle(&mut mount, SettledReply::Accepted { entries: 1 });
        }
    }
}

#[test]
fn kind_silence_and_malformed_replies_hold_the_link_until_settlement() {
    for event in [
        "write",
        "lost write",
        "replacement",
        "release",
        "overlap",
        "proof tie",
        "proof tie before receive",
        "count tie",
        "count before K",
        "ticket tie",
        "malformed",
        "late good",
        "late malformed",
        "late malformed at end",
        "cancel",
        "retry write",
        "retry lost write",
        "retry replacement",
        "retry overlap",
        "retry release",
        "retry cancel",
        "retry count before K",
        "retry ticket tie",
    ] {
        let retry = event.starts_with("retry ");
        let event = event.strip_prefix("retry ").unwrap_or(event);
        let fixture = TrialFixture::new();
        let mut owner = fixture.trial_owner();
        let random = SeededRng::new(42);
        let cancel = Arc::new(Flag::default());
        let mut mount = started_with_cancel(&fixture, &mut owner, &random, cancel.clone());
        let span = match (retry, event) {
            (true, _) | (_, "ticket tie") => Duration::from_millis(250),
            (_, "proof tie" | "proof tie before receive" | "late malformed at end") => {
                Duration::from_millis(1_750)
            }
            _ => Duration::from_secs(12),
        };
        let cap = seed_page(&fixture, &mut mount, span);
        let call = if retry || event == "ticket tie" {
            if !retry {
                fixture.time.advance(span);
            }
            queue_revalidation(&fixture, 6);
            8
        } else {
            6
        };
        let snapshot = mount.test_page_snapshots();
        let page = if retry {
            let time = fixture.time.clone();
            crate::mount_tables::MountTables::during_page_build(
                move || time.advance(span),
                || page_at(&mut mount, 5, &cap, Cookie(65_538)),
            )
            .unwrap()
        } else {
            page_at(&mut mount, 5, &cap, Cookie(65_538)).unwrap()
        };
        assert_eq!(
            mount.test_crossing_tickets().len(),
            if call == 8 { 2 } else { 0 }
        );
        assert_eq!(page.entries().len(), 1);
        drop(page);
        let before = procedures(&fixture).len();
        if !matches!(event, "count tie" | "ticket tie") {
            mount
                .test_owner()
                .test_count_reference(ironafs_time::BootInstant::from_nanos(3_000_000_000));
        }
        match event {
            "proof tie before receive" => {
                let clock = fixture.time.clone();
                let at = fixture.time.sample().unwrap().boot;
                assert_eq!(
                    mount.test_owner().test_route_end().unwrap().remaining(at),
                    Duration::from_millis(1_750)
                );
                fixture.io.after_next_send(move || {
                    clock.samples([Some(Duration::ZERO), Some(Duration::ZERO), Some(span)]);
                });
            }
            "cancel" => fixture.io.after_next_send(move || cancel.fire()),
            "count before K" => {
                let clock = fixture.time.clone();
                let io = fixture.io.clone();
                fixture.io.after_next_send(move || {
                    io.read(fixture::suspect());
                    io.during_next_read(move || {
                        clock.samples([Some(Duration::ZERO), Some(Duration::from_secs(1))]);
                    });
                });
            }
            "malformed" | "late good" | "late malformed" | "late malformed at end" => {
                let mut body = one_reply();
                if event != "late good" {
                    fixture::patch(&mut body, 0, 2);
                }
                if event != "malformed" {
                    let delay = if event == "late malformed at end" {
                        span
                    } else {
                        Duration::from_secs(1)
                    };
                    let clock = fixture.time.clone();
                    let io = fixture.io.clone();
                    fixture.io.after_next_send(move || {
                        queue_body(&io, call, endpoint(2), &body);
                        io.after_next_send(move || clock.advance(delay));
                    });
                } else {
                    next_kind(&fixture, call, body);
                }
            }
            _ => {
                let clock = fixture.time.clone();
                let delay = if event == "proof tie" {
                    span
                } else {
                    Duration::from_secs(2)
                };
                fixture.io.after_next_send(move || clock.advance(delay));
            }
        }
        let hints = mount.directory_kinds(1);
        let expected = match event {
            "cancel" => {
                assert_eq!(hints, Err(VfsError::Interrupted));
                (0, 0, true)
            }
            "malformed" | "late malformed" | "late malformed at end" => {
                assert_eq!(hints, Ok(vec![None]));
                (0, 1, true)
            }
            "late good" => {
                assert_eq!(hints, Ok(vec![None]));
                (0, 0, false)
            }
            "count before K" => {
                assert_eq!(hints, Ok(vec![None]));
                (0, 0, true)
            }
            _ => {
                assert_eq!(hints, Ok(vec![None]));
                (1, 0, true)
            }
        };
        assert_eq!(mount.test_owner().test_kind_state(), expected, "{event}");
        assert_eq!(&procedures(&fixture)[before..], [InlineBulkStatus::OPCODE]);
        match event {
            "release" => {
                let instant = fixture.time.sample().unwrap().boot;
                fixture.time.samples([Some(Duration::from_nanos(1)); 3]);
                mount
                    .release(HandleKind::Directory, mount.root(), &cap)
                    .unwrap();
                assert_eq!(
                    fixture.time.sample().unwrap().boot,
                    instant.checked_add(Duration::from_nanos(1)).unwrap()
                );
                fixture.time.clear();
                assert!(mount.test_owner().test_kind_state().2);
                assert!(!pinned(&mut mount, &cap));
                mount.turn();
                assert!(!mount.test_owner().test_kind_state().2);
                continue;
            }
            "overlap" => {
                assert_eq!(mount.arrive(RequestId(6)).unwrap_err(), VfsError::Busy);
                assert_eq!(mount.test_page_snapshots(), snapshot);
                mount.turn();
                assert!(!mount.test_owner().test_kind_state().2);
                continue;
            }
            _ => {}
        }
        let (held, verdict, accepted) = match event {
            "write" | "malformed" | "late good" | "late malformed" => {
                (HeldReply::Answer, Ok(()), true)
            }
            "lost write" => (HeldReply::Answer, Ok(()), false),
            "proof tie"
            | "proof tie before receive"
            | "count tie"
            | "count before K"
            | "ticket tie"
            | "late malformed at end" => (HeldReply::Answer, Err(VfsError::Stale), false),
            "cancel" => (HeldReply::Answer, Err(VfsError::Interrupted), false),
            _ => (HeldReply::Error, Ok(()), false),
        };
        assert_eq!(mount.check(held), verdict, "{event}");
        assert_eq!(mount.test_owner().test_kind_state(), expected, "{event}");
        mount.settle(if accepted {
            SettledReply::Accepted { entries: 1 }
        } else {
            SettledReply::NotAccepted
        });
        assert_eq!(
            mount.test_owner().test_kind_state(),
            (expected.0, expected.1, false),
            "{event}"
        );
        if !accepted {
            assert_eq!(mount.test_page_snapshots(), snapshot, "{event}");
        }
    }
}


#[test]
fn a_second_silence_at_a_lost_page_suppresses_kinds_after_reconnection() {
    let fixture = TrialFixture::new();
    let mut owner = fixture.trial_owner();
    let random = SeededRng::new(42);
    let mut mount = started(&fixture, &mut owner, &random);
    let cap = seed_page(&fixture, &mut mount, Duration::from_secs(12));
    let cookie = Cookie(65_538);
    let tick = |time: &Time| time.advance(Duration::from_secs(1));

    assert_eq!(page_at(&mut mount, 5, &cap, cookie).unwrap().entries().len(), 1);
    assert!(mount.test_crossing_tickets().is_empty());
    mount.test_owner().test_count_reference(ironafs_time::BootInstant::from_nanos(3_000_000_000));
    let clock = fixture.time.clone();
    fixture.io.after_next_send(move || tick(&clock));
    assert_eq!(mount.directory_kinds(1), Ok(vec![None]));
    assert_eq!(mount.test_owner().test_kind_state(), (1, 0, true));
    settle(&mut mount, SettledReply::Accepted { entries: 1 });
    assert_eq!(mount.test_owner().test_kind_state(), (1, 0, false));

    let (peer, service, wire) = endpoint(2);
    let plan = parent_status(&fixture, 21, [8; 2]);
    let data = fixture::data_body(&fixture.frames.replies[3][8..STATUS_START], &plan);
    for (request, vl_call, next_wire) in [(6, 5, wire + 4), (7, 7, wire + 8)] {
        // Retiring the file link ended its pair. The pinned cookie can
        // still be revalidated against the whole directory on the new link.
        queue_plain_location(&fixture, vl_call);
        queue_body(&fixture.io, 1, (peer, service, next_wire), &plan);
        queue_body(&fixture.io, 2, (peer, service, next_wire), &data);
        let resumed = procedures(&fixture).len();
        let page = page_at(&mut mount, request, &cap, cookie).unwrap();
        assert_eq!(page.entries().len(), 1);
        assert_eq!(mount.test_crossing_tickets().len(), 4);
        assert_eq!(&procedures(&fixture)[resumed..], [527, 533, 132, 65_537]);
        if request == 6 {
            assert_eq!(mount.test_owner().test_kind_state(), (1, 0, false));
            let now = fixture.time.sample().unwrap().boot;
            mount.test_owner().test_count_reference(now);
            let clock = fixture.time.clone();
            fixture.io.after_next_send(move || tick(&clock));
            assert_eq!(mount.directory_kinds(1), Ok(vec![None]));
            assert_eq!(&procedures(&fixture)[resumed + 4..], [InlineBulkStatus::OPCODE]);
            assert_eq!(mount.test_owner().test_kind_state(), (0, 1, true));
            assert_eq!(mount.check(HeldReply::Answer), Err(VfsError::Stale));
            mount.settle(SettledReply::NotAccepted);
            assert!(!mount.end());
            assert_eq!(mount.test_owner().test_kind_state(), (0, 1, false));
        } else {
            assert_eq!(mount.directory_kinds(1), Ok(vec![None]));
            assert_eq!(procedures(&fixture).len(), resumed + 4);
            settle(&mut mount, SettledReply::Accepted { entries: 1 });
            assert_eq!(mount.test_owner().test_kind_state(), (0, 1, false));
        }
    }
    let connections: Vec<_> = requests_on_wire(&fixture.io).iter()
        .filter(|(packet, _)| packet[28..32] == InlineBulkStatus::OPCODE.to_be_bytes())
        .map(|(packet, _)| u32::from_be_bytes(packet[4..8].try_into().unwrap()))
        .collect();
    assert_eq!(connections, [wire, wire + 4]);
}

#[test]
fn combined_kind_local_failures_add_no_record() {
    for (fault, fresh) in [
        ("cancel", false),
        ("clock", true),
        ("socket", true),
        ("policy", false),
        ("permit", false),
        ("permit", true),
        ("closure", false),
        ("closure", true),
    ] {
        let fixture = TrialFixture::new();
        let mut owner = fixture.trial_owner();
        let random = SeededRng::new(42);
        let cancel = Arc::new(Flag::default());
        let mut mount = started_with_cancel(&fixture, &mut owner, &random, cancel.clone());
        let cap = seed_kind_page(&fixture, &mut mount, fresh);
        assert_eq!(page_at(&mut mount, 5, &cap, Cookie(65_538)).unwrap().entries().len(), 1);
        assert_eq!(mount.test_crossing_tickets().len(), if fresh { 2 } else { 0 });
        let before = procedures(&fixture).len();
        match fault {
            "cancel" => fixture.io.after_next_send(move || cancel.fire()),
            "clock" => {
                let clock = fixture.time.clone();
                fixture.io.after_next_send(move || clock.fail_next_wait());
            }
            "socket" => {
                let deadline = mount.test_deadline();
                let tickets = mount.test_crossing_tickets().to_vec();
                mount.test_owner().test_kind_without_socket_freshness(deadline, cancel, &tickets);
            }
            "policy" => mount.test_owner().test_change_kept_fact("withdraw policy"),
            "permit" => mount.test_owner().test_change_kept_fact("file permit"),
            "closure" => mount.test_owner().test_change_kept_fact("close file"),
            _ => panic!("unknown kind case"),
        }
        if fault == "clock" {
            stopped(|| mount.directory_kinds(1), crate::SendCutoff::Clock);
        } else if fault != "socket" {
            let result = mount.directory_kinds(1);
            let expected = match (fault, fresh) {
                ("cancel", _) => Err(VfsError::Interrupted),
                ("closure" | "permit", false) => Ok(vec![None]),
                _ => Err(VfsError::Stale),
            };
            assert_eq!(result, expected, "{fault}, fresh={fresh}");
        }
        let (strikes, skips, _) = mount.test_owner().test_kind_state();
        assert_eq!((strikes, skips), (0, 0), "{fault}, fresh={fresh}");
        assert_eq!(&procedures(&fixture)[before..], if matches!(fault, "cancel" | "clock") { &[InlineBulkStatus::OPCODE][..] } else { &[] }, "{fault}, fresh={fresh}");
    }
    check_handed_kind_losses();
}

fn check_handed_kind_losses() {
    for (fault, fresh) in [
        ("close file", true),
        ("file permit", false),
        ("withdraw policy", true),
        ("doubt", true),
        ("admission", false),
    ] {
        let fixture = TrialFixture::new();
        let mut owner = fixture.trial_owner();
        let random = SeededRng::new(42);
        let cancel = Arc::new(Flag::default());
        let mut mount = started_with_cancel(&fixture, &mut owner, &random, cancel.clone());
        let cap = seed_kind_page(&fixture, &mut mount, fresh);
        assert_eq!(page_at(&mut mount, 5, &cap, Cookie(65_538)).unwrap().entries().len(), 1);
        let tickets = mount.test_crossing_tickets().to_vec();
        assert_eq!(tickets.len(), if fresh { 2 } else { 0 });
        let before = procedures(&fixture).len();
        let deadline = mount.test_deadline();
        mount.test_owner().test_hand_page_kind(deadline, cancel, &tickets);
        assert_eq!(&procedures(&fixture)[before..], [InlineBulkStatus::OPCODE], "{fault}");
        if fault == "doubt" {
            let mut stamp = fixture.time.sample().unwrap();
            stamp.doubt.boot += 1;
            fixture.time.scripted([Sample::Exact(stamp)]);
            stopped(|| mount.test_owner().test_take_kind_refusal(&tickets), crate::SendCutoff::Clock);
        } else {
            mount.test_owner().test_change_kept_fact(fault);
            fixture.time.advance(Duration::from_secs(1));
            assert_eq!(mount.test_owner().test_take_kind_refusal(&tickets), ironafs_rx::NotSentCause::Closed, "{fault}");
        }
        let (strikes, skips, _) = mount.test_owner().test_kind_state();
        assert_eq!((strikes, skips), (0, 0), "{fault}");
        if fault != "doubt" {
            assert_eq!(mount.check(HeldReply::Answer), Err(VfsError::Stale), "{fault}");
            mount.settle(SettledReply::NotAccepted);
        }
        assert_eq!(&procedures(&fixture)[before..], [InlineBulkStatus::OPCODE], "{fault}");
    }
}
