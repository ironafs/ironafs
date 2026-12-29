// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Authority carried by answers prepared over scripted reads.

use super::*;
use crate as client;
use ironafs_time::Clock;

#[path = "../../../../tests/it/vl_fs.rs"]
#[expect(
    dead_code,
    reason = "rule 15: the shared listing fixture also serves integration tests"
)]
pub(in crate::owner) mod fixture;
#[path = "../../../../tests/it/script.rs"]
#[expect(
    dead_code,
    reason = "rule 15: the shared transport also scripts low-level integration cases"
)]
pub(in crate::owner) mod script;

use fixture::{Frames, STATUS_START, VOLUME, driver, endpoint, inputs, patch, queue_body};
use script::{Draw, Script, Time, cell, owner_with_budget};

#[derive(Clone, Copy, Debug)]
enum DirectoryRead {
    Child,
    UnknownChild,
    Absent,
    PathAbsent,
    List,
    DeniedStatus,
    DeniedData,
    UndecidedData,
}

#[track_caller]
fn with_prepared_directory(
    read: DirectoryRead,
    verify: impl FnOnce(&mut Owner<'_, Script>, ReadCheck),
) {
    with_prepared_directory_time(read, |_, owner, check| verify(owner, check));
}

#[track_caller]
fn with_prepared_directory_time(
    read: DirectoryRead,
    verify: impl FnOnce(&Time, &mut Owner<'_, Script>, ReadCheck),
) {
    let mut frames = Frames::new(0);
    let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), driver());
    let mut owner = owner_with_budget(&time, &draw, &cell, script.clone(), 65_536);
    let root = FileId {
        volume: VolumeId(VOLUME),
        vnode: Vnode(1),
        uniquifier: Uniquifier(1),
    };
    let child = FileId {
        vnode: Vnode(2),
        uniquifier: Uniquifier(2),
        ..root
    };
    // Bind the planning status and contents to the same version. The
    // mask words describe lookup and listing only when they agree.
    patch(&mut frames.replies[2], 16, 22);
    let (status_masks, data_masks, steps) = match read {
        DirectoryRead::DeniedStatus => {
            patch(&mut frames.replies[2], 12, 0x8000_0000);
            ([1, 1], [9, 9], 3)
        }
        DirectoryRead::DeniedData => ([9, 9], [1, 1], 4),
        DirectoryRead::UndecidedData => ([9, 9], [9, 1], 4),
        _ => ([9, 9], [9, 9], 4),
    };
    for (offset, (status, data)) in [28, 32]
        .into_iter()
        .zip(status_masks.into_iter().zip(data_masks))
    {
        patch(&mut frames.replies[2], offset, status);
        patch(&mut frames.replies[3], STATUS_START + offset, data);
    }
    for (step, call) in [1, 2, 1, 2].into_iter().enumerate().take(steps) {
        frames.queue(&script, step, call);
    }
    let request = inputs(&time, &frames, Arc::new(Flag::default()));
    let check = match read {
        DirectoryRead::Child | DirectoryRead::UnknownChild | DirectoryRead::Absent => {
            let unknown = matches!(read, DirectoryRead::UnknownChild);
            let (name, expected) = if matches!(read, DirectoryRead::Absent) {
                (b"missing".as_slice(), None)
            } else {
                let mut status = frames.replies[2].clone();
                patch(&mut status, 4, if unknown { 9 } else { 1 });
                patch(&mut status, 12, 40);
                queue_body(&script, 3, endpoint(2), &status);
                (b"small.txt".as_slice(), Some(child))
            };
            let read = if unknown {
                owner.prepare_lookup(&request, root, name, true)
            } else {
                owner.prepare_lookup_by_id(&request, root, name)
            };
            let (answer, check) = read.unwrap().into_unchecked_parts();
            if unknown {
                assert!(matches!(
                    answer.unwrap_err().error,
                    ListingError::Protocol(Error {
                        kind: ErrorKind::UnknownFileType,
                        ..
                    })
                ));
            } else {
                assert_eq!(answer.unwrap().value.map(|(id, _)| id), expected);
            }
            check
        }
        DirectoryRead::PathAbsent => {
            let (answer, check) = owner
                .with_volume(&request, None, |owner, volume| {
                    volume.resolve(owner, &[b"missing"])
                })
                .unwrap()
                .into_unchecked_parts();
            assert_eq!(answer.unwrap_err().error, ListingError::NameAbsent);
            check
        }
        _ => {
            let (answer, check) = owner
                .prepare_list_by_id(&request, root)
                .unwrap()
                .into_unchecked_parts();
            match read {
                DirectoryRead::List => assert_eq!(answer.unwrap().value.0.entries().count(), 5),
                DirectoryRead::DeniedStatus => assert_eq!(
                    answer.unwrap_err().error,
                    ListingError::Denied(Procedure::FetchStatus)
                ),
                DirectoryRead::DeniedData => assert_eq!(
                    answer.unwrap_err().error,
                    ListingError::Denied(Procedure::FetchData64)
                ),
                DirectoryRead::UndecidedData => {
                    assert_eq!(answer.unwrap_err().error, ListingError::Undecided);
                }
                _ => panic!("expected a listing case, got {read:?}"),
            }
            check
        }
    };
    verify(&time, &mut owner, check);
}

