// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Authority carried by answers prepared over scripted reads.

use super::*;
use crate as client;
use ironafs_budget::Account;
use ironafs_time::Clock;

#[path = "../../../../tests/it/vl_fs.rs"]
pub(crate) mod fixture;
#[path = "../../../../tests/it/script.rs"]
#[expect(
    dead_code,
    reason = "rule 15: the shared transport also scripts low-level integration cases"
)]
pub(crate) mod script;

use fixture::{Frames, STATUS_START, VOLUME, driver, endpoint, inputs, patch, queue_body};
use script::{Draw, Script, Time, cell, owner_with_budget};

pub(crate) struct TrialFixture {
    pub(crate) time: Arc<Time>,
    draw: Draw,
    cell: ironafs_config::CellName,
    pub(crate) io: Script,
    pub(crate) account: Account,
    pub(crate) frames: Frames,
}

impl TrialFixture {
    pub(crate) fn new() -> Self {
        Self::with_room(fixture::crossing::ROOM)
    }

    pub(crate) fn with_room(room: usize) -> Self {
        Self {
            time: Arc::new(Time::new()),
            draw: Draw::new(),
            cell: cell(),
            io: fixture::driver(),
            account: Account::new(room),
            frames: Frames::new(0),
        }
    }

    pub(crate) fn owner(&self) -> Owner<'_, Script> {
        owner_with_budget(&self.time, &self.draw, &self.cell, self.io.clone(), 300_000)
    }

    pub(crate) fn trial_owner(&self) -> Owner<'_, Script> {
        fixture::crossing::trial_owner(
            self.owner(),
            &self.time,
            &self.account,
            &crate::owner::tests::Stop,
        )
    }
}

pub(crate) fn crossing_entries(frames: &Frames) -> [Vec<u8>; 2] {
    let mut binding = frames.replies[0].clone();
    patch(&mut binding, 996, VOLUME + 1);
    [binding, fixture::crossing::second_entry(frames, VOLUME + 2)]
}

pub(crate) fn queue_start(io: &Script, frames: &Frames, count: usize, root_status: &[u8]) {
    for (call, entry) in [1, 3].into_iter().zip(crossing_entries(frames)).take(count) {
        queue_location(io, frames, &entry, call);
    }
    for call in [1, 2].into_iter().take(count) {
        queue_body(io, call, endpoint(2), root_status);
    }
}

pub(crate) fn queue_plain_location(fixture: &TrialFixture, call: u32) {
    fixture.io.would_block();
    let [entry, _] = crossing_entries(&fixture.frames);
    queue_location(&fixture.io, &fixture.frames, &entry, call);
}

pub(crate) fn queue_location(io: &Script, frames: &Frames, entry: &[u8], call: u32) {
    queue_body(io, call, endpoint(0), entry);
    queue_body(io, call + 1, endpoint(0), &frames.replies[1]);
}

pub(super) fn fixture_route_limit(time: &Time) -> crate::SendLimit<'static> {
    use crate::owner::{
        ipv4_peer,
        tests::Stop,
        transport::tests::send_limit::{END, MARK},
    };

    crate::SendLimit::new(
        ipv4_peer(endpoint(0).0).unwrap(),
        ipv4_peer(endpoint(2).0).unwrap(),
        MARK,
        END,
        time.sample().unwrap(),
        &Stop,
    )
    .unwrap()
}

#[test]
fn deferred_kind_failure_keeps_snapshot_evidence_for_a_settled_page_claim() {
    use crate::owner::kinds::KindFailure;

    with_prepared_directory_time(DirectoryRead::List, |time, owner, check| {
        owner.send_limit = Some(fixture_route_limit(time));
        owner
            .set_route_identity(1, 1, ironafs_vfs::BindingId(5))
            .unwrap();
        let connection = check.tickets.last().unwrap().connection();
        let link = *owner.links.get(&connection).unwrap();
        owner.defer_kind_failure(link, KindFailure::Silence, Some(time.sample().unwrap()));
        let snapshot = owner.live_route().unwrap();
        assert!(snapshot.location.is_some());
        assert_eq!(
            snapshot.file.unwrap().link.identity.connection,
            connection.0
        );
        assert_eq!(owner.check_read(check), Ok(()));
        owner.settle_crossing();
        assert!(owner.live_route().unwrap().file.is_none());
    });
}

