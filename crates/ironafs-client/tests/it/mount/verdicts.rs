// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Fresh rights, object refusals and the two kinds of final check.

use super::*;

#[test]
fn access_answers() {
    let rig = Rig::new();
    let mut owner = rig.owner();
    let mut mount = rig.mount(&mut owner);
    let file = rig.add_file(&mut mount);
    for (node, kind, size) in [(ROOT, 2, 2048), (file, 1, 4)] {
        for bits in 0..=7 {
            let before = rig.calls().len();
            let mask = AccessMask::from_bits(bits).unwrap();
            let (env, caller) = rig.caller(&mut mount);
            if bits == 0 {
                let mut status = status_body(&rig.frames, kind, size, [127, 127]);
                patch(&mut status, 36, 0o777);
                rig.queue(&[&status]);
            }
            let answer = mount.answer(
                &env,
                MountRequest::Access {
                    caller: &caller,
                    node,
                    mask,
                },
            );
            match bits {
                0 => assert!(matches!(answer.outcome, Ok(Reply::Done))),
                2 | 3 | 6 | 7 => refused(answer, VfsError::ReadOnly),
                _ => refused(answer, VfsError::Access),
            }
            assert_eq!(rig.calls().len() - before, if bits == 0 { 3 } else { 0 });
            finish(&mut mount, HeldReply::Answer, ACCEPTED);
        }
    }
}

#[test]
fn refusals_are_checked() {
    let rig = Rig::new();
    let mut owner = rig.owner();
    let mut mount = rig.mount(&mut owner);
    let file = rig.add_file(&mut mount);
    for broken in [false, true] {
        for (kind, length, error) in [
            (2, 2048, VfsError::IsADirectory),
            (3, 4, VfsError::NotSupported),
            (1, 4_194_305, VfsError::NotSupported),
        ] {
            let status = status_body(&rig.frames, kind, length, [8, 8]);
            rig.queue(&[&status]);
            let (env, caller) = rig.caller(&mut mount);
            refused(
                mount.answer(
                    &env,
                    MountRequest::Open {
                        caller: &caller,
                        open: regular_open(file),
                    },
                ),
                error,
            );
            check_refusal(&rig, &mut mount, broken);
        }
        let (status, data) = rig.directory(21);
        rig.queue(&[&status, &data]);
        let (env, caller) = rig.caller(&mut mount);
        refused(
            mount.answer(
                &env,
                MountRequest::Lookup {
                    caller: &caller,
                    parent: ROOT,
                    name: Name::new(b"absent").unwrap(),
                },
            ),
            VfsError::NotFound,
        );
        check_refusal(&rig, &mut mount, broken);
    }
}

#[track_caller]
fn check_refusal(rig: &Rig, mount: &mut Runner<'_, '_>, broken: bool) {
    if broken {
        rig.script.read(suspect());
        assert_eq!(mount.check(HeldReply::Answer), Err(VfsError::Stale));
        mount.settle(SettledReply::NotAccepted);
        assert!(!mount.end());
    } else {
        finish(mount, HeldReply::Answer, ACCEPTED);
    }
}

#[test]
fn read_right_is_asked() {
    let rig = Rig::new();
    let mut owner = rig.owner();
    let mut mount = rig.mount(&mut owner);
    let node = rig.add_file(&mut mount);
    let status = rig.file_status(4);
    rig.queue(&[&status]);
    rig.abort(-1);
    let (env, caller) = rig.caller(&mut mount);
    refused(
        mount.answer(
            &env,
            MountRequest::Open {
                caller: &caller,
                open: regular_open(node),
            },
        ),
        VfsError::Protocol,
    );
    finish(&mut mount, HeldReply::Answer, ACCEPTED);
    let handle = rig.open_file(&mut mount, node);
    for (offset, length, code) in [(4, 2, -5), (2, 0, -1)] {
        rig.queue(&[&status]);
        rig.abort(code);
        refused(
            rig.read(&mut mount, &handle, node, offset, length),
            VfsError::Protocol,
        );
        finish(&mut mount, HeldReply::Answer, ACCEPTED);
    }
    assert_eq!(rig.wire_draw.calls(), 2);
    assert_eq!(
        rig.calls().iter().filter(|&&call| call == 65_537).count(),
        5
    );
}

