// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Arbitration of prepared sends with internal connection state.

use ironafs_rx::{
    ConnId, EndpointGeneration, NoReplyCause, RpcError,
    machine::{CallId, Outcome, Start},
    packet::{Body, Frame, Header},
};

use ironafs_test_support::Flag;
use ironafs_time::{Clock, ClockError, ClockKind, Deadline, Waited, WallTime, Watch};
use std::sync::atomic::{AtomicBool, Ordering};

use super::*;
use crate::{
    Close, Server,
    owner::{
        listing::prepared::script,
        tests::{Site, Socket, StopOnRepeat, open, select_resend},
    },
};

pub(in crate::owner) mod send_limit;

fn begin_eligible(
    owner: &mut Owner<'_, impl Datagram>,
    site: &Site,
    connection: ConnId,
    duration_secs: u64,
    timeout_secs: u64,
) {
    owner
        .begin(site.read(connection, Server::File, Duration::from_secs(duration_secs)))
        .unwrap();
    select_resend(owner, b"read", Duration::from_secs(timeout_secs));
}

fn prepare_resend<'a, D: Datagram>(
    owner: &mut Owner<'a, D>,
    site: &Site,
    bytes: &mut [u8; PACKET_MAX],
    tick: impl FnOnce(&mut Owner<'a, D>, Stamp),
) -> (Send, Stamp) {
    site.advance(Duration::from_secs(1));
    let now = site.clock.sample().unwrap();
    tick(owner, now);
    let send = owner
        .machine
        .next_send(bytes, &mut |_| panic!("unexpected call end"))
        .unwrap();
    assert!(send.retransmission);
    (send, now)
}

#[test]
fn unbounded_resend_resolves_clock_failure_or_accounts_for_post_sample() {
    use crate::owner::calls::tests::wait_read::{SampleStep, ScriptClock};

    enum Sample {
        MissingPre,
        MissingPost,
        DoubtAndEpisodes,
    }

    for (idle, sample) in [
        (false, Sample::MissingPre),
        (false, Sample::MissingPost),
        (false, Sample::DoubtAndEpisodes),
        (true, Sample::DoubtAndEpisodes),
    ] {
        let site = Site::new();
        let clock = ScriptClock::new(&site.clock);
        let mut owner = site.owner();
        if idle {
            owner = owner
                .with_idle_service(std::sync::Arc::new(Flag::default()))
                .unwrap();
        }
        owner.clock = &clock;
        let connection = open(&mut owner, Server::File);
        begin_eligible(&mut owner, &site, connection, 20, 10);
        owner.turn();
        let mut bytes = [0; PACKET_MAX];
        let (action, now) = prepare_resend(&mut owner, &site, &mut bytes, |owner, now| {
            owner.check_clock_sample(Ok(now));
            owner.step(Input::Tick, Some(now));
        });
        let count = owner.count;
        let payload = &bytes[..action.len];
        let post = match sample {
            Sample::MissingPre | Sample::MissingPost => Err(ClockError::new(ClockKind::Boot)),
            Sample::DoubtAndEpisodes => Ok(Stamp {
                doubt: ironafs_time::Doubt {
                    boot: now.doubt.boot + 1,
                    ..now.doubt
                },
                episodes: now.episodes + 1,
                ..now
            }),
        };
        clock.push_sample(SampleStep::Override(post));
        let after = !matches!(sample, Sample::MissingPre);
        if after {
            owner.send_resend(action, payload, Some(now), Ok(()), &[]);
        } else {
            owner.send(action, payload, &[]);
        }
        assert_eq!(
            owner.outgoing_counts().request_retransmits,
            u64::from(after)
        );
        if post.is_ok() {
            assert_eq!(
                owner.acceptor.due().0,
                now.boot.checked_add(Duration::from_secs(1))
            );
            assert_eq!(owner.count, count + u64::from(idle));
            assert_eq!(
                owner.machine.resend_state(connection),
                Some(ResendState::Pending)
            );
        } else {
            assert_eq!(owner.machine.resend_state(connection), None);
            assert!(matches!(
                owner.active.as_ref().unwrap().outcome,
                Some(Outcome::Failed(
                    ironafs_rx::machine::Failure::DeadlineExceeded { clock_failed: true },
                    true
                ))
            ));
        }
    }
}

/// The machine releases DATA on acceptance. Present the same request to the
/// owner again, then deliver the refusal through the live call's cancellation.
pub(in crate::owner) fn refuse_retransmission(
    owner: &mut Owner<'_, script::Script>,
    server: Server,
) {
    let mut bytes = [0; PACKET_MAX];
    let send = owner
        .machine
        .next_send(&mut bytes, &mut |_| panic!("unexpected call end"))
        .unwrap();
    owner.send(send, &bytes[..send.len], &[]);
    assert!(owner.active.as_ref().unwrap().handed);
    match server {
        Server::File => assert!(owner.advance_count()),
        Server::Location => owner.network_changed(),
    }
    let mut pre = None;
    let (error, missing) = owner.pre_send(send, &mut pre, &[]).unwrap_err();
    assert_eq!((&error, missing), (&CallError::Stale, false));
    assert!(!owner.route_vetoed(send.call));
    owner.active.as_mut().unwrap().record_refusal(error, false);
    owner.step(Input::Cancel(send.call), pre);
    assert!(matches!(
        owner.active.as_ref().unwrap().outcome,
        Some(Outcome::Failed(_, true))
    ));
}

#[test]
fn f74_refused_callback_answer_defers_a_handed_kind_protocol_failure() {
    let site = Site::new();
    let mut owner = site.owner();
    let connection = open(&mut owner, Server::File);
    owner
        .begin_call(
            site.read(connection, Server::File, Duration::from_secs(1)),
            None,
            Some(crate::owner::kinds::KindHandOff {
                half: Duration::from_millis(500),
                fence: (owner.count, owner.period),
            }),
        )
        .unwrap();
    owner.turn();
    assert!(owner.active.as_ref().unwrap().handed);
    owner.refuse_answer(SendRefusal::Destination, site.clock.sample().unwrap());
    assert_eq!(owner.deferred_file_retirement, Some(connection));
    assert!(matches!(
        owner.active.as_ref().unwrap().outcome,
        Some(Outcome::Failed(
            ironafs_rx::machine::Failure::Cancelled,
            true
        ))
    ));
    assert!(owner.machine.is_open(connection));
    owner.settle_crossing();
    assert!(!owner.machine.is_open(connection));
}

fn read_reply(
    owner: &mut Owner<'_, impl Datagram>,
    connection: ConnId,
    request: &[u8],
    first: u8,
    flags: &[u8],
) {
    let wire = owner.links.get(&connection).copied().unwrap().wire;
    let now = owner.clock.sample().unwrap();
    let mut reply = request[..29].to_vec();
    for (index, &flag) in flags.iter().enumerate() {
        let seq = first + u8::try_from(index).unwrap();
        reply[15] = seq;
        reply[19] = 100 + seq;
        reply[21] = flag;
        owner.step(
            Input::Read {
                local: wire.local,
                peer: wire.peer,
                bytes: &reply,
            },
            Some(now),
        );
    }
}

#[test]
fn take_refuses_queued_pace_acks_on_cancel_deadline_or_clock_doubt() {
    for completion_flags in [4, 6] {
        for end in [
            None,
            Some(NoReplyCause::Cancelled),
            Some(NoReplyCause::Deadline),
            Some(NoReplyCause::ClockFailed),
        ] {
            let site = Site::new();
            let mut owner = site.owner();
            let connection = open(&mut owner, Server::File);
            let mut read = site.read(connection, Server::File, Duration::from_millis(100));
            read.reply_cap = 5;
            let cancel = std::sync::Arc::new(Flag::default());
            read.cancel = cancel.clone();
            owner.begin(read).unwrap();
            owner.turn();
            let request = owner.io.0[0].clone();
            site.advance(Duration::from_millis(99));
            read_reply(
                &mut owner,
                connection,
                &request,
                1,
                &[0, 0, 0, 0, completion_flags],
            );
            let Some(Outcome::Completed(reply)) = &owner.active.as_ref().unwrap().outcome else {
                panic!("completion must be staged before take");
            };
            assert_eq!(reply.via.received, Some(site.clock.sample().unwrap()));
            assert_eq!(owner.io.0.len(), 1);
            match end {
                None => (),
                Some(NoReplyCause::Cancelled) => cancel.fire(),
                Some(NoReplyCause::Deadline) => site.advance(Duration::from_millis(1)),
                Some(NoReplyCause::ClockFailed) => site
                    .clock
                    .regress(ClockKind::Boot, Duration::from_millis(1))
                    .unwrap(),
                _ => panic!("unexpected test cause {end:?}"),
            }
            let result = owner.take().unwrap();
            let last_ack = if completion_flags == 4 {
                (8, 6, 5, 0)
            } else {
                (1, 6, 5, 105)
            };
            let expected = if let Some(cause) = end {
                assert_eq!(
                    result.unwrap_err(),
                    CallError::Rpc(RpcError::NoReply(cause))
                );
                if completion_flags == 4 {
                    vec![last_ack]
                } else {
                    Vec::new()
                }
            } else {
                assert!(result.is_ok());
                vec![(8, 3, 2, 0), (8, 5, 4, 0), last_ack]
            };
            let acks = &owner.io.0[1..];
            assert_eq!(
                acks.len(),
                expected.len(),
                "{end:?}, flags {completion_flags}"
            );
            for (bytes, (reason, first, previous, echo)) in acks.iter().zip(expected) {
                let frame = Frame::decode(
                    bytes,
                    owner.links.get(&connection).copied().unwrap().wire.peer,
                )
                .unwrap();
                let Body::Ack(ack) = frame.decode_body(ironafs_rx::NullClass).unwrap() else {
                    panic!("expected an ACK");
                };
                assert_eq!(
                    (
                        ack.reason,
                        ack.first_packet,
                        ack.previous_packet,
                        ack.serial
                    ),
                    (reason, first, previous, echo)
                );
                assert_eq!(ack.entries, []);
            }
        }
    }
}

