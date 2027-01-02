// SPDX-FileCopyrightText: 2027 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Fresh LOOKUP image authority through the original answer and its write.

use ironafs_proto::{DataVersion, FileId, Operation, Uniquifier, Vnode, VolumeId};
use ironafs_time::BootInstant;
use ironafs_vfs::Name;

use super::*;
use crate::owner::promise::Reply as Promise;
use fixture::{STATUS_START, data_body, status_body};

const ROOT: FileId = FileId {
    volume: VolumeId(VOLUME),
    vnode: Vnode(1),
    uniquifier: Uniquifier(1),
};
pub(super) const VERSION: u32 = 21;

pub(super) fn root_directory(fixture: &TrialFixture) -> ironafs_proto::directory::Directory {
    ironafs_proto::directory::Directory::decode(
        &fixture.frames.replies[3][8..STATUS_START], ROOT, true,
    ).unwrap()
}

pub(super) fn offers(
    handed: BootInstant,
    first: u64,
    version: u32,
    span: Duration,
) -> Vec<Promise> {
    [(first, false), (first + 1, true)]
        .into_iter()
        .flat_map(|(call, data)| {
            [Operation::Lookup, Operation::ReadDirectory].map(|operation| Promise {
                call,
                handed,
                file: ROOT,
                version: DataVersion(u64::from(version)),
                operation,
                data,
                span,
            })
        })
        .collect()
}

pub(super) fn supply(
    fixture: &TrialFixture,
    mount: &mut MountRunner<'_, '_, Script>,
    first: u64,
    version: u32,
    span: Duration,
) {
    let handed = fixture.time.sample().unwrap().boot;
    mount.test_owner().test_supply_promises(
        crate::combined_model::model_promise,
        offers(handed, first, version, span),
    );
}

pub(super) fn parent_status(fixture: &TrialFixture, version: u32, rights: [u32; 2]) -> Vec<u8> {
    let mut status = status_body(&fixture.frames, 2, 2048, rights);
    patch(&mut status, 16, version);
    status
}

pub(super) fn queue_parent(fixture: &TrialFixture, first: u32, status: &[u8], bytes: &[u8]) {
    file_replies(fixture, first, &[status, &data_body(bytes, status)]);
}

pub(super) fn lookup(
    mount: &mut MountRunner<'_, '_, Script>,
    id: u64,
    name: &[u8],
) -> Result<Reply, VfsError> {
    lookup_at(mount, id, mount.root(), name)
}

pub(super) fn lookup_at(
    mount: &mut MountRunner<'_, '_, Script>,
    id: u64,
    parent: ironafs_vfs::NodeId,
    name: &[u8],
) -> Result<Reply, VfsError> {
    answer(mount, id, |caller, _| MountRequest::Lookup {
        caller,
        parent,
        name: Name::new(name).unwrap(),
    })
}

pub(super) fn state(
    mount: &mut MountRunner<'_, '_, Script>,
) -> (Vec<(u64, bool)>, Option<(usize, bool)>) {
    mount
        .test_owner()
        .test_with_combined_store(|directories, _, _, _, _| {
            let (images, staged) = directories.directories().test_lookup_fill();
            (
                images
                    .into_iter()
                    .map(|(status, _, other)| (status.version.0, other))
                    .collect(),
                staged,
            )
        })
        .unwrap()
}

