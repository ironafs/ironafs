// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The single-threaded mount's turn, receive fence and stop order.

use std::{io::ErrorKind, sync::Arc, time::Duration};

use ironafs_client::{CallError, Close, Io, OwnerStop, PublishError, Server};
use ironafs_rx::{NotSentCause, RpcError};
use ironafs_test_support::Flag;

use super::script::{
    Draw, LOCAL, Script, Time, answer, call, callback, cell, completion, feedback, open, owner,
    peer, reply, request, ticket,
};

#[test]
fn read_gate_waits_for_empty_across_full_batches_and_counts_errors() {
    let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), Script::default());
    let mut owner = owner(&time, &draw, &cell, script.clone())
        .with_idle_service(Arc::new(Flag::default()))
        .unwrap();
    let fs = open(&mut owner, Server::File);
    owner.begin(call(fs, time.deadline(), None)).unwrap();
    for index in 0..512 {
        script.read(reply(1, b"early"));
        script.receive_error(if index == 0 {
            ErrorKind::WouldBlock
        } else {
            ErrorKind::Interrupted
        });
    }
    script.receive_error(ErrorKind::Other);
    script.receive_error(ErrorKind::WouldBlock);
    script.read(callback(2));
    script.would_block();
    script.read(reply(1, b"live"));
    owner.turn();
    assert_eq!(script.unread(), 5);
    assert_eq!(script.writes(), [] as [Vec<u8>; 0]);
    assert_eq!(owner.suspect_count(), 0);
    assert!(owner.take().is_none());
    owner.turn();
    assert_eq!(script.unread(), 1);
    assert_eq!(owner.suspect_count(), 2);
    assert_eq!(script.writes(), [request(1, 1)]);
    owner.turn();
    assert_eq!(owner.take().unwrap().unwrap().reply.bytes, b"live");
}

#[test]
fn clock_gap_dates_empty_before_receive_and_rechecks_each_first_guard() {
    for blocked in [false, true] {
        for inside in [false, true] {
            let (time, draw, cell, script) = (
                Arc::new(Time::new()),
                Draw::new(),
                cell(),
                Script::default(),
            );
            let mut owner = owner(&time, &draw, &cell, script.clone())
                .with_idle_service(Arc::new(Flag::default()))
                .unwrap();
            let fs = open(&mut owner, Server::File);
            owner.begin(call(fs, time.deadline(), None)).unwrap();
            if blocked {
                script.send_result(Io::WouldBlock);
                owner.turn();
                time.advance(Duration::from_secs(1));
            }
            if inside {
                let clock = time.clone();
                script.during_next_read(move || clock.advance(Duration::from_secs(1)));
            } else {
                // Entry, pre-receive, return, next entry, DATA guard.
                time.samples([Some(Duration::ZERO); 4]);
                time.samples([Some(Duration::from_secs(1))]);
            }
            owner.turn();
            assert_eq!(owner.suspect_count(), 1 + u64::from(blocked));
            assert_eq!(script.writes().len(), usize::from(blocked));
            if inside {
                assert!(owner.take().is_none());
                owner.turn();
                assert_eq!(script.writes().len(), usize::from(blocked) + 1);
            } else {
                assert_eq!(
                    owner.take().unwrap().unwrap_err(),
                    CallError::Rpc(RpcError::NotSent(NotSentCause::SocketGap))
                );
                owner.begin(call(fs, time.deadline(), None)).unwrap();
            }
        }
    }
}

#[test]
fn boot_doubt_clears_evidence_and_restarts_the_reference() {
    let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), Script::default());
    let mut owner = owner(&time, &draw, &cell, script.clone())
        .with_idle_service(Arc::new(Flag::default()))
        .unwrap();
    let fs = open(&mut owner, Server::File);
    time.advance(Duration::from_millis(800));
    owner.turn();
    time.regress(Duration::from_millis(500));
    owner.begin(call(fs, time.deadline(), None)).unwrap();
    for _ in 0..3072 {
        script.read(callback(1));
    }
    for (elapsed, count) in [(0, 1), (990, 1), (990, 2)] {
        time.advance(Duration::from_millis(elapsed));
        owner.turn();
        assert_eq!(owner.suspect_count(), count);
        assert_eq!(script.writes(), [] as [Vec<u8>; 0]);
    }
    owner.turn();
    assert_eq!(script.writes(), [request(1, 1)]);
}

