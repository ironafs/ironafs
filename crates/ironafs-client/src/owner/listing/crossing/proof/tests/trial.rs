// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

use super::*;
use crate::{OwnerStop, Policy};
use fixture::crossing::{FRESH, NAMES, ROOM};
use ironafs_budget::Account;
use ironafs_time::{BootInstant, Clock};
use std::time::Duration;

const STATUS: CrossingOperation = CrossingOperation::Status;

fn service(
    test: impl for<'a> FnOnce(
        &mut Owner<'a, Script>,
        &Time,
        &Frames,
        &Account,
        &'a ironafs_config::CellName,
    ),
) {
    let (time, draw, name, io) = (Time::new(), Draw::new(), cell(), fixture::driver());
    let account = Account::new(ROOM);
    let other = ironafs_config::CellName::new(b"other.example").unwrap();
    let service = owner_with_budget(&time, &draw, &name, io.clone(), 300_000);
    let mut owner =
        fixture::crossing::trial_owner(service, &time, &account, &crate::owner::tests::Stop);
    let frames = Frames::new(0);
    let cfg = MountConfig {
        volume: frames.name,
        location: fixture::VL,
        location_loopback_only: false,
        file_addresses: &[fixture::FILE],
        binding: MOUNT_BINDING,
        context: ContextId(1),
        generation: CredentialGeneration(1),
        permitted_uid: 1000,
    };
    let many = MountConfig {
        file_addresses: &[fixture::FILE, Ipv4Addr::LOCALHOST],
        ..cfg
    };
    assert_eq!(
        owner.bind_routes(&many, NAMES, (17, 11)),
        Err(VfsError::OutOfRange)
    );
    owner.bind_routes(&cfg, NAMES, (17, 11)).unwrap();
    for (call, entry) in [1, 3].into_iter().zip(crossing_entries(&frames)) {
        queue_location(&io, &frames, &entry, call);
    }
    for call in [1, 2] {
        queue_body(&io, call, endpoint(2), &frames.replies[2]);
    }
    owner
        .start_crossing(&inputs(&time, &frames, Arc::new(Flag::default())), SECOND)
        .unwrap();
    owner.install_routes().unwrap();
    test(&mut owner, &time, &frames, &account, &other);
}

fn status(
    owner: &mut Owner<'_, Script>,
    time: &Time,
    frames: &Frames,
    call: u32,
    foreign: bool,
) -> (CrossingCheck, Result<(), ListingError>) {
    let root = volume_root(VolumeId(VOLUME));
    owner.io.would_block();
    if call == 3 {
        queue_body(&owner.io, 5, endpoint(0), &crossing_entries(frames)[0]);
        let mut address = frames.replies[1].clone();
        if foreign {
            address[56..60].copy_from_slice(&[192, 0, 2, 18]);
        }
        queue_body(&owner.io, 6, endpoint(0), &address);
    }
    if !foreign {
        queue_body(&owner.io, call, endpoint(2), &frames.replies[2]);
    }
    let outcome = owner.prepare_crossing(
        &inputs(time, frames, Arc::new(Flag::default())),
        CrossingInput {
            second: SECOND,
            binding_root: root,
            file: root,
            operation: STATUS,
            replay: vec![],
            opening: false,
            handle: None,
        },
        |owner, read| read.mount_status(owner, root, STATUS).map(|_| ()),
    );
    assert_eq!(outcome.answer.is_err(), foreign);
    (outcome.check.unwrap(), outcome.answer)
}