#[test]
fn refused_ack_cancels_with_its_stamp_and_preserves_other_live_work() {
    for matched in [true, false] {
        let site = Site::new();
        let mut owner = site.owner();
        let fs = open(&mut owner, Server::File);
        let other = open(&mut owner, Server::File);
        let short = Duration::from_secs(60);
        owner.begin(site.read(fs, Server::File, short)).unwrap();
        owner.turn();

        let mut fragment = owner.io.0[0].clone();
        fragment[21] = 2;
        let wire = owner.links.get(&fs).copied().unwrap().wire;
        let now = owner.clock.sample().unwrap();
        owner.step(
            Input::Read {
                local: wire.local,
                peer: wire.peer,
                bytes: &fragment,
            },
            Some(now),
        );
        let second = site.read(other, Server::File, Duration::from_secs(120));
        let second_start = Start {
            handle: other,
            call: CallId(90),
            request: second.bytes,
            request_cap: second.request_cap,
            reply_cap: second.reply_cap,
            deadline: second.deadline,
            timeout: None,
            keepalive: false,
        };
        owner.step(Input::Start(second_start), Some(now));

        let mut bytes = [0; PACKET_MAX];
        let ack = owner
            .machine
            .next_send(&mut bytes, &mut |_| panic!("unexpected notice"))
            .unwrap();
        assert_eq!(ack.kind, SendKind::Ack);
        let sponsor = owner.sponsor(now).unwrap();
        queue_candidate(&mut owner, now, sponsor);
        if !matched {
            owner.active.as_mut().unwrap().id = CallId(99);
        }
        site.advance(short);
        owner.send(ack, &bytes[..ack.len], &[]);
        let next = owner
            .machine
            .next_send(&mut bytes, &mut |_| panic!("unexpected notice"))
            .unwrap();
        assert_eq!((next.call, next.kind), (CallId(90), SendKind::Request));
        assert_eq!(owner.io.0.len(), 1);
        assert_eq!(
            owner.active.as_ref().unwrap().refusal().cloned(),
            matched.then(|| rpc(NotSentCause::Deadline, true))
        );
        if matched {
            assert!(owner.acceptor.ready().is_none());
            assert_eq!(owner.incoming_counts().dropped(DropReason::ReplyExpired), 0);
        }
    }
}

#[test]
fn handoff_checks_generation_and_closing_on_prepared_action() {
    for form in [
        "DATA",
        "request ACK",
        "delay ACK",
        "PING response",
        "completion ACK",
    ] {
        for kind in [Server::File, Server::Location] {
            for generation_changed in [false, true] {
                let site = Site::new();
                let mut owner = site.owner();
                let connection = open(&mut owner, kind);
                if kind == Server::Location {
                    open(&mut owner, Server::File);
                }
                owner
                    .begin(site.read(connection, kind, Duration::from_secs(120)))
                    .unwrap();
                if form != "DATA" {
                    owner.turn();
                    let mut trigger = owner.io.0[0].clone();
                    trigger[21] = match form {
                        "delay ACK" => 0,
                        "completion ACK" => 4,
                        _ => 2,
                    };
                    if form == "PING response" {
                        trigger[12..16].fill(0);
                        trigger[20] = 2;
                        trigger.resize(65, 0);
                        trigger[28..].fill(0);
                        trigger[35] = 1;
                        trigger[44] = 6;
                    }
                    let wire = owner.links.get(&connection).copied().unwrap().wire;
                    let now = owner.clock.sample().unwrap();
                    owner.step(
                        Input::Read {
                            local: wire.local,
                            peer: wire.peer,
                            bytes: &trigger,
                        },
                        Some(now),
                    );
                    if form == "delay ACK" {
                        site.advance(Duration::from_millis(100));
                        let now = owner.clock.sample().unwrap();
                        owner.step(Input::Tick, Some(now));
                    }
                }
                let before = owner.io.0.len();
                let mut bytes = [0; PACKET_MAX];
                let action = owner
                    .machine
                    .next_send(&mut bytes, &mut |_| panic!("unexpected notice"))
                    .unwrap();
                assert_eq!(
                    action.kind,
                    if form == "DATA" {
                        SendKind::Request
                    } else {
                        SendKind::Ack
                    }
                );
                if generation_changed {
                    owner.local.1 = EndpointGeneration(8);
                } else {
                    owner.enter_closing();
                }
                owner.send(action, &bytes[..action.len], &[]);
                if generation_changed || kind == Server::File {
                    assert_eq!(owner.io.0.len(), before, "{form} {kind:?}");
                    let closed = if form == "DATA" {
                        RpcError::NotSent(NotSentCause::Closed)
                    } else {
                        RpcError::NoReply(NoReplyCause::Closed)
                    };
                    assert_eq!(owner.take().unwrap().unwrap_err(), CallError::Rpc(closed));
                } else {
                    assert_eq!(owner.io.0.len(), before + 1, "{form} {kind:?}");
                }
            }
        }
    }
}

#[test]
fn staged_reply_and_publication_check_current_generation() {
    let site = Site::new();
    let mut owner = site.owner();
    let connection = open(&mut owner, Server::File);
    owner
        .begin(site.read(connection, Server::File, Duration::from_secs(120)))
        .unwrap();
    owner.turn();
    let mut reply = owner.io.0[0].clone();
    reply[21] = 4;
    let wire = owner.links.get(&connection).copied().unwrap().wire;
    let now = owner.clock.sample().unwrap();
    owner.step(
        Input::Read {
            local: wire.local,
            peer: wire.peer,
            bytes: &reply,
        },
        Some(now),
    );
    let ticket = owner.active.as_ref().unwrap().ticket.clone().unwrap();
    let cancel = owner.active.as_ref().unwrap().cancel.clone();
    owner.local.1 = EndpointGeneration(8);
    assert_eq!(
        owner.take().unwrap().unwrap_err(),
        CallError::Rpc(RpcError::NoReply(NoReplyCause::Closed)),
    );
    assert_eq!(
        owner.publish(
            [&ticket, &ticket],
            cancel.as_ref(),
            |_| panic!("premature rights"),
            ()
        ),
        Err(crate::PublishError::Refused(NotSentCause::Closed)),
    );
    assert_eq!(owner.io.0.len(), 1);
}

#[test]
fn publication_fences_the_ticket_period_even_with_the_same_count_and_link() {
    let site = Site::new();
    let mut owner = site.owner();
    let connection = open(&mut owner, Server::File);
    owner
        .begin(site.read(connection, Server::File, Duration::from_secs(20)))
        .unwrap();
    owner.turn();
    let ticket = owner.active.as_ref().unwrap().ticket.clone().unwrap();
    assert_eq!(owner.fence_ticket(&ticket), Ok(()));

    owner.period += 1;
    assert_eq!(owner.fence_ticket(&ticket), Err(crate::PublishError::Stale));
}

#[test]
fn closing_counts_cut_prefixes_until_admission_is_closed() {
    for committed in [false, true] {
        check_closing_counts_and_purges(committed);
    }
}

