// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Boot-clock bounds for optional work.

use ironafs_time::Clock;

use super::*;
use crate::owner::{calls::check_time, tests::Site};

use crate::owner::listing::prepared::{
    fixture::{self, bulk_reply, one_reply},
    script,
};

pub(in crate::owner) fn link_failure(
    owner: &Owner<'_, impl Datagram>,
    id: ironafs_rx::ConnId,
) -> Option<KindFailure> {
    let key = (*owner.links.get(&id).unwrap()).into();
    owner
        .kind_records
        .0
        .iter()
        .find(|record| record.key == key)
        .map(|record| record.failure)
}

impl<D: Datagram> Owner<'_, D> {
    pub(crate) fn test_kind_without_socket_freshness(
        &mut self,
        deadline: ironafs_time::Deadline,
        cancel: WatchRef,
        tickets: &[Ticket],
    ) {
        self.queue_page_kind(deadline, cancel, None, Duration::from_millis(500));
        // Remove the observation between the batch's drain and its first send.
        self.test_clear_socket_evidence();
        self.drain_sends(tickets);
        assert!(matches!(
            self.take_kind_batch(&InlineBulkStatus::new(&[FID]).unwrap(), tickets),
            Some(Batch::Local(NotSentCause::SocketGap))
        ));
    }

    fn queue_page_kind(
        &mut self,
        deadline: ironafs_time::Deadline,
        cancel: WatchRef,
        procedure: Option<Procedure>,
        half: Duration,
    ) {
        let connection = self
            .links
            .values()
            .find(|link| link.kind == Server::File)
            .unwrap()
            .wire
            .handle;
        let mut call = script::call(connection, deadline, None);
        call.cancel = cancel;
        queue_batch(self, call, procedure, half);
    }

    pub(crate) fn test_hand_page_kind(
        &mut self,
        deadline: ironafs_time::Deadline,
        cancel: WatchRef,
        tickets: &[Ticket],
    ) {
        self.begin_kind_page();
        let now = self.sample().unwrap();
        let (window, built) = self.fit_kind_window(deadline, now).unwrap().unwrap();
        self.guard_kind_page(tickets, cancel.as_ref(), built)
            .unwrap();
        self.queue_page_kind(
            window.deadline,
            cancel,
            Some(Procedure::InlineBulkStatus),
            window.half,
        );
        self.drain_sends(tickets);
        assert!(
            self.active
                .as_ref()
                .is_some_and(|call| call.handed && call.outcome.is_none())
        );
    }

    pub(crate) fn test_take_kind_refusal(&mut self, tickets: &[Ticket]) -> NotSentCause {
        let request = InlineBulkStatus::new(&[FID]).unwrap();
        self.drive_call(tickets, |owner| {
            match owner.take_kind_batch(&request, tickets)? {
                Batch::Local(cause) => Some(cause),
                _ => panic!("expected a local kind refusal"),
            }
        })
    }

    pub(crate) fn test_kind_state(&self) -> (usize, usize, bool) {
        let records = &self.kind_records.0;
        (
            records
                .iter()
                .filter(|record| record.failure == KindFailure::Silence)
                .count(),
            records
                .iter()
                .filter(|record| record.failure == KindFailure::Skip)
                .count(),
            self.deferred_file_retirement.is_some(),
        )
    }
}

#[test]
fn f86_f89_kind_window_reserves_request_time_and_checks_both_margins() {
    let site = Site::new();
    let now = site.clock.sample().unwrap();
    let request = |ns| {
        crate::time::deadline_after(&site.clock, ClockKind::Boot, &now, Duration::from_nanos(ns))
            .unwrap()
    };
    let mut owner = site.owner();
    let (window, _) = owner
        .fit_kind_window(request(1_750_000_000), now)
        .unwrap()
        .unwrap();
    assert_eq!(
        window.deadline.boot_at().unwrap().instant().as_nanos(),
        750_000_000
    );
    assert_eq!(window.half, Duration::from_millis(375));
    assert!(kind_interval(request(1_499_999_999), now, Duration::ZERO, None).is_none());
    assert!(
        kind_interval(
            request(1_500_000_000),
            now,
            Duration::from_millis(501),
            None
        )
        .is_none()
    );
    assert!(kind_interval(request(999_999_999), now, Duration::ZERO, None).is_none());

    let (minimum, _) = owner
        .fit_kind_window(request(1_500_000_000), now)
        .unwrap()
        .unwrap();
    site.advance(Duration::from_millis(250));
    assert_eq!(
        check_time(minimum.deadline, site.clock.sample().unwrap(), minimum.half),
        Ok(())
    );
    site.advance(Duration::from_nanos(1));
    assert_eq!(
        check_time(minimum.deadline, site.clock.sample().unwrap(), minimum.half),
        Err(ironafs_rx::NotSentCause::Deadline)
    );

    let (odd, _) = owner
        .fit_kind_window(request(1_750_000_002), site.clock.sample().unwrap())
        .unwrap()
        .unwrap();
    assert_eq!(odd.half, Duration::from_nanos(250_000_001));
}

#[test]
fn f89_overflow_building_one_second_from_the_fit_refuses_kinds() {
    let clock = ironafs_test_support::SeededClock::starting_at(
        BootInstant::from_nanos(u64::MAX - 1),
        ironafs_time::AwakeInstant::from_nanos(0),
        ironafs_time::WallTime::UNIX_EPOCH,
    );
    let now = clock.sample().unwrap();
    let request =
        crate::time::deadline_after(&clock, ClockKind::Boot, &now, Duration::from_nanos(1))
            .unwrap();
    assert!(kind_interval(request, now, Duration::ZERO, None).is_none());
}