#[test]
fn change_and_time_count_each_event_once_even_between_periods() {
    let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), Script::default());
    let mut owner = owner(&time, &draw, &cell, script.clone())
        .with_idle_service(Arc::new(Flag::default()))
        .unwrap();
    time.suspend(Duration::from_secs(3));
    open(&mut owner, Server::File);
    assert_eq!(owner.suspect_count(), 2);
    owner.network_changed();
    owner.network_changed();
    owner.turn();
    assert_eq!(owner.suspect_count(), 4);
    owner.close(Close::Shutdown);
    assert_eq!(owner.suspect_count(), 6);
    owner.finish_close();
    owner.close(Close::Shutdown);
    assert_eq!(owner.suspect_count(), 6);
}

#[test]
fn a33_idle_answers_after_completion_and_retires_the_watermark_with_the_link() {
    let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), Script::default());
    let mut owner = owner(&time, &draw, &cell, script.clone())
        .with_idle_service(Arc::new(Flag::default()))
        .unwrap();
    let fs = open(&mut owner, Server::File);
    owner.turn();
    ticket(&mut owner, &script, fs, 1, time.deadline(), None);
    time.advance(Duration::from_secs(1));
    script.read(callback(1));
    owner.turn();
    assert_eq!(
        script.writes(),
        [request(1, 1), completion(1, 2), answer(1)]
    );
    assert_eq!(owner.suspect_count(), 1);
    time.advance(Duration::from_secs(1));
    script.read(callback(1));
    owner.turn();
    owner.close(Close::Connection(fs));
    let next = open(&mut owner, Server::File);
    script.read(callback(1));
    owner.turn();
    assert_eq!(script.writes().len(), 3);
    owner.begin(call(next, time.deadline(), None)).unwrap();
    script.read(callback(1));
    owner.turn();
    assert_eq!(script.writes().len(), 5);
    assert_eq!(script.writes()[4], answer(1));
}

#[test]
fn a33_full_socket_spends_one_reply_and_samples_before_return() {
    for result in [
        Io::Accepted(()),
        Io::WouldBlock,
        Io::Error(ErrorKind::Other),
    ] {
        let (time, draw, cell, script) = (
            Arc::new(Time::new()),
            Draw::new(),
            cell(),
            Script::default(),
        );
        let mut owner = owner(&time, &draw, &cell, script.clone())
            .with_idle_service(Arc::new(Flag::default()))
            .unwrap();
        let fs = open(&mut owner, Server::File);
        owner.turn();
        ticket(&mut owner, &script, fs, 1, time.deadline(), None);
        script.read(callback(2));
        script.read(callback(2));
        script.send_result(result);
        let clock = time.clone();
        script.after_next_send(move || clock.advance(Duration::from_secs(1)));
        owner.turn();
        assert_eq!(owner.suspect_count(), 2);
        assert_eq!(script.unread(), 1);
        owner.turn();
        let mut reset = answer(2);
        reset[19] = 1; // First reply serial, even for call two.
        assert_eq!(script.writes(), [request(1, 1), completion(1, 2), reset]);
        assert_eq!(owner.suspect_count(), 3);
    }
}

#[test]
fn f96a_clock_failure_beats_stop_before_a_read_and_cannot_recover() {
    let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), Script::default());
    let stop = Arc::new(Flag::default());
    let mut owner = owner(&time, &draw, &cell, script.clone())
        .with_idle_service(stop.clone())
        .unwrap();
    let fs = open(&mut owner, Server::File);
    owner.begin(call(fs, time.deadline(), None)).unwrap();
    script.read(callback(2));
    time.samples([None]);
    stop.fire();
    owner.turn();
    assert_eq!(owner.stopped(), Some(OwnerStop::ClockFailed));
    assert_eq!(owner.suspect_count(), 2);
    owner.close(Close::Shutdown);
    owner.finish_close();
    owner.turn();
    assert_eq!(owner.suspect_count(), 3);
    assert_eq!(script.unread(), 1);
    assert_eq!(script.writes(), [] as [Vec<u8>; 0]);
    assert_eq!(
        owner.begin(call(fs, time.deadline(), None)),
        Err(RpcError::NotSent(NotSentCause::Closed))
    );
}