#[test]
fn only_an_accepted_original_lookup_installs_the_claimed_parent() {
    for event in [
        "entry",
        "absence",
        "expiry after claim",
        "lost",
        "replaced",
        "bad delivery",
        "child abort",
        "child kind",
        "second arrival",
        "cancelled",
        "crossed",
        "stopped",
    ] {
        let fixture = TrialFixture::new();
        let mut owner = fixture.trial_owner();
        let random = SeededRng::new(42);
        let cancel = Arc::new(Flag::default());
        let base = fixture.account.reserved();
        let mut mount = started_with_cancel(&fixture, &mut owner, &random, cancel.clone());
        routing::warm(&fixture, &mut mount);
        let pressure = reserve_optional_room(&fixture);
        let resting = fixture.account.reserved();
        supply(&fixture, &mut mount, 1, VERSION, Duration::from_secs(12));
        let parent = parent_status(&fixture, VERSION, [8; 2]);
        queue_parent(
            &fixture,
            3,
            &parent,
            &fixture.frames.replies[3][8..STATUS_START],
        );
        if event == "entry" {
            queue_body(
                &fixture.io,
                5,
                endpoint(2),
                &status_body(&fixture.frames, 1, 4, [0; 2]),
            );
            assert!(matches!(
                lookup(&mut mount, 2, b"small.txt"),
                Ok(Reply::Entry(_))
            ));
        } else if event == "child abort" {
            routing::queue_abort(&fixture, 5);
            assert_eq!(
                lookup(&mut mount, 2, b"small.txt").unwrap_err(),
                VfsError::Protocol
            );
        } else if event == "child kind" {
            queue_body(
                &fixture.io,
                5,
                endpoint(2),
                &status_body(&fixture.frames, 99, 4, [0; 2]),
            );
            assert_eq!(
                lookup(&mut mount, 2, b"small.txt").unwrap_err(),
                VfsError::NotSupported
            );
        } else {
            assert_eq!(
                lookup(&mut mount, 2, b"absent").unwrap_err(),
                VfsError::NotFound
            );
        }
        assert_eq!(
            fixture.account.reserved(),
            fixture.account.ceiling(),
            "{event}"
        );
        assert_eq!(
            state(&mut mount),
            (
                vec![],
                if event.starts_with("child") {
                    None
                } else {
                    Some((5, false))
                }
            ),
            "{event}"
        );

        match event {
            "second arrival" => {
                assert_eq!(mount.arrive(RequestId(3)).unwrap_err(), VfsError::Busy);
                assert_eq!(state(&mut mount), (vec![], None));
                assert_eq!(fixture.account.reserved(), resting);
            }
            "stopped" => {
                assert_eq!(
                    mount.stop(OwnerStop::Signal, |_| {}).cause,
                    Some(OwnerStop::Signal)
                );
                assert!(mount.check(HeldReply::Answer).is_err());
            }
            _ => {
                let held = if event == "replaced" {
                    HeldReply::Error
                } else {
                    HeldReply::Answer
                };
                let verdict = match event {
                    "cancelled" => {
                        cancel.fire();
                        Err(VfsError::Interrupted)
                    }
                    "crossed" => {
                        fixture.io.read(fixture::suspect());
                        Err(VfsError::Stale)
                    }
                    _ => Ok(()),
                };
                assert_eq!(mount.check(held), verdict, "{event}");
                let after_check = match event {
                    "entry" | "absence" | "expiry after claim" | "lost" | "bad delivery" => {
                        Some((5, true))
                    }
                    _ => None,
                };
                assert_eq!(state(&mut mount), (vec![], after_check), "{event}");
                if after_check.is_some() {
                    assert_eq!(fixture.account.reserved(), fixture.account.ceiling());
                }
                let before_write = (event == "expiry after claim").then(|| {
                    fixture.time.advance(Duration::from_secs(12));
                    script_counted_samples(&fixture.time)
                });
                mount.settle(match event {
                    "entry" | "absence" | "expiry after claim" | "child abort" | "child kind" => {
                        SettledReply::Accepted { entries: 0 }
                    }
                    "bad delivery" => SettledReply::Accepted { entries: 1 },
                    _ => SettledReply::NotAccepted,
                });
                if let Some(before) = before_write {
                    assert_sample_elapsed(&fixture.time, before, 1);
                }
                let installed = if matches!(event, "entry" | "absence" | "expiry after claim") {
                    vec![(u64::from(VERSION), true)]
                } else {
                    vec![]
                };
                assert_eq!(state(&mut mount), (installed, None), "{event}");
                mount.end();
                assert_eq!(fixture.account.reserved(), resting, "{event}");
            }
        }
        drop(mount);
        drop(pressure);
        assert_eq!(fixture.account.reserved(), base + LINK_BYTES, "{event}");
    }
}

