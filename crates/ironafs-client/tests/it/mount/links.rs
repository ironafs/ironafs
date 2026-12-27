// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Scripted file-service replies for mount READLINK.

use super::*;

fn link_status(rig: &Rig, mode: u32, length: usize, mask: u32) -> Vec<u8> {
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

    let changed = link_status(&rig, 0o644, 4, 8);
    rig.queue(&[&changed, &data_body(b"#v1.", &changed)]);
    let before = rig.calls().len();
    refused(read_link(&rig, &mut mount, node), VfsError::NotSupported);
    finish(&mut mount, HeldReply::Answer, ACCEPTED);
    assert_eq!(&rig.calls()[before..], &[527, 533, 132]);
}

#[test]
fn link_rechecks_the_data_reply_kind_and_version() {
    for (word, value) in [(4, 1), (16, 99), (36, 0o644)] {
        let rig = Rig::new();
        let mut owner = rig.owner();
        let mut mount = rig.mount(&mut owner);
        let node = rig.add_file(&mut mount);
        let planned = link_status(&rig, 0o755, 4, 8);
        let mut received = planned.clone();
        patch(&mut received, word, value);
        rig.queue(&[&planned, &data_body(b"#v1.", &received)]);
        refused(read_link(&rig, &mut mount, node), VfsError::Stale);
        finish(&mut mount, HeldReply::Answer, ACCEPTED);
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
