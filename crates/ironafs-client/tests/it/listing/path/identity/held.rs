// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Publication after encoding a held by-ID answer.

use ironafs_client::{
    CallError, Close, LocatedError, LocationEvidence, ReadCheck, Server, UncheckedRead,
};
use ironafs_rx::{ConnId, RpcError};

use crate::script::{call, open};

use super::*;

const EVIDENCE: Option<LocationEvidence> = Some(LocationEvidence {
    read_write_id: Some(VolumeId(VOLUME)),
    read_only_id: Some(VolumeId(0x2000_000a)),
    server: Some(SERVER),
});

impl Read {
    fn prepare(
        self,
        owner: &mut Owner<'_, Script>,
        request: &ListingRequest<'_>,
    ) -> (Result<(), LocatedError>, ReadCheck) {
        match self {
            Self::Status => hold(owner.prepare_status_by_id(request, fid(ROOT_FILE))),
            Self::Directory => hold(owner.prepare_list_by_id(request, fid(ROOT))),
            Self::Child => hold(owner.prepare_lookup_by_id(request, fid(ROOT), b"small.txt")),
            Self::Absent => hold(owner.prepare_lookup_by_id(request, fid(ROOT), b"missing")),
            Self::Range => hold(owner.prepare_read_range_by_id(
                request,
                fid(ROOT_FILE),
                u64::from(CHUNK) - 1,
                u64::from(CHUNK) + 2,
            )),
        }
    }
}

#[track_caller]
fn hold<T: std::fmt::Debug>(
    read: Result<UncheckedRead<T>, LocatedError>,
) -> (Result<(), LocatedError>, ReadCheck) {
    let (answer, check) = read.unwrap().into_unchecked_parts();
    (answer.map(|answer| drop(located(answer))), check)
}

fn refused(error: PublishError) -> Result<(), LocatedError> {
    Err(LocatedError {
        error: ListingError::Publish(error),
        evidence: EVIDENCE,
    })
}

#[test]
fn held_reads_check_breaks_after_all_four_answers_are_prepared() {
    for read in READS {
        let tree = read.tree();
        for broke in [false, true] {
            let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), driver());
            let mut owner = owner_with_budget(&time, &draw, &cell, script.clone(), 300_000);
            tree.queue(&script, 0);
            let request = inputs(&time, &tree.root, Arc::new(Flag::default()));
            let (answer, check) = read.prepare(&mut owner, &request);
            assert_eq!(answer, Ok(()), "{read:?}");
            assert_eq!(owner.suspect_count(), 0);
            let writes = script.writes().len();
            if broke {
                script.read(suspect());
            }
            assert_eq!(
                owner.check_read(check),
                if broke {
                    refused(PublishError::Stale)
                } else {
                    Ok(())
                },
                "{read:?}"
            );
            assert_eq!(owner.suspect_count(), u64::from(broke));
            assert_eq!(script.writes().len(), writes);
            tree.assert_sent(&script, 2 + tree.fs.len());
        }
    }
}

#[test]
fn held_absence_keeps_its_parent_grant_and_is_fenced() {
    let tree = Read::Absent.tree();
    for broke in [false, true] {
        let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), driver());
        let mut owner = owner_with_budget(&time, &draw, &cell, script.clone(), 300_000);
        tree.queue(&script, 0);
        let request = inputs(&time, &tree.root, Arc::new(Flag::default()));
        let (answer, check) = owner
            .prepare_lookup_by_id(&request, fid(ROOT), b"missing")
            .unwrap()
            .into_unchecked_parts();
        assert_eq!(located(answer.unwrap()), None);
        if broke {
            script.read(suspect());
        }
        assert_eq!(
            owner.check_read(check),
            if broke {
                refused(PublishError::Stale)
            } else {
                Ok(())
            }
        );
        tree.assert_sent(&script, 4);
    }
}