fn check_closing_counts_and_purges(committed: bool) {
    let site = Site::new();
    let mut owner = site.owner();
    let fs = open(&mut owner, Server::File);
    let wire = owner.links.get(&fs).copied().unwrap().wire;
    let now = owner.clock.sample().unwrap();
    // Isolate the closing purge from the notice path that ends a sponsor.
    let sponsor = Sponsor {
        key: SponsorKey {
            connection: ConnId(90),
            call: CallId(1),
            local: wire.local,
            peer: wire.peer,
        },
        accepted: Some(now.awake),
    };
    queue_candidate(&mut owner, now, sponsor);
    if committed {
        let ready = owner.acceptor.ready().unwrap();
        let Callbacks::Sponsored(rx, _) = &mut owner.acceptor else {
            panic!()
        };
        let mut bytes = [0; PACKET_MAX];
        assert!(
            rx.prepare(ready, now, Some(sponsor), &mut bytes)
                .unwrap()
                .is_some()
        );
        assert!(owner.acceptor.sent(ready, true, now.boot));
    }
    owner.enter_closing();
    assert!(matches!(owner.admission, Admission::Closing(_)));
    owner.before_drop(Some(&Packet::new(&[0; 20], true)));
    assert_eq!(
        owner.suspect_count(),
        1,
        "cut prefix counted during Closing"
    );
    owner.before_drop(Some(&Packet::new(&[0; 20], false)));
    assert_eq!(owner.suspect_count(), 2);
    assert_eq!(owner.acceptor.ready().is_some(), !committed);
    assert!(owner.acceptor.due().1.is_some());
    owner.finish_close();
    owner.before_drop(Some(&Packet::new(&[0; 20], true)));
    assert_eq!(owner.suspect_count(), 2);
    let reopened = open(&mut owner, Server::File);
    assert_ne!(fs, reopened);
    assert!(matches!(owner.admission, Admission::Open));
    assert_eq!(
        (owner.acceptor.ready(), owner.acceptor.due()),
        (None, (None, None)),
        "closed period's incoming state survived reopening"
    );
}

#[track_caller]
fn queue_candidate(owner: &mut Owner<'_, impl Datagram>, now: Stamp, sponsor: Sponsor) {
    use ironafs_rx::acceptor::{Acceptor, Procedure, Request};

    const PROCEDURES: &[Procedure<'_>] = &[Procedure {
        request: Request::Exact(b"read"),
        reply: &[],
        identity: false,
    }];
    let mut rx = Acceptor::new(ServiceId(1), PROCEDURES).unwrap();
    let mut bytes = [0; 32];
    bytes[3] = 7;
    bytes[7] = 8;
    bytes[11] = 1;
    bytes[15] = 1;
    bytes[19] = 1;
    bytes[20] = 1;
    bytes[21] = 5;
    bytes[27] = 1;
    bytes[28..].copy_from_slice(b"read");
    let frame = Frame::decode_routed(&bytes, sponsor.key.peer).unwrap();
    rx.read(sponsor.key.local, frame, now, &[sponsor]).unwrap();
    owner.acceptor = Callbacks::Sponsored(rx, PROCEDURES);
    assert!(owner.acceptor.ready().is_some());
}

#[test]
fn exhausting_the_suspect_count_drops_the_read_and_latches_the_fence() {
    let site = Site::new();
    let mut owner = site.owner();
    let fs = open(&mut owner, Server::File);
    let wire = owner.links.get(&fs).copied().unwrap().wire;
    owner.count = u64::MAX;
    let mut bytes = [0; PACKET_MAX];
    let len = ironafs_rx::packet::encode_request(
        ironafs_rx::packet::SendHeader {
            epoch: 7,
            connection: 8,
            call: 1,
            serial: 1,
            service: ServiceId(2),
        },
        b"read",
        &mut bytes,
    )
    .unwrap();
    owner.io.2 = bytes[..len].to_vec();
    owner.io.1 = Some(Received {
        len,
        cut: false,
        local: wire.local,
        peer: wire.peer,
    });
    assert!(!owner.turn());
    assert_eq!(owner.suspect_count(), u64::MAX);
    assert_eq!(owner.incoming_counts().dropped(DropReason::NoService), 0);
    assert_eq!(
        owner
            .incoming_counts()
            .source(wire.peer.0.ip())
            .unwrap()
            .unmatched,
        1
    );
    assert!(matches!(owner.admission, Admission::Closing(_)));
    assert!(!owner.machine.is_open(fs));
    assert!(owner.veto);
}

/// Fails every sample after the first.
struct FailsSecond<'a>(&'a dyn Clock, AtomicBool);

impl Clock for FailsSecond<'_> {
    fn boot(&self) -> Result<BootInstant, ClockError> {
        self.0.boot()
    }
    fn awake(&self) -> Result<AwakeInstant, ClockError> {
        self.0.awake()
    }
    fn wall(&self) -> Result<WallTime, ClockError> {
        self.0.wall()
    }
    fn sample(&self) -> Result<Stamp, ClockError> {
        if self.1.swap(true, Ordering::Relaxed) {
            return Err(ClockError::new(ClockKind::Boot));
        }
        self.0.sample()
    }
    fn wait(&self, signal: &dyn Watch, deadline: &Deadline, cancel: &dyn Watch) -> Waited {
        self.0.wait(signal, deadline, cancel)
    }
}

#[test]
fn failed_closing_entry_after_an_exhausted_count_faults_the_acceptor() {
    let site = Site::new();
    let mut owner = site.owner();
    let fs = open(&mut owner, Server::File);
    let wire = owner.links.get(&fs).copied().unwrap().wire;
    // With no connection left, only the closing entry can report the fault.
    owner.close(Close::Connection(fs));
    let good = owner.clock;
    let clock = FailsSecond(good, AtomicBool::new(false));
    let mut sampled_owner = owner;
    sampled_owner.clock = &clock;
    sampled_owner.count = u64::MAX;
    sampled_owner.io.1 = Some(Received {
        len: 20,
        cut: true,
        local: wire.local,
        peer: wire.peer,
    });
    assert_eq!(sampled_owner.receive(None), Ok(Io::Accepted(())));
    assert!(matches!(sampled_owner.admission, Admission::Closing(None)));
    sampled_owner.clock = good;
    let now = sampled_owner.observe().unwrap();
    assert_eq!(
        sampled_owner.acceptor.due().0,
        now.boot.checked_add(Duration::from_secs(1))
    );
}

#[test]
fn an_exhausted_count_outranks_the_end_of_a_call_at_the_same_read() {
    for failed in [false, true] {
        let site = Site::new();
        let mut owner = site.owner();
        let broken = FailsSecond(owner.clock, AtomicBool::new(true));
        let fs = open(&mut owner, Server::File);
        let end = Duration::from_secs(1);
        owner.begin(site.read(fs, Server::File, end)).unwrap();
        owner.turn();
        let wire = owner.links.get(&fs).copied().unwrap().wire;
        let call = owner.active.as_ref().unwrap();
        let sponsor = Sponsor {
            key: SponsorKey {
                connection: fs,
                call: call.id,
                local: wire.local,
                peer: wire.peer,
            },
            accepted: call.accepted,
        };
        let now = owner.clock.sample().unwrap();
        queue_candidate(&mut owner, now, sponsor);
        let mut sampled_owner = owner;
        if failed {
            sampled_owner.clock = &broken;
        } else {
            site.advance(end);
        }
        sampled_owner.count = u64::MAX;
        sampled_owner.io.1 = Some(Received {
            len: 20,
            cut: true,
            local: wire.local,
            peer: wire.peer,
        });
        assert_eq!(sampled_owner.receive(None).is_err(), failed);
        assert_eq!(sampled_owner.acceptor_reply_refused(), 1, "failed={failed}");
        assert_eq!(
            sampled_owner.take().unwrap().unwrap_err(),
            CallError::Rpc(RpcError::NoReply(NoReplyCause::Closed)),
            "failed={failed}"
        );
    }
}

#[test]
fn a_retired_connection_refuses_only_a_reply_that_is_still_in_time() {
    for (seconds, refused, expired) in [(59, 1, 0), (60, 0, 1)] {
        let site = Site::new();
        let mut owner = site.owner();
        let fs = open(&mut owner, Server::File);
        let wire = owner.links.get(&fs).copied().unwrap().wire;
        let now = owner.clock.sample().unwrap();
        let sponsor = Sponsor {
            key: SponsorKey {
                connection: fs,
                call: CallId(1),
                local: wire.local,
                peer: wire.peer,
            },
            accepted: Some(now.awake),
        };
        queue_candidate(&mut owner, now, sponsor);
        site.advance(Duration::from_secs(seconds));
        owner.close(Close::Connection(fs));
        assert_eq!(owner.acceptor_reply_refused(), refused, "{seconds} s");
        assert_eq!(
            owner.incoming_counts().dropped(DropReason::ReplyExpired),
            expired,
            "{seconds} s"
        );
        assert!(owner.acceptor.ready().is_none());
    }
}

#[test]
fn a_failed_finish_sample_faults_the_acceptor() {
    let site = Site::new();
    let mut owner = site.owner();
    open(&mut owner, Server::File);
    // The entry retires the only connection, so nothing else can report it.
    owner.close(Close::ServiceLost);
    let good = owner.clock;
    let clock = FailsSecond(good, AtomicBool::new(true));
    let mut sampled_owner = owner;
    sampled_owner.clock = &clock;
    sampled_owner.finish_close();
    assert!(sampled_owner.veto);
    sampled_owner.clock = good;
    let now = sampled_owner.observe().unwrap();
    assert_eq!(
        sampled_owner.acceptor.due().0,
        now.boot.checked_add(Duration::from_secs(1))
    );
}