use std::sync::Arc;

use ironafs_rx::{
    ConnId,
    machine::Input,
    packet::{HEADER_SIZE, PACKET_MAX, SendHeader, encode_request},
};
use ironafs_test_support::Flag;
use ironafs_time::ClockKind;

use crate::{
    Close, Received,
    owner::{
        Admission,
        tests::{FID, Socket, open, reply_to},
    },
};

// Split the batch at hand-off so the owner can observe a network change.
pub(in crate::owner) fn network_veto(owner: &mut Owner<'_, script::Script>, time: &script::Time) {
    let connection = owner.file_connection.unwrap().0;
    let call = script::call(connection, time.deadline_in(SECOND), None);
    queue_batch(owner, call, None, Duration::from_millis(500));
    owner.drain_sends(&[]);
    let call = owner.active.as_ref().unwrap();
    assert!(call.handed);
    let id = call.id;
    owner.network_changed();
    owner.turn();
    assert!(owner.route_vetoed(id));
    assert!(matches!(take(owner), Batch::Stop));
}

fn setup(site: &Site) -> (Owner<'_, Socket>, ConnId) {
    let mut owner = site.owner();
    let connection = open(&mut owner, Server::File);
    assert!(owner.admission == Admission::Open);
    (owner, connection)
}

#[track_caller]
fn handed_kind(site: &Site) -> (Owner<'_, Socket>, ConnId, Arc<Flag>) {
    let (mut owner, connection) = setup(site);
    let cancel = Arc::new(Flag::default());
    queue_kind(&mut owner, site, connection, cancel.clone());
    owner.turn();
    assert!(owner.active.as_ref().unwrap().handed);
    (owner, connection, cancel)
}

#[track_caller]
fn queue_kind(owner: &mut Owner<'_, Socket>, site: &Site, connection: ConnId, cancel: WatchRef) {
    let mut call = site.read(connection, Server::File, SECOND);
    call.cancel = cancel;
    queue_batch(owner, call, None, Duration::from_millis(500));
}

fn queue_batch(
    owner: &mut Owner<'_, impl Datagram>,
    call: Call<'_>,
    procedure: Option<Procedure>,
    half: Duration,
) {
    let request = InlineBulkStatus::new(&[FID]).unwrap();
    let bytes = request.encode().unwrap();
    let mut call = Call {
        bytes: &bytes,
        ..call
    };
    call.request_cap = bytes.len();
    call.reply_cap = request.reply_cap();
    owner
        .begin_call(
            call,
            procedure,
            Some(KindHandOff {
                half,
                fence: (owner.count, owner.period),
            }),
        )
        .unwrap();
}

#[track_caller]
fn stage_reply(owner: &mut Owner<'_, Socket>, body: &[u8]) {
    let packet = reply_to(owner.io.0.last().unwrap(), body);
    let call = owner.active.as_ref().unwrap();
    let wire = call.link.wire;
    let now = owner.clock.sample().unwrap();
    owner.step(
        Input::Read {
            local: wire.local,
            peer: wire.peer,
            bytes: &packet,
        },
        Some(now),
    );
}

#[track_caller]
fn take(owner: &mut Owner<'_, impl Datagram>) -> Batch {
    owner
        .take_kind_batch(&InlineBulkStatus::new(&[FID]).unwrap(), &[])
        .unwrap()
}

#[test]
fn f74_completed_bad_frames_send_ack_before_deferred_retirement() {
    for fault in [
        "status-count",
        "callback-count",
        "short",
        "trailing",
        "rx-cap",
        "rx-protocol",
    ] {
        let site = Site::new();
        let (mut owner, connection) = setup(&site);
        queue_kind(&mut owner, &site, connection, Arc::new(Flag::default()));
        owner.turn();
        let mut body = one_reply();
        match fault {
            "status-count" => body[3] = 2,
            "callback-count" => body[91] = 2,
            "short" => {
                body.pop();
            }
            "rx-cap" => body.push(0),
            _ => {}
        }
        if fault == "rx-protocol" {
            let id = owner.active.as_ref().unwrap().id;
            let now = site.clock.sample().unwrap();
            owner.stage(
                Some((id, Outcome::Failed(Failure::ProtocolViolation, true))),
                Some(now),
            );
        } else {
            stage_reply(&mut owner, &body);
        }
        if fault == "rx-cap" {
            assert!(matches!(
                owner.active.as_ref().unwrap().outcome,
                Some(Outcome::Failed(Failure::ReplyTooLarge, true))
            ));
        }
        if fault == "trailing" {
            let Some(Outcome::Completed(reply)) = &mut owner.active.as_mut().unwrap().outcome
            else {
                panic!("expected staged completion");
            };
            reply.bytes.push(0);
        }
        assert!(matches!(take(&mut owner), Batch::Stop), "{fault}");
        assert_eq!(
            owner.io.0.len(),
            if fault.starts_with("rx-") { 1 } else { 2 },
            "{fault}"
        );
        assert_eq!(owner.deferred_file_retirement, Some(connection), "{fault}");
        let key = owner.links.get(&connection).copied().unwrap().into();
        assert!(
            owner
                .kind_records
                .skips(key, site.clock.sample().unwrap().boot),
            "{fault}"
        );
        assert!(owner.machine.is_open(connection));
        owner.settle_crossing();
        assert!(!owner.machine.is_open(connection));
    }
}