#[test]
fn held_object_refusals_check_breaks_after_preparation() {
    let mut wrong_directory = Tree::new();
    wrong_directory.status(ROOT, 1, 40, [9, 9]);
    let mut wrong_file = Tree::new();
    wrong_file.status(ROOT_FILE, 2, 2048, [9, 9]);
    let mut link = Tree::root();
    link.status(ROOT_FILE, 3, 12, [9, 9]);
    let mut denied_status = Tree::new();
    denied_status.status(ROOT, 2, 2048, [1, 1]);
    let mut denied_data = Tree::root();
    patch(&mut denied_data.fs[1].reply, STATUS_START + 28, 1);
    patch(&mut denied_data.fs[1].reply, STATUS_START + 32, 1);
    let mut undecided = Tree::root();
    patch(&mut undecided.fs[1].reply, STATUS_START + 32, 1);
    let mut big_directory = Tree::new();
    big_directory.status(ROOT, 2, 4_194_304, [9, 9]);
    for (read, tree, error) in [
        (
            Read::Directory,
            wrong_directory,
            ListingError::DirectoryExpected,
        ),
        (Read::Range, wrong_file, ListingError::FileExpected),
        (Read::Child, link, ListingError::LinkOrMount),
        (
            Read::Directory,
            denied_status,
            ListingError::Denied(Procedure::FetchStatus),
        ),
        (
            Read::Directory,
            denied_data,
            ListingError::Denied(Procedure::FetchData64),
        ),
        (Read::Absent, undecided, ListingError::Undecided),
        (
            Read::Range,
            ranged(2_147_221_505, &[]),
            ListingError::Plan(Error {
                procedure: Procedure::FetchData64,
                kind: ErrorKind::RangeNotSupported,
                field: "object length",
            }),
        ),
        (
            Read::Directory,
            big_directory,
            ListingError::Plan(Error {
                procedure: Procedure::FetchData64,
                kind: ErrorKind::BadLength,
                field: "object length",
            }),
        ),
    ] {
        for broke in [false, true] {
            let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), driver());
            let mut owner = owner_with_budget(&time, &draw, &cell, script.clone(), 300_000);
            tree.queue(&script, 0);
            let request = inputs(&time, &tree.root, Arc::new(Flag::default()));
            let (answer, check) = read.prepare(&mut owner, &request);
            assert_eq!(
                answer,
                Err(LocatedError {
                    error,
                    evidence: EVIDENCE
                })
            );
            if broke {
                script.read(suspect());
            }
            assert_eq!(
                owner.check_read(check),
                if broke {
                    refused(PublishError::Stale)
                } else {
                    Ok(())
                },
                "{read:?}, {error:?}, {broke}"
            );
            tree.assert_sent(&script, 2 + tree.fs.len());
        }
    }
}

#[test]
fn held_check_samples_again_after_drain() {
    for read in [Read::Status, Read::Range] {
        let tree = read.tree();
        for (sample, cause) in [
            (None, NotSentCause::ClockFailed),
            (Some(Duration::from_secs(120)), NotSentCause::Deadline),
        ] {
            let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), driver());
            let mut owner = owner_with_budget(&time, &draw, &cell, script.clone(), 300_000);
            tree.queue(&script, 0);
            let request = inputs(&time, &tree.root, Arc::new(Flag::default()));
            let (answer, check) = read.prepare(&mut owner, &request);
            assert_eq!(answer, Ok(()));
            // Start and end of an empty drain see good time. Submission samples again.
            time.samples([Some(Duration::ZERO), Some(Duration::ZERO), sample]);
            assert_eq!(
                owner.check_read(check),
                refused(PublishError::Refused(cause))
            );
            tree.assert_sent(&script, 2 + tree.fs.len());
        }
    }
}

#[test]
fn held_check_does_not_cross_owners_or_requests() {
    let tree = Read::Status.tree();
    let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), driver());
    let mut first = owner_with_budget(&time, &draw, &cell, script.clone(), 300_000);
    let (other_draw, other_script) = (Draw::new(), driver());
    let mut second = owner_with_budget(&time, &other_draw, &cell, other_script.clone(), 300_000);
    tree.queue(&script, 0);
    tree.queue(&other_script, 0);
    let request = inputs(&time, &tree.root, Arc::new(Flag::default()));
    let (_, check) = Read::Status.prepare(&mut first, &request);
    let (_, second_check) = Read::Status.prepare(&mut second, &request);
    assert_eq!(second.check_read(check), refused(PublishError::Stale));
    assert_eq!(second.check_read(second_check), Ok(()));

    script.would_block();
    tree.queue_location(&script, 0, 2);
    tree.queue_fs(&script, 0, 2, 0);
    let (_, check) = Read::Status.prepare(&mut first, &request);
    script.would_block();
    tree.queue_location(&script, 0, 4);
    tree.queue_fs(&script, 0, 3, 0);
    let (_, later) = Read::Status.prepare(&mut first, &request);
    assert_eq!(first.check_read(check), refused(PublishError::Stale));
    assert_eq!(first.check_read(later), Ok(()));
}

