// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Decisions made from fresh, qualified incarnation evidence before file calls.

use super::*;

#[test]
fn location_difference_ends_handle() {
    for (word, new_value) in [(992, VOLUME + 5), (996, VOLUME + 6), (264, 0x1234_5678)] {
        let rig = Rig::new();
        let mut owner = rig.owner();
        let mut mount = rig.mount(&mut owner);
        let dir = rig.open_directory(&mut mount);
        let (status, data) = rig.directory(21);
        rig.queue(&[&status, &data]);
        let old = listing(rig.page(&mut mount, &dir, ROOT, Cookie::START)).entries()[2].next;
        finish(
            &mut mount,
            HeldReply::Answer,
            SettledReply::Accepted { entries: 3 },
        );
        let mut moved = rig.frames.replies[0].clone();
        patch(&mut moved, word, new_value);
        let before = rig.calls().len();
        rig.location(&moved, None);
        let cookie = if word == 996 { old } else { Cookie::START };
        refused(rig.page(&mut mount, &dir, ROOT, cookie), VfsError::Stale);
        finish(&mut mount, HeldReply::Answer, ACCEPTED);
        for cookie in [old, Cookie::START] {
            refused(rig.page(&mut mount, &dir, ROOT, cookie), VfsError::Stale);
            finish(&mut mount, HeldReply::Answer, ACCEPTED);
        }
        let env = rig.arrive(&mut mount);
        refused(
            mount.answer(
                &env,
                MountRequest::GetInformation {
                    handle: &dir,
                    node: ROOT,
                },
            ),
            VfsError::Stale,
        );
        finish(&mut mount, HeldReply::Answer, ACCEPTED);
        assert_eq!(&rig.calls()[before..], &[527]);
        assert_eq!(mount.release(HandleKind::Directory, ROOT, &dir), Ok(()));
    }
}

#[test]
fn known_difference_decides() {
    for changes in [
        [(992, VOLUME + 5), (1008, 0x5000)],
        [(992, 0), (264, 0x1234_5678)],
        [(264, 0x1234_5678), (996, VOLUME + 1)],
    ] {
        let rig = Rig::new();
        let mut owner = rig.owner();
        let mut mount = rig.mount(&mut owner);
        let node = rig.add_file(&mut mount);
        let file = rig.open_file(&mut mount, node);
        let mut changed = rig.frames.replies[0].clone();
        for (word, value) in changes {
            patch(&mut changed, word, value);
        }
        let before = rig.calls().len();
        rig.location(&changed, None);
        refused(rig.read(&mut mount, &file, node, 0, 1), VfsError::Stale);
        finish(&mut mount, HeldReply::Answer, ACCEPTED);
        refused(rig.read(&mut mount, &file, node, 0, 1), VfsError::Stale);
        finish(&mut mount, HeldReply::Answer, ACCEPTED);
        assert_eq!(&rig.calls()[before..], &[527]);
    }
}

#[test]
fn missing_evidence_ends_nothing() {
    for (changes, missing_address, error) in [
        (vec![(992, 0)], false, VfsError::Offline),
        (vec![(996, 0x8000_0000)], false, VfsError::Offline),
        (
            vec![(264, 0x1234_5678), (1008, 0x5000)],
            false,
            VfsError::Offline,
        ),
        (vec![], true, VfsError::Offline),
        (
            vec![(996, VOLUME + 2), (992, 0x8000_0000), (1008, 0x5000)],
            false,
            VfsError::Protocol,
        ),
        (
            vec![(996, VOLUME + 2), (268, 0x10000)],
            false,
            VfsError::Protocol,
        ),
    ] {
        let rig = Rig::new();
        let mut owner = rig.owner();
        let mut mount = rig.mount(&mut owner);
        let dir = rig.open_directory(&mut mount);
        let mut entry = rig.frames.replies[0].clone();
        let mut address = rig.frames.replies[1].clone();
        for (word, value) in changes {
            patch(&mut entry, word, value);
        }
        address[56..60].fill(0);
        let before = rig.calls().len();
        rig.location(&entry, missing_address.then_some(&address));
        refused(rig.page(&mut mount, &dir, ROOT, Cookie::START), error);
        finish(&mut mount, HeldReply::Answer, ACCEPTED);
        assert_eq!(
            &rig.calls()[before..],
            if missing_address {
                &[527, 533][..]
            } else {
                &[527][..]
            }
        );
        if error == VfsError::Protocol {
            rig.vl_connection.set(12);
            rig.vl_call.set(0);
        }
        let (status, data) = rig.directory(21);
        rig.queue(&[&status, &data]);
        assert_eq!(
            listing(rig.page(&mut mount, &dir, ROOT, Cookie::START))
                .entries()
                .len(),
            3
        );
        finish(
            &mut mount,
            HeldReply::Answer,
            SettledReply::Accepted { entries: 3 },
        );
    }
}