#[test]
fn f77_silence_records_expire_are_keyed_and_use_lru() {
    let site = Site::new();
    let (owner, connection) = setup(&site);
    let key = RecordKey::from(owner.links.get(&connection).copied().unwrap());
    let mut other = key;
    other.peer.0.set_port(7001);
    let mut records = KindRecords::default();
    let zero = BootInstant::from_nanos(0);
    let tick = BootInstant::from_nanos(1);
    let expiry = zero.checked_add(RECORD_TTL).unwrap();
    records.record(key, KindFailure::Silence, zero);
    assert!(!records.skips(key, zero));
    records.record(key, KindFailure::Silence, expiry);
    assert!(!records.skips(key, expiry));
    records.record(key, KindFailure::Silence, expiry);
    assert!(records.skips(key, expiry));
    assert!(!records.skips(other, expiry));
    assert!(!records.skips(key, expiry.checked_add(RECORD_TTL).unwrap()));
    records.record(key, KindFailure::Skip, tick);
    assert!(records.skips(key, tick));
    for port in 1..=64 {
        other.peer.0.set_port(port);
        records.record(other, KindFailure::Skip, tick);
    }
    assert_eq!(records.0.len(), 64);
    assert!(!records.skips(key, tick));
}

#[test]
fn f78_late_completion_checks_framing_without_taking_hints() {
    for fault in [None, Some(3), Some(91), Some(127)] {
        let site = Site::new();
        let (mut owner, connection) = setup(&site);
        let key = owner.links.get(&connection).copied().unwrap().into();
        queue_kind(&mut owner, &site, connection, Arc::new(Flag::default()));
        owner.turn();
        site.advance(Duration::from_millis(999));
        let mut body = one_reply();
        match fault {
            Some(127) => {
                body.pop();
            }
            Some(offset) => body[offset] = 2,
            None => {}
        }
        stage_reply(&mut owner, &body);
        site.advance(Duration::from_millis(1));
        let batch = take(&mut owner);
        assert_eq!(owner.io.0.len(), 2);
        assert_eq!(matches!(batch, Batch::Late), fault.is_none());
        assert_eq!(owner.deferred_file_retirement, fault.map(|_| connection));
        assert_eq!(
            owner
                .kind_records
                .skips(key, site.clock.sample().unwrap().boot),
            fault.is_some()
        );
    }
}

#[test]
fn f88_local_ends_do_not_record_a_kind_failure() {
    for cause in ["cancel", "clock", "doubt", "close", "policy", "admission"] {
        let site = Site::new();
        let (mut owner, connection, cancel) = handed_kind(&site);
        match cause {
            "cancel" => cancel.fire(),
            "clock" => site.clock.set_failing(ClockKind::Boot, true),
            "doubt" => {
                site.advance(Duration::from_millis(1));
                let _ = site.clock.sample().unwrap();
                site.clock
                    .regress(ClockKind::Boot, Duration::from_millis(1))
                    .unwrap();
            }
            "close" => owner.close(Close::Connection(connection)),
            "policy" => owner.close(Close::Policy(None)),
            "admission" => {
                owner.admission = Admission::Closed;
                site.advance(SECOND);
            }
            _ => panic!("unexpected fixture cause: {cause}"),
        }
        owner.turn();
        assert!(
            owner
                .active
                .as_ref()
                .is_some_and(|call| call.outcome.is_some()),
            "{cause}: no staged end"
        );
        assert!(matches!(take(&mut owner), Batch::Local(_)), "{cause}");
        assert!(!owner.machine.is_open(connection), "{cause}");
        assert_eq!(owner.test_kind_state(), (0, 0, false), "{cause}");
    }
}

#[test]
fn retiring_a_deferred_kind_link_allows_a_fresh_file_send() {
    for cancelled in [true, false] {
        let site = Site::new();
        let (mut owner, connection, cancel) = handed_kind(&site);
        site.advance(SECOND);
        let now = Some(site.clock.sample().unwrap());
        owner.step(Input::Tick, now);
        assert_eq!(owner.deferred_file_retirement, Some(connection));
        assert!(owner.machine.is_open(connection));

        if cancelled {
            cancel.fire();
            assert!(matches!(
                take(&mut owner),
                Batch::Local(NotSentCause::Cancelled)
            ));
        } else {
            assert!(matches!(take(&mut owner), Batch::Stop));
            // Start can find a closed transport handle before the owner removes it.
            owner.step(Input::Close(connection), now);
            owner
                .begin(site.read(connection, Server::File, SECOND))
                .unwrap();
            assert_eq!(
                owner.take().unwrap().unwrap_err(),
                CallError::Rpc(RpcError::NotSent(NotSentCause::Admission))
            );
        }
        assert!(!owner.machine.is_open(connection));
        assert!(!owner.links.contains_key(&connection));
        assert_eq!(
            owner.deferred_file_retirement, None,
            "cancelled={cancelled}"
        );

        let fresh = open(&mut owner, Server::File);
        assert_ne!(fresh, connection);
        owner.begin(site.read(fresh, Server::File, SECOND)).unwrap();
        owner.turn();
        assert_eq!(owner.io.0.len(), 2);
    }
}