#[test]
fn the_earliest_due_time_in_either_role_is_used() {
    let site = Site::new();
    let mut owner = site.owner();
    let fs = open(&mut owner, Server::File);
    owner
        .begin(site.read(fs, Server::File, Duration::from_secs(120)))
        .unwrap();
    owner.turn();
    site.advance(Duration::from_secs(1));
    let now = owner.clock.sample().unwrap();
    let sponsor = owner.sponsor(now).unwrap();
    queue_candidate(&mut owner, now, sponsor);
    assert!(owner.machine.due().1 < owner.acceptor.due().1);
    assert_eq!(owner.due().1, owner.machine.due().1);

    owner.acceptor.tick(None).unwrap();
    owner.acceptor.tick(Some(now)).unwrap();
    assert!(owner.acceptor.due().0 < owner.machine.due().0);
    assert_eq!(owner.due().0, owner.acceptor.due().0);
}

#[test]
fn a_sponsor_is_ineligible_as_soon_as_its_cancel_fires() {
    let site = Site::new();
    let mut owner = site.owner();
    let fs = open(&mut owner, Server::File);
    let cancel = std::sync::Arc::new(ironafs_test_support::Flag::default());
    let mut read = site.read(fs, Server::File, Duration::from_secs(120));
    read.cancel = cancel.clone();
    owner.begin(read).unwrap();
    owner.turn();
    let now = owner.clock.sample().unwrap();
    assert!(owner.sponsor(now).is_some());
    cancel.fire();
    assert!(owner.sponsor(now).is_none());
}

#[test]
fn count_exhaustion_stops_the_first_drain_at_that_receive() {
    for failed in [false, true] {
        let site = Site::new();
        let mut owner = site.owner();
        let fs = open(&mut owner, Server::File);
        let deadline = site.read(fs, Server::File, Duration::from_secs(1)).deadline;
        let wire = owner.links.get(&fs).copied().unwrap().wire;
        let clock = FailsSecond(owner.clock, AtomicBool::new(false));
        let mut sampled_owner = owner;
        if failed {
            sampled_owner.clock = &clock;
        }
        sampled_owner.count = u64::MAX;
        sampled_owner.io.1 = Some(Received {
            len: 20,
            cut: true,
            local: wire.local,
            peer: wire.peer,
        });
        assert_eq!(
            sampled_owner.drain(&[], &ironafs_test_support::Flag::default(), Some(deadline)),
            Err(crate::PublishError::Refused(NotSentCause::Closed))
        );
        assert!(sampled_owner.veto);
        assert_eq!(sampled_owner.io.3, 1, "clock failed: {failed}");
    }
}

fn ready_callback(site: &Site) -> (Owner<'_, Socket>, ConnId) {
    let mut owner = site.owner();
    let fs = open(&mut owner, Server::File);
    owner
        .begin(site.read(fs, Server::File, Duration::from_secs(120)))
        .unwrap();
    owner.turn();
    let now = owner.clock.sample().unwrap();
    let sponsor = owner.sponsor(now).unwrap();
    queue_candidate(&mut owner, now, sponsor);
    (owner, fs)
}

#[test]
fn a_disallowed_endpoint_cannot_sponsor_a_ready_callback_reply() {
    for allowed in [true, false] {
        let site = Site::new();
        let (mut owner, _) = ready_callback(&site);
        if !allowed {
            owner = owner.with_allowed_endpoints(&[]);
        }
        owner.answer();
        assert_eq!(owner.io.0.len(), if allowed { 2 } else { 1 });
        assert_eq!(owner.acceptor_reply_refused(), u64::from(!allowed));
    }
}

#[test]
fn f74_f78_deferred_retirement_refuses_a_ready_callback_reply() {
    for deferred in [false, true] {
        let site = Site::new();
        let (mut owner, fs) = ready_callback(&site);
        if deferred {
            owner.test_defer_file_retirement(Some(fs));
        }
        owner.answer();
        assert_eq!(owner.io.0.len(), if deferred { 1 } else { 2 });
        assert_eq!(owner.acceptor_reply_refused(), u64::from(deferred));
        assert!(owner.test_link_is_open(fs));
        owner.settle_crossing();
        assert!(!owner.test_has_deferred_retirement());
        assert_eq!(owner.test_link_is_open(fs), !deferred);
    }
}

#[test]
fn deferred_retirement_refuses_a_new_idle_callback() {
    for deferred in [false, true] {
        let (time, draw, cell, socket) = (
            script::Time::new(),
            script::Draw::new(),
            script::cell(),
            script::Script::default(),
        );
        let mut owner = script::owner(&time, &draw, &cell, socket.clone())
            .with_idle_service(std::sync::Arc::new(Flag::default()))
            .unwrap();
        let fs = script::open(&mut owner, Server::File);
        owner
            .begin(script::call(fs, time.deadline(), None))
            .unwrap();
        owner.turn();
        if deferred {
            owner.defer_kind_failure(
                owner.links.get(&fs).copied().unwrap(),
                crate::owner::kinds::KindFailure::Silence,
                Some(time.sample().unwrap()),
            );
        }
        socket.read(script::callback(1));
        assert_eq!(owner.receive(None), Ok(Io::Accepted(())));
        assert!(owner.machine.is_open(fs));
        assert_eq!(owner.acceptor.ready().is_some(), !deferred);
    }
}

#[test]
fn clock_gap_skips_a_handed_request_but_checks_an_unsent_one() {
    let site = Site::new();
    let mut owner = site
        .owner()
        .with_idle_service(std::sync::Arc::new(Flag::default()))
        .unwrap();
    let connection = open(&mut owner, Server::File);
    owner
        .begin(site.read(connection, Server::File, Duration::from_secs(10)))
        .unwrap();
    let mut bytes = [0; PACKET_MAX];
    let action = owner
        .machine
        .next_send(&mut bytes, &mut |_| panic!("unexpected notice"))
        .unwrap();
    assert_eq!(
        owner.pre_send(action, &mut None, &[]),
        Err((
            CallError::Rpc(RpcError::NotSent(NotSentCause::SocketGap)),
            false
        ))
    );
    owner.active.as_mut().unwrap().handed = true;
    assert_eq!(owner.pre_send(action, &mut None, &[]), Ok(()));
}

#[test]
fn f92_claim_requires_fresh_empty_even_with_uncrossed_count() {
    let site = Site::new();
    let mut owner = site
        .owner()
        .with_idle_service(std::sync::Arc::new(Flag::default()))
        .unwrap();
    let connection = open(&mut owner, Server::File);
    owner
        .begin(site.read(connection, Server::File, Duration::from_secs(10)))
        .unwrap();
    owner.turn();
    let now = site.clock.sample().unwrap();
    let tickets = [owner.make_ticket(owner.active.as_ref().unwrap()).unwrap()];
    assert_eq!(owner.claim_evidence(&tickets, now), Ok(()));
    site.advance(Duration::from_secs(1));
    let later = site.clock.sample().unwrap();
    assert_eq!(
        owner.claim_evidence(&tickets, later),
        Err(crate::PublishError::Stale)
    );
    assert_eq!(owner.claim_evidence(&[], later), Ok(()));
}

#[test]
fn read_gate_drains_partial_and_full_carried_batches_before_reading() {
    use crate::owner::listing::prepared::script;
    for carried in [17, READ_BATCH] {
        let (time, draw, cell, socket) = (
            script::Time::new(),
            script::Draw::new(),
            script::cell(),
            script::Script::default(),
        );
        let mut owner = script::owner(&time, &draw, &cell, socket.clone())
            .with_idle_service(std::sync::Arc::new(Flag::default()))
            .unwrap();
        let fs = script::open(&mut owner, Server::File);
        owner
            .begin(script::call(fs, time.deadline(), None))
            .unwrap();
        owner.turn();
        socket.read(script::feedback(1).0);
        for _ in 1..carried {
            socket.read(script::reply(7, b"unmatched"));
        }
        for _ in 0..carried {
            assert_eq!(owner.receive(None), Ok(Io::Accepted(())));
        }
        time.advance(Duration::from_secs(1));
        let observed = socket.clone();
        socket.during_next_read(move || {
            assert_eq!(
                observed.writes(),
                [script::request(1, 1), script::feedback(1).1]
            );
        });
        for _ in 0..READ_BATCH * 2 {
            socket.read(script::reply(7, b"unmatched"));
        }
        let mut last = script::reply(1, b"done");
        last[15] = 2;
        socket.read(last);
        socket.would_block();
        owner.turn();
        assert_eq!(socket.unread(), 1);
        assert_eq!(socket.writes().len(), 3);
    }
}