#[test]
fn f92_final_drain_checks_loss_time_and_flood_before_grant() {
    for case in [
        "control", "break", "loss", "full", "guard", "route", "empty",
    ] {
        let (time, draw, cell, script) = (
            Arc::new(Time::new()),
            Draw::new(),
            cell(),
            Script::default(),
        );
        let mut owner = owner(&time, &draw, &cell, script.clone())
            .with_idle_service(Arc::new(Flag::default()))
            .unwrap();
        let fs = open(&mut owner, Server::File);
        owner.turn();
        let deadline = time.deadline();
        let plan = ticket(&mut owner, &script, fs, 1, deadline, None);
        let data = ticket(&mut owner, &script, fs, 2, deadline, Some(&plan));
        let before = script.writes();
        match case {
            "control" => {
                script.read(callback(1));
                script.read(super::script::abort());
                script.read(feedback(7).0);
                script.read(reply(1, b"duplicate"));
            }
            "break" => script.read(callback(2)),
            "loss" => script.receive_error(ErrorKind::ConnectionReset),
            "full" => {
                for _ in 0..1024 {
                    script.read(callback(1));
                }
            }
            "route" => owner.network_changed(),
            "guard" => {
                time.samples([Some(Duration::ZERO); 4]);
                time.samples([Some(Duration::from_secs(1))]);
            }
            _ => {
                let clock = time.clone();
                script.during_next_read(move || clock.advance(Duration::from_secs(1)));
            }
        }
        let success = case == "control";
        assert_eq!(
            owner.publish(
                [&plan, &data],
                &Flag::default(),
                |_| {
                    assert!(success);
                    true
                },
                7
            ),
            if success {
                Ok(7)
            } else {
                Err(PublishError::Stale)
            },
            "{case}"
        );
        assert_eq!(
            owner.suspect_count(),
            u64::from(!matches!(case, "control" | "full")),
            "{case}"
        );
        assert_eq!(script.writes(), before);
    }
}

#[test]
fn in_flight_first_ticket_survives_post_sample_and_two_resets() {
    let (time, draw, cell, script) = (
        Arc::new(Time::new()),
        Draw::new(),
        cell(),
        Script::default(),
    );
    let mut owner = owner(&time, &draw, &cell, script.clone())
        .with_idle_service(Arc::new(Flag::default()))
        .unwrap();
    let fs = open(&mut owner, Server::File);
    owner.turn();
    owner.begin(call(fs, time.deadline(), None)).unwrap();
    let clock = time.clone();
    script.after_next_send(move || clock.advance(Duration::from_secs(1)));
    script.read(reply(1, b"crossed"));
    owner.turn();
    assert!(owner.take().is_none());
    assert_eq!(owner.suspect_count(), 1);
    script.would_block();
    owner.turn();
    let mut silent = callback(1);
    silent[28..].copy_from_slice(&205_u32.to_be_bytes());
    script.read(silent.clone());
    script.read(silent);
    script.read(reply(2, b"crossed again"));
    owner.turn();
    assert_eq!(owner.take().unwrap().unwrap_err(), CallError::Stale);
    assert_eq!(owner.suspect_count(), 3);
    assert_eq!(
        script.writes(),
        [
            request(1, 1),
            completion(1, 2),
            request(2, 3),
            completion(2, 4)
        ]
    );
}

#[test]
fn blocked_first_send_reads_and_answers_between_retries() {
    let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), Script::default());
    let mut owner = owner(&time, &draw, &cell, script.clone())
        .with_idle_service(Arc::new(Flag::default()))
        .unwrap();
    let fs = open(&mut owner, Server::File);
    owner.turn();
    let deadline = time.deadline();
    let plan = ticket(&mut owner, &script, fs, 1, deadline, None);
    owner.begin(call(fs, deadline, Some(&plan))).unwrap();
    script.send_result(Io::WouldBlock);
    owner.turn();
    for tick in 1..=100 {
        time.advance(Duration::from_millis(10));
        if tick == 10 {
            script.read(callback(1));
        }
        owner.turn();
        assert_eq!(
            script.writes().len(),
            3 + usize::from(tick >= 10) + usize::from(tick == 100)
        );
    }
    assert_eq!(
        script.writes()[2..],
        [request(2, 3), answer(1), request(2, 4)]
    );
    assert_eq!(owner.suspect_count(), 0);
    script.read(reply(2, b"ok"));
    owner.turn();
    assert_eq!(owner.take().unwrap().unwrap().reply.bytes, b"ok");
}