#[test]
fn f88_lost_permit_does_not_record_silence() {
    let site = Site::new();
    let (mut owner, connection) = setup(&site);
    queue_kind(&mut owner, &site, connection, Arc::new(Flag::default()));
    owner.turn();
    assert!(owner.active.as_ref().unwrap().handed);

    // Invalidate the handed call's permit without changing policy or admission.
    let link = owner.links.get_mut(&connection).unwrap();
    link.wire.permit += 1;
    assert!(owner.admission == Admission::Open);
    assert!(owner.machine.is_open(connection));
    site.advance(SECOND);
    owner.turn();

    assert!(
        owner.kind_records.0.is_empty(),
        "permit loss recorded a kind failure"
    );
    assert_eq!(owner.deferred_file_retirement, None);
    assert_eq!(owner.test_take_kind_refusal(&[]), NotSentCause::Closed);
    assert!(!owner.machine.is_open(connection));
}

#[test]
fn f74_f88_local_end_keeps_only_well_framed_completed_replies() {
    for (clock, malformed) in [(false, false), (false, true), (true, false), (true, true)] {
        let site = Site::new();
        let (mut owner, connection) = setup(&site);
        let cancel = Arc::new(Flag::default());
        queue_kind(&mut owner, &site, connection, cancel.clone());
        owner.turn();
        let mut reply = one_reply();
        if malformed {
            reply[3] = 2;
        }
        stage_reply(&mut owner, &reply);
        assert!(matches!(
            owner.active.as_ref().unwrap().outcome,
            Some(Outcome::Completed(_))
        ));
        if clock {
            site.clock.set_failing(ClockKind::Boot, true);
        } else {
            cancel.fire();
        }
        assert!(matches!(take(&mut owner), Batch::Local(_)));
        assert_eq!(
            owner.machine.is_open(connection),
            !malformed,
            "clock {clock}, malformed {malformed}"
        );
        assert!(owner.kind_records.0.is_empty());
        assert_eq!(owner.deferred_file_retirement, None);
    }
}

#[test]
fn f74_f77_internal_kind_cancel_records_the_refusal() {
    use crate::owner::calls::rpc;

    for (cause, skip) in [
        (NotSentCause::Deadline, false),
        (NotSentCause::ProtocolViolation, true),
    ] {
        let site = Site::new();
        let (mut owner, connection) = setup(&site);
        queue_kind(&mut owner, &site, connection, Arc::new(Flag::default()));
        owner.turn();
        let call = owner.active.as_mut().unwrap();
        assert!(call.handed);
        // The transport stores the refusal before cancelling the Rx call.
        call.record_refusal(rpc(cause, true), false);
        let id = call.id;
        if cause == NotSentCause::Deadline {
            site.advance(SECOND);
        }
        let now = site.clock.sample().unwrap();
        owner.step(Input::Cancel(id), Some(now));
        assert_eq!(
            owner.deferred_file_retirement,
            Some(connection),
            "{cause:?}"
        );
        let key = owner.links.get(&connection).copied().unwrap().into();
        assert_eq!(owner.kind_records.0.len(), 1);
        assert_eq!(owner.kind_records.skips(key, now.boot), skip);
        assert!(matches!(take(&mut owner), Batch::Stop));
        assert!(owner.machine.is_open(connection));
        owner.settle_crossing();
        assert!(!owner.machine.is_open(connection));
    }
}

#[test]
fn f78_crossed_late_batch_does_not_count_as_completed() {
    let site = Site::new();
    let (mut owner, connection) = setup(&site);
    queue_kind(&mut owner, &site, connection, Arc::new(Flag::default()));
    owner.turn();
    site.advance(Duration::from_millis(999));
    stage_reply(&mut owner, &one_reply());
    owner.count += 1;
    site.advance(Duration::from_millis(1));
    assert!(matches!(take(&mut owner), Batch::Stop));
    assert!(owner.machine.is_open(connection));
    assert_eq!(owner.deferred_file_retirement, None);
}

#[test]
fn f84_f90_child_packet_in_last_drain_crosses_the_page_ticket() {
    for control in [false, true] {
        let site = Site::new();
        let (mut owner, connection) = setup(&site);
        let cancel = Arc::new(Flag::default());
        let wire = owner.links.get(&connection).copied().unwrap().wire;
        let mut incoming = [0; PACKET_MAX];
        let len = encode_request(
            SendHeader {
                epoch: 2,
                connection: 4,
                call: 1,
                serial: 1,
                service: wire.service,
            },
            &204_u32.to_be_bytes(),
            &mut incoming,
        )
        .unwrap();
        let queue = |owner: &mut Owner<'_, Socket>| {
            owner.io.1 = Some(Received {
                local: wire.local,
                peer: wire.peer,
                len,
                cut: false,
            });
            owner.io.2 = incoming[..len].to_vec();
        };
        if control {
            queue(&mut owner);
            owner.drain(&[], cancel.as_ref(), None).unwrap();
        }
        queue_kind(&mut owner, &site, connection, cancel.clone());
        owner.turn();
        let ticket = owner.active.as_ref().unwrap().ticket.clone().unwrap();
        stage_reply(&mut owner, &one_reply());
        assert!(matches!(take(&mut owner), Batch::Accepted(_)));
        if !control {
            queue(&mut owner);
        }
        let expected = if control {
            Ok(())
        } else {
            Err(PublishError::Stale)
        };
        assert_eq!(
            owner.drain(core::slice::from_ref(&ticket), cancel.as_ref(), None),
            expected
        );
        if !control {
            let sends = owner.io.0.len();
            let request = site
                .read(connection, Server::File, Duration::from_secs(20))
                .deadline;
            let cancel: WatchRef = cancel;
            assert_eq!(
                owner
                    .page_kinds(
                        &[FID],
                        crate::owner::PageEvidence::Server(&[ticket]),
                        request,
                        &cancel
                    )
                    .0,
                [None]
            );
            assert_eq!(owner.io.0.len(), sends);
        }
    }
}

