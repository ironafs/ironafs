// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Owner state that cannot be reached economically through a wire script.

use std::{
    net::Ipv4Addr,
    sync::atomic::{AtomicUsize, Ordering},
};

use ironafs_config::{CellName, Protocol};
use ironafs_proto::{FileId, Uniquifier, Vnode, VolumeId};
use ironafs_rx::{
    EndpointGeneration, NullClass,
    packet::{HEADER_SIZE, Header, OutgoingAck, PACKET_MAX, SendHeader, encode_ack, encode_reply},
};
use ironafs_test_support::{Flag, SeededClock, SeededRng};
use ironafs_time::{AwakeInstant, BootInstant, ClockKind, WallTime};

use super::{listing::prepared::script, *};
use crate::{Call, CallError, Io, Received, time::deadline_after};

impl<D> Owner<'_, D> {
    pub(crate) fn test_defer_file_retirement(&mut self, connection: Option<ConnId>) -> ConnId {
        let connection = connection.unwrap_or_else(|| self.file_connection.unwrap().0);
        self.deferred_file_retirement = Some(connection);
        connection
    }

    pub(crate) fn test_has_deferred_retirement(&self) -> bool {
        self.deferred_file_retirement.is_some()
    }

    pub(crate) fn test_link_is_open(&self, connection: ConnId) -> bool {
        self.machine.is_open(connection)
    }
}

pub(super) const LOCAL: Local = (AddrFamily::V4, EndpointGeneration(7));

pub(super) const FID: FileId = FileId {
    volume: VolumeId(19),
    vnode: Vnode(4),
    uniquifier: Uniquifier(12),
};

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
fn response_header(request: &[u8], serial: u32) -> SendHeader {
    let header = Header::decode(request.first_chunk::<HEADER_SIZE>().unwrap()).unwrap();
    SendHeader {
        epoch: header.epoch,
        connection: header.connection,
        call: header.call,
        serial,
        service: header.service,
    }
}

#[track_caller]
pub(super) fn reply_to(request: &[u8], body: &[u8]) -> Vec<u8> {
    let mut packet = [0; PACKET_MAX];
    let len = encode_reply(response_header(request, 9), body, &mut packet).unwrap();
    packet[..len].to_vec()
}

#[track_caller]
pub(super) fn delay_ack_to(request: &[u8], first_packet: u32) -> Vec<u8> {
    let mut packet = [0; PACKET_MAX];
    let len = encode_ack(
        response_header(request, 1),
        OutgoingAck::Delay { first_packet },
        &mut packet,
    )
    .unwrap();
    packet[21] &= !1;
    packet[..len].to_vec()
}

/// Lets one stop probe pass after arming, then reports a sticky stop.
#[derive(Default)]
pub(crate) struct StopOnRepeat(AtomicUsize, Flag);

impl StopOnRepeat {
    pub(crate) fn arm(&self) {
        self.arm_after(1);
    }

    pub(in crate::owner) fn arm_after(&self, clear_probes: usize) {
        self.1.fire();
        self.0.store(clear_probes + 1, Ordering::Relaxed);
    }
}

impl ironafs_time::Watch for StopOnRepeat {
    fn is_set(&self) -> bool {
        match self.0.load(Ordering::Relaxed) {
            0 => false,
            1 => self.1.is_set(),
            remaining => {
                self.0.store(remaining - 1, Ordering::Relaxed);
                false
            }
        }
    }

    fn register(
        &self,
        waker: std::sync::Arc<dyn ironafs_time::Waker>,
    ) -> Result<ironafs_time::Registration, ironafs_time::WatchFull> {
        self.1.register(waker)
    }

