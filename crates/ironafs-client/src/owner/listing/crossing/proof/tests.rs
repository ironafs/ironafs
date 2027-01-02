// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Individually live substitutions at the crossing claim boundary.

use ironafs_proto::DataVersion;

use super::*;
use crate::owner::calls::tests::CancelOnSample;
use crate::owner::listing::crossing::{
    CrossingCheck, CrossingClaim, CrossingDecision, CrossingInput, DisposalFlag,
};
use crate::{
    Close, HeldReply, MountConfig, MountRequest, MountRunner, Owner, PublishError, Server,
    SettledReply,
};
use ironafs_proto::{Uniquifier, Vnode, VolumeId};
use ironafs_rx::NotSentCause;
use ironafs_test_support::{Flag, SeededRng};
use ironafs_vfs::{
    Attestation, BindingId, CallerCap, ContextId, CredentialGeneration, Envelope, Extensions, Mint,
    Name, Reply, RequestId, VfsError,
};
use std::{
    net::Ipv4Addr,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
};

use crate::owner::prepared::{
    crossing_entries, fixture, kind_retirement_fault, queue_location, queue_start, script,
};

use fixture::{Frames, VOLUME, data_body, endpoint, inputs, patch, queue_body, status_body};
use script::{Draw, Script, Time, cell, owner_with_budget};

use fixture::crossing::SECOND;

