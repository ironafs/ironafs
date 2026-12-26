// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The two model servers shared by the datagram and process tests.

use std::{net::Ipv4Addr, path::Path};

use ironafs_proto::{fs, vl};
use ironafs_rx::{
    ServiceId,
    packet::{
        HEADER_SIZE, Header, PACKET_MAX, PAYLOAD_MAX, SendHeader, encode_reply, encode_request,
    },
};
use ironafs_test_support::wire::read_fixture;

use crate::service::{OWN, payload};

pub(super) const VOLUME: &str = "vol.only1";
pub(super) const NAMES: &[u8] = b".\n..\nsmall.txt\nmid.bin\nbig.bin\n";
const FILE_ID: [u8; 12] = [0x20, 0, 0, 9, 0, 0, 0, 1, 0, 0, 0, 1];

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Reply {
    Directory,
    Missing,
    Denied,
    Abort,
    Silent,
}

pub(super) struct Model {
    requests: [Vec<u8>; 4],
    replies: [Vec<u8>; 4],
    outcome: Reply,
    pub(super) calls: usize,
    pub(super) answers: usize,
    pub(super) uuid: Option<[u8; 16]>,
    status: Option<SendHeader>,
}

impl Model {
    pub(super) fn new(address: Ipv4Addr, outcome: Reply) -> Self {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../ironafs-proto/tests/fixtures");
        let capture = |name: &str| read_fixture(&dir, name);
        let mut lookup = capture("vl/vl-lookup-9.request.hex");
        lookup[8..17].copy_from_slice(VOLUME.as_bytes());
        let mut addrs = capture("vl/vl-get-addrs.reply.hex");
        addrs[56..60].copy_from_slice(&address.octets());

        let mut status_request = capture("fs/fs-fetch-status.request.hex");
        status_request[4..16].copy_from_slice(&FILE_ID);
        let mut fetch_request = capture("fs/fs-fetch-data64-whole.request.hex");
        fetch_request[4..16].copy_from_slice(&FILE_ID);

        let status_reply = capture("fs/fs-fetch-status-directory.reply.hex");
        let mut data = 2048_u64.to_be_bytes().to_vec();
        data.extend(capture("directory/directory-3-files.page.hex"));
        data.extend_from_slice(&status_reply);
        if outcome == Reply::Denied {
            // Deny on the last reply, after all RPCs, so the test also
            // requires the operation's publication checks before output.
            data[8 + 2048 + 28..8 + 2048 + 36].fill(0);
        }
        Self {
            requests: [
                lookup,
                capture("vl/vl-get-addrs.request.hex"),
                status_request,
                fetch_request,
            ],
            replies: [
                capture("vl/vl-entry-rw-only.reply.hex"),
                addrs,
                status_reply,
                data,
            ],
            outcome,
            calls: 0,
            answers: 0,
            uuid: None,
            status: None,
        }
    }

    /// Extends the fixture to the directory limit with empty tagged pages.
    pub(super) fn largest_root(&mut self) {
        self.replies[2][12..16].copy_from_slice(&51_200_u32.to_be_bytes());
        let mut data = 51_200_u64.to_be_bytes().to_vec();
        data.extend_from_slice(&self.replies[3][8..8 + 2048]);
        data[8..10].copy_from_slice(&25_u16.to_be_bytes());
        data.resize(8 + 51_200, 0);
        for page in data[8 + 2048..].as_chunks_mut::<2048>().0 {
            page[2..4].copy_from_slice(&1234_u16.to_be_bytes());
        }
        data.extend_from_slice(&self.replies[2]);
        self.replies[3] = data;
    }

    /// Gives a file another name of the same length.
    pub(super) fn rename(&mut self, from: &[u8], to: &[u8]) {
        let data = &mut self.replies[3];
        let at = data.windows(from.len()).position(|name| name == from);
        let at = at.unwrap();
        data[at..at + from.len()].copy_from_slice(to);
    }

    /// Takes a datagram at the specified server and returns packets from it
    /// in delivery order. The second callback crosses the first status call.
    /// The calls must come in the order of an untroubled run.
    pub(super) fn receive(&mut self, port: u16, bytes: &[u8]) -> Vec<Vec<u8>> {
        let header = Header::decode(bytes.first_chunk().unwrap()).unwrap();
        if header.packet_type == 1 && header.flags == 5 {
            let step = match self.calls {
                0..=2 => self.calls,
                3 => 2, // The reset invalidated the first status ticket.
                4 => 3,
                _ => panic!("unexpected call"),
            };
            assert_eq!(bytes[HEADER_SIZE..], self.requests[step]);
        }
        let (answers, answer) = (self.answers, header.packet_type == 1 && header.flags == 4);
        let packets = self.serve(port, bytes);
        assert_eq!(self.answers - answers, usize::from(answer));
        packets
    }

    /// Whether a datagram asks for the root's status.
    pub(super) fn is_status(&self, bytes: &[u8]) -> bool {
        bytes[HEADER_SIZE..] == self.requests[2]
    }

