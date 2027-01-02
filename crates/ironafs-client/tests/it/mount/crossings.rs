// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Two-name qualification through the mount entry point.

use std::rc::Rc;

use super::*;
use ironafs_client::SendCutoff;

mod depth;
mod matrix;
mod routes;

const BLOCK: usize = 262_144;

use crate::{
    script::{PanicCutoff, UnexpectedCutoff, answer, callback},
    vl_fs::crossing::{self, SECOND},
};

fn second_entry(rig: &Rig, volume: u32) -> Vec<u8> {
    crossing::second_entry(&rig.frames, volume)
}

pub(super) fn start<'a, 'rig>(
    rig: &'rig Rig,
    owner: &'a mut Owner<'rig, Script>,
) -> Result<Runner<'a, 'rig>, VfsError> {
    MountRunner::start_two_volumes(
        owner,
        rig.mount_config(&[FILE]),
        SECOND,
        Mint::new(),
        &rig.cap_draw,
        Arc::new(Flag::default()),
    )
}

fn queue_start_locations(rig: &Rig) {
    let address = &rig.frames.replies[1];
    rig.location(&rig.frames.replies[0], Some(address));
    rig.queue_location(&second_entry(rig, VOLUME + 2), Some(address));
}

pub(super) fn qualified_start(rig: &Rig) {
    queue_start_locations(rig);
    rig.fs(&rig.frames.replies[2]);
    rig.fs(&rig.frames.replies[2]);
}

#[test]
fn two_volume_start_survives_first_contact() {
    let rig = Rig::new();
    let mut owner = rig.owner();
    queue_start_locations(&rig);
    rig.script.read(callback(1));
    rig.script.read(callback(2));
    for _ in 0..3 {
        rig.fs(&rig.frames.replies[2]);
    }

    assert_eq!(start(&rig, &mut owner).unwrap().root(), ROOT);
    assert_eq!(rig.calls(), [527, 533, 527, 533, 132, 132, 132]);
    let sends = requests_on_wire(&rig.script);
    for ((packet, _), volume) in sends[4..].iter().zip([VOLUME, VOLUME, VOLUME + 2]) {
        assert_eq!(&packet[32..36], &volume.to_be_bytes());
    }
}

#[test]
fn two_volume_start_refuses_a_break_during_the_repeat() {
    let rig = Rig::new();
    let mut owner = rig.owner();
    queue_start_locations(&rig);
    rig.script.read(callback(1));
    rig.script.read(callback(2));
    rig.fs(&rig.frames.replies[2]);
    rig.script.read(callback(3));
    for _ in 0..3 {
        rig.fs(&rig.frames.replies[2]);
    }

    assert_eq!(start(&rig, &mut owner).unwrap_err(), VfsError::Stale);
    assert_eq!(rig.calls(), [527, 533, 527, 533, 132, 132]);
    assert_eq!(rig.script.unread(), 2);
}

#[test]
fn two_volume_start_does_not_repeat_a_malformed_crossed_root() {
    let rig = Rig::new();
    let mut owner = rig.owner();
    queue_start_locations(&rig);
    rig.script.read(callback(2));
    let status = &rig.frames.replies[2];
    rig.fs(&status[..status.len() - 4]);
    rig.fs(status);
    rig.fs(status);

    assert_eq!(start(&rig, &mut owner).unwrap_err(), VfsError::Stale);
    assert_eq!(rig.calls(), [527, 533, 527, 533, 132]);
    assert_eq!(rig.script.unread(), 2);
}

#[test]
fn limited_two_volume_start_survives_first_contact() {
    let rig = Rig::new();
    let mut owner = rig.limited_owner(&UnexpectedCutoff);
    queue_start_locations(&rig);
    rig.script.read(callback(1));
    rig.script.read(callback(2));
    for _ in 0..3 {
        rig.fs(&rig.frames.replies[2]);
    }

    assert_eq!(start(&rig, &mut owner).unwrap().root(), ROOT);
    assert_eq!(rig.calls(), [527, 533, 527, 533, 132, 132, 132]);
    assert_eq!(
        rig.script
            .writes()
            .into_iter()
            .filter(|packet| packet[21] & 1 == 0)
            .collect::<Vec<_>>(),
        [answer(1), answer(2)]
    );
    assert_eq!(rig.script.unread(), 0);
}

#[test]
fn sending_mark_cuts_off_the_first_root_repeat() {
    let rig = Rig::new();
    let mut owner = rig.limited_owner(&PanicCutoff);
    queue_start_locations(&rig);
    rig.script.read(callback(2));
    let (clock, script) = (rig.time.clone(), rig.script.clone());
    rig.script.after_queued_reads(move || {
        // Cross the sending mark during the first reply's final ACK.
        script.during_next_send(move || {
            clock.suspend(
                LIMITED_MARK
                    .checked_duration_since(clock.boot().unwrap())
                    .unwrap(),
            );
        });
    });
    rig.fs(&rig.frames.replies[2]);
    rig.fs(&rig.frames.replies[2]);

    let stopped = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let _ = start(&rig, &mut owner);
    }))
    .expect_err("sending mark did not cut off startup");
    assert_eq!(*stopped.downcast::<SendCutoff>().unwrap(), SendCutoff::Mark);
    assert_eq!(rig.calls(), [527, 533, 527, 533, 132]);
    assert_eq!(rig.script.writes().last().unwrap()[20], 2, "final ACK");
    assert_eq!(rig.script.unread(), 1);
}

#[test]
fn two_volume_start_refuses_a_reset_during_the_second_root() {
    let rig = Rig::new();
    let mut owner = rig.owner();
    queue_start_locations(&rig);
    rig.fs(&rig.frames.replies[2]);
    rig.script.read(callback(2));
    rig.fs(&rig.frames.replies[2]);
    rig.fs(&rig.frames.replies[2]);

    assert_eq!(start(&rig, &mut owner).unwrap_err(), VfsError::Stale);
    assert_eq!(rig.calls(), [527, 533, 527, 533, 132, 132]);
    assert_eq!(rig.script.unread(), 1);
}

