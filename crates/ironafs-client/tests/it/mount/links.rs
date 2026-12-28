// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Scripted file-service replies for mount READLINK.

use super::*;
use ironafs_proto::{
    FileId, Uniquifier, Vnode, VolumeId,
    fs::{FetchStatus, LinkKind},
};

pub(super) fn link_status(rig: &Rig, mode: u32, length: usize, mask: u32) -> Vec<u8> {
    let mut status = status_body(&rig.frames, 3, u32::try_from(length).unwrap(), [mask; 2]);
    patch(&mut status, 36, mode);
    status
}

fn read_link(rig: &Rig, mount: &mut Runner<'_, '_>, node: NodeId) -> Completion {
    let (env, caller) = rig.caller(mount);
    mount.answer(
        &env,
        MountRequest::ReadLink {
            caller: &caller,
            node,
        },
    )
}

#[track_caller]
fn exact_target(completion: Completion, expected: &[u8]) {
    let Reply::LinkTarget(target) = completion.outcome.unwrap() else {
        panic!("expected a link target");
    };
    assert_eq!(target.as_bytes(), expected);
}

#[test]
fn mount_cell_and_config_cell_accept_the_same_grammar() {
    let rig = Rig::new();
    let wire = link_status(&rig, 0o644, 4, 8);
    let status = FetchStatus::new(FileId {
        volume: VolumeId(VOLUME),
        vnode: Vnode(2),
        uniquifier: Uniquifier(1),
    })
    .unwrap()
    .decode(&wire)
    .unwrap()
    .status;
    let label = "a".repeat(63);
    let longest = format!("{label}.{label}.{label}.{}", "b".repeat(61));
    assert_eq!(longest.len(), 253);
    for (cell, accepted) in [
        (b"a".as_slice(), true),
        (b"A-b.2.XN--bcher-kva.", true),
        (label.as_bytes(), true),
        (longest.as_bytes(), true),
        (format!("{longest}.").as_bytes(), true),
        (b"", false),
        (b".", false),
        (b"..", false),
        (b"a..", false),
        (b".a", false),
        (b"a..b", false),
        (b"-a", false),
        (b"a-", false),
        (b"a_b", false),
        (b"a\x80", false),
        (b"a b", false),
        (b"a\0b", false),
        (b"a/b", false),
        (b"a:b", false),
        (format!("{label}a").as_bytes(), false),
        (format!("{longest}b").as_bytes(), false),
        (format!("{longest}b.").as_bytes(), false),
    ] {
        assert_eq!(
            CellName::new(cell).is_ok(),
            accepted,
            "config cell {cell:?}"
        );
        let mut target = b"#".to_vec();
        target.extend_from_slice(cell);
        target.extend_from_slice(b":v.");
        let kind = if accepted {
            LinkKind::MountPoint
        } else {
            LinkKind::Unrecognized
        };
        assert_eq!(
            status.link_kind(Some(&target)),
            Some(kind),
            "mount cell {cell:?}"
        );
    }
}

