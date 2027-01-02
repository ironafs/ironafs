// SPDX-FileCopyrightText: 2027 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Checked fresh status, data and refusal evidence on the combined path.

use ironafs_cache::directory::ObservationUse;
use ironafs_proto::Operation;
use ironafs_vfs::{AccessMask, ByteRange};

use super::*;
use fixture::{STATUS_START, data_body, status_body};


#[test]
fn planning_checks_extent_kind_bound_and_grant_before_data() {
    for (kind, length, upper, masks, expected, observed) in [
        (2, 2048, 1, [0, 0], VfsError::Protocol, None),
        (3, 2048, 1, [0, 0], VfsError::Protocol, None),
        (9, 2048, 1, [0, 0], VfsError::Protocol, None),
        (
            9,
            2048,
            0,
            [0, 0],
            VfsError::NotSupported,
            Some(ObservationUse::Proceed),
        ),
        (
            2,
            51_201,
            0,
            [0, 0],
            VfsError::Protocol,
            Some(ObservationUse::Reject(VfsError::Access)),
        ),
        (
            2,
            2048,
            0,
            [0, 0],
            VfsError::Access,
            Some(ObservationUse::Reject(VfsError::Access)),
        ),
    ] {
        let fixture = TrialFixture::new();
        let mut owner = fixture.trial_owner();
        let random = SeededRng::new(42);
        let mut mount = started(&fixture, &mut owner, &random);
        routing::warm(&fixture, &mut mount);
        let mut status = status_body(&fixture.frames, kind, length, masks);
        patch(&mut status, 64, upper);
        file_replies(&fixture, 3, &[&status]);
        assert_eq!(
            fill::lookup(&mut mount, 2, b"small.txt")
            .unwrap_err(),
            expected
        );
        let files = mount.test_crossing_check().test_files().collect::<Vec<_>>();
        assert_eq!(files.len(), 1);
        assert!(files[0].2.is_some());
        assert_eq!(
            files[0].3,
            observed.map(|verdict| (Operation::Lookup, verdict))
        );
        assert_eq!(&procedures(&fixture)[6..], [132]);
        settle(&mut mount, SettledReply::Accepted { entries: 0 });
        file_replies(&fixture, 4, &[&status]);
        assert_eq!(
            open::opendir(&mut mount, 3)
            .unwrap_err(),
            expected,
        );
        let seen = mount.test_crossing_check().test_files().last().unwrap().3;
        assert_eq!(
            seen,
            observed.map(|_| (
                Operation::ReadDirectory,
                ObservationUse::Reject(VfsError::Access)
            ))
        );
        assert_eq!(&procedures(&fixture)[7..], [132]);
        settle(&mut mount, SettledReply::Accepted { entries: 0 });
    }
}

#[test]
fn whole_directory_checks_structure_then_grant_then_version_then_contents() {
    for (kind, length, count, masks, expected, observed) in [
        (2, 2048, 2047, [0, 0], VfsError::Protocol, false),
        (9, 2048, 2048, [8, 8], VfsError::Stale, true),
        (2, 2048, 2048, [8, 9], VfsError::Access, true),
        (2, 2048, 2048, [0, 0], VfsError::Access, true),
        (2, 2048, 2048, [8, 8], VfsError::Stale, true),
        (2, 2048, 2048, [8, 8], VfsError::Protocol, true),
    ] {
        let fixture = TrialFixture::new();
        let mut owner = fixture.trial_owner();
        let random = SeededRng::new(42);
        let mut mount = started(&fixture, &mut owner, &random);
        routing::warm(&fixture, &mut mount);
        // Invalid bytes are deliberate. Only the last case may decode them.
        let plan = status_body(&fixture.frames, 2, 2048, [8, 9]);
        let mut reply = status_body(&fixture.frames, kind, length, masks);
        if count != 2048 || expected != VfsError::Protocol {
            patch(&mut reply, 16, 22);
        }
        let body = data_body(&vec![0; count], &reply);
        file_replies(&fixture, 3, &[&plan, &body]);
        let result = fill::lookup(&mut mount, 2, b"absent");
        assert_eq!(result.unwrap_err(), expected, "{kind} {length} {masks:?}");
        let files = mount.test_crossing_check().test_files().collect::<Vec<_>>();
        assert_eq!(files.len(), 2);
        assert_eq!(
            files[0].3,
            Some((Operation::Lookup, ObservationUse::Proceed))
        );
        assert_eq!(files[1].3.is_some(), observed);
        assert_eq!(files[0].2, files[1].2);
        if expected == VfsError::Access {
            assert_eq!(
                files[1].3,
                Some((Operation::Lookup, ObservationUse::Reject(VfsError::Access)))
            );
        }
        assert_eq!(&procedures(&fixture)[6..], [132, 65537]);
        settle(&mut mount, SettledReply::Accepted { entries: 0 });
        assert!(!mount.test_owner().test_has_deferred_retirement());
        assert_eq!(
            mount.test_owner().test_combined_location(None),
            observed && kind == 2 && expected != VfsError::Protocol
        );
    }
}