    fn deregister(&self, registration: ironafs_time::Registration) {
        self.1.deregister(registration);
    }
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
            configuration: 1_u128.to_be_bytes(),
            credential: (1, 1),
        };
        Owner::new(
            io,
            &self.clock,
            &self.random,
            LOCAL,
            Some(Policy::new(context, None, None, false, false)),
            &[],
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
fn first_fileserver_data_handoff_has_callback_registration() {
    struct FirstHandoff;

    let (time, draw, cell, socket) = (
        script::Time::new(),
        script::Draw::new(),
        script::cell(),
        script::Script::default(),
    );
    let mut owner = script::owner(&time, &draw, &cell, socket.clone());
    let file = script::open(&mut owner, Server::File);
    owner
        .begin(script::call(file, time.deadline(), None))
        .unwrap();

    // Freeze the owner inside the socket call. Returning would let the
    // owner register the service before its next receive.
    socket.after_next_send(|| std::panic::resume_unwind(Box::new(FirstHandoff)));
    let boundary = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| owner.turn()));
    assert!(boundary.unwrap_err().is::<FirstHandoff>());
    assert_eq!(socket.writes(), [script::request(1, 1)]);
    assert_eq!(socket.destinations(), [script::peer()]);
    assert!(
        owner.admission == Admission::Open,
        "callback service must be registered at the first DATA hand-off"
    );
    let link = owner.links.get(&file).expect("fileserver link at hand-off");
    assert_eq!(link.kind, Server::File);
    assert_eq!((link.wire.local, link.wire.peer), (LOCAL, script::peer()));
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
                let wire = owner.links.get(&fs).copied().unwrap().wire;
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

#[test]
fn f96a_exhaustion_during_stop_beats_ordinary_shutdown_without_wrapping() {
    for (count, period, cause) in [
        (u64::MAX, 0, OwnerStop::CountExhausted),
        (u64::MAX - 1, 0, OwnerStop::CountExhausted),
        (0, u64::MAX, OwnerStop::PeriodExhausted),
        (u64::MAX - 1, u64::MAX, OwnerStop::CountExhausted),
    ] {
        let site = Site::new();
        let mut owner = site
            .owner()
            .with_idle_service(Arc::new(Flag::default()))
            .unwrap();
        open(&mut owner, Server::File);
        owner.count = count;
        owner.period = period;
        owner.close(Close::Shutdown);
        owner.finish_close();
        assert_eq!(owner.stopped(), Some(cause));
        assert!(owner.veto);
        assert!(!owner.closing_clean());
        assert!(owner.links.is_empty());
        assert!(owner.admission == Admission::Closed);
        assert_eq!(owner.count, count.saturating_add(2));
        assert_eq!(owner.period, period.saturating_add(1));
    }
}

#[test]
fn change_helper_sample_applies_episodes_even_before_another_owner_sample() {
    use super::listing::prepared::script;
    let (time, draw, cell) = (script::Time::new(), script::Draw::new(), script::cell());
    let mut owner = script::owner(&time, &draw, &cell, script::Script::default())
        .with_idle_service(Arc::new(Flag::default()))
        .unwrap();
    let mut now = time.sample().unwrap();
    now.episodes = 8;
    time.scripted([
        script::Sample::Advance(Duration::ZERO),
        script::Sample::Exact(now),
    ]);
    owner
        .mount_ingress(
            ironafs_vfs::RequestId(1),
            Arc::new(Flag::default()),
            Duration::from_secs(20),
        )
        .unwrap();
    assert_eq!(owner.count, 1);
    time.samples([Some(Duration::ZERO), None]);
    assert!(matches!(
        owner.mount_ingress(
            ironafs_vfs::RequestId(2),
            Arc::new(Flag::default()),
            Duration::from_secs(20)
        ),
        Err(NotSentCause::ClockFailed)
    ));
    assert_eq!(owner.stopped(), Some(OwnerStop::ClockFailed));
}

#[test]
fn f96a_missing_boot_awake_or_wall_faults_both_roles_in_place() {
    for kind in [ClockKind::Boot, ClockKind::Awake, ClockKind::Wall] {
        let site = Site::new();
        let mut owner = site
            .owner()
            .with_idle_service(Arc::new(Flag::default()))
            .unwrap();
        let fs = open(&mut owner, Server::File);
        owner
            .begin(site.read(fs, Server::File, Duration::from_secs(4)))
            .unwrap();
        owner.turn();
        // Probe failure with the original stamp, so a newly observed
        // doubt cannot independently put the acceptor into its wait.
        let before = site.clock.sample().unwrap();
        site.clock.set_failing(kind, true);
        assert!(matches!(owner.sample(), Err(NotSentCause::ClockFailed)));
        assert!(owner.active.as_ref().unwrap().outcome.is_some());
        assert_eq!(owner.machine.due(), (None, None));
        assert_eq!(owner.stopped(), Some(OwnerStop::ClockFailed));
        assert!(owner.veto);
        site.clock.set_failing(kind, false);
        owner.acceptor.tick(Some(before)).unwrap();
        assert_eq!(
            owner.acceptor.due().0,
            before.boot.checked_add(Duration::from_secs(1))
        );
        owner.turn();
        assert_eq!(owner.io.0.len(), 1);
    }
}

