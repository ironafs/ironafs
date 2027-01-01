// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Independent ticket failures that cannot be isolated on the wire.

use core::{net::SocketAddrV4, time::Duration};
use std::sync::atomic::{AtomicUsize, Ordering};

use ironafs_proto::VolumeId;
use ironafs_rx::{NotSentCause, machine::CallId};
use ironafs_test_support::Flag;
use ironafs_time::{
    AwakeInstant, BootInstant, Clock, ClockError, Deadline, Stamp, Waited, WallTime, Watch,
};

use super::{PublicationEnd, PublishError, Ticket, TicketLink};
use crate::{
    Server,
    owner::{
        ipv4_peer,
        tests::{Site, open},
    },
};

mod wait_read;

impl Ticket {
    pub(crate) fn test_previous_period(&mut self) {
        self.fileserver_fence.as_mut().unwrap().1 -= 1;
    }
}

#[test]
fn publication_checks_every_ticket_including_the_middle() {
    let site = Site::new();
    let mut owner = site.owner();
    let connection = open(&mut owner, Server::File);
    let deadline = site
        .read(connection, Server::File, Duration::from_secs(120))
        .deadline;
    // On the wire a suspect count grows for the whole owner, so a crossing
    // of only an interior ticket cannot be constructed by a datagram.
    let tickets = [
        (1, None),
        (2, Some(1)),
        (3, None),
        (4, Some(3)),
        (5, Some(3)),
    ]
    .map(|(call, planned_from)| Ticket {
        owner: owner.identity.clone(),
        wire: TicketLink::new(owner.links.get(&connection).unwrap().wire).unwrap(),
        server: Server::File,
        volume: None,
        resolved: None,
        call: CallId(call),
        planned_from: planned_from.map(CallId),
        fileserver_fence: Some((owner.count, owner.period)),
        first_send: None,
        deadline,
    });
    let cancel = Flag::default();
    for (proofs, end, wrong_end) in [
        (&tickets[..], PublicationEnd::Data, PublicationEnd::Status),
        (&tickets[..3], PublicationEnd::Status, PublicationEnd::Data),
    ] {
        assert_eq!(
            owner.publish_with(proofs, &cancel, end, (None, None), |_, _, _, _| true, 5),
            Ok(5)
        );
        assert_eq!(
            owner.publish_with(
                proofs,
                &cancel,
                wrong_end,
                (None, None),
                |_, _, _, _| true,
                5
            ),
            Err(PublishError::Stale),
            "wrong end for {} tickets",
            proofs.len(),
        );
        for index in 0..proofs.len() {
            let mut changed = proofs.to_vec();
            changed[index].fileserver_fence = Some((owner.count + 1, owner.period));
            assert_eq!(
                owner.publish_with(&changed, &cancel, end, (None, None), |_, _, _, _| true, 5),
                Err(PublishError::Stale),
                "ticket {index} of {}",
                proofs.len(),
            );
        }
    }

    // An unfinished interior group is stale even if the answer uses status.
    let unfinished = [tickets[0].clone(), tickets[2].clone()];
    assert_eq!(
        owner.publish_with(
            &unfinished,
            &cancel,
            PublicationEnd::Status,
            (None, None),
            |_, _, _, _| true,
            5
        ),
        Err(PublishError::Stale),
    );

    let other = open(&mut owner, Server::File);
    let mut wrong_call = tickets[..4].to_vec();
    wrong_call[3].planned_from = Some(tickets[0].call);
    let mut wrong_connection = tickets[..2].to_vec();
    wrong_connection[1].wire = TicketLink::new(owner.links.get(&other).unwrap().wire).unwrap();
    for (proofs, case) in [
        (&tickets[1..2], "leading data"),
        (&wrong_call, "data planned by an earlier status"),
        (&wrong_connection, "data on another open connection"),
    ] {
        assert_eq!(
            owner.publish_with(
                proofs,
                &cancel,
                PublicationEnd::Data,
                (None, None),
                |_, _, _, _| true,
                5
            ),
            Err(PublishError::Stale),
            "{case}",
        );
    }

    cancel_at_publication_sample(owner, &tickets, None, NotSentCause::Cancelled);
}