#[test]
fn a33_guard_refuses_stale_evidence_and_wrong_port_without_spending() {
    let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), Script::default());
    let mut owner = owner(&time, &draw, &cell, script.clone())
        .with_idle_service(Arc::new(Flag::default()))
        .unwrap();
    let fs = open(&mut owner, Server::File);
    owner.turn();
    ticket(&mut owner, &script, fs, 1, time.deadline(), None);
    let mut other = peer();
    other.0.set_port(7900);
    script.read_at(other, LOCAL, false, callback(1));
    owner.turn();
    script.read(callback(1));
    time.samples([Some(Duration::ZERO); 4]);
    time.samples([Some(Duration::from_secs(1))]);
    owner.turn();
    assert_eq!(script.writes().len(), 2);
    assert_eq!(owner.acceptor_reply_refused(), 1);
    script.read(callback(1));
    owner.turn();
    assert_eq!(script.writes()[2..], [answer(1)]);
}

#[test]
fn read_gate_ack_batches_precede_completion_without_waiting_for_empty() {
    let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), Script::default());
    let mut owner = owner(&time, &draw, &cell, script.clone())
        .with_idle_service(Arc::new(Flag::default()))
        .unwrap();
    let fs = open(&mut owner, Server::File);
    owner.begin(call(fs, time.deadline(), None)).unwrap();
    owner.turn();
    time.advance(Duration::from_secs(1));
    script.read(feedback(1).0);
    for index in 1..128 {
        if index == 64 {
            let observed = script.clone();
            script.after_queued_reads(move || {
                assert_eq!(observed.writes(), [request(1, 1), feedback(1).1]);
            });
        }
        script.read(super::script::abort().into_iter().take(21).collect());
    }
    let mut last = reply(1, b"done");
    last[15] = 2;
    script.read(last);
    script.would_block();
    owner.turn();
    assert_eq!(script.unread(), 1);
    assert_eq!(script.writes().len(), 3);
    assert!(owner.take().is_none());
    owner.turn();
    assert_eq!(script.writes()[3], request(2, 4));
}

#[test]
fn f96a_failed_completion_ack_guard_and_incoming_post_are_terminal() {
    for incoming in [false, true] {
        let (time, draw, cell, script) = (
            Arc::new(Time::new()),
            Draw::new(),
            cell(),
            Script::default(),
        );
        let mut owner = owner(&time, &draw, &cell, script.clone())
            .with_idle_service(Arc::new(Flag::default()))
            .unwrap();
        let fs = open(&mut owner, Server::File);
        owner.begin(call(fs, time.deadline(), None)).unwrap();
        owner.turn();
        let clock = time.clone();
        if incoming {
            script.read(callback(1));
            script.after_next_send(move || clock.samples([None]));
        } else {
            script.read(reply(1, b"ok"));
            script.during_next_read(move || {
                clock.samples([Some(Duration::ZERO), Some(Duration::ZERO), None]);
            });
        }
        owner.turn();
        assert_eq!(owner.stopped(), Some(OwnerStop::ClockFailed));
        owner.turn();
        assert_eq!(script.writes().len(), 1 + usize::from(incoming));
        assert!(matches!(owner.take(), Some(Err(CallError::Rpc(_)))));
    }
}

#[test]
fn f97_stop_latch_precedes_wait_failure_and_terminal_rebind_beats_both() {
    let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), Script::default());
    let stop = Arc::new(Flag::default());
    let mut owner = owner(&time, &draw, &cell, script.clone())
        .with_idle_service(stop.clone())
        .unwrap();
    let fs = open(&mut owner, Server::File);
    owner.begin(call(fs, time.deadline(), None)).unwrap();
    owner.turn();
    script.read(callback(2));
    script.during_next_read(move || stop.fire());
    owner.turn();
    owner.request_stop(OwnerStop::WaitFailure);
    assert_eq!(owner.stopped(), Some(OwnerStop::Signal));
    assert_eq!(owner.suspect_count(), 2);
    owner.request_stop(OwnerStop::Rebind);
    owner.request_stop(OwnerStop::WaitFailure);
    assert_eq!(owner.stopped(), Some(OwnerStop::Rebind));
    owner.close(Close::Shutdown);
    owner.finish_close();
    assert_eq!(owner.suspect_count(), 3);
    assert_eq!(script.writes(), [request(1, 1)]);
}