#[test]
fn lengths_not_served() {
    let rig = Rig::new();
    let mut owner = rig.owner();
    let mut mount = rig.mount(&mut owner);
    let file = rig.add_file(&mut mount);
    for (length, upper) in [(1 << 31, 0), (8, 1), (4_194_305, 0)] {
        let mut status = rig.file_status(length);
        patch(&mut status, 64, upper);
        rig.queue(&[&status]);
        let (env, caller) = rig.caller(&mut mount);
        let answer = mount.answer(
            &env,
            MountRequest::GetAttributes {
                caller: &caller,
                node: file,
            },
        );
        if length == 4_194_305 {
            let Reply::Attributes(attrs) = answer.outcome.unwrap() else {
                panic!("expected oversized file attributes");
            };
            assert_eq!(attrs.size.bytes(), 4_194_305);
        } else {
            refused(answer, VfsError::Protocol);
        }
        finish(&mut mount, HeldReply::Answer, ACCEPTED);
    }
    let (parent, contents) = rig.directory(21);
    let mut no_parent_extent = parent.clone();
    patch(&mut no_parent_extent, 64, 1);
    let mut no_child_extent = rig.file_status(4);
    patch(&mut no_child_extent, 64, 1);
    for bodies in [
        &[no_parent_extent.as_slice()][..],
        &[
            parent.as_slice(),
            contents.as_slice(),
            no_child_extent.as_slice(),
        ][..],
    ] {
        rig.queue(bodies);
        let (env, caller) = rig.caller(&mut mount);
        refused(
            mount.answer(
                &env,
                MountRequest::Lookup {
                    caller: &caller,
                    parent: ROOT,
                    name: Name::new(b"small.txt").unwrap(),
                },
            ),
            VfsError::Protocol,
        );
        finish(&mut mount, HeldReply::Answer, ACCEPTED);
    }
    let status = status_body(&rig.frames, 2, 53_248, [8, 8]);
    rig.queue(&[&status]);
    let (env, caller) = rig.caller(&mut mount);
    refused(
        mount.answer(
            &env,
            MountRequest::OpenDirectory {
                caller: &caller,
                node: ROOT,
            },
        ),
        VfsError::Protocol,
    );
    finish(&mut mount, HeldReply::Answer, ACCEPTED);
}

#[test]
fn kinds_change() {
    let rig = Rig::new();
    let mut owner = rig.owner();
    let mut mount = rig.mount(&mut owner);
    let node = rig.add_file(&mut mount);
    let file = rig.open_file(&mut mount, node);
    let link = status_body(&rig.frames, 3, 4, [8, 8]);
    rig.queue(&[&link]);
    let (env, caller) = rig.caller(&mut mount);
    refused(
        mount.answer(
            &env,
            MountRequest::GetAttributes {
                caller: &caller,
                node,
            },
        ),
        VfsError::NotSupported,
    );
    finish(&mut mount, HeldReply::Answer, ACCEPTED);
    for status in [&link, &rig.frames.replies[2]] {
        rig.queue(&[status]);
        refused(rig.read(&mut mount, &file, node, 0, 1), VfsError::Stale);
        finish(&mut mount, HeldReply::Answer, ACCEPTED);
        rig.queue(&[status]);
        let env = rig.arrive(&mut mount);
        refused(
            mount.answer(
                &env,
                MountRequest::GetInformation {
                    handle: &file,
                    node,
                },
            ),
            VfsError::Stale,
        );
        finish(&mut mount, HeldReply::Answer, ACCEPTED);
    }
    assert_eq!(mount.release(HandleKind::File, node, &file), Ok(()));
    let root_open = rig.open_file(&mut mount, ROOT);
    assert_eq!(mount.release(HandleKind::File, ROOT, &root_open), Ok(()));
}