#[test]
fn location_fence_before_address_after_admit_and_on_refused_address() {
    for (foreign, bypass, startup) in [
        (false, false, true),
        (false, false, false),
        (true, false, false),
        (false, true, false),
        (true, true, false),
    ] {
        service(|owner, time, frames, account, _| {
            if startup {
                owner.trial.as_mut().unwrap().store = None;
            }
            let _pressure = bypass.then(|| account.reserve(ROOM - account.reserved()).unwrap());
            let (check, answer) = status(owner, time, frames, 3, foreign);
            let now = time.sample().unwrap();
            for ticket in &check.tickets[..2] {
                let mut stamp = now;
                stamp.doubt.awake += 1;
                assert_eq!(
                    owner.check_fresh(ticket, Some(stamp)),
                    Err(PublishError::Stale)
                );
                for boot in [false, true] {
                    let mut later = now;
                    if boot {
                        later.boot = later.boot.checked_add(Duration::from_nanos(1)).unwrap();
                    } else {
                        later.awake = later.awake.checked_add(Duration::from_nanos(1)).unwrap();
                    }
                    let mut future = ticket.clone();
                    future.record_first_send(later, owner.network);
                    assert_eq!(
                        owner.check_fresh(&future, Some(now)),
                        Err(PublishError::Stale)
                    );
                }
            }
            owner.network_changed();
            assert_eq!(
                owner.fresh_before_decode(&check.tickets[0]),
                Err(PublishError::Stale)
            );
            assert_eq!(
                owner.crossing_at(&check.tickets[..2], check.cancel.as_ref(), Some(now)),
                Err(PublishError::Stale)
            );
            for n in [1, 2] {
                assert_eq!(
                    owner.check_earlier(&check.tickets[..n], now, false),
                    Err(crate::CallError::Stale)
                );
            }
            assert_eq!(
                claim_status(owner, check, volume_root(VolumeId(VOLUME)), STATUS, answer),
                Err(PublishError::Stale)
            );
        });
    }
}

#[test]
fn bound_reload_stops_even_while_anonymous_is_allowed() {
    for field in 0..3 {
        service(|owner, time, frames, account, other| {
            let base = account.reserved();
            let _ = status(owner, time, frames, 3, false);
            let mut changed = owner.permit().unwrap();
            match field {
                0 => changed.configuration[0] ^= 1,
                1 => changed.credential.1 += 1,
                _ => changed.cell = other,
            }
            owner.close(Close::Policy(Some(Policy::new(
                changed, None, None, false, false,
            ))));
            assert_eq!(owner.stopped(), Some(OwnerStop::OwnerRefusal));
            assert!(matches!(
                owner.admission,
                crate::owner::Admission::Closing(_)
            ));
            owner.finish_routes();
            assert_eq!(account.reserved(), base);
        });
    }
}

#[test]
fn proof_consumes_only_its_own_choices_and_first_sends() {
    for change in 0..4 {
        service(|owner, time, frames, _, _| {
            let (mut check, mut answer) = status(owner, time, frames, 3, false);
            if change == 0 {
                let mut altered = time.sample().unwrap();
                altered.awake = altered.awake.checked_add(Duration::from_nanos(1)).unwrap();
                check.ledger.observations[0]
                    .ticket
                    .record_first_send(altered, owner.network);
            } else {
                drop(check);
                owner.finish_routes();
                (check, answer) = status(owner, time, frames, 4, false);
                assert_eq!(check.tickets.len(), 1);
                match change {
                    1 => check.ledger.routes[0].cursor = 1,
                    2 => check.ledger.routes[0].context.slot = VolumeSlot::Second,
                    _ => check.ledger.routes[0].context.opening = true,
                }
                let root = check.binding_root;
                let claim = CrossingClaim {
                    decision: CrossingDecision {
                        file: root,
                        operation: STATUS,
                        outcome: Ok(()),
                        component: None,
                    },
                    opening: false,
                    handle: None,
                };
                assert_eq!(
                    check.ledger.verify(
                        &check.tickets,
                        &[],
                        check.ledger.names,
                        (endpoint(2).0, true),
                        root,
                        &claim
                    ),
                    Err(PublishError::Stale)
                );
            }
            assert_eq!(
                claim_status(owner, check, volume_root(VolumeId(VOLUME)), STATUS, answer),
                Err(PublishError::Stale)
            );
        });
    }
}

#[test]
fn period_loss_and_unlink_invalidate_a_borrow() {
    for close in [false, true] {
        service(|owner, time, frames, account, _| {
            let base = account.reserved();
            drop(status(owner, time, frames, 3, false));
            owner.finish_routes();
            let (check, _) = status(owner, time, frames, 4, false);
            if close {
                owner.close(Close::Connection(owner.file_connection.unwrap().0));
                assert_eq!(account.reserved(), base + FRESH);
            } else {
                owner.period += 1;
            }
            assert!(owner.guard_routes(time.sample().unwrap()).is_err());
            drop(check);
            owner.finish_routes();
            assert_eq!(account.reserved(), base);
        });
    }
}

#[test]
#[cfg(target_pointer_width = "64")]
fn proof_room_includes_both_choices() {
    let bytes = PROOF_SIZE;
    eprintln!("proof {bytes} B");
    assert!(bytes <= PROOF_BYTES);
}

