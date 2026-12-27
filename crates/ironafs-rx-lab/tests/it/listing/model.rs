// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The two model servers shared by the datagram and process tests.

use std::{collections::VecDeque, net::Ipv4Addr, path::Path};

use ironafs_proto::{fs, vl};
use ironafs_rx::{
    ServiceId,
    packet::{
        HEADER_SIZE, Header, PACKET_MAX, PAYLOAD_MAX, SendHeader, encode_reply, encode_request,
    },
};
use ironafs_test_support::wire::{fixture, read_fixture};

use crate::service::{OWN, payload};

pub(super) const VOLUME: &str = "vol.only1";
pub(super) const NAMES: &[u8] = b".\n..\nsmall.txt\nmid.bin\nbig.bin\n";
pub(super) const CHILD_NAMES: &[u8] = b".\n..\nsmall.txt\nmid.bin\nlinkjw\n";
pub(super) const CHILD: &str = "mid.bin";
pub(super) const FILE: &str = "mid.bin/small.txt";
/// A raw replacement for small.txt in the same directory bucket.
pub(super) const RAW_NAME: &[u8] = b"\xffmall.txh";
pub(super) const PIECE: usize = 262_144;
pub(super) const LIMIT: usize = 4_194_304;
const CHILD_ID: [u32; 2] = [4, 3];
const FILE_CHILD_ID: [u32; 2] = [33, 89];
const FILE_ID: [u8; 12] = [0x20, 0, 0, 9, 0, 0, 0, 1, 0, 0, 0, 1];
const SR3: &str = include_str!("../../../../ironafs-rx/tests/fixtures/packet/rx-sr03.txt");
const INIT_STATE_CALL: u32 = 3;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Reply {
    Directory,
    FirstContact,
    InitState,
    Missing,
    Denied,
    Abort,
    Silent,
}

