// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Two-name qualification through the mount entry point.

use super::*;

const SECOND: &[u8] = b"vol.only2";

fn second_entry(rig: &Rig, volume: u32) -> Vec<u8> {
    let mut second = rig.frames.replies[0].clone();
    for (word, byte) in second.as_chunks_mut::<4>().0.iter_mut().zip(SECOND) {
        word[3] = *byte;
    }
    patch(&mut second, 992, volume);
    patch(&mut second, 996, volume + 1);
    second
}

fn second_location(rig: &Rig, entry: &[u8], address: Option<&[u8]>) {
    let route = endpoint(0);
    let call = rig.vl_call.get() + 1;
    queue_body(&rig.script, call, route, entry);
    rig.vl_call.set(call);
    if let Some(address) = address {
        queue_body(&rig.script, call + 1, route, address);
        rig.vl_call.set(call + 1);
    }
}

fn start<'a, 'rig>(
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

fn qualified_start(rig: &Rig) {
    let address = &rig.frames.replies[1];
    rig.location(&rig.frames.replies[0], Some(address));
    second_location(rig, &second_entry(rig, VOLUME + 2), Some(address));
    rig.fs(&rig.frames.replies[2]);
    rig.fs(&rig.frames.replies[2]);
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
        second_location(&rig, &second, None);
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
        second_location(
            &rig,
            &second,
            Some(if bad_address { &foreign } else { address }),
        );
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
        second_location(&rig, &second, Some(address));
        if roots == 2 {
            rig.fs(&rig.frames.replies[2]);
        }
        rig.abort(-1);
        assert_eq!(start(&rig, &mut owner).unwrap_err(), VfsError::Protocol);
        assert_eq!(rig.calls(), [527, 533, 527, 533, 132, 132][..4 + roots]);
    }
}