#[test]
fn read_gate_completion_ack_skips_cancel_deadline_doubt_and_gap() {
    use crate::owner::listing::prepared::script;
    use std::sync::Arc;
    for cause in ["cancel", "late", "doubt"] {
        let (time, draw, cell, socket) = (
            script::Time::new(),
            script::Draw::new(),
            script::cell(),
            script::Script::default(),
        );
        let mut owner = script::owner(&time, &draw, &cell, socket.clone())
            .with_idle_service(Arc::new(Flag::default()))
            .unwrap();
        let fs = script::open(&mut owner, Server::File);
        let cancel = Arc::new(Flag::default());
        let mut read = script::call(fs, time.deadline_in(Duration::from_secs(1)), None);
        read.cancel = cancel.clone();
        owner.begin(read).unwrap();
        owner.turn();
        time.advance(Duration::from_millis(50));
        socket.read(script::reply(1, b"done"));
        assert_eq!(owner.receive(None), Ok(Io::Accepted(())));
        assert!(owner.active.as_ref().unwrap().outcome.is_some());
        match cause {
            "late" => time.advance(Duration::from_secs(1)),
            "doubt" => time.regress(Duration::from_millis(1)),
            _ => cancel.fire(),
        }
        owner.turn();
        assert_eq!(
            socket.writes(),
            [script::request(1, 1), script::completion(1, 2)],
            "{cause}"
        );
        assert!(matches!(owner.take(), Some(Err(_))), "{cause}");
    }
}

#[test]
fn a33_queued_reply_rechecks_the_connection_time_and_stop() {
    use crate::owner::{kinds::KindFailure, listing::prepared::script};
    use std::sync::Arc;
    for case in [
        "end", "retire", "defer", "close", "suspend", "doubt", "fault", "signal",
    ] {
        let (time, draw, cell, socket) = (
            script::Time::new(),
            script::Draw::new(),
            script::cell(),
            script::Script::default(),
        );
        let stop = Arc::new(Flag::default());
        let mut owner = script::owner(&time, &draw, &cell, socket.clone())
            .with_idle_service(stop.clone())
            .unwrap();
        let fs = script::open(&mut owner, Server::File);
        owner
            .begin(script::call(fs, time.deadline(), None))
            .unwrap();
        owner.turn();
        socket.read(script::callback(1));
        assert_eq!(owner.receive(None), Ok(Io::Accepted(())));
        assert!(owner.acceptor.ready().is_some());
        match case {
            "end" => {
                socket.read(script::reply(1, b"done"));
                assert_eq!(owner.receive(None), Ok(Io::Accepted(())));
                assert!(owner.take().unwrap().is_ok());
            }
            "retire" => owner.close(Close::Connection(fs)),
            "defer" => {
                let now = time.sample().unwrap();
                owner.defer_kind_failure(
                    owner.links.get(&fs).copied().unwrap(),
                    KindFailure::Silence,
                    Some(now),
                );
                assert!(owner.idle_connection().is_none());
            }
            "close" => owner.close(Close::Shutdown),
            "suspend" => time.suspend(Duration::from_secs(3)),
            "doubt" => {
                time.advance(Duration::from_millis(10));
                time.regress(Duration::from_millis(5));
            }
            "fault" => time.samples([None]),
            _ => stop.fire(),
        }
        owner.answer();
        if case == "end" {
            assert_eq!(
                socket.writes(),
                [
                    script::request(1, 1),
                    script::completion(1, 2),
                    script::answer(1)
                ]
            );
        } else {
            assert_eq!(socket.writes(), [script::request(1, 1)], "{case}");
        }
        if case == "fault" {
            assert_eq!(owner.stopped(), Some(crate::OwnerStop::ClockFailed));
        }
        owner.close(Close::Shutdown);
        owner.finish_close();
        assert!(owner.acceptor.ready().is_none());
    }
}

#[test]
fn stopped_repeat_keeps_the_first_error_without_a_send_limit() {
    use crate::owner::listing::prepared::script;
    use std::sync::Arc;
    let (time, draw, cell, socket) = (
        Arc::new(script::Time::new()),
        script::Draw::new(),
        script::cell(),
        script::Script::default(),
    );
    let stop = Arc::new(StopOnRepeat::default());
    let mut owner = script::owner(&time, &draw, &cell, socket.clone())
        .with_idle_service(stop.clone())
        .unwrap();
    let fs = script::open(&mut owner, Server::File);
    owner
        .begin(script::call(fs, time.deadline(), None))
        .unwrap();
    let clock = time.clone();
    socket.after_next_send(move || {
        clock.advance(Duration::from_secs(1));
        stop.arm();
    });
    socket.send_result(Io::Error(std::io::ErrorKind::Interrupted));
    owner.turn();
    assert_eq!(socket.writes(), [script::request(1, 1)]);
    let active = owner.active.as_ref().unwrap();
    assert!(active.handed);
    assert!(active.ticket.is_some());
    assert_eq!(owner.stopped(), Some(crate::OwnerStop::Signal));
    assert_eq!(owner.suspect_count(), 2);
    assert_eq!(owner.socket_hints(), 1);
    assert!(matches!(
        owner.take(),
        Some(Err(CallError::Rpc(RpcError::NoReply(_))))
    ));
}

#[test]
fn f96a_clock_fault_ends_both_rx_roles_before_closing() {
    use crate::owner::listing::prepared::script;

    let (time, draw, cell, socket) = (
        script::Time::new(),
        script::Draw::new(),
        script::cell(),
        script::Script::default(),
    );
    let mut owner = script::owner(&time, &draw, &cell, socket.clone())
        .with_idle_service(std::sync::Arc::new(Flag::default()))
        .unwrap();
    let file = script::open(&mut owner, Server::File);
    owner
        .begin(script::call(file, time.deadline(), None))
        .unwrap();
    owner.turn();
    socket.read(script::callback(1));
    assert_eq!(owner.receive(None), Ok(Io::Accepted(())));
    assert!(owner.acceptor.ready().is_some());
    assert!(owner.is_live_handed_call());

    let before = time.sample().unwrap();
    time.samples([None]);
    assert!(matches!(owner.sample(), Err(NotSentCause::ClockFailed)));
    assert_eq!(owner.stopped(), Some(crate::OwnerStop::ClockFailed));
    assert!(
        owner.acceptor.ready().is_none(),
        "incoming role did not see the fault"
    );
    let outcome = owner.active.as_ref().and_then(|call| call.outcome.as_ref());
    assert!(
        matches!(
            outcome,
            Some(ironafs_rx::machine::Outcome::Failed(
                ironafs_rx::machine::Failure::Fenced,
                true,
            ))
        ),
        "outgoing role did not see the fault: {outcome:?}"
    );
    // The owner reports its terminal fence for the outgoing result. A
    // recovered sample tests the incoming role's fault state before the
    // subsequent Closing purge can hide a missing fault notification.
    owner.acceptor.tick(Some(before)).unwrap();
    assert_eq!(
        owner.acceptor.due().0,
        before.boot.checked_add(Duration::from_secs(1))
    );
    assert_eq!(socket.writes(), [script::request(1, 1)]);
}

#[test]
fn a33_boot_expiry_survives_a_fresh_empty_receive_after_suspend() {
    use crate::owner::listing::prepared::script;
    let (time, draw, cell, socket) = (
        script::Time::new(),
        script::Draw::new(),
        script::cell(),
        script::Script::default(),
    );
    let mut owner = script::owner(&time, &draw, &cell, socket.clone())
        .with_idle_service(std::sync::Arc::new(Flag::default()))
        .unwrap();
    let fs = script::open(&mut owner, Server::File);
    owner
        .begin(script::call(fs, time.deadline(), None))
        .unwrap();
    owner.turn();
    socket.read(script::callback(1));
    assert_eq!(owner.receive(None), Ok(Io::Accepted(())));
    assert!(owner.acceptor.ready().is_some());

    time.suspend(Duration::from_secs(60));
    assert_eq!(owner.receive(None), Ok(Io::WouldBlock));
    assert!(owner.ready_at(time.sample().unwrap()));
    assert!(owner.acceptor.ready().is_some());
    owner.answer();
    assert_eq!(socket.writes(), [script::request(1, 1)]);
    assert!(owner.acceptor.ready().is_none());
}

