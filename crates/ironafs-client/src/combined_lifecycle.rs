// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Lifecycle cases for the assembled client and cache test target.
#![cfg(test)]

mod qualification;

use std::{sync::Arc, time::Duration};

use ironafs_cache::directory::CombinedDirectories;
use ironafs_test_support::{Flag, SeededRng};
use ironafs_time::Clock;
use ironafs_vfs::{
    Attestation, BindingId, Envelope, Extensions, HandleId, Mint, Reply, RequestId, VfsError,
};

use crate::{
    HandleKind, HeldReply, IdleStep, IdleWaitFailure, MountEvents, MountRequest, MountRunner,
    Owner, OwnerStop, SettledReply, WaitMount,
    owner::prepared::{
        TrialFixture, crossing_entries,
        fixture::{
            self,
            crossing::{FRESH, NAMES, RX_LIVE_SLOT, trial_config},
        },
        queue_location, queue_plain_location, queue_start,
        script::{Script, Time},
    },
};

const BINDING: BindingId = BindingId(5);
const STORE_BYTES: usize = size_of::<CombinedDirectories<'static>>() + 230_400;
// The first two live links grow the table from one slot to two.
const LINK_BYTES: usize = 2 * RX_LIVE_SLOT;
const RAW_LOCATION: [u32; 197] = [7; 197];

fn start<'a, 'owner>(
    fixture: &TrialFixture,
    owner: &'a mut Owner<'owner, Script>,
    names: &'owner [&'owner str],
    permitted_uid: u32,
    random: &'a SeededRng,
    cancel: Arc<Flag>,
) -> Result<MountRunner<'a, 'owner, Script>, VfsError> {
    let mut config = trial_config(fixture.frames.name, BINDING);
    config.permitted_uid = permitted_uid;
    if let Ok(name) = names.try_into() {
        MountRunner::start_combined(owner, config, name, (17, 11), Mint::new(), random, cancel)
    } else {
        MountRunner::start_trial::<true>(
            owner,
            config,
            names,
            (17, 11),
            Mint::new(),
            random,
            cancel,
        )
    }
}

fn started<'a, 'owner>(
    fixture: &TrialFixture,
    owner: &'a mut Owner<'owner, Script>,
    random: &'a SeededRng,
) -> MountRunner<'a, 'owner, Script> {
    started_with_cancel(fixture, owner, random, Arc::new(Flag::default()))
}

fn started_with_cancel<'a, 'owner>(
    fixture: &TrialFixture,
    owner: &'a mut Owner<'owner, Script>,
    random: &'a SeededRng,
    cancel: Arc<Flag>,
) -> MountRunner<'a, 'owner, Script> {
    queue_start(&fixture.io, &fixture.frames, 1, &fixture.frames.replies[2]);
    start(fixture, owner, &NAMES[..1], 1000, random, cancel).unwrap()
}

fn script_counted_samples(time: &Time) -> ironafs_time::BootInstant {
    let before = time.sample().unwrap().boot;
    time.samples([Some(Duration::from_nanos(1)), Some(Duration::from_nanos(2))]);
    before
}

fn assert_sample_elapsed(time: &Time, before: ironafs_time::BootInstant, nanos: u64) {
    assert_eq!(
        time.sample().unwrap().boot.checked_duration_since(before),
        Some(Duration::from_nanos(nanos))
    );
}

fn queue_status(fixture: &TrialFixture, vl: u32, file: u32) {
    queue_plain_location(fixture, vl);
    fixture.frames.queue(&fixture.io, 2, file);
}

fn status(mount: &mut MountRunner<'_, '_, Script>, id: u64) -> Result<Reply, VfsError> {
    answer(mount, id, |caller, node| MountRequest::GetAttributes {
        caller,
        node,
    })
}

