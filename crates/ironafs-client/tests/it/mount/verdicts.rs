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
    let link_status = super::links::link_status(&rig, 0o755, 4, 8);
    let link = entry(rig.lookup_with_status(&mut mount, b"small.txt", 21, &link_status));
    finish(&mut mount, HeldReply::Answer, ACCEPTED);
    for (node, kind, size, mode) in [(ROOT, 2, 2048, 0), (file, 1, 4, 0o777), (link, 3, 4, 0o755)] {
        let mut status = status_body(&rig.frames, kind, size, [127, 127]);
        patch(&mut status, 36, mode);
        for bits in 0..=7 {
            let (body, expected) = match bits {
                0 => (Some(status.as_slice()), Ok(())),
                AccessMask::EXECUTE if kind == 2 => (Some(status.as_slice()), Ok(())),
                AccessMask::EXECUTE => (Some(status.as_slice()), Err(VfsError::Access)),
                2 | 3 | 6 | 7 => (None, Err(VfsError::ReadOnly)),
                _ => (None, Err(VfsError::Access)),
            };
            access_case(&rig, &mut mount, node, bits, body, expected, false);
        }
    }
    for broken in [false, true] {
        for (masks, expected) in [
            ([8, 8], Ok(())),
            ([0, 0], Err(VfsError::Access)),
            ([7, 7], Err(VfsError::Access)),
            ([8, 9], Err(VfsError::Access)),
            ([9, 9], Ok(())),
        ] {
            let mut status = status_body(&rig.frames, 2, 2048, masks);
            patch(&mut status, 36, 0o777);
            access_case(
                &rig,
                &mut mount,
                ROOT,
                AccessMask::EXECUTE,
                Some(&status),
                expected,
                broken,
            );
        }
    }

    let before = rig.calls().len();
    rig.queue(&[]);
    rig.abort(-1);
    let (env, caller) = rig.caller(&mut mount);
    refused(
        mount.answer(
            &env,
            MountRequest::Access {
                caller: &caller,
                node: ROOT,
                mask: AccessMask::from_bits(AccessMask::EXECUTE).unwrap(),
            },
        ),
        VfsError::Protocol,
    );
    rig.script.read(suspect());
    finish(&mut mount, HeldReply::Answer, ACCEPTED);
    assert_eq!(&rig.calls()[before..], &[527, 533, 132]);

    // ACCESS publishes no reference to an existing node.
    mount.forget(file, 2);
    let before = rig.calls();
    let (env, caller) = rig.caller(&mut mount);
    refused(
        mount.answer(
            &env,
            MountRequest::Access {
                caller: &caller,
                node: file,
                mask: AccessMask::from_bits(AccessMask::EXECUTE).unwrap(),
            },
        ),
        VfsError::Stale,
    );
    finish(&mut mount, HeldReply::Answer, ACCEPTED);
    assert_eq!(rig.calls(), before);
    let handle = rig.open_directory(&mut mount);
    assert_eq!(handle.handle().0, 1);
}

fn search_kind_refusals(rig: &Rig, mount: &mut Runner<'_, '_>, file: NodeId, broken: bool) {
    for (kind, error) in [
        (1, VfsError::Access),
        (3, VfsError::Access),
        (9, VfsError::NotSupported),
    ] {
        let mut status = status_body(&rig.frames, kind, 4, [8, 8]);
        patch(&mut status, 36, 0o755);
        access_case(
            rig,
            mount,
            file,
            AccessMask::EXECUTE,
            Some(&status),
            Err(error),
            broken,
        );
    }
}

#[track_caller]
fn access_case(
    rig: &Rig,
    mount: &mut Runner<'_, '_>,
    node: NodeId,
    bits: u32,
    status: Option<&[u8]>,
    expected: Result<(), VfsError>,
    broken: bool,
) {
    let before = rig.calls().len();
    if let Some(status) = status {
        rig.queue(&[status]);
    }
    let (env, caller) = rig.caller(mount);
    let result = mount
        .answer(
            &env,
            MountRequest::Access {
                caller: &caller,
                node,
                mask: AccessMask::from_bits(bits).unwrap(),
            },
        )
        .outcome
        .map(|reply| assert!(matches!(reply, Reply::Done)));
    assert_eq!(result, expected, "access mask {bits}, node {node:?}");
    check_refusal(rig, mount, broken);
    let calls = rig.calls();
    assert_eq!(
        &calls[before..],
        if status.is_some() {
            &[527, 533, 132][..]
        } else {
            &[]
        }
    );
}

