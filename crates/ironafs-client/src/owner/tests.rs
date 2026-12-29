// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Owner state that cannot be reached economically through a wire script.

use std::net::Ipv4Addr;

use ironafs_config::{CellName, Protocol};
use ironafs_rx::{
    EndpointGeneration, NullClass,
    packet::{HEADER_SIZE, Header, PACKET_MAX, SendHeader, encode_reply},
};
use ironafs_test_support::{Flag, SeededClock, SeededRng};
use ironafs_time::{AwakeInstant, BootInstant, ClockKind, WallTime};

use super::*;
use crate::{Call, CallError, Io, Received, time::deadline_after};

pub(super) const LOCAL: Local = (AddrFamily::V4, EndpointGeneration(7));

pub(super) struct Stop;

impl crate::Cutoff for Stop {
    fn stop(&self, reason: crate::SendCutoff) -> ! {
        std::panic::resume_unwind(Box::new(reason))
    }
}

#[derive(Default)]
pub(crate) struct Socket(
    pub(super) Vec<Vec<u8>>,
    pub(super) Option<Received>,
    pub(super) Vec<u8>,
    pub(super) usize,
);

impl Datagram for Socket {
    fn receive(&mut self, bytes: &mut [u8]) -> Io<Received> {
        self.3 += 1;
        bytes[..self.2.len()].copy_from_slice(&self.2);
        self.2.clear();
        self.1.take().map_or(Io::WouldBlock, Io::Accepted)
    }

    fn send(&mut self, _local: Local, _peer: Peer, bytes: &[u8]) -> Io<()> {
        self.0.push(bytes.to_vec());
        Io::Accepted(())
    }
}

#[track_caller]
pub(super) fn reply_to(request: &[u8], body: &[u8]) -> Vec<u8> {
    let header = Header::decode(request.first_chunk::<HEADER_SIZE>().unwrap()).unwrap();
    let mut packet = [0; PACKET_MAX];
    let len = encode_reply(
        SendHeader {
            epoch: header.epoch,
            connection: header.connection,
            call: header.call,
            serial: 9,
            service: header.service,
        },
        body,
        &mut packet,
    )
    .unwrap();
    packet[..len].to_vec()
}

pub(crate) struct Site {
    pub(super) clock: SeededClock,
    random: SeededRng,
    cell: CellName,
}

impl Site {
    pub(crate) fn new() -> Self {
        Self {
            clock: SeededClock::starting_at(
                BootInstant::from_nanos(0),
                AwakeInstant::from_nanos(0),
                WallTime::UNIX_EPOCH,
            ),
            random: SeededRng::new(7),
            cell: CellName::new(b"test.example").unwrap(),
        }
    }

    pub(crate) fn owner(&self) -> Owner<'_, Socket> {
        self.owner_with(Socket::default())
    }

    pub(super) fn owner_with<D: Datagram>(&self, io: D) -> Owner<'_, D> {
        let context = Context {
            cell: &self.cell,
            protocol: Protocol::Afs3,
            configuration: 1,
            credential: (1, 1),
        };
        Owner::new(
            io,
            &self.clock,
            &self.random,
            LOCAL,
            Some(Policy::new(context, None, None, false, false)),
            (&[], b"\0\x01\0\x02"),
            (Duration::from_millis(50), 1024),
        )
        .unwrap()
    }

    pub(super) fn advance(&self, duration: Duration) {
        self.clock.advance(duration).unwrap();
    }

    pub(super) fn read(
        &self,
        connection: ConnId,
        kind: Server,
        duration: Duration,
    ) -> Call<'static> {
        let now = self.clock.sample().unwrap();
        Call {
            connection,
            server: kind,
            bytes: b"read",
            request_cap: 4,
            reply_cap: 4,
            deadline: deadline_after(&self.clock, ClockKind::Boot, &now, duration).unwrap(),
            cancel: Arc::new(Flag::default()),
            planning: None,
        }
    }
}

#[track_caller]
pub(super) fn open(site: &mut Owner<'_, Socket>, kind: Server) -> ConnId {
    site.open(
        kind,
        Peer((Ipv4Addr::LOCALHOST, 7000).into()),
        ServiceId(1),
        &NullClass,
    )
    .unwrap()
}

pub(crate) fn exhaust_suspect_count<D>(owner: &mut Owner<'_, D>) {
    owner.count = u64::MAX;
}

#[test]
fn callback_service_loss_retires_the_open_file_connection() {
    let site = Site::new();
    let mut owner = site.owner();
    let file = open(&mut owner, Server::File);
    let location = open(&mut owner, Server::Location);

    owner.close(Close::ServiceLost);

    assert!(!owner.links.contains_key(&file));
    assert!(owner.links.contains_key(&location));
}