#[test]
fn first_root_repeat_keeps_the_startup_deadline() {
    let rig = Rig::new();
    let mut owner = rig.owner();
    queue_start_locations(&rig);
    rig.script.read(callback(2));
    let (clock, script) = (rig.time.clone(), rig.script.clone());
    rig.script.after_queued_reads(move || {
        clock.suspend(Duration::from_secs(19));
        // After the first reply's final ACK, cross the deadline in the repeat's send.
        let after_ack = script.clone();
        script.during_next_send(move || {
            after_ack.during_next_send(move || clock.suspend(Duration::from_secs(1)));
        });
    });
    rig.fs(&rig.frames.replies[2]);
    rig.fs(&rig.frames.replies[2]);

    assert_eq!(start(&rig, &mut owner).unwrap_err(), VfsError::TimedOut);
    assert_eq!(rig.calls(), [527, 533, 527, 533, 132, 132]);
    assert_eq!(rig.script.unread(), 1);
}

#[test]
fn cancellation_stops_the_first_root_repeat() {
    let rig = Rig::new();
    let mut owner = rig.owner();
    let cancel = Arc::new(Flag::default());
    let sent_at_cancel = Rc::new(Cell::new(None));
    queue_start_locations(&rig);
    rig.script.read(callback(2));
    let (script, flag, sent) = (rig.script.clone(), cancel.clone(), sent_at_cancel.clone());
    rig.script.after_queued_reads(move || {
        let trace = script.clone();
        script.after_next_send(move || {
            let writes = trace.writes();
            assert_eq!(writes.last().unwrap()[20], 2, "first root's final ACK");
            sent.set(Some(writes.len()));
            flag.fire();
        });
    });
    for _ in 0..3 {
        rig.fs(&rig.frames.replies[2]);
    }

    let result = MountRunner::start_two_volumes(
        &mut owner,
        rig.mount_config(&[FILE]),
        SECOND,
        Mint::new(),
        &rig.cap_draw,
        cancel,
    );
    assert_eq!(rig.calls(), [527, 533, 527, 533, 132]);
    assert_eq!(sent_at_cancel.get(), Some(rig.script.writes().len()));
    assert_eq!(rig.script.unread(), 2);
    assert_eq!(result.unwrap_err(), VfsError::Interrupted);
}

#[test]
fn startup_qualifies_both_names_before_either_root() {
    let rig = Rig::new();
    let mut owner = rig.owner();
    qualified_start(&rig);
    let mount = start(&rig, &mut owner).unwrap();
    assert_eq!(mount.root(), ROOT);
    assert_eq!(rig.calls(), [527, 533, 527, 533, 132, 132]);
    let sends = requests_on_wire(&rig.script);
    for ((packet, _), volume) in sends[4..].iter().zip([VOLUME, VOLUME + 2]) {
        assert_eq!(&packet[32..36], &volume.to_be_bytes());
        assert_eq!(&packet[36..40], &1_u32.to_be_bytes());
        assert_eq!(&packet[40..44], &1_u32.to_be_bytes());
    }
}

#[test]
fn two_volume_start_attaches_the_binding_identity() {
    let rig = Rig::new();
    let mut owner = rig.owner();
    qualified_start(&rig);
    let mut mount = start(&rig, &mut owner).unwrap();
    rig.queue(&[&rig.frames.replies[2]]);
    let (envelope, caller) = rig.caller(&mut mount);
    let root = mount.root();
    let answer = mount.answer(
        &envelope,
        MountRequest::GetAttributes {
            caller: &caller,
            node: root,
        },
    );
    let Reply::Attributes(attributes) = answer.outcome.unwrap() else {
        panic!("expected binding root attributes");
    };
    assert_eq!(attributes.node, root);
    assert_eq!(attributes.kind, NodeKind::Directory);
    finish(&mut mount, HeldReply::Answer, ACCEPTED);
    assert_eq!(rig.calls(), [527, 533, 527, 533, 132, 132, 527, 533, 132]);
    let sends = requests_on_wire(&rig.script);
    let (packet, _) = sends.last().unwrap();
    assert_eq!(&packet[32..36], &VOLUME.to_be_bytes());
    assert_eq!(&packet[36..40], &1_u32.to_be_bytes());
    assert_eq!(&packet[40..44], &1_u32.to_be_bytes());
}

#[test]
fn startup_rejects_duplicate_id_and_wrong_uuid_before_second_address() {
    for duplicate in [true, false] {
        let rig = Rig::new();
        let mut owner = rig.owner();
        let mut second = second_entry(&rig, if duplicate { VOLUME } else { VOLUME + 2 });
        if duplicate {
            patch(&mut second, 1008, 0x5000);
        } else {
            patch(&mut second, 264, 0x1234_5678);
        }
        rig.location(&rig.frames.replies[0], Some(&rig.frames.replies[1]));
        rig.queue_location(&second, None);
        assert_eq!(start(&rig, &mut owner).unwrap_err(), VfsError::Stale);
        assert_eq!(rig.calls(), [527, 533, 527]);
    }
}

#[test]
fn startup_checks_the_second_peer_and_both_root_kinds() {
    for (bad_address, bad_root) in [(true, 0), (false, 1), (false, 2)] {
        let rig = Rig::new();
        let mut owner = rig.owner();
        let second = second_entry(&rig, VOLUME + 2);
        let address = &rig.frames.replies[1];
        let mut foreign = address.clone();
        foreign[56..60].copy_from_slice(&NEXT_ADDRESS.octets());
        rig.location(&rig.frames.replies[0], Some(address));
        rig.queue_location(&second, Some(if bad_address { &foreign } else { address }));
        if !bad_address {
            let file = rig.file_status(4);
            rig.fs(if bad_root == 1 {
                &file
            } else {
                &rig.frames.replies[2]
            });
            if bad_root == 2 {
                rig.fs(&rig.file_status(4));
            }
        }
        assert_eq!(
            start(&rig, &mut owner).unwrap_err(),
            if bad_address {
                VfsError::Offline
            } else {
                VfsError::NotADirectory
            }
        );
        assert_eq!(rig.calls(), [527, 533, 527, 533, 132, 132][..4 + bad_root]);
    }
}

#[test]
fn startup_rejects_disallowed_file_port_before_either_root() {
    let rig = Rig::new();
    let permitted = [endpoint(0).0, ironafs_rx::Peer((FILE, 7001).into())];
    let mut owner = rig.owner().with_allowed_endpoints(&permitted);
    rig.location(&rig.frames.replies[0], Some(&rig.frames.replies[1]));
    assert_eq!(start(&rig, &mut owner).unwrap_err(), VfsError::Offline);
    assert_eq!(rig.calls(), [527, 533]);
}