#[test]
fn constructor_and_sponsored_answer_start_doubt_recovery_at_the_observation() {
    use crate::owner::listing::prepared::script;
    use std::sync::Arc;

    for sponsored in [false, true] {
        let (time, draw, cell, socket) = (
            Arc::new(script::Time::new()),
            script::Draw::new(),
            script::cell(),
            script::Script::default(),
        );
        time.advance(Duration::from_secs(10));
        let mut owner = script::owner(&time, &draw, &cell, socket.clone());
        if !sponsored {
            owner = owner.with_idle_service(Arc::new(Flag::default())).unwrap();
        }
        let fs = script::open(&mut owner, Server::File);
        let deadline = time.deadline_on(ClockKind::Awake, Duration::from_secs(20));
        owner.begin(script::call(fs, deadline, None)).unwrap();
        owner.turn();

        if sponsored {
            socket.read(script::callback(1));
            assert_eq!(owner.receive(None), Ok(Io::Accepted(())));
            assert!(owner.acceptor.ready().is_some());
            let clock = time.clone();
            socket.after_next_send(move || clock.regress(Duration::from_secs(1)));
            owner.answer();
            assert_eq!(socket.writes().last(), Some(&script::answer(1)));
        } else {
            let arrival = time.sample().unwrap();
            time.regress(Duration::from_secs(1));
            assert!(
                owner
                    .deadline_from_arrival(ClockKind::Awake, arrival, Duration::from_millis(1))
                    .unwrap()
                    .0
                    .is_some()
            );
        }
        assert_eq!(
            owner.acceptor.due().0,
            Some(BootInstant::from_nanos(10_000_000_000)),
            "{sponsored}"
        );
        time.advance(Duration::from_millis(1_100));
        let before = socket.writes().len();
        let mut question = script::callback(1);
        question[11] = 2;
        socket.read(question);
        owner.turn();
        owner.turn();
        assert!(
            socket.writes()[before..]
                .iter()
                .any(|bytes| bytes[20..22] == [1, 4]),
            "{sponsored}"
        );
    }
}

#[test]
fn live_poll_waits_with_a_queued_answer_and_stale_evidence() {
    use crate::owner::listing::prepared::script;
    use std::sync::Arc;

    let (time, draw, cell, socket) = (
        script::Time::new(),
        script::Draw::new(),
        script::cell(),
        script::Script::default(),
    );
    let mut owner = script::owner(&time, &draw, &cell, socket.clone())
        .with_idle_service(Arc::new(Flag::default()))
        .unwrap();
    let fs = script::open(&mut owner, Server::File);
    owner
        .begin(script::call(fs, time.deadline(), None))
        .unwrap();
    owner.turn();
    time.advance(Duration::from_secs(1));
    socket.read(script::callback(1));
    assert_eq!(owner.receive(None), Ok(Io::Accepted(())));
    assert!(owner.acceptor.ready().is_some());
    for _ in 0..DRAIN_LIMIT {
        socket.receive_error(std::io::ErrorKind::Interrupted);
    }

    assert!(owner.turn());
    assert!(owner.acceptor.ready().is_some());
    assert_eq!(owner.poll(&Flag::default(), &[]), Ok(()));
    assert_eq!(time.last_wait_kind(), Some(ClockKind::Awake));
}

#[test]
fn received_prefix_exhausts_count_before_doubt_purges_a_queued_answer() {
    use crate::owner::listing::prepared::script;
    use std::sync::Arc;

    let (time, draw, cell, socket) = (
        Arc::new(script::Time::new()),
        script::Draw::new(),
        script::cell(),
        script::Script::default(),
    );
    let mut owner = script::owner(&time, &draw, &cell, socket.clone())
        .with_idle_service(Arc::new(Flag::default()))
        .unwrap();
    let fs = script::open(&mut owner, Server::File);
    owner.turn();
    script::ticket(&mut owner, &socket, fs, 1, time.deadline(), None);
    time.advance(Duration::from_millis(2));
    socket.read(script::callback(1));
    assert_eq!(owner.receive(None), Ok(Io::Accepted(())));
    let queued = owner.acceptor.ready().unwrap();
    owner.count = u64::MAX - 1;
    socket.read(script::callback(2));
    let clock = time.clone();
    socket.during_next_read(move || clock.regress(Duration::from_millis(1)));

    assert_eq!(owner.receive(None), Err(NotSentCause::Closed));
    assert_eq!(owner.stopped(), Some(crate::OwnerStop::CountExhausted));
    assert_eq!(owner.acceptor.ready(), Some(queued));
}

#[test]
fn failed_ack_post_sample_faults_before_the_brackets_due_work() {
    let site = Site::new();
    let clock = FailsSecond(&site.clock, AtomicBool::new(false));
    let (mut owner, fs) = ready_callback(&site);

    // Keep the callback independent of the ACK call's own cancellation.
    let now = site.clock.sample().unwrap();
    let mut sponsor = owner.sponsor(now).unwrap();
    sponsor.key.connection = ConnId(90);
    queue_candidate(&mut owner, now, sponsor);
    // The callback is due at the guard, while the ACK call is still live.
    site.advance(Duration::from_millis(1));
    let request = owner.io.0[0].clone();
    read_reply(&mut owner, fs, &request, 1, &[2]);
    site.advance(Duration::from_millis(59_999));
    owner.clock = &clock;

    owner.drain_sends(&[]);
    assert_eq!(owner.io.0.len(), 2);
    assert!(owner.acceptor.ready().is_none());
    assert_eq!(owner.incoming_counts().dropped(DropReason::ReplyExpired), 0);
}

#[test]
fn blocked_send_regression_starts_callback_recovery_at_its_post_stamp() {
    use crate::owner::listing::prepared::script;
    use std::sync::Arc;

    let (time, draw, cell, socket) = (
        Arc::new(script::Time::new()),
        script::Draw::new(),
        script::cell(),
        script::Script::default(),
    );
    time.advance(Duration::from_secs(10));
    let mut owner = script::owner(&time, &draw, &cell, socket.clone());
    let fs = script::open(&mut owner, Server::File);
    owner
        .begin(script::call(fs, time.deadline(), None))
        .unwrap();
    let clock = time.clone();
    socket.send_result(Io::WouldBlock);
    socket.after_next_send(move || clock.regress(Duration::from_secs(1)));
    owner.turn();

    // Delay the next sample until after recovery from the 9 s post stamp.
    // Recovery starting at this sample would leave the callback refused.
    time.advance(Duration::from_millis(1_100));
    assert_eq!(
        owner.take().unwrap().unwrap_err(),
        rpc(NotSentCause::ClockFailed, false)
    );
    owner
        .begin(script::call(fs, time.deadline(), None))
        .unwrap();
    owner.turn();
    socket.read(script::callback(1));
    owner.turn();
    owner.turn();
    assert_eq!(socket.writes().last(), Some(&script::answer(1)));
}

#[test]
fn idle_blocked_data_awake_regression_faults_before_a_retry_is_drawn() {
    use crate::owner::listing::prepared::script;
    use std::sync::Arc;

    let site = Arc::new(Site::new());
    site.advance(Duration::from_secs(10));
    let socket = script::Script::default();
    let mut owner = site
        .owner_with(socket.clone())
        .with_idle_service(Arc::new(Flag::default()))
        .unwrap();
    let fs = script::open(&mut owner, Server::File);
    let arrival = owner.sample().unwrap();
    let (deadline, _) = owner
        .deadline_from_arrival(ClockKind::Awake, arrival, Duration::from_secs(20))
        .unwrap();
    owner
        .begin(script::call(fs, deadline.unwrap(), None))
        .unwrap();
    let clock = site.clone();
    socket.send_result(Io::WouldBlock);
    socket.after_next_send(move || {
        clock
            .clock
            .regress(ClockKind::Awake, Duration::from_secs(1))
            .unwrap();
    });

    owner.turn();
    assert_eq!(socket.writes().len(), 1);
    assert_eq!(socket.accepted(), 0);
    assert_eq!(owner.outgoing_counts().late, 0);
    assert_eq!(
        owner.take().unwrap().unwrap_err(),
        rpc(NotSentCause::ClockFailed, false)
    );
    assert_eq!(owner.stopped(), Some(crate::OwnerStop::ClockFailed));
    assert_eq!(
        owner.acceptor.due().0,
        Some(BootInstant::from_nanos(11_000_000_000))
    );
}

fn queue_idle_answer(
    owner: &mut Owner<'_, script::Script>,
    time: &script::Time,
    socket: &script::Script,
) -> ConnId {
    let fs = script::open(owner, Server::File);
    owner.turn();
    script::ticket(owner, socket, fs, 1, time.deadline(), None);
    time.advance(Duration::from_millis(2));
    socket.read(script::callback(1));
    assert_eq!(owner.receive(None), Ok(Io::Accepted(())));
    assert_eq!(owner.receive(None), Ok(Io::WouldBlock));
    assert!(owner.acceptor.ready().is_some());
    fs
}

#[test]
fn empty_receive_applies_boot_doubt_before_returning() {
    use std::sync::Arc;

    let (time, draw, cell, socket) = (
        Arc::new(script::Time::new()),
        script::Draw::new(),
        script::cell(),
        script::Script::default(),
    );
    let mut owner = script::idle_owner(&time, &draw, &cell, socket.clone());
    queue_idle_answer(&mut owner, &time, &socket);
    let clock = time.clone();
    socket.during_next_read(move || clock.regress(Duration::from_millis(1)));

    assert_eq!(owner.receive(None), Ok(Io::WouldBlock));
    assert_eq!(owner.acceptor.ready(), None);
    let recovery = time.boot().unwrap().checked_add(Duration::from_secs(1));
    assert_eq!(owner.acceptor.due().0, recovery);
    assert_eq!(
        socket.writes(),
        [script::request(1, 1), script::completion(1, 2)]
    );
}