#[test]
fn f96b_live_clock_wait_failure_stops_without_recovery() {
    let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), Script::default());
    let mut owner = owner(&time, &draw, &cell, script.clone())
        .with_idle_service(Arc::new(Flag::default()))
        .unwrap();
    let fs = open(&mut owner, Server::File);
    time.fail_next_wait();
    let verdict = owner.fetch(call(fs, time.deadline(), None));
    assert!(matches!(verdict, Err(CallError::Rpc(_))));
    assert_eq!(owner.stopped(), Some(OwnerStop::ClockFailed));
    assert_eq!(script.writes(), [request(1, 1)]);
}

#[test]
fn f92_request_drain_queues_idle_service_without_sending_at_claim() {
    let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), Script::default());
    let mut owner = owner(&time, &draw, &cell, script.clone())
        .with_idle_service(Arc::new(Flag::default()))
        .unwrap();
    let fs = open(&mut owner, Server::File);
    owner.turn();
    let deadline = time.deadline();
    let plan = ticket(&mut owner, &script, fs, 1, deadline, None);
    let data = ticket(&mut owner, &script, fs, 2, deadline, Some(&plan));
    script.read(callback(1));
    assert_eq!(
        owner.publish([&plan, &data], &Flag::default(), |_| true, 7),
        Ok(7)
    );
    assert_eq!(script.writes().len(), 4);
    owner.turn();
    assert_eq!(script.writes()[4..], [answer(1)]);
}

#[test]
fn read_gate_timer_maturing_during_bad_packet_precedes_the_next_receive() {
    let (time, draw, cell, script) = (
        Arc::new(Time::new()),
        Draw::new(),
        cell(),
        Script::default(),
    );
    let mut owner = owner(&time, &draw, &cell, script.clone())
        .with_idle_service(Arc::new(Flag::default()))
        .unwrap();
    let fs = open(&mut owner, Server::File);
    owner.begin(call(fs, time.deadline(), None)).unwrap();
    owner.turn();
    time.advance(Duration::from_secs(1));
    script.read(feedback(8).0);
    let clock = time.clone();
    script.after_queued_reads(move || clock.advance(Duration::from_millis(150)));
    script.read(vec![]);
    let observed = script.clone();
    script
        .after_queued_reads(move || assert_eq!(observed.writes(), [request(1, 1), feedback(8).1]));
    script.read(callback(1));
    owner.turn();
    assert_eq!(script.writes()[2..], [answer(1)]);
}

#[test]
fn read_gate_timer_before_receive_spends_no_receive_budget() {
    let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), Script::default());
    let mut owner = owner(&time, &draw, &cell, script.clone())
        .with_idle_service(Arc::new(Flag::default()))
        .unwrap();
    let fs = open(&mut owner, Server::File);
    owner.begin(call(fs, time.deadline(), None)).unwrap();
    owner.turn();
    time.advance(Duration::from_secs(1));
    script.read(feedback(8).0);
    for _ in 1..1025 {
        script.receive_error(ErrorKind::Interrupted);
    }
    time.samples([
        Some(Duration::ZERO),
        Some(Duration::ZERO),
        Some(Duration::ZERO),
        Some(Duration::from_millis(150)),
    ]);
    owner.turn();
    assert_eq!(script.writes(), [request(1, 1), feedback(8).1]);
    assert_eq!(script.unread(), 1);
}