#[test]
fn f78_deferred_kind_retirement_keeps_every_last_check() {
    use crate::{
        Close,
        owner::{Admission, kinds::KindFailure},
    };

    for fault in [
        "none",
        "cancel",
        "clock",
        "doubt",
        "deadline",
        "policy",
        "permit",
        "admission",
        "closed",
        "veto",
        "reset",
    ] {
        with_prepared_directory_time(DirectoryRead::List, |time, owner, mut check| {
            let link = owner.links[&check.tickets.last().unwrap().connection()];
            let connection = link.wire.handle;
            owner.defer_kind_failure(link, KindFailure::Silence, Some(time.sample().unwrap()));
            assert!(owner.machine.is_open(connection));
            let writes = owner.io.writes();
            let expected = match fault {
                "none" => None,
                "cancel" => {
                    let cancel = Arc::new(Flag::default());
                    cancel.fire();
                    check.cancel = cancel;
                    Some(PublishError::Refused(NotSentCause::Cancelled))
                }
                "clock" => {
                    time.samples([None]);
                    Some(PublishError::Refused(NotSentCause::ClockFailed))
                }
                "doubt" => {
                    time.advance(Duration::from_nanos(1));
                    time.regress(Duration::from_nanos(1));
                    Some(PublishError::Refused(NotSentCause::ClockFailed))
                }
                "deadline" => {
                    time.advance(Duration::from_secs(120));
                    Some(PublishError::Refused(NotSentCause::Deadline))
                }
                "policy" => {
                    owner.close(Close::Policy(None));
                    Some(PublishError::Refused(NotSentCause::Closed))
                }
                "permit" => {
                    owner.links.get_mut(&connection).unwrap().wire.permit += 1;
                    Some(PublishError::Refused(NotSentCause::Closed))
                }
                "admission" => {
                    owner.admission = Admission::Closed;
                    Some(PublishError::Refused(NotSentCause::Closed))
                }
                "closed" => {
                    owner.close(Close::Connection(connection));
                    Some(PublishError::Refused(NotSentCause::Closed))
                }
                "veto" => {
                    owner.veto = true;
                    Some(PublishError::Refused(NotSentCause::Closed))
                }
                "reset" => {
                    owner.io.read(script::callback(2));
                    Some(PublishError::Stale)
                }
                _ => panic!("unexpected fault"),
            };
            let evidence = check.evidence;
            assert_eq!(
                owner.check_read(check),
                expected.map_or(Ok(()), |error| Err(LocatedError {
                    error: ListingError::Publish(error),
                    evidence: Some(evidence)
                })),
                "{fault}"
            );
            assert_eq!(owner.io.writes(), writes, "claim must not send: {fault}");
            owner.settle_crossing();
            assert!(!owner.machine.is_open(connection), "{fault}");
        });
    }
}