fn prepared(verify: impl FnOnce(&mut Owner<'_, Script>, CrossingCheck)) {
    prepared_case(false, |owner, check, _| verify(owner, check));
}

fn prepared_case(
    retirement: bool,
    verify: impl FnOnce(&mut Owner<'_, Script>, CrossingCheck, Result<(), ListingError>),
) {
    prepared_operation(
        retirement,
        CrossingOperation::ReadDirectory(None),
        0,
        verify,
    );
}

fn range_file() -> FileId {
    FileId {
        vnode: Vnode(100),
        ..super::super::volume_root(VolumeId(VOLUME))
    }
}

fn prepared_operation(
    retirement: bool,
    operation: CrossingOperation,
    cancel_after_samples: usize,
    verify: impl FnOnce(&mut Owner<'_, Script>, CrossingCheck, Result<(), ListingError>),
) {
    let frames = Frames::new(0);
    let (time, random, cell_name, io) = (Time::new(), Draw::new(), cell(), fixture::driver());
    let mut owner = owner_with_budget(&time, &random, &cell_name, io.clone(), 300_000);
    let root = super::super::volume_root(VolumeId(VOLUME));
    let second = super::super::volume_root(VolumeId(VOLUME + 2));
    let [binding, second_entry] = crossing_entries(&frames);
    queue_body(&io, 1, endpoint(0), &binding);
    queue_body(&io, 2, endpoint(0), &frames.replies[1]);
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
            queue_body(&io, 3, endpoint(0), &second_entry);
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
    queue_operation(&io, &frames, call, operation, &holder, contents, retirement);
    let cancel = Arc::new(Flag::default());
    let remaining = AtomicUsize::new(cancel_after_samples);
    let clock = CancelOnSample {
        clock: &time,
        cancel: &cancel,
        remaining: &remaining,
    };
    let request = inputs(&time, &frames, cancel.clone());
    let file = if matches!(operation, CrossingOperation::Read { .. }) {
        range_file()
    } else {
        root
    };
    let outcome = owner.prepare_crossing(
        &request,
        CrossingInput {
            file,
            replay,
            ..crossing_input(root, operation, SECOND)
        },
        |owner, read| {
            if let CrossingOperation::Read { offset, length } = operation {
                read.file(
                    owner,
                    file,
                    super::super::super::FileRead::Range { offset, length },
                )
                .map(|_| ())
            } else {
                read.mount_directory(owner, root).map(|_| ())
            }
        },
    );
    if retirement {
        assert!(outcome.answer.is_err());
    } else if !matches!(operation, CrossingOperation::ReadDirectory(Some(_))) {
        outcome.answer.unwrap();
    }
    let mut sampled_owner = owner;
    if cancel_after_samples != 0 {
        sampled_owner.clock = &clock;
    }
    verify(&mut sampled_owner, outcome.check.unwrap(), outcome.answer);
}

fn queue_operation(
    io: &Script,
    frames: &Frames,
    call: u32,
    operation: CrossingOperation,
    holder: &[u8],
    mut contents: Vec<u8>,
    retirement: bool,
) {
    if matches!(operation, CrossingOperation::Read { .. }) {
        let status = status_body(frames, 1, 524_293, [8; 2]);
        queue_body(io, call + 1, endpoint(2), &status);
        queue_body(
            io,
            call + 2,
            endpoint(2),
            &data_body(&vec![b'a'; 262_144], &status),
        );
        queue_body(io, call + 3, endpoint(2), &data_body(b"bc", &status));
    } else {
        queue_body(io, call + 1, endpoint(2), holder);
        if retirement {
            patch(&mut contents, 8 + 51_200 + 4, 1);
        }
        queue_body(io, call + 2, endpoint(2), &contents);
    }
}

#[test]
fn replay_rejects_a_changed_slot_before_comparing_root_ids() {
    prepared(|_, check| {
        let edge = &check.replay[1];
        let other = Some(check.replay[0].target);
        assert_eq!(
            check.ledger.check_target(other, Some(edge), edge.point, 1),
            Err(ListingError::VolumeMismatch)
        );
    });
}

#[test]
fn range_claim_binds_each_exact_span_to_its_plan_call_count_ticket_and_volume() {
    let operation = CrossingOperation::Read {
        offset: 17,
        length: 262_146,
    };
    for change in [
        "none", "offset", "wanted", "count", "planning", "ticket", "volume", "missing",
    ] {
        prepared_operation(false, operation, 0, |owner, mut check, answer| {
            assert_eq!(answer, Ok(()));
            let index = check.tickets.len() - 1;
            let evidence = &mut check.ledger.observations[index].evidence;
            let Evidence::File(file) = evidence else {
                panic!("expected final data observation");
            };
            let fetch = file.data.as_mut().unwrap();
            let status = status_body(&Frames::new(0), 1, 524_293, [8; 2]);
            let status = ironafs_proto::fs::FetchStatus::new(file.fid)
                .unwrap()
                .decode(&status)
                .unwrap();
            match change {
                "offset" => fetch.plan = FetchPlan::exact(status, 262_162, 2).unwrap(),
                "wanted" => fetch.plan = FetchPlan::exact(status, 262_161, 3).unwrap(),
                "count" => fetch.count = 1,
                "planning" => fetch.planning = check.tickets[index - 1].call,
                "ticket" => check.tickets[index] = check.tickets[index - 1].clone(),
                "volume" => file.fid.volume = VolumeId(VOLUME + 2),
                "missing" => {
                    check.ledger.observations.pop();
                }
                _ => (),
            }
            let result = claim_status(owner, check, range_file(), operation, answer);
            assert_eq!(
                result,
                if change == "none" {
                    Ok(())
                } else {
                    Err(PublishError::Stale)
                },
                "{change}"
            );
        });
    }
}

#[test]
fn continuation_claim_checks_the_fresh_directory_version_and_count() {
    for (snapshot, expected) in [
        ((DataVersion(21), 34), Ok(())),
        ((DataVersion(22), 34), Err(ListingError::VolumeMismatch)),
        ((DataVersion(21), 35), Err(ListingError::VolumeMismatch)),
    ] {
        prepared_operation(
            false,
            CrossingOperation::ReadDirectory(Some(snapshot)),
            0,
            |owner, check, answer| {
                let result = claim_status(
                    owner,
                    check,
                    super::super::volume_root(VolumeId(VOLUME)),
                    CrossingOperation::ReadDirectory(Some(snapshot)),
                    expected,
                );
                assert_eq!(answer, expected, "{snapshot:?}");
                assert_eq!(result, Ok(()), "{snapshot:?}");
            },
        );
    }
}

fn claim(owner: &mut Owner<'_, Script>, check: CrossingCheck) -> Result<(), PublishError> {
    claim_with(owner, check, false, None, Ok(()))
}

#[test]
fn combined_replay_requires_the_checked_observation_of_the_last_reply() {
    use ironafs_cache::directory::ObservationUse;

    for change in ["none", "missing", "invented refusal"] {
        prepared(|owner, mut check| {
            check.ledger.qualification = Qualification::Combined;
            for entry in &mut check.ledger.observations {
                if let Evidence::File(file) = &mut entry.evidence {
                    let operation = match (file.grant, file.data.is_some()) {
                        (Some((Operation::Lookup, ..)), _) => Operation::Lookup,
                        (Some((Operation::ReadMountText, ..)), true) => Operation::ReadMountText,
                        _ => Operation::ReadDirectory,
                    };
                    file.observed = Some((operation, ObservationUse::Proceed));
                }
            }
            if change != "none" {
                let Evidence::File(file) =
                    &mut check.ledger.observations.last_mut().unwrap().evidence
                else {
                    panic!("expected the final directory fetch");
                };
                file.observed = if change == "missing" {
                    None
                } else {
                    Some((
                        Operation::ReadDirectory,
                        ObservationUse::Reject(VfsError::Access),
                    ))
                };
            }
            assert_eq!(
                claim(owner, check),
                if change == "none" {
                    Ok(())
                } else {
                    Err(PublishError::Stale)
                }
            );
        });
    }
}

#[test]
fn every_ticket_substitution_is_refused_even_when_both_tickets_are_live() {
    const TICKET_COUNT: usize = 166;
    prepared(|owner, check| {
        assert_eq!(check.tickets.len(), TICKET_COUNT);
        assert_eq!(claim(owner, check), Ok(()));
    });
    // Includes each location, replayed edge and the final directory fetch.
    let mut substitutions = 0;
    for index in 0..TICKET_COUNT {
        prepared(|owner, mut check| {
            let last = check.tickets.len() - 1;
            let other = if index == last { last - 1 } else { last };
            check.tickets[index] = check.tickets[other].clone();
            assert_eq!(
                claim(owner, check),
                Err(PublishError::Stale),
                "ticket {index}"
            );
        });
        substitutions += 1;
    }
    assert_eq!(substitutions, TICKET_COUNT);
}

#[test]
fn claim_rejects_entries_the_read_write_decoder_cannot_produce() {
    use ironafs_proto::{Error, ErrorKind};

    let mut accepted = Vec::new();
    for index in [0, 6] {
        for (change, kind) in [
            ("missing UUID with site", None),
            ("impossible row", None),
            ("non-offline refusal", Some(ErrorKind::UnknownFileType)),
            ("offline volume ID with known ID", Some(ErrorKind::Offline)),
            (
                "offline site flags with known UUID",
                Some(ErrorKind::Offline),
            ),
        ] {
            prepared(|owner, mut check| {
                let Evidence::Entry(entry) = &mut check.ledger.observations[index].evidence else {
                    panic!("entry");
                };
                let outcome = if let Some(kind) = kind {
                    let error = Error {
                        procedure: Procedure::GetEntryByName,
                        kind,
                        field: if change == "offline volume ID with known ID" {
                            "volume id"
                        } else {
                            "site flags"
                        },
                    };
                    entry.entry.site = Err(error);
                    entry.route = Err(error.into());
                    check.tickets.truncate(index + 1);
                    check.ledger.observations.truncate(index + 1);
                    check.ledger.operation = None;
                    if index == 0 {
                        check.ledger.edges.clear();
                    } else {
                        check.ledger.edges.truncate(1);
                        check.ledger.edges[0].completed = None;
                        check.ledger.edges[0].root_attempt = None;
                    }
                    Err(error.into())
                } else {
                    if change == "impossible row" {
                        entry.entry.site.as_mut().unwrap().1.row = 1;
                        entry.route.as_mut().unwrap().1.row = 1;
                        let volume = entry.entry.evidence.read_write_id.unwrap();
                        for observation in &mut check.ledger.observations {
                            match &mut observation.evidence {
                                Evidence::Address {
                                    entry_index, site, ..
                                } if *entry_index == index => {
                                    site.row = 1;
                                }
                                Evidence::File(file) if file.location.root.volume == volume => {
                                    file.location.site.row = 1;
                                }
                                Evidence::Entry(other) => {
                                    if let Some(binding) = &mut other.context.binding
                                        && binding.root.volume == volume
                                    {
                                        binding.site.row = 1;
                                    }
                                }
                                _ => {}
                            }
                        }
                    } else {
                        entry.entry.evidence.server = None;
                    }
                    Ok(())
                };
                let result = claim_with(owner, check, false, None, outcome);
                if result != Err(PublishError::Stale) {
                    accepted.push((index, change, result));
                }
            });
        }
    }
    assert!(accepted.is_empty(), "{accepted:?}");
}

#[test]
fn attribute_status_claim_refuses_no_execute_link_and_bad_mtime() {
    use ironafs_proto::{Error, ErrorKind};

    let mut wrong = Vec::new();
    for (kind, offset, word, expected) in [
        (3, 36, 0o644, Err(ListingError::LinkOrMount)),
        (
            2,
            52,
            1 << 31,
            Err(Error {
                procedure: Procedure::FetchStatus,
                kind: ErrorKind::ReplyInvalid,
                field: "status.client_mtime",
            }
            .into()),
        ),
        (3, 36, 0o755, Ok(())),
    ] {
        let frames = Frames::new(0);
        let (time, random, cell_name, io) = (Time::new(), Draw::new(), cell(), fixture::driver());
        let mut owner = owner_with_budget(&time, &random, &cell_name, io.clone(), 65_536);
        let root = super::super::volume_root(VolumeId(VOLUME));
        queue_body(&io, 1, endpoint(0), &frames.replies[0]);
        queue_body(&io, 2, endpoint(0), &frames.replies[1]);
        let mut status = status_body(&frames, kind, 12, [8; 2]);
        patch(&mut status, offset, word);
        queue_body(&io, 1, endpoint(2), &status);
        let request = inputs(&time, &frames, Arc::new(Flag::default()));
        let operation = CrossingOperation::Status;
        let outcome = owner.prepare_crossing(
            &request,
            crossing_input(root, operation, b"vol.only2"),
            |owner, read| read.mount_status(owner, root, CrossingOperation::Status),
        );
        let actual = outcome.answer.map(|_| ());
        let check = outcome.check.unwrap();
        assert_eq!(check.deadline, request.deadline);
        let claim = claim_status(&mut owner, check, root, operation, expected);
        if actual != expected || claim != Ok(()) {
            wrong.push((kind, word, actual, claim));
        }
    }
    assert!(wrong.is_empty(), "{wrong:?}");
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
                            (deadline, &mut false),
                            (b"vol.only1", b"vol.only2"),
                            fixture::FILE,
                            &CrossingClaim {
                                decision: CrossingDecision {
                                    file: super::super::volume_root(VolumeId(VOLUME)),
                                    operation: CrossingOperation::ReadDirectory(None),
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

// Keep the individually bound status call and remove the data call from the held operation.
fn final_status(
    check: &mut CrossingCheck,
    fid: FileId,
    operation: CrossingOperation,
) -> &mut FileObservation {
    check.tickets.pop().unwrap();
    check.ledger.observations.pop().unwrap();
    let index = check.ledger.observations.len() - 1;
    check.ledger.operation = Some((index, fid));
    check.ledger.kind = Some(operation);
    let Evidence::File(file) = &mut check.ledger.observations[index].evidence else {
        panic!("missing final file status");
    };
    assert!(file.data.is_none());
    assert_eq!(file.agreement, Some(Ok(())));
    file.fid = fid;
    file.grant = None;
    file
}

fn crossing_input(root: FileId, operation: CrossingOperation, second: &[u8]) -> CrossingInput<'_> {
    CrossingInput {
        second,
        binding_root: root,
        file: root,
        operation,
        replay: Vec::new(),
        name: None,
        opening: false,
        prospective_open: None,
        page_handle: None,
        handle: None,
        tables: None,
    }
}

fn claim_status(
    owner: &mut Owner<'_, Script>,
    check: CrossingCheck,
    file: FileId,
    operation: CrossingOperation,
    outcome: Result<(), ListingError>,
) -> Result<(), PublishError> {
    let second = if owner.single_trial() {
        &[][..]
    } else {
        SECOND
    };
    claim_result(
        owner,
        check,
        (file, operation, outcome),
        (false, None),
        second,
    )
}

fn claim_result(
    owner: &mut Owner<'_, Script>,
    check: CrossingCheck,
    (file, operation, outcome): (FileId, CrossingOperation, Result<(), ListingError>),
    (opening, handle): (bool, Option<super::super::Locations>),
    second: &[u8],
) -> Result<(), PublishError> {
    let deadline = check.deadline;
    owner.check_crossing(
        check,
        (deadline, &mut false),
        (b"vol.only1", second),
        fixture::FILE,
        &CrossingClaim {
            decision: CrossingDecision {
                file,
                operation,
                outcome,
                component: None,
            },
            opening,
            handle,
        },
        || Ok(None),
    )
}

#[test]
fn claim_requires_the_exact_kind_or_length_refusal_before_any_fetch() {
    let read = CrossingOperation::Read {
        offset: 0,
        length: 1,
    };
    let page = CrossingOperation::ReadDirectory(None);
    let open = CrossingOperation::OpenDirectory;
    let oversized = 2_147_221_505;
    let link = CrossingOperation::Link;
    let bad_length = ListingError::Plan(ironafs_proto::Error {
        procedure: Procedure::FetchData64,
        kind: ironafs_proto::ErrorKind::ReplyInvalid,
        field: "link target",
    });
    for (operation, kind, length, mode, refusal) in [
        (read, 2, 2048, 0o755, ListingError::FileExpected),
        (read, 3, 1, 0o755, ListingError::LinkOrMount),
        (page, 1, oversized, 0o644, ListingError::DirectoryExpected),
        (page, 3, 1, 0o755, ListingError::LinkOrMount),
        (open, 3, 1, 0o755, ListingError::LinkOrMount),
        (link, 3, 0, 0o644, ListingError::LinkOrMount),
        (link, 3, 0, 0o755, bad_length),
        (link, 3, 4096, 0o755, bad_length),
    ] {
        prepared(|owner, mut check| {
            // A new file id isolates the operation from replay agreement.
            let fid = range_file();
            let mut bytes = status_body(&Frames::new(0), kind, length, [8; 2]);
            patch(&mut bytes, 36, mode);
            final_status(&mut check, fid, operation).record =
                ironafs_proto::fs::FetchStatus::new(fid)
                    .unwrap()
                    .decode_record(&bytes)
                    .unwrap();
            assert_eq!(
                claim_status(owner, check, fid, operation, Err(refusal)),
                Ok(()),
                "kind {kind}, length {length}, mode {mode:o}, expected {refusal:?}"
            );
        });
    }
}

#[test]
fn claim_recomputes_repeated_file_kind_extent_and_version_agreement() {
    for (offset, value) in [(4, 1), (12, 49_152), (16, 49)] {
        prepared(|owner, mut check| {
            let fid = check.binding_root;
            let operation = CrossingOperation::Access;
            let file = final_status(&mut check, fid, operation);
            let frames = Frames::new(0);
            let (_, mut bytes) = fixture::crossing::full_holder(&frames);
            patch(&mut bytes, offset, value);
            file.record = ironafs_proto::fs::FetchStatus::new(fid)
                .unwrap()
                .decode_record(&bytes)
                .unwrap();
            assert_eq!(
                claim_status(owner, check, fid, operation, Ok(())),
                Err(PublishError::Stale),
                "claim omitted agreement for status word at {offset}"
            );
        });
    }
    prepared(|owner, mut check| {
        let fid = check.replay[0].point;
        let Evidence::File(earlier) = &check.ledger.observations[4].evidence else {
            panic!("missing earlier entry status");
        };
        assert_eq!(earlier.fid, fid);
        let StatusRecord::Known(earlier) = earlier.record else {
            panic!("missing known kind");
        };
        assert_eq!(earlier.status.permissions(), 0o644);
        let frames = Frames::new(0);
        let mut bytes = status_body(&frames, 3, 11, [8, 8]);
        patch(&mut bytes, 36, 0o755);
        let record = ironafs_proto::fs::FetchStatus::new(fid)
            .unwrap()
            .decode_record(&bytes)
            .unwrap();
        assert_eq!(record.extent(), earlier.status.extent());
        let operation = CrossingOperation::Access;
        final_status(&mut check, fid, operation).record = record;
        assert_eq!(
            claim_status(owner, check, fid, operation, Ok(())),
            Err(PublishError::Stale),
            "claim omitted the kind-3 execute class"
        );
    });
}

#[test]
fn claim_rejects_substituted_search_status_on_grant_and_denial() {
    for masks in [[8, 8], [7, 7]] {
        for substitute in [false, true] {
            prepared(|owner, mut check| {
                let fid = check.binding_root;
                let operation = CrossingOperation::Search;
                let file = final_status(&mut check, fid, operation);
                let frames = Frames::new(0);
                let (_, mut bytes) = fixture::crossing::full_holder(&frames);
                patch(&mut bytes, 28, masks[0]);
                patch(&mut bytes, 32, masks[1]);
                let request = ironafs_proto::fs::FetchStatus::new(fid).unwrap();
                let record = request.decode_record(&bytes).unwrap();
                file.record = record;
                check.ledger.search_status = Some(record);
                let outcome = check.ledger.grant(Operation::Search, true);
                assert_eq!(
                    outcome,
                    if masks[0] == 8 {
                        Ok(())
                    } else {
                        Err(ListingError::Denied(Procedure::FetchStatus))
                    }
                );
                if substitute {
                    let Some(Observation {
                        evidence: Evidence::File(file),
                        ..
                    }) = check.ledger.observations.last_mut()
                    else {
                        panic!("final status");
                    };
                    // Keep the same grant, extent and kind to isolate the status binding.
                    patch(&mut bytes, 36, 0);
                    file.record = request.decode_record(&bytes).unwrap();
                    assert_ne!(file.record, record);
                }
                assert_eq!(
                    claim_status(owner, check, fid, operation, outcome),
                    if substitute {
                        Err(PublishError::Stale)
                    } else {
                        Ok(())
                    },
                    "search masks {masks:?}, substitute={substitute}"
                );
            });
        }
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
fn f78_crossing_claim_after_kind_retirement_still_checks_page_tickets() {
    for fault in [
        "none",
        "reset",
        "closed",
        "permit",
        "admission",
        "cancel",
        "policy",
    ] {
        prepared(|owner, mut check| {
            let connection = check.tickets.last().unwrap().connection();
            owner.defer_kind_failure(
                owner.links.get(&connection).copied().unwrap(),
                crate::owner::kinds::KindFailure::Silence,
                Some(owner.clock.sample().unwrap()),
            );
            let expected = kind_retirement_fault(owner, connection, &mut check.cancel, fault);
            assert_eq!(claim(owner, check), expected, "{fault}");
            owner.settle_crossing();
            assert!(!owner.machine.is_open(connection));
        });
    }
}

const MOUNT_BINDING: BindingId = BindingId(5);

fn start_mount<'mount, 'owner>(
    owner: &'mount mut Owner<'owner, Script>,
    frames: &'mount Frames,
    holder: &[u8],
    cap_draw: &'mount SeededRng,
    cancel: Arc<Flag>,
) -> MountRunner<'mount, 'owner, Script> {
    queue_start(&owner.io, frames, 2, holder);
    MountRunner::start_two_volumes(
        owner,
        MountConfig {
            volume: frames.name,
            location: fixture::VL,
            location_loopback_only: false,
            file_addresses: &[fixture::FILE],
            binding: MOUNT_BINDING,
            context: ContextId(6),
            generation: CredentialGeneration(7),
            permitted_uid: 1000,
        },
        SECOND,
        Mint::new(),
        cap_draw,
        cancel,
    )
    .unwrap()
}

fn with_crossing_mount(
    idle: bool,
    configure: impl FnOnce(&mut Owner<'_, Script>),
    test: impl FnOnce(&mut MountRunner<'_, '_, Script>, &Time, &Script, &Frames, &[u8]),
) {
    let frames = Frames::new(0);
    let (time, random, cell_name, io) = (Time::new(), Draw::new(), cell(), fixture::driver());
    let mut owner = owner_with_budget(&time, &random, &cell_name, io.clone(), 65_536);
    if idle {
        owner = owner.with_idle_service(Arc::new(Flag::default())).unwrap();
    }
    configure(&mut owner);
    let cap_draw = SeededRng::new(42);
    let (_, holder) = fixture::crossing::full_holder(&frames);
    let mut mount = start_mount(
        &mut owner,
        &frames,
        &holder,
        &cap_draw,
        Arc::new(Flag::default()),
    );
    test(&mut mount, &time, &io, &frames, &holder);
}

fn arrival(mount: &mut MountRunner<'_, '_, Script>, id: u64) -> (Envelope, CallerCap) {
    let env = Envelope {
        binding: MOUNT_BINDING,
        ingress: mount.arrive(RequestId(id)).unwrap(),
        extensions: Extensions::new(),
    };
    (
        env,
        mount.attest(Attestation::FuseUid { uid: 1000 }).unwrap(),
    )
}

fn queue_crossing_selection(
    io: &Script,
    frames: &Frames,
    second: &[u8],
    contents: &[u8],
    holder: &[u8],
) {
    let text = b"%vol.only2.";
    let mut link = status_body(frames, 3, u32::try_from(text.len()).unwrap(), [8; 2]);
    patch(&mut link, 36, 0o644);
    for (call, body) in (3..).zip([holder, contents, &link, &data_body(text, &link)]) {
        queue_body(io, call, endpoint(2), body);
    }
    queue_location(io, frames, second, 7);
}

#[test]
fn f97c_crossing_refusal_preserves_the_request_deadline() {
    use crate::OwnerStop;
    use std::time::Duration;

    for (idle, expected_check) in [
        (true, Some(VfsError::Stale)),
        (false, Some(VfsError::TimedOut)),
        (false, Some(VfsError::Stale)),
        (false, None),
    ] {
        with_crossing_mount(
            idle,
            |owner| owner.network = u64::MAX,
            |mount, time, io, frames, holder| {
                let [binding, _] = crossing_entries(frames);
                io.would_block();
                queue_location(io, frames, &binding, 5);
                queue_body(io, 3, endpoint(2), holder);
                let (env, caller) = arrival(mount, 1);
                let node = mount.root();
                assert!(
                    mount
                        .answer(
                            &env,
                            MountRequest::GetAttributes {
                                caller: &caller,
                                node
                            }
                        )
                        .outcome
                        .is_ok()
                );
                if idle {
                    let file = mount.test_owner().file_connection.unwrap().0;
                    mount.test_owner().close(Close::Connection(file));
                    assert_eq!(
                        mount.check_idle(HeldReply::Answer),
                        Err(OwnerStop::OwnerRefusal)
                    );
                    assert_eq!(mount.stopped(), Some(OwnerStop::OwnerRefusal));
                    let stopped = mount.stop(OwnerStop::OwnerRefusal, |_| {
                        time.advance(Duration::from_secs(20));
                    });
                    assert_eq!(stopped.error, expected_check);
                } else {
                    mount.test_owner().network_changed();
                    if let Some(expected) = expected_check {
                        if expected == VfsError::TimedOut {
                            time.advance(Duration::from_secs(21));
                        }
                        assert_eq!(mount.check(HeldReply::Answer), Err(expected));
                        mount.settle(SettledReply::NotAccepted);
                        assert!(mount.end());
                    } else {
                        let stopped = mount.stop(OwnerStop::OwnerRefusal, |_| {});
                        assert_eq!(stopped.error, Some(VfsError::Stale));
                    }
                }
            },
        );
    }
}

#[test]
fn f97c_runner_preserves_the_first_ordinary_cause_and_its_error() {
    use crate::OwnerStop;
    let causes = [
        OwnerStop::Signal,
        OwnerStop::OwnerRefusal,
        OwnerStop::WaitFailure,
        OwnerStop::Shutdown,
    ];
    for first in causes {
        for later in causes {
            with_crossing_mount(
                true,
                |_| (),
                |mount, _, _, _, _| {
                    mount.arrive(RequestId(1)).unwrap();
                    mount.test_owner().request_stop(first);
                    let stopped = mount.stop(later, |_| ());
                    assert_eq!(stopped.cause, Some(first), "{first:?} then {later:?}");
                    let error = if first == OwnerStop::OwnerRefusal {
                        VfsError::Stale
                    } else {
                        VfsError::Interrupted
                    };
                    assert_eq!(stopped.error, Some(error), "{first:?} then {later:?}");
                },
            );
        }
    }
}

#[test]
fn veto_while_replaying_a_crossed_node_ends_the_mount() {
    let frames = Frames::new(0);
    let (time, random, cell_name, io) = (Time::new(), Draw::new(), cell(), fixture::driver());
    let mut owner = owner_with_budget(&time, &random, &cell_name, io.clone(), 65_536);
    // Seed the last count so one unsolicited callback can latch the veto.
    crate::owner::exhaust_suspect_count(&mut owner);
    let cap_draw = SeededRng::new(42);
    let [binding, second] = crossing_entries(&frames);
    let (contents, holder) = fixture::crossing::full_holder(&frames);
    let mut mount = start_mount(
        &mut owner,
        &frames,
        &holder,
        &cap_draw,
        Arc::new(Flag::default()),
    );
    io.would_block();
    queue_location(&io, &frames, &binding, 5);
    queue_crossing_selection(&io, &frames, &second, &contents, &holder);
    queue_body(&io, 7, endpoint(2), &holder);
    let (env, caller) = arrival(&mut mount, 1);
    let root = mount.root();
    let Reply::Entry(entry) = mount
        .answer(
            &env,
            MountRequest::Lookup {
                caller: &caller,
                parent: root,
                name: Name::new(fixture::crossing::component(0).as_bytes()).unwrap(),
            },
        )
        .outcome
        .unwrap()
    else {
        panic!("crossed entry");
    };
    let accepted = SettledReply::Accepted { entries: 0 };
    assert_eq!(mount.check(HeldReply::Answer), Ok(()));
    mount.settle(accepted);
    assert!(!mount.end());

    io.would_block();
    queue_location(&io, &frames, &binding, 9);
    queue_body(&io, 8, endpoint(2), &holder);
    io.read(fixture::suspect());
    queue_body(&io, 9, endpoint(2), &contents);
    let (env, caller) = arrival(&mut mount, 2);
    assert!(matches!(
        mount
            .answer(
                &env,
                MountRequest::GetAttributes {
                    caller: &caller,
                    node: entry.node,
                }
            )
            .outcome,
        Err(VfsError::Stale)
    ));
    assert_eq!(mount.check(HeldReply::Answer), Err(VfsError::Stale));
    mount.settle(SettledReply::NotAccepted);
    assert!(mount.end());
}

#[test]
fn cancel_during_checked_status_verdict_prevents_id_reservations() {
    let results = [true, false].map(|lookup| {
        let frames = Frames::new(0);
        let (time, random, cell_name, io) = (Time::new(), Draw::new(), cell(), fixture::driver());
        let cancel = Arc::new(Flag::default());
        let remaining = Arc::new(AtomicUsize::new(0));
        let clock = CancelOnSample {
            clock: &time,
            cancel: &cancel,
            remaining: &remaining,
        };
        let mut owner = owner_with_budget(&time, &random, &cell_name, io.clone(), 65_536);
        let cap_draw = SeededRng::new(42);
        let (contents, holder) = fixture::crossing::full_holder(&frames);
        let mut mount = start_mount(&mut owner, &frames, &holder, &cap_draw, cancel.clone());
        mount.test_owner().clock = &clock;
        let [binding, second] = crossing_entries(&frames);
        io.would_block();
        queue_location(&io, &frames, &binding, 5);
        let status_call = if lookup {
            queue_crossing_selection(&io, &frames, &second, &contents, &holder);
            7
        } else {
            3
        };
        // Arm on receipt of the last status: receive, completion ACK, verdict.
        let countdown = remaining.clone();
        io.after_queued_reads(move || countdown.store(3, Ordering::SeqCst));
        queue_body(&io, status_call, endpoint(2), &holder);
        let (env, caller) = arrival(&mut mount, 1);
        let root = mount.root();
        let operation = if lookup {
            MountRequest::Lookup {
                caller: &caller,
                parent: root,
                name: Name::new(fixture::crossing::component(0).as_bytes()).unwrap(),
            }
        } else {
            MountRequest::OpenDirectory {
                caller: &caller,
                node: root,
            }
        };
        let answer = mount.answer(&env, operation);
        assert_eq!(io.unread(), 0, "lookup={lookup}");
        (answer.outcome.map(|_| ()), mount.test_last_ids())
    });
    assert_eq!(
        results,
        [(Err(VfsError::Interrupted), (1, 0, 0)); 2],
        "crossed lookup and directory open outcomes and last node, handle, and chain IDs"
    );
}

#[test]
fn crossing_workspace_reserves_only_the_admitted_path() {
    use CrossingOperation::{Link, Lookup, Status};
    for (second, depth, operation, calls, edges) in [
        (&b""[..], 0, Status, 3, 0),
        (b"", 0, Lookup, 5, 1),
        (b"vol.only2", 0, Lookup, 9, 1),
        (b"vol.only2", 0, Link, 4, 0),
        (b"vol.only2", 3, Status, 20, 3),
    ] {
        let mut ledger = Ledger::new(b"vol.only1", second);
        let mut tickets = Vec::new();
        ledger
            .reserve_workspace(&mut tickets, operation, depth)
            .unwrap();
        assert_eq!(tickets.capacity(), calls);
        assert_eq!(ledger.observations.capacity(), calls);
        assert_eq!(ledger.edges.capacity(), edges);
    }
}

#[test]
fn tickets_and_fixed_proof_slots_refuse_one_past_then_release() {
    prepared(|_, check| {
        let ticket = check.tickets[0].clone();
        for _ in 0..2 {
            let mut ledger = Ledger::new(b"vol.only1", b"vol.only2");
            let mut tickets = Vec::new();
            ledger
                .reserve_workspace(&mut tickets, CrossingOperation::Lookup, MAX_DEPTH)
                .unwrap();
            assert_eq!(tickets.capacity(), 169);
            assert_eq!(ledger.observations.capacity(), 169);
            assert_eq!(ledger.edges.capacity(), 33);
            for _ in 0..169 {
                ledger.reserve(&tickets).unwrap();
                tickets.push(ticket.clone());
            }
            assert_eq!(ledger.reserve(&tickets), Err(ListingError::CallLimit));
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
    let file = super::super::volume_root(VolumeId(VOLUME));
    claim_result(
        owner,
        check,
        (file, CrossingOperation::ReadDirectory(None), outcome),
        (opening, handle),
        SECOND,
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

#[test]
fn claim_rechecks_each_independent_observation_relation() {
    for change in [
        "unchanged",
        "peer",
        "policy",
        "address plan",
        "fetch verdict",
        "finished",
        "entry slot",
        "expected root",
        "binding",
        "opening",
        "handle",
        "file slot",
        "grant",
    ] {
        prepared(|_, mut check| {
            let mut allowed = true;
            match change {
                "unchanged" => {}
                "peer" => {
                    // Keep the observation and supplied ticket individually bound.
                    for (file_index, location_index) in [(2, 0), (3, 1)] {
                        let mut ticket = check.tickets[location_index].clone();
                        ticket.server = Server::File;
                        ticket.volume = Some(check.binding_root.volume);
                        ticket.call = check.tickets[file_index].call;
                        ticket.planned_from = check.tickets[file_index].planned_from;
                        check.tickets[file_index] = ticket.clone();
                        check.ledger.observations[file_index].ticket = ticket;
                    }
                }
                "policy" => allowed = false,
                "address plan" => {
                    check.tickets[7].planned_from = Some(check.tickets[0].call);
                    check.ledger.observations[7].ticket = check.tickets[7].clone();
                }
                "fetch verdict" => {
                    let Evidence::File(file) = &mut check.ledger.observations[165].evidence else {
                        panic!("file")
                    };
                    file.data.as_mut().unwrap().count += 1;
                }
                "finished" => check.ledger.finished = true,
                "file slot" => {
                    let Evidence::File(file) = &mut check.ledger.observations[164].evidence else {
                        panic!("file")
                    };
                    file.slot = VolumeSlot::Second;
                }
                "grant" => {
                    let Evidence::File(file) = &mut check.ledger.observations[165].evidence else {
                        panic!("file")
                    };
                    file.record = ironafs_proto::fs::FetchStatus::new(file.fid)
                        .unwrap()
                        .decode_record(&status_body(&Frames::new(0), 2, 51_200, [0; 2]))
                        .unwrap();
                }
                _ => {
                    let locations = check.ledger.locations();
                    let Evidence::Entry(entry) = &mut check.ledger.observations[6].evidence else {
                        panic!("entry")
                    };
                    match change {
                        "entry slot" => entry.context.slot = VolumeSlot::Binding,
                        "expected root" => entry.context.expected = None,
                        "binding" => entry.context.binding = None,
                        "opening" => entry.context.opening = true,
                        "handle" => {
                            entry.context.handle =
                                Some(super::super::Locations::new(locations).unwrap());
                        }
                        _ => panic!("case"),
                    }
                }
            }
            let result = check.ledger.verify(
                &check.tickets,
                &check.replay,
                Names::new(b"vol.only1", b"vol.only2"),
                (endpoint(2).0, allowed),
                check.binding_root,
                &CrossingClaim {
                    decision: CrossingDecision {
                        file: check.binding_root,
                        operation: CrossingOperation::ReadDirectory(None),
                        outcome: Ok(()),
                        component: None,
                    },
                    opening: false,
                    handle: None,
                },
            );
            let expected = if change == "unchanged" {
                Ok(())
            } else {
                Err(PublishError::Stale)
            };
            assert_eq!(result, expected, "{change}");
        });
    }
}

#[test]
fn claim_deadline_outranks_a_simultaneous_drain_refusal() {
    prepared(|owner, mut check| {
        // A lost admission causes the drain to refuse before sampling time.
        owner.veto = true;
        let stamp = owner.clock.sample().unwrap();
        check.deadline = crate::time::deadline_after(
            owner.clock,
            ironafs_time::ClockKind::Boot,
            &stamp,
            std::time::Duration::ZERO,
        )
        .unwrap();
        assert_eq!(
            claim(owner, check),
            Err(PublishError::Refused(ironafs_rx::NotSentCause::Deadline))
        );
    });
}

#[test]
fn cancel_during_claim_deadline_refuses_crossing() {
    // The empty drain samples at entry and exit, then the claim samples.
    prepared_operation(
        false,
        CrossingOperation::ReadDirectory(None),
        3,
        |owner, check, _| {
            assert_eq!(owner.io.unread(), 0);
            assert_eq!(
                claim(owner, check),
                Err(PublishError::Refused(NotSentCause::Cancelled))
            );
        },
    );
}

#[test]
fn earlier_tickets_are_checked_before_call_and_fetch_decoding() {
    for decoding in [false, true] {
        prepared(|owner, check| {
            let frames = Frames::new(0);
            let time = Time::new();
            let request = inputs(&time, &frames, Arc::new(Flag::default()));
            owner.period += 1;
            let writes = owner.io.writes();
            if decoding {
                let mut read = super::super::super::VolumeRead::new(
                    &request,
                    super::super::super::ReadMode::Mount,
                    check.ledger.binding().unwrap(),
                    check.tickets[2].connection(),
                    check.tickets.clone(),
                );
                read.crossing = Some(check.ledger);
                let Evidence::File(file) =
                    &read.crossing.as_ref().unwrap().observations[165].evidence
                else {
                    panic!("fetch")
                };
                let plan = file.data.as_ref().unwrap().plan;
                let (contents, _) = fixture::crossing::full_holder(&frames);
                queue_body(&owner.io, 163, endpoint(2), &contents);
                let (mut result, _) = owner
                    .fetch_with_link(
                        crate::Call {
                            connection: check.tickets[2].connection(),
                            server: Server::File,
                            bytes: &plan.encode().unwrap(),
                            request_cap: 64,
                            reply_cap: usize::try_from(plan.reply_cap()).unwrap(),
                            deadline: request.deadline,
                            cancel: request.cancel.clone(),
                            planning: None,
                        },
                        None,
                        super::super::super::ListingFence::Legacy(&[]),
                        |_| true,
                    )
                    .unwrap();
                let writes = owner.io.writes();
                assert_eq!(
                    read.decode_crossing_frame(
                        owner,
                        plan,
                        &check.tickets[164],
                        &mut result,
                        Operation::Read,
                        None,
                    )
                    .err(),
                    Some(ListingError::Publish(PublishError::Stale))
                );
                assert_eq!(owner.io.writes(), writes);
                return;
            }
            let result = owner.listing_call(
                &request,
                (check.tickets[2].connection(), Procedure::FetchStatus),
                &[0; 16],
                (16, 128),
                (None, |_| true),
                super::super::super::ListingFence::Checked(&check.tickets),
            );
            assert_eq!(
                result.err(),
                Some(ListingError::Publish(PublishError::Stale))
            );
            assert_eq!(owner.io.writes(), writes);
        });
    }
}

#[test]
fn checked_call_reports_cancel_before_a_crossed_file_ticket() {
    crossed_call_refusal(false, NotSentCause::Cancelled);
}

#[test]
fn checked_call_reports_close_before_cancel_and_a_crossed_file_ticket() {
    crossed_call_refusal(true, NotSentCause::Closed);
}

#[track_caller]
fn crossed_call_refusal(close: bool, expected: NotSentCause) {
    prepared(|owner, check| {
        let frames = Frames::new(0);
        let time = Time::new();
        let cancel = Arc::new(Flag::default());
        let request = inputs(&time, &frames, cancel.clone());
        let connection = check.tickets[2].connection();
        owner.advance_count();
        cancel.fire();
        if close {
            owner.close(Close::Connection(connection));
        }
        refused_before_send(owner, &check, &request, expected);
    });
}

#[test]
fn checked_call_reports_expiry_before_an_earlier_stale_ticket() {
    prepared(|owner, check| {
        let frames = Frames::new(0);
        let time = Time::new();
        let mut request = inputs(&time, &frames, Arc::new(Flag::default()));
        let stamp = owner.clock.sample().unwrap();
        request.deadline = crate::time::deadline_after(
            owner.clock,
            ironafs_time::ClockKind::Boot,
            &stamp,
            std::time::Duration::ZERO,
        )
        .unwrap();
        owner.period += 1;
        refused_before_send(owner, &check, &request, NotSentCause::Deadline);
    });
}

#[track_caller]
fn refused_before_send(
    owner: &mut Owner<'_, Script>,
    check: &CrossingCheck,
    request: &crate::ListingRequest<'_>,
    expected: NotSentCause,
) {
    let writes = owner.io.writes();
    let result = owner.listing_call(
        request,
        (check.tickets[2].connection(), Procedure::FetchStatus),
        &[0; 16],
        (16, 128),
        (None, |_| true),
        super::super::super::ListingFence::Checked(&check.tickets),
    );
    assert_eq!(
        result.err(),
        Some(ListingError::Publish(PublishError::Refused(expected)))
    );
    assert_eq!(owner.io.writes(), writes);
}

#[test]
fn crossing_checks_reused_root_identity_and_new_root_time_before_returning() {
    for replaying in [false, true] {
        prepared(|owner, check| {
            let frames = Frames::new(0);
            let time = Time::new();
            let request = inputs(&time, &frames, Arc::new(Flag::default()));
            let [binding, second] = crossing_entries(&frames);
            owner.io.would_block();
            queue_body(&owner.io, 5, endpoint(0), &binding);
            queue_body(&owner.io, 6, endpoint(0), &frames.replies[1]);
            let (contents, holder) = fixture::crossing::full_holder(&frames);
            let mut text = status_body(&frames, 3, 11, [8; 2]);
            patch(&mut text, 36, 0o644);
            let mut call = 162;
            for index in 0..if replaying { 2 } else { 1 } {
                let target = if index == 0 {
                    b"%vol.only2."
                } else {
                    b"%vol.only1."
                };
                for body in [&holder, &contents, &text, &data_body(target, &text)] {
                    call += 1;
                    queue_body(&owner.io, call, endpoint(2), body);
                }
                if index == 0 {
                    queue_body(&owner.io, 7, endpoint(0), &second);
                    queue_body(&owner.io, 8, endpoint(0), &frames.replies[1]);
                }
                let mut root = holder.clone();
                if !replaying {
                    patch(&mut root, 52, 1 << 31);
                }
                call += 1;
                queue_body(&owner.io, call, endpoint(2), &root);
            }
            queue_body(&owner.io, call + 1, endpoint(2), &holder);
            let mut replay = if replaying {
                check.replay[..2].to_vec()
            } else {
                Vec::new()
            };
            if replaying {
                replay[1].root.vnode = Vnode(99);
            }
            let before = fixture::requests_on_wire(&owner.io).len();
            let root = check.binding_root;
            let outcome = owner.prepare_crossing(
                &request,
                CrossingInput {
                    replay,
                    ..crossing_input(
                        root,
                        if replaying {
                            CrossingOperation::Status
                        } else {
                            CrossingOperation::Lookup
                        },
                        SECOND,
                    )
                },
                |owner, read| {
                    if replaying {
                        read.mount_status(owner, root, CrossingOperation::Status)
                            .map(|_| ())
                    } else {
                        read.lookup_crossing(
                            owner,
                            root,
                            fixture::crossing::component(0).as_bytes(),
                        )
                        .map(|_| ())
                    }
                },
            );
            let expected = if replaying {
                ListingError::VolumeMismatch
            } else {
                ListingError::Protocol(ironafs_proto::Error {
                    procedure: Procedure::FetchStatus,
                    kind: ironafs_proto::ErrorKind::ReplyInvalid,
                    field: "status.client_mtime",
                })
            };
            assert_eq!(outcome.answer, Err(expected));
            assert_eq!(
                fixture::requests_on_wire(&owner.io).len() - before,
                if replaying { 13 } else { 9 }
            );
        });
    }
}

#[test]
fn idle_crossing_check_and_claim_reject_stale_empty_or_receive_loss() {
    use ironafs_time::{BootInstant, Clock};
    use std::{io::ErrorKind, time::Duration};
    for startup in [false, true] {
        for loss in [false, true] {
            let (time, draw, cell, socket) = (Time::new(), Draw::new(), cell(), Script::default());
            let mut owner = script::owner(&time, &draw, &cell, socket.clone())
                .with_idle_service(Arc::new(Flag::default()))
                .unwrap();
            let fs = script::open(&mut owner, Server::File);
            time.advance(Duration::from_millis(20));
            owner.turn();
            let deadline = time.deadline();
            let ticket = script::ticket(&mut owner, &socket, fs, 1, deadline, None);
            let count = owner.suspect_count();
            let request = crate::ListingRequest {
                volume: b"vol.only1",
                location: fixture::FILE,
                location_loopback_only: false,
                file_addresses: &[fixture::FILE],
                deadline,
                cancel: Arc::new(Flag::default()),
            };
            if loss {
                socket.receive_error(ErrorKind::Other);
            } else {
                // Isolate the freshness predicate from the gap count. The
                // exact stamp bypasses the clock's regression detector.
                let mut stale = time.sample().unwrap();
                stale.boot = BootInstant::from_nanos(19_999_999);
                time.samples([Some(Duration::ZERO); 4]);
                time.scripted([script::Sample::Exact(stale)]);
            }
            let binding_root = range_file();
            let before = socket.writes();
            if startup {
                assert!(matches!(
                    owner.claim_crossing::<false>(&request, &[ticket]),
                    Err(ListingError::Publish(PublishError::Stale))
                ));
            } else {
                owner.pending_read = Some(1);
                assert_eq!(
                    owner.check_crossing(
                        CrossingCheck {
                            request: None,
                            owner: owner.identity.clone(),
                            sequence: 1,
                            deadline,
                            cancel: request.cancel,
                            ledger: Ledger::new(request.volume, SECOND),
                            tickets: vec![ticket],
                            replay: vec![],
                            binding_root,
                            disposed: DisposalFlag::default(),
                        },
                        (deadline, &mut false),
                        (request.volume, SECOND),
                        fixture::FILE,
                        &CrossingClaim {
                            decision: CrossingDecision {
                                file: binding_root,
                                operation: CrossingOperation::ReadDirectory(None),
                                outcome: Ok(()),
                                component: None
                            },
                            opening: false,
                            handle: None,
                        },
                        || Err(PublishError::Rights),
                    ),
                    Err(PublishError::Stale)
                );
            }
            assert_eq!(socket.writes(), before);
            assert_eq!(owner.suspect_count(), count + u64::from(loss));
        }
    }
}

mod trial;

#[test]
fn sponsored_two_volume_resend_checks_the_earlier_ticket() {
    let frames = Frames::new(0);
    let time = Arc::new(Time::new());
    let (random, cell_name, io) = (Draw::new(), cell(), fixture::driver());
    let mut owner = owner_with_budget(&time, &random, &cell_name, io.clone(), 65_536);
    let (_, holder) = fixture::crossing::full_holder(&frames);
    let random_caps = SeededRng::new(42);
    let mut mount = start_mount(
        &mut owner,
        &frames,
        &holder,
        &random_caps,
        Arc::new(Flag::default()),
    );
    let owner = mount.test_owner();
    let file = owner.file_connection.unwrap().0;
    let request = inputs(&time, &frames, Arc::new(Flag::default()));
    queue_body(&io, 3, endpoint(2), b"ok");
    let earlier = owner
        .fetch(script::call(file, request.deadline, None))
        .unwrap()
        .ticket
        .unwrap();
    let next = io.clone();
    let clock = time.clone();
    let reply = holder.clone();
    io.after_next_send(move || {
        next.read(fixture::suspect());
        next.would_block();
        let clock = clock.clone();
        next.after_queued_reads(move || clock.advance(std::time::Duration::from_secs(1)));
        next.would_block();
        queue_body(&next, 4, endpoint(2), &reply);
    });
    let result = owner.listing_call(
        &request,
        (file, Procedure::FetchStatus),
        &[0; 16],
        (16, holder.len()),
        (None, |_| true),
        super::super::super::ListingFence::Checked(&[earlier]),
    );
    assert_eq!(
        result.err(),
        Some(ListingError::Stale(Procedure::FetchStatus))
    );
    assert_eq!(owner.outgoing_counts().request_retransmits, 0);
}