#[test]
fn access_and_readlink_share_the_length_bound_for_a_link() {
    let rig = Rig::new();
    let mut owner = rig.owner();
    let mut mount = rig.mount(&mut owner);
    let node = rig.add_file(&mut mount);
    for (length, valid) in [
        (0, false),
        (1, true),
        (4095, true),
        (4096, false),
        (4097, false),
    ] {
        let status = link_status(&rig, 0o755, length, 8);
        rig.queue(&[&status]);
        let (env, caller) = rig.caller(&mut mount);
        let before = rig.calls().len();
        let answer = mount.answer(
            &env,
            MountRequest::Access {
                caller: &caller,
                node,
                mask: AccessMask::from_bits(0).unwrap(),
            },
        );
        if valid {
            assert!(matches!(answer.outcome, Ok(Reply::Done)), "length {length}");
        } else {
            refused(answer, VfsError::Protocol);
        }
        finish(&mut mount, HeldReply::Answer, ACCEPTED);
        assert_eq!(&rig.calls()[before..], &[527, 533, 132]);

        let target = vec![b'a'; length];
        let reply = data_body(&target, &status);
        if valid {
            rig.queue(&[&status, &reply]);
            exact_target(read_link(&rig, &mut mount, node), &target);
        } else {
            rig.queue(&[&status]);
            refused(read_link(&rig, &mut mount, node), VfsError::Protocol);
        }
        finish(&mut mount, HeldReply::Answer, ACCEPTED);

        rig.queue(&[&status]);
        let (env, caller) = rig.caller(&mut mount);
        let answer = mount.answer(
            &env,
            MountRequest::GetAttributes {
                caller: &caller,
                node,
            },
        );
        let Reply::Attributes(attrs) = answer.outcome.unwrap() else {
            panic!("expected link attributes");
        };
        assert_eq!(attrs.kind, NodeKind::SymbolicLink);
        assert_eq!(attrs.size.bytes(), length as u64);
        finish(&mut mount, HeldReply::Answer, ACCEPTED);

        if matches!(length, 0 | 4096) {
            let answer = rig.lookup_with_status(&mut mount, b"small.txt", 21, &status);
            let Reply::Entry(attrs) = answer.outcome.unwrap() else {
                panic!("expected a link entry");
            };
            assert_eq!(attrs.kind, NodeKind::SymbolicLink);
            assert_eq!(attrs.size.bytes(), length as u64);
            finish(&mut mount, HeldReply::Answer, ACCEPTED);
        }
    }
}

#[test]
fn no_execute_link_refusals_are_checked() {
    let rig = Rig::new();
    let mut owner = rig.owner();
    let mut mount = rig.mount(&mut owner);
    let node = rig.add_file(&mut mount);
    let status = link_status(&rig, 0o644, 4, 8);
    let operations: [fn(&CallerCap, NodeId) -> MountRequest<'_>; 3] = [
        |caller, node| MountRequest::GetAttributes { caller, node },
        |caller, node| MountRequest::Access {
            caller,
            node,
            mask: AccessMask::from_bits(0).unwrap(),
        },
        |caller, node| MountRequest::Access {
            caller,
            node,
            mask: AccessMask::from_bits(AccessMask::EXECUTE).unwrap(),
        },
    ];
    for broken in [false, true] {
        refused(
            rig.lookup_with_status(&mut mount, b"small.txt", 21, &status),
            VfsError::NotSupported,
        );
        verdicts::check_refusal(&rig, &mut mount, broken);
        for operation in operations {
            let before = rig.calls().len();
            rig.queue(&[&status]);
            let (env, caller) = rig.caller(&mut mount);
            refused(
                mount.answer(&env, operation(&caller, node)),
                VfsError::NotSupported,
            );
            verdicts::check_refusal(&rig, &mut mount, broken);
            assert_eq!(&rig.calls()[before..], &[527, 533, 132]);
        }
    }
}

#[test]
fn symbolic_link_refuses_file_and_directory_operations() {
    let rig = Rig::new();
    let mut owner = rig.owner();
    let mut mount = rig.mount(&mut owner);
    let node = rig.add_file(&mut mount);
    let status = link_status(&rig, 0o755, 4, 8);
    let operations: [fn(&CallerCap, NodeId) -> MountRequest<'_>; 3] = [
        |caller, node| MountRequest::Open {
            caller,
            open: regular_open(node),
        },
        |caller, node| MountRequest::OpenDirectory { caller, node },
        |caller, parent| MountRequest::Lookup {
            caller,
            parent,
            name: Name::new(b"small.txt").unwrap(),
        },
    ];
    for broken in [false, true] {
        for operation in operations {
            rig.queue(&[&status]);
            let before = rig.calls().len();
            let (env, caller) = rig.caller(&mut mount);
            refused(
                mount.answer(&env, operation(&caller, node)),
                VfsError::NotSupported,
            );
            verdicts::check_refusal(&rig, &mut mount, broken);
            assert_eq!(&rig.calls()[before..], &[527, 533, 132]);
        }
    }
}