#[test]
fn moves_between_uses() {
    let rig = Rig::new();
    let mut owner = rig.owner();
    let mut mount = rig.mount(&mut owner);
    let node = rig.add_file(&mut mount);
    let mut entry = rig.frames.replies[0].clone();
    let mut address = rig.frames.replies[1].clone();
    patch(&mut entry, 264, 0x1234_5678);
    patch(&mut address, 0, 0x1234_5678);
    rig.location(&entry, Some(&address));
    let status = rig.file_status(4);
    let data = data_body(b"data", &status);
    let proof = data_body(b"d", &status);
    for (number, body) in [(1, &status), (2, &proof)] {
        queue_body(&rig.script, number, (endpoint(2).0, 1, 12), body);
    }
    let (env, caller) = rig.caller(&mut mount);
    let Reply::Opened { handle, .. } = mount
        .answer(
            &env,
            MountRequest::Open {
                caller: &caller,
                open: regular_open(node),
            },
        )
        .outcome
        .unwrap()
    else {
        panic!("expected open at the new server");
    };
    finish(&mut mount, HeldReply::Answer, ACCEPTED);

    let next = NEXT_ADDRESS;
    address[56..60].copy_from_slice(&next.octets());
    rig.location(&entry, Some(&address));
    for (number, body) in [(1, &status), (2, &data)] {
        queue_body(
            &rig.script,
            number,
            (ironafs_rx::Peer((next, 7000).into()), 1, 16),
            body,
        );
    }
    let Reply::Data(data) = rig.read(&mut mount, &handle, node, 0, 4).outcome.unwrap() else {
        panic!("expected read after address change");
    };
    assert_eq!(data.as_bytes(), b"data");
    finish(&mut mount, HeldReply::Answer, ACCEPTED);

    let mut other_volume = entry.clone();
    patch(&mut other_volume, 992, VOLUME + 4);
    rig.location(&other_volume, None);
    let (env, caller) = rig.caller(&mut mount);
    refused(
        mount.answer(
            &env,
            MountRequest::GetAttributes {
                caller: &caller,
                node,
            },
        ),
        VfsError::Stale,
    );
    finish(&mut mount, HeldReply::Answer, ACCEPTED);
    rig.location(&entry, Some(&address));
    queue_body(
        &rig.script,
        3,
        (ironafs_rx::Peer((next, 7000).into()), 1, 16),
        &status,
    );
    let (env, caller) = rig.caller(&mut mount);
    assert!(matches!(
        mount
            .answer(
                &env,
                MountRequest::GetAttributes {
                    caller: &caller,
                    node
                }
            )
            .outcome,
        Ok(Reply::Attributes(_))
    ));
    finish(&mut mount, HeldReply::Answer, ACCEPTED);
    assert_eq!(rig.wire_draw.calls(), 4);
}