#[test]
fn cancellation_at_the_claim_sample_uses_the_original_deadline() {
    for (elapsed, expected) in [(1, NotSentCause::Cancelled), (3, NotSentCause::Deadline)] {
        let site = Site::new();
        let mut owner = site.owner();
        let connection = open(&mut owner, Server::File);
        let deadline = site
            .read(connection, Server::File, Duration::from_millis(2))
            .deadline;
        let ticket = Ticket {
            owner: owner.identity.clone(),
            wire: TicketLink::new(owner.links.get(&connection).unwrap().wire).unwrap(),
            server: Server::File,
            volume: None,
            resolved: None,
            call: CallId(1),
            planned_from: None,
            fileserver_fence: Some((owner.count, owner.period)),
            first_send: None,
            deadline,
        };
        site.advance(Duration::from_millis(elapsed));
        cancel_at_publication_sample(owner, &[ticket], Some(deadline), expected);
    }
}

fn cancel_at_publication_sample(
    owner: crate::Owner<'_, impl crate::Datagram>,
    tickets: &[Ticket],
    deadline: Option<Deadline>,
    expected: NotSentCause,
) {
    // Isolate cancel during the sample in one publication check.
    let cancel = Flag::default();
    let remaining = AtomicUsize::new(1);
    let clock = CancelOnSample {
        clock: owner.clock,
        cancel: &cancel,
        remaining: &remaining,
    };
    let mut sampled_owner = owner;
    sampled_owner.clock = &clock;
    assert_eq!(
        sampled_owner
            .publication(
                tickets,
                &cancel,
                PublicationEnd::Data,
                (None, deadline),
                Ok(())
            )
            .err(),
        Some(PublishError::Refused(expected)),
    );
    assert!(cancel.is_set());
}

pub(in crate::owner) struct CancelOnSample<'a> {
    pub(in crate::owner) clock: &'a dyn Clock,
    pub(in crate::owner) cancel: &'a Flag,
    /// Successful samples before firing, or zero while disarmed.
    pub(in crate::owner) remaining: &'a AtomicUsize,
}

impl Clock for CancelOnSample<'_> {
    fn boot(&self) -> Result<BootInstant, ClockError> {
        self.clock.boot()
    }

    fn awake(&self) -> Result<AwakeInstant, ClockError> {
        self.clock.awake()
    }

    fn wall(&self) -> Result<WallTime, ClockError> {
        self.clock.wall()
    }

    fn sample(&self) -> Result<Stamp, ClockError> {
        let now = self.clock.sample()?;
        if self
            .remaining
            .try_update(Ordering::SeqCst, Ordering::SeqCst, |count| {
                count.checked_sub(1)
            })
            == Ok(1)
        {
            self.cancel.fire();
        }
        Ok(now)
    }

    fn wait(&self, signal: &dyn Watch, deadline: &Deadline, cancel: &dyn Watch) -> Waited {
        self.clock.wait(signal, deadline, cancel)
    }
}

