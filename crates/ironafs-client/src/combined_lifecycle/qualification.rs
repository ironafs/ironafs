// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Fresh location qualification and checked volume retirement.

#![deny(unused_must_use)]

mod call_mix;
mod continuation;
mod fill;
mod kinds;
mod name;
mod observation;
mod open;
mod page;
mod repairs;
mod routing;

use std::io::ErrorKind;

use ironafs_cache::{
    location::LocationUse,
    proof::TicketIdentity,
    routes::{
        Address, Entry, IdentityCheck, LocationCall, Replies, RequestMode, RouteValues,
        SiteIdentity,
    },
};
use ironafs_proto::vl::{Lookup, LookupDiagnostics, Version};
use ironafs_time::BootDeadline;
use ironafs_vfs::HandleCap;

use super::*;
use crate::owner::{prepared::script::{Sample, Time, callback}, stopped};
use fixture::{VOLUME, endpoint, patch, queue_body};

fn child_recorded(mount: &mut MountRunner<'_, '_, Script>) -> Option<bool> {
    mount
        .test_owner()
        .test_with_combined_store(|dirs, _, _, _, _| dirs.directories().test_child_location())
        .flatten()
}

fn borrowed_serial(
    mount: &mut MountRunner<'_, '_, Script>,
) -> Option<Option<ironafs_cache::routes::RouteSerial>> {
    mount.test_owner().test_with_combined_store(|_, routes, _, _, _| {
        routes.request().unwrap().borrowed_serial()
    })
}

fn live_fence(mount: &mut MountRunner<'_, '_, Script>) -> Option<ironafs_cache::proof::Fence> {
    mount.test_owner().test_with_combined_store(|_, _, _, live, _| live.fence)
}

fn decode_entry<'a>(fixture: &'a TrialFixture, entry: &'a [u8]) -> ironafs_proto::vl::LookupReply<'a> {
    let name = fixture.frames.name;
    Lookup::new(name, name, Version::ReadWrite)
        .unwrap()
        .decode(entry, &mut LookupDiagnostics::default())
        .unwrap()
}

fn settle(mount: &mut MountRunner<'_, '_, Script>, outcome: SettledReply) {
    mount.check(HeldReply::Answer).unwrap();
    mount.settle(outcome);
    assert!(!mount.end());
}

fn file_replies(fixture: &TrialFixture, first: u32, bodies: &[&[u8]]) {
    fixture.io.would_block();
    for (call, body) in (first..).zip(bodies) {
        queue_body(&fixture.io, call, endpoint(2), body);
    }
}

fn open_directory(
    fixture: &TrialFixture,
    mount: &mut MountRunner<'_, '_, Script>,
    id: u64,
    vl: u32,
    file: u32,
) -> HandleCap {
    queue_status(fixture, vl, file);
    let handle = open::opendir(mount, id).unwrap();
    settle(mount, SettledReply::Accepted { entries: 0 });
    handle
}

fn information(
    mount: &mut MountRunner<'_, '_, Script>,
    id: u64,
    handle: &HandleCap,
) -> Result<Reply, VfsError> {
    handle_answer(mount, id, |node| MountRequest::GetInformation {
        handle,
        node,
    })
}

fn handle_answer<'request>(
    mount: &mut MountRunner<'_, '_, Script>,
    id: u64,
    request: impl FnOnce(ironafs_vfs::NodeId) -> MountRequest<'request>,
) -> Result<Reply, VfsError> {
    let ingress = mount.arrive(RequestId(id)).unwrap();
    mount
        .answer(
            &Envelope {
                binding: BINDING,
                ingress,
                extensions: Extensions::new(),
            },
            request(mount.root()),
        )
        .outcome
}

#[test]
fn first_possible_send_keeps_its_pre_sample() {
    let fixture = TrialFixture::new();
    let mut owner = fixture.trial_owner();
    let random = SeededRng::new(42);
    let mut mount = started(&fixture, &mut owner, &random);
    let before = fixture.time.sample().unwrap();
    fixture
        .io
        .send_result(crate::Io::Error(ErrorKind::Interrupted));
    fixture
        .io
        .send_result(crate::Io::Error(ErrorKind::Interrupted));
    let clock = fixture.time.clone();
    fixture
        .io
        .after_next_send(move || clock.advance(Duration::from_millis(100)));
    queue_status(&fixture, 3, 2);
    assert!(matches!(status(&mut mount, 1), Ok(Reply::Attributes(_))));
    let [first, address, _] = mount.test_crossing_tickets() else {
        panic!("expected fresh prefix");
    };
    let (sent, fence) = first.test_location_send().unwrap();
    let (resolved, address_fence) = address.test_location_send().unwrap();
    assert_eq!(sent, before);
    assert!(fence.is_some() && address_fence.is_some());
    assert!(resolved.boot > sent.boot);
    assert_eq!(procedures(&fixture), [527, 533, 132, 527, 527, 533, 132]);
    settle(&mut mount, SettledReply::Accepted { entries: 0 });
}