#[test]
fn last_identity_opens_and_the_next_open_reports_exhaustion() {
    use crate::Close;
    use ironafs_rx::machine::IDENTITIES;

    // One live link may fit while the next reservation is refused.
    for link_limit in [IDENTITIES, 1] {
        let (time, draw, cell, socket) = (Time::new(), Draw::new(), cell(), driver());
        let mut owner = script::owner(&time, &draw, &cell, socket.clone());
        for _ in 1..IDENTITIES {
            let connection = script::open(&mut owner, Server::Location);
            owner.close(Close::Connection(connection));
        }
        owner.link_limit = link_limit;
        let frames = Frames::new(0);
        for (step, call) in [1, 2].into_iter().enumerate() {
            let (peer, service, _) = endpoint(step);
            frames.queue_from(&socket, step, call, (peer, service, 16_384));
        }
        assert_eq!(
            owner.list_root(&inputs(&time, &frames, Arc::new(Flag::default()))),
            Err(ListingError::IdentityExhausted(Procedure::FetchStatus)),
            "link limit {link_limit}"
        );
        assert_eq!(fixture::procedures_on_wire(&socket).len(), 2);
        let requests = fixture::requests_on_wire(&socket);
        for ((bytes, peer), call) in requests.iter().zip([1, 2]) {
            assert_eq!(*peer, endpoint(0).0);
            assert_eq!(u32::from_be_bytes(bytes[4..8].try_into().unwrap()), 16_384);
            assert_eq!(u32::from_be_bytes(bytes[8..12].try_into().unwrap()), call);
        }
        assert_eq!(draw.calls(), u32::try_from(IDENTITIES).unwrap());
        assert_eq!(owner.outgoing_counts().bound, 1);
    }
}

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
fn silent_exhaustion_at_claim(held: crate::mount::HeldReply, expired: bool) {
    use crate::{OwnerStop, mount::MountRunner};
    use ironafs_test_support::SeededRng;
    use ironafs_vfs::VfsError;

    for read in [DirectoryRead::Child, DirectoryRead::PathAbsent] {
        for cause in [
            OwnerStop::CountExhausted,
            OwnerStop::PeriodExhausted,
            OwnerStop::NetworkExhausted,
        ] {
            with_prepared_directory_time(read, |time, owner, check| {
                let deadline = check.tickets.last().unwrap().deadline;
                let random = SeededRng::new(42);
                let mut mount = MountRunner::test_held_read(owner, &random, deadline, check);
                let owner = mount.test_owner();
                match cause {
                    OwnerStop::CountExhausted => {
                        crate::owner::exhaust_suspect_count(owner);
                        assert!(!owner.advance_count());
                    }
                    OwnerStop::PeriodExhausted => {
                        owner.period = u64::MAX;
                        owner.enter_closing();
                        owner.finish_close();
                    }
                    OwnerStop::NetworkExhausted => {
                        owner.network = u64::MAX;
                        owner.network_changed();
                    }
                    other => panic!("unexpected cause {other:?}"),
                }
                if expired {
                    time.advance(Duration::from_secs(120));
                }
                // A second claim sample would see the request expire.
                let before = time.boot().unwrap();
                time.samples([
                    Some(Duration::from_millis(1)),
                    Some(Duration::from_secs(120)),
                ]);
                let expected = if expired {
                    VfsError::TimedOut
                } else {
                    VfsError::Stale
                };
                assert_eq!(
                    mount.check(held),
                    Err(expected),
                    "{read:?} {cause:?} {held:?} expired={expired}"
                );
                assert_eq!(
                    time.boot().unwrap(),
                    before.checked_add(Duration::from_millis(1)).unwrap()
                );
                assert_eq!(mount.stopped(), Some(OwnerStop::OwnerRefusal));
            });
        }
    }
}