#[test]
fn held_check_refuses_after_a_request_that_failed_validation() {
    type InvalidRead = fn(&mut Owner<'_, Script>, &ListingRequest<'_>) -> LocatedError;
    const INVALID_ID: FileId = FileId {
        volume: VolumeId(0),
        vnode: Vnode(1),
        uniquifier: Uniquifier(1),
    };
    let invalid_fid = ListingError::Protocol(Error {
        procedure: Procedure::FetchStatus,
        kind: ErrorKind::RequestInvalid,
        field: "fid.volume",
    });
    let cases: [(&str, InvalidRead, ListingError); 7] = [
        (
            "status",
            |owner, req| owner.prepare_status_by_id(req, INVALID_ID).unwrap_err(),
            invalid_fid,
        ),
        (
            "list",
            |owner, req| owner.prepare_list_by_id(req, INVALID_ID).unwrap_err(),
            invalid_fid,
        ),
        (
            "lookup",
            |owner, req| owner.prepare_lookup_by_id(req, fid(ROOT), b"").unwrap_err(),
            ListingError::EmptyComponent,
        ),
        (
            "range",
            |owner, req| {
                owner
                    .prepare_read_range_by_id(req, fid(ROOT), 0, 1_048_577)
                    .unwrap_err()
            },
            ListingError::Plan(Error {
                procedure: Procedure::FetchData64,
                kind: ErrorKind::RangeNotSupported,
                field: "range length",
            }),
        ),
        (
            "read file",
            |owner, req| owner.read_file(req, &[b""], 40).unwrap_err().into(),
            ListingError::EmptyComponent,
        ),
        (
            "list directory",
            |owner, req| owner.list_directory(req, &[b""]).unwrap_err().into(),
            ListingError::EmptyComponent,
        ),
        (
            "list root",
            |owner, req| {
                let invalid = ListingRequest {
                    volume: b"",
                    cancel: req.cancel.clone(),
                    ..*req
                };
                owner.list_root(&invalid).unwrap_err().into()
            },
            ListingError::Protocol(Error {
                procedure: Procedure::GetEntryByName,
                kind: ErrorKind::NameInvalid,
                field: "name",
            }),
        ),
    ];
    let tree = Read::Status.tree();
    for (label, read, error) in cases {
        run(&tree, 3, |owner, request| {
            let (_, check) = Read::Status.prepare(owner, request);
            assert_eq!(
                read(owner, request),
                LocatedError {
                    error,
                    evidence: None
                },
                "{label}"
            );
            assert_eq!(
                owner.check_read(check),
                refused(PublishError::Stale),
                "{label}"
            );
        });
    }
}

#[test]
fn held_check_refuses_after_another_owner_operation() {
    type Action = fn(&mut Owner<'_, Script>, &ListingRequest<'_>, &Time);
    let cases: [(&str, Action); 7] = [
        ("begin", |owner, request, _| {
            assert_eq!(
                owner.begin(call(ConnId(u64::MAX), request.deadline, None)),
                Err(RpcError::NotSent(NotSentCause::Closed)),
            );
        }),
        ("fetch", |owner, request, _| {
            assert!(matches!(
                owner.fetch(call(ConnId(u64::MAX), request.deadline, None)),
                Err(CallError::Rpc(RpcError::NotSent(NotSentCause::Closed))),
            ));
        }),
        ("take", |owner, _, _| assert!(owner.take().is_none())),
        ("turn", |owner, _, _| assert!(owner.turn())),
        ("open", |owner, _, _| {
            open(owner, Server::File);
        }),
        ("claim error", |owner, request, _| {
            assert_eq!(owner.claim_deadline(request.deadline), Ok(()));
        }),
        ("claim expired error", |owner, request, time| {
            time.advance(Duration::from_secs(120));
            assert_eq!(
                owner.claim_deadline(request.deadline),
                Err(PublishError::Refused(NotSentCause::Deadline)),
            );
        }),
    ];
    let tree = Read::Status.tree();
    for (label, action) in cases {
        let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), driver());
        let mut owner = owner_with_budget(&time, &draw, &cell, script.clone(), 300_000);
        tree.queue(&script, 0);
        let request = inputs(&time, &tree.root, Arc::new(Flag::default()));
        let (_, check) = Read::Status.prepare(&mut owner, &request);
        action(&mut owner, &request, &time);
        assert_eq!(
            owner.check_read(check),
            refused(PublishError::Stale),
            "{label}"
        );
        tree.assert_sent(&script, 3);
    }
}