#[test]
fn failed_closing_entry_retires_location_before_finish() {
    let site = Site::new();
    let mut owner = site.owner();
    let vl = open(&mut owner, Server::Location);
    open(&mut owner, Server::File);
    site.clock.set_failing(ClockKind::Boot, true);
    owner.close(Close::ServiceLost);
    assert!(owner.veto);
    assert!(!owner.links.contains_key(&vl));
    assert!(!owner.machine.is_open(vl));
    assert!(matches!(owner.admission, Admission::Closing(None)));
}

#[test]
fn start_drops_retired_machine_handle_from_owner_links() {
    let site = Site::new();
    let mut owner = site.owner();
    let fs = open(&mut owner, Server::File);
    let duration = Duration::from_secs(120);
    // Exercise the downstream half of call-number exhaustion. The Rx
    // cursor test exercises retirement at NUMBER_MAX itself.
    let now = site.clock.sample().unwrap();
    owner.step(Input::Close(fs), Some(now));
    assert!(owner.links.contains_key(&fs));
    owner.begin(site.read(fs, Server::File, duration)).unwrap();
    assert_eq!(
        owner.take().unwrap().unwrap_err(),
        CallError::Rpc(RpcError::NotSent(NotSentCause::Admission))
    );
    assert_eq!(
        owner.begin(site.read(fs, Server::File, duration)),
        Err(RpcError::NotSent(NotSentCause::Closed))
    );
    assert_eq!(owner.io.0, [] as [Vec<u8>; 0]);
}

#[test]
fn owner_reply_limit_applies_even_with_a_larger_budget() {
    let site = Site::new();
    let mut owner = site.owner();
    owner.budget = usize::MAX;
    let fs = open(&mut owner, Server::File);
    let mut read = site.read(fs, Server::File, Duration::from_secs(1));
    read.reply_cap = ironafs_rx::packet::NUMBER_MAX as usize + 1;
    assert_eq!(
        owner.begin(read),
        Err(RpcError::NotSent(NotSentCause::Admission))
    );
    assert!(owner.active.is_none());
}

#[test]
fn open_checks_the_fixed_local_family_and_peer() {
    let site = Site::new();
    let mut owner = site.owner();
    for peer in [
        Peer((Ipv4Addr::LOCALHOST, 0).into()),
        Peer((Ipv4Addr::LOCALHOST.to_ipv6_mapped(), 7000).into()),
    ] {
        assert_eq!(
            owner.open(Server::File, peer, ServiceId(1), &NullClass),
            Err(RpcError::NotSent(NotSentCause::ProtocolViolation))
        );
    }
    owner.local.0 = AddrFamily::V6;
    let v6 = Peer((std::net::Ipv6Addr::LOCALHOST, 7000).into());
    assert_eq!(
        owner.open(Server::File, v6, ServiceId(1), &NullClass),
        Err(RpcError::NotSent(NotSentCause::Admission))
    );
    assert!(owner.admission == Admission::Closed);
}

#[test]
fn wall_time_cannot_supply_a_monotonic_deadline() {
    let site = Site::new();
    let now = site.clock.sample().unwrap();
    assert_eq!(
        deadline_after(&site.clock, ClockKind::Wall, &now, Duration::from_secs(1)),
        Err(ironafs_time::DeadlineError::Clock(
            ironafs_time::ClockError::new(ClockKind::Wall)
        ))
    );
}

#[test]
fn owner_clock_steps_reach_both_roles_at_the_sample() {
    for source in [
        "step",
        "sample only",
        "closing entry",
        "closing finish",
        "retire",
        "dropped read",
    ] {
        let site = Site::new();
        site.advance(Duration::from_millis(10));
        let mut owner = site.owner();
        let fs = open(&mut owner, Server::File);
        let read = site.read(fs, Server::File, Duration::from_secs(120));
        owner.begin(read).unwrap();
        if source == "closing finish" {
            owner.close(Close::ServiceLost);
        }
        site.clock
            .regress(ClockKind::Boot, Duration::from_millis(1))
            .unwrap();
        let at = site.clock.boot().unwrap();
        match source {
            "step" => {
                let now = owner.clock.sample().unwrap();
                owner.step(Input::Tick, Some(now));
            }
            "sample only" => {
                owner.observe().unwrap();
            }
            "closing entry" => owner.enter_closing(),
            "closing finish" => owner.finish_close(),
            "retire" => {
                owner.retire(fs).unwrap();
            }
            "dropped read" => {
                let wire = owner.links[&fs].wire;
                owner.io.1 = Some(Received {
                    len: 20,
                    cut: true,
                    local: wire.local,
                    peer: wire.peer,
                });
                assert_eq!(owner.receive(None), Ok(Io::Accepted(())));
            }
            _ => panic!("unexpected sample site"),
        }
        assert_eq!(
            owner.acceptor.due().0,
            at.checked_add(Duration::from_secs(1)),
            "{source}"
        );
        // The same sample ended the call whose deadline is now in doubt.
        assert!(owner.active.unwrap().outcome.is_some(), "{source}");
    }
}