#[test]
fn startup_checks_the_binding_ticket_after_the_second_root() {
    let rig = Rig::new();
    let mut owner = rig.owner();
    qualified_start(&rig);
    rig.script.read(suspect());
    assert_eq!(start(&rig, &mut owner).unwrap_err(), VfsError::Stale);
    assert_eq!(rig.calls(), [527, 533, 527, 533, 132, 132]);
}

#[test]
fn startup_refuses_expiry_while_draining_after_both_roots() {
    let rig = Rig::new();
    let mut owner = rig.owner();
    qualified_start(&rig);
    let clock = rig.time.clone();
    rig.script
        .after_queued_reads(move || clock.suspend(Duration::from_secs(20)));
    assert_eq!(start(&rig, &mut owner).unwrap_err(), VfsError::TimedOut);
    assert_eq!(rig.calls(), [527, 533, 527, 533, 132, 132]);
}

#[test]
fn startup_stops_at_an_unavailable_root() {
    for roots in [1, 2] {
        let rig = Rig::new();
        let mut owner = rig.owner();
        let second = second_entry(&rig, VOLUME + 2);
        let address = &rig.frames.replies[1];
        rig.location(&rig.frames.replies[0], Some(address));
        rig.queue_location(&second, Some(address));
        if roots == 2 {
            rig.fs(&rig.frames.replies[2]);
        }
        rig.abort(-1);
        assert_eq!(start(&rig, &mut owner).unwrap_err(), VfsError::Protocol);
        assert_eq!(rig.calls(), [527, 533, 527, 533, 132, 132][..4 + roots]);
    }
}

const COMPONENT: &[u8] = b"small.txt";
const TARGET: &[u8] = b"%vol.only2.";

fn text_status(rig: &Rig, text: &[u8], masks: [u32; 2]) -> Vec<u8> {
    let mut status = status_body(&rig.frames, 3, u32::try_from(text.len()).unwrap(), masks);
    patch(&mut status, 36, 0o644);
    status
}

fn queue_selection(rig: &Rig) {
    rig.queue(&[]);
    queue_holder(rig, TARGET);
}

fn queue_holder(rig: &Rig, target: &[u8]) {
    let (holder, directory) = rig.directory(21);
    let text = text_status(rig, target, [8; 2]);
    for body in [&holder, &directory, &text, &data_body(target, &text)] {
        rig.fs(body);
    }
}

fn queue_edge(rig: &Rig, second: &[u8]) {
    queue_replay(rig, second, &rig.directory(31).0);
}

fn lookup(rig: &Rig, mount: &mut Runner<'_, '_>, parent: NodeId) -> Completion {
    lookup_name(rig, mount, parent, COMPONENT)
}

fn lookup_name(rig: &Rig, mount: &mut Runner<'_, '_>, parent: NodeId, name: &[u8]) -> Completion {
    let (envelope, caller) = rig.caller(mount);
    mount.answer(
        &envelope,
        MountRequest::Lookup {
            caller: &caller,
            parent,
            name: Name::new(name).unwrap(),
        },
    )
}

fn crossed(rig: &Rig, mount: &mut Runner<'_, '_>) -> NodeId {
    queue_edge(rig, &second_entry(rig, VOLUME + 2));
    let node = entry(lookup(rig, mount, ROOT));
    finish(mount, HeldReply::Answer, ACCEPTED);
    node
}

fn directory_open(rig: &Rig, mount: &mut Runner<'_, '_>, node: NodeId) -> HandleCap {
    queue_edge(rig, &second_entry(rig, VOLUME + 2));
    rig.fs(&rig.directory(31).0);
    rig.open_prepared_directory(mount, node)
}

fn accept_cookie(
    rig: &Rig,
    mount: &mut Runner<'_, '_>,
    handle: &HandleCap,
    node: NodeId,
) -> Cookie {
    let page = listing(rig.page(mount, handle, node, Cookie::START));
    let cookie = page.entries().last().unwrap().next;
    finish(
        mount,
        HeldReply::Answer,
        SettledReply::Accepted {
            entries: page.entries().len(),
        },
    );
    cookie
}

#[track_caller]
fn accept_page_with_component(
    rig: &Rig,
    mount: &mut Runner<'_, '_>,
    handle: &HandleCap,
    node: NodeId,
) {
    let page = listing(rig.page(mount, handle, node, Cookie::START));
    assert!(
        page.entries()
            .iter()
            .any(|entry| entry.name.as_bytes() == COMPONENT)
    );
    finish(
        mount,
        HeldReply::Answer,
        SettledReply::Accepted {
            entries: page.entries().len(),
        },
    );
}