#[test]
fn f86_f90_first_handoff_refuses_crossed_or_out_of_window_requests() {
    for (cross, advance, sends) in [
        (false, 500_000_000, 1),
        (false, 500_000_001, 0),
        (true, 0, 0),
    ] {
        let site = Site::new();
        let (mut owner, connection) = setup(&site);
        queue_kind(&mut owner, &site, connection, Arc::new(Flag::default()));
        site.advance(Duration::from_nanos(advance));
        if cross {
            owner.count += 1;
        }
        owner.turn();
        assert_eq!(owner.io.0.len(), sends, "cross {cross}, time {advance}");
        if sends == 0 {
            assert!(matches!(take(&mut owner), Batch::Stop));
            assert_eq!(owner.deferred_file_retirement, None);
            assert!(owner.kind_records.0.is_empty());
        }
    }
}

#[test]
fn f74_f78_deferred_retirement_refuses_ready_completion_ack() {
    let site = Site::new();
    let (mut owner, connection) = setup(&site);
    queue_kind(&mut owner, &site, connection, Arc::new(Flag::default()));
    owner.turn();
    stage_reply(&mut owner, &one_reply());
    assert!(matches!(
        owner.active.as_ref().unwrap().outcome,
        Some(Outcome::Completed(_))
    ));
    let now = site.clock.sample().unwrap();
    let link = owner.links.get(&connection).copied().unwrap();
    owner.defer_kind_failure(link, KindFailure::Silence, Some(now));
    owner.drain_sends(&[]);
    assert_eq!(owner.io.0.len(), 1);
    assert!(owner.machine.is_open(connection));
}

#[test]
fn f86_would_block_retry_rechecks_half_interval_without_handoff() {
    use ironafs_rx::machine::{RequestResult, SendResult};
    let site = Site::new();
    let (mut owner, connection) = setup(&site);
    queue_kind(&mut owner, &site, connection, Arc::new(Flag::default()));
    site.advance(Duration::from_millis(499));
    let now = site.clock.sample().unwrap();
    let mut packet = [0; PACKET_MAX];
    let send = owner.machine.next_send(&mut packet, &mut |_| {}).unwrap();
    assert!(owner.machine.sent(
        send.id,
        SendResult::Request(RequestResult::Blocked(Some(now.awake))),
        &mut |_| {}
    ));
    assert!(!owner.active.as_ref().unwrap().handed);
    site.advance(Duration::from_millis(1) + Duration::from_nanos(1));
    let now = site.clock.sample().unwrap();
    owner.step(Input::Writable, Some(now));
    owner.turn();
    assert!(matches!(take(&mut owner), Batch::Stop));
    assert_eq!(owner.io.0, [] as [Vec<u8>; 0]);
    assert_eq!(owner.deferred_file_retirement, None);
    assert_eq!(owner.kind_records.0.len(), 0);
}

#[test]
fn f78_noncompletion_ack_at_kind_deadline_records_silence() {
    let site = Site::new();
    let (mut owner, connection) = setup(&site);
    queue_kind(&mut owner, &site, connection, Arc::new(Flag::default()));
    owner.turn();
    let wire = owner.links.get(&connection).copied().unwrap().wire;
    let mut partial = owner.io.0[0][..HEADER_SIZE].to_vec();
    partial[15] = 1;
    partial[19] = 9;
    partial[21] = 2; // REQUEST_ACK without LAST_PACKET.
    partial.extend_from_slice(&one_reply()[..64]);
    site.advance(Duration::from_millis(999));
    owner.step(
        Input::Read {
            local: wire.local,
            peer: wire.peer,
            bytes: &partial,
        },
        Some(site.clock.sample().unwrap()),
    );
    assert!(owner.active.as_ref().unwrap().outcome.is_none());
    site.advance(Duration::from_millis(1));
    owner.drain_sends(&[]);
    assert_eq!(owner.io.0.len(), 1, "deadline ACK must not be handed off");
    assert_eq!(owner.deferred_file_retirement, Some(connection));
    let key = owner.links.get(&connection).copied().unwrap().into();
    let record = owner
        .kind_records
        .take_live(key, site.clock.sample().unwrap().boot)
        .unwrap();
    assert_eq!(record.failure, KindFailure::Silence);
    assert!(matches!(take(&mut owner), Batch::Stop));
    assert!(owner.machine.is_open(connection));
    owner.settle_crossing();
    assert!(!owner.machine.is_open(connection));
}

