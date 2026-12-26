// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

#![no_main]

//! Compare outgoing runs with and without an unmatched datagram.

use core::{
    net::{Ipv4Addr, SocketAddr, SocketAddrV4},
    time::Duration,
};

use ironafs_rx::machine::{
    AckResult, Bracket, CallId, Failure, Input, Local, Machine, Notice, Open, Outcome,
    RequestResult, Send, SendKind, SendResult, Start,
};
use ironafs_rx::packet::PACKET_MAX;
use ironafs_rx::{AddrFamily, ConnId, EndpointGeneration, Peer, ServiceId};
use ironafs_time::{AwakeInstant, BootInstant, Deadline, Doubt, Stamp, WallTime};
use libfuzzer_sys::fuzz_target;

const BOUND: usize = 2048;
const LOCAL: Local = (AddrFamily::V4, EndpointGeneration(1));
const PEER: Peer = Peer(SocketAddr::V4(SocketAddrV4::new(
    Ipv4Addr::new(192, 0, 2, 1),
    7000,
)));
const HANDLE: ConnId = ConnId(1);
const CALL: CallId = CallId(1);

fn stamp(ms: u32, doubt: u64) -> Stamp {
    let nanos = u64::from(ms) * 1_000_000;
    Stamp {
        boot: BootInstant::from_nanos(nanos),
        awake: AwakeInstant::from_nanos(nanos),
        wall: WallTime::UNIX_EPOCH,
        doubt: Doubt {
            boot: doubt,
            awake: 0,
        },
        episodes: doubt,
    }
}

struct Run {
    machine: Machine,
    notices: Vec<Notice>,
    req: [u8; 12],
    handed: bool,
}

impl Run {
    fn new(deadline: Deadline, cap: usize) -> Self {
        let mut run = Self {
            machine: Machine::new(),
            notices: Vec::new(),
            req: [0; 12],
            handed: false,
        };
        let open = Open {
            handle: HANDLE,
            local: LOCAL,
            peer: PEER,
            service: ServiceId(1),
            permit: 1,
        };
        run.step(
            Some(stamp(0, 0)),
            Input::Open(open, &mut |bytes| {
                *bytes = [0, 0, 0, 1, 0, 0, 0, 2];
                true
            }),
        );
        assert_eq!(run.notices.pop(), Some(Notice::Opened(HANDLE, Ok(()))));
        run.step(
            Some(stamp(0, 0)),
            Input::Start(Start {
                handle: HANDLE,
                call: CALL,
                request: b"x",
                request_cap: 1,
                reply_cap: cap,
                deadline,
                timeout: Some(Duration::from_secs(10)),
                keepalive: false,
            }),
        );
        run
    }

    fn step(&mut self, stamp: Option<Stamp>, input: Input<'_>) {
        assert_eq!(
            self.machine
                .step(stamp, input, &mut |n| self.notices.push(n)),
            Ok(())
        );
    }

    fn drain(&mut self, now: Stamp, decision: u8) -> Vec<(Send, Vec<u8>)> {
        let mut result = Vec::new();
        let mut output = [0; PACKET_MAX];
        while let Some(send) = self
            .machine
            .next_send(&mut output, &mut |n| self.notices.push(n))
        {
            assert_eq!(send.call, CALL);
            assert_eq!(send.connection, HANDLE);
            assert_eq!((send.local, send.peer, send.permit), (LOCAL, PEER, 1));
            assert!(result.len() <= 65);
            let bytes = output.get(..send.len).unwrap_or_default();
            assert_eq!(bytes.len(), send.len);
            let verdict = match send.kind {
                SendKind::Request => {
                    assert!(!self.handed);
                    assert_eq!(self.notices.len(), 0);
                    assert_eq!(bytes.get(20..), Some(&b"\x01\x05\0\0\0\0\0\x01x"[..]));
                    if let Some(id) = bytes.first_chunk() {
                        self.req = *id;
                    }
                    let bracket = Bracket {
                        pre: Some(now),
                        post: Some(now),
                    };
                    let verdict = match decision % 6 {
                        0 => RequestResult::Blocked(Some(now.awake)),
                        1 => RequestResult::Refused,
                        2 => RequestResult::Accepted(Bracket {
                            post: None,
                            ..bracket
                        }),
                        3 => RequestResult::Uncertain(bracket),
                        _ => RequestResult::Accepted(bracket),
                    };
                    self.handed = matches!(
                        verdict,
                        RequestResult::Accepted(_) | RequestResult::Uncertain(_)
                    );
                    SendResult::Request(verdict)
                }
                SendKind::Ack => {
                    assert!(self.handed);
                    assert!(
                        self.notices
                            .iter()
                            .all(|notice| matches!(notice, Notice::Call(_, Outcome::Completed(_))))
                    );
                    assert_eq!(bytes.first_chunk::<12>(), Some(&self.req));
                    assert_eq!(bytes.len(), 65);
                    assert_eq!(bytes.get(20..22), Some(&b"\x02\x21"[..]));
                    assert_eq!(bytes.get(45), Some(&0));
                    assert_eq!(
                        bytes.get(46..),
                        Some(&b"\0\0\0\0\0\x05\xa4\0\0\x05\xa4\0\0\0\x20\0\0\0\x01"[..])
                    );
                    assert!(bytes.get(44).is_some_and(|r| matches!(r, 1 | 7 | 8)));
                    SendResult::Ack(match decision % 3 {
                        0 => AckResult::Refused,
                        1 => AckResult::Lost,
                        _ => AckResult::Accepted,
                    })
                }
            };
            assert!(
                self.machine
                    .sent(send.id, verdict, &mut |n| self.notices.push(n))
            );
            result.push((send, bytes.to_vec()));
        }
        result
    }

