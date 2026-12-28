// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Bounded script input and packet variations for the shared oracle.

use super::{
    AckResult, AddrFamily, Bracket, Call, CallId, Duration, EndpointGeneration, Input, IpAddr,
    Local, Peer, RequestResult, Run, SendKind, SendResult, Site, SocketAddr, Stamp, stamp, start,
};

const INPUT_CAP: usize = 2048;

fn disposition(mode: u8, now: Stamp) -> RequestResult {
    let mut pre = stamp(now.awake.as_nanos() / 1_000_000);
    let mut post = stamp(now.awake.as_nanos() / 1_000_000 + 1);
    match mode % 16 {
        0 => return RequestResult::Blocked(Some(now.awake)),
        1 => return RequestResult::Refused,
        2 => {
            return RequestResult::Accepted(Bracket {
                pre: Some(pre),
                post: None,
            });
        }
        5 => return RequestResult::Blocked(None),
        6 => {
            return RequestResult::Uncertain(Bracket {
                pre: None,
                post: Some(post),
            });
        }
        7 => pre.doubt.boot = 1,
        8 => post.doubt.boot = 1,
        9 => pre.doubt.awake = 1,
        10 => post.doubt.awake = 1,
        11 => post = stamp(now.awake.as_nanos() / 1_000_000 + 20_000),
        12 => pre = stamp(now.awake.as_nanos() / 1_000_000 + 20_000),
        13 => core::mem::swap(&mut pre, &mut post),
        14 => {
            pre.boot = post
                .boot
                .checked_add(Duration::from_millis(1))
                .unwrap_or(post.boot);
        }
        _ => {}
    }
    let times = Bracket {
        pre: Some(pre),
        post: Some(post),
    };
    if mode % 16 == 3 || mode & 0x10 != 0 {
        RequestResult::Uncertain(times)
    } else {
        RequestResult::Accepted(times)
    }
}

pub(super) fn drain(run: &mut Run, now: Stamp, mode: u8, limit: usize) {
    for _ in 0..limit {
        match run.prepare() {
            Some(SendKind::Request) => run.send(SendResult::Request(disposition(mode, now))),
            Some(SendKind::Ack) => run.send(SendResult::Ack(match mode % 3 {
                0 => AckResult::Refused,
                1 => AckResult::Lost,
                _ => AckResult::Accepted,
            })),
            None => return,
        }
    }
}

pub(super) fn peer_ack(
    site: &Site,
    reason: u8,
    flags: u8,
    first: u32,
    report: Option<u8>,
) -> Vec<u8> {
    let mut body = Vec::from([0; 4]);
    body.extend(first.to_be_bytes());
    body.extend([0; 8]);
    body.extend([reason, u8::from(report.is_some())]);
    body.extend(report);
    body.extend([0; 19]);
    site.packet(2, flags, 0, 73, &body)
}

fn mutation(local: &mut Local, peer: &mut Peer, bytes: &mut Vec<u8>, choice: u8) {
    match choice {
        0 => {
            local.0 = if local.0 == AddrFamily::V4 {
                AddrFamily::V6
            } else {
                AddrFamily::V4
            }
        }
        1 => local.1 = EndpointGeneration(9),
        2 => peer.0.set_ip([198, 51, 100, 1].into()),
        3 => peer.0.set_port(peer.0.port() + 1),
        4 => peer.0.set_port(0),
        5 => peer.0.set_ip(IpAddr::V6(
            std::net::Ipv4Addr::new(192, 0, 2, 1).to_ipv6_mapped(),
        )),
        6 => {
            if let SocketAddr::V6(addr) = &mut peer.0 {
                addr.set_scope_id(9);
            }
        }
        7 => bytes.truncate(28),
        offset => {
            if let Some(byte) = bytes.get_mut(usize::from(offset - 8)) {
                *byte ^= 0x81;
            }
        }
    }
}

fn cap_case(cap: usize, lengths: [u8; 3]) {
    let mut run = Run::new(cap);
    drain(&mut run, stamp(0), 4, 3);
    let Some(site) = run.sites.first() else {
        return;
    };
    let (local, peer) = (site.open.local, site.open.peer);
    let packets = [(1, 0), (3, 4), (2, 0)].map(|(seq, flags)| {
        let len = lengths.get(seq - 1).copied().unwrap_or_default();
        site.packet(
            1,
            flags,
            u32::try_from(seq).unwrap_or_default(),
            73,
            &vec![len; usize::from(len) + 1],
        )
    });
    for packet in packets {
        run.read_packet(Some(stamp(1)), local, peer, &packet);
        drain(&mut run, stamp(1), 4, 3);
    }
}

