// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Exhaustive traces of the public route state and byte account.

use core::net::{IpAddr, SocketAddr};
use ironafs_budget::Account;
use ironafs_cache::proof::{CacheCell, Fence, LinkIdentity, TicketIdentity};
use ironafs_cache::routes::{
    Address, Entry, FileRouteLink, IdentityCheck, LiveRoute, LocationCall, Replies, Request,
    RequestMode, RouteError, RouteKey, RouteLink, RouteScope, RouteValues, Routes, SiteIdentity,
};
use ironafs_proto::{ServerUuid, VolumeId};
use ironafs_test_support::Exhaustive;
use ironafs_time::{AwakeInstant, BootDeadline, BootInstant, Doubt, Stamp, WallTime};
use ironafs_vfs::{BindingId, ContextId, CredentialGeneration, VfsError};

const SECOND: u64 = 1_000_000_000;
const PEER: SocketAddr = SocketAddr::new(IpAddr::V4(core::net::Ipv4Addr::new(192, 0, 2, 2)), 7000);
const SITE: ServerUuid = ServerUuid([1; 16]);
const NAME: &str = "root";
const OWNER: u64 = 1;
const FRESH: usize = 64;

fn stamp(seconds: u64) -> Stamp {
    Stamp {
        boot: BootInstant::from_nanos(seconds * SECOND),
        awake: AwakeInstant::from_nanos(seconds * SECOND),
        wall: WallTime::UNIX_EPOCH,
        doubt: Doubt { boot: 0, awake: 0 },
        episodes: 0,
    }
}

fn deadline(seconds: u64) -> BootDeadline {
    BootDeadline::at(stamp(seconds).boot)
}

fn live() -> LiveRoute {
    let link = |connection| RouteLink {
        identity: LinkIdentity {
            connection,
            permit: connection,
            peer: connection,
        },
        expires: deadline(500),
    };
    LiveRoute {
        sample: Some(stamp(5)),
        scope: RouteScope {
            context: ContextId(1),
            credential: CredentialGeneration(2),
            binding: BindingId(3),
            cell: CacheCell {
                cell: 4,
                protocol: 5,
                configuration: [6; 16],
            },
            security: 7,
        },
        owner: OWNER,
        endpoint: 1,
        network: 1,
        fence: Fence {
            count: 1,
            period: 1,
        },
        location: Some(link(10)),
        file: Some(FileRouteLink {
            link: link(20),
            server: SITE,
            peer: PEER,
        }),
    }
}

fn key(scope: RouteScope) -> RouteKey<'static> {
    RouteKey { scope, name: NAME }
}

fn replies(live: &LiveRoute, sent: Stamp, id: u64) -> Replies<'static> {
    let key = key(live.scope);
    let call = |call| LocationCall {
        ticket: TicketIdentity {
            owner: OWNER,
            endpoint: live.endpoint,
            link: live.location.unwrap().identity,
            call,
        },
        network: live.network,
        first_sent: Some(sent),
    };
    Replies {
        entry: Entry {
            key,
            call: call(id),
            values: RouteValues::checked(VolumeId(1), 101, Some(SITE)),
            site: Some(0),
            releasing: false,
        },
        address: Some(Address {
            call: call(id + 1),
            entry_call: id,
            site: SiteIdentity {
                key,
                volume: VolumeId(1),
                server: SITE,
            },
            returned: SITE,
            peer: PEER,
        }),
        file: live.file,
        check: IdentityCheck::new(false),
    }
}

#[derive(Clone, Copy, Debug)]
enum Step {
    Stage,
    Send,
    Settle,
    Borrow,
    Network,
    SampleFault,
    LocationLoss,
    FileLoss,
    Closing,
    Advance,
    Cancel,
}