#[test]
fn publication_requires_both_linked_location_tickets_and_the_selected_route() {
    let site = Site::new();
    let mut owner = site.owner();
    let vl = open(&mut owner, Server::Location);
    let other_vl = open(&mut owner, Server::Location);
    let other_wire = owner.links.get(&other_vl).copied().unwrap().wire;
    let fs = open(&mut owner, Server::File);
    let volume = VolumeId(900);
    let length = Duration::from_secs(120);
    let deadline = site.read(vl, Server::Location, length).deadline;
    let location = owner.links.get(&vl).copied().unwrap().wire;
    let file = owner.links.get(&fs).copied().unwrap().wire;
    let endpoint = ipv4_peer(file.peer);
    let tickets = [
        (location, Server::Location, 1, None, Some(volume), None),
        (location, Server::Location, 2, Some(1), None, endpoint),
        (file, Server::File, 3, None, Some(volume), None),
        (file, Server::File, 4, Some(3), Some(volume), None),
    ]
    .map(|(wire, server, call, plan, volume, resolved)| Ticket {
        owner: owner.identity.clone(),
        wire: TicketLink::new(wire).unwrap(),
        server,
        volume,
        resolved,
        call: CallId(call),
        planned_from: plan.map(CallId),
        fileserver_fence: (server == Server::File).then_some((0, 0)),
        first_send: None,
        deadline,
    });
    let cancel = Flag::default();
    let mut publish = |proofs: &[Ticket]| {
        owner.publish_with(
            proofs,
            &cancel,
            PublicationEnd::Data,
            (Some(volume), None),
            |_, _, _, _| true,
            5,
        )
    };
    assert_eq!(publish(&tickets), Ok(5));
    for change in [
        |tickets: &mut [Ticket; 4]| tickets[0].owner = std::sync::Arc::new(()),
        |tickets: &mut [Ticket; 4]| tickets[0].volume = Some(VolumeId(901)),
        |tickets: &mut [Ticket; 4]| tickets[0].server = Server::File,
        |tickets: &mut [Ticket; 4]| tickets[0].planned_from = Some(CallId(19)),
        |tickets: &mut [Ticket; 4]| tickets[1].server = Server::File,
        |tickets: &mut [Ticket; 4]| tickets[1].resolved = None,
        |tickets: &mut [Ticket; 4]| tickets[1].planned_from = Some(CallId(19)),
        |tickets: &mut [Ticket; 4]| tickets[2].volume = Some(VolumeId(901)),
        |tickets: &mut [Ticket; 4]| tickets[3].volume = Some(VolumeId(901)),
        |tickets: &mut [Ticket; 4]| {
            tickets[1].resolved = Some(SocketAddrV4::new([192, 0, 2, 19].into(), 7000));
        },
    ] {
        let mut wrong = tickets.clone();
        change(&mut wrong);
        assert_eq!(publish(&wrong), Err(PublishError::Stale));
    }
    let mut other_connection = tickets.clone();
    other_connection[1].wire = TicketLink::new(other_wire).unwrap();
    assert_eq!(publish(&other_connection), Err(PublishError::Stale));
    assert_eq!(publish(&tickets[1..]), Err(PublishError::Stale));
    assert_eq!(publish(&tickets[2..]), Err(PublishError::Stale));
    let mut expired = tickets.clone();
    expired[1].deadline = site
        .read(vl, Server::Location, Duration::from_secs(1))
        .deadline;
    site.advance(Duration::from_secs(1));
    assert_eq!(
        publish(&expired),
        Err(PublishError::Refused(NotSentCause::Deadline))
    );
    site.clock
        .regress(ironafs_time::ClockKind::Boot, Duration::from_millis(1))
        .unwrap();
    let fresh = site.read(vl, Server::Location, length).deadline;
    let mut doubtful = tickets.clone();
    for ticket in &mut doubtful[1..] {
        ticket.deadline = fresh;
    }
    assert_eq!(
        publish(&doubtful),
        Err(PublishError::Refused(NotSentCause::ClockFailed))
    );
    owner.close(crate::Close::Connection(vl));
    assert_eq!(
        owner.publish_with(
            &tickets,
            &cancel,
            PublicationEnd::Data,
            (Some(volume), None),
            |_, _, _, _| true,
            5
        ),
        Err(PublishError::Refused(NotSentCause::Closed)),
    );
}

#[test]
fn socket_gap_stays_unsent_on_a_startup_repeat() {
    use ironafs_rx::{RpcError, machine::Input};

    for startup_repeat in [false, true] {
        let site = Site::new();
        let mut owner = site.owner();
        let connection = open(&mut owner, Server::File);
        owner
            .begin(site.read(connection, Server::File, Duration::from_secs(120)))
            .unwrap();
        let call = owner.active.as_mut().unwrap();
        call.retried = startup_repeat;
        call.record_refusal(super::rpc(NotSentCause::SocketGap, startup_repeat), false);
        let id = call.id;
        owner.step(Input::Cancel(id), Some(site.clock.sample().unwrap()));

        assert_eq!(
            owner.take().unwrap().unwrap_err(),
            super::CallError::Rpc(RpcError::NotSent(NotSentCause::SocketGap))
        );
        assert!(owner.machine.is_open(connection));
        assert!(owner.active.is_none());
    }
}

