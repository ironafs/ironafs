// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

use super::*;
use crate::{OwnerStop, Policy};
use fixture::crossing::{FRESH, NAMES, ROOM, RX_LIVE_SLOT};
use ironafs_budget::Account;
use ironafs_time::{BootInstant, Clock};
use std::time::Duration;

const STATUS: CrossingOperation = CrossingOperation::Status;

struct TrialFixture {
    time: Arc<Time>,
    draw: Draw,
    cell: ironafs_config::CellName,
    io: Script,
    account: Account,
    frames: Frames,
}

impl TrialFixture {
    fn new() -> Self {
        Self {
            time: Arc::new(Time::new()),
            draw: Draw::new(),
            cell: cell(),
            io: fixture::driver(),
            account: Account::new(ROOM),
            frames: Frames::new(0),
        }
    }

    fn owner(&self) -> Owner<'_, Script> {
        owner_with_budget(&self.time, &self.draw, &self.cell, self.io.clone(), 300_000)
    }

    fn trial_owner(&self) -> Owner<'_, Script> {
        fixture::crossing::trial_owner(
            self.owner(),
            &self.time,
            &self.account,
            &crate::owner::tests::Stop,
        )
    }
}

fn service(
    test: impl for<'a> FnOnce(
        &mut Owner<'a, Script>,
        &Arc<Time>,
        &Frames,
        &Account,
        &'a ironafs_config::CellName,
    ),
) {
    service_for(NAMES, test);
}

fn both_counts(
    test: impl for<'a> Fn(
        &mut Owner<'a, Script>,
        &Arc<Time>,
        &Frames,
        &Account,
        &'a ironafs_config::CellName,
    ),
) {
    for names in [&NAMES[..1], NAMES] {
        service_for(names, &test);
    }
}

fn service_for(
    names: &'static [&'static str],
    test: impl for<'a> FnOnce(
        &mut Owner<'a, Script>,
        &Arc<Time>,
        &Frames,
        &Account,
        &'a ironafs_config::CellName,
    ),
) {
    let fixture = TrialFixture::new();
    let other = ironafs_config::CellName::new(b"other.example").unwrap();
    let mut owner = fixture.trial_owner();
    let cfg = fixture::crossing::trial_config(fixture.frames.name, MOUNT_BINDING);
    let many = MountConfig {
        file_addresses: &[fixture::FILE, Ipv4Addr::LOCALHOST],
        ..cfg
    };
    assert_eq!(
        owner.bind_routes(&many, NAMES, (17, 11)),
        Err(VfsError::OutOfRange)
    );
    owner.bind_routes(&cfg, names, (17, 11)).unwrap();
    queue_start(
        &fixture.io,
        &fixture.frames,
        names.len(),
        &fixture.frames.replies[2],
    );
    owner
        .start_crossing(
            &inputs(&fixture.time, &fixture.frames, Arc::new(Flag::default())),
            names.get(1).map_or(&[], |name| name.as_bytes()),
        )
        .unwrap();
    owner.install_routes().unwrap();
    test(
        &mut owner,
        &fixture.time,
        &fixture.frames,
        &fixture.account,
        &other,
    );
}

fn status(
    owner: &mut Owner<'_, Script>,
    time: &Time,
    frames: &Frames,
    call: u32,
    foreign: bool,
) -> (CrossingCheck, Result<(), ListingError>) {
    owner.io.would_block();
    let first = first_entry(owner);
    if call == 3 {
        queue_body(&owner.io, first, endpoint(0), &crossing_entries(frames)[0]);
        let mut address = frames.replies[1].clone();
        if foreign {
            address[56..60].copy_from_slice(&[192, 0, 2, 18]);
        }
        queue_body(&owner.io, first + 1, endpoint(0), &address);
    }
    if !foreign {
        queue_body(
            &owner.io,
            call - u32::from(owner.single_trial()),
            endpoint(2),
            &frames.replies[2],
        );
    }
    let outcome = prepare_status(owner, time, frames, VOLUME);
    assert_eq!(outcome.answer.is_err(), foreign, "{:?}", outcome.answer);
    (outcome.check.unwrap(), outcome.answer)
}

fn first_entry(owner: &Owner<'_, Script>) -> u32 {
    if owner.single_trial() { 3 } else { 5 }
}