const STEPS: &[Step] = &[
    Step::Stage,
    Step::Send,
    Step::Settle,
    Step::Borrow,
    Step::Network,
    Step::SampleFault,
    Step::LocationLoss,
    Step::FileLoss,
    Step::Closing,
    Step::Advance,
    Step::Cancel,
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Slot {
    Empty,
    Live,
    Ended,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Qualification {
    Idle,
    Staged,
    Fresh,
    Retaining,
}

#[derive(Debug)]
struct Model {
    slot: Slot,
    qualification: Qualification,
    borrowed: bool,
    defeated: bool,
    closing: bool,
}

impl Model {
    fn check(&self, sampled: bool) -> Result<(), VfsError> {
        if !sampled {
            Err(VfsError::TimedOut)
        } else if self.closing {
            Err(VfsError::Interrupted)
        } else if self.defeated {
            Err(VfsError::Stale)
        } else {
            Ok(())
        }
    }

    fn sent(&self) -> bool {
        matches!(
            self.qualification,
            Qualification::Fresh | Qualification::Retaining
        )
    }

    fn staged(&self) -> bool {
        matches!(
            self.qualification,
            Qualification::Staged | Qualification::Retaining
        )
    }

    fn cancel(&mut self) {
        self.qualification = Qualification::Idle;
    }

    fn fence(&mut self, fresh: bool) {
        self.defeated |= fresh && self.sent();
        if self.slot == Slot::Live {
            self.slot = Slot::Ended;
            self.defeated |= self.borrowed;
        }
        if self.defeated {
            self.cancel();
        }
    }

    fn bytes(&self) -> usize {
        FRESH + usize::from(self.staged()) * 240 + usize::from(self.slot != Slot::Empty) * 240
    }
}

#[track_caller]
fn settle(
    request: &mut Request<'_, '_, '_, 1>,
    model: &mut Model,
    state: &LiveRoute,
    input: &Replies<'static>,
    deadline: BootDeadline,
) {
    let valid = model.check(state.sample.is_some());
    let timely = state.sample.is_some_and(|now| {
        now.boot.as_nanos() - input.entry.call.first_sent.unwrap().boot.as_nanos() < 30 * SECOND
    });
    let keep = model.qualification == Qualification::Retaining
        && !model.borrowed
        && state.file.is_some()
        && timely;
    assert_eq!(
        request.check_entry(&input.entry, input.check, state, deadline),
        valid.map_err(RouteError::Request)
    );
    assert_eq!(
        request.admit(input, state, deadline),
        valid.map(|()| keep).map_err(RouteError::Request)
    );
    if keep && valid.is_ok() {
        model.slot = Slot::Live;
    }
    model.cancel();
}

#[track_caller]
fn exercise(
    step: Step,
    tick: u64,
    routes: &mut Routes<'_, '_, 1>,
    model: &mut Model,
    state: &mut LiveRoute,
    evidence: &mut Option<Replies<'static>>,
) {
    let key = key(state.scope);
    let deadline = deadline(300);
    match step {
        Step::Stage => {
            let allowed =
                model.qualification == Qualification::Idle && !model.defeated && !model.closing;
            assert_eq!(routes.request().unwrap().stage(), allowed);
            if allowed {
                model.qualification = Qualification::Staged;
            }
        }
        Step::Send => {
            if let (true, None, Some(_), Some(now)) = (
                model.check(state.sample.is_some()).is_ok(),
                evidence.as_ref(),
                state.location,
                state.sample,
            ) {
                let input = replies(state, now, tick * 2 + 10);
                let mut request = routes.request().unwrap();
                assert_eq!(
                    request
                        .first_send(key, &input.entry.call)
                        .unwrap()
                        .is_some(),
                    model.staged()
                );
                model.qualification = if model.staged() {
                    Qualification::Retaining
                } else {
                    Qualification::Fresh
                };
                *evidence = Some(input);
            }
        }
        Step::Settle => {
            if let Some(input) = evidence.take() {
                let mut request = routes.request().unwrap();
                settle(&mut request, model, state, &input, deadline);
            }
        }
        Step::Borrow => {
            let expected = model
                .check(state.sample.is_some())
                .map(|()| model.slot == Slot::Live);
            assert_eq!(
                routes
                    .request()
                    .unwrap()
                    .select(key, IdentityCheck::new(false), state, deadline)
                    .map(|serial| serial.is_some()),
                expected.map_err(RouteError::Request)
            );
            model.borrowed |= expected == Ok(true);
            if model.slot == Slot::Ended {
                model.slot = Slot::Empty;
            }
        }
        Step::Network => {
            state.network += 1;
            model.fence(true);
            *evidence = None;
        }
        Step::SampleFault => {
            state.sample = None;
            model.fence(true);
            *evidence = None;
        }
        Step::LocationLoss | Step::FileLoss => {
            let location = matches!(step, Step::LocationLoss);
            if location {
                state.location = None;
                *evidence = None;
            } else {
                state.file = None;
            }
            routes.retire_link(if location { 10 } else { 20 });
            model.fence(location);
            model.slot = Slot::Empty;
        }
        Step::Closing => {
            routes.close();
            model.closing = true;
            model.slot = Slot::Empty;
            model.cancel();
            *evidence = None;
        }
        Step::Advance => {
            if let Some(now) = &mut state.sample {
                *now = stamp(now.boot.as_nanos() / SECOND + 40);
                model.fence(false);
            }
        }
        Step::Cancel => {
            routes.request().unwrap().cancel_candidate();
            model.cancel();
            *evidence = None;
        }
    }
}

fn check_trace(initial_pair: bool, steps: [Step; 4]) {
    let account = Account::new(4096);
    let mut state = live();
    let key = key(state.scope);
    let mut routes =
        Routes::<1>::new(&account, key.scope, &[NAME], OWNER, PEER, deadline(400)).unwrap();
    assert_eq!(account.reserved(), 0);
    routes
        .begin_request(account.reserve(FRESH).unwrap(), RequestMode::Serving)
        .unwrap();
    if initial_pair {
        let input = replies(&state, stamp(1), 1);
        let mut request = routes.request().unwrap();
        assert!(request.stage());
        assert!(
            request
                .first_send(key, &input.entry.call)
                .unwrap()
                .is_some()
        );
        assert_eq!(request.admit(&input, &state, deadline(300)), Ok(true));
        let fresh = routes.finish_request().unwrap();
        routes.begin_request(fresh, RequestMode::Serving).unwrap();
    }
    assert!(
        routes
            .request()
            .unwrap()
            .check(&state, deadline(300))
            .is_ok()
    );
    let mut model = Model {
        slot: if initial_pair {
            Slot::Live
        } else {
            Slot::Empty
        },
        qualification: Qualification::Idle,
        borrowed: false,
        defeated: false,
        closing: false,
    };
    let mut evidence = None;
    for (tick, step) in (0..).zip(steps) {
        exercise(
            step,
            tick,
            &mut routes,
            &mut model,
            &mut state,
            &mut evidence,
        );
        assert_eq!(
            routes
                .request()
                .unwrap()
                .check(&state, deadline(300))
                .map(|_| ()),
            model.check(state.sample.is_some())
        );
        assert_eq!(account.reserved(), model.bytes());
        assert_eq!(account.faults(), 0);
    }
    let fresh = routes.finish_request().unwrap();
    assert_eq!(fresh.bytes(), FRESH);
    assert!(matches!(routes.request(), Err(VfsError::Stale)));
    model.cancel();
    assert_eq!(account.reserved(), model.bytes());
    model.defeated = false;
    let expected = model
        .check(state.sample.is_some())
        .map(|()| model.slot == Slot::Live);
    routes.begin_request(fresh, RequestMode::Serving).unwrap();
    let mut next = routes.request().unwrap();
    assert_eq!(
        next.select(key, IdentityCheck::new(false), &state, deadline(300))
            .map(|serial| serial.is_some()),
        expected.map_err(RouteError::Request)
    );
    let fresh = routes.finish_request().unwrap();
    drop(routes);
    drop(fresh);
    assert_eq!(account.reserved(), 0);
    assert_eq!(account.faults(), 0);
}

#[test]
fn bounded_route_lifecycle_matches_the_charge_model() {
    Exhaustive::new("route lifecycle", 29_282).check(
        |source| {
            (
                source.bool(),
                core::array::from_fn(|_| STEPS[source.usize_in(0..=STEPS.len() - 1)]),
            )
        },
        |(initial_pair, steps)| check_trace(*initial_pair, *steps),
    );
}