#[test]
fn link_fetch_returns_all_octets_with_lookup_alone() {
    let rig = Rig::new();
    let mut owner = rig.owner();
    let mut mount = rig.mount(&mut owner);
    let node = rig.add_file(&mut mount);
    let mut largest = vec![b'a'; 4095];
    largest[4094] = 0xff;
    for bytes in [b"./a\xff\n".as_slice(), &largest] {
        let status = link_status(&rig, 0o641, bytes.len(), 8);
        rig.queue(&[&status, &data_body(bytes, &status)]);
        let before = rig.calls().len();
        exact_target(read_link(&rig, &mut mount, node), bytes);
        finish(&mut mount, HeldReply::Answer, ACCEPTED);
        assert_eq!(&rig.calls()[before..], &[527, 533, 132, 65_537]);
        let requests = requests_on_wire(&rig.script);
        assert_eq!(
            &requests[before + 2].0[32..44],
            &requests[before + 3].0[32..44]
        );
    }
}

#[test]
fn link_refuses_a_short_reply() {
    for length in [4, 3] {
        let rig = Rig::new();
        let mut owner = rig.owner();
        let mut mount = rig.mount(&mut owner);
        let node = rig.add_file(&mut mount);
        let planned = link_status(&rig, 0o755, 4, 8);
        let received = link_status(&rig, 0o755, length, 8);
        rig.queue(&[&planned, &data_body(b"abc", &received)]);
        refused(read_link(&rig, &mut mount, node), VfsError::Protocol);
        finish(&mut mount, HeldReply::Answer, ACCEPTED);
    }
}

#[test]
fn link_refuses_empty_and_overlong_planning_lengths_before_fetch() {
    for length in [0, 4096] {
        let rig = Rig::new();
        let mut owner = rig.owner();
        let mut mount = rig.mount(&mut owner);
        let node = rig.add_file(&mut mount);
        let status = link_status(&rig, 0o755, length, 8);
        rig.queue(&[&status, &data_body(&vec![b'a'; length], &status)]);
        let before = rig.calls().len();
        refused(read_link(&rig, &mut mount, node), VfsError::Protocol);
        finish(&mut mount, HeldReply::Answer, ACCEPTED);
        assert_eq!(&rig.calls()[before..], &[527, 533, 132], "length {length}");
    }
}

#[test]
fn link_refuses_a_zero_octet() {
    let rig = Rig::new();
    let mut owner = rig.owner();
    let mut mount = rig.mount(&mut owner);
    let node = rig.add_file(&mut mount);
    let status = link_status(&rig, 0o755, 4, 8);
    rig.queue(&[&status, &data_body(b"ab\0c", &status)]);
    refused(read_link(&rig, &mut mount, node), VfsError::Protocol);
    finish(&mut mount, HeldReply::Answer, ACCEPTED);
}

#[test]
fn link_refetches_after_success_and_respects_the_current_server_refusal() {
    let rig = Rig::new();
    let mut owner = rig.owner();
    let mut mount = rig.mount(&mut owner);
    let node = rig.add_file(&mut mount);
    let status = link_status(&rig, 0o755, 4, 8);
    for target in [b"old!", b"new!"] {
        rig.queue(&[&status, &data_body(target, &status)]);
        exact_target(read_link(&rig, &mut mount, node), target);
        finish(&mut mount, HeldReply::Answer, ACCEPTED);
    }
    let read_only = link_status(&rig, 0o755, 4, 1);
    rig.queue(&[&read_only]);
    rig.abort(13);
    refused(read_link(&rig, &mut mount, node), VfsError::Protocol);
    finish(&mut mount, HeldReply::Answer, ACCEPTED);
}

#[test]
fn link_cannot_use_another_callers_authority() {
    let rig = Rig::new();
    let mut owner = rig.owner();
    let mut mount = rig.mount(&mut owner);
    let node = rig.add_file(&mut mount);
    let status = link_status(&rig, 0o755, 4, 8);
    let data = data_body(b"data", &status);
    let (env, previous) = rig.caller(&mut mount);
    rig.queue(&[&status, &data]);
    exact_target(
        mount.answer(
            &env,
            MountRequest::ReadLink {
                caller: &previous,
                node,
            },
        ),
        b"data",
    );
    finish(&mut mount, HeldReply::Answer, ACCEPTED);

    let before = rig.calls();
    let (env, _current) = rig.caller(&mut mount);
    rig.queue(&[&status, &data]);
    refused(
        mount.answer(
            &env,
            MountRequest::ReadLink {
                caller: &previous,
                node,
            },
        ),
        VfsError::Stale,
    );
    finish(&mut mount, HeldReply::Answer, ACCEPTED);
    assert_eq!(rig.calls(), before);
}