#[track_caller]
fn queued_ack_and_callback<'a>(
    time: &'a script::Time,
    draw: &'a script::Draw,
    cell: &'a CellName,
    socket: &script::Script,
    stop: Arc<Flag>,
    stale: bool,
) -> Owner<'a, script::Script> {
    let mut owner = script::owner(time, draw, cell, socket.clone())
        .with_idle_service(stop)
        .unwrap();
    let fs = script::open(&mut owner, Server::File);
    owner
        .begin(script::call(fs, time.deadline(), None))
        .unwrap();
    owner.turn();
    assert_eq!(owner.receive(None), Ok(Io::WouldBlock));
    if stale {
        time.advance(Duration::from_millis(1_100));
    }
    for bytes in [script::feedback(10).0, script::callback(1)] {
        socket.read(bytes);
        assert_eq!(owner.receive(None), Ok(Io::Accepted(())));
    }
    assert_eq!(
        owner.idle.as_ref().unwrap().fresh(time.sample().unwrap()),
        !stale
    );
    assert!(
        owner.acceptor.ready().is_some(),
        "callback was not queued before shutdown"
    );
    owner
}

#[track_caller]
fn assert_shutdown_purged(
    owner: &mut Owner<'_, script::Script>,
    socket: &script::Script,
    expected_count: u64,
    expected_writes: &[Vec<u8>],
) {
    owner.close(Close::Shutdown);
    owner.finish_close();
    assert!(
        owner.acceptor.ready().is_none(),
        "callback survived shutdown purge"
    );
    assert!(
        owner
            .machine
            .next_send(&mut [0; ironafs_rx::packet::PACKET_MAX], &mut |_| ())
            .is_none()
    );
    assert!(owner.closing_clean());
    assert!(owner.links.is_empty());
    assert_eq!(owner.count, expected_count);
    assert_eq!(socket.writes(), expected_writes);
}

#[test]
fn f97a_latched_signal_blocks_queued_ack_and_callback_until_purge() {
    for signal in [false, true] {
        let (time, draw, cell, socket) = (
            script::Time::new(),
            script::Draw::new(),
            script::cell(),
            script::Script::default(),
        );
        let stop = Arc::new(Flag::default());
        let mut owner = queued_ack_and_callback(&time, &draw, &cell, &socket, stop.clone(), false);
        if signal {
            stop.fire();
            assert_eq!(owner.stopped(), Some(OwnerStop::Signal));
        }
        owner.turn();
        let expected = if signal {
            vec![script::request(1, 1)]
        } else {
            vec![
                script::request(1, 1),
                script::feedback(10).1,
                script::answer(1),
            ]
        };
        assert_eq!(
            socket.writes(),
            expected,
            "queued sends on post-signal/control turn: signal={signal}"
        );
        if signal {
            owner.close(Close::ServiceLost);
            assert_eq!(owner.stopped(), Some(OwnerStop::Signal));
            owner.turn();
        }
        assert_shutdown_purged(&mut owner, &socket, 2, &expected);
    }
}

#[test]
fn f97h_stale_evidence_direct_shutdown_purges_queued_ack_and_callback() {
    for signal in [false, true] {
        let (time, draw, cell, socket) = (
            script::Time::new(),
            script::Draw::new(),
            script::cell(),
            script::Script::default(),
        );
        let stop = Arc::new(Flag::default());
        let mut owner = queued_ack_and_callback(&time, &draw, &cell, &socket, stop.clone(), true);
        if signal {
            stop.fire();
            owner.close(Close::ServiceLost);
            assert_eq!(owner.stopped(), Some(OwnerStop::Signal));
        }
        assert_shutdown_purged(&mut owner, &socket, 3, &[script::request(1, 1)]);
    }
}

#[test]
fn f96a_failed_deferred_record_sample_is_terminal() {
    let site = Site::new();
    let mut owner = site
        .owner()
        .with_idle_service(Arc::new(Flag::default()))
        .unwrap();
    let fs = open(&mut owner, Server::File);
    site.clock.set_failing(ClockKind::Boot, true);
    owner.defer_kind_failure(
        owner.links.get(&fs).copied().unwrap(),
        kinds::KindFailure::Silence,
        None,
    );
    assert_eq!(owner.stopped(), Some(OwnerStop::ClockFailed));
}