#[test]
fn f78_deferred_kind_retirement_does_not_bypass_process_cutoff() {
    use crate::{
        SendCutoff, SendLimit,
        owner::{kinds::KindFailure, tests::Stop, transport::tests::send_limit::stopped},
    };
    for clock in [false, true] {
        with_prepared_directory_time(DirectoryRead::List, |time, owner, check| {
            let link = owner.links[&check.tickets.last().unwrap().connection()];
            let now = time.sample().unwrap();
            owner.defer_kind_failure(link, KindFailure::Silence, Some(now));
            owner.send_limit = Some(
                SendLimit::new(
                    core::net::SocketAddrV4::new(fixture::VL, 7003),
                    core::net::SocketAddrV4::new(fixture::FILE, 7000),
                    now.boot.checked_add(Duration::from_secs(1)).unwrap(),
                    now.boot.checked_add(Duration::from_secs(2)).unwrap(),
                    now,
                    &Stop,
                )
                .unwrap(),
            );
            if clock {
                time.samples([None]);
            } else {
                time.advance(Duration::from_secs(1));
            }
            stopped(
                || {
                    let _ = owner.check_read(check);
                },
                if clock {
                    SendCutoff::Clock
                } else {
                    SendCutoff::Mark
                },
            );
        });
    }
}

#[test]
fn prepared_directory_answers_carry_and_check_their_authority() {
    for (read, operation, expected) in [
        (DirectoryRead::Child, Operation::Lookup, Decision::Granted),
        (
            DirectoryRead::UnknownChild,
            Operation::Lookup,
            Decision::Granted,
        ),
        (DirectoryRead::Absent, Operation::Lookup, Decision::Granted),
        (
            DirectoryRead::PathAbsent,
            Operation::Lookup,
            Decision::Granted,
        ),
        (
            DirectoryRead::List,
            Operation::ReadDirectory,
            Decision::Granted,
        ),
        (
            DirectoryRead::DeniedStatus,
            Operation::ReadDirectory,
            Decision::Denied,
        ),
        (
            DirectoryRead::DeniedData,
            Operation::ReadDirectory,
            Decision::Denied,
        ),
        (
            DirectoryRead::UndecidedData,
            Operation::ReadDirectory,
            Decision::Undecided,
        ),
    ] {
        for alter in [false, true] {
            with_prepared_directory(read, |owner, mut check| {
                let (grant, (id, status), decision) = check
                    .publication
                    .authority
                    .as_mut()
                    .unwrap_or_else(|| panic!("missing directory authority for {read:?}"));
                assert_eq!(*decision, expected, "{read:?}");
                assert_eq!(grant.operation, operation, "{read:?}");
                assert_eq!(grant.fid, *id, "{read:?}");
                assert_eq!(
                    grant.status.grants().decision(operation),
                    expected,
                    "{read:?}"
                );
                if matches!(read, DirectoryRead::DeniedStatus) {
                    assert_eq!(status.extent(), None);
                    assert_eq!(grant.status.extent(), None);
                }
                let expected_check = if alter {
                    *decision = if expected == Decision::Denied {
                        Decision::Undecided
                    } else {
                        Decision::Denied
                    };
                    Err(LocatedError {
                        error: ListingError::Publish(PublishError::Rights),
                        evidence: Some(check.evidence),
                    })
                } else {
                    Ok(())
                };
                assert_eq!(
                    owner.check_read(check),
                    expected_check,
                    "{read:?}, alter={alter}"
                );
            });
        }
    }
}

