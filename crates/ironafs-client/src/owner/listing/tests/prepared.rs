// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Authority carried by answers prepared over scripted reads.

use super::*;
use crate as client;

#[path = "../../../../tests/it/vl_fs.rs"]
#[expect(
    dead_code,
    reason = "rule 15: the shared listing fixture also serves integration tests"
)]
mod fixture;
#[path = "../../../../tests/it/script.rs"]
#[expect(
    dead_code,
    reason = "rule 15: the shared transport also scripts low-level integration cases"
)]
mod script;

use fixture::{Frames, STATUS_START, VOLUME, driver, endpoint, inputs, patch, queue_body};
use script::{Draw, Script, Time, cell, owner_with_budget};

#[derive(Clone, Copy, Debug)]
enum DirectoryRead {
    Child,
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
        DirectoryRead::Child | DirectoryRead::Absent => {
            let (name, expected) = if matches!(read, DirectoryRead::Child) {
                let mut status = frames.replies[2].clone();
                patch(&mut status, 4, 1);
                patch(&mut status, 12, 40);
                queue_body(&script, 3, endpoint(2), &status);
                (b"small.txt".as_slice(), Some(child))
            } else {
                (b"missing".as_slice(), None)
            };
            let (answer, check) = owner
                .prepare_lookup_by_id(&request, root, name)
                .unwrap()
                .into_unchecked_parts();
            assert_eq!(answer.unwrap().value.map(|(id, _)| id), expected);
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
            // Only the root listing judges the right of a status that has
            // no length. A read by file id refuses that status first.
            let of_root = matches!(read, DirectoryRead::DeniedStatus);
            let (answer, check) = owner
                .with_volume(&request, None, |owner, volume| {
                    volume.list(owner, root, of_root, |directory, status| {
                        Ok((directory, status.status))
                    })
                })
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
    verify(&mut owner, check);
}

#[test]
fn prepared_directory_answers_carry_and_check_their_authority() {
    for (read, operation, expected) in [
        (DirectoryRead::Child, Operation::Lookup, Decision::Granted),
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
                assert_eq!(grant.rights.decision(operation), expected, "{read:?}");
                if matches!(read, DirectoryRead::DeniedStatus) {
                    assert_eq!(status.extent(), None);
                    assert_eq!(grant.version, None);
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
