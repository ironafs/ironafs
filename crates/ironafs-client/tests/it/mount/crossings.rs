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

fn start(rig: &Rig, owner: &mut Owner<'_, Script>) -> Result<ironafs_proto::FileId, VfsError> {
    MountConfig {
        volume: rig.frames.name,
        location: VL,
        location_loopback_only: false,
        file_addresses: &[FILE],
        binding: BINDING,
        context: ContextId(6),
        generation: CredentialGeneration(7),
        permitted_uid: 1000,
    }
    .qualify_volume_pair(owner, SECOND, Arc::new(Flag::default()))
}

#[test]
fn startup_qualifies_both_names_before_either_root() {
    let rig = Rig::new();
    let mut owner = rig.owner();
    let second = second_entry(&rig, VOLUME + 2);
    let address = &rig.frames.replies[1];
    rig.location(&rig.frames.replies[0], Some(address));
    second_location(&rig, &second, Some(address));
    rig.fs(&rig.frames.replies[2]);
    rig.fs(&rig.frames.replies[2]);
    let binding = start(&rig, &mut owner).unwrap();
    assert_eq!(
        (binding.volume.0, binding.vnode.0, binding.uniquifier.0),
        (VOLUME, 1, 1)
    );
    assert_eq!(rig.calls(), [527, 533, 527, 533, 132, 132]);
    let sends = requests_on_wire(&rig.script);
    for ((packet, _), volume) in sends[4..].iter().zip([VOLUME, VOLUME + 2]) {
        assert_eq!(&packet[32..36], &volume.to_be_bytes());
        assert_eq!(&packet[36..40], &1_u32.to_be_bytes());
        assert_eq!(&packet[40..44], &1_u32.to_be_bytes());
    }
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
    let second = second_entry(&rig, VOLUME + 2);
    let address = &rig.frames.replies[1];
    rig.location(&rig.frames.replies[0], Some(address));
    second_location(&rig, &second, Some(address));
    rig.fs(&rig.frames.replies[2]);
    rig.fs(&rig.frames.replies[2]);
    rig.script.read(suspect());
    assert_eq!(start(&rig, &mut owner).unwrap_err(), VfsError::Stale);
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
