// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Two-volume fixtures shared by runner and claim tests.

use super::super::client::{Cutoff, MountConfig, Owner, SendLimit};
use super::*;
use ironafs_time::{BootInstant, Clock};
use ironafs_vfs::{BindingId, ContextId, CredentialGeneration, NodeId, Open, OpenTarget};
use std::net::SocketAddrV4;

pub(crate) const NAMES: &[&str] = &["vol.only1", "vol.only2"];
pub(crate) const ROOM: usize = 96 << 20;
// Independent expectation from the listing workspace in the byte account.
pub(crate) const FRESH: usize = 2_440_344;
pub(crate) const RX_LIVE_SLOT: usize = 1_392;

pub(crate) fn regular_open(node: NodeId) -> Open {
    ironafs_test_support::read_only_open(OpenTarget::Node(node)).unwrap()
}

pub(crate) fn trial_config(volume: &[u8], binding: BindingId) -> MountConfig<'_> {
    MountConfig {
        volume,
        location: VL,
        location_loopback_only: false,
        file_addresses: &[FILE],
        binding,
        context: ContextId(1),
        generation: CredentialGeneration(1),
        permitted_uid: 1000,
    }
}

pub(crate) fn trial_owner<'a>(
    owner: Owner<'a, Script>,
    time: &Time,
    account: &'a ironafs_budget::Account,
    cutoff: &'a dyn Cutoff,
) -> Owner<'a, Script> {
    sending_owner(owner, time, cutoff)
        .with_idle_service(Arc::new(Flag::default()))
        .unwrap()
        .with_safety(account)
        .unwrap()
}

pub(crate) fn sending_owner<'a>(
    owner: Owner<'a, Script>,
    time: &Time,
    cutoff: &'a dyn Cutoff,
) -> Owner<'a, Script> {
    owner.with_send_limit(send_limit(
        time,
        cutoff,
        BootInstant::from_nanos(300_000_000_000),
        BootInstant::from_nanos(310_000_000_000),
    ))
}

pub(crate) fn send_limit<'a>(
    time: &Time,
    cutoff: &'a dyn Cutoff,
    mark: BootInstant,
    end: BootInstant,
) -> SendLimit<'a> {
    SendLimit::new(
        SocketAddrV4::new(VL, 7003),
        SocketAddrV4::new(FILE, 7000),
        mark,
        end,
        time.sample().unwrap(),
        cutoff,
    )
    .unwrap()
}

pub(crate) const DEPTH: usize = 32;

pub(crate) const SECOND: &[u8] = b"vol.only2";

pub(crate) fn second_entry(frames: &Frames, volume: u32) -> Vec<u8> {
    let mut second = frames.replies[0].clone();
    for (word, byte) in second.as_chunks_mut::<4>().0.iter_mut().zip(SECOND) {
        word[3] = *byte;
    }
    patch(&mut second, 992, volume);
    patch(&mut second, 996, volume + 1);
    second
}

pub(crate) fn component(index: usize) -> String {
    format!("edge{index:02}")
}

pub(crate) fn full_holder(frames: &Frames) -> (Vec<u8>, Vec<u8>) {
    let mut bytes = vec![0; 51_200];
    for page in bytes.as_chunks_mut::<2048>().0 {
        page[2..4].copy_from_slice(&1234_u16.to_be_bytes());
    }
    bytes[..2].copy_from_slice(&25_u16.to_be_bytes());
    for (index, name) in (0..=DEPTH)
        .map(component)
        .chain([String::from("data")])
        .enumerate()
    {
        // All names are ASCII. The low seven bits of the signed hash
        // determine the bucket, with negative remainders reflected.
        let hash = name.bytes().fold(0_i32, |value, byte| {
            value.wrapping_mul(173).wrapping_add(i32::from(byte))
        });
        let bucket = usize::try_from((hash % 128).unsigned_abs()).unwrap();
        let head = 160 + 2 * bucket;
        let record = u16::try_from(index + 13).unwrap();
        let offset = usize::from(record) * 32;
        bytes.copy_within(head..head + 2, offset + 2);
        bytes[head..head + 2].copy_from_slice(&record.to_be_bytes());
        bytes[offset] = 1;
        patch(&mut bytes, offset + 4, u32::from(record));
        patch(&mut bytes, offset + 8, 1);
        bytes[offset + 12..offset + 12 + name.len()].copy_from_slice(name.as_bytes());
    }
    let status = status_body(frames, 2, 51_200, [8; 2]);
    (data_body(&bytes, &status), status)
}