#[test]
fn configuring_endpoints_invalidates_a_held_check() {
    let tree = Read::Status.tree();
    let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), driver());
    let mut owner = owner_with_budget(&time, &draw, &cell, script.clone(), 300_000);
    tree.queue(&script, 0);
    let request = inputs(&time, &tree.root, Arc::new(Flag::default()));
    let (_, check) = Read::Status.prepare(&mut owner, &request);
    let mut owner = owner.with_allowed_endpoints(&[]);
    assert_eq!(owner.check_read(check), refused(PublishError::Stale));
    tree.assert_sent(&script, 3);
}

#[test]
fn replacement_error_claim_uses_only_the_original_deadline() {
    type TimeChange = fn(&Time);
    let cases: [(&str, TimeChange, NotSentCause); 3] = [
        (
            "failed sample",
            |time| time.samples([None]),
            NotSentCause::ClockFailed,
        ),
        (
            "doubt before expiry",
            |time| {
                time.advance(Duration::from_millis(2));
                time.regress(Duration::from_millis(1));
            },
            NotSentCause::ClockFailed,
        ),
        (
            "expiry",
            |time| time.advance(Duration::from_secs(120)),
            NotSentCause::Deadline,
        ),
    ];
    let tree = Read::Status.tree();
    for (label, change, cause) in cases {
        let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), driver());
        let mut owner = owner_with_budget(&time, &draw, &cell, script.clone(), 300_000);
        tree.queue(&script, 0);
        let request = inputs(&time, &tree.root, Arc::new(Flag::default()));
        let (_, check) = Read::Status.prepare(&mut owner, &request);
        drop(check);
        script.read(suspect());
        assert_eq!(owner.claim_deadline(request.deadline), Ok(()));
        change(&time);
        assert_eq!(
            owner.claim_deadline(request.deadline),
            Err(PublishError::Refused(cause)),
            "{label}"
        );
        assert_eq!(owner.suspect_count(), 0, "{label}");
        assert_eq!(script.unread(), 1, "{label}");
        tree.assert_sent(&script, 3);
    }
}

#[test]
fn held_break_refusal_keeps_connections_for_the_next_request() {
    let tree = Read::Status.tree();
    let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), driver());
    let mut owner = owner_with_budget(&time, &draw, &cell, script.clone(), 300_000);
    tree.queue(&script, 0);
    let request = inputs(&time, &tree.root, Arc::new(Flag::default()));
    let (_, check) = Read::Status.prepare(&mut owner, &request);
    script.read(suspect());
    assert_eq!(owner.check_read(check), refused(PublishError::Stale));

    script.would_block();
    tree.queue_location(&script, 0, 2);
    tree.queue_fs(&script, 0, 2, 0);
    assert_eq!(
        located(owner.status_by_id(&request, fid(ROOT_FILE)).unwrap())
            .1
            .extent(),
        Some((40, READ_VERSION))
    );
    assert_eq!(draw.calls(), 2);
}