    fn read(&mut self, now: Option<Stamp>, bytes: &[u8]) {
        let before = self.notices.len();
        self.step(
            now,
            Input::Read {
                local: LOCAL,
                peer: PEER,
                bytes,
            },
        );
        if let Some(Notice::Call(_, Outcome::Aborted(code, via))) = self.notices.get(before) {
            assert!(self.handed);
            assert_eq!(via.received, now);
            assert_eq!(bytes.first_chunk::<12>(), Some(&self.req));
            assert_eq!(bytes.get(20), Some(&4));
            assert!(bytes.get(21).is_some_and(|flags| flags & 1 == 0));
            assert_eq!(
                bytes
                    .get(28..)
                    .and_then(<[u8]>::first_chunk)
                    .map(|word| i32::from_be_bytes(*word)),
                Some(*code)
            );
            assert_eq!(bytes.len(), 32);
        }
    }
}

fn compare(a: &mut Run, b: &mut Run, now: Stamp, decision: u8) {
    assert_eq!(a.drain(now, decision), b.drain(now, decision));
    assert_eq!(a.notices, b.notices);
    assert!(a.notices.len() <= 1);
}

fn patched_packet(identity: [u8; 12], kind: u8) -> Vec<u8> {
    let fixture: &[u8] = match kind {
        7 => include_bytes!("../seeds/ironafs-rx_packet/abort"),
        8 => include_bytes!("../seeds/ironafs-rx_packet/ack"),
        _ => include_bytes!("../seeds/ironafs-rx_packet/extended-ack"),
    };
    let mut packet = fixture.to_vec();
    if let Some(header) = packet.first_chunk_mut::<12>() {
        *header = identity;
    }
    packet
}

#[expect(
    clippy::disallowed_methods,
    reason = "rule 7: fuzz runs use a scripted clock"
)]
fn scripted_deadline(zero: Stamp) -> Option<Deadline> {
    Deadline::boot_after(&zero, &zero, Duration::from_secs(20)).ok()
}

fn data_packet(identity: [u8; 12], seq: u32, serial: u8, flags: u8, body: &[u8]) -> Vec<u8> {
    let mut packet = identity.to_vec();
    packet.extend(seq.to_be_bytes());
    packet.extend([0, 0, 0, serial, 1, flags, 0, 0, 0, 0, 0, 1]);
    packet.extend_from_slice(body);
    packet
}