fn prepare_status(
    owner: &mut Owner<'_, Script>,
    time: &Time,
    frames: &Frames,
    volume: u32,
) -> crate::owner::listing::crossing::CrossingOutcome<()> {
    let root = volume_root(VolumeId(volume));
    owner.prepare_crossing(
        &inputs(time, frames, Arc::new(Flag::default())),
        CrossingInput {
            second: if owner.single_trial() { &[] } else { SECOND },
            binding_root: root,
            file: root,
            operation: STATUS,
            replay: vec![],
            opening: false,
            handle: None,
        },
        |owner, read| read.mount_status(owner, root, STATUS).map(|_| ()),
    )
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
        both_counts(|owner, time, frames, account, _| {
            if startup {
                owner.trial.as_mut().unwrap().store = None;
            }
            let _pressure = bypass.then(|| {
                let reply = frames.replies[0].len() * 2;
                account.reserve(ROOM - account.reserved() - reply).unwrap()
            });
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
                owner.fresh_after_decode(&check.tickets[0]),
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
    for change in 0..8 {
        both_counts(|owner, time, frames, _, _| {
            let (mut check, mut answer) = status(owner, time, frames, 3, false);
            let old_ticket = check.tickets.last().unwrap().clone();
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
                    1 => check.ledger.routes[0].as_mut().unwrap().cursor = 1,
                    2 => check.ledger.routes[0].as_mut().unwrap().context.slot = VolumeSlot::Second,
                    3 => check.ledger.routes[0].as_mut().unwrap().context.opening = true,
                    4 => {
                        check.ledger.routes[0].as_mut().unwrap().context.handle = Some(
                            crate::mount_tables::handles::Locations::new(check.ledger.locations())
                                .unwrap(),
                        );
                    }
                    5 => {
                        check.ledger.routes[0].as_mut().unwrap().context.expected =
                            Some(range_file());
                    }
                    6 => check.ledger.routes[1] = check.ledger.routes[0],
                    _ => check.tickets[0] = old_ticket,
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
                    Err(PublishError::Stale),
                    "change {change}"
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
    for close in ["period", "unlink", "closing", "exhausted"] {
        both_counts(|owner, time, frames, account, _| {
            let base = account.reserved();
            drop(status(owner, time, frames, 3, false));
            owner.finish_routes();
            let (check, _) = status(owner, time, frames, 4, false);
            if close == "closing" || close == "exhausted" {
                if close == "exhausted" {
                    owner.period = u64::MAX;
                }
                let link = owner.file_connection.unwrap().0;
                owner.enter_closing();
                owner.retire_closing();
                assert!(!owner.machine.is_open(link));
                assert!(owner.file_connection.is_none());
                if close == "exhausted" {
                    assert_eq!(owner.stopped(), Some(OwnerStop::PeriodExhausted));
                }
                assert_eq!(account.reserved(), base + FRESH);
            } else if close == "unlink" {
                owner.close(Close::Connection(owner.file_connection.unwrap().0));
                assert_eq!(account.reserved(), base + FRESH);
            } else {
                owner.period += 1;
            }
            assert_eq!(
                owner.guard_routes(time.sample().unwrap()),
                Err(if close == "exhausted" {
                    PublishError::Refused(ironafs_rx::NotSentCause::Closed)
                } else if close == "closing" {
                    PublishError::Refused(ironafs_rx::NotSentCause::Cancelled)
                } else {
                    PublishError::Stale
                })
            );
            drop(check);
            owner.finish_routes();
            assert_eq!(account.reserved(), base);
        });
    }
}

#[test]
fn borrowed_listing_period_is_checked_at_claim() {
    for event in ["live", "period", "old ticket", "closing"] {
        both_counts(|owner, time, frames, _, _| {
            owner.period += 1;
            drop(status(owner, time, frames, 3, false));
            owner.finish_routes();
            owner.io.would_block();
            let call = 4 - u32::from(owner.single_trial());
            queue_body(&owner.io, call, endpoint(2), &frames.replies[2]);
            let mut data = frames.replies[3].clone();
            data[fixture::STATUS_START..].copy_from_slice(&frames.replies[2]);
            queue_body(&owner.io, call + 1, endpoint(2), &data);
            let root = volume_root(VolumeId(VOLUME));
            let operation = CrossingOperation::ReadDirectory(None);
            let outcome = owner.prepare_crossing(
                &inputs(time, frames, Arc::new(Flag::default())),
                CrossingInput {
                    second: if owner.single_trial() { &[] } else { SECOND },
                    binding_root: root,
                    file: root,
                    operation,
                    replay: vec![],
                    opening: false,
                    handle: None,
                },
                |owner, read| read.list(owner, root, false, |_, _| Ok(())),
            );
            let mut check = outcome.check.unwrap();
            outcome.answer.unwrap();
            match event {
                "period" => owner.period += 1,
                "old ticket" => {
                    for ticket in &mut check.tickets {
                        ticket.test_previous_period();
                    }
                    for observation in &mut check.ledger.observations {
                        observation.ticket.test_previous_period();
                    }
                }
                "closing" => {
                    owner.enter_closing();
                    owner.retire_closing();
                }
                _ => (),
            }
            let result = claim_status(owner, check, root, operation, Ok(()));
            assert_eq!(
                result,
                match event {
                    "live" => Ok(()),
                    "closing" => Err(PublishError::Refused(NotSentCause::Closed)),
                    _ => Err(PublishError::Stale),
                },
                "{event}"
            );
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
        both_counts(|owner, time, frames, account, _| {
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
    both_counts(|owner, time, frames, account, _| {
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
                .stage()
                .unwrap()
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
        for (call, binding_end, earliest_end) in [(4, 30, 30), (5, 30, 30), (7, 58, 35)] {
            if call == 7 {
                // Renew only the binding route before borrowing both again.
                time.advance(Duration::from_secs(23));
                owner.io.would_block();
                queue_location(&owner.io, frames, &crossing_entries(frames)[0], 9);
                queue_body(&owner.io, 6, endpoint(2), &frames.replies[2]);
                prepare_status(owner, time, frames, VOLUME).answer.unwrap();
                owner.finish_routes();
            }
            let (mut check, _) = status(owner, time, frames, call, false);
            assert_eq!(
                owner.route_end().unwrap().instant(),
                BootInstant::from_nanos(binding_end * 1_000_000_000)
            );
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
                BootInstant::from_nanos(earliest_end * 1_000_000_000)
            );
            check.ledger.routes.swap(0, 1);
            assert_eq!(
                owner.recheck_routes(&check.ledger, time.sample().unwrap()),
                Err(PublishError::Stale)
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

#[test]
fn crossed_repeat_retires_the_unanswered_file_call() {
    both_counts(|owner, time, frames, account, _| {
        let base = account.reserved();
        drop(status(owner, time, frames, 3, false));
        owner.finish_routes();
        let (check, _) = status(owner, time, frames, 4, false);
        let file = owner.file_connection.unwrap().0;
        owner
            .begin(script::call(file, check.deadline, check.tickets.last()))
            .unwrap();
        owner
            .io
            .send_result(crate::Io::Error(std::io::ErrorKind::Interrupted));
        let clock = time.clone();
        owner
            .io
            .after_next_send(move || clock.advance(Duration::from_secs(1)));
        let before = owner.io.writes().len();
        owner.drain_sends(&check.tickets);
        assert_eq!(owner.io.writes().len(), before + 1);
        let call = owner.active.as_ref().unwrap();
        assert!(call.handed && owner.route_vetoed(call.id));
        assert_eq!(owner.take().unwrap().unwrap_err(), crate::CallError::Stale);
        assert!(!owner.machine.is_open(file));
        assert_eq!(account.reserved(), base + FRESH);
    });
}

#[test]
fn file_admission_failure_discards_unpaired_address_and_stage() {
    both_counts(|owner, time, frames, account, _| {
        owner.close(Close::Connection(owner.file_connection.unwrap().0));
        let base = account.reserved();
        // Only the two location calls have ids left.
        owner.sequence = u64::MAX - 2;
        owner.io.would_block();
        queue_location(
            &owner.io,
            frames,
            &crossing_entries(frames)[0],
            first_entry(owner),
        );
        let result = prepare_status(owner, time, frames, VOLUME);
        assert_eq!(
            result.answer,
            Err(ListingError::NotSent(
                ironafs_proto::Procedure::FetchStatus,
                NotSentCause::Admission
            ))
        );
        assert!(result.check.is_none());
        assert_eq!(account.reserved(), base + FRESH);
    });
}

#[test]
fn malformed_location_retires_before_freshness() {
    for address in [false, true] {
        both_counts(|owner, time, frames, _, _| {
            let link = owner.location_connection.unwrap();
            owner.io.would_block();
            if address {
                queue_body(
                    &owner.io,
                    first_entry(owner),
                    endpoint(0),
                    &crossing_entries(frames)[0],
                );
            }
            let clock = time.clone();
            // Eight samples from receipt through settlement. Reach D on
            // the next one, before any decoded fields may be used.
            owner.io.after_queued_reads(move || {
                clock.samples([Some(Duration::ZERO); 8]);
                clock.samples([Some(Duration::from_secs(120))]);
            });
            queue_body(
                &owner.io,
                first_entry(owner) + u32::from(address),
                endpoint(0),
                &[0; 4],
            );
            let result = prepare_status(owner, time, frames, VOLUME);
            assert!(!owner.machine.is_open(link), "address {address}");
            assert!(matches!(result.answer, Err(ListingError::Protocol(_))));
            assert_eq!(time.boot().unwrap().as_nanos(), 120_000_000_000);
            assert!(result.check.is_none());
        });
    }
}

#[test]
fn failed_second_selection_forgets_the_previous_file_decision() {
    service(|owner, time, frames, _, _| {
        drop(status(owner, time, frames, 3, false));
        owner.finish_routes();
        let (mut check, _) = status(owner, time, frames, 4, false);
        let binding = check.ledger.binding();
        assert!(check.ledger.checked);
        owner.network_changed();
        let request = inputs(time, frames, Arc::new(Flag::default()));
        assert!(
            owner
                .qualify_crossing(
                    &request,
                    SECOND,
                    fixture::FILE,
                    binding,
                    (
                        &mut check.tickets,
                        Some((&mut check.ledger, EntryContext::startup(binding)))
                    )
                )
                .is_err()
        );
        assert!(!check.ledger.checked);
    });
}

#[test]
fn verify_requires_a_choice_for_each_fresh_qualification() {
    use crate::owner::listing::crossing::routes::{Choice, Source};
    // The unbound owner leaves replay as the only check on these choices.
    for change in ["intact", "missing", "binding"] {
        prepared(|owner, mut check| {
            for (cursor, obs) in check.ledger.observations.iter().enumerate() {
                if let Evidence::Entry(entry) = obs.evidence {
                    *entry.context.slot.get_mut(&mut check.ledger.routes) = Some(Choice {
                        cursor,
                        context: entry.context,
                        source: Source::Fresh(None),
                    });
                }
            }
            assert_eq!(check.ledger.routes.iter().flatten().count(), 2);
            match change {
                "missing" => {
                    check.ledger.routes[1] = None;
                }
                "binding" => check.ledger.routes[1].as_mut().unwrap().context.binding = None,
                _ => return assert_eq!(claim(owner, check), Ok(())),
            }
            assert_eq!(claim(owner, check), Err(PublishError::Stale), "{change}");
        });
    }
}

#[test]
fn stopped_binding_rolls_back_identity() {
    for names in [&NAMES[..1], NAMES] {
        check_binding(names, true);
    }
}

#[test]
fn failed_preparation_still_claims_the_deadline_and_unbinds() {
    check_binding(&NAMES[..1], false);
}

fn check_binding(names: &'static [&'static str], stop: bool) {
    let fixture = TrialFixture::new();
    let io = &fixture.io;
    let mut owner = fixture.trial_owner();
    let watch = Arc::new(crate::owner::tests::StopOnRepeat::default());
    owner.idle.as_mut().unwrap().watch = watch.clone();
    let cfg = fixture::crossing::trial_config(fixture.frames.name, MOUNT_BINDING);
    if stop {
        watch.arm();
        assert_eq!(
            owner.bind_routes(&cfg, names, (17, 11)),
            Err(VfsError::Stale)
        );
        assert_eq!(io.reads(), 0);
        assert_eq!(io.writes().len(), 0);
    } else {
        let base = fixture.account.reserved();
        let clock = fixture.time.clone();
        // Eight samples through settlement and one on malformed-link retirement.
        io.after_queued_reads(move || {
            clock.samples([Some(Duration::ZERO); 9]);
            clock.samples([Some(Duration::from_secs(20))]);
        });
        queue_body(io, 1, endpoint(0), &[0; 4]);
        let error = MountRunner::start_routes(
            &mut owner,
            cfg,
            names,
            (17, 11),
            Mint::new(),
            &SeededRng::new(42),
            Arc::new(Flag::default()),
        )
        .unwrap_err();
        assert_eq!(error, VfsError::TimedOut);
        assert_eq!(fixture.account.reserved(), base + RX_LIVE_SLOT);
    }
    assert!(owner.route_identity.is_none() && owner.trial.is_none());
}

#[test]
fn live_borrow_requires_both_clocks_network_and_location() {
    for change in [
        "network",
        "boot doubt",
        "awake doubt",
        "boot",
        "awake",
        "sleep",
        "count capacity",
        "network capacity",
        "rebind",
        "unlink",
    ] {
        both_counts(|owner, time, frames, account, _| {
            let base = account.reserved();
            let earlier = time.sample().unwrap();
            time.advance(Duration::from_millis(10));
            drop(status(owner, time, frames, 3, false));
            owner.finish_routes();
            let (check, _) = status(owner, time, frames, 4, false);
            let mut stamp = time.sample().unwrap();
            assert_eq!(owner.guard_routes(stamp), Ok(()));
            match change {
                "network" => owner.network_changed(),
                "boot doubt" => stamp.doubt.boot += 1,
                "awake doubt" => stamp.doubt.awake += 1,
                "boot" => stamp.boot = earlier.boot,
                "awake" => stamp.awake = earlier.awake,
                "count capacity" => {
                    owner.count = u64::MAX;
                    assert!(!owner.advance_count());
                    assert_eq!(owner.stopped(), Some(OwnerStop::CountExhausted));
                }
                "network capacity" => {
                    owner.network = u64::MAX;
                    owner.network_changed();
                    assert_eq!(owner.stopped(), Some(OwnerStop::NetworkExhausted));
                }
                "rebind" => owner.request_stop(OwnerStop::Rebind),
                "sleep" => {
                    time.suspend(Duration::from_secs(30));
                    stamp = time.sample().unwrap();
                }
                _ => {
                    owner.close(Close::Connection(owner.location_connection.unwrap()));
                    assert_eq!(account.reserved(), base + FRESH);
                }
            }
            assert_eq!(
                owner.guard_routes(stamp),
                Err(
                    if matches!(change, "count capacity" | "network capacity" | "rebind") {
                        PublishError::Refused(ironafs_rx::NotSentCause::Closed)
                    } else {
                        PublishError::Stale
                    }
                ),
                "{change}"
            );
            drop(check);
        });
    }
}

#[test]
fn network_crosses_claim_and_the_next_selection_discards_the_pair() {
    both_counts(|owner, time, frames, account, _| {
        let base = account.reserved();
        drop(status(owner, time, frames, 3, false));
        owner.finish_routes();
        let (check, answer) = status(owner, time, frames, 4, false);
        owner.network_changed();
        assert_eq!(
            claim_status(owner, check, volume_root(VolumeId(VOLUME)), STATUS, answer),
            Err(PublishError::Stale)
        );
        owner.finish_routes();
        owner.io.would_block();
        let first = first_entry(owner) + 2;
        queue_body(&owner.io, first, endpoint(0), &crossing_entries(frames)[0]);
        queue_body(&owner.io, first + 1, endpoint(0), &frames.replies[1]);
        queue_body(
            &owner.io,
            5 - u32::from(owner.single_trial()),
            endpoint(2),
            &frames.replies[2],
        );
        let outcome = prepare_status(owner, time, frames, VOLUME);
        outcome.answer.unwrap();
        assert_eq!(outcome.check.unwrap().tickets.len(), 3);
        assert_eq!(account.reserved(), base + FRESH + 240);
    });
}

#[test]
fn on_time_kinds_recheck_the_fresh_location_prefix() {
    for crossed in [false, true] {
        service(|owner, time, frames, _, _| {
            let (check, _) = status(owner, time, frames, 3, false);
            owner.io.would_block();
            if crossed {
                let clock = time.clone();
                owner.io.after_queued_reads(move || {
                    let mut stamp = clock.sample().unwrap();
                    stamp.doubt.awake += 1;
                    clock.scripted((0..32).map(|_| script::Sample::Exact(stamp)));
                });
            }
            queue_body(&owner.io, 4, endpoint(2), &fixture::one_reply());
            let before = owner.io.writes().len();
            let (hints, cause) = owner.page_kinds(
                &[check.binding_root],
                &check.tickets,
                check.deadline,
                &check.cancel,
            );
            assert!(owner.io.writes().len() > before);
            assert_eq!(cause, None);
            assert_eq!(hints[0].is_some(), !crossed);
        });
    }
}

#[test]
fn user_cancel_precedes_expired_route() {
    both_counts(|owner, time, frames, _, _| {
        borrowed_call(owner, time, frames);
        let cancel = Arc::new(Flag::default());
        owner.active.as_mut().unwrap().cancel = cancel.clone();
        owner.turn();
        time.advance(Duration::from_secs(3));
        cancel.fire();
        owner.cancel_route(time.sample().unwrap());
        assert!(!owner.route_vetoed(owner.active.as_ref().unwrap().id));
        owner.turn();
        assert_eq!(
            owner.take().unwrap().unwrap_err(),
            crate::CallError::Rpc(ironafs_rx::RpcError::NoReply(
                ironafs_rx::NoReplyCause::Cancelled
            ))
        );
    });
}

#[test]
fn uncertain_entry_uses_the_first_possible_hand_off() {
    service(|owner, time, frames, account, _| {
        let base = account.reserved();
        for _ in 0..2 {
            owner
                .io
                .send_result(crate::Io::Error(std::io::ErrorKind::Interrupted));
        }
        let clock = time.clone();
        let first = time.sample().unwrap();
        owner
            .io
            .after_next_send(move || clock.advance(Duration::from_millis(100)));
        let (check, answer) = status(owner, time, frames, 3, false);
        assert_eq!(
            check.tickets[0].location_call(17).unwrap().first_sent,
            Some(first)
        );
        assert_eq!(
            claim_status(owner, check, volume_root(VolumeId(VOLUME)), STATUS, answer),
            Ok(())
        );
        owner.finish_routes();
        assert_eq!(account.reserved(), base + 240);
    });
}

#[test]
fn replay_needs_the_pending_refusal_or_original_borrow() {
    for hit in [false, true] {
        service(|owner, time, frames, _, _| {
            if hit {
                drop(status(owner, time, frames, 3, false));
                owner.finish_routes();
            }
            owner.io.would_block();
            if !hit {
                queue_body(&owner.io, 5, endpoint(0), &crossing_entries(frames)[0]);
            }
            let outcome = prepare_status(owner, time, frames, VOLUME + 1);
            assert_eq!(outcome.answer, Err(ListingError::VolumeMismatch));
            let check = outcome.check.unwrap();
            assert_eq!(check.tickets.len(), usize::from(!hit));
            assert_eq!(
                owner.recheck_routes(&check.ledger, time.sample().unwrap()),
                Ok(())
            );
            if hit {
                time.advance(Duration::from_secs(30));
            } else {
                owner.trial.as_mut().unwrap().cancel_candidate();
            }
            assert_eq!(
                owner.recheck_routes(&check.ledger, time.sample().unwrap()),
                Err(PublishError::Stale),
                "hit {hit}"
            );
        });
    }
}

#[test]
fn installation_requires_the_startup_file_link() {
    service(|owner, _, _, account, _| {
        let base = account.reserved();
        owner.trial.as_mut().unwrap().store = None;
        owner.close(Close::Connection(owner.file_connection.unwrap().0));
        assert_eq!(owner.install_routes(), Err(VfsError::Stale));
        assert!(owner.trial.as_ref().unwrap().store.is_none());
        assert_eq!(account.reserved(), base);
    });
}

#[test]
fn closed_store_refuses_another_request() {
    service(|owner, time, frames, account, _| {
        let base = account.reserved();
        owner.close_routes();
        owner.io.would_block();
        queue_location(&owner.io, frames, &crossing_entries(frames)[0], 5);
        queue_body(&owner.io, 3, endpoint(2), &frames.replies[2]);
        let outcome = prepare_status(owner, time, frames, VOLUME);
        assert_eq!(
            outcome.answer,
            Err(ListingError::Publish(PublishError::Refused(
                NotSentCause::Cancelled
            )))
        );
        assert!(outcome.check.is_none());
        owner.finish_routes();
        assert_eq!(account.reserved(), base);
    });
}

#[test]
fn single_retires_a_changed_server_or_address_even_on_refusal() {
    for (server, single) in [(true, true), (true, false), (false, true), (false, false)] {
        let names = if single { &NAMES[..1] } else { NAMES };
        service_for(names, |owner, time, frames, _, _| {
            let file = owner.file_connection.unwrap().0;
            let mut entry = crossing_entries(frames)[0].clone();
            owner.io.would_block();
            let first = first_entry(owner);
            if server {
                patch(&mut entry, 264, 0x1234_5678);
                patch(&mut entry, 992, VOLUME + 3);
            } else {
                let mut address = frames.replies[1].clone();
                address[56..60].copy_from_slice(&[192, 0, 2, 18]);
                queue_body(&owner.io, first, endpoint(0), &entry);
                entry = address;
            }
            queue_body(&owner.io, first + u32::from(!server), endpoint(0), &entry);
            let outcome = prepare_status(owner, time, frames, VOLUME);
            assert!(outcome.check.is_some() && outcome.answer.is_err());
            assert_eq!(owner.machine.is_open(file), !single, "server {server}");
            let check = outcome.check.unwrap();
            assert_eq!(check.tickets.len(), if server { 1 } else { 2 });
            let root = check.binding_root;
            assert_eq!(
                claim_status(owner, check, root, STATUS, outcome.answer),
                Ok(())
            );
        });
    }
}

#[test]
fn single_plans_range_and_id_before_qualification() {
    service_for(&NAMES[..1], |owner, time, frames, account, _| {
        let base = account.reserved();
        let writes = owner.io.writes().len();
        let root = volume_root(VolumeId(VOLUME));
        for length in [1_048_577, 0] {
            let outcome = owner.prepare_crossing(
                &inputs(time, frames, Arc::new(Flag::default())),
                CrossingInput {
                    second: &[],
                    binding_root: root,
                    file: if length == 0 {
                        volume_root(VolumeId(0))
                    } else {
                        root
                    },
                    operation: CrossingOperation::Read { offset: 0, length },
                    replay: vec![],
                    opening: false,
                    handle: None,
                },
                |_, _| Ok(()),
            );
            assert!(outcome.answer.is_err() && outcome.check.is_none());
            assert_eq!(owner.io.writes().len(), writes);
            assert_eq!(account.reserved(), base);
        }
    });
}

#[test]
fn single_drops_old_choices_and_rejects_a_missing_one() {
    service_for(&NAMES[..1], |owner, time, frames, _, _| {
        drop(status(owner, time, frames, 3, false));
        owner.finish_routes();
        let (mut check, _) = status(owner, time, frames, 4, false);
        assert_eq!(check.ledger.routes.iter().flatten().count(), 1);
        assert_eq!(check.tickets.len(), 1);
        check.ledger.routes = [None; 2];
        let now = time.sample().unwrap();
        assert_eq!(
            owner.recheck_routes(&check.ledger, now),
            Err(PublishError::Stale)
        );
    });
}

#[test]
fn single_checks_parent_before_spending_another_call_id() {
    service_for(&NAMES[..1], |owner, time, frames, _, _| {
        let (check, _) = status(owner, time, frames, 3, false);
        let sequence = owner.sequence;
        let file = owner.file_connection.unwrap().0;
        owner.io.read(fixture::suspect());
        queue_body(&owner.io, 3, endpoint(2), b"done");
        let result = owner.fetch_with_link(
            script::call(file, check.deadline, None),
            None,
            crate::owner::calls::ListingFence::RetryChecked(&check.tickets),
            |_| true,
        );
        assert!(matches!(result, Err(crate::CallError::Stale)));
        assert_eq!(owner.sequence, sequence + 1);
    });
}

#[test]
fn single_does_not_retry_a_cancelled_status() {
    use ironafs_rx::machine::{Failure, Outcome};
    service_for(&NAMES[..1], |owner, time, frames, _, _| {
        borrowed_call(owner, time, frames);
        owner.turn();
        let active = owner.active.as_mut().unwrap();
        assert!(active.ticket.is_some());
        active.record_refusal(crate::CallError::Stale, false);
        active.outcome = Some(Outcome::Failed(Failure::Cancelled, true));
        assert!(matches!(owner.take(), Some(Err(crate::CallError::Stale))));
    });
}

fn opened(
    mode: &str,
    two: bool,
    test: impl FnOnce(&mut MountRunner<'_, '_, Script>, &Arc<Time>, &Frames),
) -> (usize, u64) {
    let fixture = TrialFixture::new();
    let frames = &fixture.frames;
    let mut owner = match mode {
        "plain" => fixture.owner(),
        "silent" => fixture::crossing::sending_owner(
            fixture.owner(),
            &fixture.time,
            &crate::owner::tests::Stop,
        )
        .with_safety(&fixture.account)
        .unwrap(),
        _ => fixture.trial_owner(),
    };
    let cfg = fixture::crossing::trial_config(frames.name, MOUNT_BINDING);
    let names = if two { NAMES } else { &NAMES[..1] };
    queue_start(&fixture.io, frames, names.len(), &frames.replies[2]);
    let rng = &SeededRng::new(42);
    let cancel = Arc::new(Flag::default());
    let mut mount = if mode == "trial" {
        MountRunner::start_routes(&mut owner, cfg, names, (17, 11), Mint::new(), rng, cancel)
    } else if two {
        MountRunner::start_two_volumes(&mut owner, cfg, SECOND, Mint::new(), rng, cancel)
    } else {
        MountRunner::start(&mut owner, cfg, Mint::new(), rng, cancel)
    }
    .unwrap();
    test(&mut mount, &fixture.time, frames);
    crate::mount_tables::MountTables::observe_dropped_holds(|| drop(mount))
}

#[test]
fn f95_fresh_retry_keeps_the_arrival_deadline() {
    retry_deadline("idle", false);
}

#[test]
fn f95_one_name_retry_keeps_the_arrival_deadline() {
    retry_deadline("trial", false);
}

#[test]
fn f95_two_names_retry_keeps_the_arrival_deadline() {
    retry_deadline("trial", true);
}

fn retry_deadline(mode: &str, two: bool) {
    opened(mode, two, |mount, time, frames| {
        if mode == "trial" {
            let owner = mount.test_owner();
            drop(status(owner, time, frames, 3, false));
            owner.finish_routes();
        }
        let ingress = mount.arrive(RequestId(1)).unwrap();
        let original = mount.test_deadline();
        let end = original.boot_at().unwrap().instant();
        assert_eq!(
            end.checked_duration_since(ingress.arrival.boot),
            Some(Duration::from_secs(20))
        );

        let owner = mount.test_owner();
        let file = owner.file_connection.unwrap().0;
        let plan = if mode == "trial" {
            let (check, _) = status(owner, time, frames, 4, false);
            assert_eq!(
                check.tickets.len(),
                1,
                "the planning status borrowed the binding"
            );
            check.tickets.into_iter().next().unwrap()
        } else {
            owner.io.would_block();
            frames.queue(&owner.io, 2, 2);
            owner
                .fetch(crate::Call {
                    bytes: &frames.requests[2],
                    reply_cap: 4096,
                    ..script::call(file, original, None)
                })
                .unwrap()
                .ticket
                .unwrap()
        };

        owner
            .begin(crate::Call {
                bytes: &frames.requests[3],
                reply_cap: 4096,
                ..script::call(file, original, Some(&plan))
            })
            .unwrap();
        let before = owner.io.writes().len();
        owner.io.send_result(crate::Io::WouldBlock);
        owner.turn();
        assert!(!owner.active.as_ref().unwrap().handed);

        for attempts in [1, 2] {
            time.advance(Duration::from_millis(500));
            owner.turn();
            assert_eq!(owner.io.writes().len(), before + attempts);
        }
        let retry = owner.active.as_ref().unwrap();
        assert!(retry.handed && retry.outcome.is_none());
        assert_eq!(retry.deadline, original, "owner retry deadline");
        assert_eq!(
            retry.ticket.as_ref().unwrap().deadline,
            original,
            "retry ticket deadline"
        );
        assert_eq!(owner.machine.due().0, Some(end), "effective retry deadline");
    });
}

#[test]
fn start_routes_releases_binding_holds_before_child_exit() {
    for two in [false, true] {
        assert_eq!(
            opened("trial", two, |mount, _, _| mount.test_stop_holds(false)),
            (1, 1),
            "binding holds released before child exit"
        );
    }
}

fn lost_call(mode: &str, two: bool, server: Server) {
    opened(mode, two, |mount, time, frames| {
        let owner = mount.test_owner();
        let file = owner.file_connection.unwrap().0;
        let location = owner.location_connection.unwrap();
        let (link, other, step, number) = match server {
            Server::File => (file, location, 2, if two { 3 } else { 2 }),
            Server::Location => (location, file, 0, if two { 5 } else { 3 }),
        };
        let deadline = time.deadline();
        let call = |i: usize| crate::Call {
            server,
            bytes: &frames.requests[i],
            reply_cap: 4096,
            ..script::call(link, deadline, None)
        };
        if owner.send_limit.is_some() {
            owner.io.would_block();
        }
        frames.queue(&owner.io, step, number);
        let ticket = owner.fetch(call(step)).unwrap().ticket.unwrap();
        let mut dependent = call(step + 1);
        dependent.planning = Some(&ticket);
        owner.begin(dependent).unwrap();
        crate::owner::transport::tests::refuse_retransmission(owner, server);
        assert_eq!(owner.take().unwrap().unwrap_err(), crate::CallError::Stale);
        assert!(!owner.machine.is_open(link));
        assert!(owner.machine.is_open(other));
    });
}

#[test]
fn trial_crossed_fetch_data_retires() {
    lost_call("trial", true, Server::File);
}

#[test]
fn trial_crossed_address_retires() {
    lost_call("trial", false, Server::Location);
}

#[test]
fn single_crossed_fetch_data_retires() {
    lost_call("plain", false, Server::File);
}

#[test]
fn two_volume_crossed_fetch_data_retires() {
    lost_call("plain", true, Server::File);
}

#[test]
fn silent_crossed_fetch_data_retires() {
    lost_call("silent", false, Server::File);
}

#[test]
fn idle_crossed_fetch_data_retires() {
    lost_call("idle", true, Server::File);
}

#[test]
fn kind_network_veto_waits_for_write() {
    kind_veto("network");
}

#[test]
fn kind_repeat_veto_waits_for_write() {
    kind_veto("prefix");
}

#[test]
fn kind_repeat_margin_is_not_silence() {
    kind_veto("margin");
}

fn kind_veto(cause: &str) {
    use crate::owner::kinds;
    use ironafs_vfs::{Cookie, ListingBudget};

    let repeat = cause == "prefix";
    let margin = cause == "margin";
    opened("trial", false, |mount, time, frames| {
        let io = mount.test_owner().io.clone();
        let node = mount.root();
        let entry = &crossing_entries(frames)[0];
        let accepted = SettledReply::Accepted { entries: 0 };
        let (env, cap) = arrival(mount, 1);
        let caller = &cap;
        io.would_block();
        queue_location(&io, frames, entry, 3);
        frames.queue(&io, 2, 2);
        let open = MountRequest::OpenDirectory { caller, node };
        let Reply::DirectoryOpened(handle) = mount.answer(&env, open).outcome.unwrap() else {
            panic!("expected directory open");
        };
        assert_eq!(mount.check_idle(HeldReply::Answer), Ok(None));
        mount.settle(accepted);
        assert!(!mount.end());

        // Use a fresh location prefix for the repeat, a borrow for the network veto.
        if repeat {
            mount.test_owner().network_changed();
        }
        let (env, _) = arrival(mount, 2);
        io.would_block();
        if repeat {
            queue_location(&io, frames, entry, 5);
        }
        frames.queue(&io, 2, 3);
        let mut data = frames.replies[3].clone();
        data[fixture::STATUS_START..].copy_from_slice(&frames.replies[2]);
        queue_body(&io, 4, endpoint(2), &data);
        let page = MountRequest::ReadDirectory {
            handle: &handle,
            node,
            cookie: Cookie::START,
            budget: ListingBudget::new(4096).unwrap(),
        };
        mount.answer(&env, page).outcome.unwrap();
        let file = mount.test_owner().file_connection.unwrap().0;
        let before = io.writes().len();
        if repeat || margin {
            io.send_result(crate::Io::Error(std::io::ErrorKind::Interrupted));
            let clock = time.clone();
            io.after_next_send(move || {
                if margin {
                    clock.advance(Duration::from_millis(951));
                } else {
                    let mut stamp = clock.sample().unwrap();
                    stamp.doubt.awake += 1;
                    clock.scripted((0..512).map(|_| script::Sample::Exact(stamp)));
                }
            });
            assert_eq!(mount.directory_kinds(1), Ok(vec![None]));
        } else {
            kinds::network_veto(mount.test_owner(), time);
        }
        assert_eq!(io.writes().len(), before + 1);
        assert!(mount.test_owner().machine.is_open(file));
        assert_eq!(kinds::link_failure(mount.test_owner(), file), None);
        let claim = mount.check_idle(HeldReply::Answer);
        assert_eq!(claim, Ok((!margin).then_some(VfsError::Stale)));
        // At the write of the page or replacement error its link is still live.
        assert!(mount.test_owner().machine.is_open(file));
        mount.settle(if margin {
            SettledReply::Accepted { entries: 1 }
        } else {
            SettledReply::NotAccepted
        });
        assert!(!mount.test_owner().machine.is_open(file));
        assert!(!mount.end());

        let (env, caller) = arrival(mount, 3);
        io.would_block();
        queue_location(&io, frames, entry, if repeat { 7 } else { 5 });
        let (peer, service, _) = endpoint(2);
        frames.queue_from(&io, 2, 1, (peer, service, 12));
        let caller = &caller;
        let status = MountRequest::GetAttributes { caller, node };
        mount.answer(&env, status).outcome.unwrap();
        assert_eq!(mount.check_idle(HeldReply::Answer), Ok(None));
        mount.settle(accepted);
        assert!(!mount.end());
    });
}

#[test]
fn resend_obeys_borrowed_route_margin_without_vetoing_the_reply() {
    for remaining in [49, 0] {
        service(|owner, time, frames, _, _| {
            borrowed_call(owner, time, frames);
            crate::owner::tests::select_resend(owner, b"read", Duration::from_secs(60));
            owner.turn();
            let writes = owner.io.writes();
            assert!(owner.active.as_ref().unwrap().handed);
            time.advance(Duration::from_secs(1));
            owner.step(
                ironafs_rx::machine::Input::Tick,
                Some(time.sample().unwrap()),
            );
            time.advance(Duration::from_millis(2_000 - remaining));
            owner.drain_sends(&[]);
            assert_eq!(owner.io.writes(), writes);
            assert_eq!(owner.outgoing_counts().request_retransmits, 0);
            let active = owner.active.as_ref().unwrap();
            assert!(active.outcome.is_none());
            assert!(!owner.route_vetoed(active.id));
            time.advance(Duration::from_millis(remaining));
            owner.turn();
            assert_eq!(owner.take().unwrap().unwrap_err(), crate::CallError::Stale);
        });
    }
}

#[test]
fn interrupted_resend_does_not_repeat_after_the_borrow_ends() {
    both_counts(|owner, time, frames, _, _| {
        borrowed_call(owner, time, frames);
        crate::owner::tests::select_resend(owner, b"read", Duration::from_secs(60));
        owner.turn();
        let before = owner.io.writes().len();
        time.advance(Duration::from_secs(1));
        owner
            .io
            .send_result(crate::Io::Error(std::io::ErrorKind::Interrupted));
        let elapsed = time.clone();
        owner
            .io
            .after_next_send(move || elapsed.advance(Duration::from_secs(2)));
        owner.turn();
        assert_eq!(owner.io.writes().len(), before + 1);
        assert_eq!(owner.outgoing_counts().request_retransmits, 1);
        owner.turn();
        assert_eq!(owner.take().unwrap().unwrap_err(), crate::CallError::Stale);
        assert_eq!(owner.io.writes().len(), before + 1);
    });
}