#[test]
fn idle_completion_ack_clock_fault_reports_the_stored_refusal() {
    use std::sync::Arc;

    let verdicts = [false, true].map(|post| {
        let (time, draw, cell, socket) = (
            Arc::new(script::Time::new()),
            script::Draw::new(),
            script::cell(),
            script::Script::default(),
        );
        let mut owner = script::idle_owner(&time, &draw, &cell, socket.clone());
        let fs = script::open(&mut owner, Server::File);
        owner
            .begin(script::call(fs, time.deadline(), None))
            .unwrap();
        owner.turn();
        socket.read(script::reply(1, b"complete"));
        assert_eq!(owner.receive(None), Ok(Io::Accepted(())));
        assert!(matches!(
            owner.active.as_ref().unwrap().outcome,
            Some(Outcome::Completed(_))
        ));

        if post {
            let clock = time.clone();
            socket.after_next_send(move || clock.samples([None]));
        } else {
            time.samples([None]);
        }
        let error = owner.take().unwrap().unwrap_err();
        assert_eq!(owner.stopped(), Some(crate::OwnerStop::ClockFailed));
        let mut expected = vec![script::request(1, 1)];
        if post {
            expected.push(script::completion(1, 2));
        }
        assert_eq!(socket.writes(), expected);
        error
    });
    let clock_failed = CallError::Rpc(RpcError::NoReply(NoReplyCause::ClockFailed));
    assert_eq!(verdicts, [clock_failed.clone(), clock_failed]);
}

#[test]
fn idle_accepted_data_latches_the_fault_before_staging_a_queued_answers_discard() {
    use std::sync::Arc;

    let (time, draw, cell, socket) = (
        Arc::new(script::Time::new()),
        script::Draw::new(),
        script::cell(),
        script::Script::default(),
    );
    let mut owner = script::idle_owner(&time, &draw, &cell, socket.clone());
    let fs = queue_idle_answer(&mut owner, &time, &socket);
    let count = owner.suspect_count();
    let accepted = socket.accepted();

    owner
        .begin(script::call(fs, time.deadline(), None))
        .unwrap();
    let clock = time.clone();
    socket.after_next_send(move || clock.samples([None]));
    owner.turn();

    assert_eq!(socket.accepted(), accepted + 1);
    assert_eq!(owner.stopped(), Some(crate::OwnerStop::ClockFailed));
    assert_eq!(owner.suspect_count(), count + 2);
    assert_eq!(owner.acceptor.ready(), None);
    // Staging checks the terminal fence before it discards the queued answer.
    assert!(matches!(
        owner.active.as_ref().unwrap().outcome,
        Some(Outcome::Failed(ironafs_rx::machine::Failure::Fenced, true))
    ));
    assert_eq!(
        owner.take().unwrap().unwrap_err(),
        rpc(NotSentCause::Deadline, true)
    );
}

#[test]
fn idle_failed_start_with_a_new_stop_leaves_the_queued_answer_to_the_clock_fault() {
    use std::sync::Arc;

    let (time, draw, cell, socket) = (
        script::Time::new(),
        script::Draw::new(),
        script::cell(),
        script::Script::default(),
    );
    let stop = Arc::new(StopOnRepeat::default());
    let mut owner = script::owner(&time, &draw, &cell, socket.clone())
        .with_idle_service(stop.clone())
        .unwrap();
    let fs = queue_idle_answer(&mut owner, &time, &socket);
    let request = script::call(fs, time.deadline(), None);

    // Admission passes, then the stop is visible when the failed Start settles.
    stop.arm();
    time.samples([None]);
    owner.begin(request).unwrap();
    assert_eq!(owner.stopped(), Some(crate::OwnerStop::ClockFailed));
    assert_eq!(owner.acceptor.ready(), None);
    assert!(owner.idle.as_ref().unwrap().link.is_some());
    assert_eq!(
        owner.take().unwrap().unwrap_err(),
        rpc(NotSentCause::ClockFailed, false)
    );
}

