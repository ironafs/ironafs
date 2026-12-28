// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Idle input at the first drain of a send-limited mount request.

use std::net::SocketAddrV4;

use ironafs_client::SendLimit;
use ironafs_rx::packet::DropReason;
use ironafs_time::BootInstant;

use super::*;
use crate::script::{QUESTION, UnexpectedCutoff};

fn limited_owner(rig: &Rig) -> Owner<'_, Script> {
    let limit = SendLimit::new(
        SocketAddrV4::new(VL, 7003),
        SocketAddrV4::new(FILE, 7000),
        BootInstant::from_nanos(5_000_000_000),
        BootInstant::from_nanos(10_000_000_000),
        rig.time.sample().unwrap(),
        &UnexpectedCutoff,
    )
    .unwrap();
    rig.owner().with_send_limit(limit)
}

fn root_attributes(rig: &Rig, mount: &mut Runner<'_, '_>) -> Completion {
    let (env, caller) = rig.caller(mount);
    mount.answer(
        &env,
        MountRequest::GetAttributes {
            caller: &caller,
            node: ROOT,
        },
    )
}

fn assert_idle_data_drain_writes_nothing(script: &Script) {
    let writes = script.writes();
    let observed = script.clone();
    script.after_queued_reads(move || {
        assert_eq!(observed.writes(), writes, "idle DATA drew a send");
    });
}

#[test]
fn limited_mount_cannot_use_idle_data_for_the_next_location_call() {
    let rig = Rig::new();
    let mut owner = limited_owner(&rig);
    let mut mount = rig.mount(&mut owner);
    let mut idle = rig.frames.replies[0].clone();
    patch(&mut idle, 992, VOLUME + 2);
    queue_body(&rig.script, rig.vl_call.get() + 1, endpoint(0), &idle);
    assert_idle_data_drain_writes_nothing(&rig.script);
    rig.queue(&[&rig.frames.replies[2]]);
    let answer = root_attributes(&rig, &mut mount).outcome;
    assert!(
        matches!(&answer, Ok(Reply::Attributes(attrs)) if attrs.size.bytes() == 2048),
        "idle location DATA displaced the fresh entry: {answer:?}"
    );
    finish(&mut mount, HeldReply::Answer, ACCEPTED);
    assert_eq!(owner.suspect_count(), 0);
}

#[test]
fn limited_mount_discards_matching_idle_file_data_on_the_kept_connection() {
    let rig = Rig::new();
    let mut owner = limited_owner(&rig);
    let mut mount = rig.mount(&mut owner);
    let mut idle = rig.frames.replies[2].clone();
    patch(&mut idle, 12, 4096);
    queue_body(&rig.script, rig.fs_call.get() + 1, endpoint(2), &idle);
    let writes = rig.script.writes();
    let script = rig.script.clone();
    rig.script.during_next_read(move || {
        assert_eq!(
            script.writes(),
            writes,
            "the idle file reply was still queued at the first send"
        );
    });
    assert_idle_data_drain_writes_nothing(&rig.script);
    rig.queue(&[&rig.frames.replies[2]]);
    let answer = root_attributes(&rig, &mut mount).outcome;
    assert!(
        matches!(&answer, Ok(Reply::Attributes(attrs)) if attrs.size.bytes() == 2048),
        "idle file DATA displaced the fresh status: {answer:?}"
    );
    finish(&mut mount, HeldReply::Answer, ACCEPTED);
    assert_eq!(owner.suspect_count(), 0);
}

#[test]
fn limited_mount_drops_idle_identity_and_counts_a_possible_break() {
    let rig = Rig::new();
    let mut owner = limited_owner(&rig);
    let mut mount = rig.mount(&mut owner);
    let writes = rig.script.writes();
    let script = rig.script.clone();
    rig.script.during_next_read(move || {
        assert_eq!(
            script.writes(),
            writes,
            "the idle identity question was still queued at the first send"
        );
    });
    rig.script
        .read(packet([81, 12, 1, 1, 1], 1, 5, 1, QUESTION));
    rig.script.read(suspect());
    let after_start = rig.script.writes().len();
    rig.queue(&[&rig.frames.replies[2]]);
    assert!(matches!(
        root_attributes(&rig, &mut mount).outcome,
        Ok(Reply::Attributes(_))
    ));
    finish(&mut mount, HeldReply::Answer, ACCEPTED);
    assert!(
        rig.script.writes()[after_start..]
            .iter()
            .all(|bytes| bytes[21] & 1 != 0),
        "mount answered an idle callback"
    );
    assert_eq!(
        owner.incoming_counts().dropped(DropReason::NoService),
        0,
        "the drain routed the idle procedure to the callback service"
    );
    assert_eq!(owner.suspect_count(), 1, "only the possible break counts");
}

#[test]
fn limited_mount_refuses_a_full_idle_queue_without_sending() {
    let rig = Rig::new();
    let mut owner = limited_owner(&rig);
    let mut mount = rig.mount(&mut owner);
    for _ in 0..1025 {
        rig.script.read(suspect());
    }
    rig.script
        .during_next_send(|| panic!("sent a request despite a full idle queue"));
    assert_eq!(
        root_attributes(&rig, &mut mount).outcome.unwrap_err(),
        VfsError::Stale
    );
    assert_eq!(rig.script.unread(), 1, "the drain read beyond its limit");
    assert_eq!(owner.suspect_count(), 1024);
}