fn answer(
    mount: &mut MountRunner<'_, '_, Script>,
    id: u64,
    operation: impl for<'call> FnOnce(
        &'call ironafs_vfs::CallerCap,
        ironafs_vfs::NodeId,
    ) -> MountRequest<'call>,
) -> Result<Reply, VfsError> {
    let ingress = mount.arrive(RequestId(id)).unwrap();
    let caller = mount.attest(Attestation::FuseUid { uid: 1000 }).unwrap();
    mount
        .answer(
            &Envelope {
                binding: BINDING,
                ingress,
                extensions: Extensions::new(),
            },
            operation(&caller, mount.root()),
        )
        .outcome
}

fn procedures(fixture: &TrialFixture) -> Vec<u32> {
    fixture::procedures_on_wire(&fixture.io)
}

fn reserve_optional_room(fixture: &TrialFixture) -> ironafs_budget::Reservation<'_> {
    fixture
        .account
        .reserve(fixture.account.ceiling() - fixture.account.reserved() - FRESH)
        .unwrap()
}

#[test]
fn startup_guards_fresh_room_before_funding_the_combined_store() {
    let fixture = TrialFixture::new();
    let mut owner = fixture.trial_owner();
    let random = SeededRng::new(42);
    let base = fixture.account.reserved();
    for (names, uid) in [(NAMES, 1000), (&NAMES[..1], 0)] {
        assert_eq!(
            start(
                &fixture,
                &mut owner,
                names,
                uid,
                &random,
                Arc::new(Flag::default())
            )
            .unwrap_err(),
            VfsError::OutOfRange
        );
        assert!(procedures(&fixture).is_empty());
        assert!(!owner.has_trial());
    }
    let pressure = fixture
        .account
        .reserve(fixture.account.ceiling() - base - LINK_BYTES - (FRESH - 1))
        .unwrap();
    let reserved = fixture.account.reserved();
    queue_start(&fixture.io, &fixture.frames, 1, &fixture.frames.replies[2]);
    assert_eq!(
        start(
            &fixture,
            &mut owner,
            &NAMES[..1],
            1000,
            &random,
            Arc::new(Flag::default())
        )
        .unwrap_err(),
        VfsError::Busy
    );
    assert_eq!(procedures(&fixture), [527, 533, 132]);
    assert!(!owner.has_trial());
    assert!(owner.closing_clean());
    assert_eq!(fixture.account.reserved(), reserved + LINK_BYTES);
    drop(pressure);
    assert_eq!(fixture.account.reserved(), base + LINK_BYTES);

    let fixture = TrialFixture::new();
    let mut owner = fixture.trial_owner();
    let base = fixture.account.reserved();
    let minimum = size_of::<CombinedDirectories<'static>>() + 51_200;
    let pressure = fixture
        .account
        .reserve(fixture.account.ceiling() - base - LINK_BYTES - FRESH - minimum)
        .unwrap();
    let reserved = fixture.account.reserved();
    let mount = started(&fixture, &mut owner, &random);
    assert_eq!(fixture.account.reserved(), reserved + LINK_BYTES + minimum);
    drop(mount);
    assert_eq!(fixture.account.reserved(), reserved + LINK_BYTES);
    drop(pressure);
}