#[test]
fn blocked_entry_retry_preserves_its_admitted_fence() {
    use std::{cell::Cell, rc::Rc};

    let fixture = TrialFixture::new();
    let mut owner = fixture.trial_owner();
    let random = SeededRng::new(42);
    let mut mount = started(&fixture, &mut owner, &random);
    let before = live_fence(&mut mount).unwrap();
    let retry = Rc::new(Cell::new(None));
    let sent = retry.clone();
    let clock = fixture.time.clone();
    let io = fixture.io.clone();
    let [entry, _] = crossing_entries(&fixture.frames);
    let address = fixture.frames.replies[1].clone();
    let status_body = fixture.frames.replies[2].clone();
    fixture.io.would_block();
    fixture.io.send_result(crate::Io::WouldBlock);
    fixture.io.after_next_send(move || {
        clock.advance(Duration::from_secs(1));
        io.would_block();
        let after = io.clone();
        io.after_next_send(move || {
            sent.set(Some(clock.sample().unwrap()));
            clock.advance(Duration::from_secs(1));
            queue_body(&after, 3, endpoint(0), &entry);
            after.would_block();
            queue_body(&after, 4, endpoint(0), &address);
            queue_body(&after, 2, endpoint(2), &status_body);
        });
    });
    assert!(matches!(status(&mut mount, 1), Ok(Reply::Attributes(_))));
    let [entry, address, _] = mount.test_crossing_tickets() else {
        panic!("expected both location calls and status");
    };
    let (handed, entry_fence) = entry.test_location_send().unwrap();
    let (_, address_fence) = address.test_location_send().unwrap();
    assert_eq!(Some(handed), retry.get());
    assert_eq!(entry_fence, Some((before.count + 1, before.period)));
    assert_eq!(address_fence, Some((before.count + 2, before.period)));
    assert_eq!(procedures(&fixture), [527, 533, 132, 527, 527, 533, 132]);

    let deadline = mount.test_deadline().boot_at().unwrap();
    mount
        .test_owner()
        .test_with_combined_store(|directories, routes, key, live, _| {
            let serial = directories
                .directories()
                .select_route(routes, key, IdentityCheck::new(false), live, deadline)
                .unwrap()
                .unwrap();
            let mut request = routes.request().unwrap();
            assert!(matches!(
                request.retained_route(serial, live, deadline),
                Err(VfsError::Stale)
            ));
            let mut original = *live;
            original.fence.count = before.count + 1;
            assert!(request.retained_route(serial, &original, deadline).is_ok());
        })
        .unwrap();
    settle(&mut mount, SettledReply::Accepted { entries: 0 });
}

#[test]
fn accepted_entries_compare_all_open_handles_before_site_refusal() {
    let fixture = TrialFixture::new();
    let mut owner = fixture.trial_owner();
    let random = SeededRng::new(42);
    let mut mount = started(&fixture, &mut owner, &random);
    let _pressure = reserve_optional_room(&fixture);
    let first = open_directory(&fixture, &mut mount, 1, 3, 2);
    let second = open_directory(&fixture, &mut mount, 2, 5, 3);
    assert!(!mount.test_owner().test_combined_location(None));

    // Unknown layout, with two independent IDs still available for comparison.
    let [mut entry, _] = crossing_entries(&fixture.frames);
    patch(&mut entry, 1008, 0);
    fixture.io.would_block();
    queue_body(&fixture.io, 7, endpoint(0), &entry);
    assert_eq!(status(&mut mount, 3).unwrap_err(), VfsError::Offline);
    settle(&mut mount, SettledReply::Accepted { entries: 0 });

    patch(&mut entry, 996, VOLUME + 2);
    fixture.io.would_block();
    queue_body(&fixture.io, 8, endpoint(0), &entry);
    assert_eq!(status(&mut mount, 4).unwrap_err(), VfsError::Stale);
    assert_eq!(mount.test_crossing_tickets().len(), 1);
    settle(&mut mount, SettledReply::Accepted { entries: 0 });
    let sent = procedures(&fixture);
    for (id, cap) in [(5, first), (6, second)] {
        assert_eq!(
            information(&mut mount, id, &cap).unwrap_err(),
            VfsError::Stale
        );
        settle(&mut mount, SettledReply::Accepted { entries: 0 });
        mount
            .release(HandleKind::Directory, mount.root(), &cap)
            .unwrap();
    }
    assert_eq!(procedures(&fixture), sent);
    queue_status(&fixture, 9, 4);
    assert!(matches!(status(&mut mount, 7), Ok(Reply::Attributes(_))));
    settle(&mut mount, SettledReply::Accepted { entries: 0 });
}