#[test]
fn link_that_changed_since_the_previous_request_is_refused() {
    let rig = Rig::new();
    let mut owner = rig.owner();
    let mut mount = rig.mount(&mut owner);
    let node = rig.add_file(&mut mount);
    let status = link_status(&rig, 0o755, 4, 8);
    rig.queue(&[&status, &data_body(b"data", &status)]);
    exact_target(read_link(&rig, &mut mount, node), b"data");
    finish(&mut mount, HeldReply::Answer, ACCEPTED);

    for (kind, length, mode) in [
        (1, 4, 0o755),
        (2, 2048, 0o755),
        (3, 4, 0o644),
        (9, 4, 0o755),
    ] {
        let mut changed = link_status(&rig, mode, length, 8);
        patch(&mut changed, 4, kind);
        for broken in [false, true] {
            rig.queue(&[&changed]);
            let before = rig.calls().len();
            refused(read_link(&rig, &mut mount, node), VfsError::NotSupported);
            verdicts::check_refusal(&rig, &mut mount, broken);
            assert_eq!(&rig.calls()[before..], &[527, 533, 132]);
        }
    }
    assert_eq!(rig.wire_draw.calls(), 2);
}

#[test]
fn link_rechecks_the_data_reply_kind_and_version() {
    for (kind, length, mode, version, bytes, error, retired) in [
        (1, 4, 0o755, 21, b"data".as_slice(), VfsError::Stale, true),
        (2, 3, 0o755, 21, b"abc", VfsError::Stale, true),
        (9, 4, 0o755, 21, b"data", VfsError::Stale, true),
        (3, 4, 0o644, 21, b"#v1.", VfsError::Stale, true),
        (3, 3, 0o644, 21, b"#v.", VfsError::Stale, true),
        (3, 3, 0o755, 21, b"abc", VfsError::Protocol, true),
        (3, 4, 0o755, 21, b"abc", VfsError::Protocol, true),
        (3, 4, 0o755, 21, b"ab\0c", VfsError::Protocol, true),
        (3, 4, 0o755, 99, b"data", VfsError::Stale, false),
    ] {
        let rig = Rig::new();
        let mut owner = rig.owner();
        let mut mount = rig.mount(&mut owner);
        let node = rig.add_file(&mut mount);
        let planned = link_status(&rig, 0o755, 4, 8);
        let mut received = link_status(&rig, mode, length, 8);
        patch(&mut received, 4, kind);
        patch(&mut received, 16, version);
        rig.queue(&[&planned, &data_body(bytes, &received)]);
        refused(read_link(&rig, &mut mount, node), error);
        finish(&mut mount, HeldReply::Answer, ACCEPTED);
        if retired {
            rig.fs_connection.set(rig.fs_connection.get() + 4);
            rig.fs_call.set(0);
        }
        rig.queue(&[&planned, &data_body(b"data", &planned)]);
        exact_target(read_link(&rig, &mut mount, node), b"data");
        finish(&mut mount, HeldReply::Answer, ACCEPTED);
        assert_eq!(rig.wire_draw.calls(), if retired { 3 } else { 2 });
    }
}

#[test]
fn link_target_cannot_pass_a_crossed_publication_fence() {
    let rig = Rig::new();
    let mut owner = rig.owner();
    let mut mount = rig.mount(&mut owner);
    let node = rig.add_file(&mut mount);
    let status = link_status(&rig, 0o755, 4, 8);
    rig.queue(&[&status, &data_body(b"data", &status)]);
    exact_target(read_link(&rig, &mut mount, node), b"data");
    rig.script.read(suspect());
    assert_eq!(mount.check(HeldReply::Answer), Err(VfsError::Stale));
    mount.settle(SettledReply::NotAccepted);
}