#[test]
fn combined_start_refuses_unusable_owners_and_geometry_before_calls() {
    use crate::owner::prepared::script::UnexpectedCutoff;
    use fixture::crossing::sending_owner;

    for case in [
        "idle",
        "safety",
        "mark",
        "already bound",
        "used before startup",
        "policy",
        "binding name",
        "invalid name",
        "uid",
        "no file endpoint",
        "two file endpoints",
        "file endpoint",
        "location endpoint",
        "endpoint not allowed",
        "context",
        "generation",
        "same peer",
        "port",
    ] {
        let fixture = TrialFixture::new();
        let random = SeededRng::new(42);
        let mut config = trial_config(fixture.frames.name, BINDING);
        let mut names = [NAMES[0]];
        let none = [];
        let mut owner = if case == "idle" {
            sending_owner(fixture.owner(), &fixture.time, &UnexpectedCutoff)
                .with_safety(&fixture.account)
                .unwrap()
        } else if case == "safety" {
            sending_owner(fixture.owner(), &fixture.time, &UnexpectedCutoff)
                .with_idle_service(Arc::new(Flag::default()))
                .unwrap()
        } else if case == "mark" {
            fixture
                .owner()
                .with_idle_service(Arc::new(Flag::default()))
                .unwrap()
                .with_safety(&fixture.account)
                .unwrap()
        } else {
            fixture.trial_owner()
        };
        match case {
            "already bound" => owner
                .bind_routes::<true>(&config, &NAMES[..1], (12, 11))
                .unwrap(),
            "used before startup" => owner.close(crate::Close::Connection(ironafs_rx::ConnId(0))),
            "policy" => owner.close(crate::Close::Policy(None)),
            "binding name" => config.volume = NAMES[1].as_bytes(),
            "invalid name" => {
                config.volume = b"";
                names = [""];
            }
            "uid" => config.permitted_uid = 0,
            "no file endpoint" => config.file_addresses = &[],
            "two file endpoints" => config.file_addresses = &[fixture::FILE, fixture::VL],
            "file endpoint" => config.file_addresses = &[core::net::Ipv4Addr::LOCALHOST],
            "location endpoint" => config.location = core::net::Ipv4Addr::LOCALHOST,
            "endpoint not allowed" => owner = owner.with_allowed_endpoints(&none),
            "context" => config.context = ironafs_vfs::ContextId(2),
            "generation" => config.generation = ironafs_vfs::CredentialGeneration(2),
            "same peer" | "port" => {
                let core::net::SocketAddr::V4(mut location) = fixture::endpoint(0).0.0 else {
                    panic!("the fixture uses IPv4");
                };
                let file = if case == "same peer" {
                    config.file_addresses = &[fixture::VL];
                    location
                } else {
                    location.set_port(0);
                    let core::net::SocketAddr::V4(file) = fixture::endpoint(2).0.0 else {
                        panic!("the fixture uses IPv4");
                    };
                    file
                };
                let now = fixture.time.sample().unwrap();
                owner = owner.with_send_limit(
                    crate::SendLimit::new(
                        location,
                        file,
                        now.boot.checked_add(Duration::from_secs(30)).unwrap(),
                        now.boot.checked_add(Duration::from_secs(50)).unwrap(),
                        now,
                        &UnexpectedCutoff,
                    )
                    .unwrap(),
                );
            }
            _ => {}
        }
        let result = MountRunner::start_combined(
            &mut owner,
            config,
            &names,
            (17, 11),
            Mint::new(),
            &random,
            Arc::new(Flag::default()),
        );
        assert_eq!(
            result.unwrap_err(),
            if matches!(case, "already bound" | "policy") {
                VfsError::Stale
            } else {
                VfsError::OutOfRange
            },
            "{case}",
        );
        assert!(fixture.io.writes().is_empty(), "{case}");
    }
}