#[test]
fn f97_unobserved_signal_beats_an_external_wait_error() {
    let (time, draw, cell) = (Time::new(), Draw::new(), cell());
    let stop = Arc::new(Flag::default());
    let mut owner = owner(&time, &draw, &cell, Script::default())
        .with_idle_service(stop.clone())
        .unwrap();
    stop.fire();
    owner.request_stop(OwnerStop::WaitFailure);
    assert_eq!(owner.stopped(), Some(OwnerStop::Signal));
    owner.request_stop(OwnerStop::Rebind);
    owner.request_stop(OwnerStop::ClockFailed);
    assert_eq!(owner.stopped(), Some(OwnerStop::Rebind));
    assert_eq!(owner.suspect_count(), 2);
    owner.request_stop(OwnerStop::ClockFailed);
    assert_eq!(owner.suspect_count(), 2);
}

#[test]
fn f95_blocked_first_data_keeps_the_original_deadline() {
    let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), Script::default());
    let mut owner = owner(&time, &draw, &cell, script.clone())
        .with_idle_service(Arc::new(Flag::default()))
        .unwrap();
    let fs = open(&mut owner, Server::File);
    owner
        .begin(call(fs, time.deadline_in(Duration::from_secs(2)), None))
        .unwrap();
    script.send_result(Io::WouldBlock);
    owner.turn();
    time.advance(Duration::from_secs(1));
    owner.turn();
    assert_eq!(script.writes(), [request(1, 1), request(1, 2)]);
    time.advance(Duration::from_secs(1));
    script.read(reply(1, b"late"));
    owner.turn();
    assert_eq!(
        owner.take().unwrap().unwrap_err(),
        CallError::Rpc(RpcError::NoReply(ironafs_rx::NoReplyCause::Deadline))
    );
    assert_eq!(script.unread(), 1);
}

#[test]
fn a33_handed_failure_retires_before_pending_answer() {
    let (time, draw, cell, script) = (
        Arc::new(Time::new()),
        Draw::new(),
        cell(),
        Script::default(),
    );
    let mut owner = owner(&time, &draw, &cell, script.clone())
        .with_idle_service(Arc::new(Flag::default()))
        .unwrap();
    let fs = open(&mut owner, Server::File);
    owner
        .begin(call(fs, time.deadline_in(Duration::from_millis(800)), None))
        .unwrap();
    owner.turn();
    time.advance(Duration::from_millis(790));
    script.read(callback(1));
    let clock = time.clone();
    script.during_next_read(move || {
        clock.samples([Some(Duration::ZERO), Some(Duration::from_millis(10))]);
    });
    owner.turn();
    assert!(matches!(owner.take(), Some(Err(_))));
    assert_eq!(script.writes(), [request(1, 1)]);
}

#[test]
fn read_gate_empty_returns_to_timer_ack_before_idle_answer() {
    let (time, draw, cell, script) = (
        Arc::new(Time::new()),
        Draw::new(),
        cell(),
        Script::default(),
    );
    let mut owner = owner(&time, &draw, &cell, script.clone())
        .with_idle_service(Arc::new(Flag::default()))
        .unwrap();
    let fs = open(&mut owner, Server::File);
    owner.begin(call(fs, time.deadline(), None)).unwrap();
    owner.turn();
    time.advance(Duration::from_secs(1));
    script.read(feedback(8).0);
    script.read(callback(1));
    let clock = time.clone();
    script.after_queued_reads(move || clock.advance(Duration::from_millis(150)));
    owner.turn();
    assert_eq!(script.writes(), [request(1, 1), feedback(8).1, answer(1)]);
}

#[test]
fn in_flight_socket_error_repeat_keeps_the_hand_off_and_its_ticket() {
    let (time, draw, cell, script) = (
        Arc::new(Time::new()),
        Draw::new(),
        cell(),
        Script::default(),
    );
    let mut owner = owner(&time, &draw, &cell, script.clone())
        .with_idle_service(Arc::new(Flag::default()))
        .unwrap();
    let fs = open(&mut owner, Server::File);
    owner.turn();
    owner.begin(call(fs, time.deadline(), None)).unwrap();
    script.send_result(Io::Error(ErrorKind::Interrupted));
    let clock = time.clone();
    script.after_next_send(move || clock.advance(Duration::from_secs(1)));
    script.read(reply(1, b"too late"));
    owner.turn();
    assert_eq!(
        script.writes(),
        [request(1, 1), request(1, 1), completion(1, 2)]
    );
    assert_eq!(owner.socket_hints(), 1);
    assert_eq!(owner.suspect_count(), 1);
    assert!(owner.take().is_none());
    time.samples([Some(Duration::ZERO); 4]);
    time.samples([Some(Duration::from_secs(1))]);
    owner.turn();
    assert_eq!(
        owner.take().unwrap().unwrap_err(),
        CallError::Rpc(RpcError::NotSent(NotSentCause::SocketGap))
    );
    assert_eq!(script.writes().len(), 3);
}