#[test]
fn sibling_file_and_ninth_directory_are_in_the_checked_comparison() {
    for kind in [HandleKind::File, HandleKind::Directory] {
        let fixture = TrialFixture::new();
        let mut owner = fixture.trial_owner();
        let random = SeededRng::new(42);
        let mut mount = started(&fixture, &mut owner, &random);
        let root = mount.root();
        routing::warm(&fixture, &mut mount);
        let (node, directories) = if kind == HandleKind::File {
            let file = fixture::status_body(&fixture.frames, 1, 4, [0, 0]);
            (routing::lookup_file(&fixture, &mut mount, &file), 1)
        } else {
            (root, 8)
        };
        let evidence = binding_evidence(VOLUME + 1);
        let mut handles = Vec::new();
        for id in 1..=directories {
            handles.push(mount.test_open_handle(root, HandleKind::Directory, evidence, id));
        }
        let different = binding_evidence(VOLUME + 2);
        let final_handle = mount.test_open_handle(node, kind, different, directories + 1);
        let all = mount.test_binding_values(root);
        assert_eq!(all.len(), usize::try_from(directories + 1).unwrap());
        assert_eq!(all.last().unwrap().complete().unwrap().1.0, VOLUME + 2);

        mount.test_owner().network_changed();
        let [entry, _] = crossing_entries(&fixture.frames);
        fixture.io.would_block();
        queue_body(&fixture.io, 5, endpoint(0), &entry);
        let before = procedures(&fixture).len();
        let result = status(&mut mount, 3);
        assert_eq!(
            (result.unwrap_err(), &procedures(&fixture)[before..]),
            (VfsError::Stale, &[527][..]),
            "{kind:?}"
        );
        assert_eq!(
            mount.test_crossing_check().test_open_values(),
            all,
            "{kind:?}"
        );
        assert!(mount.test_binding_values(root).is_empty());
        settle(&mut mount, SettledReply::Accepted { entries: 0 });
        for handle in handles {
            mount.release(HandleKind::Directory, root, &handle).unwrap();
        }
        mount.release(kind, node, &final_handle).unwrap();
    }
}

fn binding_evidence(read_only: u32) -> crate::LocationEvidence {
    crate::LocationEvidence {
        read_write_id: Some(ironafs_proto::VolumeId(VOLUME)),
        read_only_id: Some(ironafs_proto::VolumeId(read_only)),
        server: Some(fixture::SERVER),
    }
}

#[test]
fn cancellation_at_the_comparison_sample_preserves_volume_authority() {
    for borrowed in [false, true] {
        let fixture = TrialFixture::new();
        let mut owner = fixture.trial_owner();
        let random = SeededRng::new(42);
        let cancel = Arc::new(Flag::default());
        let mut mount = started_with_cancel(&fixture, &mut owner, &random, cancel.clone());
        let root = mount.root();
        let handle =
            mount.test_open_handle(root, HandleKind::Directory, binding_evidence(VOLUME + 1), 1);
        let [mut entry, _] = crossing_entries(&fixture.frames);
        if borrowed {
            patch(&mut entry, 996, VOLUME + 2);
        }
        let decoded = decode_entry(&fixture, &entry);
        seed_pair(
            &mut mount,
            &decoded,
            if borrowed {
                Duration::from_secs(10)
            } else {
                Duration::from_millis(250)
            },
        );

        let saved = mount.test_binding_values(root);
        let before = live_fence(&mut mount).unwrap();
        fixture.io.would_block();
        if borrowed {
            let time = fixture.time.clone();
            fixture
                .io
                .during_next_read(move || fire_on_sample(&time, 3, cancel));
        } else {
            patch(&mut entry, 996, VOLUME + 2);
            queue_body(&fixture.io, 3, endpoint(0), &entry);
            let time = fixture.time.clone();
            let io = fixture.io.clone();
            fixture.io.after_next_send(move || {
                // Fire after take and at the entry comparison's sample.
                io.during_next_read(move || fire_on_sample(&time, 8, cancel))
            });
        }
        let calls = procedures(&fixture).len();
        assert_eq!(
            status(&mut mount, 1).unwrap_err(),
            VfsError::Interrupted,
            "borrowed={borrowed}"
        );
        let sent: &[u32] = if borrowed { &[] } else { &[527] };
        assert_eq!(&procedures(&fixture)[calls..], sent);
        assert_eq!(mount.test_binding_values(root), saved);
        assert_eq!(
            live_fence(&mut mount),
            Some(before)
        );
        assert!(mount.test_owner().test_combined_location(None));
        mount.release(HandleKind::Directory, root, &handle).unwrap();
    }
}