#[test]
fn f97_signal_during_deadline_construction_is_an_ordinary_stop() {
    let site = Site::new();
    let stop = std::sync::Arc::new(Flag::default());
    let mut owner = site.owner().with_idle_service(stop.clone()).unwrap();
    let arrival = site.clock.sample().unwrap();
    stop.fire();
    assert_eq!(
        owner.clock_wait(&Flag::default(), arrival, (None, None)),
        Err(NotSentCause::Closed)
    );
    assert_eq!(owner.stopped(), Some(crate::OwnerStop::Signal));
    assert_eq!(owner.count, 1);
    assert!(!owner.veto);
}

#[test]
fn in_flight_every_earlier_ticket_checked_at_draw_and_return() {
    use crate::{CallError, owner::listing::prepared::script};
    use ironafs_rx::{NoReplyCause, RpcError};
    for stage in ["draw", "return", "link", "count"] {
        let (time, draw, cell, socket) = (
            std::sync::Arc::new(script::Time::new()),
            script::Draw::new(),
            script::cell(),
            script::Script::default(),
        );
        let mut owner = script::owner(&time, &draw, &cell, socket.clone())
            .with_idle_service(std::sync::Arc::new(Flag::default()))
            .unwrap();
        let fs = script::open(&mut owner, Server::File);
        owner.turn();
        let deadline = time.deadline();
        let ticket = script::ticket(&mut owner, &socket, fs, 1, deadline, None);
        let mut prior = [ticket.clone(), ticket.clone(), ticket];
        prior[1].deadline = time.deadline_in(Duration::from_millis(500));
        let clock = time.clone();
        match stage {
            "draw" => time.advance(Duration::from_millis(500)),
            "return" => socket.after_next_send(move || clock.advance(Duration::from_millis(500))),
            "link" => prior[1].wire.handle = ironafs_rx::ConnId(55),
            _ => owner.network_changed(),
        }
        socket.read(script::reply(2, b"done"));
        let result = owner.fetch_with_link(
            script::call(fs, deadline, None),
            super::ListingFence::Checked(&prior),
            |_| true,
        );
        let expected = match stage {
            "draw" => CallError::Rpc(RpcError::NotSent(NotSentCause::Deadline)),
            "return" => CallError::Rpc(RpcError::NoReply(NoReplyCause::Deadline)),
            "link" => CallError::Rpc(RpcError::NotSent(NotSentCause::Closed)),
            _ => CallError::Stale,
        };
        assert_eq!(result.err(), Some(expected), "{stage}");
        assert_eq!(socket.writes().len(), if stage == "return" { 4 } else { 2 });
    }
}

#[test]
fn live_poll_rechecks_work_on_episode_before_waiting() {
    use crate::owner::listing::prepared::script;
    for entry in [true, false] {
        let (time, draw, cell, socket) = (
            script::Time::new(),
            script::Draw::new(),
            script::cell(),
            script::Script::default(),
        );
        let mut owner = script::owner(&time, &draw, &cell, socket)
            .with_idle_service(std::sync::Arc::new(Flag::default()))
            .unwrap();
        let fs = script::open(&mut owner, Server::File);
        owner
            .begin(script::call(fs, time.deadline(), None))
            .unwrap();
        owner.turn();
        let mut now = time.sample().unwrap();
        now.episodes += 1;
        if !entry {
            time.samples([Some(Duration::ZERO)]);
        }
        time.scripted([script::Sample::Exact(now)]);
        time.fail_next_wait();
        assert_eq!(owner.poll(&Flag::default()), Ok(()), "{entry}");
        assert_eq!(owner.stopped(), None);
        assert_eq!(owner.suspect_count(), 1);
    }
}

#[test]
fn live_clock_wait_faults_on_awake_regression_during_construction() {
    let site = Site::new();
    site.advance(Duration::from_secs(10));
    let mut owner = site
        .owner()
        .with_idle_service(std::sync::Arc::new(Flag::default()))
        .unwrap();
    let fs = open(&mut owner, Server::File);
    owner
        .begin(site.read(fs, Server::File, Duration::from_secs(4)))
        .unwrap();
    owner.turn();
    let arrival = site.clock.sample().unwrap();
    site.clock
        .regress(ironafs_time::ClockKind::Awake, Duration::from_secs(1))
        .unwrap();

    assert_eq!(
        owner.clock_wait(&Flag::default(), arrival, owner.due()),
        Err(NotSentCause::ClockFailed)
    );
    assert_eq!(owner.stopped(), Some(crate::OwnerStop::ClockFailed));
}