#[test]
fn unknown_kind_answers_follow_withdrawn_policy() {
    use crate::Close;
    use fixture::{data_body, status_body};

    let withdrawn = PublishError::Refused(NotSentCause::Closed);
    with_prepared_directory(DirectoryRead::UnknownChild, |owner, check| {
        let evidence = Some(check.evidence);
        owner.close(Close::Policy(None));
        assert_eq!(
            owner.check_read(check),
            Err(LocatedError {
                error: ListingError::Publish(withdrawn),
                evidence,
            })
        );
    });

    for (directory, in_data) in [(false, false), (true, false), (false, true)] {
        let frames = Frames::new(0);
        let (script, time, draw, cell) = (driver(), Time::new(), Draw::new(), cell());
        let mut owner = owner_with_budget(&time, &draw, &cell, script.clone(), 65_536);
        frames.queue(&script, 0, 1);
        frames.queue(&script, 1, 2);
        let fid = FileId {
            volume: VolumeId(VOLUME),
            vnode: Vnode(1),
            uniquifier: Uniquifier(1),
        };
        let unknown = status_body(&frames, 9, 4, [8, 8]);
        let request = inputs(&time, &frames, Arc::new(Flag::default()));
        if in_data {
            let file = status_body(&frames, 1, 4, [8, 8]);
            queue_body(&script, 1, endpoint(2), &file);
            queue_body(&script, 2, endpoint(2), &data_body(b"data", &unknown));
            let refusal =
                owner.prepare_range_with_location(&request, fid, (0, 4), true, |_| Ok(()));
            owner.close(Close::Policy(None));
            assert_eq!(
                refusal.unwrap_err().error,
                ListingError::Protocol(Error {
                    kind: ErrorKind::FetchObjectMismatch,
                    procedure: Procedure::FetchData64,
                    field: "kind",
                })
            );
            assert_eq!(owner.claim_deadline(request.deadline), Ok(()));
        } else {
            queue_body(&script, 1, endpoint(2), &unknown);
            let (error, check) = if directory {
                let (answer, check) = owner
                    .prepare_list_with_location(&request, fid, true, |_| Ok(()))
                    .unwrap()
                    .into_unchecked_parts();
                (answer.unwrap_err(), check)
            } else {
                let (answer, check) = owner
                    .prepare_range_with_location(&request, fid, (0, 4), true, |_| Ok(()))
                    .unwrap()
                    .into_unchecked_parts();
                (answer.unwrap_err(), check)
            };
            assert!(matches!(
                error.error,
                ListingError::Protocol(Error {
                    kind: ErrorKind::UnknownFileType,
                    ..
                })
            ));
            owner.close(Close::Policy(None));
            assert_eq!(
                owner.check_read(check),
                Err(LocatedError {
                    error: ListingError::Publish(withdrawn),
                    evidence: error.evidence,
                })
            );
        }
    }
}

#[test]
fn held_check_refuses_after_a_low_level_publication() {
    with_prepared_directory(DirectoryRead::List, |owner, check| {
        let [_, _, plan, data] = check.tickets.as_slice() else {
            panic!("expected location and file tickets")
        };
        assert_eq!(
            owner.publish([plan, data], &Flag::default(), |_| true, 7),
            Ok(7)
        );
        let evidence = Some(check.evidence);
        assert_eq!(
            owner.check_read(check),
            Err(LocatedError {
                error: ListingError::Publish(PublishError::Stale),
                evidence,
            }),
        );
    });
}

#[test]
fn held_check_reports_a_crossed_ticket_before_a_lost_right() {
    with_prepared_directory(DirectoryRead::List, |owner, mut check| {
        // The status call that planned the data is left without its result.
        check.tickets.pop().unwrap();
        check.publication.authority.as_mut().unwrap().2 = Decision::Denied;
        let evidence = Some(check.evidence);
        assert_eq!(
            owner.check_read(check),
            Err(LocatedError {
                error: ListingError::Publish(PublishError::Stale),
                evidence,
            }),
        );
    });
}