#[test]
fn absent_mismatched_or_expired_promises_leave_the_fresh_lookup_usable() {
    for event in [
        "wire only",
        "wire zeros",
        "wire zero span",
        "wire signed",
        "wire known form",
        "wire below observed range",
        "wire above observed range",
        "wire wrong first word",
        "wire wrong last word",
        "identical with sideband",
        "zero",
        "over range",
        "wrong call",
        "wrong object",
        "wrong stamp",
        "wrong role",
        "wrong version",
        "duplicate",
        "listing only",
        "lookup only",
        "other expired",
        "primary expired",
        "count change",
    ] {
        let fixture = TrialFixture::new();
        let mut owner = fixture.trial_owner();
        let random = SeededRng::new(42);
        let mut mount = started(&fixture, &mut owner, &random);
        routing::warm(&fixture, &mut mount);
        if event == "count change" {
            fixture.io.read(fixture::suspect());
        }
        let handed = fixture.time.sample().unwrap().boot;
        let mut schedule = offers(handed, 1, VERSION, Duration::from_secs(20));
        match event {
            "zero" => schedule[0].span = Duration::ZERO,
            "over range" => schedule[2].span = Duration::from_secs(31),
            "wrong call" => schedule[2].call += 10,
            "wrong object" => schedule[2].file.vnode = Vnode(9),
            "wrong stamp" => schedule[2].handed = BootInstant::from_nanos(handed.as_nanos() + 1),
            "wrong role" => schedule[2].data = false,
            "wrong version" => schedule[2].version = DataVersion(9),
            "duplicate" => schedule.push(schedule[2]),
            "listing only" => schedule.retain(|reply| reply.operation == Operation::ReadDirectory),
            "lookup only" => schedule.retain(|reply| reply.operation == Operation::Lookup),
            "other expired" => schedule[3].span = Duration::from_millis(25),
            "primary expired" => schedule[2].span = Duration::from_millis(25),
            _ => {}
        }
        if !event.starts_with("wire") {
            mount
                .test_owner()
                .test_supply_promises(crate::combined_model::model_promise, schedule);
        }
        let mut parent = parent_status(&fixture, VERSION, [8; 2]);
        let words = match event {
            "wire zeros" => [0; 3],
            "wire zero span" => [1, 0, 2],
            "wire signed" => [1, u32::MAX, 2],
            "wire known form" => [1, 1_802, 2],
            "wire below observed range" => [1, 1_801, 2],
            "wire above observed range" => [1, 14_525, 2],
            "wire wrong first word" => [2, 1_802, 2],
            "wire wrong last word" => [1, 1_802, 1],
            _ => [17, u32::MAX, 30],
        };
        for (offset, word) in [84, 88, 92].into_iter().zip(words) {
            patch(&mut parent, offset, word);
        }
        queue_parent(
            &fixture,
            3,
            &parent,
            &fixture.frames.replies[3][8..STATUS_START],
        );
        assert_eq!(
            lookup(&mut mount, 2, b"absent").unwrap_err(),
            VfsError::NotFound,
            "{event}"
        );
        if event.ends_with("expired") {
            fixture.time.advance(Duration::from_millis(25));
        }
        assert_eq!(mount.check(HeldReply::Answer), Ok(()), "{event}");
        if event == "primary expired" {
            assert_eq!(state(&mut mount), (vec![], None));
        }
        mount.settle(SettledReply::Accepted { entries: 0 });
        let installed = match event {
            "lookup only" | "other expired" => vec![(u64::from(VERSION), false)],
            "identical with sideband" => vec![(u64::from(VERSION), true)],
            _ => vec![],
        };
        assert_eq!(state(&mut mount), (installed, None), "{event}");
        assert_eq!(&procedures(&fixture)[6..], [132, 65537], "{event}");
        assert!(!mount.end());
    }
}