#[test]
fn a_clean_finish_ends_a_location_call_at_its_deadline() {
    let site = Site::new();
    let mut owner = site.owner();
    let vl = open(&mut owner, Server::Location);
    open(&mut owner, Server::File);
    let read = site.read(vl, Server::Location, Duration::from_millis(100));
    owner.begin(read).unwrap();
    owner.turn();
    site.advance(Duration::from_millis(60));
    owner.close(Close::ServiceLost);
    site.advance(Duration::from_millis(40));
    owner.finish_close();
    assert!(!owner.veto);
    assert!(owner.links.contains_key(&vl));
    assert!(owner.active.unwrap().outcome.is_some());
}

#[test]
fn an_unclean_closing_retires_the_location_connection() {
    for case in ["overdue open", "overdue finish", "failed finish"] {
        let site = Site::new();
        let mut owner = site.owner();
        let vl = open(&mut owner, Server::Location);
        open(&mut owner, Server::File);
        owner.close(Close::ServiceLost);
        assert!(owner.links.contains_key(&vl), "{case}");
        assert!(owner.machine.is_open(vl), "{case}");

        if case == "failed finish" {
            site.clock.set_failing(ClockKind::Boot, true);
        } else {
            site.advance(Duration::from_millis(51));
        }
        if case == "overdue open" {
            assert_eq!(
                owner.open(
                    Server::Location,
                    Peer((Ipv4Addr::LOCALHOST, 7000).into()),
                    ServiceId(1),
                    &NullClass,
                ),
                Err(RpcError::NotSent(NotSentCause::Closed))
            );
        } else {
            owner.finish_close();
        }

        assert!(owner.admission == Admission::Closed, "{case}");
        assert!(owner.veto, "{case}");
        assert!(!owner.links.contains_key(&vl), "{case}");
        assert!(!owner.machine.is_open(vl), "{case}");
    }
}

#[test]
fn admission_period_uses_the_last_value_then_fails_closed() {
    for (period, exhausted) in [(u64::MAX - 1, false), (u64::MAX, true)] {
        let site = Site::new();
        let mut owner = site.owner();
        let vl = open(&mut owner, Server::Location);
        open(&mut owner, Server::File);
        owner.period = period;
        owner.close(Close::ServiceLost);
        assert_eq!(owner.period, u64::MAX);
        assert_eq!(owner.veto, exhausted);
        owner.finish_close();
        assert!(owner.admission == Admission::Closed);
        assert_eq!(owner.machine.is_open(vl), !exhausted);
        assert_eq!(owner.links.contains_key(&vl), !exhausted);
    }
}

#[test]
fn lasting_refusals_stop_an_empty_ticket_drain_before_cancel_or_clock() {
    for case in ["shutdown", "veto", "no policy", "no permit"] {
        let site = Site::new();
        let mut owner = site.owner();
        let deadline = site
            .read(ConnId(1), Server::Location, Duration::from_secs(1))
            .deadline;
        match case {
            "shutdown" => owner.close(Close::Shutdown),
            "veto" => owner.veto = true,
            "no policy" => owner.close(Close::Policy(None)),
            "no permit" => {
                let context = owner.permit().unwrap();
                owner.close(Close::Policy(Some(Policy::new(
                    context, None, None, true, false,
                ))));
            }
            _ => panic!("unknown case"),
        }
        site.advance(Duration::from_secs(1));
        for cancel in [Flag::set(), Flag::default()] {
            assert_eq!(
                owner.drain(&[], &cancel, Some(deadline)),
                Err(PublishError::Refused(NotSentCause::Closed)),
                "{case}"
            );
        }
        let doubt = site.clock.sample().unwrap().doubt;
        site.clock.set_failing(ClockKind::Boot, true);
        assert_eq!(
            owner.drain(&[], &Flag::default(), Some(deadline)),
            Err(PublishError::Refused(NotSentCause::Closed)),
            "{case}"
        );
        site.clock.set_failing(ClockKind::Boot, false);
        assert_eq!(site.clock.sample().unwrap().doubt, doubt, "{case}");
        assert_eq!(owner.io.3, 0, "{case}");
    }
}