#[test]
fn crosses_lists_opens_and_reads_after_forget() {
    let rig = Rig::new();
    let mut owner = rig.owner();
    qualified_start(&rig);
    let mut mount = start(&rig, &mut owner).unwrap();
    let second = second_entry(&rig, VOLUME + 4);

    let (holder, directory) = rig.directory(21);
    rig.queue(&[&holder]);
    let holding = rig.open_prepared_directory(&mut mount, ROOT);
    rig.queue(&[&holder, &directory]);
    accept_page_with_component(&rig, &mut mount, &holding, ROOT);

    queue_edge(&rig, &second);
    let before = rig.calls().len();
    let Reply::Entry(crossed) = lookup(&rig, &mut mount, ROOT).outcome.unwrap() else {
        panic!("expected crossed root");
    };
    assert_ne!(crossed.node, ROOT);
    assert_eq!(crossed.kind, NodeKind::Directory);
    finish(&mut mount, HeldReply::Answer, ACCEPTED);
    assert_eq!(
        &rig.calls()[before..],
        [527, 533, 132, 65537, 132, 65537, 527, 533, 132]
    );
    let sent = requests_on_wire(&rig.script);
    assert_eq!(&sent.last().unwrap().0[32..36], &(VOLUME + 4).to_be_bytes());
    assert_eq!(&sent[before + 5].0[56..60], &999_999_999_u32.to_be_bytes());

    let (root, contents) = rig.directory(31);
    queue_edge(&rig, &second);
    rig.fs(&root);
    let open_root = rig.open_prepared_directory(&mut mount, crossed.node);
    queue_edge(&rig, &second);
    rig.fs(&root);
    rig.fs(&contents);
    accept_page_with_component(&rig, &mut mount, &open_root, crossed.node);

    let file = rig.file_status(4);
    queue_edge(&rig, &second);
    rig.fs(&root);
    rig.fs(&contents);
    rig.fs(&file);
    let node = entry(lookup(&rig, &mut mount, crossed.node));
    finish(&mut mount, HeldReply::Answer, ACCEPTED);
    queue_edge(&rig, &second);
    rig.fs(&file);
    rig.fs(&data_body(b"d", &file));
    let handle = rig.open_prepared_file(&mut mount, node);

    queue_edge(&rig, &second);
    rig.fs(&file);
    rig.fs(&data_body(b"data", &file));
    let Reply::Data(data) = rig.read(&mut mount, &handle, node, 0, 4).outcome.unwrap() else {
        panic!("expected crossed file bytes");
    };
    assert_eq!(data.as_bytes(), b"data");
    finish(&mut mount, HeldReply::Answer, ACCEPTED);

    let before = rig.calls();
    mount.forget(crossed.node, 1);
    mount.forget(node, 1);
    let (envelope, caller) = rig.caller(&mut mount);
    refused(
        mount.answer(
            &envelope,
            MountRequest::Open {
                caller: &caller,
                open: regular_open(node),
            },
        ),
        VfsError::Stale,
    );
    finish(&mut mount, HeldReply::Answer, ACCEPTED);
    assert_eq!(rig.calls(), before);

    assert_eq!(
        mount.release(HandleKind::Directory, crossed.node, &open_root),
        Ok(())
    );
    assert_eq!(rig.calls(), before);
    let before = rig.calls().len();
    queue_edge(&rig, &second);
    rig.fs(&file);
    rig.fs(&data_body(b"at", &file));
    let Reply::Data(data) = rig.read(&mut mount, &handle, node, 1, 2).outcome.unwrap() else {
        panic!("expected bytes after forget");
    };
    assert_eq!(data.as_bytes(), b"at");
    finish(&mut mount, HeldReply::Answer, ACCEPTED);
    assert_eq!(rig.data_requests(before).last(), Some(&(VOLUME + 4, 1, 2)));
    let target = requests_on_wire(&rig.script).last().unwrap().0[36..44].to_vec();
    crossed_read_refusals(&rig, &mut mount, &second, node, &handle, &file);
    assert_eq!(mount.release(HandleKind::File, node, &handle), Ok(()));
    read_same_vnode_in_binding(&rig, &mut mount, &target);
}

fn read_same_vnode_in_binding(rig: &Rig, mount: &mut Runner<'_, '_>, target: &[u8]) {
    let node = rig.add_file(mount);
    let handle = rig.open_file(mount, node);
    let before = rig.calls().len();
    let status = rig.file_status(4);
    rig.queue(&[&status, &data_body(b"bc", &status)]);
    let Reply::Data(data) = rig.read(mount, &handle, node, 1, 2).outcome.unwrap() else {
        panic!("expected bytes from the binding volume");
    };
    assert_eq!(data.as_bytes(), b"bc");
    finish(mount, HeldReply::Answer, ACCEPTED);
    assert_eq!(rig.data_requests(before), [(VOLUME, 1, 2)]);
    assert_eq!(
        &requests_on_wire(&rig.script).last().unwrap().0[36..44],
        target
    );
    assert_eq!(mount.release(HandleKind::File, node, &handle), Ok(()));
}

fn crossed_read_refusals(
    rig: &Rig,
    mount: &mut Runner<'_, '_>,
    second: &[u8],
    node: NodeId,
    handle: &HandleCap,
    file: &[u8],
) {
    let mut shrunk = file.to_vec();
    patch(&mut shrunk, 12, 3);
    let mut wrong_kind = file.to_vec();
    patch(&mut wrong_kind, 4, 9);
    let draws = rig.wire_draw.calls();
    for (offset, response, error, retired) in [
        (4, None, VfsError::Protocol, false),
        (1, Some(data_body(b"at", &shrunk)), VfsError::Stale, false),
        (
            1,
            Some(data_body(b"at", &wrong_kind)),
            VfsError::Stale,
            true,
        ),
    ] {
        let before = rig.calls().len();
        queue_edge(rig, second);
        rig.fs(file);
        if let Some(body) = response {
            rig.fs(&body);
        } else {
            rig.abort(13);
        }
        refused(rig.read(mount, handle, node, offset, 2), error);
        finish(mount, HeldReply::Answer, ACCEPTED);
        let pair = if offset == 4 { (0, 1) } else { (1, 2) };
        assert_eq!(
            rig.data_requests(before).last(),
            Some(&(VOLUME + 4, pair.0, pair.1))
        );
        assert_eq!(rig.wire_draw.calls(), draws);
        if retired {
            rig.fs_connection.set(rig.fs_connection.get() + 4);
            rig.fs_call.set(0);
        }
    }
    queue_edge(rig, second);
    rig.fs(file);
    rig.fs(&data_body(b"at", file));
    let Reply::Data(data) = rig.read(mount, handle, node, 1, 2).outcome.unwrap() else {
        panic!("expected bytes on the replacement connection");
    };
    assert_eq!(data.as_bytes(), b"at");
    finish(mount, HeldReply::Answer, ACCEPTED);
    assert_eq!(rig.wire_draw.calls(), draws + 1);
}

#[test]
fn mount_text_denial_precedes_nul_and_version_precedes_denial() {
    for (masks, changed, break_at_claim, error) in [
        ([0, 0], false, false, VfsError::Access),
        ([0, 0], true, false, VfsError::Stale),
        ([8, 8], false, false, VfsError::Protocol),
        ([8, 8], false, true, VfsError::Protocol),
        ([8, 0], false, false, VfsError::Protocol),
    ] {
        let rig = Rig::new();
        let mut owner = rig.owner();
        qualified_start(&rig);
        let mut mount = start(&rig, &mut owner).unwrap();
        let before = rig.calls().len();
        let (holder, directory) = rig.directory(21);
        let text = b"%vol.\0nly2.";
        let planning = text_status(&rig, text, [8; 2]);
        let mut fetched = text_status(&rig, text, masks);
        if changed {
            patch(&mut fetched, 16, 49);
        }
        rig.queue(&[&holder, &directory, &planning, &data_body(text, &fetched)]);
        refused(lookup(&rig, &mut mount, ROOT), error);
        if break_at_claim {
            rig.script.read(suspect());
            assert_eq!(mount.check(HeldReply::Answer), Err(VfsError::Stale));
            mount.settle(SettledReply::NotAccepted);
            assert!(!mount.end());
        } else {
            finish(&mut mount, HeldReply::Answer, ACCEPTED);
        }
        assert_eq!(&rig.calls()[before..], [527, 533, 132, 65537, 132, 65537]);

        // Only a NUL admitted by the fetch retires this connection.
        if error == VfsError::Protocol {
            rig.fs_connection.set(rig.fs_connection.get() + 4);
            rig.fs_call.set(0);
        }
        queue_edge(&rig, &second_entry(&rig, VOLUME + 2));
        entry(lookup(&rig, &mut mount, ROOT));
        finish(&mut mount, HeldReply::Answer, ACCEPTED);
    }
}

