// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Individually live substitutions at the crossing claim boundary.

use super::*;
use crate::owner::listing::crossing::{
    CrossingCheck, CrossingClaim, CrossingDecision, CrossingInput,
};
use crate::{Close, Owner, PublishError, Server};
use ironafs_proto::{Uniquifier, Vnode, VolumeId};
use ironafs_test_support::Flag;
use std::{net::Ipv4Addr, sync::Arc};

use crate::owner::listing::tests::prepared::{fixture, script};

use fixture::{Frames, VOLUME, data_body, endpoint, inputs, patch, queue_body, status_body};
use script::{Draw, Script, Time, cell, owner_with_budget};

fn prepared(verify: impl FnOnce(&mut Owner<'_, Script>, CrossingCheck)) {
    prepared_case(false, |owner, check, _| verify(owner, check));
}

fn prepared_case(
    retirement: bool,
    verify: impl FnOnce(&mut Owner<'_, Script>, CrossingCheck, Result<(), ListingError>),
) {
    let frames = Frames::new(0);
    let (time, random, cell_name, io) = (Time::new(), Draw::new(), cell(), fixture::driver());
    let mut owner = owner_with_budget(&time, &random, &cell_name, io.clone(), 65_536);
    let root = super::super::volume_root(VolumeId(VOLUME));
    let second = super::super::volume_root(VolumeId(VOLUME + 2));
    let mut entry = frames.replies[0].clone();
    patch(&mut entry, 996, VOLUME + 1);
    queue_body(&io, 1, endpoint(0), &entry);
    queue_body(&io, 2, endpoint(0), &frames.replies[1]);
    for (word, byte) in entry.as_chunks_mut::<4>().0.iter_mut().zip(b"vol.only2") {
        word[3] = *byte;
    }
    patch(&mut entry, 992, VOLUME + 2);
    patch(&mut entry, 996, VOLUME + 3);
    let (contents, holder) = fixture::crossing::full_holder(&frames);
    let text = b"%vol.only2.";
    let mut link = status_body(&frames, 3, u32::try_from(text.len()).unwrap(), [8; 2]);
    patch(&mut link, 36, 0o644);
    let mut call = 0;
    let mut replay = Vec::new();
    for index in 0..32 {
        let (holder_id, target, target_root, text) = if index % 2 == 0 {
            (root, VolumeSlot::Second, second, text.as_slice())
        } else {
            (second, VolumeSlot::Binding, root, b"%vol.only1.".as_slice())
        };
        for body in [&holder, &contents, &link, &data_body(text, &link)] {
            call += 1;
            queue_body(&io, call, endpoint(2), body);
        }
        if call == 4 {
            queue_body(&io, 3, endpoint(0), &entry);
            queue_body(&io, 4, endpoint(0), &frames.replies[1]);
        }
        call += 1;
        queue_body(&io, call, endpoint(2), &holder);
        let point = FileId {
            vnode: Vnode(13 + index),
            uniquifier: Uniquifier(1),
            ..holder_id
        };
        replay.push(
            Edge::new(
                holder_id,
                fixture::crossing::component(index as usize).as_bytes(),
                point,
                target,
                target_root,
            )
            .unwrap(),
        );
    }
    queue_body(&io, call + 1, endpoint(2), &holder);
    let mut final_contents = contents.clone();
    if retirement {
        patch(&mut final_contents, 8 + 51_200 + 4, 1);
    }
    queue_body(&io, call + 2, endpoint(2), &final_contents);
    let request = inputs(&time, &frames, Arc::new(Flag::default()));
    let outcome = owner.prepare_crossing(
        &request,
        CrossingInput {
            second: b"vol.only2",
            binding_root: root,
            file: root,
            operation: CrossingOperation::ReadDirectory,
            replay,
            opening: false,
            handle: None,
        },
        |owner, read| read.mount_directory(owner, root).map(|_| ()),
    );
    if retirement {
        assert!(outcome.answer.is_err());
    } else {
        outcome.answer.unwrap();
    }
    verify(&mut owner, outcome.check.unwrap(), outcome.answer);
}

fn claim(owner: &mut Owner<'_, Script>, check: CrossingCheck) -> Result<(), PublishError> {
    claim_with(owner, check, false, None, Ok(()))
}

#[test]
fn every_ticket_substitution_is_refused_even_when_both_tickets_are_live() {
    prepared(|owner, check| assert_eq!(claim(owner, check), Ok(())));
    // Includes each location, prefix status/fetch, current entry and text.
    for index in 0..165 {
        prepared(|owner, mut check| {
            let other = if index == 164 { 163 } else { 164 };
            check.tickets[index] = check.tickets[other].clone();
            assert_eq!(
                claim(owner, check),
                Err(PublishError::Stale),
                "ticket {index}"
            );
        });
    }
}

#[test]
fn each_location_relation_and_grant_binding_is_rechecked_at_claim() {
    for change in 0..16 {
        prepared(|owner, mut check| {
            match change {
                0 => check.ledger.names = Names::new(b"vol.only2", b"vol.only1"),
                1..=3 => {
                    let Evidence::Entry(entry) = &mut check.ledger.observations[6].evidence else {
                        panic!("entry")
                    };
                    match change {
                        1 => entry.context.slot = VolumeSlot::Binding,
                        2 => entry.entry.evidence.read_write_id = Some(VolumeId(VOLUME + 8)),
                        _ => entry.entry.evidence.server = Some(ironafs_proto::ServerUuid([5; 16])),
                    }
                }
                4..=6 => {
                    let Evidence::Address {
                        entry_index,
                        peer,
                        site,
                        ..
                    } = &mut check.ledger.observations[7].evidence
                    else {
                        panic!("address")
                    };
                    match change {
                        4 => *entry_index = 0,
                        5 => *peer = Some(Peer((Ipv4Addr::LOCALHOST, 7000).into())),
                        _ => site.server = ironafs_proto::ServerUuid([5; 16]),
                    }
                }
                7 => check.ledger.observations.swap(0, 6),
                8 => check.replay[0].root.volume = VolumeId(VOLUME + 8),
                9..=11 => {
                    let index = [3, 4, 5][change - 9];
                    let Evidence::File(file) = &mut check.ledger.observations[index].evidence
                    else {
                        panic!("file")
                    };
                    // The granting call cannot be borrowed from a plan,
                    // another edge, or another volume in the same request.
                    if change == 9 {
                        file.grant = Some((Operation::ReadDirectory, true, Ok(())));
                    } else if change == 10 {
                        file.fid.volume = VolumeId(VOLUME + 2);
                    } else {
                        file.data.as_mut().unwrap().planning = check.tickets[9].call;
                    }
                }
                12 => {
                    check.ledger.observations.swap(0, 6);
                    check.ledger.observations.swap(1, 7);
                }
                13 => check.sequence += 1,
                14 => check.owner = Arc::new(()),
                15 => {
                    let deadline = check.deadline;
                    assert_eq!(
                        owner.check_crossing(
                            check,
                            deadline,
                            (b"vol.only1", b"vol.only2"),
                            fixture::FILE,
                            &CrossingClaim {
                                decision: CrossingDecision {
                                    file: super::super::volume_root(VolumeId(VOLUME)),
                                    operation: CrossingOperation::ReadDirectory,
                                    outcome: Ok(()),
                                    component: None,
                                },
                                opening: false,
                                handle: None,
                            },
                            || Err(PublishError::Rights)
                        ),
                        Err(PublishError::Rights)
                    );
                    return;
                }
                _ => panic!("unexpected substitution"),
            }
            assert_eq!(
                claim(owner, check),
                Err(PublishError::Stale),
                "relation {change}"
            );
        });
    }
}

#[test]
fn claim_recomputes_repeated_file_extent_and_version_agreement() {
    for version in [false, true] {
        prepared(|owner, mut check| {
            let Evidence::File(file) = &mut check.ledger.observations[164].evidence else {
                panic!("file")
            };
            let StatusRecord::Known(ref mut record) = file.record else {
                panic!("status")
            };
            let frames = Frames::new(0);
            let mut bytes = status_body(&frames, 2, if version { 51_200 } else { 49_152 }, [8; 2]);
            if version {
                patch(&mut bytes, 16, 49);
            }
            *record = ironafs_proto::fs::FetchStatus::new(file.fid)
                .unwrap()
                .decode(&bytes)
                .unwrap();
            assert_eq!(claim(owner, check), Err(PublishError::Stale));
        });
    }
}

#[test]
fn held_crossing_stops_on_policy_or_permit_loss() {
    for change in 0..4 {
        prepared(|owner, check| {
            if change == 0 {
                owner.close(Close::Policy(None));
            } else if change == 3 {
                owner.veto = true;
            } else {
                let server = if change == 1 {
                    Server::File
                } else {
                    Server::Location
                };
                owner
                    .links
                    .values_mut()
                    .find(|link| link.kind == server)
                    .unwrap()
                    .context
                    .credential
                    .1 += 1;
            }
            assert!(matches!(claim(owner, check), Err(PublishError::Refused(_))));
        });
    }
}

#[test]
fn tickets_and_fixed_proof_slots_refuse_one_past_then_release() {
    prepared(|_, check| {
        let ticket = check.tickets[0].clone();
        for _ in 0..2 {
            let mut ledger = Ledger::new(b"vol.only1", b"vol.only2");
            let mut tickets = Vec::new();
            for _ in 0..170 {
                ledger.reserve(&mut tickets).unwrap();
                tickets.push(ticket.clone());
            }
            assert_eq!(ledger.reserve(&mut tickets), Err(ListingError::CallLimit));
            assert_eq!(MAX_TICKETS, 170);
            assert_eq!(PROOF_BYTES, 174_080);
            assert!(
                MAX_TICKETS * (size_of::<Observation>() + size_of::<Ticket>())
                    + 33 * size_of::<EdgeProof>()
                    + 32 * size_of::<Edge>()
                    + size_of::<CrossingCheck>()
                    + size_of::<CrossingClaim>()
                    + ironafs_vfs::MAX_NAME_BYTES
                    <= PROOF_BYTES
            );
            for _ in 0..33 {
                ledger
                    .start_edge(check.binding_root, b"point", None)
                    .unwrap();
            }
            assert_eq!(
                ledger.start_edge(check.binding_root, b"point", None),
                Err(ListingError::CallLimit)
            );
        }
    });
}

#[test]
fn checked_retirement_holds_the_link_and_suppresses_sends_until_settlement() {
    for broken in [false, true] {
        prepared_case(true, |owner, check, outcome| {
            let connection = owner.deferred_file_retirement.unwrap();
            assert!(owner.machine.is_open(connection));
            let deadline = check.deadline;
            if broken {
                owner.io.read(fixture::suspect());
            }
            let result = claim_with(owner, check, false, None, outcome);
            assert_eq!(
                result,
                if broken {
                    Err(PublishError::Stale)
                } else {
                    Ok(())
                }
            );
            let writes = owner.io.writes();
            let call = crate::Call {
                connection,
                server: Server::File,
                bytes: &[0; 4],
                request_cap: 4,
                reply_cap: 120,
                deadline,
                cancel: Arc::new(Flag::default()),
                planning: None,
            };
            owner.begin(call).unwrap();
            owner.turn();
            assert_eq!(owner.io.writes(), writes);
            assert!(owner.take().unwrap().is_err());
            assert!(owner.machine.is_open(connection));
            owner.settle_crossing();
            assert!(!owner.machine.is_open(connection));
            assert!(!owner.mount_refused());
        });
    }
}

fn claim_with(
    owner: &mut Owner<'_, Script>,
    check: CrossingCheck,
    opening: bool,
    handle: Option<super::super::Locations>,
    outcome: Result<(), ListingError>,
) -> Result<(), PublishError> {
    let deadline = check.deadline;
    let file = super::super::volume_root(VolumeId(VOLUME));
    owner.check_crossing(
        check,
        deadline,
        (b"vol.only1", b"vol.only2"),
        fixture::FILE,
        &CrossingClaim {
            decision: CrossingDecision {
                file,
                operation: CrossingOperation::ReadDirectory,
                outcome,
                component: None,
            },
            opening,
            handle,
        },
        || Ok(()),
    )
}

#[test]
fn claim_rejects_substitutions_in_complete_proof() {
    let mut failures = Vec::new();
    for change in [
        "contents status",
        "text status",
        "missing final grant",
        "final extent",
        "unfinished replay to binding",
        "absent replay to binding",
        "handle locations",
        "opening flag",
        "trailing observation",
        "success for refusal",
        "refusal for success",
    ] {
        prepared_case(change == "success for refusal", |owner, mut check, _| {
            let mut handle = None;
            let mut opening = false;
            let mut outcome = Ok(());
            match change {
                "contents status" | "text status" => {
                    let index = if change == "contents status" { 3 } else { 5 };
                    check.tickets[index].planned_from = None;
                    check.ledger.observations[index].ticket.planned_from = None;
                    let Evidence::File(file) = &mut check.ledger.observations[index].evidence
                    else {
                        panic!("file");
                    };
                    file.data = None;
                }
                "missing final grant" | "final extent" => {
                    let Evidence::File(file) = &mut check.ledger.observations[165].evidence else {
                        panic!("file");
                    };
                    if change == "missing final grant" {
                        file.grant = None;
                    } else {
                        let frames = Frames::new(0);
                        let mut bytes = status_body(&frames, 2, 51_200, [8; 2]);
                        patch(&mut bytes, 16, 49);
                        file.record = ironafs_proto::fs::FetchStatus::new(file.fid)
                            .unwrap()
                            .decode_record(&bytes)
                            .unwrap();
                        let fetch = file.data.as_mut().unwrap();
                        assert!(fetch.plan.check_record(file.record, fetch.count).is_ok());
                        file.agreement = Some(Err(ListingError::VolumeMismatch));
                    }
                }
                "unfinished replay to binding" => {
                    let index = check.ledger.edges[31].root_attempt.unwrap().0;
                    let Evidence::File(file) = &mut check.ledger.observations[index].evidence
                    else {
                        panic!("file");
                    };
                    file.record = ironafs_proto::fs::FetchStatus::new(file.fid)
                        .unwrap()
                        .decode_record(&status_body(&Frames::new(0), 1, 51_200, [8; 2]))
                        .unwrap();
                    check.ledger.edges[31].completed = None;
                }
                "absent replay to binding" => {
                    check.ledger.edges.truncate(30);
                }
                "handle locations" => {
                    handle = Some(
                        super::super::Locations::single(LocationEvidence {
                            read_write_id: Some(VolumeId(VOLUME)),
                            read_only_id: Some(VolumeId(VOLUME + 7)),
                            server: Some(ironafs_proto::ServerUuid([5; 16])),
                        })
                        .unwrap(),
                    );
                }
                "opening flag" => opening = true,
                "trailing observation" => {
                    let Evidence::File(file) = &mut check.ledger.observations[164].evidence else {
                        panic!("file");
                    };
                    let frames = Frames::new(0);
                    file.record = ironafs_proto::fs::FetchStatus::new(file.fid)
                        .unwrap()
                        .decode_record(&status_body(&frames, 2, 51_200, [0; 2]))
                        .unwrap();
                    let error = ListingError::Denied(Procedure::FetchStatus);
                    file.grant = Some((Operation::ReadDirectory, false, Err(error)));
                    outcome = Err(error);
                }
                "success for refusal" => {}
                "refusal for success" => outcome = Err(ListingError::NameAbsent),
                _ => panic!("unexpected substitution"),
            }
            let actual = claim_with(owner, check, opening, handle, outcome);
            if actual != Err(PublishError::Stale) {
                failures.push((change, actual));
            }
        });
    }
    assert!(failures.is_empty(), "{failures:?}");
}