#[test]
fn rejected_wait_construction_outranks_the_signal() {
    let site = Site::new();
    site.advance(Duration::from_secs(10));
    let stop = std::sync::Arc::new(Flag::default());
    let mut owner = site.owner().with_idle_service(stop.clone()).unwrap();
    let fs = open(&mut owner, Server::File);
    owner
        .begin(site.read(fs, Server::File, Duration::from_secs(4)))
        .unwrap();
    owner.turn();
    let arrival = site.clock.sample().unwrap();
    site.clock
        .regress(ironafs_time::ClockKind::Awake, Duration::from_secs(1))
        .unwrap();
    stop.fire();

    assert_eq!(
        owner.clock_wait(&Flag::default(), arrival, owner.due()),
        Err(NotSentCause::ClockFailed)
    );
    let cause = owner.stopped().unwrap();
    assert_eq!(cause, crate::OwnerStop::ClockFailed);
    assert!(
        cause.terminal(),
        "terminal stop discards even an owed device reply"
    );
    assert!(owner.mount_refused());
}

#[test]
fn rejected_wait_construction_starts_callback_recovery_at_its_stamp() {
    let site = Site::new();
    site.advance(Duration::from_secs(10));
    let mut owner = site.owner();
    let fs = open(&mut owner, Server::File);
    owner
        .begin(site.read(fs, Server::File, Duration::from_secs(4)))
        .unwrap();
    owner.turn();
    let arrival = site.clock.sample().unwrap();
    site.clock
        .regress(ironafs_time::ClockKind::Awake, Duration::from_secs(1))
        .unwrap();

    assert_eq!(
        owner.clock_wait(&Flag::default(), arrival, owner.due()),
        Err(NotSentCause::ClockFailed)
    );
    site.advance(Duration::from_millis(1_100));
    owner.observe().unwrap();
    // Boot was 10 s when the constructor diagnosed the awake regression.
    // Recovery ending at 12.1 s would have used the later owner sample.
    assert_eq!(owner.acceptor.due().0, None);
    assert!(owner.stopped().is_none());
}

fn location_ticket() -> Ticket {
    let site = Site::new();
    let mut owner = site.owner();
    let connection = open(&mut owner, Server::Location);
    owner
        .begin(site.read(connection, Server::Location, Duration::from_secs(2)))
        .unwrap();
    owner.make_ticket(owner.active.as_ref().unwrap()).unwrap()
}

#[test]
fn ticket_binding_checks_each_compact_wire_field() {
    let ticket = location_ticket();
    for change in [
        |link: &mut TicketLink| link.handle.0 += 1,
        |link: &mut TicketLink| link.local.1.0 += 1,
        |link: &mut TicketLink| link.peer.set_ip([127, 0, 0, 2].into()),
        |link: &mut TicketLink| link.peer.set_port(link.peer.port() + 1),
        |link: &mut TicketLink| link.service.0 += 1,
        |link: &mut TicketLink| link.permit += 1,
    ] {
        let mut other = ticket.clone();
        change(&mut other.wire);
        assert!(!ticket.binds(&other));
    }
}

#[test]
fn ticket_resolution_refuses_ipv6_without_discarding_an_existing_peer() {
    let mut ticket = location_ticket();
    let peer = ticket.peer();
    ticket.record_resolution(Some(peer)).unwrap();
    let ipv6 = ironafs_rx::Peer((core::net::Ipv6Addr::LOCALHOST, 7000).into());
    assert_eq!(
        ticket.record_resolution(Some(ipv6)),
        Err(NotSentCause::Admission)
    );
    assert_eq!(ticket.resolved(), Some(peer));
    ticket.record_resolution(None).unwrap();
    assert_eq!(ticket.resolved(), None);
}
