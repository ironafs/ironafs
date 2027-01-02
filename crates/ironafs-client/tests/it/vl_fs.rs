// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Reduced VL and FS vectors with independent listing request and reply bodies.

#[path = "vl_fs/crossing.rs"]
pub(crate) mod crossing;

use std::{net::Ipv4Addr, sync::Arc};

use ironafs_proto::ServerUuid;
use ironafs_rx::Peer;
use ironafs_test_support::Flag;
pub(crate) use ironafs_test_support::wire::proto_fixture as capture;

use super::client::ListingRequest;
pub(crate) use super::script::FILE;
use super::script::{LOCAL, Script, Time, packet, peer};

pub(crate) const VL: Ipv4Addr = Ipv4Addr::new(192, 0, 2, 11);
pub(crate) const SERVER: ServerUuid = ServerUuid([
    1, 35, 69, 103, 137, 171, 28, 222, 129, 240, 2, 0, 198, 0, 127, 1,
]);
pub(crate) const VOLUME: u32 = 0x2000_0009;
pub(crate) const STATUS_START: usize = 8 + 2048;

pub(crate) struct Frames {
    pub name: &'static [u8],
    pub requests: [Vec<u8>; 4],
    pub replies: [Vec<u8>; 4],
}

impl Frames {
    pub(crate) fn new(shape: usize) -> Self {
        let (file, name, volume): (_, &[_], u32) = match shape {
            0 | 1 => ("vl-entry-rw-only.reply.hex", b"vol.only1", VOLUME),
            2 => ("vl-entry-2-sites.reply.hex", b"vol.demo", 0x2000_0000),
            3 => ("vl-entry-3-sites.reply.hex", b"vol.demo2", 0x2000_0003),
            _ => panic!("unknown entry shape"),
        };
        let mut entry = capture(&format!("vl/{file}"));
        if shape == 1 {
            patch(&mut entry, 260, 2);
            entry.copy_within(264..308, 308);
            patch(&mut entry, 308, 0x1234_5678);
            patch(&mut entry, 944, 0x32);
        }
        let mut lookup = match shape {
            2 => capture("vl/vl-lookup-8.request.hex"),
            _ => capture("vl/vl-lookup-9.request.hex"),
        };
        lookup[8..8 + name.len()].copy_from_slice(name);
        let resolve = capture("vl/vl-get-addrs.request.hex");
        let mut returned_address = capture("vl/vl-get-addrs.reply.hex");
        returned_address[56..60].copy_from_slice(&FILE.octets());

        let mut status_request = capture("fs/fs-fetch-status.request.hex");
        patch(&mut status_request, 4, volume);
        let status = capture("fs/fs-fetch-status-directory.reply.hex");
        let mut fetch = capture("fs/fs-fetch-data64-whole.request.hex");
        fetch[4..16].copy_from_slice(&status_request[4..16]);
        let page = capture("directory/directory-3-files.page.hex");
        let mut data = vec![0, 0, 0, 0, 0, 0, 8, 0];
        data.extend(page);
        data.extend_from_slice(&status);
        patch(&mut data, STATUS_START + 16, 22);

        Self {
            name,
            requests: [lookup, resolve, status_request, fetch],
            replies: [entry, returned_address, status, data],
        }
    }

    pub(crate) fn queue(&self, script: &Script, step: usize, call: u32) {
        self.queue_from(script, step, call, endpoint(step));
    }

    pub(crate) fn queue_from(
        &self,
        script: &Script,
        step: usize,
        call: u32,
        destination: (Peer, u16, u32),
    ) {
        queue_body(script, call, destination, &self.replies[step]);
    }
}

pub(crate) fn inputs<'a>(time: &Time, frames: &'a Frames, cancel: Arc<Flag>) -> ListingRequest<'a> {
    ListingRequest {
        volume: frames.name,
        location: VL,
        location_loopback_only: false,
        file_addresses: &[FILE],
        deadline: time.deadline(),
        cancel,
    }
}

pub(crate) fn driver() -> Script {
    let script = Script::default();
    script.allow_peer(endpoint(0).0);
    script.would_block();
    script
}

pub(crate) fn queue_body(
    script: &Script,
    call: u32,
    (peer, service, connection): (Peer, u16, u32),
    body: &[u8],
) {
    for (index, data) in body.chunks(1416).enumerate() {
        let sequence = u32::try_from(index + 1).unwrap();
        let flags = if index + 1 == body.len().div_ceil(1416) {
            4
        } else {
            0
        };
        script.read_at(
            peer,
            LOCAL,
            false,
            packet(
                [42, connection, call, sequence, 4 + sequence],
                1,
                flags,
                service,
                data,
            ),
        );
    }
}

pub(crate) fn queue_abort(
    script: &Script,
    call: u32,
    (peer, service, connection): (Peer, u16, u32),
    code: i32,
) {
    script.read_at(
        peer,
        LOCAL,
        false,
        abort_packet(connection, call, service, code),
    );
}

pub(crate) fn abort_packet(connection: u32, call: u32, service: u16, code: i32) -> Vec<u8> {
    packet(
        [42, connection, call, 0, 1],
        4,
        0,
        service,
        &code.to_be_bytes(),
    )
}

pub(crate) fn endpoint(step: usize) -> (Peer, u16, u32) {
    if step < 2 {
        (Peer((VL, 7003).into()), 52, 4)
    } else {
        (peer(), 1, 8)
    }
}

pub(crate) fn patch(bytes: &mut [u8], at: usize, value: u32) {
    bytes[at..at + 4].copy_from_slice(&value.to_be_bytes());
}

pub(crate) fn one_reply() -> Vec<u8> {
    bulk_reply(1)
}

pub(crate) fn bulk_reply(count: usize) -> Vec<u8> {
    let mixed = capture("fs/fs-inline-bulk-mixed.reply.hex");
    let word = u32::try_from(count).unwrap().to_be_bytes();
    [
        word.to_vec(),
        mixed[4..88].repeat(count),
        word.to_vec(),
        mixed[260..272].repeat(count),
        mixed[296..320].to_vec(),
    ]
    .concat()
}

pub(crate) fn suspect() -> Vec<u8> {
    packet([81, 12, 1, 1, 1], 1, 5, 1, &204_u32.to_be_bytes())
}

pub(crate) fn requests_on_wire(script: &Script) -> Vec<(Vec<u8>, Peer)> {
    script
        .writes()
        .into_iter()
        .zip(script.destinations())
        .filter(|(bytes, _)| bytes[20] == 1 && bytes[21] == 5)
        .collect()
}

pub(crate) fn procedures_on_wire(script: &Script) -> Vec<u32> {
    requests_on_wire(script)
        .iter()
        .map(|(packet, _)| u32::from_be_bytes(packet[28..32].try_into().unwrap()))
        .collect()
}

pub(crate) fn wire_words(words: &[u32]) -> Vec<u8> {
    words.iter().flat_map(|word| word.to_be_bytes()).collect()
}

pub(crate) fn status_body(frames: &Frames, kind: u32, length: u32, masks: [u32; 2]) -> Vec<u8> {
    let mut reply = frames.replies[2].clone();
    patch(&mut reply, 4, kind);
    patch(&mut reply, 12, length);
    patch(&mut reply, 28, masks[0]);
    patch(&mut reply, 32, masks[1]);
    reply
}

pub(crate) fn data_body(payload: &[u8], status: &[u8]) -> Vec<u8> {
    let mut reply = wire_words(&[0, u32::try_from(payload.len()).unwrap()]);
    reply.extend(payload);
    reply.extend(status);
    reply
}
