// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Synthetic first-read exchanges and an independent script oracle.

use std::collections::{BTreeMap, VecDeque};
use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4};

use ironafs_rx::acceptor::{Acceptor, Procedure, Request, Sponsor};
use ironafs_rx::machine::{CallId, Local};
use ironafs_rx::packet::Frame;
use ironafs_rx::{AddrFamily, ConnId, EndpointGeneration, Peer, ServiceId};
use ironafs_time::Stamp;

pub(super) use super::support::stamp as clock;

pub(super) const IDENTITY: [u8; 440] = [0xa6; 440];
pub(super) const QUESTION: [u8; 4] = [0, 0, 0, 17];
const LARGE: [u8; 4] = [0, 0, 0, 19];
const PROCEDURES: [Procedure<'static>; 2] = [
    Procedure {
        request: Request::Exact(&QUESTION),
        reply: &[],
        identity: false,
    },
    Procedure {
        request: Request::Word {
            word: 19,
            length: 4,
        },
        reply: &IDENTITY,
        identity: true,
    },
];

#[derive(Clone, Copy, Debug)]
pub(super) struct Site {
    pub local: Local,
    pub peer: Peer,
    pub connection: ConnId,
    pub call: CallId,
}

impl Site {
    pub(super) fn new(address: u16, port: u16) -> Self {
        let [high, low] = address.to_be_bytes();
        let id = (u64::from(address) << 16) | u64::from(port);
        Self {
            local: (AddrFamily::V4, EndpointGeneration(1)),
            peer: Peer(SocketAddr::V4(SocketAddrV4::new(
                Ipv4Addr::new(192, 0, high, low),
                port,
            ))),
            connection: ConnId(id),
            call: CallId(id),
        }
    }

    pub(super) fn sponsor(self, accepted: Stamp) -> Sponsor {
        Sponsor {
            local: self.local,
            peer: self.peer,
            connection: self.connection,
            call: self.call,
            accepted: Some(accepted.awake),
        }
    }
}

#[cfg_attr(
    not(test),
    expect(
        clippy::unwrap_used,
        reason = "rule 15: assert the fixed synthetic service is valid in the fuzz harness"
    )
)]
pub(super) fn machine() -> Acceptor<'static> {
    Acceptor::new(ServiceId(1), &PROCEDURES).unwrap()
}

pub(super) fn wire(
    connection: u32,
    call: u32,
    kind: u8,
    flags: u8,
    seq: u32,
    serial: u32,
    body: &[u8],
) -> Vec<u8> {
    super::support::datagram(
        [0x8000_0007, connection, call, seq, serial],
        kind,
        flags,
        ServiceId(1),
        body,
    )
}

pub(super) fn question(connection: u32, call: u32, identity: bool) -> Vec<u8> {
    wire(
        connection,
        call,
        1,
        5,
        1,
        9,
        if identity { &LARGE } else { &QUESTION },
    )
}

pub(super) fn ack(connection: u32, call: u32, reason: u8, count: u8) -> Vec<u8> {
    let mut body = vec![0x17; 4];
    body.extend(2_u32.to_be_bytes());
    body.extend([0x17; 8]);
    body.extend([reason, count]);
    body.resize(37 + usize::from(count), 0x17);
    wire(connection, call, 2, 0x21, 0, 0, &body)
}

#[track_caller]
pub(super) fn read(rx: &mut Acceptor<'_>, site: Site, now: Stamp, bytes: &[u8]) {
    let frame = Frame::decode_routed(bytes, site.peer);
    assert!(frame.is_ok(), "{frame:?}");
    if let Ok(frame) = frame {
        assert_eq!(
            rx.read(site.local, frame, now, &[site.sponsor(clock(0))]),
            Ok(())
        );
    }
}