// Three distinct payloads leave a gap, then close it. Every kept packet
// is in the window, so the running sum is the entire receive charge.
fn check_cap(deadline: Deadline, cap: usize, lengths: [u8; 3]) {
    let mut run = Run::new(deadline, cap);
    let now = stamp(0, 0);
    assert_eq!(run.drain(now, 4).len(), 1);
    let mut held = 0;
    let mut expected = Vec::new();
    let [prefix, middle, last] = lengths;
    for (seq, length, flags) in [(1, prefix, 0), (3, last, 4), (2, middle, 0)] {
        let body = vec![seq; usize::from(length) + 1];
        held += body.len();
        let packet = data_packet(run.req, u32::from(seq), seq, flags, &body);
        run.read(Some(now), &packet);
        if held > cap {
            assert_eq!(
                run.notices,
                [Notice::Call(
                    CALL,
                    Outcome::Failed(Failure::ReplyTooLarge, true)
                )]
            );
            assert_eq!(run.drain(now, 4), []);
            return;
        }
        if seq == 2 {
            for (i, length) in (1_u8..=3).zip(lengths) {
                expected.extend(vec![i; usize::from(length) + 1]);
            }
            assert!(
                matches!(run.notices.as_slice(), [Notice::Call(CALL, Outcome::Completed(reply))] if reply.bytes == expected)
            );
            assert_eq!(run.drain(now, 4).len(), 1);
        } else {
            assert_eq!(run.notices, []);
        }
    }
}

fn check(script: &[u8]) {
    let Some(([mode, cap], mut rest)) = script
        .get(..script.len().min(BOUND))
        .and_then(<[u8]>::split_first_chunk::<2>)
    else {
        return;
    };
    let zero = stamp(0, 0);
    let Some(deadline) = scripted_deadline(zero) else {
        return;
    };
    let cap = usize::from(*cap);
    if let Some(lengths) = rest.first_chunk::<3>() {
        check_cap(deadline, cap, *lengths);
    }
    let mut a = Run::new(deadline, cap);
    let mut b = Run::new(deadline, cap);
    let mut ms = 0_u32;
    let mut doubt = 0;
    compare(&mut a, &mut b, zero, *mode);

    while let Some(([op, time, amount], tail)) = rest.split_first_chunk::<3>() {
        let payload_len = if op & 0x10 != 0 {
            tail.len()
        } else {
            usize::from(*amount).min(tail.len())
        };
        let Some((payload, left)) = tail.split_at_checked(payload_len) else {
            break;
        };
        rest = left;
        ms = ms.saturating_add(u32::from(*time));
        if op & 0x80 != 0 {
            doubt += 1;
        }
        let now = stamp(ms, doubt);
        match op & 0xf {
            0 => {
                for r in [&mut a, &mut b] {
                    r.step(Some(now), Input::Tick);
                }
            }
            1 => {
                for r in [&mut a, &mut b] {
                    r.step(Some(now), Input::Writable);
                }
            }
            2 => {
                for r in [&mut a, &mut b] {
                    r.step(Some(now), Input::Cancel(CALL));
                }
            }
            3 => {
                for r in [&mut a, &mut b] {
                    r.step(Some(now), Input::Close(HANDLE));
                }
            }
            4 => {
                for r in [&mut a, &mut b] {
                    r.read(None, payload);
                }
            }
            5 => {
                for r in [&mut a, &mut b] {
                    r.read(Some(now), payload);
                }
            }
            6 => {
                // Hold time constant so omitting the datagram has the same
                // time arbitration. Drain below resets both read budgets.
                let mut identity = a.req;
                if let Some(epoch) = identity.first_mut() {
                    *epoch ^= 0x80;
                }
                let miss = patched_packet(identity, 7);
                a.read(Some(now), &miss);
                b.step(Some(now), Input::Tick);
                a.step(Some(now), Input::Tick);
            }
            7..=9 => {
                let packet = patched_packet(a.req, op & 0xf);
                for r in [&mut a, &mut b] {
                    r.read(Some(now), &packet);
                }
            }
            _ => {
                let packet = data_packet(
                    a.req,
                    u32::from(*amount % 48),
                    *time,
                    (*op >> 4) & 6,
                    payload,
                );
                for r in [&mut a, &mut b] {
                    r.read(Some(now), &packet);
                }
            }
        }
        compare(&mut a, &mut b, now, *op);
    }
    conclude(&mut a, &mut b, stamp(ms, doubt), cap);
}

fn conclude(a: &mut Run, b: &mut Run, now: Stamp, cap: usize) {
    for r in [&mut *a, &mut *b] {
        r.step(Some(now), Input::Cancel(CALL));
        assert_eq!(r.notices.len(), 1);
        if let Some(Notice::Call(_, Outcome::Completed(reply))) = r.notices.first() {
            assert!(reply.bytes.len() <= cap);
        }
    }
    compare(a, b, now, 0);
}

fuzz_target!(|bytes: &[u8]| check(bytes));