fn script_claim_socket_gap(
    fixture: &TrialFixture,
    mount: &mut MountRunner<'_, '_, Script>,
    fact: &str,
    cancel: &Arc<Flag>,
) -> Result<(), VfsError> {
    mount
        .test_owner()
        .test_count_reference(ironafs_time::BootInstant::from_nanos(1_100_000_000));
    on_sample(&fixture.time, 4, if fact == "cancel and gap" {
        Sample::Fire(Duration::from_secs(1), cancel.clone())
    } else {
        Sample::Advance(Duration::from_secs(if fact == "deadline and gap" {
            20
        } else {
            1
        }))
    });
    Err(match fact {
        "cancel and gap" => VfsError::Interrupted,
        "deadline and gap" => VfsError::TimedOut,
        _ => VfsError::Stale,
    })
}

fn assert_claim_clock_doubt(fixture: &TrialFixture, mount: &mut MountRunner<'_, '_, Script>) {
    let mut doubtful = fixture.time.sample().unwrap();
    doubtful.doubt.boot += 1;
    on_sample(&fixture.time, 4, Sample::Exact(doubtful));
    stopped(|| mount.check(HeldReply::Answer), crate::SendCutoff::Clock);
}

fn queue_callback_drain(fixture: &TrialFixture, count: usize) {
    for _ in 0..count {
        fixture.io.read(callback(1));
    }
    fixture.io.would_block();
}

fn advance_on_sample(time: &Time, earlier: usize, jump: Duration) {
    on_sample(time, earlier, Sample::Advance(jump));
}

fn fire_on_sample(time: &Time, earlier: usize, cancel: Arc<Flag>) {
    on_sample(time, earlier, Sample::Fire(Duration::ZERO, cancel));
}

fn on_sample(time: &Time, earlier: usize, sample: Sample) {
    time.scripted((0..earlier).map(|_| Sample::Advance(Duration::ZERO)).chain([sample]));
}

/// Supplies the prior unborrowed pair that keeps an otherwise unheld record alive.
fn seed_pair(
    mount: &mut MountRunner<'_, '_, Script>,
    decoded: &ironafs_proto::vl::LookupReply<'_>,
    remaining: Duration,
) {
    mount
        .test_owner()
        .test_with_combined_store(|directories, routes, key, live, account| {
            let mut at = *live;
            let first = at.sample.unwrap();
            let limit = BootDeadline::after(first.boot, remaining).unwrap();
            let mut location = at.location.unwrap();
            location.expires = limit;
            at.location = Some(location);
            let file = at.file.unwrap();
            let site = SiteIdentity {
                key,
                volume: decoded.read_write_id,
                server: file.server,
            };
            let call = LocationCall {
                ticket: TicketIdentity {
                    call: 1,
                    owner: at.owner,
                    endpoint: at.endpoint,
                    link: location.identity,
                },
                network: at.network,
                first_sent: Some(first),
            };
            let address = LocationCall {
                ticket: TicketIdentity {
                    call: 2,
                    ..call.ticket
                },
                ..call
            };
            let dirs = directories.directories();
            dirs.begin_request(
                routes,
                account.reserve(1).unwrap(),
                RequestMode::Serving,
                &at,
            )
            .unwrap();
            assert_eq!(
                dirs.observe_location(routes, &at, Some(&decoded.location_words()), true, false),
                LocationUse::Kept
            );
            let mut request = routes.request().unwrap();
            assert!(request.stage());
            request
                .first_send_with_fence(key, &call, &at)
                .unwrap()
                .unwrap();
            assert!(
                request
                    .admit_directory(
                        &Replies {
                            entry: Entry {
                                key,
                                call,
                                values: RouteValues::from_entry(Some(decoded)),
                                site: Some(0),
                                releasing: false
                            },
                            address: Some(Address {
                                call: address,
                                entry_call: 1,
                                site,
                                returned: site.server,
                                peer: file.peer
                            }),
                            file: Some(file),
                            check: IdentityCheck::new(false),
                        },
                        &at,
                        limit,
                        LocationUse::Kept
                    )
                    .unwrap()
            );
            drop(dirs.end_request(routes, Some(&at)).unwrap());
        })
        .unwrap();
}