#[test]
fn refusals_are_checked() {
    let rig = Rig::new();
    let mut owner = rig.owner();
    let mut mount = rig.mount(&mut owner);
    let file = rig.add_file(&mut mount);
    let opened = rig.open_file(&mut mount, file);
    let dir = rig.open_directory(&mut mount);
    let unknown = status_body(&rig.frames, 9, 4, [8, 8]);
    let open: fn(&CallerCap, NodeId) -> MountRequest<'_> = |caller, node| MountRequest::Open {
        caller,
        open: regular_open(node),
    };
    for broken in [false, true] {
        for (kind, length, error, operation) in [
            (2, 2048, VfsError::IsADirectory, open),
            (3, 4, VfsError::NotSupported, open),
            (1, 2_147_221_505, VfsError::NotSupported, open),
            (9, 4, VfsError::NotSupported, open),
            (9, 4, VfsError::NotSupported, |caller, node| {
                MountRequest::Access {
                    caller,
                    node,
                    mask: AccessMask::from_bits(0).unwrap(),
                }
            }),
            (9, 4, VfsError::NotSupported, |caller, node| {
                MountRequest::GetAttributes { caller, node }
            }),
            (9, 4, VfsError::NotSupported, |caller, _| {
                MountRequest::OpenDirectory { caller, node: ROOT }
            }),
        ] {
            let status = status_body(&rig.frames, kind, length, [8, 8]);
            rig.queue(&[&status]);
            let (env, caller) = rig.caller(&mut mount);
            let request = operation(&caller, file);
            refused(mount.answer(&env, request), error);
            check_refusal(&rig, &mut mount, broken);
        }
        search_kind_refusals(&rig, &mut mount, file, broken);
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

        rig.queue(&[&status, &data, &unknown]);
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
            VfsError::NotSupported,
        );
        check_refusal(&rig, &mut mount, broken);

        rig.queue(&[&unknown]);
        refused(
            rig.read(&mut mount, &opened, file, 0, 4),
            VfsError::NotSupported,
        );
        check_refusal(&rig, &mut mount, broken);

        rig.queue(&[&unknown]);
        refused(
            rig.page(&mut mount, &dir, ROOT, Cookie::START),
            VfsError::NotSupported,
        );
        check_refusal(&rig, &mut mount, broken);

        rig.queue(&[&unknown]);
        refused(
            rig.information(&mut mount, &dir, ROOT),
            VfsError::NotSupported,
        );
        check_refusal(&rig, &mut mount, broken);

        rig.queue(&[&status]);
        assert!(matches!(
            rig.information(&mut mount, &dir, ROOT).outcome,
            Ok(Reply::Attributes(_))
        ));
        finish(&mut mount, HeldReply::Answer, ACCEPTED);
        assert_eq!(rig.wire_draw.calls(), 2);

        check_start_refusal(&unknown, broken);
    }
}

#[track_caller]
fn check_start_refusal(status: &[u8], broken: bool) {
    let rig = Rig::new();
    let mut owner = rig.owner();
    rig.queue(&[status]);
    if broken {
        rig.script.read(suspect());
    }
    let error = if broken {
        VfsError::Stale
    } else {
        VfsError::NotSupported
    };
    assert_eq!(
        rig.mount_with_draw(&mut owner, &rig.cap_draw).unwrap_err(),
        error,
        "startup, break={broken}"
    );
    assert_eq!(rig.calls(), [527, 533, 132]);
}