#[test]
fn cancelled_blocked_data_keeps_cancellation_across_post_sample_faults() {
    use std::sync::Arc;

    for regresses in [true, false] {
        let site = Arc::new(Site::new());
        site.advance(Duration::from_secs(10));
        let socket = script::Script::default();
        let mut owner = site.owner_with(socket.clone());
        let fs = script::open(&mut owner, Server::File);
        let mut call = site.read(fs, Server::File, Duration::from_secs(20));
        let cancel = Arc::new(Flag::default());
        call.cancel = cancel.clone();
        owner.begin(call).unwrap();
        let clock = site.clone();
        socket.send_result(Io::WouldBlock);
        socket.after_next_send(move || {
            cancel.fire();
            if regresses {
                clock
                    .clock
                    .regress(ClockKind::Awake, Duration::from_secs(1))
                    .unwrap();
            } else {
                clock.clock.set_failing(ClockKind::Awake, true);
            }
        });

        owner.turn();
        assert_eq!(socket.writes().len(), 1);
        assert_eq!(socket.accepted(), 0);
        assert_eq!(
            owner.take().unwrap().unwrap_err(),
            rpc(NotSentCause::Cancelled, false),
            "{regresses}"
        );
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SendAttempt {
    Blocked,
    Handed,
    Ack,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SendPost {
    Good,
    Regressed,
    Missing,
}

#[test]
fn outgoing_post_sample_verdicts() {
    use NotSentCause::{Cancelled, ClockFailed, Deadline};
    // Each pair gives the verdict with the watch clear and with it fired.
    let cases = [
        (
            SendAttempt::Blocked,
            SendPost::Good,
            [None, Some(Cancelled)],
        ),
        (
            SendAttempt::Blocked,
            SendPost::Missing,
            [Some(ClockFailed), Some(Cancelled)],
        ),
        (
            SendAttempt::Blocked,
            SendPost::Regressed,
            [Some(ClockFailed), Some(Cancelled)],
        ),
        (SendAttempt::Handed, SendPost::Good, [None, Some(Cancelled)]),
        (SendAttempt::Handed, SendPost::Missing, [Some(Deadline); 2]),
        (
            SendAttempt::Handed,
            SendPost::Regressed,
            [Some(Deadline); 2],
        ),
        (SendAttempt::Ack, SendPost::Good, [None, Some(Cancelled)]),
        (
            SendAttempt::Ack,
            SendPost::Missing,
            [Some(ClockFailed), Some(Cancelled)],
        ),
        (
            SendAttempt::Ack,
            SendPost::Regressed,
            [Some(ClockFailed), Some(Cancelled)],
        ),
    ];
    for (attempt, post, verdicts) in cases {
        for idle in [true, false] {
            for (cancelled, verdict) in [false, true].into_iter().zip(verdicts) {
                check_outgoing_post_verdict(attempt, post, idle, cancelled, verdict);
            }
        }
    }
}

fn check_outgoing_post_verdict(
    attempt: SendAttempt,
    post: SendPost,
    idle: bool,
    cancelled: bool,
    verdict: Option<NotSentCause>,
) {
    use std::sync::Arc;

    let context = format!("idle {idle}, {attempt:?}, {post:?}, cancelled {cancelled}");
    let time = Arc::new(script::Time::new());
    let (draw, cell, socket) = (
        script::Draw::new(),
        script::cell(),
        script::Script::default(),
    );
    time.advance(Duration::from_secs(10));
    let mut owner = if idle {
        script::idle_owner(&time, &draw, &cell, socket.clone())
    } else {
        script::owner(&time, &draw, &cell, socket.clone())
    };
    let fs = script::open(&mut owner, Server::File);
    let cancel = Arc::new(Flag::default());
    let mut request = script::call(fs, time.deadline(), None);
    request.cancel = cancel.clone();
    owner.begin(request).unwrap();
    if attempt == SendAttempt::Ack {
        owner.turn();
        let mut fragment = script::reply(1, b"part");
        fragment[21] = 2; // Request an ACK on the live call.
        socket.read(fragment);
        assert_eq!(owner.receive(None), Ok(Io::Accepted(())), "{context}");
    }
    if attempt == SendAttempt::Blocked {
        socket.send_result(Io::WouldBlock);
    }
    let clock = time.clone();
    socket.after_next_send(move || {
        if cancelled {
            cancel.fire();
        }
        match post {
            SendPost::Good => (),
            SendPost::Regressed => clock.regress(Duration::from_secs(1)),
            SendPost::Missing => clock.samples([None]),
        }
    });

    let count = owner.suspect_count();
    owner.turn();
    assert_eq!(
        owner.take().map(Result::unwrap_err),
        verdict.map(|cause| rpc(cause, attempt != SendAttempt::Blocked)),
        "{context}"
    );
    assert_eq!(
        socket.writes().len(),
        1 + usize::from(attempt == SendAttempt::Ack),
        "{context}"
    );
    assert_eq!(
        socket.accepted(),
        match attempt {
            SendAttempt::Blocked => 0,
            SendAttempt::Handed => 1,
            SendAttempt::Ack => 2,
        },
        "{context}"
    );
    if idle && post != SendPost::Good {
        assert_eq!(
            owner.stopped(),
            Some(crate::OwnerStop::ClockFailed),
            "{context}"
        );
        assert_eq!(
            owner.suspect_count(),
            count + 2 + u64::from(post == SendPost::Regressed),
            "{context}"
        );
    }
}

#[test]
fn silence_at_the_ack_guard_ends_the_call_before_its_later_deadline() {
    let (time, draw, cell, socket) = (
        script::Time::new(),
        script::Draw::new(),
        script::cell(),
        script::Script::default(),
    );
    let mut owner = script::owner(&time, &draw, &cell, socket.clone());
    let fs = script::open(&mut owner, Server::File);
    owner
        .begin(script::call(fs, time.deadline(), None))
        .unwrap();
    owner.turn();
    time.advance(Duration::from_millis(59_999));
    let mut packet = script::reply(1, b"part");
    packet[21] = 2; // Request an ACK without completing the call.
    socket.read(packet);
    assert_eq!(owner.receive(None), Ok(Io::Accepted(())));
    time.advance(Duration::from_millis(59_999));
    time.samples([
        Some(Duration::ZERO),
        Some(Duration::from_millis(1)),
        Some(Duration::from_millis(1)),
    ]);

    owner.turn();
    assert_eq!(
        owner.take().unwrap().unwrap_err(),
        CallError::Rpc(RpcError::NoReply(NoReplyCause::PeerLost))
    );
    assert_eq!(socket.writes(), [script::request(1, 1)]);
}

#[test]
fn ack_guard_expiry_settles_before_cancellation_in_the_post_send_tick() {
    use std::sync::Arc;

    let (time, draw, cell, socket) = (
        script::Time::new(),
        script::Draw::new(),
        script::cell(),
        script::Script::default(),
    );
    let mut owner = script::owner(&time, &draw, &cell, socket.clone());
    let fs = script::open(&mut owner, Server::File);
    let cancel = Arc::new(StopOnRepeat::default());
    let mut request = script::call(fs, time.deadline(), None);
    request.cancel = cancel.clone();
    owner.begin(request).unwrap();
    owner.turn();
    time.advance(Duration::from_millis(59_999));
    socket.read(script::feedback(1).0);
    assert_eq!(owner.receive(None), Ok(Io::Accepted(())));
    time.advance(Duration::from_secs(60));

    let action = owner
        .machine
        .next_send(&mut [0; PACKET_MAX], &mut |_| {})
        .unwrap();
    assert_eq!(action.kind, SendKind::Ack);
    let mut pre = None;
    owner.pre_send(action, &mut pre, &[]).unwrap();
    assert!(owner.machine.prepared_call_expired(pre.unwrap()));
    // Observe cancellation only on the second probe after the send guard.
    cancel.arm();
    owner.resolve_send(
        action,
        SendResult::Ack(AckResult::Refused),
        None,
        Bracket { pre, post: None },
        false,
        None,
    );

    assert_eq!(
        owner.take().unwrap().unwrap_err(),
        CallError::Rpc(RpcError::NoReply(NoReplyCause::PeerLost))
    );
    assert_eq!(socket.writes(), [script::request(1, 1)]);
}

#[test]
fn reset_counts_before_its_acknowledgement_is_sent() {
    use crate::owner::listing::prepared::script;
    use std::sync::Arc;

    let (time, draw, cell, socket) = (
        script::Time::new(),
        script::Draw::new(),
        script::cell(),
        script::Script::default(),
    );
    let mut owner = script::owner(&time, &draw, &cell, socket.clone())
        .with_idle_service(Arc::new(Flag::default()))
        .unwrap();
    let fs = script::open(&mut owner, Server::File);
    owner
        .begin(script::call(fs, time.deadline(), None))
        .unwrap();
    owner.turn();
    let count = owner.suspect_count();
    socket.read(script::callback(2));
    assert_eq!(owner.receive(None), Ok(Io::Accepted(())));
    assert_eq!(owner.suspect_count(), count + 1);
    assert!(owner.acceptor.ready().is_some());
    assert_eq!(socket.writes(), [script::request(1, 1)]);
    assert_eq!(owner.receive(None), Ok(Io::WouldBlock));
    owner.answer();
    assert_eq!(
        socket.writes(),
        [
            script::request(1, 1),
            script::packet([81, 12, 2, 1, 1], 1, 4, 1, &[])
        ]
    );
}

#[test]
fn invalid_post_sample_never_qualifies_first_send() {
    let (time, draw, cell) = (script::Time::new(), script::Draw::new(), script::cell());
    for (post_millis, clock_fault) in [
        (None, true),
        (Some(1000), false),
        (Some(1001), false),
        (Some(0), true),
    ] {
        let socket = script::Script::default();
        let mut owner = script::idle_owner(&time, &draw, &cell, socket.clone());
        let wire = script::open(&mut owner, Server::Location);
        let base = time.sample().unwrap();
        let deadline = time.deadline_in(Duration::from_secs(1));
        let mut request = script::call(wire, deadline, None);
        request.server = Server::Location;
        owner.begin(request).unwrap();
        assert_eq!(owner.receive(None), Ok(Io::WouldBlock));
        let at = |millis| Stamp {
            awake: base
                .awake
                .checked_add(Duration::from_millis(millis))
                .unwrap(),
            boot: base
                .boot
                .checked_add(Duration::from_millis(millis))
                .unwrap(),
            ..base
        };
        time.scripted([
            script::Sample::Exact(at(1)),
            post_millis.map_or(script::Sample::Failed, |ms| script::Sample::Exact(at(ms))),
        ]);
        owner.drain_sends(&[]);
        assert_eq!(socket.writes().len(), 1);
        assert!(owner.active.as_ref().unwrap().handed);
        assert_eq!(
            owner
                .active
                .as_ref()
                .unwrap()
                .ticket
                .as_ref()
                .unwrap()
                .location_call(1),
            None,
            "post sample {post_millis:?}"
        );
        assert_eq!(
            owner.stopped(),
            clock_fault.then_some(crate::OwnerStop::ClockFailed)
        );
    }
}

#[test]
fn network_exhaustion_ends_blocked_and_handed_calls() {
    for idle in [false, true] {
        for (result, expected) in [
            (Io::WouldBlock, RpcError::NotSent(NotSentCause::Closed)),
            (Io::Accepted(()), RpcError::NoReply(NoReplyCause::Closed)),
        ] {
            let (time, draw, cell) = (script::Time::new(), script::Draw::new(), script::cell());
            let socket = script::Script::default();
            let mut owner = if idle {
                script::idle_owner(&time, &draw, &cell, socket.clone())
            } else {
                script::owner(&time, &draw, &cell, socket.clone())
            };
            let connection = script::open(&mut owner, Server::File);
            socket.send_result(result);
            owner
                .begin(script::call(connection, time.deadline(), None))
                .unwrap();
            owner.turn();
            let handed = result == Io::Accepted(());
            assert_eq!(owner.active.as_ref().unwrap().handed, handed);
            let writes = socket.writes();
            assert_eq!(writes.len(), 1);
            owner.network = u64::MAX;
            owner.network_changed();
            assert!(owner.veto);
            assert!(
                owner.active.as_ref().unwrap().outcome.is_some(),
                "idle={idle}"
            );
            if idle {
                time.samples([None]);
            }
            owner.turn();
            if idle {
                assert!(
                    time.sample().is_err(),
                    "a latched stop leaves the sample untouched"
                );
            }
            assert_eq!(owner.take().unwrap().unwrap_err(), CallError::Rpc(expected));
            assert!(owner.take().is_none());
            assert!(owner.active.is_none());
            if handed {
                assert!(!owner.links.contains_key(&connection));
            }
            assert_eq!(socket.writes(), writes);
        }
    }
}

#[test]
fn a_request_without_a_representable_ticket_is_refused_before_send() {
    let site = Site::new();
    let mut owner = site.owner();
    let connection = open(&mut owner, Server::Location);
    owner
        .begin(site.read(connection, Server::Location, Duration::from_secs(2)))
        .unwrap();
    let mut bytes = [0; PACKET_MAX];
    let mut action = owner.machine.next_send(&mut bytes, &mut |_| {}).unwrap();
    action.peer = Peer((core::net::Ipv6Addr::LOCALHOST, 7000).into());
    owner.active.as_mut().unwrap().link.wire.peer = action.peer;
    owner.send(action, &bytes[..action.len], &[]);
    assert_eq!(owner.io.0, [] as [Vec<u8>; 0]);
    assert_eq!(
        owner.take().unwrap().unwrap_err(),
        rpc(NotSentCause::Admission, false)
    );
}