fn scripted_packet(site: &Site, raw: u8, elapsed: u8, amount: u8, payload: &[u8]) -> Vec<u8> {
    let op = raw & 15;
    let flags = (raw >> 4) & 6;
    let first = site.call.as_ref().map_or(1, Call::first);
    let serial = u32::from(elapsed);
    // Bit 4 is spare on these DATA operations. Keep the original encodings
    // for absolute sequences, window edges and empty final packets.
    let offset = match raw & 0x1f {
        0x1a | 0x1f => Some(0),
        0x1e => Some(1),
        _ => None,
    };
    if let Some(offset) = offset {
        return site.packet(1, 0, first + offset, serial, payload);
    }
    let sequence = match op {
        13 => first.saturating_sub(1),
        14 => first + 31 + u32::from(amount % 2),
        15 => first,
        _ => u32::from(amount % 48),
    };
    let mut packet = match op {
        7 => site.packet(4, 0, 0, serial, &(-7_i32).to_be_bytes()),
        8 | 9 => peer_ack(
            site,
            if op == 9 { 6 } else { 8 },
            flags,
            u32::from(amount % 4),
            payload.first().copied(),
        ),
        _ => site.packet(
            1,
            if op == 15 { 4 } else { flags },
            sequence,
            serial,
            if op == 15 { &[] } else { payload },
        ),
    };
    if op == 13
        && raw & 0x80 != 0
        && let Some(word) = packet.get_mut(8..12)
    {
        word.copy_from_slice(&site.number.saturating_sub(1).to_be_bytes());
    }
    packet
}

pub(super) fn mutated_packet(site: &Site, selector: u8, change: u8) -> (Local, Peer, Vec<u8>) {
    let (mut local, mut peer) = (site.open.local, site.open.peer);
    let mut bytes = match selector % 4 {
        0 => site.packet(1, 6, 1, 73, b"data"),
        1 => site.packet(4, 0, 0, 73, &(-7_i32).to_be_bytes()),
        2 => peer_ack(site, 6, 2, 1, Some(1)),
        _ => site.packet(selector / 4, 0, 1, 73, b"data"),
    };
    mutation(&mut local, &mut peer, &mut bytes, change);
    (local, peer, bytes)
}

/// Runs a bounded script and checks both connections after each action.
pub(in super::super) fn check_input(input: &[u8]) {
    let Some(([mode, cap], mut rest)) = input
        .get(..input.len().min(INPUT_CAP))
        .and_then(<[u8]>::split_first_chunk::<2>)
    else {
        return;
    };
    let cap = usize::from(*cap);
    if let Some(lengths) = rest.first_chunk::<3>() {
        cap_case(cap, *lengths);
    }
    let mut run = Run::new(cap);
    if run.prepare() == Some(SendKind::Request) {
        run.send(SendResult::Request(disposition(*mode, stamp(0))));
    }
    drain(&mut run, stamp(0), 4, 2);
    let mut ms = 1;
    let mut number = 2;
    while let Some(([raw, elapsed, amount], rest_after_header)) = rest.split_first_chunk::<3>() {
        let op = raw & 15;
        let len = if op == 5 && raw & 0x10 != 0 {
            rest_after_header.len()
        } else {
            usize::from(*amount).min(rest_after_header.len())
        };
        let Some((payload, tail)) = rest_after_header.split_at_checked(len) else {
            break;
        };
        rest = tail;
        ms += u64::from(*elapsed);
        if raw & 0x10 != 0 && !matches!(op, 5 | 10..=15) {
            ms += 1000;
        }
        let now = stamp(ms);
        let Some(site) = run.sites.get(usize::from(raw & 0x20 != 0)) else {
            break;
        };
        let (local, peer) = (site.open.local, site.open.peer);
        let mut time = Some(now);
        match op {
            0 if raw & 0x80 != 0 => run.step(time, Input::ClockFault),
            0 => run.step(time, Input::Tick),
            1 => run.step(time, Input::Writable),
            2 => {
                let id = site.call.as_ref().map_or(CallId(0), |call| call.id);
                run.step(time, Input::Cancel(id));
            }
            3 => run.step(time, Input::Close(site.open.handle)),
            4 => run.read_packet(None, local, peer, payload),
            5 => run.read_packet(time, local, peer, payload),
            6..=10 | 13..=15 => {
                let (local, peer, packet) = if op == 6 {
                    mutated_packet(site, *elapsed, *amount)
                } else {
                    (
                        local,
                        peer,
                        scripted_packet(site, *raw, *elapsed, *amount, payload),
                    )
                };
                if raw & 0x80 != 0 && op != 13 {
                    let mut doubtful = now;
                    doubtful.doubt.boot = 1;
                    time = Some(doubtful);
                }
                run.read_packet(time, local, peer, &packet);
            }
            11 => {
                number += 1;
                if let Some(start) = start(site, number, cap, now) {
                    run.step(time, Input::Start(start));
                }
            }
            _ => {
                let wanted = if raw & 0x80 == 0 { 2 } else { 65 };
                let packet = site.packet(1, 2, site.call.as_ref().map_or(1, Call::first), 73, b"f");
                for _ in 0..wanted {
                    run.read_packet(time, local, peer, &packet);
                }
            }
        }
        // Partial drains leave some ACKs and do not reset the read batch.
        let limit = if raw & 0x40 != 0 {
            1
        } else if op == 12 {
            0
        } else {
            67
        };
        drain(&mut run, now, *amount, limit);
    }
    for id in run.sites.each_ref().map(|site| site.open.handle) {
        run.step(Some(stamp(ms)), Input::Close(id));
    }
    drain(&mut run, stamp(ms), 4, 1);
}