#[test]
fn verify_destination_before_status_or_fetch() {
    service(|owner, time, frames, _, _| {
        let (check, _) = status(owner, time, frames, 3, false);
        let ledger = &check.ledger;
        let location = ledger.binding().unwrap();
        let wrong = VolumeId(VOLUME + 2);
        let before = owner.io.writes();
        let _ = owner.page_kinds(
            &[volume_root(wrong)],
            &check.tickets,
            check.deadline,
            &check.cancel,
        );
        assert_eq!(owner.io.writes(), before);
        assert!(ledger.destination(location, wrong).is_err());
        let mut moved = location;
        moved.address = Ipv4Addr::LOCALHOST;
        assert!(ledger.destination(moved, location.root.volume).is_err());
        let plan = FetchPlan::new(range_file(), ironafs_proto::ObjectKind::File, 4, 0).unwrap();
        assert!(
            ledger
                .fetch_target(location, &check.tickets[2], plan)
                .is_err()
        );
    });
}

#[test]
fn staged_failures_outlive_route_expiry() {
    use ironafs_rx::{
        NoReplyCause, RpcError,
        machine::{Failure, Outcome},
    };
    for failure in [Some(Failure::Timeout), Some(Failure::ReplyTooLarge), None] {
        service(|owner, time, frames, _, _| {
            borrowed_call(owner, time, frames);
            owner.turn();
            let active = owner.active.as_mut().unwrap();
            let expected = if let Some(f) = failure {
                active.outcome = Some(Outcome::Failed(f, true));
                if f == Failure::Timeout {
                    RpcError::NoReply(NoReplyCause::PeerLost)
                } else {
                    RpcError::NoReply(NoReplyCause::ReplyTooLarge)
                }
            } else {
                owner.io.read_at(
                    endpoint(2).0,
                    script::LOCAL,
                    false,
                    script::packet(
                        [42, 8, 5, 0, 1],
                        4,
                        0,
                        endpoint(2).1,
                        &(-1i32).to_be_bytes(),
                    ),
                );
                owner.turn();
                assert!(matches!(
                    owner.active.as_ref().unwrap().outcome,
                    Some(Outcome::Aborted(..))
                ));
                time.advance(Duration::from_secs(3));
                assert!(matches!(
                    owner.take(),
                    Some(Err(crate::CallError::Rpc(RpcError::Aborted { .. })))
                ));
                return;
            };
            time.advance(Duration::from_secs(3));
            assert!(
                matches!(owner.take(),Some(Err(crate::CallError::Rpc(error))) if error==expected)
            );
        });
    }
}

fn borrowed_call(owner: &mut Owner<'_, Script>, time: &Time, frames: &Frames) {
    drop(status(owner, time, frames, 3, false));
    owner.finish_routes();
    time.advance(Duration::from_secs(27));
    drop(status(owner, time, frames, 4, false));
    let id = owner.file_connection.unwrap().0;
    let deadline = time.deadline_in(Duration::from_secs(20));
    owner.begin(script::call(id, deadline, None)).unwrap();
    assert_eq!(owner.active.as_ref().unwrap().deadline, deadline);
    assert_eq!(owner.due().0, Some(BootInstant::from_nanos(30_000_000_000)));
}

#[test]
fn post_and_wait_cancel_before_the_next_turn() {
    for wait in [false, true] {
        service(|owner, time, frames, _, _| {
            borrowed_call(owner, time, frames);
            let id = owner.active.as_ref().unwrap().id;
            if wait {
                owner.turn();
                time.advance(Duration::from_nanos(2_999_999_999));
                owner.drain_sends(&[]);
                let _ = owner.receive(None);
                owner.poll(&Flag::default()).unwrap();
                assert_eq!(
                    time.sample().unwrap().boot,
                    BootInstant::from_nanos(30_000_000_000)
                );
            } else {
                time.samples([Some(Duration::ZERO); 4]);
                time.samples([Some(Duration::from_secs(3))]);
                owner.drain_sends(&[]);
            }
            let active = owner.active.as_ref().unwrap();
            assert!(active.handed && active.outcome.is_some() && owner.route_vetoed(id));
            assert_eq!(owner.take().unwrap().unwrap_err(), crate::CallError::Stale);
        });
    }
}