#[test]
fn silent_exhaustion_at_read_claim_preserves_the_deadline() {
    use crate::mount::HeldReply;
    silent_exhaustion_at_claim(HeldReply::Answer, true);
    silent_exhaustion_at_claim(HeldReply::Answer, false);
}

#[test]
fn silent_exhaustion_at_replacement_claim_replaces_busy() {
    use crate::mount::HeldReply;
    silent_exhaustion_at_claim(HeldReply::Error, false);
    silent_exhaustion_at_claim(HeldReply::Error, true);
}

#[test]
fn silent_cancelled_legacy_answer_claims_the_original_deadline() {
    use crate::{HeldReply, MountRunner};
    use ironafs_test_support::SeededRng;
    use ironafs_vfs::VfsError;

    for (expired, expected) in [(false, VfsError::Interrupted), (true, VfsError::TimedOut)] {
        with_prepared_directory_time(DirectoryRead::Child, |time, owner, mut check| {
            let deadline = check.tickets.last().unwrap().deadline;
            check.cancel = Arc::new(Flag::set());
            let random = SeededRng::new(42);
            let mut mount = MountRunner::test_held_read(owner, &random, deadline, check);
            if expired {
                time.advance(Duration::from_secs(120));
            }
            assert_eq!(
                mount.check(HeldReply::Answer),
                Err(expected),
                "expired={expired}"
            );
            assert_eq!(mount.stopped(), None);
        });
    }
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

#[track_caller]
pub(in crate::owner) fn kind_retirement_fault(
    owner: &mut Owner<'_, Script>,
    connection: ironafs_rx::ConnId,
    cancel: &mut ironafs_time::WatchRef,
    fault: &str,
) -> Result<(), PublishError> {
    use crate::{Close, owner::Admission};

    let cause = match fault {
        "none" => return Ok(()),
        "cancel" => {
            let flag = Arc::new(Flag::default());
            flag.fire();
            *cancel = flag;
            NotSentCause::Cancelled
        }
        "policy" => {
            owner.close(Close::Policy(None));
            NotSentCause::Closed
        }
        "permit" => {
            owner.links.get_mut(&connection).unwrap().wire.permit += 1;
            NotSentCause::Closed
        }
        "admission" => {
            owner.admission = Admission::Closed;
            NotSentCause::Closed
        }
        "closed" => {
            owner.close(Close::Connection(connection));
            NotSentCause::Closed
        }
        "reset" => {
            owner.io.read(script::callback(2));
            return Err(PublishError::Stale);
        }
        _ => panic!("unexpected fault"),
    };
    Err(PublishError::Refused(cause))
}

#[test]
fn f78_deferred_kind_retirement_keeps_every_last_check() {
    use crate::owner::kinds::KindFailure;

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
            let link = owner
                .links
                .get(&check.tickets.last().unwrap().connection())
                .copied()
                .unwrap();
            let connection = link.wire.handle;
            owner.defer_kind_failure(link, KindFailure::Silence, Some(time.sample().unwrap()));
            assert!(owner.machine.is_open(connection));
            let writes = owner.io.writes();
            let expected = match fault {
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
                "veto" => {
                    owner.veto = true;
                    Some(PublishError::Refused(NotSentCause::Closed))
                }
                _ => kind_retirement_fault(owner, connection, &mut check.cancel, fault).err(),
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
            let link = owner
                .links
                .get(&check.tickets.last().unwrap().connection())
                .copied()
                .unwrap();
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

    for (during_call, unknown_kind, late_drain) in [
        (false, false, false),
        (false, true, false),
        (true, false, false),
        (false, false, true),
    ] {
        let frames = Frames::new(0);
        let (script, time, draw, cell) = (driver(), Time::new(), Draw::new(), cell());
        let mut owner = owner_with_budget(&time, &draw, &cell, script.clone(), 65_536);
        let random = SeededRng::new(48);
        let mut mount = start_scripted_mount(&mut owner, &frames, &random);

        script.would_block();
        frames.queue(&script, 0, 3);
        frames.queue(&script, 1, 4);
        if during_call || late_drain {
            crate::owner::exhaust_suspect_count(mount.test_owner());
        }
        if during_call {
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
        } else {
            if unknown_kind {
                assert_eq!(completion.outcome.unwrap_err(), VfsError::NotSupported);
            } else {
                assert!(matches!(
                    completion.outcome,
                    Ok(ironafs_vfs::Reply::Attributes(_))
                ));
            }
            if late_drain {
                script.read(suspect());
                // The deadline passes on the receive that exhausts the count.
                time.samples([Some(Duration::ZERO), Some(Duration::from_secs(20))]);
            } else {
                mount.test_owner().close(Close::Policy(None));
            }
        }
        let expected = if late_drain {
            VfsError::TimedOut
        } else {
            VfsError::Stale
        };
        assert_eq!(mount.check(HeldReply::Answer), Err(expected));
        mount.settle(SettledReply::NotAccepted);
        assert!(mount.end());
        assert_eq!(mount.arrive(RequestId(2)).unwrap_err(), VfsError::Stale);
        assert_eq!(requests_on_wire(&script).len(), 6);
    }
}

#[test]
fn legacy_lookup_stop_samples_deadline_after_transport_close() {
    use crate::{Close, HeldReply, MountRequest, OwnerStop};
    use core::time::Duration;
    use ironafs_test_support::SeededRng;
    use ironafs_vfs::{Attestation, BindingId, Envelope, Extensions, Name, RequestId, VfsError};

    for (during_close, expected) in [(1, VfsError::Stale), (2, VfsError::TimedOut)] {
        let frames = kind_page_frames();
        let (socket, time, draw, cell) = (driver(), Time::new(), Draw::new(), cell());
        let mut owner = owner_with_budget(&time, &draw, &cell, socket.clone(), 65_536)
            .with_idle_service(Arc::new(Flag::default()))
            .unwrap();
        let random = SeededRng::new(48);
        let mut mount = start_scripted_mount(&mut owner, &frames, &random);

        socket.would_block();
        for (step, call) in [(0, 3), (1, 4), (2, 2), (3, 3)] {
            frames.queue(&socket, step, call);
        }
        let ingress = mount.arrive(RequestId(1)).unwrap();
        let deadline = ingress
            .arrival
            .boot
            .checked_add(Duration::from_secs(20))
            .unwrap();
        let envelope = Envelope {
            binding: BindingId(5),
            ingress,
            extensions: Extensions::new(),
        };
        let caller = mount.attest(Attestation::FuseUid { uid: 1000 }).unwrap();
        let answer = mount.answer(
            &envelope,
            MountRequest::Lookup {
                caller: &caller,
                parent: mount.root(),
                name: Name::new(b"missing").unwrap(),
            },
        );
        assert_eq!(answer.outcome.unwrap_err(), VfsError::NotFound);

        let connection = mount.test_owner().file_connection.unwrap().0;
        mount.test_owner().close(Close::Connection(connection));
        assert_eq!(mount.stopped(), None);
        let now = time.sample().unwrap().boot;
        let remaining = deadline.checked_duration_since(now).unwrap();
        let before_close = Duration::from_nanos(2);
        time.advance(remaining.checked_sub(before_close).unwrap());
        assert_eq!(
            mount.check_idle(HeldReply::Answer),
            Err(OwnerStop::OwnerRefusal)
        );
        let stopped = mount.stop(OwnerStop::OwnerRefusal, |_| {
            let before = time.sample().unwrap().boot;
            assert_eq!(deadline.checked_duration_since(before), Some(before_close));
            time.advance(Duration::from_nanos(during_close));
        });
        assert_eq!(stopped.cause, Some(OwnerStop::OwnerRefusal));
        assert_eq!(
            stopped.error,
            Some(expected),
            "owed Legacy lookup verdict after transport close"
        );
    }
}

fn kind_page_frames() -> Frames {
    let mut frames = Frames::new(0);
    patch(&mut frames.replies[2], 16, 22);
    for offset in [28, 32] {
        patch(&mut frames.replies[2], offset, 8);
        patch(&mut frames.replies[3], STATUS_START + offset, 8);
    }
    frames
}

#[track_caller]
fn hold_scripted_kind_page(
    mount: &mut crate::MountRunner<'_, '_, Script>,
    frames: &Frames,
    script: &Script,
) -> ironafs_vfs::HandleCap {
    use crate::{HeldReply, MountRequest, SettledReply};
    use ironafs_vfs::{Attestation, BindingId, Envelope, Extensions, Reply, RequestId};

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
    assert_ne!(hold_listing(mount, &handle, RequestId(2)).entries(), []);
    handle
}

#[track_caller]
fn hold_listing(
    mount: &mut crate::MountRunner<'_, '_, Script>,
    handle: &ironafs_vfs::HandleCap,
    request: ironafs_vfs::RequestId,
) -> ironafs_vfs::Listing {
    use crate::MountRequest;
    use ironafs_vfs::{BindingId, Cookie, Envelope, Extensions, ListingBudget, Reply};

    let env = Envelope {
        binding: BindingId(5),
        ingress: mount.arrive(request).unwrap(),
        extensions: Extensions::new(),
    };
    let Reply::Listing(page) = mount
        .answer(
            &env,
            MountRequest::ReadDirectory {
                handle,
                node: mount.root(),
                cookie: Cookie::START,
                budget: ListingBudget::new(4096).unwrap(),
            },
        )
        .outcome
        .unwrap()
    else {
        panic!("expected a listing");
    };
    page
}

#[track_caller]
fn settle_stale_kind_page(mount: &mut crate::MountRunner<'_, '_, Script>) {
    use crate::{HeldReply, SettledReply};
    use ironafs_vfs::VfsError;

    assert_eq!(mount.directory_kinds(1), Err(VfsError::Stale));
    assert_eq!(mount.check(HeldReply::Error), Ok(()));
    mount.settle(SettledReply::NotAccepted);
}

#[track_caller]
fn with_held_kind_page<T>(
    verify: impl FnOnce(
        &mut crate::MountRunner<'_, '_, Script>,
        &ironafs_vfs::HandleCap,
        &Frames,
        &Script,
        &Time,
    ) -> T,
    after_drop: impl FnOnce(&Owner<'_, Script>, T),
) {
    let frames = kind_page_frames();
    let (script, time, draw, cell) = (driver(), Time::new(), Draw::new(), cell());
    let mut owner = owner_with_budget(&time, &draw, &cell, script.clone(), 65_536);
    let random = ironafs_test_support::SeededRng::new(48);
    let mut mount = start_scripted_mount(&mut owner, &frames, &random);
    let handle = hold_scripted_kind_page(&mut mount, &frames, &script);
    let result = verify(&mut mount, &handle, &frames, &script, &time);
    drop(mount);
    after_drop(&owner, result);
}

#[test]
fn dropping_plain_mount_retires_a_deferred_kind_link() {
    with_held_kind_page(
        |mount, _, _, script, _| {
            script.would_block();
            queue_body(script, 5, endpoint(2), &[0; 4]);
            assert_eq!(mount.directory_kinds(1), Ok(vec![None]));
            let owner_in_mount = mount.test_owner();
            let connection = owner_in_mount.file_connection.unwrap().0;
            assert!(!owner_in_mount.has_trial());
            assert!(owner_in_mount.machine.is_open(connection));
            assert_eq!(owner_in_mount.deferred_file_retirement, Some(connection));

            connection
        },
        |owner, connection| {
            assert!(!owner.machine.is_open(connection));
            assert_eq!(owner.deferred_file_retirement, None);
        },
    );
}

#[test]
fn kind_refusal_keeps_lasting_closure_when_the_driver_holds_an_error() {
    use crate::{Close, HeldReply, SettledReply};
    use ironafs_vfs::{RequestId, VfsError};

    #[derive(Debug)]
    enum Refusal {
        Shutdown,
        Veto,
        Policy,
        ServiceLost,
    }
    for refusal in [
        Refusal::Shutdown,
        Refusal::Veto,
        Refusal::Policy,
        Refusal::ServiceLost,
    ] {
        with_held_kind_page(
            |mount, _, _, _, _| {
                let owner = mount.test_owner();
                match refusal {
                    Refusal::Shutdown => owner.close(Close::Shutdown),
                    Refusal::Veto => owner.veto = true,
                    Refusal::Policy => owner.close(Close::Policy(None)),
                    Refusal::ServiceLost => owner.close(Close::ServiceLost),
                }
                assert_eq!(mount.directory_kinds(1), Err(VfsError::Stale));
                assert_eq!(mount.check(HeldReply::Error), Err(VfsError::Stale));
                mount.settle(SettledReply::NotAccepted);
                assert!(mount.end(), "{refusal:?}");
                assert_eq!(
                    mount.arrive(RequestId(3)).unwrap_err(),
                    VfsError::Stale,
                    "{refusal:?}"
                );
            },
            |_, ()| (),
        );
    }
}

#[test]
fn kind_page_reopens_after_explicit_connection_close() {
    kind_page_reopens_after_connection_close(|owner, id, _| {
        owner.close(crate::Close::Connection(id));
    });
}

#[test]
fn kind_page_reopens_after_explicit_close_without_kind_window() {
    kind_page_reopens_after_connection_close(|owner, id, time| {
        // Leave 1.25 s until the driver's deadline, so the 1 s reserve
        // leaves less than the 500 ms needed for an optional call.
        time.advance(core::time::Duration::from_millis(18_750));
        owner.close(crate::Close::Connection(id));
    });
}

#[test]
fn kind_page_reopens_after_transport_connection_close() {
    // Start sees an already-retired transport handle, as on call-number exhaustion.
    kind_page_reopens_after_connection_close(|owner, id, _| {
        let now = owner.sample().unwrap();
        owner.step(ironafs_rx::machine::Input::Close(id), Some(now));
    });
}

#[track_caller]
fn kind_page_reopens_after_connection_close(
    close: impl FnOnce(&mut Owner<'_, Script>, ironafs_rx::ConnId, &Time),
) {
    use crate::{HeldReply, SettledReply};
    use ironafs_vfs::RequestId;

    with_held_kind_page(
        |mount, handle, frames, script, time| {
            let owner = mount.test_owner();
            let id = owner.file_connection.unwrap().0;
            close(owner, id, time);
            settle_stale_kind_page(mount);
            assert!(
                !mount.end(),
                "one closed connection must leave the mount serving"
            );

            script.would_block();
            frames.queue(script, 0, 7);
            frames.queue(script, 1, 8);
            let (peer, service, wire) = endpoint(2);
            let fresh = (peer, service, wire + 4);
            queue_body(script, 1, fresh, &frames.replies[2]);
            queue_body(script, 2, fresh, &frames.replies[3]);
            let page = hold_listing(mount, handle, RequestId(3));
            assert_ne!(page.entries(), []);
            assert_ne!(mount.test_owner().file_connection.unwrap().0, id);
            assert_eq!(mount.check(HeldReply::Answer), Ok(()));
            mount.settle(SettledReply::Accepted {
                entries: page.entries().len(),
            });
            assert!(!mount.end());
        },
        |_, ()| (),
    );
}

#[test]
fn kind_page_rejects_one_link_permit_loss_without_stopping_the_mount() {
    with_held_kind_page(
        |mount, _, _, _, _| {
            let owner = mount.test_owner();
            let (id, _) = owner.file_connection.unwrap();
            owner.links.get_mut(&id).unwrap().wire.permit += 1;
            settle_stale_kind_page(mount);
            assert!(
                !mount.end(),
                "one link's permit must leave the mount serving"
            );
        },
        |_, ()| (),
    );
}