#[test]
fn idle_retirement_reports_failed_sample_or_prior_terminal_stop() {
    for already_stopped in [false, true] {
        let site = Site::new();
        let mut owner = site
            .owner()
            .with_idle_service(Arc::new(Flag::default()))
            .unwrap();
        let fs = open(&mut owner, Server::File);
        if already_stopped {
            owner.request_stop(OwnerStop::Rebind);
        }
        site.clock.set_failing(ClockKind::Boot, true);
        assert_eq!(
            owner.retire(fs),
            Err(if already_stopped {
                NotSentCause::Closed
            } else {
                NotSentCause::ClockFailed
            })
        );
        assert!(!owner.machine.is_open(fs));
        assert_eq!(
            owner.stopped(),
            Some(if already_stopped {
                OwnerStop::Rebind
            } else {
                OwnerStop::ClockFailed
            })
        );
    }
}

#[test]
fn terminal_stop_replaces_shutdown_even_after_purge() {
    for cause in [OwnerStop::Rebind, OwnerStop::ClockFailed] {
        let site = Site::new();
        let mut owner = site
            .owner()
            .with_idle_service(Arc::new(Flag::default()))
            .unwrap();
        open(&mut owner, Server::File);
        owner.close(Close::Shutdown);
        owner.finish_close();
        assert!(owner.closing_clean());
        owner.request_stop(OwnerStop::WaitFailure);
        assert_eq!(owner.stopped(), Some(OwnerStop::Shutdown));
        assert_eq!(owner.count, 2);
        owner.request_stop(cause);
        assert_eq!(owner.stopped(), Some(cause));
        assert!(!owner.closing_clean());
        assert_eq!(owner.count, 2 + u64::from(cause == OwnerStop::ClockFailed));
    }
}

#[test]
fn idle_setup_refuses_failed_clock_reselection_and_used_owner() {
    for (case, expected) in [
        ("failed", NotSentCause::ClockFailed),
        ("twice", NotSentCause::Admission),
        ("open", NotSentCause::Closed),
        ("retired", NotSentCause::Closed),
        ("invalid", NotSentCause::Admission),
        ("shutdown", NotSentCause::Closed),
    ] {
        let site = Site::new();
        let mut owner = site.owner();
        let watch = Arc::new(Flag::default());
        match case {
            "failed" => site.clock.set_failing(ClockKind::Boot, true),
            "twice" => owner = owner.with_idle_service(watch.clone()).unwrap(),
            "open" => {
                open(&mut owner, Server::File);
            }
            "retired" => {
                let fs = open(&mut owner, Server::File);
                owner.close(Close::Connection(fs));
            }
            "invalid" => {
                use ironafs_rx::acceptor::Request;
                const INVALID: &[Procedure<'_>] = &[Procedure {
                    request: Request::Exact(b""),
                    reply: b"",
                    identity: false,
                }];
                owner.acceptor =
                    Callbacks::Sponsored(Acceptor::new(ServiceId(1), &[]).unwrap(), INVALID);
            }
            _ => owner.close(Close::Shutdown),
        }
        assert_eq!(
            owner.with_idle_service(watch).unwrap_err(),
            expected,
            "{case}"
        );
    }
}

#[test]
fn a_clock_failure_during_closing_prevents_clean_shutdown() {
    let site = Site::new();
    let mut owner = site
        .owner()
        .with_idle_service(Arc::new(Flag::default()))
        .unwrap();
    open(&mut owner, Server::File);
    owner.close(Close::Shutdown);
    site.clock.set_failing(ClockKind::Boot, true);
    owner.finish_close();
    assert_eq!(owner.stopped(), Some(OwnerStop::ClockFailed));
    assert!(!owner.closing_clean());
    assert_eq!(owner.count, 3);
}