#[test]
fn forgetting_a_refused_crossing_retires_its_file_connection() {
    let rig = Rig::new();
    let mut owner = rig.owner();
    qualified_start(&rig);
    let mut mount = start(&rig, &mut owner).unwrap();
    let (holder, directory) = rig.directory(21);
    let text = b"%vol.\0nly2.";
    let status = text_status(&rig, text, [8; 2]);
    rig.queue(&[&holder, &directory, &status, &data_body(text, &status)]);
    refused(lookup(&rig, &mut mount, ROOT), VfsError::Protocol);
    mount.forget(ROOT, 1);

    let fresh = rig.fs_connection.get() + 4;
    rig.fs_connection.set(fresh);
    rig.fs_call.set(0);
    let before = rig.calls().len();
    queue_edge(&rig, &second_entry(&rig, VOLUME + 2));
    entry(lookup(&rig, &mut mount, ROOT));
    finish(&mut mount, HeldReply::Answer, ACCEPTED);
    let sends = requests_on_wire(&rig.script);
    assert_eq!(
        &rig.calls()[before..],
        [527, 533, 132, 65537, 132, 65537, 527, 533, 132]
    );
    let (opening, peer) = &sends[before + 2];
    assert_eq!(*peer, endpoint(2).0);
    assert_eq!(
        &opening[4..12],
        [fresh.to_be_bytes(), 1_u32.to_be_bytes()].concat()
    );
}

#[test]
fn holder_denial_and_version_refusals_stop_before_target() {
    for (planning_mask, fetch, error) in [
        (0, None, VfsError::Access),
        (8, Some((21, 0)), VfsError::Access),
        (8, Some((22, 0)), VfsError::Stale),
        (8, Some((22, 8)), VfsError::Stale),
        (8, Some((21, 8)), VfsError::Protocol),
    ] {
        let rig = Rig::new();
        let mut owner = rig.owner();
        qualified_start(&rig);
        let mut mount = start(&rig, &mut owner).unwrap();
        let (mut holder, mut directory) = rig.directory(21);
        patch(&mut holder, 28, planning_mask);
        patch(&mut holder, 32, planning_mask);
        rig.queue(&[&holder]);
        if let Some((version, grant)) = fetch {
            // The bytes would be refused if the version and the grant allowed decoding.
            directory[8..STATUS_START].fill(0);
            patch(&mut directory, STATUS_START + 16, version);
            patch(&mut directory, STATUS_START + 28, grant);
            patch(&mut directory, STATUS_START + 32, grant);
            rig.fs(&directory);
        }
        let before = rig.calls().len();
        refused(lookup(&rig, &mut mount, ROOT), error);
        finish(&mut mount, HeldReply::Answer, ACCEPTED);
        assert_eq!(
            &rig.calls()[before..],
            &[527, 533, 132, 65537][..3 + usize::from(fetch.is_some())]
        );
        if error == VfsError::Protocol {
            rig.fs_connection.set(rig.fs_connection.get() + 4);
            rig.fs_call.set(0);
        }
        queue_edge(&rig, &second_entry(&rig, VOLUME + 2));
        entry(lookup(&rig, &mut mount, ROOT));
        finish(&mut mount, HeldReply::Answer, ACCEPTED);
    }
}

#[test]
fn break_after_holder_status_refuses_its_fetch() {
    let rig = Rig::new();
    let mut owner = rig.owner();
    qualified_start(&rig);
    let mut mount = start(&rig, &mut owner).unwrap();
    let (holder, contents) = rig.directory(21);
    let before = rig.calls().len();
    rig.queue(&[&holder]);
    // Deliver the break after the planning reply and before any fetch bytes.
    rig.script.read(suspect());
    rig.fs(&contents);
    refused(lookup(&rig, &mut mount, ROOT), VfsError::Stale);
    finish(&mut mount, HeldReply::Answer, ACCEPTED);
    assert_eq!(&rig.calls()[before..], [527, 533, 132, 65537]);
    assert_eq!(rig.script.unread(), 0);
    assert!(!mount.end());
    queue_edge(&rig, &second_entry(&rig, VOLUME + 2));
    entry(lookup(&rig, &mut mount, ROOT));
    finish(&mut mount, HeldReply::Answer, ACCEPTED);
}

#[test]
fn target_location_refusal_needs_the_holder_at_claim() {
    for break_after_answer in [false, true] {
        let rig = Rig::new();
        let mut owner = rig.owner();
        qualified_start(&rig);
        let mut mount = start(&rig, &mut owner).unwrap();
        let second = second_entry(&rig, VOLUME + 2);
        let mut foreign = rig.frames.replies[1].clone();
        foreign[56..60].copy_from_slice(&NEXT_ADDRESS.octets());

        queue_selection(&rig);
        rig.queue_location(&second, Some(&foreign));
        let before = rig.calls().len();
        refused(lookup(&rig, &mut mount, ROOT), VfsError::Offline);
        verdicts::check_refusal(&rig, &mut mount, break_after_answer);
        assert_eq!(
            &rig.calls()[before..],
            [527, 533, 132, 65537, 132, 65537, 527, 533]
        );

        queue_edge(&rig, &second);
        entry(lookup(&rig, &mut mount, ROOT));
        finish(&mut mount, HeldReply::Answer, ACCEPTED);
    }
}