fn scripted_page(
    verify: impl FnOnce(&std::rc::Rc<script::Time>, &mut Owner<'_, script::Script>, ConnId, Ticket),
) {
    let time = std::rc::Rc::new(script::Time::new());
    let (draw, cell, io) = (
        script::Draw::new(),
        script::cell(),
        script::Script::default(),
    );
    let mut owner = script::owner(&time, &draw, &cell, io.clone());
    let connection = script::open(&mut owner, Server::File);
    io.read(script::reply(1, b"page"));
    let ticket = owner
        .fetch(script::call(connection, time.deadline(), None))
        .unwrap()
        .ticket
        .unwrap();
    verify(&time, &mut owner, connection, ticket);
}

#[test]
fn f77_f78_matched_abort_keeps_record_and_next_page_tries_again() {
    for (code, late) in [(-455, false), (-455, true), (101, false)] {
        for silence in [false, true] {
            scripted_page(|time, owner, connection, ticket| {
                let now = time.sample().unwrap().boot;
                let key = owner.links.get(&connection).copied().unwrap().into();
                if silence {
                    owner.kind_records.record(key, KindFailure::Silence, now);
                }
                let io = owner.io.clone();
                let cancel: WatchRef = Arc::new(Flag::default());
                let deadline = time.deadline();
                io.would_block();
                if late {
                    let time = time.clone();
                    io.after_queued_reads(move || {
                        time.samples([
                            Some(Duration::from_millis(999)),
                            Some(Duration::from_millis(1)),
                        ]);
                    });
                }
                io.read(crate::owner::prepared::fixture::abort_packet(4, 2, 1, code));
                assert_eq!(
                    owner.page_kinds(
                        &[FID; 33],
                        PageEvidence::Server(&[ticket]),
                        deadline,
                        &cancel
                    ),
                    (vec![None; 33], None)
                );
                assert_eq!(
                    owner.kind_records.0.front().map(|record| record.failure),
                    silence.then_some(KindFailure::Silence),
                    "abort {code}, late {late}, silence {silence}"
                );
                if silence {
                    assert_eq!(
                        owner.kind_records.0[0].expires,
                        now.checked_add(RECORD_TTL).unwrap()
                    );
                }
                assert_eq!(owner.deferred_file_retirement, None);
                assert!(owner.machine.is_open(connection));

                io.read(script::reply(3, b"page"));
                let next = owner
                    .fetch(script::call(connection, time.deadline(), None))
                    .unwrap()
                    .ticket
                    .unwrap();
                io.would_block();
                fixture::queue_body(&io, 4, (script::peer(), 1, 4), &one_reply());
                assert_eq!(
                    owner.page_kinds(
                        &[FID],
                        crate::owner::PageEvidence::Server(&[next]),
                        time.deadline(),
                        &cancel
                    ),
                    (vec![Some(NodeKind::File)], None)
                );
                assert_eq!(fixture::requests_on_wire(&io).len(), 4);
            });
        }
    }
}

#[test]
fn f88_page_kinds_returns_clock_failure_from_each_source() {
    for (stage, good_samples) in [
        ("first sample", 0),
        ("window", 1),
        ("drain", 2),
        ("batch", 4),
    ] {
        scripted_page(|time, owner, _, ticket| {
            let deadline = time.deadline();
            let cancel: WatchRef = Arc::new(Flag::default());
            let sends = fixture::requests_on_wire(&owner.io).len();
            time.samples(std::iter::repeat_n(Some(Duration::ZERO), good_samples).chain([None]));
            assert_eq!(
                owner.page_kinds(
                    &[FID],
                    crate::owner::PageEvidence::Server(&[ticket]),
                    deadline,
                    &cancel
                ),
                (vec![None], Some(NotSentCause::ClockFailed)),
                "{stage}"
            );
            assert_eq!(fixture::requests_on_wire(&owner.io).len(), sends, "{stage}");
            assert!(owner.kind_records.0.is_empty(), "{stage}");
        });
    }
}

#[test]
fn f77_a_skip_in_use_outlives_older_records_and_a_policy_change_clears() {
    let site = Site::new();
    let (mut owner, connection) = setup(&site);
    let key = RecordKey::from(owner.links.get(&connection).copied().unwrap());
    let mut other = key;
    let now = BootInstant::from_nanos(1);
    owner.kind_records.record(key, KindFailure::Skip, now);
    for port in 1..=63 {
        other.peer.0.set_port(port);
        owner.kind_records.record(other, KindFailure::Skip, now);
    }
    assert!(owner.kind_records.skips(key, now));
    other.peer.0.set_port(64);
    owner.kind_records.record(other, KindFailure::Skip, now);
    assert!(
        owner.kind_records.skips(key, now),
        "a hit makes that record most recent"
    );
    owner.close(Close::Policy(None));
    assert!(
        owner.kind_records.0.is_empty(),
        "policy change clears the table"
    );
}

#[test]
fn f77_kind_records_distinguish_each_context_field() {
    let cell = ironafs_config::CellName::new(b"another.example").unwrap();
    let site = Site::new();
    let (mut owner, connection) = setup(&site);
    let key = RecordKey::from(owner.links.get(&connection).copied().unwrap());
    let (context, generation) = key.context.credential;
    let now = BootInstant::from_nanos(1);
    owner.kind_records.record(key, KindFailure::Skip, now);
    let mut configuration = key.context.configuration;
    configuration[0] ^= 1;
    for (field, context) in [
        (
            "cell",
            Context {
                cell: &cell,
                ..key.context
            },
        ),
        (
            "configuration",
            Context {
                configuration,
                ..key.context
            },
        ),
        (
            "credential context",
            Context {
                credential: (context + 1, generation),
                ..key.context
            },
        ),
        (
            "credential generation",
            Context {
                credential: (context, generation + 1),
                ..key.context
            },
        ),
    ] {
        assert!(
            !owner.kind_records.skips(RecordKey { context, ..key }, now),
            "{field}"
        );
    }
    assert!(owner.kind_records.skips(key, now));
}

#[track_caller]
fn queue_first_batch_with_silence(
    time: &script::Time,
    owner: &mut Owner<'_, script::Script>,
    connection: ConnId,
) -> (script::Script, BootInstant) {
    let now = time.sample().unwrap().boot;
    let key = owner.links.get(&connection).copied().unwrap().into();
    owner.kind_records.record(key, KindFailure::Silence, now);
    let io = owner.io.clone();
    io.would_block();
    fixture::queue_body(&io, 2, (script::peer(), 1, 4), &bulk_reply(32));
    io.would_block();
    (io, now)
}

#[track_caller]
fn clean_batch_keeps_hints_and_silence_on_partial_page(abort: bool) {
    scripted_page(|time, owner, connection, ticket| {
        let (io, now) = queue_first_batch_with_silence(time, owner, connection);
        if abort {
            io.read(crate::owner::prepared::fixture::abort_packet(4, 3, 1, 101));
        } else {
            let time = time.clone();
            // From the first completion ACK, seven good samples settle
            // it, drain, and start the second call. The pre-send sample
            // then puts that unhanded call below the half-window bound.
            let sends = io.clone();
            io.before_read(3, move || {
                sends.after_next_send(move || {
                    time.samples(
                        std::iter::repeat_n(Some(Duration::ZERO), 7)
                            .chain([Some(Duration::from_millis(501))]),
                    );
                });
            });
        }
        let deadline = time.deadline();
        let cancel: WatchRef = Arc::new(Flag::default());
        let (hints, local) = owner.page_kinds(
            &[FID; 65],
            PageEvidence::Server(&[ticket]),
            deadline,
            &cancel,
        );
        assert_eq!(local, None);
        assert_eq!(&hints[..32], &[Some(NodeKind::File); 32]);
        assert!(hints[32..].iter().all(Option::is_none));
        assert_eq!(fixture::requests_on_wire(&io).len(), 2 + usize::from(abort));
        if !abort {
            assert_eq!(
                time.boot().unwrap().checked_duration_since(now),
                Some(Duration::from_millis(501))
            );
        }
        let record = owner
            .kind_records
            .0
            .front()
            .expect("partial page keeps the silence");
        assert_eq!(record.failure, KindFailure::Silence);
        assert_eq!(record.expires, now.checked_add(RECORD_TTL).unwrap());
        assert!(owner.machine.is_open(connection));
    });
}

#[test]
fn f77_partial_page_keeps_hints_and_record_after_abort() {
    clean_batch_keeps_hints_and_silence_on_partial_page(true);
}

#[test]
fn f77_partial_page_keeps_hints_and_record_after_unsent() {
    clean_batch_keeps_hints_and_silence_on_partial_page(false);
}

#[test]
fn doubtful_kind_batch_completes_without_counting_as_accepted() {
    for followed_by_good in [false, true] {
        scripted_page(|time, owner, connection, ticket| {
            let count = if followed_by_good { 32 } else { 1 };
            let key = owner.links.get(&connection).copied().unwrap().into();
            owner
                .kind_records
                .record(key, KindFailure::Silence, time.sample().unwrap().boot);
            let io = owner.io.clone();
            let mut doubtful = bulk_reply(count);
            fixture::patch(&mut doubtful, 8, 4); // Unknown kind in the first status.
            io.would_block();
            fixture::queue_body(&io, 2, (script::peer(), 1, 4), &doubtful);
            let mut expected = vec![None; count];
            if followed_by_good {
                io.would_block();
                fixture::queue_body(&io, 3, (script::peer(), 1, 4), &one_reply());
                expected.push(Some(NodeKind::File));
            }
            let cancel: WatchRef = Arc::new(Flag::default());
            let ids = vec![FID; count + usize::from(followed_by_good)];
            assert_eq!(
                owner.page_kinds(
                    &ids,
                    crate::owner::PageEvidence::Server(&[ticket]),
                    time.deadline(),
                    &cancel
                ),
                (expected, None)
            );
            assert!(owner.machine.is_open(connection));
            assert_eq!(owner.deferred_file_retirement, None);
            assert_eq!(
                link_failure(owner, connection),
                (!followed_by_good).then_some(KindFailure::Silence)
            );
        });
    }
}

#[test]
fn f78_only_a_final_late_batch_completes_a_clean_page() {
    for (count, crossed) in [(33, false), (65, false), (33, true)] {
        scripted_page(|time, owner, connection, ticket| {
            let (io, _) = queue_first_batch_with_silence(time, owner, connection);
            if crossed {
                io.read(fixture::suspect());
            }
            fixture::queue_body(
                &io,
                3,
                (script::peer(), 1, 4),
                &bulk_reply(if count == 33 { 1 } else { 32 }),
            );
            // The initial page read is read 1; drains are 2 and 6. The
            // final packet of batch 2 is read 7 (one item) or 9 (32),
            // with one extra read if a break precedes that reply.
            let clock = time.clone();
            let sends = io.clone();
            io.before_read(
                if count == 33 {
                    7 + usize::from(crossed)
                } else {
                    9
                },
                move || {
                    clock.advance(Duration::from_millis(999));
                    sends.after_next_send(move || clock.advance(Duration::from_millis(1)));
                },
            );
            let cancel: WatchRef = Arc::new(Flag::default());
            let other = FileId {
                uniquifier: ironafs_proto::Uniquifier(FID.uniquifier.0 + 1),
                ..FID
            };
            let mut ids = vec![FID; count];
            ids[1] = other;
            ids[32] = other;
            let (hints, local) = owner.page_kinds(
                &ids,
                PageEvidence::Server(&[ticket]),
                time.deadline(),
                &cancel,
            );
            let sent = fixture::requests_on_wire(&io);
            let first = InlineBulkStatus::new(&ids[..32]).unwrap().encode().unwrap();
            assert_eq!(&sent[1].0[28..], first);
            if !crossed {
                let end = count.min(64);
                let second = InlineBulkStatus::new(&ids[32..end])
                    .unwrap()
                    .encode()
                    .unwrap();
                assert_eq!(&sent[2].0[28..], second);
            }
            assert_eq!(local, None);
            assert_eq!(&hints[..32], &[Some(NodeKind::File); 32]);
            assert!(hints[32..].iter().all(Option::is_none));
            assert_eq!(owner.kind_records.0.is_empty(), count == 33 && !crossed);
            assert!(owner.machine.is_open(connection));
            assert_eq!(owner.deferred_file_retirement, None);
        });
    }
}

#[test]
fn f90_each_batch_checks_the_original_page_tickets() {
    for during in [true, false] {
        scripted_page(|time, owner, _, ticket| {
            let io = owner.io.clone();
            io.would_block();
            let reset = fixture::suspect();
            if during {
                io.read(reset.clone());
            }
            fixture::queue_body(&io, 2, (script::peer(), 1, 4), &bulk_reply(32));
            if !during {
                io.read(reset);
            }
            io.would_block();
            fixture::queue_body(&io, 3, (script::peer(), 1, 4), &bulk_reply(1));
            let cancel: WatchRef = Arc::new(Flag::default());
            let (_, local) = owner.page_kinds(
                &[FID; 33],
                PageEvidence::Server(std::slice::from_ref(&ticket)),
                time.deadline(),
                &cancel,
            );
            assert_eq!(local, None);
            let kinds = io
                .writes()
                .into_iter()
                .filter(|bytes| {
                    bytes.get(HEADER_SIZE..HEADER_SIZE + 4) == Some(&65_536_u32.to_be_bytes())
                })
                .count();
            assert_eq!(kinds, 1, "cross during batch 1: {during}");
            assert_eq!(
                owner.drain(&[ticket], cancel.as_ref(), None),
                Err(PublishError::Stale)
            );
        });
    }
}

#[test]
fn socket_gap_ends_kind_work_without_a_record_or_retirement() {
    use crate::owner::calls::rpc;

    let site = Site::new();
    let (mut owner, connection) = setup(&site);
    queue_kind(&mut owner, &site, connection, Arc::new(Flag::default()));
    let call = owner.active.as_mut().unwrap();
    call.record_refusal(rpc(NotSentCause::SocketGap, false), false);
    let id = call.id;
    owner.step(Input::Cancel(id), Some(site.clock.sample().unwrap()));

    assert!(matches!(
        take(&mut owner),
        Batch::Local(NotSentCause::SocketGap)
    ));
    assert!(owner.machine.is_open(connection));
    assert!(owner.kind_records.0.is_empty());
    assert_eq!(owner.deferred_file_retirement, None);
}

#[test]
fn clock_gap_at_optional_hand_off_is_a_local_refusal() {
    let (time, draw, cell, io) = (
        script::Time::new(),
        script::Draw::new(),
        script::cell(),
        script::Script::default(),
    );
    let mut owner = script::owner(&time, &draw, &cell, io.clone())
        .with_idle_service(Arc::new(Flag::default()))
        .unwrap();
    let connection = script::open(&mut owner, Server::File);
    owner.turn();
    time.advance(Duration::from_millis(900));
    let window = KindWindow {
        deadline: time.deadline_in(SECOND),
        half: Duration::from_millis(500),
    };
    let cancel: WatchRef = Arc::new(Flag::default());
    time.samples([Some(Duration::ZERO); 3]);
    time.samples([Some(Duration::from_millis(100))]);
    let link = owner.links.get(&connection).copied().unwrap();
    assert!(matches!(
        owner.kind_batch(link, &[FID], window, &cancel, &[]),
        Batch::Local(NotSentCause::SocketGap)
    ));
    assert!(owner.machine.is_open(connection));
    assert!(owner.kind_records.0.is_empty());
    assert_eq!(io.writes(), [] as [Vec<u8>; 0]);

    owner.turn();
    owner.test_kind_without_socket_freshness(time.deadline_in(SECOND), cancel.clone(), &[]);
    assert!(owner.machine.is_open(connection));
    assert!(owner.kind_records.0.is_empty());
    assert_eq!(io.writes(), [] as [Vec<u8>; 0]);

    owner.turn();
    owner.test_hand_page_kind(time.deadline_in(Duration::from_secs(3)), cancel, &[]);
    assert_eq!(io.writes().len(), 1);
}

#[test]
fn kind_window_distinguishes_stop_from_bad_clock() {
    use crate::OwnerStop;
    use ironafs_test_support::Flag;
    use std::sync::Arc;
    for failing in [false, true] {
        let site = Site::new();
        let flag = Arc::new(Flag::default());
        let mut owner = site.owner().with_idle_service(flag.clone()).unwrap();
        let now = site.clock.sample().unwrap();
        let request = site
            .read(ironafs_rx::ConnId(1), Server::File, Duration::from_secs(10))
            .deadline;
        // The entry sample above was good. The deadline helper sees the change.
        flag.fire();
        if failing {
            site.clock.set_failing(ClockKind::Boot, true);
        }
        assert_eq!(
            owner.fit_kind_window(request, now).unwrap_err(),
            if failing {
                NotSentCause::ClockFailed
            } else {
                NotSentCause::Closed
            }
        );
        assert_eq!(
            owner.stopped(),
            Some(if failing {
                OwnerStop::ClockFailed
            } else {
                OwnerStop::Signal
            })
        );
    }
}
