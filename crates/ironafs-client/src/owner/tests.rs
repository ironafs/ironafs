// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Owner state that cannot be reached economically through a wire script.

use std::net::Ipv4Addr;

use ironafs_config::{CellName, Protocol};
use ironafs_rx::{EndpointGeneration, NullClass};
use ironafs_test_support::{Flag, SeededClock, SeededRng};
use ironafs_time::{AwakeInstant, BootInstant, ClockKind, WallTime};

use super::*;
use crate::{Call, CallError, Io, Received, time::deadline_after};

pub(super) const LOCAL: Local = (AddrFamily::V4, EndpointGeneration(7));

#[derive(Default)]
pub(super) struct Socket(pub(super) Vec<Vec<u8>>);

impl Datagram for Socket {
    fn receive(&mut self, _bytes: &mut [u8]) -> Io<Received> {
        Io::WouldBlock
    }

    fn send(&mut self, _local: Local, _peer: Peer, bytes: &[u8]) -> Io<()> {
        self.0.push(bytes.to_vec());
        Io::Accepted(())
    }
}

pub(super) struct Site {
    clock: SeededClock,
    random: SeededRng,
    cell: CellName,
}

impl Site {
    pub(super) fn new() -> Self {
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

    pub(super) fn owner(&self) -> Owner<'_, Socket> {
        let context = Context {
            cell: &self.cell,
            protocol: Protocol::Afs3,
            configuration: 1,
            credential: (1, 1),
        };
        Owner::new(
            Socket::default(),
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