#[test]
fn reached_entry_difference_finishes_only_that_open_and_its_cookies() {
    for idle in [false, true] {
        reached_entry_difference(idle);
    }
}
fn reached_entry_difference(idle: bool) {
    let rig = Rig::new();
    let mut owner = rig.owner();
    if idle {
        owner = owner.with_idle_service(Arc::new(Flag::default())).unwrap();
    }
    qualified_start(&rig);
    let mut mount = start(&rig, &mut owner).unwrap();
    let second = second_entry(&rig, VOLUME + 2);
    let node = crossed(&rig, &mut mount);
    let (status, contents) = rig.directory(31);

    let first = directory_open(&rig, &mut mount, node);
    let sibling = directory_open(&rig, &mut mount, node);
    queue_edge(&rig, &second);
    rig.fs(&status);
    rig.fs(&contents);
    let cookie = accept_cookie(&rig, &mut mount, &first, node);

    // A binding refusal prevents even reaching the target entry.
    let mut foreign = rig.frames.replies[1].clone();
    foreign[56..60].copy_from_slice(&NEXT_ADDRESS.octets());
    let before = rig.calls().len();
    rig.location(&rig.frames.replies[0], Some(&foreign));
    refused(
        rig.page(&mut mount, &first, node, cookie),
        VfsError::Offline,
    );
    finish(&mut mount, HeldReply::Answer, ACCEPTED);
    assert_eq!(&rig.calls()[before..], [527, 533]);

    let mut changed = second_entry(&rig, VOLUME + 4);
    patch(&mut changed, 996, 0);
    patch(&mut changed, 1008, 0x5000);
    queue_selection(&rig);
    rig.queue_location(&changed, None);
    let before = rig.calls().len();
    refused(rig.page(&mut mount, &first, node, cookie), VfsError::Stale);
    if idle {
        // The new incarnation also crosses the selecting edge's proof.
        assert_eq!(mount.check(HeldReply::Answer), Err(VfsError::Stale));
        mount.settle(SettledReply::NotAccepted);
        assert!(!mount.end());
    } else {
        finish(&mut mount, HeldReply::Answer, ACCEPTED);
    }
    assert_eq!(
        &rig.calls()[before..],
        [527, 533, 132, 65537, 132, 65537, 527]
    );

    let before = rig.calls();
    for cookie in [Cookie::START, cookie] {
        refused(rig.page(&mut mount, &first, node, cookie), VfsError::Stale);
        finish(&mut mount, HeldReply::Answer, ACCEPTED);
    }
    assert_eq!(mount.release(HandleKind::Directory, node, &first), Ok(()));
    assert_eq!(rig.calls(), before);
    queue_edge(&rig, &second);
    rig.fs(&status);
    rig.fs(&contents);
    let page = listing(rig.page(&mut mount, &sibling, node, Cookie::START));
    finish(
        &mut mount,
        HeldReply::Answer,
        SettledReply::Accepted {
            entries: page.entries().len(),
        },
    );
    assert_eq!(mount.release(HandleKind::Directory, node, &sibling), Ok(()));
    drop(mount);
    assert_eq!(owner.suspect_count(), u64::from(idle));
}

#[test]
fn failed_claim_does_not_publish_crossed_node_or_reuse_its_id() {
    let rig = Rig::new();
    let mut owner = rig.owner();
    qualified_start(&rig);
    let mut mount = start(&rig, &mut owner).unwrap();
    let second = second_entry(&rig, VOLUME + 2);
    queue_edge(&rig, &second);
    let lost = entry(lookup(&rig, &mut mount, ROOT));
    rig.script.read(suspect());
    assert_eq!(mount.check(HeldReply::Answer), Err(VfsError::Stale));
    mount.settle(SettledReply::NotAccepted);
    assert!(!mount.end());

    let before = rig.calls();
    let (envelope, caller) = rig.caller(&mut mount);
    refused(
        mount.answer(
            &envelope,
            MountRequest::OpenDirectory {
                caller: &caller,
                node: lost,
            },
        ),
        VfsError::Stale,
    );
    finish(&mut mount, HeldReply::Answer, ACCEPTED);
    assert_eq!(rig.calls(), before);

    queue_edge(&rig, &second);
    let held = entry(lookup(&rig, &mut mount, ROOT));
    assert_ne!(lost, held);
    finish(&mut mount, HeldReply::Answer, ACCEPTED);
}

#[test]
fn replay_rejects_a_changed_extent_on_the_same_root() {
    let rig = Rig::new();
    let mut owner = rig.owner();
    qualified_start(&rig);
    let mut mount = start(&rig, &mut owner).unwrap();
    let second = second_entry(&rig, VOLUME + 2);
    let node = crossed(&rig, &mut mount);

    queue_edge(&rig, &second);
    rig.fs(&rig.directory(32).0);
    let (envelope, caller) = rig.caller(&mut mount);
    refused(
        mount.answer(
            &envelope,
            MountRequest::OpenDirectory {
                caller: &caller,
                node,
            },
        ),
        VfsError::Stale,
    );
    finish(&mut mount, HeldReply::Answer, ACCEPTED);

    let handle = directory_open(&rig, &mut mount, node);
    assert_eq!(mount.release(HandleKind::Directory, node, &handle), Ok(()));
}

#[test]
fn crossed_search_answers() {
    let rig = Rig::new();
    let mut owner = rig.owner();
    qualified_start(&rig);
    let mut mount = start(&rig, &mut owner).unwrap();
    let second = second_entry(&rig, VOLUME + 2);
    let entrance = crossed(&rig, &mut mount);

    let root = |masks| {
        let mut status = status_body(&rig.frames, 2, 2048, masks);
        patch(&mut status, 16, 1);
        status
    };
    let granted = root([8, 8]);
    let denied = root([1, 1]);
    let before = rig.calls().len();
    for (replay, final_status, expected, broken) in [
        (&denied, &granted, Ok(()), false),
        (&granted, &denied, Err(VfsError::Access), false),
        (&denied, &granted, Ok(()), true),
    ] {
        queue_replay(&rig, &second, replay);
        rig.fs(final_status);
        crossed_status(
            &rig,
            &mut mount,
            entrance,
            Some(AccessMask::EXECUTE),
            expected,
            broken,
        );
    }
    for (offset, value) in [(4, 1), (12, 4096), (16, 2)] {
        let mut final_status = granted.clone();
        patch(&mut final_status, offset, value);
        queue_replay(&rig, &second, &granted);
        rig.fs(&final_status);
        crossed_status(
            &rig,
            &mut mount,
            entrance,
            Some(AccessMask::EXECUTE),
            Err(VfsError::Stale),
            false,
        );
    }
    assert_eq!(
        &rig.calls()[before..],
        [527, 533, 132, 65537, 132, 65537, 527, 533, 132, 132].repeat(6)
    );

    let before = rig.calls().len();
    let denied_holder = status_body(&rig.frames, 2, 2048, [0, 0]);
    rig.queue(&[&denied_holder]);
    crossed_status(
        &rig,
        &mut mount,
        entrance,
        Some(AccessMask::EXECUTE),
        Err(VfsError::Access),
        true,
    );
    assert_eq!(&rig.calls()[before..], &[527, 533, 132]);

    below_entrance_search_answers(&rig, &mut mount, entrance, &second);
}