#[test]
fn held_check_reports_withdrawn_policy_before_cancel_or_deadline() {
    let tree = Read::Status.tree();
    for (expired, cancelled, finish) in [
        (false, false, false),
        (true, false, true),
        (true, true, false),
    ] {
        let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), driver());
        let mut owner = owner_with_budget(&time, &draw, &cell, script.clone(), 300_000);
        tree.queue(&script, 0);
        let cancel = Arc::new(Flag::default());
        let request = inputs(&time, &tree.root, Arc::clone(&cancel));
        let (_, check) = Read::Status.prepare(&mut owner, &request);
        owner.close(Close::Policy(None));
        if finish {
            owner.finish_close();
        }
        if expired {
            time.advance(Duration::from_secs(120));
        }
        if cancelled {
            cancel.fire();
        }
        script.read(suspect());
        assert_eq!(
            owner.check_read(check),
            refused(PublishError::Refused(NotSentCause::Closed)),
            "expired={expired}, cancelled={cancelled}"
        );
        assert_eq!(script.unread(), 1);
        tree.assert_sent(&script, 3);
    }
}

#[test]
fn failures_without_object_answers_return_only_location_evidence() {
    let tree = Tree::new();
    let different = FileId {
        volume: VolumeId(VOLUME + 1),
        ..fid(ROOT)
    };
    run(&tree, 1, |owner, request| {
        assert_eq!(
            owner.prepare_status_by_id(request, different).unwrap_err(),
            LocatedError {
                error: ListingError::VolumeMismatch,
                evidence: EVIDENCE
            },
        );
    });

    let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), driver());
    let mut owner = owner_with_budget(&time, &draw, &cell, script.clone(), 300_000);
    let mut request = inputs(&time, &tree.root, Arc::new(Flag::default()));
    time.advance(Duration::from_secs(120));
    assert_eq!(
        owner.prepare_status_by_id(&request, fid(ROOT)).unwrap_err(),
        LocatedError {
            error: ListingError::NotSent(Procedure::GetEntryByName, NotSentCause::Deadline),
            evidence: None,
        },
    );
    tree.assert_sent(&script, 0);

    request.deadline = time.deadline();
    tree.queue_location(&script, 0, 0);
    let (peer, service, connection) = endpoint(2);
    script.read_at(
        peer,
        crate::script::LOCAL,
        false,
        packet(
            [42, connection, 1, 0, 1],
            4,
            0,
            service,
            &2_u32.to_be_bytes(),
        ),
    );
    let failure = owner.prepare_status_by_id(&request, fid(ROOT)).unwrap_err();
    assert_eq!(failure.evidence, EVIDENCE);
    assert_eq!(
        failure.error,
        ListingError::Aborted(Aborted::matched(Procedure::FetchStatus, 2))
    );

    let mut offline = Tree::new();
    offline.root.replies[1][56..60].fill(0);
    run(&offline, 2, |owner, request| {
        assert_eq!(
            owner.prepare_status_by_id(request, fid(ROOT)).unwrap_err(),
            LocatedError {
                error: ListingError::Address(Error {
                    procedure: Procedure::GetAddrs,
                    kind: ErrorKind::Offline,
                    field: "unusable site address",
                }),
                evidence: EVIDENCE
            },
        );
    });
}

#[test]
fn held_drain_checks_time_before_the_receive_cap() {
    let tree = Read::Status.tree();
    for (receives, expires, expected) in [
        (1_023, false, Ok(())),
        (1_024, false, refused(PublishError::Stale)),
        (
            1_024,
            true,
            refused(PublishError::Refused(NotSentCause::Deadline)),
        ),
    ] {
        let (time, draw, cell, script) = (Rc::new(Time::new()), Draw::new(), cell(), driver());
        let mut owner = owner_with_budget(&time, &draw, &cell, script.clone(), 300_000);
        tree.queue(&script, 0);
        let request = inputs(&time, &tree.root, Arc::new(Flag::default()));
        let (_, check) = Read::Status.prepare(&mut owner, &request);
        for _ in 1..receives {
            script.receive_error(std::io::ErrorKind::Interrupted);
        }
        if expires {
            let time = time.clone();
            script.after_queued_reads(move || time.advance(Duration::from_secs(120)));
        }
        script.receive_error(std::io::ErrorKind::Interrupted);
        if receives == 1_024 {
            script.read(suspect());
        }
        assert_eq!(owner.check_read(check), expected);
        assert_eq!(script.unread(), usize::from(receives == 1_024));
        assert_eq!(owner.suspect_count(), 0);
        tree.assert_sent(&script, 3);
    }
}