    /// As [`Model::receive`], for a run whose datagrams may be lost, late or
    /// changed: calls come in any number, and an answer to a question that
    /// the server did not ask is ignored.
    pub(super) fn serve(&mut self, port: u16, bytes: &[u8]) -> Vec<Vec<u8>> {
        let header = Header::decode(bytes.first_chunk().unwrap()).unwrap();
        let body = &bytes[HEADER_SIZE..];
        assert_eq!(header.security_index, 0);
        let service = match port {
            vl::PORT => vl::SERVICE_ID,
            fs::PORT => fs::SERVICE_ID,
            _ => panic!("unexpected destination port {port}"),
        };

        if header.packet_type == 1 && header.flags == 4 {
            assert_eq!((port, header.sequence), (fs::PORT, 1));
            let question = question_header(u32::try_from(self.answers + 1).unwrap());
            if self.status.is_none()
                || (header.epoch, header.connection, header.call, header.service)
                    != (
                        question.epoch,
                        question.connection,
                        question.call,
                        question.service,
                    )
            {
                return Vec::new();
            }
            self.answers += 1;
            return match self.answers {
                1 => {
                    self.uuid = Some(identity_uuid(body));
                    vec![question_packet(2, "213 question")]
                }
                2 => {
                    assert_eq!(body, payload(OWN, "213 answer"));
                    reply(self.status.take().unwrap(), &self.replies[2])
                }
                _ => panic!("unexpected callback answer"),
            };
        }
        assert_eq!(header.service, ServiceId(service));
        if header.packet_type == 2 {
            assert_eq!(header.flags, 0x21);
            return Vec::new();
        }
        assert_eq!((header.packet_type, header.sequence), (1, 1));
        assert_eq!(header.flags, 5);
        let step = self
            .requests
            .iter()
            .position(|request| request == body)
            .unwrap();
        assert_eq!(port, if step < 2 { vl::PORT } else { fs::PORT });
        self.calls += 1;

        let key = SendHeader {
            epoch: header.epoch,
            connection: header.connection,
            call: header.call,
            serial: 20,
            service: header.service,
        };
        match (self.outcome, self.calls) {
            (Reply::Missing, 1) => vec![packet(key, 0, 4, 0, &363_524_u32.to_be_bytes())],
            (Reply::Silent, 1) => Vec::new(),
            (Reply::Abort, 3) => vec![packet(key, 0, 4, 0, &106_u32.to_be_bytes())],
            _ if step == 2 && self.answers < 2 => {
                self.status = Some(key);
                vec![question_packet(1, "65538 question")]
            }
            _ => reply(key, &self.replies[step]),
        }
    }
}

/// Compares all fixed octets with CB2 and returns the 16 changing octets.
fn identity_uuid(body: &[u8]) -> [u8; 16] {
    let sample = payload(OWN, "65538 answer");
    assert_eq!(body.len(), sample.len());
    let mut actual = body.to_vec();
    let positions = [4, 5, 6, 7, 10, 11, 14, 15, 19, 23, 27, 31, 35, 39, 43, 47];
    let uuid = positions.map(|at| {
        actual[at] = sample[at];
        body[at]
    });
    assert_eq!(actual, sample);
    assert_eq!(uuid[6] >> 4, 4);
    assert_eq!(uuid[8] >> 6, 2);
    uuid
}

fn question_header(call: u32) -> SendHeader {
    SendHeader {
        epoch: 17,
        connection: 24,
        call,
        serial: call,
        service: ServiceId(1),
    }
}

pub(super) fn question_packet(call: u32, sample: &str) -> Vec<u8> {
    let mut bytes = vec![0; PACKET_MAX];
    let len = encode_request(question_header(call), &payload(OWN, sample), &mut bytes).unwrap();
    bytes.truncate(len);
    bytes
}

fn reply(mut key: SendHeader, body: &[u8]) -> Vec<Vec<u8>> {
    if body.len() <= PAYLOAD_MAX {
        let mut bytes = vec![0; PACKET_MAX];
        let len = encode_reply(key, body, &mut bytes).unwrap();
        bytes.truncate(len);
        return vec![bytes];
    }

    let chunks = body.chunks(PAYLOAD_MAX);
    let count = chunks.len();
    chunks
        .enumerate()
        .map(|(index, chunk)| {
            let seq = u32::try_from(index + 1).unwrap();
            key.serial += 1;
            packet(key, seq, 1, if index + 1 == count { 4 } else { 0 }, chunk)
        })
        .collect()
}

/// Plain words for split DATA and ABORT, which have no public encoder.
fn packet(key: SendHeader, seq: u32, kind: u8, flags: u8, body: &[u8]) -> Vec<u8> {
    let mut bytes = Vec::new();
    for word in [key.epoch, key.connection, key.call, seq, key.serial] {
        bytes.extend(word.to_be_bytes());
    }
    bytes.extend([kind, flags, 0, 0, 0, 0]);
    bytes.extend(key.service.0.to_be_bytes());
    bytes.extend(body);
    bytes
}