#[track_caller]
fn start_scripted_mount<'a, 'owner>(
    owner: &'a mut Owner<'owner, Script>,
    frames: &Frames,
    random: &'a ironafs_test_support::SeededRng,
) -> crate::MountRunner<'a, 'owner, Script> {
    use crate::{MountConfig, MountRunner};
    use ironafs_vfs::{BindingId, ContextId, CredentialGeneration, Mint};

    for (step, call) in [(0, 1), (1, 2), (2, 1)] {
        frames.queue(&owner.io, step, call);
    }
    MountRunner::start(
        owner,
        MountConfig {
            volume: frames.name,
            location: fixture::VL,
            location_loopback_only: false,
            file_addresses: &[fixture::FILE],
            binding: BindingId(5),
            context: ContextId(6),
            generation: CredentialGeneration(7),
            permitted_uid: 1000,
        },
        Mint::new(),
        random,
        Arc::new(Flag::default()),
    )
    .unwrap()
}

#[test]
fn held_answer_and_live_call_stop_on_lasting_refusal() {
    use crate::{Close, HeldReply, MountRequest, SettledReply};
    use fixture::{requests_on_wire, status_body, suspect};
    use ironafs_test_support::SeededRng;
    use ironafs_vfs::{Attestation, BindingId, Envelope, Extensions, RequestId, VfsError};

    for (during_call, unknown_kind) in [(false, false), (false, true), (true, false)] {
        let frames = Frames::new(0);
        let (script, time, draw, cell) = (driver(), Time::new(), Draw::new(), cell());
        let mut owner = owner_with_budget(&time, &draw, &cell, script.clone(), 65_536);
        let random = SeededRng::new(48);
        let mut mount = start_scripted_mount(&mut owner, &frames, &random);

        script.would_block();
        frames.queue(&script, 0, 3);
        frames.queue(&script, 1, 4);
        if during_call {
            crate::owner::exhaust_suspect_count(mount.test_owner());
            script.read(suspect());
        } else if unknown_kind {
            let status = status_body(&frames, 9, 2048, [8, 8]);
            queue_body(&script, 2, endpoint(2), &status);
        } else {
            frames.queue(&script, 2, 2);
        }
        let env = Envelope {
            binding: BindingId(5),
            ingress: mount.arrive(RequestId(1)).unwrap(),
            extensions: Extensions::new(),
        };
        let caller = mount.attest(Attestation::FuseUid { uid: 1000 }).unwrap();
        let completion = mount.answer(
            &env,
            MountRequest::GetAttributes {
                caller: &caller,
                node: mount.root(),
            },
        );
        if during_call {
            assert_eq!(completion.outcome.unwrap_err(), VfsError::Stale);
            assert_eq!(mount.test_owner().suspect_count(), u64::MAX);
            assert_eq!(mount.check(HeldReply::Answer), Ok(()));
            mount.settle(SettledReply::Accepted { entries: 0 });
        } else {
            if unknown_kind {
                assert_eq!(completion.outcome.unwrap_err(), VfsError::NotSupported);
            } else {
                assert!(matches!(
                    completion.outcome,
                    Ok(ironafs_vfs::Reply::Attributes(_))
                ));
            }
            mount.test_owner().close(Close::Policy(None));
            assert_eq!(mount.check(HeldReply::Answer), Err(VfsError::Stale));
            mount.settle(SettledReply::NotAccepted);
        }
        assert!(mount.end());
        assert_eq!(mount.arrive(RequestId(2)).unwrap_err(), VfsError::Stale);
        assert_eq!(requests_on_wire(&script).len(), 6);
    }
}