pub(super) struct Model {
    requests: Vec<Vec<u8>>,
    replies: Vec<Vec<u8>>,
    outcome: Reply,
    interruption: Option<(usize, Reply)>,
    pub(super) calls: usize,
    pub(super) answers: usize,
    pub(super) uuid: Option<[u8; 16]>,
    status: Option<SendHeader>,
    acks: VecDeque<(Vec<u8>, Vec<Vec<u8>>)>,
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
        let mut data = data_reply(
            &capture("directory/directory-3-files.page.hex"),
            &status_reply,
        );
        if outcome == Reply::Denied {
            // Deny on the last reply, after all RPCs, so the test also
            // requires the operation's publication checks before output.
            data[8 + 2048 + 28..8 + 2048 + 36].fill(0);
        }
        Self {
            requests: vec![
                lookup,
                capture("vl/vl-get-addrs.request.hex"),
                status_request,
                fetch_request,
            ],
            replies: vec![
                capture("vl/vl-entry-rw-only.reply.hex"),
                addrs,
                status_reply,
                data,
            ],
            outcome,
            interruption: None,
            calls: 0,
            answers: 0,
            uuid: None,
            status: None,
            acks: VecDeque::new(),
        }
    }

    /// Turns the root fixture's mid.bin into a directory with its own entries.
    pub(super) fn child(&mut self) {
        let mut data = self.replies[3].clone();
        for (record, id) in [(13, CHILD_ID), (15, FILE_CHILD_ID), (16, [8, 5])] {
            let at = 8 + record * 32 + 4;
            data[at..at + 8].copy_from_slice(&id.map(u32::to_be_bytes).concat());
        }
        // "linkjw" shares the bucket of "big.bin" in the recorded page.
        self.replies.push(self.replies[2].clone());
        self.replies.push(data);
        self.rename_in(5, b"big.bin", b"linkjw");
        self.requests.push(self.request_for(2, CHILD_ID));
        self.requests.push(self.request_for(3, CHILD_ID));
    }

    /// Lets the root also name the child directory by an octet that is not UTF-8.
    #[cfg(unix)]
    pub(super) fn child_by_raw_name(&mut self) {
        let at = 8 + 15 * 32 + 4;
        self.replies[3][at..at + 8].copy_from_slice(&CHILD_ID.map(u32::to_be_bytes).concat());
        self.rename(b"small.txt", RAW_NAME);
    }

    /// Adds the named nested file. Its contents are the oracle for stdout.
    pub(super) fn file(&mut self, length: usize) -> Vec<u8> {
        self.object(FILE_CHILD_ID, 1, length);
        // Beyond the limit the status alone is enough to refuse the read.
        if length > LIMIT {
            return Vec::new();
        }
        let status = self.replies.last().unwrap().clone();
        let bytes = (0..=u8::MAX)
            .chain([0xa5])
            .cycle()
            .take(length)
            .collect::<Vec<_>>();
        // Even an empty file requires an authorized data call at offset zero.
        for index in 0..length.div_ceil(PIECE).max(1) {
            let offset = index * PIECE;
            let end = (offset + PIECE).min(length);
            let mut request = self.request_for(3, FILE_CHILD_ID);
            request[20..24].copy_from_slice(&u32::try_from(offset).unwrap().to_be_bytes());
            request[28..32].copy_from_slice(&u32::try_from(PIECE).unwrap().to_be_bytes());
            self.requests.push(request);
            self.replies.push(data_reply(&bytes[offset..end], &status));
        }
        bytes
    }

    /// Appends the status for a terminal object with no data reply yet.
    pub(super) fn object(&mut self, id: [u32; 2], kind: u32, length: usize) {
        let mut status = self.replies[2].clone();
        status[4..8].copy_from_slice(&kind.to_be_bytes());
        status[12..16].copy_from_slice(&u32::try_from(length).unwrap().to_be_bytes());
        self.requests.push(self.request_for(2, id));
        self.replies.push(status);
    }

    fn request_for(&self, template: usize, id: [u32; 2]) -> Vec<u8> {
        let mut request = self.requests[template].clone();
        request[8..16].copy_from_slice(&id.map(u32::to_be_bytes).concat());
        request
    }

    /// Changes a status word in a status-only or data reply.
    pub(super) fn status_word(&mut self, step: usize, word: usize, value: u32) {
        let reply = &mut self.replies[step];
        let at = reply.len() - 120 + word * 4;
        reply[at..at + 4].copy_from_slice(&value.to_be_bytes());
    }

    /// Provides a scripted refusal, silence or a server call on a selected reply.
    pub(super) fn interrupt(&mut self, step: usize, outcome: Reply) {
        self.interruption = Some((step, outcome));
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

    /// Gives a root file another name of the same length.
    pub(super) fn rename(&mut self, from: &[u8], to: &[u8]) {
        self.rename_in(3, from, to);
    }

    /// Replaces an entry's name with one in the same bucket.
    pub(super) fn rename_in(&mut self, step: usize, from: &[u8], to: &[u8]) {
        assert!(to.len() <= from.len());
        let data = &mut self.replies[step];
        let at = data.windows(from.len()).position(|name| name == from);
        let at = at.unwrap();
        data[at..at + from.len()].fill(0);
        data[at..at + to.len()].copy_from_slice(to);
    }

    /// Takes a datagram at the specified server and returns packets from it
    /// in delivery order. The second callback crosses the first status call.
    /// The calls must come in the order of an untroubled run.
    pub(super) fn receive(&mut self, port: u16, bytes: &[u8]) -> Vec<Vec<u8>> {
        let header = Header::decode(bytes.first_chunk().unwrap()).unwrap();
        if self.outcome == Reply::InitState
            || self
                .interruption
                .is_some_and(|(_, reply)| reply == Reply::InitState)
        {
            let dropped = question_header(INIT_STATE_CALL);
            assert_ne!(
                (header.epoch, header.connection, header.call),
                (dropped.epoch, dropped.connection, dropped.call),
                "procedure 205 drew a datagram"
            );
        }
        if header.packet_type == 1 && header.flags == 5 {
            self.assert_acks_sent();
            let step = match self.calls {
                0..=2 => self.calls,
                3 => 2, // The reset invalidated the first status ticket.
                _ => self.calls - 1,
            };
            assert_eq!(bytes[HEADER_SIZE..], self.requests[step]);
        }
        let (answers, answer) = (self.answers, header.packet_type == 1 && header.flags == 4);
        let packets = self.serve(port, bytes);
        assert_eq!(self.answers - answers, usize::from(answer));
        packets
    }

    pub(super) fn assert_acks_sent(&self) {
        assert!(!self.awaiting_ack(), "missing client ACK");
    }

    pub(super) fn awaiting_ack(&self) -> bool {
        !self.acks.is_empty()
    }

    /// Whether a datagram asks for the first status of the run.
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
            assert_eq!(port, fs::PORT);
            return self.answer_question(header, body);
        }
        assert_eq!(header.service, ServiceId(service));
        if header.packet_type == 2 {
            assert_eq!(header.flags, 0x21);
            if self.outcome == Reply::FirstContact && self.calls <= 5 {
                return self.receive_ack(header, body);
            }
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
            serial: if self.outcome == Reply::FirstContact {
                header.serial
            } else {
                20
            },
            service: header.service,
        };
        if let Some((at, outcome)) = self.interruption
            && step == at
        {
            return match outcome {
                Reply::Silent => Vec::new(),
                Reply::Abort => vec![packet(key, 0, 4, 0, &106_u32.to_be_bytes())],
                Reply::InitState => {
                    let mut packets = vec![packet(
                        question_header(INIT_STATE_CALL),
                        1,
                        1,
                        5,
                        &205_u32.to_be_bytes(),
                    )];
                    packets.extend(reply(key, &self.replies[step]));
                    packets
                }
                _ => panic!("unsupported interruption"),
            };
        }
        match (self.outcome, self.calls) {
            (Reply::Missing, 1) => vec![packet(key, 0, 4, 0, &363_524_u32.to_be_bytes())],
            (Reply::Silent, 1) => Vec::new(),
            (Reply::Abort, 3) => vec![packet(key, 0, 4, 0, &106_u32.to_be_bytes())],
            _ if step == 2 && self.answers < 2 => self.first_questions(key),
            (Reply::FirstContact, _) if step <= 3 => self.recorded_reply(key, step),
            _ => reply(key, &self.replies[step]),
        }
    }

    /// Accepts an answer only to the model's outstanding question.
    fn answer_question(&mut self, header: Header, body: &[u8]) -> Vec<Vec<u8>> {
        assert_eq!(header.sequence, 1);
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
        // The ping came before the first question, so its answer goes first.
        self.assert_acks_sent();
        self.answers += 1;
        let mut packets = match self.answers {
            1 => {
                self.uuid = Some(identity_uuid(body));
                vec![question_packet(2, "213 question")]
            }
            2 => {
                assert_eq!(body, payload(OWN, "213 answer"));
                let status = self.status.take().unwrap();
                if self.outcome == Reply::FirstContact {
                    self.recorded_reply(status, 2)
                } else {
                    reply(status, &self.replies[2])
                }
            }
            _ => panic!("unexpected callback answer"),
        };
        if self.outcome == Reply::FirstContact {
            // The callback connection sends question 1, ACK 1, question 2, ACK 2.
            let serial = 2 * question.call;
            if self.answers == 1 {
                packets[0][16..20].copy_from_slice(&(serial + 1).to_be_bytes());
            }
            packets.insert(
                0,
                recorded_ack(SendHeader { serial, ..question }, "ACK reason 8 first 2"),
            );
        }
        packets
    }

    /// Queues the opening status call until the model's callback exchange ends.
    fn first_questions(&mut self, request: SendHeader) -> Vec<Vec<u8>> {
        self.status = Some(request);
        let mut packets = Vec::new();
        match self.outcome {
            Reply::FirstContact => packets.push(self.ping(request)),
            Reply::InitState => packets.push(packet(
                question_header(INIT_STATE_CALL),
                1,
                1,
                5,
                &205_u32.to_be_bytes(),
            )),
            _ => {}
        }
        packets.push(question_packet(1, "65538 question"));
        packets
    }

    /// The ping on a call that the client has just made. Its answer is owed.
    fn ping(&mut self, request: SendHeader) -> Vec<u8> {
        let serial = request.serial + 1;
        let answer = recorded_ack(SendHeader { serial, ..request }, "ACK reason 7 first 1");
        self.acks.push_back((answer, Vec::new()));
        recorded_ack(
            SendHeader {
                serial: 1,
                ..request
            },
            "ACK reason 6 first 1",
        )
    }

    fn receive_ack(&mut self, header: Header, body: &[u8]) -> Vec<Vec<u8>> {
        let (expected, packets) = self.acks.pop_front().expect("unexpected client ACK");
        assert_eq!(
            header,
            Header::decode(expected.first_chunk().unwrap()).unwrap()
        );
        let expected_body = &expected[HEADER_SIZE..];
        assert_eq!(body.len(), expected_body.len());
        for (field, bytes) in [
            ("buffer space", 0..2),
            ("max skew", 2..4),
            ("first packet", 4..8),
            ("previous packet", 8..12),
            ("echoed serial", 12..16),
            ("reason", 16..17),
            ("entry count", 17..18),
            ("padding", 18..21),
            ("trailer words", 21..37),
        ] {
            assert_eq!(body[bytes.clone()], expected_body[bytes], "ACK {field}");
        }
        packets
    }

    fn recorded_reply(&mut self, request: SendHeader, step: usize) -> Vec<Vec<u8>> {
        let serial = match self.calls {
            1 => 1,
            2 | 3 => 2,
            _ => 3,
        };
        let mut data = reply(SendHeader { serial, ..request }, &self.replies[step]);
        // The third call has sent its answer to the ping already.
        let mut ack = SendHeader {
            serial: request.serial + 1 + u32::from(self.calls == 3),
            ..request
        };
        let completion = if step == 3 {
            assert_eq!(data.len(), 2);
            data[0][21] |= 2;
            let last = data.pop().unwrap();
            self.acks
                .push_back((recorded_ack(ack, "ACK reason 1 first 2"), vec![last]));
            ack.serial += 1;
            "ACK reason 8 first 3"
        } else {
            "ACK reason 8 first 2"
        };
        self.acks
            .push_back((recorded_ack(ack, completion), Vec::new()));
        data
    }
}

fn data_reply(data: &[u8], status: &[u8]) -> Vec<u8> {
    let mut reply = u64::try_from(data.len()).unwrap().to_be_bytes().to_vec();
    reply.extend_from_slice(data);
    reply.extend_from_slice(status);
    reply
}

/// Rebinds the recorded ACK to the model call, preserving its flags and body.
fn recorded_ack(key: SendHeader, fields: &str) -> Vec<u8> {
    let hex = SR3
        .lines()
        .find_map(|line| {
            let (_, columns) = line.split_once(" | ")?;
            let (note, hex) = columns.split_once(" | ")?;
            note.starts_with(fields).then_some(hex)
        })
        .unwrap();
    let bytes = fixture(hex);
    let header = Header::decode(bytes.first_chunk().unwrap()).unwrap();
    let mut rebound = packet(
        key,
        header.sequence,
        header.packet_type,
        header.flags,
        &bytes[HEADER_SIZE..],
    );
    rebound[22..26].copy_from_slice(&bytes[22..26]);
    rebound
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