#[test]
fn read_gate_ready_turn_ends_after_one_batch() {
    let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), Script::default());
    let mut owner = owner(&time, &draw, &cell, script.clone())
        .with_idle_service(Arc::new(Flag::default()))
        .unwrap();
    owner.turn();
    for _ in 0..65 {
        script.receive_error(ErrorKind::Interrupted);
    }
    assert!(owner.turn());
    assert_eq!(script.unread(), 1);
    assert!(owner.turn());
}

#[test]
fn a33_blocked_first_contact_cannot_authorize_a_reply() {
    let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), Script::default());
    let mut owner = owner(&time, &draw, &cell, script.clone())
        .with_idle_service(Arc::new(Flag::default()))
        .unwrap();
    let fs = open(&mut owner, Server::File);
    owner.turn();
    owner.begin(call(fs, time.deadline(), None)).unwrap();
    script.send_result(Io::WouldBlock);
    script.read(callback(1));
    owner.turn();
    time.advance(Duration::from_secs(1));
    owner.turn();
    assert_eq!(script.writes(), [request(1, 1), request(1, 2)]);
    script.read(callback(1));
    owner.turn();
    assert_eq!(script.writes()[2..], [answer(1)]);
}

#[test]
fn change_episode_and_boot_doubt_at_one_sample_count_once() {
    use ironafs_time::Clock;
    let (time, draw, cell) = (Time::new(), Draw::new(), cell());
    let mut owner = owner(&time, &draw, &cell, Script::default())
        .with_idle_service(Arc::new(Flag::default()))
        .unwrap();
    let mut now = time.sample().unwrap();
    now.doubt.boot += 3;
    now.episodes += 5;
    time.scripted([super::script::Sample::Exact(now)]);
    open(&mut owner, Server::File);
    assert_eq!(owner.suspect_count(), 1);
}

#[test]
fn loss_is_separate_from_failure_of_the_receive_return_sample() {
    let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), Script::default());
    let mut owner = owner(&time, &draw, &cell, script.clone())
        .with_idle_service(Arc::new(Flag::default()))
        .unwrap();
    script.receive_error(ErrorKind::Other);
    script.read(callback(2));
    time.samples([Some(Duration::ZERO), Some(Duration::ZERO), None]);
    owner.turn();
    assert_eq!(owner.stopped(), Some(OwnerStop::ClockFailed));
    assert_eq!(owner.suspect_count(), 3);
    assert_eq!(script.unread(), 1);
}

#[test]
fn read_gate_yields_after_two_restarts_without_a_receive() {
    use super::script::Sample;
    use ironafs_time::Clock;

    let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), Script::default());
    let mut owner = owner(&time, &draw, &cell, script.clone())
        .with_idle_service(Arc::new(Flag::default()))
        .unwrap();
    let initial = time.sample().unwrap();
    let mut first = initial;
    first.doubt.boot += 1;
    let mut second = first;
    second.doubt.boot += 1;
    time.scripted([initial, first, first, second, second].map(Sample::Exact));

    owner.turn();
    assert_eq!(script.reads(), 0);
    assert_eq!(owner.suspect_count(), 2);
    owner.turn();
    assert_eq!(script.reads(), 1);
}

#[test]
fn live_call_paces_after_a_batch_of_only_interruptions() {
    let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), Script::default());
    let mut owner = owner(&time, &draw, &cell, script.clone())
        .with_idle_service(Arc::new(Flag::default()))
        .unwrap();
    let fs = open(&mut owner, Server::File);
    owner.turn();
    for _ in 0..64 {
        script.receive_error(ErrorKind::Interrupted);
    }
    script.read(reply(1, b"done"));
    let result = owner.fetch(call(fs, time.deadline(), None)).unwrap();
    assert_eq!(result.reply.bytes, b"done");
    assert_eq!(time.last_wait_kind(), Some(ironafs_time::ClockKind::Awake));
}