#[test]
fn response_and_both_acks_are_independent_of_borrow() {
    for kind in 0..3 {
        service(|owner, time, frames, _, _| {
            borrowed_call(owner, time, frames);
            // A handed failure independently ends callback eligibility.
            if kind != 0 {
                owner.turn();
            }
            time.advance(Duration::from_millis(2999));
            let _ = owner.receive(None);
            if kind == 0 {
                owner.io.read(script::callback(1));
            } else {
                owner.io.read(script::packet(
                    [42, 8, 5, 1, 7],
                    1,
                    if kind == 1 { 2 } else { 4 },
                    endpoint(2).1,
                    b"X",
                ));
            }
            assert_eq!(owner.receive(None), Ok(crate::Io::Accepted(())));
            if kind == 0 {
                assert!(owner.acceptor.ready().is_some());
                assert_eq!(owner.receive(None), Ok(crate::Io::WouldBlock));
            }
            let before = owner.io.writes().len();
            time.advance(Duration::from_millis(1));
            if kind == 0 {
                owner.answer();
            } else {
                owner.drain_sends(&[]);
            }
            let writes = owner.io.writes();
            assert_eq!(writes.len(), before + 1, "kind {kind}");
            if kind == 0 {
                assert_eq!(writes[before], script::answer(1));
            } else {
                assert_eq!(writes[before][20], 2);
            }
        });
    }
}

#[test]
fn stop_closes_before_unlink_and_clock_cutoff_wins() {
    for clock in [false, true] {
        service(|owner, time, frames, account, _| {
            let base = account.reserved();
            borrowed_call(owner, time, frames);
            time.advance(Duration::from_secs(3));
            if clock {
                time.samples([None]);
                crate::owner::transport::tests::send_limit::stopped(
                    || {
                        let _ = owner.poll(&Flag::default());
                    },
                    crate::SendCutoff::Clock,
                );
            } else {
                owner.latch(OwnerStop::Signal);
                assert_eq!(account.reserved(), base + FRESH);
                owner.cancel_route(time.sample().unwrap());
                assert!(!owner.route_vetoed(owner.active.as_ref().unwrap().id));
            }
        });
    }
}

#[test]
fn entering_closing_alone_releases_both_slot_and_candidate() {
    service(|owner, time, frames, account, _| {
        let base = account.reserved();
        drop(status(owner, time, frames, 3, false));
        assert!(
            owner
                .trial
                .as_mut()
                .unwrap()
                .store
                .as_mut()
                .unwrap()
                .request()
                .unwrap()
                .stage()
        );
        assert_eq!(account.reserved(), base + FRESH + 480);
        owner.enter_closing();
        assert_eq!(account.reserved(), base + FRESH);
    });
}

#[test]
fn second_hit_preserves_the_earliest_guard() {
    service(|owner, time, frames, _, _| {
        drop(status(owner, time, frames, 3, false));
        owner.finish_routes();
        time.advance(Duration::from_secs(5));
        for call in [4, 5] {
            let (mut check, _) = status(owner, time, frames, call, false);
            if call == 4 {
                queue_location(&owner.io, frames, &crossing_entries(frames)[1], 7);
            }
            let binding = check.ledger.binding();
            let ctx = EntryContext::startup(binding);
            let request = inputs(time, frames, Arc::new(Flag::default()));
            owner
                .qualify_crossing(
                    &request,
                    SECOND,
                    fixture::FILE,
                    binding,
                    (&mut check.tickets, Some((&mut check.ledger, ctx))),
                )
                .unwrap();
            assert_eq!(
                owner.route_end().unwrap().instant(),
                BootInstant::from_nanos(30_000_000_000)
            );
            drop(check);
            owner.finish_routes();
        }
    });
}

#[test]
fn missing_scope_stops_even_in_an_active_call() {
    service(|owner, time, frames, _, _| {
        borrowed_call(owner, time, frames);
        owner.route_identity = None;
        assert!(owner.guard_routes(time.sample().unwrap()).is_err());
        assert_eq!(owner.stopped(), Some(OwnerStop::OwnerRefusal));
    });
}

#[test]
fn first_attempt_has_the_same_margin_without_retiring_unsent_work() {
    for left in [49, 50] {
        service(|owner, time, frames, account, _| {
            let base = account.reserved();
            borrowed_call(owner, time, frames);
            time.advance(Duration::from_millis(3000 - left));
            let _ = owner.receive(None);
            owner.drain_sends(&[]);
            assert_eq!(owner.active.as_ref().unwrap().handed, left == 50);
            if left == 49 {
                assert_eq!(owner.take().unwrap().unwrap_err(), crate::CallError::Stale);
                owner.finish_routes();
                assert_eq!(account.reserved(), base + 240);
            }
        });
    }
}