#[test]
fn serving_funds_fresh_work_and_returns_its_receipt_at_end() {
    let fixture = TrialFixture::new();
    let mut owner = fixture.trial_owner();
    let random = SeededRng::new(42);
    let base = fixture.account.reserved();
    let mut mount = started(&fixture, &mut owner, &random);
    let resting = fixture.account.reserved();
    assert_eq!(resting, base + LINK_BYTES + STORE_BYTES);
    let pressure = fixture
        .account
        .reserve(fixture.account.ceiling() - resting - (FRESH - 1))
        .unwrap();
    let reserved = fixture.account.reserved();
    assert_eq!(status(&mut mount, 1).unwrap_err(), VfsError::Busy);
    assert_eq!(procedures(&fixture), [527, 533, 132]);
    mount.check(HeldReply::Answer).unwrap();
    mount.settle(SettledReply::Accepted { entries: 0 });
    let before = script_counted_samples(&fixture.time);
    assert!(!mount.end());
    assert_sample_elapsed(&fixture.time, before, 1);
    fixture.time.clear();
    assert_eq!(fixture.account.reserved(), reserved);
    drop(pressure);
    let pressure = reserve_optional_room(&fixture);
    let resting = fixture.account.reserved();
    for (id, vl, file) in [(2, 3, 2), (3, 5, 3)] {
        queue_status(&fixture, vl, file);
        assert!(matches!(status(&mut mount, id), Ok(Reply::Attributes(_))));
        assert_eq!(fixture.account.reserved(), resting + FRESH);
        mount.check(HeldReply::Answer).unwrap();
        mount.settle(SettledReply::Accepted { entries: 0 });
        assert_eq!(fixture.account.reserved(), resting + FRESH);
        assert!(mount.test_owner().test_combined_location(None));
        let before = script_counted_samples(&fixture.time);
        assert!(!mount.end());
        assert_sample_elapsed(&fixture.time, before, 3);
        assert_eq!(fixture.account.reserved(), resting);
        assert!(!mount.test_owner().test_combined_location(None));
    }
    assert_eq!(
        procedures(&fixture),
        [527, 533, 132, 527, 533, 132, 527, 533, 132]
    );
    drop(mount);
    drop(pressure);
    assert_eq!(fixture.account.reserved(), base + LINK_BYTES);
}

#[test]
fn combined_fresh_overflow_is_out_of_range_at_start_and_at_begin() {
    for during_start in [true, false] {
        let fixture = TrialFixture::with_room(usize::MAX);
        let mut owner = fixture.trial_owner();
        let random = SeededRng::new(42);
        let pressure = |links: usize| {
            fixture
                .account
                .reserve(usize::MAX - fixture.account.reserved() - links - (FRESH - 1))
                .unwrap()
        };
        if during_start {
            let _pressure = pressure(LINK_BYTES);
            let before = fixture.account.reserved();
            queue_start(&fixture.io, &fixture.frames, 1, &fixture.frames.replies[2]);
            assert_eq!(
                start(
                    &fixture,
                    &mut owner,
                    &NAMES[..1],
                    1000,
                    &random,
                    Arc::new(Flag::default())
                )
                .unwrap_err(),
                VfsError::OutOfRange
            );
            assert!(owner.closing_clean());
            assert_eq!(fixture.account.reserved(), before + LINK_BYTES);
        } else {
            let mut mount = started(&fixture, &mut owner, &random);
            let _pressure = pressure(0);
            let before = fixture.account.reserved();
            assert_eq!(status(&mut mount, 1).unwrap_err(), VfsError::OutOfRange);
            assert_eq!(fixture.account.reserved(), before);
            mount.check(HeldReply::Answer).unwrap();
            mount.settle(SettledReply::Accepted { entries: 0 });
            assert!(!mount.end());
        }
        assert_eq!(procedures(&fixture), [527, 533, 132]);
    }
}