#[test]
fn status_only_checks_its_own_grants_and_defers_refusals_to_claim() {
    for (kind, size, mask, grants, expected) in [
        (2, 2048, AccessMask::EXECUTE, [8, 8], Ok(())),
        (2, 2048, AccessMask::EXECUTE, [7, 7], Err(VfsError::Access)),
        (2, 2048, AccessMask::EXECUTE, [8, 9], Err(VfsError::Access)),
        (2, 51_201, AccessMask::EXECUTE, [8, 8], Ok(())),
        (2, 51_201, 0, [0, 0], Err(VfsError::Protocol)),
        (
            3,
            4,
            AccessMask::EXECUTE,
            [8, 8],
            Err(VfsError::NotSupported),
        ),
        (
            9,
            2048,
            AccessMask::EXECUTE,
            [8, 8],
            Err(VfsError::NotSupported),
        ),
    ] {
        for crossed in [false, true] {
            let fixture = TrialFixture::new();
            let mut owner = fixture.trial_owner();
            let random = SeededRng::new(42);
            let mut mount = started(&fixture, &mut owner, &random);
            routing::warm(&fixture, &mut mount);
            let mut status = status_body(&fixture.frames, kind, size, grants);
            patch(&mut status, 36, 0);
            file_replies(&fixture, 3, &[&status]);
            assert_eq!(
                answer(&mut mount, 2, |caller, node| MountRequest::Access {
                    caller,
                    node,
                    mask: AccessMask::from_bits(mask).unwrap(),
                })
                .map(|_| ()),
                expected
            );
            assert!(
                mount
                    .test_crossing_check()
                    .test_files()
                    .all(|(_, _, fence, observed)| fence.is_some() && observed.is_some())
            );
            assert_eq!(&procedures(&fixture)[6..], [132]);
            if crossed {
                fixture.io.read(fixture::suspect());
                assert_eq!(mount.check(HeldReply::Answer), Err(VfsError::Stale));
                mount.settle(SettledReply::NotAccepted);
                assert!(!mount.end());
            } else {
                settle(&mut mount, SettledReply::Accepted { entries: 0 });
            }
        }
    }
}

#[test]
fn fresh_page_continuation_compares_version_and_count_even_at_eof() {
    let fixture = TrialFixture::new();
    let mut owner = fixture.trial_owner();
    let random = SeededRng::new(42);
    let mut mount = started(&fixture, &mut owner, &random);
    let handle = open_directory(&fixture, &mut mount, 1, 3, 2);
    let parent = status_body(&fixture.frames, 2, 2048, [8, 8]);
    let payload = &fixture.frames.replies[3][8..STATUS_START];
    let full = data_body(payload, &parent);
    file_replies(&fixture, 3, &[&parent, &full]);
    let listing = page::start(&mut mount, 2, &handle).unwrap();
    let count = listing.entries().len();
    let eof = listing.entries().last().unwrap().next;
    settle(&mut mount, SettledReply::Accepted { entries: count });
    let fewer = fixture::capture("directory/directory-17-octet-name.page.hex");
    let mut newer = parent.clone();
    patch(&mut newer, 16, 22);
    for (id, call, status, body) in [
        (3, 5, &newer, data_body(payload, &newer)),
        (4, 7, &parent, data_body(&fewer, &parent)),
    ] {
        file_replies(&fixture, call, &[status, &body]);
        assert_eq!(page::page_at(&mut mount, id, &handle, eof).unwrap_err(), VfsError::Stale);
        let held = mount
            .test_crossing_check_option()
            .expect("expected the checked page refusal before page construction");
        assert_eq!(held.test_files().count(), 2);
        settle(&mut mount, SettledReply::Accepted { entries: 0 });
    }
    file_replies(&fixture, 9, &[&parent, &full]);
    let listing = page::page_at(&mut mount, 5, &handle, eof).unwrap();
    assert!(listing.entries().is_empty());
    assert_eq!(&procedures(&fixture)[6..], [132, 65537].repeat(4));
    settle(&mut mount, SettledReply::Accepted { entries: 0 });
}