#[cfg(test)]
#[track_caller]
pub(super) fn send(rx: &mut Acceptor<'_>, now: Stamp, accepted: bool) -> Vec<u8> {
    let ready = rx.ready().unwrap();
    let mut out = [0; 468];
    let len = rx
        .prepare(ready.id, now, Some(ready.sponsor), &mut out)
        .unwrap();
    assert!(rx.sent(ready.id, accepted));
    out[..len].to_vec()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Offer {
    site: u16,
    tuple: (u32, u32),
    large: bool,
    deadline: u64,
}

#[derive(Default)]
struct Ledger {
    queue: VecDeque<Offer>,
    awaiting_ack: BTreeMap<u16, Offer>,
    marks: BTreeMap<u16, (u32, u32, u32)>,
    attempts: Vec<(u64, Offer)>,
    now: u64,
    resume: u64,
    lost_clock: bool,
    aborts: u64,
    refused: u64,
}

impl Ledger {
    fn elapsed(&mut self, delta: u64) {
        self.now += delta;
        if self.lost_clock {
            self.resume = self.now + 1000;
            self.lost_clock = false;
        }
        self.queue.retain(|offer| self.now < offer.deadline);
        self.awaiting_ack
            .retain(|_, offer| self.now < offer.deadline);
        if self.now >= self.resume {
            self.attempts.retain(|(time, _)| self.now - time < 1000);
        }
    }

    fn doubt(&mut self, lost_clock: bool) {
        self.lost_clock = lost_clock;
        self.resume = self.now + 1000;
        self.queue.clear();
        self.awaiting_ack.clear();
    }

    fn permits(&self, offer: Offer) -> bool {
        let address = offer.site / 4;
        let same_address = self
            .attempts
            .iter()
            .filter(|(_, old)| old.site / 4 == address);
        self.now >= self.resume
            && self.attempts.len() < 32
            && same_address.clone().count() < 4
            && (!offer.large || !same_address.clone().any(|(_, old)| old.large))
            && same_address
                .map(|(_, old)| if old.large { 468 } else { 28 })
                .sum::<usize>()
                + if offer.large { 468 } else { 28 }
                <= 552
    }

    fn offer(&mut self, offer: Offer) {
        let (wire, number) = offer.tuple;
        let stale = self
            .marks
            .get(&offer.site)
            .is_some_and(|&(saved, high, _)| saved == wire && number <= high);
        if !stale
            && self.permits(offer)
            && self.queue.iter().all(|queued| queued.site != offer.site)
        {
            self.awaiting_ack.remove(&offer.site);
            self.queue.push_back(offer);
        }
    }

    fn handoff(&mut self, accepted: bool) -> Option<u32> {
        let offer = self.queue.pop_front()?;
        if !self.permits(offer) {
            return None;
        }
        let (wire, number) = offer.tuple;
        let serial = self
            .marks
            .get(&offer.site)
            .filter(|&&(saved, ..)| saved == wire)
            .map_or(1, |&(_, _, serial)| serial + 1);
        self.marks.insert(offer.site, (wire, number, serial));
        self.attempts.push((self.now, offer));
        if accepted {
            self.awaiting_ack.insert(offer.site, offer);
        }
        Some(serial)
    }

    fn ack(&mut self, offer: Offer) {
        if self
            .awaiting_ack
            .get(&offer.site)
            .is_some_and(|sent| sent.tuple == offer.tuple)
        {
            self.awaiting_ack.remove(&offer.site);
        }
    }

    fn abort(&mut self, offer: Offer) {
        let matches =
            |candidate: &Offer| candidate.site == offer.site && candidate.tuple == offer.tuple;
        if self.queue.iter().any(matches) || self.awaiting_ack.get(&offer.site).is_some_and(matches)
        {
            self.aborts += 1;
            self.queue.retain(|candidate| !matches(candidate));
            self.ack(offer);
        }
    }

    fn clear(&mut self, site: Option<u16>) {
        self.queue
            .retain(|offer| site.is_some_and(|site| site != offer.site));
        self.awaiting_ack
            .retain(|key, _| site.is_some_and(|site| site != *key));
        self.marks
            .retain(|key, _| site.is_some_and(|site| site != *key));
    }

    fn expiry(&self) -> Option<u64> {
        self.queue
            .iter()
            .chain(self.awaiting_ack.values())
            .map(|offer| offer.deadline)
            .min()
    }
}

fn endpoint(key: u16) -> Site {
    Site::new(key / 4 + 1, key % 4 + 1)
}

fn arbitrate(rx: &mut Acceptor<'_>, ledger: &mut Ledger, now: Stamp, mode: u8) {
    let expected = ledger.queue.front().copied();
    let ready = rx.ready();
    assert_eq!(ready.is_some(), expected.is_some());
    let Some((ready, offer)) = ready.zip(expected) else {
        return;
    };
    assert_eq!(ready.sponsor.connection, endpoint(offer.site).connection);
    let mut out = [0x5a; 468];
    let sponsor = (mode != 2).then_some(ready.sponsor);
    let accepted = mode == 0;
    let serial = if sponsor.is_none() {
        ledger.queue.pop_front();
        ledger.refused += 1;
        None
    } else {
        ledger.handoff(accepted)
    };
    let length = rx.prepare(ready.id, now, sponsor, &mut out);
    if let Some(serial) = serial {
        let (connection, number) = offer.tuple;
        let body = if offer.large { &IDENTITY[..] } else { &[][..] };
        let bytes = wire(connection, number, 1, 4, 1, serial, body);
        assert_eq!(length, Some(bytes.len()));
        assert_eq!(out.get(..bytes.len()), Some(bytes.as_slice()));
        assert!(rx.sent(ready.id, accepted));
    } else {
        assert_eq!(length, None);
        assert_eq!(out, [0x5a; 468]);
    }
}

/// Checks the slot, quota and watermark oracle after each bounded script step.
pub(super) fn check_input(input: &[u8]) {
    let mut rx = machine();
    let mut model = Ledger::default();
    let mut doubt = 0;
    let bounded = input.get(..2048).unwrap_or(input);
    for step @ [event, endpoint_key, call, delta] in bounded.as_chunks::<4>().0 {
        let kind = event % 16;
        model.elapsed(match delta % 8 {
            0..=4 => 0,
            5 => 999,
            6 => 1000,
            _ => 60_000,
        });
        let mut now = clock(model.now);
        now.doubt.boot = doubt;
        assert_eq!(rx.tick(Some(now)), Ok(()));
        let key = u16::from(endpoint_key & 0x1f);
        let site = endpoint(key);
        let wire_id = u32::from((call >> 6) & 1) * 4;
        let number = u32::from(call & 0x3f) + 1;
        let offer = Offer {
            site: key,
            tuple: (wire_id, number),
            large: call & 0x80 != 0,
            deadline: model.now + 60_000,
        };
        match kind {
            0..=3 => {
                model.offer(offer);
                read(&mut rx, site, now, &question(wire_id, number, offer.large));
            }
            4..=6 => arbitrate(&mut rx, &mut model, now, kind - 4),
            7 => {
                if let Some(ready) = rx.ready() {
                    assert_eq!(rx.refuse(ready.id), Ok(()));
                    assert!(model.queue.pop_front().is_some());
                    model.refused += 1;
                }
            }
            8 => {
                model.ack(offer);
                read(&mut rx, site, now, &ack(wire_id, number, 8, 0));
            }
            9 => {
                model.abort(offer);
                read(
                    &mut rx,
                    site,
                    now,
                    &wire(wire_id, number, 4, 1, 0, 0, &[0x27; 4]),
                );
            }
            10 => {
                model.clear(Some(key));
                assert_eq!(rx.sponsor_ended(site.connection, site.call, false), Ok(()));
            }
            11 => {
                model.clear(None);
                assert_eq!(rx.purge(None), Ok(()));
            }
            12 => {
                model.doubt(true);
                assert_eq!(rx.tick(None), Ok(()));
            }
            13 => {
                doubt += 1;
                now.doubt.boot = doubt;
                model.doubt(false);
                assert_eq!(rx.tick(Some(now)), Ok(()));
            }
            _ => {
                let bytes = if kind == 14 { input } else { step };
                if let Ok(frame) = Frame::decode_routed(bytes, site.peer) {
                    assert_eq!(
                        rx.read((site.local.0, EndpointGeneration(7)), frame, now, &[]),
                        Ok(())
                    );
                }
            }
        }
        assert_eq!(
            rx.ready().map(|ready| ready.sponsor.connection),
            model
                .queue
                .front()
                .map(|offer| endpoint(offer.site).connection),
        );
        assert_eq!(rx.due().1.map(|t| t.as_nanos() / 1_000_000), model.expiry());
        assert_eq!(rx.matched_aborts(), model.aborts);
        assert_eq!(rx.acceptor_reply_refused(), model.refused);
    }
}

#[cfg(test)]
#[test]
fn fixed_scripts_agree_with_slot_and_rate_oracle() {
    for seed in 1..=32_u64 {
        let mut state = seed;
        let mut script = [0; 2048];
        for byte in &mut script {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1);
            *byte = state.to_be_bytes()[0];
        }
        check_input(&script);
    }
}