fn below_entrance_search_answers(
    rig: &Rig,
    mount: &mut Runner<'_, '_>,
    entrance: NodeId,
    second: &[u8],
) {
    let (target_root, contents) = rig.directory(31);
    queue_replay(rig, second, &target_root);
    let child = rig.file_status(4);
    for body in [&target_root, &contents, &child] {
        rig.fs(body);
    }
    let below = entry(lookup(rig, mount, entrance));
    finish(mount, HeldReply::Answer, ACCEPTED);

    for (kind, mode, masks, upper, expected) in [
        (2, 0, [8, 8], 0, Ok(())),
        (1, 0o777, [8, 8], 0, Err(VfsError::Access)),
        (3, 0o755, [8, 8], 0, Err(VfsError::Access)),
        (3, 0o644, [8, 8], 0, Err(VfsError::NotSupported)),
        (91, 0o777, [8, 8], 0, Err(VfsError::NotSupported)),
        (2, 0o777, [8, 9], 0, Err(VfsError::Access)),
        (2, 0o777, [8, 8], 1, Err(VfsError::Protocol)),
    ] {
        let mut status = status_body(&rig.frames, kind, 4, masks);
        patch(&mut status, 36, mode);
        patch(&mut status, 64, upper);
        for broken in [false, true] {
            let before = rig.calls().len();
            queue_replay(rig, second, &target_root);
            rig.fs(&status);
            crossed_status(
                rig,
                mount,
                below,
                Some(AccessMask::EXECUTE),
                expected,
                broken,
            );
            assert_eq!(
                &rig.calls()[before..],
                &[527, 533, 132, 65537, 132, 65537, 527, 533, 132, 132]
            );
        }
    }

    // The accepted lookup supplied the only reference.
    mount.forget(below, 1);
    let before = rig.calls().len();
    crossed_status(
        rig,
        mount,
        below,
        Some(AccessMask::EXECUTE),
        Err(VfsError::Stale),
        false,
    );
    assert_eq!(rig.calls().len(), before);
}

#[test]
fn repeated_crossed_root_kind_is_checked_for_each_status_operation() {
    let rig = Rig::new();
    let mut owner = rig.owner();
    qualified_start(&rig);
    let mut mount = start(&rig, &mut owner).unwrap();
    let second = second_entry(&rig, VOLUME + 2);
    let node = crossed(&rig, &mut mount);
    let root = rig.directory(31).0;
    for mask in [None, Some(0), Some(AccessMask::EXECUTE)] {
        for kind in [1, 3, 91] {
            let mut changed = root.clone();
            patch(&mut changed, 4, kind);
            patch(&mut changed, 36, 0o644);

            let before = rig.calls().len();
            rig.queue(&[&changed]);
            crossed_status(&rig, &mut mount, node, mask, Err(VfsError::Stale), false);
            assert_eq!(&rig.calls()[before..], &[527, 533, 132]);

            let before = rig.calls().len();
            queue_replay(&rig, &second, &changed);
            crossed_status(&rig, &mut mount, node, mask, Err(VfsError::Stale), false);
            assert_eq!(
                &rig.calls()[before..],
                &[527, 533, 132, 65537, 132, 65537, 527, 533, 132]
            );

            let before = rig.calls().len();
            queue_replay(&rig, &second, &root);
            rig.fs(&changed);
            crossed_status(&rig, &mut mount, node, mask, Err(VfsError::Stale), false);
            assert_eq!(
                &rig.calls()[before..],
                &[527, 533, 132, 65537, 132, 65537, 527, 533, 132, 132]
            );
        }
    }
}

fn queue_replay(rig: &Rig, second: &[u8], root: &[u8]) {
    queue_selection(rig);
    rig.queue_location(second, Some(&rig.frames.replies[1]));
    rig.fs(root);
}

#[track_caller]
fn crossed_status(
    rig: &Rig,
    mount: &mut Runner<'_, '_>,
    node: NodeId,
    mask: Option<u32>,
    expected: Result<(), VfsError>,
    broken: bool,
) {
    let (env, caller) = rig.caller(mount);
    let request = if let Some(bits) = mask {
        MountRequest::Access {
            caller: &caller,
            node,
            mask: AccessMask::from_bits(bits).unwrap(),
        }
    } else {
        MountRequest::GetAttributes {
            caller: &caller,
            node,
        }
    };
    assert_eq!(
        mount.answer(&env, request).outcome.map(|reply| {
            assert!(matches!(
                (mask, reply),
                (Some(_), Reply::Done) | (None, Reply::Attributes(_))
            ));
        }),
        expected,
        "crossed status mask {mask:?}"
    );
    super::verdicts::check_refusal(rig, mount, broken);
}

#[test]
fn malformed_target_location_is_a_call_failure_even_if_holder_breaks() {
    let rig = Rig::new();
    let mut owner = rig.owner();
    qualified_start(&rig);
    let mut mount = start(&rig, &mut owner).unwrap();
    queue_selection(&rig);
    rig.queue_location(b"x", None);
    let before = rig.calls().len();
    refused(lookup(&rig, &mut mount, ROOT), VfsError::Protocol);
    // The replacement of the failed location connection is independent of
    // the still-open file connection.
    rig.script.read(suspect());
    finish(&mut mount, HeldReply::Answer, ACCEPTED);
    assert_eq!(
        &rig.calls()[before..],
        [527, 533, 132, 65537, 132, 65537, 527]
    );
    rig.vl_connection.set(rig.fs_connection.get() + 4);
    rig.vl_call.set(0);

    queue_edge(&rig, &second_entry(&rig, VOLUME + 2));
    entry(lookup(&rig, &mut mount, ROOT));
    finish(&mut mount, HeldReply::Answer, ACCEPTED);
}

