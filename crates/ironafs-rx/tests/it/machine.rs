// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Outgoing call scripts through the machine's owner interface.

use core::time::Duration;

use ironafs_rx::machine::{
    AckResult, Bracket, CallId, Input, Local, Machine, Notice, Open, Outcome, RequestResult, Send,
    SendKind, SendResult, Start,
};
use ironafs_rx::packet::PACKET_MAX;
use ironafs_rx::{AddrFamily, ConnId, EndpointGeneration, Peer, ServiceId};
use ironafs_time::{AwakeInstant, BootInstant, Deadline, Doubt, Stamp, WallTime};

use super::decode_invariants::PEER;

mod lifecycle;
mod receive;

const LOCAL: Local = (AddrFamily::V4, EndpointGeneration(1));
const HANDLE: ConnId = ConnId(1);
const CALL: CallId = CallId(1);
const SERVICE: ServiceId = ServiceId(1);

fn stamp(ms: u64) -> Stamp {
    Stamp {
        boot: BootInstant::from_nanos(ms * 1_000_000),
        awake: AwakeInstant::from_nanos(ms * 1_000_000),
        wall: WallTime::UNIX_EPOCH,
        doubt: Doubt { awake: 0, boot: 0 },
        episodes: 0,
    }
}

#[expect(
    clippy::disallowed_methods,
    reason = "rule 7: scripted stamps are the test clock"
)]
fn deadline(ms: u64) -> Deadline {
    Deadline::boot_after(&stamp(0), &stamp(0), Duration::from_millis(ms)).unwrap()
}

fn open(handle: ConnId) -> Open {
    Open {
        handle,
        local: LOCAL,
        peer: PEER,
        service: SERVICE,
        permit: 1,
    }
}

fn draw_pair(epoch: u32, id: u32) -> impl FnMut(&mut [u8; 8]) -> bool {
    move |bytes| {
        let (first, second) = bytes.split_at_mut(4);
        first.copy_from_slice(&epoch.to_be_bytes());
        second.copy_from_slice(&id.to_be_bytes());
        true
    }
}

fn start(handle: ConnId, call: CallId) -> Start<'static> {
    Start {
        handle,
        call,
        request: b"request",
        request_cap: 7,
        reply_cap: 1_048_576,
        deadline: deadline(120_000),
        timeout: None,
        keepalive: false,
    }
}

#[derive(Default)]
struct Script {
    machine: Machine,
    notices: Vec<Notice>,
}

impl Script {
    #[track_caller]
    fn step(&mut self, time: Option<Stamp>, input: Input<'_>) {
        assert_eq!(
            self.machine
                .step(time, input, &mut |n| self.notices.push(n)),
            Ok(())
        );
    }

    #[track_caller]
    fn at(&mut self, ms: u64, input: Input<'_>) {
        self.step(Some(stamp(ms)), input);
    }

    #[track_caller]
    fn send(&mut self) -> Option<(Send, Vec<u8>)> {
        let mut bytes = [0; PACKET_MAX];
        let action = self
            .machine
            .next_send(&mut bytes, &mut |n| self.notices.push(n))?;
        Some((action, bytes[..action.len].to_vec()))
    }

    #[track_caller]
    fn sent(&mut self, action: Send, result: SendResult) {
        assert!(
            self.machine
                .sent(action.id, result, &mut |n| self.notices.push(n))
        );
    }

    #[track_caller]
    fn request(&mut self, result: RequestResult) -> Vec<u8> {
        let (action, bytes) = self.send().unwrap();
        assert_eq!(action.kind, SendKind::Request);
        self.sent(action, SendResult::Request(result));
        bytes
    }

    #[track_caller]
    fn handed(&mut self, pre: u64, post: u64) -> Vec<u8> {
        self.request(RequestResult::Accepted(Bracket {
            pre: Some(stamp(pre)),
            post: Some(stamp(post)),
        }))
    }

    #[track_caller]
    fn read(&mut self, ms: u64, bytes: &[u8]) {
        self.at(
            ms,
            Input::Read {
                local: LOCAL,
                peer: PEER,
                bytes,
            },
        );
    }

    #[track_caller]
    fn ack(&mut self, result: AckResult) -> Vec<u8> {
        let (action, bytes) = self.send().unwrap();
        assert_eq!(action.kind, SendKind::Ack);
        self.sent(action, SendResult::Ack(result));
        bytes
    }

    #[track_caller]
    fn opened() -> Self {
        let mut script = Self::default();
        script.at(0, Input::Open(open(HANDLE), &mut draw_pair(1, 1)));
        assert_eq!(script.notices.pop(), Some(Notice::Opened(HANDLE, Ok(()))));
        script
    }

    #[track_caller]
    fn outcome(&mut self, id: CallId, expected: Outcome) {
        assert_eq!(
            core::mem::take(&mut self.notices),
            [Notice::Call(id, expected)]
        );
    }
}

// The peer packet is written by offset from the wire rules, independently
// of the encoder and its choice of flags, lengths and advertisement words.
fn packet(request: &[u8], kind: u8, flags: u8, seq: u32, serial: u32, body: &[u8]) -> Vec<u8> {
    let mut bytes = request[..12].to_vec();
    bytes.extend(seq.to_be_bytes());
    bytes.extend(serial.to_be_bytes());
    bytes.extend([kind, flags, 0, 0, 0, 0, 0, 1]);
    bytes.extend_from_slice(body);
    bytes
}

fn data(req: &[u8], seq: u32, flags: u8, body: &[u8]) -> Vec<u8> {
    packet(req, 1, flags, seq, 100 + seq, body)
}

fn abort(req: &[u8], code: i32) -> Vec<u8> {
    packet(req, 4, 0, 0, 7, &code.to_be_bytes())
}