#[track_caller]
pub(super) fn check_refusal(rig: &Rig, mount: &mut Runner<'_, '_>, broken: bool) {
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
fn file_data_refusal_or_timeout_cannot_become_a_handle_or_eof() {
    for (length, open, offset, wanted) in [
        (65_536, false, 8_192, 8_192),
        (65_536, false, 65_536, 1),
        (65_536, false, 65_537, 1),
        (65_536, false, 5, 0),
        (65_536, true, 0, 0),
        (0, false, 0, 8_192),
        (0, true, 0, 0),
    ] {
        for (state, error) in [
            ("status", VfsError::Protocol),
            ("data", VfsError::Protocol),
            ("deadline", VfsError::TimedOut),
        ] {
            let rig = Rig::new();
            let mut owner = rig.owner();
            let mut mount = rig.mount(&mut owner);
            let node = rig.add_file(&mut mount);
            let handle = rig.open_file(&mut mount, node);
            let status = rig.file_status(length);
            let before = rig.calls().len();
            let statuses = [status.as_slice()];
            rig.queue(if state == "status" { &[] } else { &statuses });
            if state == "deadline" {
                let clock = rig.time.clone();
                rig.script
                    .after_queued_reads(move || clock.suspend(Duration::from_secs(20)));
            } else {
                rig.abort(13);
            }
            if open {
                let (env, caller) = rig.caller(&mut mount);
                refused(
                    mount.answer(
                        &env,
                        MountRequest::Open {
                            caller: &caller,
                            open: regular_open(node),
                        },
                    ),
                    error,
                );
            } else {
                refused(rig.read(&mut mount, &handle, node, offset, wanted), error);
            }
            if state == "deadline" {
                assert_eq!(mount.check(HeldReply::Answer), Err(error));
                mount.settle(SettledReply::NotAccepted);
            } else {
                finish(&mut mount, HeldReply::Answer, ACCEPTED);
                let expected = if state == "status" {
                    Vec::new()
                } else if offset == 8_192 {
                    vec![(VOLUME, 8_192, 8_192)]
                } else {
                    vec![(VOLUME, 0, 1)]
                };
                assert_eq!(rig.data_requests(before), expected);
            }
        }
    }
}

#[test]
fn open_checks_attribute_time_after_the_proof_and_read_uses_only_extent() {
    let rig = Rig::new();
    let mut owner = rig.owner();
    let mut mount = rig.mount(&mut owner);
    let node = rig.add_file(&mut mount);
    let handle = rig.open_file(&mut mount, node);
    let mut status = rig.file_status(4);
    patch(&mut status, 52, 1 << 31);
    let before = rig.calls().len();
    rig.queue(&[&status, &data_body(b"d", &status)]);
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
    assert_eq!(rig.data_requests(before), [(VOLUME, 0, 1)]);

    rig.queue(&[&status, &data_body(b"at", &status)]);
    let Reply::Data(data) = rig.read(&mut mount, &handle, node, 1, 2).outcome.unwrap() else {
        panic!("expected READ to use the qualified extent");
    };
    assert_eq!(data.as_bytes(), b"at");
    finish(&mut mount, HeldReply::Answer, ACCEPTED);
}

#[test]
fn lengths_not_served() {
    let rig = Rig::new();
    let mut owner = rig.owner();
    let mut mount = rig.mount(&mut owner);
    let file = rig.add_file(&mut mount);
    for (length, upper) in [(1 << 31, 0), (8, 1), (2_147_221_505, 0)] {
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
        if length == 2_147_221_505 {
            let Reply::Attributes(attrs) = answer.outcome.unwrap() else {
                panic!("expected oversized file attributes");
            };
            assert_eq!(attrs.size.bytes(), 2_147_221_505);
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
fn empty_and_search_access_ignore_attribute_time_in_both_modes() {
    for crossed in [false, true] {
        let rig = Rig::new();
        let mut owner = rig.owner();
        let mut mount = if crossed {
            super::crossings::qualified_start(&rig);
            super::crossings::start(&rig, &mut owner).unwrap()
        } else {
            rig.mount(&mut owner)
        };
        let file = rig.add_file(&mut mount);
        let link_status = super::links::link_status(&rig, 0o755, 4, 8);
        let link = entry(rig.lookup_with_status(&mut mount, b"small.txt", 21, &link_status));
        finish(&mut mount, HeldReply::Answer, ACCEPTED);
        for (node, kind, size, expected) in [
            (file, 1, 4, Ok(())),
            (ROOT, 2, 2048, Ok(())),
            (link, 3, 4, Ok(())),
            (file, 1, 2_147_221_505, Err(VfsError::NotSupported)),
        ] {
            let mut status = status_body(&rig.frames, kind, size, [8, 8]);
            patch(&mut status, 36, 0o755);
            patch(&mut status, 52, 1 << 31);
            access_case(&rig, &mut mount, node, 0, Some(&status), expected, false);
            access_case(
                &rig,
                &mut mount,
                node,
                AccessMask::EXECUTE,
                Some(&status),
                if kind == 2 {
                    Ok(())
                } else {
                    Err(VfsError::Access)
                },
                false,
            );
        }
    }
}

#[test]
fn access_lengths_not_served() {
    let rig = Rig::new();
    let mut owner = rig.owner();
    let mut mount = rig.mount(&mut owner);
    let file = rig.add_file(&mut mount);
    for broken in [false, true] {
        for bits in [0, AccessMask::EXECUTE] {
            for (kind, node, masks) in [(1, file, [8, 8]), (2, ROOT, [8, 8]), (2, ROOT, [0, 0])] {
                for (length, upper) in [(1 << 31, 0), (8, 1)] {
                    let mut status = status_body(&rig.frames, kind, length, masks);
                    patch(&mut status, 64, upper);
                    access_case(
                        &rig,
                        &mut mount,
                        node,
                        bits,
                        Some(&status),
                        Err(VfsError::Protocol),
                        broken,
                    );
                }
            }
            for (kind, node, length, empty, search) in [
                (
                    1,
                    file,
                    2_147_221_505,
                    Err(VfsError::NotSupported),
                    Err(VfsError::Access),
                ),
                (2, ROOT, 51_201, Err(VfsError::Protocol), Ok(())),
                (3, file, 0, Err(VfsError::Protocol), Err(VfsError::Access)),
                (
                    3,
                    file,
                    4096,
                    Err(VfsError::Protocol),
                    Err(VfsError::Access),
                ),
            ] {
                let mut status = status_body(&rig.frames, kind, length, [8, 8]);
                patch(&mut status, 36, 0o755);
                let expected = if bits == 0 { empty } else { search };
                access_case(
                    &rig,
                    &mut mount,
                    node,
                    bits,
                    Some(&status),
                    expected,
                    broken,
                );
            }
        }
    }
}

#[test]
fn kinds_change() {
    let rig = Rig::new();
    let mut owner = rig.owner();
    let mut mount = rig.mount(&mut owner);
    let node = rig.add_file(&mut mount);
    let file = rig.open_file(&mut mount, node);
    let link = status_body(&rig.frames, 3, 4, [8, 8]);
    let mut no_execute = link.clone();
    patch(&mut no_execute, 36, 0o644);
    for status in [&link, &no_execute, &rig.frames.replies[2]] {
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
    let directory = rig.open_directory(&mut mount);
    for status in [&link, &no_execute] {
        rig.queue(&[status]);
        let before = rig.calls().len();
        refused(
            rig.page(&mut mount, &directory, ROOT, Cookie::START),
            VfsError::Stale,
        );
        finish(&mut mount, HeldReply::Answer, ACCEPTED);
        assert_eq!(&rig.calls()[before..], &[527, 533, 132]);
    }
    assert_eq!(
        mount.release(HandleKind::Directory, ROOT, &directory),
        Ok(())
    );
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
fn mount_reads_exact_spans_and_requires_a_proof_at_eof() {
    let rig = Rig::new();
    let mut owner = rig.owner();
    let mut mount = rig.mount(&mut owner);
    let node = rig.add_file(&mut mount);

    for (length, reads) in [
        (
            524_293,
            &[
                (17, 1, (17, 1), 1),
                (8_192, 8_192, (8_192, 8_192), 8_192),
                (17, 8_193, (17, 8_193), 8_193),
                (262_143, 2, (262_143, 2), 2),
                (524_290, 8_192, (524_290, 3), 3),
                (524_293, 8_192, (0, 1), 0),
                (524_294, 8_192, (0, 1), 0),
                (8_192, 0, (0, 1), 0),
            ][..],
        ),
        (65_536, &[(8_192, 8_192, (8_192, 8_192), 8_192)][..]),
        (0, &[(0, 8_192, (0, 1), 0)][..]),
        (
            2_147_221_504,
            &[
                (2_147_221_502, 6, (2_147_221_502, 2), 2),
                (2_147_221_503, 1, (2_147_221_503, 1), 1),
                (1 << 31, 6, (0, 1), 0),
            ][..],
        ),
    ] {
        let status = rig.file_status(length);
        let proof = if length == 0 { &[][..] } else { &b"X"[..] };
        let handle = rig.open_file_with_status(&mut mount, node, &status, proof);
        for &(offset, requested, (start, wanted), delivered) in reads {
            let expected: Vec<_> = (offset..offset + delivered)
                .map(ironafs_test_support::pattern_byte)
                .collect();
            let payload = if delivered == 0 { proof } else { &expected };
            let before = rig.calls().len();
            rig.queue(&[&status, &data_body(payload, &status)]);
            let Reply::Data(data) = rig
                .read(&mut mount, &handle, node, offset, requested)
                .outcome
                .unwrap()
            else {
                panic!("expected range data at {offset} in a file of {length} bytes");
            };
            assert_eq!(
                data.as_bytes(),
                expected,
                "offset {offset}, length {length}"
            );
            finish(&mut mount, HeldReply::Answer, ACCEPTED);
            assert_eq!(&rig.calls()[before..], &[527, 533, 132, 65_537]);
            assert_eq!(rig.data_requests(before), [(VOLUME, start, wanted)]);
        }
        assert_eq!(mount.release(HandleKind::File, node, &handle), Ok(()));
    }
}

#[test]
fn unaligned_mount_mebibyte_uses_four_contiguous_fetches() {
    let rig = Rig::new();
    let mut owner = rig.owner();
    let mut mount = rig.mount(&mut owner);
    let node = rig.add_file(&mut mount);
    let status = rig.file_status(1_310_720);
    let handle = rig.open_file_with_status(&mut mount, node, &status, b"X");
    let bytes: Vec<_> = (17..1_048_593)
        .map(ironafs_test_support::pattern_byte)
        .collect();
    let frames: Vec<_> = bytes
        .as_chunks::<262_144>()
        .0
        .iter()
        .map(|span| data_body(span, &status))
        .collect();
    let bodies: Vec<_> = std::iter::once(status.as_slice())
        .chain(frames.iter().map(Vec::as_slice))
        .collect();
    let before = rig.calls().len();
    rig.queue(&bodies);
    let Reply::Data(data) = rig
        .read(&mut mount, &handle, node, 17, 1_048_576)
        .outcome
        .unwrap()
    else {
        panic!("expected an unaligned mebibyte");
    };
    assert_eq!(data.as_bytes(), bytes);
    finish(&mut mount, HeldReply::Answer, ACCEPTED);
    assert_eq!(
        &rig.calls()[before..],
        &[527, 533, 132, 65_537, 65_537, 65_537, 65_537]
    );
    assert_eq!(
        rig.data_requests(before),
        [
            (VOLUME, 17, 262_144),
            (VOLUME, 262_161, 262_144),
            (VOLUME, 524_305, 262_144),
            (VOLUME, 786_449, 262_144),
        ]
    );
}

#[test]
fn a_changed_or_malformed_second_span_refuses_the_whole_range() {
    let rig = Rig::new();
    let mut owner = rig.owner();
    let mut mount = rig.mount(&mut owner);
    let node = rig.add_file(&mut mount);
    let status = rig.file_status(524_293);
    let handle = rig.open_file(&mut mount, node);
    let full = vec![b'a'; 262_144];
    let first = data_body(&full, &status);
    let mut changed = status.clone();
    patch(&mut changed, 16, 22);
    for (tail, bytes, error, retire) in [
        (&changed, &b"zz"[..], VfsError::Stale, false),
        (&status, &b"z"[..], VfsError::Protocol, true),
        (&status, &b"zzz"[..], VfsError::Protocol, true),
    ] {
        let before = rig.calls().len();
        rig.queue(&[&status, &first, &data_body(bytes, tail)]);
        refused(rig.read(&mut mount, &handle, node, 17, 262_146), error);
        finish(&mut mount, HeldReply::Answer, ACCEPTED);
        assert_eq!(
            rig.data_requests(before),
            [(VOLUME, 17, 262_144), (VOLUME, 262_161, 2)]
        );
        if retire {
            rig.fs_connection.set(rig.fs_connection.get() + 4);
            rig.fs_call.set(0);
        }
    }
    assert_eq!(rig.wire_draw.calls(), 3);

    let first = data_body(&full, &changed);
    rig.queue(&[&changed, &first, &data_body(b"xy", &changed)]);
    let Reply::Data(data) = rig
        .read(&mut mount, &handle, node, 17, 262_146)
        .outcome
        .unwrap()
    else {
        panic!("expected a complete range after the refusal");
    };
    assert_eq!(data.as_bytes(), [full.as_slice(), b"xy"].concat());
    finish(&mut mount, HeldReply::Answer, ACCEPTED);
    assert_eq!(rig.wire_draw.calls(), 4);
}

#[test]
fn change_between_status_and_data() {
    const PIECE: u32 = 262_144;
    for (plan_kind, plan_length, kind, length, count, version, error, retired) in [
        (1, 4, 2, 5, 5, 21, VfsError::Protocol, true),
        (1, 4, 2, 4, 4, 21, VfsError::Stale, true),
        (1, 4, 9, 5, 4, 21, VfsError::Stale, true),
        (1, 4, 9, 5, 3, 21, VfsError::Protocol, true),
        (1, 4, 9, 4, 4, 21, VfsError::Stale, true),
        (1, 4, 1, 3, 3, 21, VfsError::Stale, false),
        (1, 4, 1, 5, 4, 21, VfsError::Stale, false),
        (1, 4, 1, 4, 4, 22, VfsError::Stale, false),
        (1, PIECE + 4, 1, PIECE + 5, 4, 21, VfsError::Stale, false),
        (
            1,
            PIECE + 4,
            1,
            2_147_221_505,
            4,
            21,
            VfsError::Protocol,
            true,
        ),
        (2, 4096, 2, 2048, 2048, 21, VfsError::Protocol, true),
        (2, 2048, 9, 2048, 2048, 21, VfsError::Stale, true),
    ] {
        let rig = Rig::new();
        let mut owner = rig.owner();
        let mut mount = rig.mount(&mut owner);
        let (node, handle) = if plan_kind == 1 {
            let node = rig.add_file(&mut mount);
            (node, rig.open_file(&mut mount, node))
        } else {
            (ROOT, rig.open_directory(&mut mount))
        };
        let plan = status_body(&rig.frames, plan_kind, plan_length, [8, 8]);
        let mut fetched = status_body(&rig.frames, kind, length, [8, 8]);
        patch(&mut fetched, 16, version);
        let body = if plan_kind == 2 {
            let (_, mut body) = rig.directory(version);
            body[STATUS_START..].copy_from_slice(&fetched);
            body
        } else {
            data_body(&vec![0; usize::try_from(count).unwrap()], &fetched)
        };
        for broken in [false, true]
            .into_iter()
            .take(if kind == 9 { 2 } else { 1 })
        {
            rig.queue(&[&plan, &body]);
            let answer = if plan_kind == 1 {
                rig.read(&mut mount, &handle, node, 0, 4)
            } else {
                rig.page(&mut mount, &handle, node, Cookie::START)
            };
            refused(answer, error);
            if broken {
                rig.script.read(suspect());
            }
            finish(&mut mount, HeldReply::Answer, ACCEPTED);
            if broken {
                assert_eq!(rig.script.unread(), 1);
            }
            if retired {
                rig.fs_connection.set(rig.fs_connection.get() + 4);
                rig.fs_call.set(0);
            }
        }
        rig.queue(&[&plan]);
        let Reply::Attributes(attrs) = rig.information(&mut mount, &handle, node).outcome.unwrap()
        else {
            panic!("expected status of the live handle");
        };
        assert_eq!(attrs.size.bytes(), u64::from(plan_length));
        finish(&mut mount, HeldReply::Answer, ACCEPTED);
        assert_eq!(
            rig.wire_draw.calls(),
            if kind == 9 {
                4
            } else if retired {
                3
            } else {
                2
            }
        );
    }
}

#[test]
fn exact_read_checks_frame_count_extent_and_kind_before_publication() {
    for (kind, length, count, fault, error, retire) in [
        (1, 524_293, 2, "high count", VfsError::Protocol, true),
        (1, 524_293, 2, "127 octets", VfsError::Protocol, true),
        (1, 524_293, 2, "missing octet", VfsError::Protocol, true),
        (1, 524_293, 2, "trailing octet", VfsError::Protocol, true),
        (1, 524_293, 2, "padding", VfsError::Protocol, true),
        (1, 524_293, 3, "", VfsError::Protocol, true),
        (2, 524_293, 3, "", VfsError::Protocol, true),
        (1, 524_293, 2, "rx cap", VfsError::Protocol, true),
        (1, 524_293, 1, "", VfsError::Protocol, true),
        (1, 262_144, 2, "", VfsError::Protocol, true),
        (1, 262_144, 1, "", VfsError::Stale, false),
        (1, 262_143, 0, "", VfsError::Stale, false),
        (1, 524_293, 2, "upper length", VfsError::Protocol, true),
        (2, 524_293, 2, "", VfsError::Stale, true),
        (9, 524_293, 2, "", VfsError::Stale, true),
        (1, 2_147_221_505, 2, "", VfsError::Protocol, true),
    ] {
        let rig = Rig::new();
        let mut owner = rig.owner();
        let mut mount = rig.mount(&mut owner);
        let node = rig.add_file(&mut mount);
        let handle = rig.open_file(&mut mount, node);
        let plan = rig.file_status(524_293);
        let mut status = status_body(&rig.frames, kind, length, [8, 8]);
        if fault == "upper length" {
            patch(&mut status, 64, 1);
        }
        let mut frame = data_body(&vec![42; count], &status);
        match fault {
            "high count" => patch(&mut frame, 0, 1),
            "127 octets" => frame.truncate(127),
            "missing octet" => frame.truncate(frame.len() - 1),
            "trailing octet" => frame.push(0),
            "padding" => {
                frame.splice(10..10, [0, 0]);
            }
            "rx cap" => frame.resize(2051, 0),
            _ => (),
        }
        let before = rig.calls().len();
        rig.queue(&[&plan, &frame]);
        refused(rig.read(&mut mount, &handle, node, 262_143, 2), error);
        finish(&mut mount, HeldReply::Answer, ACCEPTED);
        assert_eq!(rig.data_requests(before), [(VOLUME, 262_143, 2)], "{fault}");
        if retire {
            rig.fs_connection.set(rig.fs_connection.get() + 4);
            rig.fs_call.set(0);
        }
        rig.queue(&[&plan, &data_body(b"ok", &plan)]);
        let Reply::Data(data) = rig
            .read(&mut mount, &handle, node, 262_143, 2)
            .outcome
            .unwrap()
        else {
            panic!("expected a fresh read after {fault}");
        };
        assert_eq!(data.as_bytes(), b"ok", "{fault}");
        finish(&mut mount, HeldReply::Answer, ACCEPTED);
        assert_eq!(rig.wire_draw.calls(), if retire { 3 } else { 2 }, "{fault}");
    }
}

#[test]
fn proof_refusals_withhold_handles_and_empty_reads() {
    for (length, kind, fetched, version, count, fault, error, retire) in [
        (4, 1, 5, 21, 1, "", VfsError::Stale, false),
        (524_293, 1, 524_292, 21, 1, "", VfsError::Stale, false),
        (4, 1, 0, 21, 0, "", VfsError::Stale, false),
        (4, 1, 4, 22, 1, "", VfsError::Stale, false),
        (0, 1, 1, 21, 1, "", VfsError::Stale, false),
        (0, 1, 0, 22, 0, "", VfsError::Stale, false),
        (4, 1, 4, 21, 0, "", VfsError::Protocol, true),
        (0, 1, 0, 21, 1, "", VfsError::Protocol, true),
        (0, 1, 2, 21, 2, "", VfsError::Protocol, true),
        (0, 2, 0, 21, 0, "", VfsError::Stale, true),
        (0, 1, 0, 21, 0, "missing tail", VfsError::Protocol, true),
        (0, 1, 0, 21, 0, "upper length", VfsError::Protocol, true),
    ] {
        let rig = Rig::new();
        let mut owner = rig.owner();
        let mut mount = rig.mount(&mut owner);
        let node = rig.add_file(&mut mount);
        let handle = rig.open_file(&mut mount, node);
        let plan = rig.file_status(length);
        let mut status = status_body(&rig.frames, kind, fetched, [8, 8]);
        patch(&mut status, 16, version);
        if fault == "upper length" {
            patch(&mut status, 64, 1);
        }
        let mut frame = data_body(&vec![42; count], &status);
        if fault == "missing tail" {
            frame.pop();
        }
        for opening in [true, false] {
            let before = rig.calls().len();
            rig.queue(&[&plan, &frame]);
            if opening {
                let (env, caller) = rig.caller(&mut mount);
                refused(
                    mount.answer(
                        &env,
                        MountRequest::Open {
                            caller: &caller,
                            open: regular_open(node),
                        },
                    ),
                    error,
                );
            } else {
                refused(
                    rig.read(&mut mount, &handle, node, u64::from(length), 1),
                    error,
                );
            }
            finish(&mut mount, HeldReply::Answer, ACCEPTED);
            assert_eq!(rig.data_requests(before), [(VOLUME, 0, 1)]);
            if retire {
                rig.fs_connection.set(rig.fs_connection.get() + 4);
                rig.fs_call.set(0);
            }
        }
        let payload = if length == 0 { &[][..] } else { &b"X"[..] };
        let next = rig.open_file_with_status(&mut mount, node, &plan, payload);
        assert_eq!(next.handle().0, 2);
        assert_eq!(rig.wire_draw.calls(), if retire { 4 } else { 2 }, "{fault}");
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
fn final_read_drain_fences_breaks_and_resets_and_allows_harmless_packets() {
    use crate::script::{abort, callback, completion, peer, reply};
    use crate::vl_fs::wire_words;

    let named_break = packet(
        [81, 12, 1, 1, 1],
        1,
        5,
        1,
        &wire_words(&[204, 1, VOLUME + 1, 2, 2, 1, 0, 0, 0]),
    );
    let mut jumbo = named_break.clone();
    jumbo[21] = 0x24;
    let mut wrong_service = named_break.clone();
    wrong_service[27] = 2;
    let mut wrong_index = named_break.clone();
    wrong_index[23] = 1;
    let other = ironafs_rx::Peer((NEXT_ADDRESS, 7000).into());
    for (label, bytes, source, expected) in [
        (
            "acceptor jumbo from another address",
            jumbo,
            other,
            Err(VfsError::Stale),
        ),
        ("plain break", named_break, peer(), Err(VfsError::Stale)),
        (
            "wrong break service",
            wrong_service,
            peer(),
            Err(VfsError::Stale),
        ),
        (
            "wrong break index",
            wrong_index,
            peer(),
            Err(VfsError::Stale),
        ),
        (
            "extended break",
            packet([81, 12, 1, 1, 1], 1, 5, 1, &65540_u32.to_be_bytes()),
            other,
            Err(VfsError::Stale),
        ),
        ("213 reset", callback(2), peer(), Err(VfsError::Stale)),
        (
            "silent 205 reset",
            packet([81, 12, 1, 1, 1], 1, 5, 1, &205_u32.to_be_bytes()),
            other,
            Err(VfsError::Stale),
        ),
        ("identity question", callback(1), peer(), Ok(())),
        ("late ACK", completion(1, 2), peer(), Ok(())),
        ("unmatched ABORT", abort(), other, Ok(())),
        ("late DATA", reply(1, b"late"), peer(), Ok(())),
    ] {
        for idle in [false, true] {
            let rig = Rig::new();
            let mut owner = rig.owner();
            if idle {
                owner = owner.with_idle_service(Arc::new(Flag::default())).unwrap();
            }
            let mut mount = rig.mount(&mut owner);
            let node = rig.add_file(&mut mount);
            let file = rig.open_file(&mut mount, node);
            let status = rig.file_status(4);
            rig.queue(&[&status, &data_body(b"data", &status)]);
            let Reply::Data(bytes_held) = rig.read(&mut mount, &file, node, 0, 4).outcome.unwrap()
            else {
                panic!("expected a prepared read");
            };
            assert_eq!(bytes_held.as_bytes(), b"data");
            let writes = rig.script.writes();
            rig.script.read_at(source, LOCAL, false, bytes.clone());
            assert_eq!(mount.check(HeldReply::Answer), expected, "{label}");
            assert_eq!(rig.script.unread(), 0, "{label}");
            assert_eq!(rig.script.writes(), writes, "{label}");
            mount.settle(if expected.is_ok() {
                ACCEPTED
            } else {
                SettledReply::NotAccepted
            });
            assert!(!mount.end());
        }
    }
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

#[test]
fn unsupported_open_shapes_stop_before_rpc() {
    let rig = Rig::new();
    let mut owner = rig.owner();
    let mut mount = rig.mount(&mut owner);
    let base = regular_open(ROOT);
    let before = rig.calls();
    for (open, error) in [
        (
            Open {
                target: OpenTarget::Entry {
                    parent: ROOT,
                    name: Name::new(b"file").unwrap(),
                },
                ..base.clone()
            },
            VfsError::NotSupported,
        ),
        (
            Open {
                stream: Some(Name::new(b"stream").unwrap()),
                ..base.clone()
            },
            VfsError::NotSupported,
        ),
        (
            Open {
                share: ShareAccess::from_bits(0).unwrap(),
                ..base.clone()
            },
            VfsError::NotSupported,
        ),
        (
            Open {
                access: AccessMode::Write,
                ..base.clone()
            },
            VfsError::ReadOnly,
        ),
        (
            Open {
                access: AccessMode::ReadWrite,
                ..base.clone()
            },
            VfsError::ReadOnly,
        ),
        (
            Open {
                flags: OpenFlags::from_bits(OpenFlags::TRUNCATE).unwrap(),
                ..base.clone()
            },
            VfsError::ReadOnly,
        ),
        (
            Open {
                flags: OpenFlags::from_bits(OpenFlags::APPEND).unwrap(),
                ..base.clone()
            },
            VfsError::ReadOnly,
        ),
        (
            Open {
                disposition: Disposition::Create,
                ..base.clone()
            },
            VfsError::OutOfRange,
        ),
        (
            Open {
                access: AccessMode::AttributesOnly,
                ..base.clone()
            },
            VfsError::NotSupported,
        ),
        (
            Open {
                flags: OpenFlags::from_bits(OpenFlags::DIRECTORY).unwrap(),
                ..base
            },
            VfsError::NotSupported,
        ),
    ] {
        let (env, caller) = rig.caller(&mut mount);
        refused(
            mount.answer(
                &env,
                MountRequest::Open {
                    caller: &caller,
                    open,
                },
            ),
            error,
        );
        finish(&mut mount, HeldReply::Answer, ACCEPTED);
        assert_eq!(rig.calls(), before);
    }
}

#[test]
fn attributes_use_wire_extent_permissions_and_time() {
    let rig = Rig::new();
    let mut owner = rig.owner();
    let mut mount = rig.mount(&mut owner);
    for (kind, size, mode, seconds, expected) in [
        (2, 53_248, 0o6751, 1_700_000_000, Ok(0o751)),
        (2, 2048, 0o751, 1 << 31, Err(VfsError::Protocol)),
        (9, 4, 0o751, 1_700_000_000, Err(VfsError::NotSupported)),
    ] {
        let mut status = status_body(&rig.frames, kind, size, [8, 8]);
        patch(&mut status, 36, mode);
        patch(&mut status, 52, seconds);
        rig.queue(&[&status]);
        let (env, caller) = rig.caller(&mut mount);
        let result = mount.answer(
            &env,
            MountRequest::GetAttributes {
                caller: &caller,
                node: ROOT,
            },
        );
        match expected {
            Ok(permissions) => {
                let Reply::Attributes(attrs) = result.outcome.unwrap() else {
                    panic!("expected attributes");
                };
                assert_eq!(attrs.mode.bits(), permissions);
                assert_eq!(attrs.size.bytes(), u64::from(size));
            }
            Err(error) => refused(result, error),
        }
        finish(&mut mount, HeldReply::Answer, ACCEPTED);
    }
}

#[test]
fn unqualified_status_precedes_kind_and_rights() {
    let rig = Rig::new();
    let mut owner = rig.owner();
    let mut mount = rig.mount(&mut owner);
    let file = rig.add_file(&mut mount);
    let opened = rig.open_file(&mut mount, file);
    let dir = rig.open_directory(&mut mount);
    let unqualified_link = status_body(&rig.frames, 3, 1 << 31, [0, 0]);
    let unqualified_kind = status_body(&rig.frames, 9, 1 << 31, [0, 0]);
    let denied_with_no_length = status_body(&rig.frames, 2, 1 << 31, [0, 0]);
    let oversized_dir = status_body(&rig.frames, 2, 53_248, [0, 0]);
    let oversized_file = rig.file_status(2_147_221_505);

    for (status, error) in [
        (&unqualified_link, VfsError::Protocol),
        (&unqualified_kind, VfsError::Protocol),
        (&oversized_file, VfsError::NotSupported),
        (&oversized_dir, VfsError::Protocol),
    ] {
        rig.queue(&[status]);
        let (env, caller) = rig.caller(&mut mount);
        refused(
            mount.answer(
                &env,
                MountRequest::Access {
                    caller: &caller,
                    node: file,
                    mask: AccessMask::from_bits(0).unwrap(),
                },
            ),
            error,
        );
        finish(&mut mount, HeldReply::Answer, ACCEPTED);
    }
    rig.queue(&[&unqualified_link]);
    refused(
        rig.information(&mut mount, &opened, file),
        VfsError::Protocol,
    );
    finish(&mut mount, HeldReply::Answer, ACCEPTED);

    rig.queue(&[&oversized_file]);
    let Reply::Attributes(attrs) = rig.information(&mut mount, &opened, file).outcome.unwrap()
    else {
        panic!("expected file attributes");
    };
    assert_eq!(attrs.size.bytes(), 2_147_221_505);
    finish(&mut mount, HeldReply::Answer, ACCEPTED);

    for status in [&denied_with_no_length, &oversized_dir, &unqualified_kind] {
        let before = rig.calls().len();
        rig.queue(&[status]);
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

        rig.queue(&[status]);
        refused(
            rig.page(&mut mount, &dir, ROOT, Cookie::START),
            VfsError::Protocol,
        );
        finish(&mut mount, HeldReply::Answer, ACCEPTED);

        rig.queue(&[status]);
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
        assert_eq!(
            &rig.calls()[before..],
            &[527, 533, 132, 527, 533, 132, 527, 533, 132]
        );
    }
}

#[test]
fn crossed_status_sends_no_data_and_crossed_parent_records_no_lookup() {
    let rig = Rig::new();
    let mut owner = rig.owner();
    let mut mount = rig.mount(&mut owner);
    let node = rig.add_file(&mut mount);
    let file = rig.open_file(&mut mount, node);
    let status = rig.file_status(4);
    let unknown = status_body(&rig.frames, 9, 4, [8, 8]);
    let before = rig.calls().len();
    let draws = rig.wire_draw.calls();
    rig.queue(&[]);
    rig.script.read(suspect());
    rig.fs(&unknown);
    rig.fs(&status);
    let completion = rig.information(&mut mount, &file, node);
    assert_eq!(&rig.calls()[before..], &[527, 533, 132, 132]);
    assert_eq!(rig.wire_draw.calls(), draws);
    let Reply::Attributes(attrs) = completion.outcome.unwrap() else {
        panic!("expected the retried status");
    };
    assert_eq!(attrs.size.bytes(), 4);
    finish(&mut mount, HeldReply::Answer, ACCEPTED);

    let before = rig.calls().len();
    rig.queue(&[]);
    for _ in 0..2 {
        rig.script.read(suspect());
        rig.fs(&status);
    }
    refused(rig.read(&mut mount, &file, node, 0, 4), VfsError::Stale);
    finish(&mut mount, HeldReply::Answer, ACCEPTED);
    assert_eq!(&rig.calls()[before..], &[527, 533, 132, 132]);

    let (parent, contents) = rig.directory(21);
    rig.queue(&[&parent, &contents]);
    rig.script.read(suspect());
    rig.fs(&status);
    rig.fs(&status);
    let (env, caller) = rig.caller(&mut mount);
    let reserved = entry(mount.answer(
        &env,
        MountRequest::Lookup {
            caller: &caller,
            parent: ROOT,
            name: Name::new(b"mid.bin").unwrap(),
        },
    ));
    assert_eq!(mount.check(HeldReply::Answer), Err(VfsError::Stale));
    mount.settle(SettledReply::NotAccepted);
    assert!(!mount.end());
    let before = rig.calls().len();
    let (env, caller) = rig.caller(&mut mount);
    refused(
        mount.answer(
            &env,
            MountRequest::GetAttributes {
                caller: &caller,
                node: reserved,
            },
        ),
        VfsError::Stale,
    );
    finish(&mut mount, HeldReply::Answer, ACCEPTED);
    assert_eq!(rig.calls().len(), before);
}