#[test]
fn raw_word_difference_survives_loss_of_last_holder_until_claim() {
    let fixture = TrialFixture::new();
    let mut owner = fixture.trial_owner();
    let random = SeededRng::new(42);
    let mut mount = started(&fixture, &mut owner, &random);
    let [mut entry, _] = crossing_entries(&fixture.frames);
    let decoded = decode_entry(&fixture, &entry);
    seed_pair(&mut mount, &decoded, Duration::from_millis(250));
    patch(&mut entry, 1044, 1);
    fixture.io.would_block();
    queue_body(&fixture.io, 3, endpoint(0), &entry);
    let clock = fixture.time.clone();
    fixture
        .io
        .after_next_send(move || clock.advance(Duration::from_millis(300)));
    assert_eq!(status(&mut mount, 1).unwrap_err(), VfsError::Stale);
    assert!(!mount.test_owner().test_combined_location(None));
    assert_eq!(procedures(&fixture), [527, 533, 132, 527]);
    mount.check(HeldReply::Answer).unwrap();
    mount.settle(SettledReply::NotAccepted);
    assert!(mount.end());
}

#[test]
fn a_finding_still_needs_the_original_location_ticket_and_deadline() {
    for event in [
        "hand-off gap",
        "short drain",
        "full drain",
        "break",
        "network",
        "deadline",
    ] {
        let fixture = TrialFixture::new();
        let mut owner = fixture.trial_owner();
        let random = SeededRng::new(42);
        let mut mount = started(&fixture, &mut owner, &random);
        let [mut entry, _] = crossing_entries(&fixture.frames);
        patch(&mut entry, 992, VOLUME + 2);
        fixture.io.would_block();
        queue_body(&fixture.io, 3, endpoint(0), &entry);
        let before = live_fence(&mut mount).unwrap();
        if event == "hand-off gap" {
            let clock = fixture.time.clone();
            fixture
                .io
                .after_next_send(move || clock.advance(Duration::from_secs(1)));
        }
        assert_eq!(status(&mut mount, 1).unwrap_err(), VfsError::Stale);
        let [ticket] = mount.test_crossing_tickets() else {
            panic!("expected the deciding entry only");
        };
        let fence = ticket.test_location_send().unwrap().1.unwrap();
        if event == "hand-off gap" {
            let after = live_fence(&mut mount).unwrap();
            assert_eq!(after.count, before.count + 2);
            assert_eq!(fence, (before.count, before.period));
            settle(&mut mount, SettledReply::Accepted { entries: 0 });
            assert_eq!(procedures(&fixture), [527, 533, 132, 527]);
            continue;
        }
        if matches!(event, "short drain" | "full drain") {
            let datagrams = if event == "short drain" { 1_023 } else { 1_024 };
            let reads = fixture.io.reads();
            queue_callback_drain(&fixture, datagrams);
            if event == "short drain" {
                mount.check(HeldReply::Answer).unwrap();
                assert_eq!(fixture.io.unread(), 0);
                mount.settle(SettledReply::Accepted { entries: 0 });
            } else {
                assert_eq!(mount.check(HeldReply::Answer), Err(VfsError::Stale));
                assert_eq!(fixture.io.unread(), 1);
                mount.settle(SettledReply::NotAccepted);
            }
            assert_eq!(fixture.io.reads() - reads, 1_024);
            assert!(!mount.end());
            assert_eq!(procedures(&fixture), [527, 533, 132, 527]);
            continue;
        }
        if event == "break" {
            fixture.io.read(fixture::suspect());
        } else {
            mount.test_owner().network_changed();
            if event == "deadline" {
                fixture.time.advance(Duration::from_secs(20));
            }
        }
        assert_eq!(
            mount.check(HeldReply::Answer),
            Err(if event == "deadline" {
                VfsError::TimedOut
            } else {
                VfsError::Stale
            }),
            "{event}"
        );
        mount.settle(SettledReply::NotAccepted);
        assert!(!mount.end());
        assert_eq!(procedures(&fixture), [527, 533, 132, 527]);
    }
}