#[test]
fn lookup_absence_and_replay_of_a_replaced_mount_point_stop_at_different_calls() {
    let rig = Rig::new();
    let mut owner = rig.owner();
    qualified_start(&rig);
    let mut mount = start(&rig, &mut owner).unwrap();
    let (holder, directory) = rig.directory(21);
    let before = rig.calls().len();
    rig.queue(&[&holder, &directory]);
    refused(
        lookup_name(&rig, &mut mount, ROOT, b"missing"),
        VfsError::NotFound,
    );
    finish(&mut mount, HeldReply::Answer, ACCEPTED);
    assert_eq!(&rig.calls()[before..], [527, 533, 132, 65537]);

    queue_edge(&rig, &second_entry(&rig, VOLUME + 4));
    let node = entry(lookup(&rig, &mut mount, ROOT));
    finish(&mut mount, HeldReply::Answer, ACCEPTED);
    // At the first holder no earlier status can mask its kind check.
    let before = rig.calls().len();
    rig.queue(&[&rig.file_status(1)]);
    refused(lookup(&rig, &mut mount, node), VfsError::Stale);
    finish(&mut mount, HeldReply::Answer, ACCEPTED);
    assert_eq!(&rig.calls()[before..], [527, 533, 132]);

    // Keep the component and id. Only the status or target has changed.
    for replacement in [None, Some(b"%elsewhere.".as_slice())] {
        let before = rig.calls().len();
        let expected: &[u32] = if let Some(text) = replacement {
            let status = text_status(&rig, text, [8; 2]);
            rig.queue(&[&holder, &directory, &status, &data_body(text, &status)]);
            &[527, 533, 132, 65537, 132, 65537]
        } else {
            rig.queue(&[&holder, &directory, &rig.file_status(1)]);
            &[527, 533, 132, 65537, 132]
        };
        refused(lookup(&rig, &mut mount, node), VfsError::Stale);
        finish(&mut mount, HeldReply::Answer, ACCEPTED);
        assert_eq!(&rig.calls()[before..], expected);
    }
}

#[test]
fn unsupported_target_does_not_contact_second_volume() {
    for text in [
        b"#vol.only2.".as_slice(),
        b"%elsewhere.",
        b"%foreign:vol.only2.",
        b"%vol.only2",
    ] {
        let rig = Rig::new();
        let mut owner = rig.owner();
        qualified_start(&rig);
        let mut mount = start(&rig, &mut owner).unwrap();
        let (holder, directory) = rig.directory(21);
        let status = text_status(&rig, text, [8; 2]);
        rig.queue(&[&holder, &directory, &status, &data_body(text, &status)]);
        let before = rig.calls().len();
        refused(lookup(&rig, &mut mount, ROOT), VfsError::NotSupported);
        finish(&mut mount, HeldReply::Answer, ACCEPTED);
        assert_eq!(&rig.calls()[before..], [527, 533, 132, 65537, 132, 65537]);
    }
}

#[test]
fn self_crossing_has_its_own_node_and_cannot_repeat_the_same_edge() {
    let rig = Rig::new();
    let mut owner = rig.owner();
    qualified_start(&rig);
    let mut mount = start(&rig, &mut owner).unwrap();
    let (holder, contents) = rig.directory(21);
    let text = b"%vol.only1.";
    let status = text_status(&rig, text, [8; 2]);
    let data = data_body(text, &status);
    let edge = [&holder[..], &contents, &status, &data, &holder];

    let before = rig.calls().len();
    rig.queue(&edge);
    let node = entry(lookup(&rig, &mut mount, ROOT));
    assert_ne!(node, ROOT);
    finish(&mut mount, HeldReply::Answer, ACCEPTED);
    assert_eq!(
        &rig.calls()[before..],
        [527, 533, 132, 65537, 132, 65537, 132]
    );

    rig.queue(&edge);
    assert_eq!(entry(lookup(&rig, &mut mount, ROOT)), node);
    finish(&mut mount, HeldReply::Answer, ACCEPTED);

    let before = rig.calls().len();
    rig.queue(&edge);
    for reply in [&holder, &contents, &status, &data] {
        rig.fs(reply);
    }
    refused(lookup(&rig, &mut mount, node), VfsError::NotSupported);
    finish(&mut mount, HeldReply::Answer, ACCEPTED);
    assert_eq!(
        &rig.calls()[before..],
        [
            527, 533, 132, 65537, 132, 65537, 132, 132, 65537, 132, 65537
        ]
    );

    mount.forget(node, 2);
    rig.queue(&edge);
    assert_ne!(entry(lookup(&rig, &mut mount, ROOT)), node);
    finish(&mut mount, HeldReply::Answer, ACCEPTED);
}

#[test]
fn malformed_address_reply_at_start_retires_location_link() {
    let mut answers = Vec::new();
    for truncated in [true, false] {
        let rig = Rig::new();
        let mut owner = rig.owner();
        let bad = bad_address(&rig, truncated);
        rig.location(&rig.frames.replies[0], Some(&bad));
        answers.push(start(&rig, &mut owner).err());
        assert_eq!(rig.calls(), [527, 533]);
        rig.vl_connection.set(8);
        rig.vl_call.set(0);
        rig.fs_connection.set(12);
        qualified_start(&rig);
        assert_eq!(start(&rig, &mut owner).unwrap().root(), ROOT);
    }
    assert_eq!(answers, [Some(VfsError::Protocol); 2]);
}

#[test]
fn malformed_address_reply_during_crossing_retires_location_link() {
    let mut answers = Vec::new();
    for truncated in [true, false] {
        let rig = Rig::new();
        let mut owner = rig.owner();
        qualified_start(&rig);
        let mut mount = start(&rig, &mut owner).unwrap();
        queue_selection(&rig);
        let bad = bad_address(&rig, truncated);
        rig.queue_location(&second_entry(&rig, VOLUME + 2), Some(&bad));
        let before = rig.calls().len();
        let answer = lookup(&rig, &mut mount, ROOT);
        answers.push(answer.outcome.unwrap_err());
        finish(&mut mount, HeldReply::Answer, ACCEPTED);
        assert_eq!(
            &rig.calls()[before..],
            [527, 533, 132, 65537, 132, 65537, 527, 533]
        );
        rig.vl_connection.set(rig.fs_connection.get() + 4);
        rig.vl_call.set(0);
        queue_edge(&rig, &second_entry(&rig, VOLUME + 2));
        entry(lookup(&rig, &mut mount, ROOT));
        finish(&mut mount, HeldReply::Answer, ACCEPTED);
    }
    assert_eq!(answers, [VfsError::Protocol; 2]);
}

fn bad_address(rig: &Rig, truncated: bool) -> Vec<u8> {
    let mut bytes = rig.frames.replies[1].clone();
    if truncated {
        bytes.truncate(4);
    } else {
        bytes[3] ^= 1;
    }
    bytes
}