#[test]
fn idle_selection_refuses_a_sampled_pre_open_owner() {
    use crate::PublishError;

    for failed in [false, true] {
        let site = Site::new();
        site.advance(Duration::from_secs(10));
        let mut owner = site.owner();
        let now = site.clock.sample().unwrap();
        let deadline =
            deadline_after(&site.clock, ClockKind::Boot, &now, Duration::from_secs(4)).unwrap();
        site.clock.set_failing(ClockKind::Boot, failed);
        assert_eq!(
            owner.claim_deadline(deadline),
            if failed {
                Err(PublishError::Refused(NotSentCause::ClockFailed))
            } else {
                Ok(())
            }
        );
        site.clock.set_failing(ClockKind::Boot, false);
        site.clock
            .regress(ClockKind::Boot, Duration::from_secs(1))
            .unwrap();

        assert_eq!(
            owner
                .with_idle_service(Arc::new(Flag::default()))
                .unwrap_err(),
            NotSentCause::Closed,
            "{failed}"
        );
    }
}

#[test]
fn idle_selection_refuses_an_owner_that_only_sampled_time() {
    for failed in [false, true] {
        let site = Site::new();
        let mut owner = site.owner();
        site.clock.set_failing(ClockKind::Boot, failed);
        assert_eq!(owner.sample().is_err(), failed);
        site.clock.set_failing(ClockKind::Boot, false);

        assert_eq!(
            owner
                .with_idle_service(Arc::new(Flag::default()))
                .unwrap_err(),
            NotSentCause::Closed
        );
    }
}

#[test]
fn funded_owner_keeps_charges_when_moved() {
    let account = Account::new(ironafs_budget::PROCESS_BYTES);
    let site = Site::new();
    let mut owner = site.owner().with_safety(&account).unwrap();
    let before = account.reserved();
    let moved = core::mem::replace(&mut owner, site.owner());
    drop(owner);
    assert!(before > 0);
    assert_eq!(account.reserved(), before);
    drop(moved);
    assert_eq!(account.reserved(), 0);
}

#[test]
fn safety_funding_refuses_used_closed_and_stopped_owners() {
    let account = Account::new(ironafs_budget::PROCESS_BYTES);
    let site = Site::new();
    let watch = Arc::new(Flag::default());
    let idle = site.owner().with_idle_service(watch.clone()).unwrap();
    assert!(idle.with_safety(&account).is_ok());

    for (state, close) in [
        ("sampled", None),
        ("closed", Some(Close::Shutdown)),
        ("lost", Some(Close::ServiceLost)),
    ] {
        let mut owner = site.owner();
        if let Some(close) = close {
            owner.close(close);
        } else {
            owner.sample().unwrap();
        }
        assert_eq!(
            owner.with_safety(&account).unwrap_err(),
            ironafs_budget::ReserveError::Busy,
            "{state}"
        );
        assert_eq!(account.reserved(), 0);
    }
    let stopped = site.owner().with_idle_service(watch.clone()).unwrap();
    watch.fire();
    assert_eq!(
        stopped.with_safety(&account).unwrap_err(),
        ironafs_budget::ReserveError::Busy
    );
    assert_eq!(account.reserved(), 0);
}

#[test]
fn funded_owner_refuses_to_replace_its_callback_storage() {
    let account = Account::new(ironafs_budget::PROCESS_BYTES);
    let site = Site::new();
    let owner = site.owner().with_safety(&account).unwrap();
    assert_eq!(
        owner
            .with_idle_service(Arc::new(Flag::default()))
            .unwrap_err(),
        NotSentCause::Admission
    );
    assert_eq!(account.reserved(), 0);
}

#[test]
fn network_generation_advances_without_changing_non_idle_suspicion() {
    let site = Site::new();
    let mut owner = site.owner();
    for network in 1..=2 {
        owner.network_changed();
        assert_eq!(owner.network, network);
        assert_eq!(owner.suspect_count(), 0);
    }
}

#[test]
fn network_generation_exhaustion_vetoes_both_service_modes() {
    let site = Site::new();
    for idle in [false, true] {
        let mut owner = site.owner();
        if idle {
            owner = owner.with_idle_service(Arc::new(Flag::default())).unwrap();
        }
        let file = open(&mut owner, Server::File);
        owner.network = u64::MAX - 1;
        owner.network_changed();
        assert_eq!(owner.network, u64::MAX);
        assert_eq!(owner.stopped(), None);
        assert_eq!(owner.suspect_count(), u64::from(idle));
        owner.network_changed();
        assert_eq!(owner.network, u64::MAX);
        assert_eq!(owner.stopped(), idle.then_some(OwnerStop::NetworkExhausted));
        assert_eq!(owner.terminal(), idle);
        assert_eq!(owner.suspect_count(), 2 * u64::from(idle));
        assert_eq!(
            owner.begin(site.read(file, Server::File, Duration::from_secs(1))),
            Err(RpcError::NotSent(NotSentCause::Closed))
        );
    }
}