#[test]
fn information_and_reads_apply_live_incarnation_changes() {
    for information in [false, true] {
        let rig = Rig::new();
        let mut owner = rig.owner();
        let mut mount = rig.mount(&mut owner);
        let node = rig.add_file(&mut mount);
        let file = rig.open_file(&mut mount, node);
        let sibling = rig.open_file(&mut mount, node);
        let status = rig.file_status(4);
        let data = data_body(b"data", &status);
        for (read_only, error) in [(0, VfsError::Offline), (VOLUME + 9, VfsError::Stale)] {
            let mut changed = rig.frames.replies[0].clone();
            patch(&mut changed, 996, read_only);
            let prior = rig.calls().len();
            rig.location(&changed, None);
            let result = if information {
                rig.information(&mut mount, &file, node)
            } else {
                rig.read(&mut mount, &file, node, 0, 4)
            };
            refused(result, error);
            finish(&mut mount, HeldReply::Answer, ACCEPTED);
            assert_eq!(&rig.calls()[prior..], &[527]);
            if error == VfsError::Offline {
                rig.queue(&[&status]);
                assert!(matches!(
                    rig.information(&mut mount, &file, node).outcome,
                    Ok(Reply::Attributes(_))
                ));
                finish(&mut mount, HeldReply::Answer, ACCEPTED);
            }
        }
        let prior = rig.calls().len();
        refused(rig.read(&mut mount, &file, node, 0, 4), VfsError::Stale);
        finish(&mut mount, HeldReply::Answer, ACCEPTED);
        assert_eq!(rig.calls().len(), prior);
        rig.queue(&[&status, &data]);
        let Reply::Data(bytes) = rig.read(&mut mount, &sibling, node, 0, 4).outcome.unwrap() else {
            panic!("expected live sibling");
        };
        assert_eq!(bytes.as_bytes(), b"data");
        finish(&mut mount, HeldReply::Answer, ACCEPTED);
    }
}

#[test]
fn opens_require_complete_location_before_file_calls() {
    let rig = Rig::new();
    let mut owner = rig.owner();
    let mut mount = rig.mount(&mut owner);
    let node = rig.add_file(&mut mount);
    let mut missing = rig.frames.replies[0].clone();
    patch(&mut missing, 996, 0);
    for directory in [false, true] {
        let before = rig.calls().len();
        rig.location(&missing, None);
        let (env, caller) = rig.caller(&mut mount);
        let request = if directory {
            MountRequest::OpenDirectory {
                caller: &caller,
                node: ROOT,
            }
        } else {
            MountRequest::Open {
                caller: &caller,
                open: regular_open(node),
            }
        };
        refused(mount.answer(&env, request), VfsError::Offline);
        finish(&mut mount, HeldReply::Answer, ACCEPTED);
        assert_eq!(&rig.calls()[before..], &[527]);
    }
}

#[test]
fn exhausted_connection_identities_refuse_with_busy() {
    use ironafs_client::{Close, Server};
    use ironafs_rx::{NullClass, ServiceId};

    let rig = Rig::new();
    let mut owner = rig.owner();
    for _ in 0..4094 {
        let retired = owner
            .open(Server::Location, endpoint(0).0, ServiceId(52), &NullClass)
            .unwrap();
        owner.close(Close::Connection(retired));
    }
    rig.vl_connection.set(4095 * 4);
    rig.fs_connection.set(4096 * 4);
    let mut mount = rig.mount(&mut owner);
    let mut address = rig.frames.replies[1].clone();
    address[56..60].copy_from_slice(&NEXT_ADDRESS.octets());
    rig.location(&rig.frames.replies[0], Some(&address));
    let (env, caller) = rig.caller(&mut mount);
    refused(
        mount.answer(
            &env,
            MountRequest::GetAttributes {
                caller: &caller,
                node: ROOT,
            },
        ),
        VfsError::Busy,
    );
    finish(&mut mount, HeldReply::Answer, ACCEPTED);
    assert_eq!(rig.calls(), [527, 533, 132, 527, 533]);
    drop(mount);
    assert_eq!(owner.outgoing_counts().bound, 1);
}

#[test]
fn change_counts_known_handle_differences_once_before_site_refusal() {
    for (word, value, error, expected) in [
        (992, VOLUME + 5, VfsError::Stale, 1),
        (996, VOLUME + 7, VfsError::Stale, 1),
        (996, 0, VfsError::Offline, 0),
        (996, VOLUME + 1, VfsError::Offline, 0),
    ] {
        let rig = Rig::new();
        let mut owner = rig
            .owner()
            .with_idle_service(Arc::new(Flag::default()))
            .unwrap();
        let mut mount = rig.mount(&mut owner);
        let dir = rig.open_directory(&mut mount);
        let mut moved = rig.frames.replies[0].clone();
        patch(&mut moved, word, value);
        patch(&mut moved, 1008, 0x5000);
        rig.location(&moved, None);
        refused(rig.page(&mut mount, &dir, ROOT, Cookie::START), error);
        finish(&mut mount, HeldReply::Answer, ACCEPTED);
        drop(mount);
        assert_eq!(owner.suspect_count(), expected);
    }
}