#[test]
fn fresh_comparisons_retire_images_before_decoding_or_denial() {
    for case in ["bytes", "lower denied"] {
        let fixture = TrialFixture::new();
        let mut owner = fixture.trial_owner();
        let random = SeededRng::new(42);
        let mut mount = started(&fixture, &mut owner, &random);
        let parent = parent_status(&fixture, VERSION, [8; 2]);
        queue_plain_location(&fixture, 3);
        let first = fixture.time.sample().unwrap().boot;
        let mut cold = offers(first, 3, VERSION, Duration::from_secs(20));
        for reply in cold.iter_mut().filter(|reply| reply.data) {
            reply.handed = BootInstant::from_nanos(first.as_nanos() + 1_000_000);
        }
        for reply in cold
            .iter_mut()
            .filter(|reply| reply.operation == Operation::Lookup)
        {
            reply.span = Duration::from_millis(25);
        }
        mount
            .test_owner()
            .test_supply_promises(crate::combined_model::model_promise, cold);
        queue_parent(
            &fixture,
            2,
            &parent,
            &fixture.frames.replies[3][8..STATUS_START],
        );
        assert_eq!(
            lookup(&mut mount, 1, b"absent").unwrap_err(),
            VfsError::NotFound
        );
        settle(&mut mount, SettledReply::Accepted { entries: 0 });
        assert_eq!(procedures(&fixture), [527, 533, 132, 527, 533, 132, 65537]);
        assert_eq!(state(&mut mount), (vec![(u64::from(VERSION), true)], None));
        if case == "bytes" {
            fixture.time.advance(Duration::from_millis(25));
            queue_parent(&fixture, 4, &parent, &[0; 2048]);
        } else {
            fixture.io.read(fixture::suspect());
            file_replies(&fixture, 4, &[&parent_status(&fixture, VERSION - 1, [0; 2])]);
        }
        assert_eq!(
            lookup(&mut mount, 2, b"absent").unwrap_err(),
            VfsError::Stale,
            "{case}"
        );
        assert_eq!(state(&mut mount), (vec![], None));
        assert!(!mount.test_owner().test_combined_location(None));
        settle(&mut mount, SettledReply::Accepted { entries: 0 });
    }
}

#[test]
fn a_fresh_replacement_keeps_the_installed_slot_until_its_write_is_accepted() {
    for accepted in [false, true] {
        let fixture = TrialFixture::new();
        let mut owner = fixture.trial_owner();
        let random = SeededRng::new(42);
        let mut mount = started(&fixture, &mut owner, &random);
        routing::warm(&fixture, &mut mount);
        let first = u64::from(VERSION);
        for (attempt, version) in [(0, VERSION), (1, VERSION + 1)] {
            let handed = fixture.time.sample().unwrap().boot;
            let mut promises = offers(handed, 1, version, Duration::from_secs(20));
            if attempt == 0 {
                for reply in promises
                    .iter_mut()
                    .filter(|reply| reply.operation == Operation::Lookup)
                {
                    reply.span = Duration::from_millis(25);
                }
            }
            mount
                .test_owner()
                .test_supply_promises(crate::combined_model::model_promise, promises);
            queue_parent(
                &fixture,
                3 + 2 * attempt,
                &parent_status(&fixture, version, [8; 2]),
                &fixture.frames.replies[3][8..STATUS_START],
            );
            assert_eq!(
                lookup(&mut mount, 2 + u64::from(attempt), b"absent").unwrap_err(),
                VfsError::NotFound
            );
            let installed = if attempt == 0 {
                vec![]
            } else {
                vec![(first, false)]
            };
            assert_eq!(state(&mut mount), (installed.clone(), Some((5, false))));
            assert_eq!(mount.check(HeldReply::Answer), Ok(()));
            assert_eq!(state(&mut mount), (installed, Some((5, true))));
            mount.settle(if attempt == 0 || accepted {
                SettledReply::Accepted { entries: 0 }
            } else {
                SettledReply::NotAccepted
            });
            let installed = vec![if attempt == 1 && !accepted {
                (first, false)
            } else {
                (u64::from(version), true)
            }];
            assert_eq!(state(&mut mount), (installed, None));
            mount.end();
            fixture.time.advance(Duration::from_millis(25));
        }
        assert_eq!(&procedures(&fixture)[6..], [132, 65537, 132, 65537]);
    }
}