#[test]
fn node_and_handle_reads_observe_their_own_status_and_data() {
    for link in [false, true] {
        let fixture = TrialFixture::new();
        let mut owner = fixture.trial_owner();
        let random = SeededRng::new(42);
        let mut mount = started(&fixture, &mut owner, &random);
        routing::warm(&fixture, &mut mount);
        let mut status = status_body(&fixture.frames, if link { 3 } else { 1 }, 4, [0, 0]);
        patch(&mut status, 36, 0o755);
        let data = data_body(b"path", &status);
        let node = routing::lookup_file(&fixture, &mut mount, &status);
        file_replies(&fixture, 6, &[&status]);
        assert!(matches!(
            answer(&mut mount, 3, |caller, _| MountRequest::GetAttributes {
                caller,
                node
            }),
            Ok(Reply::Attributes(_))
        ));
        assert_eq!(
            mount.test_crossing_check().test_files().last().unwrap().3,
            Some((Operation::ReadDirectory, ObservationUse::Proceed))
        );
        settle(&mut mount, SettledReply::Accepted { entries: 0 });

        let operation = if link {
            file_replies(&fixture, 7, &[&status, &data]);
            assert!(matches!(
                answer(&mut mount, 4, |caller, _| MountRequest::ReadLink {
                    caller,
                    node
                }),
                Ok(Reply::LinkTarget(_))
            ));
            Operation::ReadLink
        } else {
            let empty = status_body(&fixture.frames, 1, 0, [0, 0]);
            file_replies(&fixture, 7, &[&empty, &data_body(b"", &empty)]);
            let handle = open::open_file(&mut mount, 4, node).unwrap();
            assert_eq!(mount.test_crossing_check().test_files().count(), 2);
            settle(&mut mount, SettledReply::Accepted { entries: 0 });
            file_replies(&fixture, 9, &[&status, &data]);
            assert!(matches!(
                handle_answer(&mut mount, 5, |_| MountRequest::Read {
                    handle: &handle,
                    node,
                    range: ByteRange::new(0, 4).unwrap(),
                }),
                Ok(Reply::Data(_))
            ));
            Operation::Read
        };
        let files = mount.test_crossing_check().test_files().collect::<Vec<_>>();
        assert_eq!(files.len(), 2);
        assert_eq!(files[1].0, files[0].0);
        assert_eq!(files[1].2, files[0].2);
        assert_eq!(files[1].3, Some((operation, ObservationUse::Proceed)));
        settle(&mut mount, SettledReply::Accepted { entries: 0 });
    }
}

#[test]
fn a_fresh_absence_keeps_the_parents_checked_prefix_through_claim() {
    for crossed in [false, true] {
        let fixture = TrialFixture::new();
        let mut owner = fixture.trial_owner();
        let random = SeededRng::new(42);
        let mut mount = started(&fixture, &mut owner, &random);
        routing::warm(&fixture, &mut mount);
        let parent = status_body(&fixture.frames, 2, 2048, [8, 8]);
        let body = data_body(&fixture.frames.replies[3][8..STATUS_START], &parent);
        file_replies(&fixture, 3, &[&parent, &body]);
        assert_eq!(
            fill::lookup(&mut mount, 2, b"absent")
            .unwrap_err(),
            VfsError::NotFound,
        );
        assert_eq!(&procedures(&fixture)[6..], [132, 65537]);
        if crossed {
            fixture.io.read(fixture::suspect());
            assert_eq!(mount.check(HeldReply::Answer), Err(VfsError::Stale));
            mount.settle(SettledReply::NotAccepted);
            assert!(!mount.end());
        } else {
            let held = mount
                .test_crossing_check_option()
                .expect("expected the checked absence before claim");
            assert_eq!(held.test_files().count(), 2);
            settle(&mut mount, SettledReply::Accepted { entries: 0 });
        }
    }
}