#[test]
fn network_overflow_preserves_stop_rank_and_counts_once() {
    for (prior, expected) in [
        (None, OwnerStop::NetworkExhausted),
        (Some(OwnerStop::Signal), OwnerStop::NetworkExhausted),
        (Some(OwnerStop::Rebind), OwnerStop::Rebind),
    ] {
        let site = Site::new();
        let mut owner = site
            .owner()
            .with_idle_service(Arc::new(Flag::default()))
            .unwrap();
        if let Some(cause) = prior {
            owner.request_stop(cause);
            owner.network_changed();
            assert_eq!(owner.network, 1);
            assert_eq!(owner.count, 1);
        }
        owner.network = u64::MAX;
        for _ in 0..2 {
            owner.network_changed();
            assert_eq!(owner.stopped(), Some(expected));
            assert_eq!(owner.network, u64::MAX);
            assert_eq!(owner.count, 1);
        }
    }
}

impl<D> Owner<'_, D> {
    pub(crate) fn test_kept_stop_watch(&mut self, watch: ironafs_time::WatchRef) {
        self.idle.as_mut().unwrap().watch = watch;
    }

    pub(crate) fn test_route_end(&self) -> Option<ironafs_time::BootDeadline> {
        self.route_end()
    }

    pub(crate) fn test_change_kept_fact(&mut self, fact: &str)
    where
        D: Datagram,
    {
        match fact {
            "context" | "credential" | "configuration low" | "configuration high" => {
                let mut context = self.policy.unwrap().permit().unwrap();
                match fact {
                    "context" => context.credential.0 += 1,
                    "credential" => context.credential.1 += 1,
                    "configuration low" => context.configuration[0] += 1,
                    _ => context.configuration[15] += 1,
                }
                self.policy = Some(Policy::new(context, None, None, false, false));
            }
            "owner" => self.route_identity.as_mut().unwrap().owner += 1,
            "location link" => self.location_connection = None,
            "file link" => self.file_connection = None,
            "policy" => self.policy = None,
            "close file" => self.close(Close::Connection(self.file_connection.unwrap().0)),
            "admission" => self.admission = Admission::Closed,
            "withdraw policy" => self.close(Close::Policy(None)),
            "service" => self.service_lost = true,
            "network" => self.network += 1,
            "period" => self.period += 1,
            "endpoint" => self.local.1.0 += 1,
            "location permit" | "file permit" => {
                let id = if fact == "location permit" {
                    self.location_connection.unwrap()
                } else {
                    self.file_connection.unwrap().0
                };
                self.links.get_mut(&id).unwrap().wire.permit += 1;
            }
            _ => panic!("unknown kept fact"),
        }
    }
}

#[test]
fn a_model_fact_change_can_leave_the_count_alone() {
    let fixture = crate::owner::listing::prepared::TrialFixture::new();
    let mut owner = fixture.trial_owner();
    let count = owner.suspect_count();
    assert_eq!(owner.test_route_end(), None);
    owner.test_count_reference(BootInstant::from_nanos(1));
    owner.test_kept_stop_watch(std::sync::Arc::new(Flag::default()));
    for fact in ["network", "period", "endpoint"] {
        owner.test_change_kept_fact(fact);
        assert_eq!(owner.suspect_count(), count);
    }
}

/// Replaces the queued machine start while retaining the real owner admission.
pub(super) fn select_resend(
    owner: &mut Owner<'_, impl Datagram>,
    request: &[u8],
    timeout: std::time::Duration,
) {
    use ironafs_rx::machine::Start;
    let active = owner.active.as_ref().unwrap();
    let start = Start {
        handle: active.link.wire.handle,
        call: active.id,
        request,
        request_cap: request.len(),
        reply_cap: 1_024,
        deadline: active.deadline,
        timeout: Some(timeout),
        keepalive: false,
    };
    let now = Some(owner.clock.sample().unwrap());
    owner
        .machine
        .step(now, Input::Cancel(start.call), &mut |_| {})
        .unwrap();
    owner
        .machine
        .step(now, Input::StartWithRequestResend(start), &mut |_| {
            panic!("eligible start refused")
        })
        .unwrap();
}