#[test]
fn kept_right_narrows() {
    let rig = Rig::new();
    let mut owner = rig.owner();
    let mut mount = rig.mount(&mut owner);
    let dir = rig.open_directory(&mut mount);
    let before = rig.calls();
    refused(rig.read(&mut mount, &dir, ROOT, 0, 1), VfsError::Access);
    finish(&mut mount, HeldReply::Answer, ACCEPTED);
    assert_eq!(rig.calls(), before);
    let denied = status_body(&rig.frames, 2, 2048, [0, 0]);
    rig.queue(&[&denied]);
    let env = rig.arrive(&mut mount);
    assert!(matches!(
        mount
            .answer(
                &env,
                MountRequest::GetInformation {
                    handle: &dir,
                    node: ROOT
                }
            )
            .outcome,
        Ok(Reply::Attributes(_))
    ));
    finish(&mut mount, HeldReply::Answer, ACCEPTED);
    rig.queue(&[]);
    rig.abort(-5);
    let env = rig.arrive(&mut mount);
    refused(
        mount.answer(
            &env,
            MountRequest::GetInformation {
                handle: &dir,
                node: ROOT,
            },
        ),
        VfsError::Protocol,
    );
    finish(&mut mount, HeldReply::Answer, ACCEPTED);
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

#[test]
fn next_request_next_version() {
    let rig = Rig::new();
    let mut owner = rig.owner();
    let mut mount = rig.mount(&mut owner);
    let node = rig.add_file(&mut mount);
    let file = rig.open_file(&mut mount, node);
    for (version, expected) in [(21, b"abcd"), (22, b"efgh")] {
        let mut status = rig.file_status(4);
        patch(&mut status, 16, version);
        rig.queue(&[&status, &data_body(expected, &status)]);
        let Reply::Data(data) = rig.read(&mut mount, &file, node, 0, 4).outcome.unwrap() else {
            panic!("expected file data");
        };
        assert_eq!(data.as_bytes(), expected);
        finish(&mut mount, HeldReply::Answer, ACCEPTED);
    }
}

#[test]
fn change_between_status_and_data() {
    for (kind, length, bytes, version, error) in [
        (2, 5, b"12345".as_slice(), 21, VfsError::Protocol),
        (2, 4, b"1234".as_slice(), 21, VfsError::Stale),
        (1, 3, b"123".as_slice(), 21, VfsError::Protocol),
        (1, 4, b"1234".as_slice(), 22, VfsError::Stale),
    ] {
        let rig = Rig::new();
        let mut owner = rig.owner();
        let mut mount = rig.mount(&mut owner);
        let node = rig.add_file(&mut mount);
        let file = rig.open_file(&mut mount, node);
        let status = rig.file_status(4);
        let mut fetched = status_body(&rig.frames, kind, length, [8, 8]);
        patch(&mut fetched, 16, version);
        rig.queue(&[&status, &data_body(bytes, &fetched)]);
        refused(rig.read(&mut mount, &file, node, 0, 4), error);
        finish(&mut mount, HeldReply::Answer, ACCEPTED);
    }
}

#[test]
fn deadline_ends_a_call() {
    let rig = Rig::new();
    let mut owner = rig.owner();
    let mut mount = rig.mount(&mut owner);
    let (env, caller) = rig.caller(&mut mount);
    let before = rig.time.boot().unwrap();
    let awake = rig.time.awake().unwrap();
    rig.queue(&[]);
    let clock = rig.time.clone();
    rig.script
        .after_queued_reads(move || clock.suspend(Duration::from_secs(20)));
    refused(
        mount.answer(
            &env,
            MountRequest::GetAttributes {
                caller: &caller,
                node: ROOT,
            },
        ),
        VfsError::TimedOut,
    );
    assert_eq!(
        rig.time.boot().unwrap().checked_duration_since(before),
        Some(Duration::from_secs(20))
    );
    assert_eq!(rig.time.awake().unwrap(), awake);
    assert_eq!(mount.check(HeldReply::Answer), Err(VfsError::TimedOut));
    mount.settle(SettledReply::NotAccepted);
    assert!(!mount.end());
    rig.location(&rig.frames.replies[0], Some(&rig.frames.replies[1]));
    queue_body(
        &rig.script,
        1,
        (endpoint(2).0, 1, 12),
        &rig.frames.replies[2],
    );
    let (env, caller) = rig.caller(&mut mount);
    assert!(matches!(
        mount
            .answer(
                &env,
                MountRequest::GetAttributes {
                    caller: &caller,
                    node: ROOT
                }
            )
            .outcome,
        Ok(Reply::Attributes(_))
    ));
    finish(&mut mount, HeldReply::Answer, ACCEPTED);
    assert_eq!(rig.wire_draw.calls(), 3);
}

#[test]
fn break_at_each_point() {
    let rig = Rig::new();
    let mut owner = rig.owner();
    let mut mount = rig.mount(&mut owner);
    rig.script.read(suspect());
    let node = rig.add_file(&mut mount);
    let file = rig.open_file(&mut mount, node);
    let status = rig.file_status(4);
    rig.queue(&[&status, &data_body(b"data", &status)]);
    let Reply::Data(bytes) = rig.read(&mut mount, &file, node, 0, 4).outcome.unwrap() else {
        panic!("expected a prepared read");
    };
    assert_eq!(bytes.as_bytes(), b"data");
    rig.script.read(suspect());
    assert_eq!(mount.check(HeldReply::Answer), Err(VfsError::Stale));
    mount.settle(SettledReply::NotAccepted);
    assert!(!mount.end());
}

#[test]
fn drains_are_bounded() {
    let rig = Rig::new();
    let mut owner = rig.owner();
    let mut mount = rig.mount(&mut owner);
    for _ in 0..1024 {
        rig.script.receive_error(std::io::ErrorKind::Other);
    }
    rig.script.read(suspect());
    let (env, caller) = rig.caller(&mut mount);
    refused(
        mount.answer(
            &env,
            MountRequest::GetAttributes {
                caller: &caller,
                node: ROOT,
            },
        ),
        VfsError::Stale,
    );
    assert_eq!(rig.calls(), [527, 533, 132]);
    assert_eq!(rig.script.unread(), 1);
    finish(&mut mount, HeldReply::Answer, ACCEPTED);
    for _ in 0..1022 {
        rig.script.receive_error(std::io::ErrorKind::Other);
    }
    rig.queue(&[&rig.frames.replies[2]]);
    let (env, caller) = rig.caller(&mut mount);
    assert!(matches!(
        mount
            .answer(
                &env,
                MountRequest::GetAttributes {
                    caller: &caller,
                    node: ROOT
                }
            )
            .outcome,
        Ok(Reply::Attributes(_))
    ));
    for _ in 0..1024 {
        rig.script.receive_error(std::io::ErrorKind::Other);
    }
    assert_eq!(mount.check(HeldReply::Answer), Err(VfsError::Stale));
    mount.settle(SettledReply::NotAccepted);
    assert!(!mount.end());
}

#[test]
fn server_repeat_only_refuses() {
    let rig = Rig::new();
    let mut owner = rig.owner();
    let mut mount = rig.mount(&mut owner);
    let node = rig.add_file(&mut mount);
    let file = rig.open_file(&mut mount, node);
    let status = rig.file_status(4);
    let data = data_body(b"data", &status);
    for _ in 0..2 {
        rig.queue(&[&status]);
        rig.script.read(suspect());
        rig.fs(&data);
        refused(rig.read(&mut mount, &file, node, 0, 4), VfsError::Stale);
        finish(&mut mount, HeldReply::Answer, ACCEPTED);
    }
    assert_eq!(rig.wire_draw.calls(), 2);
    let mut address = rig.frames.replies[1].clone();
    address[56..60].copy_from_slice(&NEXT_ADDRESS.octets());
    rig.location(&rig.frames.replies[0], Some(&address));
    let route = (ironafs_rx::Peer((NEXT_ADDRESS, 7000).into()), 1, 12);
    queue_body(&rig.script, 1, route, &status);
    rig.script.read(suspect());
    queue_body(&rig.script, 2, route, &data);
    refused(rig.read(&mut mount, &file, node, 0, 4), VfsError::Stale);
    finish(&mut mount, HeldReply::Answer, ACCEPTED);
    assert_eq!(rig.wire_draw.calls(), 3);
    drop(mount);
    assert_eq!(owner.suspect_count(), 3);
}