#[test]
fn discard_and_drop_return_receipts_without_sampling() {
    let wrong_handle = Mint::new().handle(BINDING, HandleId(17), 23);
    for discard in [
        "forget",
        "release",
        "drop and turn",
        "drop and close",
        "drop and ingress",
        "drop and close link",
    ] {
        let fixture = TrialFixture::new();
        let mut owner = fixture.trial_owner();
        let random = SeededRng::new(42);
        let base = fixture.account.reserved();
        let mut mount = started(&fixture, &mut owner, &random);
        let pressure = reserve_optional_room(&fixture);
        let resting = fixture.account.reserved();
        queue_status(&fixture, 3, 2);
        assert!(status(&mut mount, 1).is_ok());
        assert_eq!(fixture.account.reserved(), resting + FRESH);
        let file = mount.test_owner().test_defer_file_retirement(None);
        let before = script_counted_samples(&fixture.time);
        match discard {
            "forget" => mount.forget(mount.root(), 0),
            "release" => mount
                .release(HandleKind::Directory, mount.root(), &wrong_handle)
                .unwrap(),
            _ => {
                drop(mount);
                drop(pressure);
                assert_sample_elapsed(&fixture.time, before, 1);
                assert_eq!(fixture.account.reserved(), base + LINK_BYTES);
                assert!(!owner.has_trial());
                assert!(owner.test_has_deferred_retirement());
                assert!(owner.test_link_is_open(file));
                match discard {
                    "drop and turn" => {
                        owner.turn();
                    }
                    "drop and ingress" => {
                        owner
                            .mount_ingress(
                                RequestId(2),
                                Arc::new(Flag::default()),
                                Duration::from_secs(1),
                            )
                            .unwrap();
                    }
                    "drop and close link" => owner.close(crate::Close::Connection(file)),
                    _ => {
                        owner.close(crate::Close::Shutdown);
                        owner.finish_close();
                    }
                }
                assert!(!owner.test_has_deferred_retirement(), "{discard}");
                assert!(!owner.test_link_is_open(file), "{discard}");
                if discard != "drop and close" {
                    let next =
                        crate::owner::prepared::script::open(&mut owner, crate::Server::File);
                    assert_ne!(next, file);
                    owner.test_defer_file_retirement(Some(next));
                    owner.turn();
                    assert!(owner.test_link_is_open(next), "{discard}: independent link");
                    assert!(
                        owner.test_has_deferred_retirement(),
                        "{discard}: independent retirement"
                    );
                }
                continue;
            }
        }
        assert_sample_elapsed(&fixture.time, before, 1);
        assert_eq!(fixture.account.reserved(), resting);
        assert!(mount.test_owner().test_has_deferred_retirement());
        mount.turn();
        assert!(!mount.test_owner().test_has_deferred_retirement());
    }
}

#[test]
fn idle_wait_preserves_readiness_and_stop_closes_once() {
    for supported in [false, true] {
        let fixture = TrialFixture::new();
        let mut owner = fixture.trial_owner();
        let random = SeededRng::new(42);
        let base = fixture.account.reserved();
        let mut mount = started(&fixture, &mut owner, &random);
        if supported {
            assert!(
                mount
                    .test_owner()
                    .test_combined_location(Some(&RAW_LOCATION))
            );
            fixture.io.push_mount_wait(Ok(WaitMount::TimedOut));
            fixture.io.push_mount_wait(Ok(WaitMount::Ready {
                device: MountEvents::default(),
                udp: MountEvents {
                    readable: true,
                    ..MountEvents::default()
                },
                stop_byte: false,
            }));
            fixture.io.push_mount_wait(Ok(WaitMount::Ready {
                device: MountEvents {
                    readable: true,
                    ..MountEvents::default()
                },
                udp: MountEvents::default(),
                stop_byte: false,
            }));
            assert_eq!(mount.idle_step(false), IdleStep::TurnAgain);
            assert!(!mount.test_owner().test_combined_location(None));
            assert_eq!(mount.idle_step(false), IdleStep::TurnAgain);
            assert_eq!(mount.idle_step(true), IdleStep::TurnAgain);
            assert_eq!(mount.idle_step(false), IdleStep::ReadDevice);
            assert!(
                mount
                    .test_owner()
                    .test_combined_location(Some(&RAW_LOCATION))
            );
        } else {
            assert_eq!(
                mount.idle_step(false),
                IdleStep::Failed(IdleWaitFailure::Unsupported)
            );
        }
        let before = procedures(&fixture);
        let stopped = mount.stop(OwnerStop::Signal, |_| {});
        assert!(!mount.test_owner().test_combined_location(None));
        assert_eq!(
            mount.stop(OwnerStop::Signal, |_| panic!("second transport close")),
            stopped
        );
        assert_eq!(procedures(&fixture), before);
        drop(mount);
        assert_eq!(fixture.account.reserved(), base + LINK_BYTES);
        assert!(!owner.has_trial());
    }
}