#[track_caller]
fn hold_scripted_kind_page(
    mount: &mut crate::MountRunner<'_, '_, Script>,
    frames: &Frames,
    script: &Script,
) {
    use crate::{HeldReply, MountRequest, SettledReply};
    use ironafs_vfs::{
        Attestation, BindingId, Cookie, Envelope, Extensions, ListingBudget, Reply, RequestId,
    };

    let root = mount.root();
    script.would_block();
    for (step, call) in [(0, 3), (1, 4), (2, 2)] {
        frames.queue(script, step, call);
    }
    let env = Envelope {
        binding: BindingId(5),
        ingress: mount.arrive(RequestId(1)).unwrap(),
        extensions: Extensions::new(),
    };
    let caller = mount.attest(Attestation::FuseUid { uid: 1000 }).unwrap();
    let Reply::DirectoryOpened(handle) = mount
        .answer(
            &env,
            MountRequest::OpenDirectory {
                caller: &caller,
                node: root,
            },
        )
        .outcome
        .unwrap()
    else {
        panic!("expected a directory handle");
    };
    assert_eq!(mount.check(HeldReply::Answer), Ok(()));
    mount.settle(SettledReply::Accepted { entries: 0 });
    assert!(!mount.end());

    script.would_block();
    for (step, call) in [(0, 5), (1, 6), (2, 3), (3, 4)] {
        frames.queue(script, step, call);
    }
    let env = Envelope {
        ingress: mount.arrive(RequestId(2)).unwrap(),
        ..env
    };
    assert!(matches!(
        mount
            .answer(
                &env,
                MountRequest::ReadDirectory {
                    handle: &handle,
                    node: root,
                    cookie: Cookie::START,
                    budget: ListingBudget::new(4096).unwrap(),
                }
            )
            .outcome,
        Ok(Reply::Listing(_))
    ));
}

#[test]
fn kind_refusal_keeps_lasting_closure_when_the_driver_holds_an_error() {
    use crate::{Close, HeldReply, SettledReply};
    use ironafs_test_support::SeededRng;
    use ironafs_vfs::{RequestId, VfsError};

    #[derive(Debug)]
    enum Refusal {
        Shutdown,
        Veto,
        Policy,
        Permit,
    }
    for refusal in [
        Refusal::Shutdown,
        Refusal::Veto,
        Refusal::Policy,
        Refusal::Permit,
    ] {
        let mut frames = Frames::new(0);
        patch(&mut frames.replies[2], 16, 22);
        for offset in [28, 32] {
            patch(&mut frames.replies[2], offset, 8);
            patch(&mut frames.replies[3], STATUS_START + offset, 8);
        }
        let (script, time, draw, cell) = (driver(), Time::new(), Draw::new(), cell());
        let mut owner = owner_with_budget(&time, &draw, &cell, script.clone(), 65_536);
        let random = SeededRng::new(48);
        let mut mount = start_scripted_mount(&mut owner, &frames, &random);
        hold_scripted_kind_page(&mut mount, &frames, &script);
        let owner = mount.test_owner();
        match refusal {
            Refusal::Shutdown => owner.close(Close::Shutdown),
            Refusal::Veto => owner.veto = true,
            Refusal::Policy => owner.close(Close::Policy(None)),
            Refusal::Permit => {
                let link = owner
                    .links
                    .values_mut()
                    .find(|link| link.kind == Server::File)
                    .unwrap();
                link.wire.permit += 1;
            }
        }
        let (held, error) = match mount.directory_kinds(1) {
            Ok(_) => (HeldReply::Answer, None),
            Err(error) => (HeldReply::Error, Some(error)),
        };
        assert_eq!(
            mount.check(held).err().or(error),
            Some(VfsError::Stale),
            "{refusal:?}"
        );
        mount.settle(SettledReply::NotAccepted);
        assert!(mount.end(), "{refusal:?}");
        assert_eq!(
            mount.arrive(RequestId(3)).unwrap_err(),
            VfsError::Stale,
            "{refusal:?}"
        );
    }
}
