// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Closing, crossed tickets and the receive-only publication drain.

use std::{io::ErrorKind, time::Duration};

use ironafs_client::{CallError, Close, PublishError, Server};
use ironafs_rx::{
    EndpointGeneration, NoReplyCause, NotSentCause, NullClass, RpcError, ServiceId,
    packet::DropReason,
};
use ironafs_test_support::Flag;
use ironafs_time::{AwakeInstant, Clock, ClockKind};

use super::script::{
    Draw, LOCAL, Sample, Script, Time, abort, call, callback, cell, open, owner, packet, peer,
    reply, request, ticket,
};

#[test]
fn closing_uses_the_same_bound_at_open_and_finish() {
    for at_open in [true, false] {
        for (name, elapsed) in [
            ("exact bound", Duration::from_millis(50)),
            ("over bound", Duration::from_millis(51)),
            ("entry failed", Duration::ZERO),
            ("finish failed", Duration::ZERO),
            ("awake backwards", Duration::ZERO),
            ("boot doubt", Duration::ZERO),
            ("awake doubt", Duration::ZERO),
        ] {
            let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), Script::default());
            let mut site = owner(&time, &draw, &cell, script.clone());
            let vl = open(&mut site, Server::Location);
            open(&mut site, Server::File);
            time.advance(Duration::from_millis(1));
            let mut now = time.sample().unwrap();
            if name == "entry failed" {
                time.samples([None]);
            }
            site.close(Close::ServiceLost);
            if name == "entry failed" {
                // Closing is still in progress, so the public open would
                // finish it and mask a missing veto in the entry step.
                let result = site.open(Server::File, peer(), ServiceId(1), &NullClass);
                assert_eq!(result, Err(RpcError::NotSent(NotSentCause::Closed)));
            }
            time.advance(elapsed);
            match name {
                "finish failed" => time.samples([None]),
                "awake backwards" => {
                    now.awake = AwakeInstant::from_nanos(0);
                    time.scripted([Sample::Exact(now)]);
                }
                "boot doubt" => {
                    now.doubt.boot += 1;
                    time.scripted([Sample::Exact(now)]);
                }
                "awake doubt" => {
                    now.doubt.awake += 1;
                    time.scripted([Sample::Exact(now)]);
                }
                _ => {}
            }
            if !at_open {
                site.finish_close();
            }
            let result = site.open(Server::Location, peer(), ServiceId(1), &NullClass);
            if name == "exact bound" {
                assert_eq!(result, Ok(ironafs_rx::ConnId(3)));
                // A permitted open during Closing leaves its finish to a
                // separate step, which must still measure from entry.
                time.advance(Duration::from_millis(1));
                site.finish_close();
            } else {
                let cause = if at_open && name == "finish failed" {
                    NotSentCause::ClockFailed
                } else {
                    NotSentCause::Closed
                };
                assert_eq!(
                    result,
                    Err(RpcError::NotSent(cause)),
                    "{name} at_open={at_open}"
                );
            }
            let closed = match name {
                "exact bound" => at_open,
                "finish failed" => !at_open,
                _ => true,
            };
            let mut read = call(vl, time.deadline(), None);
            read.server = Server::Location;
            assert_eq!(
                site.begin(read),
                if closed {
                    Err(RpcError::NotSent(NotSentCause::Closed))
                } else {
                    Ok(())
                },
                "{name} at_open={at_open}"
            );
            assert_eq!(script.writes(), [] as [Vec<u8>; 0]);
        }
    }
}

#[test]
fn planned_read_checks_time_before_crossing_at_handoff_and_take() {
    for at_handoff in [true, false] {
        for (cause, after) in [
            (NotSentCause::Deadline, NoReplyCause::Deadline),
            (NotSentCause::ClockFailed, NoReplyCause::ClockFailed),
        ] {
            let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), Script::default());
            let mut site = owner(&time, &draw, &cell, script.clone());
            let fs = open(&mut site, Server::File);
            let plan = ticket(
                &mut site,
                &script,
                fs,
                1,
                time.deadline_in(Duration::from_millis(100)),
                None,
            );
            let target = if at_handoff {
                open(&mut site, Server::File)
            } else {
                fs
            };
            let deadline = time.deadline_on(ClockKind::Awake, Duration::from_secs(120));
            site.begin(call(target, deadline, Some(&plan))).unwrap();
            if !at_handoff {
                script.read(callback(2));
                site.turn();
                site.turn();
                script.read(reply(2, b"crossed"));
                site.turn();
                site.turn();
                assert_eq!(site.suspect_count(), 1);
            }
            if cause == NotSentCause::Deadline {
                time.advance(Duration::from_millis(100));
            } else {
                let mut now = time.sample().unwrap();
                now.doubt.boot += 1;
                time.scripted([Sample::Exact(now), Sample::Exact(now)]);
            }
            let sent = script.writes();
            if at_handoff {
                site.turn();
            }
            assert_eq!(
                site.take().unwrap().unwrap_err(),
                CallError::Rpc(if at_handoff {
                    RpcError::NotSent(cause)
                } else {
                    RpcError::NoReply(after)
                }),
                "at_handoff={at_handoff} {cause:?}"
            );
            assert_eq!(script.writes(), sent);
            if !at_handoff {
                assert_eq!(site.begin(call(fs, deadline, None)), Ok(()));
            }
        }
    }
}

#[test]
fn publication_checks_both_ticket_times_and_fences_before_stale() {
    for case in [
        "shutdown",
        "veto",
        "service",
        "policy",
        "permit",
        "cancel",
        "sample",
        "active",
        "relationship",
        "rights",
    ] {
        let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), Script::default());
        let mut site = owner(&time, &draw, &cell, script.clone());
        let fs = open(&mut site, Server::File);
        let long = time.deadline_on(ClockKind::Awake, Duration::from_secs(120));
        let plan = ticket(&mut site, &script, fs, 1, long, None);
        let result = ticket(
            &mut site,
            &script,
            fs,
            2,
            time.deadline_in(Duration::from_millis(100)),
            Some(&plan),
        );
        let cancel = Flag::default();
        let mut pair = [&plan, &plan];
        let expected = match case {
            "shutdown" => {
                site.close(Close::Shutdown);
                PublishError::Refused(NotSentCause::Closed)
            }
            "veto" => {
                time.samples([None]);
                site.close(Close::ServiceLost);
                PublishError::Refused(NotSentCause::Closed)
            }
            "service" => {
                site.close(Close::ServiceLost);
                PublishError::Refused(NotSentCause::Closed)
            }
            "policy" => {
                site.close(Close::Policy(None));
                PublishError::Refused(NotSentCause::Closed)
            }
            "permit" => {
                site.close(Close::Policy(Some(super::script::policy(
                    &cell, true, false,
                ))));
                PublishError::Refused(NotSentCause::Closed)
            }
            "cancel" => {
                cancel.fire();
                site.begin(call(fs, long, None)).unwrap();
                PublishError::Refused(NotSentCause::Cancelled)
            }
            "sample" => {
                time.samples([None]);
                PublishError::Refused(NotSentCause::ClockFailed)
            }
            "active" => {
                site.begin(call(fs, long, None)).unwrap();
                pair = [&plan, &result];
                PublishError::Stale
            }
            "relationship" => PublishError::Stale,
            "rights" => {
                pair = [&plan, &result];
                PublishError::Rights
            }
            _ => panic!("unexpected test row"),
        };
        let writes = script.writes();
        assert_eq!(
            site.publish(
                pair,
                &cancel,
                |_| {
                    assert_eq!(case, "rights");
                    false
                },
                ()
            ),
            Err(expected),
            "{case}"
        );
        assert_eq!(script.writes(), writes);
    }
}

#[test]
fn publication_refuses_a_result_ticket_that_expires_after_drain() {
    let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), Script::default());
    let mut site = owner(&time, &draw, &cell, script.clone());
    let fs = open(&mut site, Server::File);
    let plan = ticket(&mut site, &script, fs, 1, time.deadline(), None);
    let short = Duration::from_millis(100);
    let result = ticket(
        &mut site,
        &script,
        fs,
        2,
        time.deadline_in(short),
        Some(&plan),
    );

    // The empty drain samples twice. Only the final publication sample advances.
    time.samples([Duration::ZERO, Duration::ZERO, short].map(Some));
    assert_eq!(
        site.publish([&plan, &result], &Flag::default(), |_| true, ()),
        Err(PublishError::Refused(NotSentCause::Deadline)),
    );
}

#[test]
fn foreign_tickets_are_stale_after_local_refusal_cancel_and_time_checks() {
    for (case, expected) in [
        ("absent", PublishError::Stale),
        ("location collision", PublishError::Stale),
        ("closed", PublishError::Refused(NotSentCause::Closed)),
        ("cancel", PublishError::Refused(NotSentCause::Cancelled)),
        ("deadline", PublishError::Refused(NotSentCause::Deadline)),
        ("sample", PublishError::Refused(NotSentCause::ClockFailed)),
    ] {
        let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), Script::default());
        let mut source = owner(&time, &draw, &cell, script.clone());
        let fs = open(&mut source, Server::File);
        let deadline = time.deadline_in(Duration::from_millis(100));
        let plan = ticket(&mut source, &script, fs, 1, deadline, None);
        let result = ticket(&mut source, &script, fs, 2, deadline, Some(&plan));

        let mut site = owner(&time, &draw, &cell, script.clone());
        open(&mut site, Server::Location);
        let site_fs = open(&mut site, Server::File);
        if case != "location collision" {
            site.close(Close::Connection(fs));
        }
        let cancel = Flag::default();
        match case {
            "closed" => site.close(Close::Shutdown),
            "cancel" => cancel.fire(),
            "deadline" => time.advance(Duration::from_millis(100)),
            "sample" => time.samples([None]),
            _ => {}
        }
        let written = script.writes();
        assert_eq!(
            site.publish(
                [&plan, &result],
                &cancel,
                |_| panic!("foreign tickets reached rights"),
                ()
            ),
            Err(expected),
            "{case}"
        );
        if case == "absent" {
            site.begin(call(site_fs, deadline, Some(&plan))).unwrap();
            site.turn();
            assert_eq!(site.take().unwrap().unwrap_err(), CallError::Stale);
        }
        assert_eq!(script.writes(), written);
    }
}

#[test]
fn a_stale_plan_does_not_start_callback_clock_doubt() {
    for wrong_connection in [false, true] {
        let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), Script::default());
        let mut site = owner(&time, &draw, &cell, script.clone());
        let fs = open(&mut site, Server::File);
        let deadline = time.deadline();
        let plan = ticket(&mut site, &script, fs, 1, deadline, None);
        let target = if wrong_connection {
            open(&mut site, Server::File)
        } else {
            script.read(callback(2));
            site.turn();
            fs
        };
        let writes = script.writes();
        site.begin(call(target, deadline, Some(&plan))).unwrap();
        site.turn();
        assert_eq!(site.take().unwrap().unwrap_err(), CallError::Stale);
        assert_eq!(script.writes(), writes);

        site.begin(call(target, deadline, None)).unwrap();
        script.read(callback(1));
        site.turn();
        site.turn();
        assert_eq!(script.writes().last(), Some(&super::script::answer(1)));
    }
}

#[test]
fn a_ticket_from_before_closing_is_refused_after_admission_reopens() {
    let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), Script::default());
    let mut site = owner(&time, &draw, &cell, script.clone());
    let fs = open(&mut site, Server::File);
    let deadline = time.deadline();
    let plan = ticket(&mut site, &script, fs, 1, deadline, None);
    site.close(Close::Policy(None));
    site.close(Close::Policy(Some(super::script::policy(
        &cell, false, false,
    ))));
    site.finish_close();
    let reopened = open(&mut site, Server::File);
    let writes = script.writes();
    site.begin(call(reopened, deadline, Some(&plan))).unwrap();
    site.turn();
    assert_eq!(
        site.take().unwrap().unwrap_err(),
        CallError::Rpc(RpcError::NotSent(NotSentCause::Closed))
    );
    assert_eq!(script.writes(), writes);
}

#[test]
fn publication_checks_second_ticket_time_before_first_ticket_stale() {
    for case in ["valid", "deadline", "doubt"] {
        let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), Script::default());
        let mut site = owner(&time, &draw, &cell, script.clone());
        let fs = open(&mut site, Server::File);
        let long = time.deadline_on(ClockKind::Awake, Duration::from_secs(120));
        let plan = ticket(&mut site, &script, fs, 1, long, None);
        let result = ticket(
            &mut site,
            &script,
            fs,
            2,
            time.deadline_in(Duration::from_millis(100)),
            Some(&plan),
        );
        let cancel = Flag::default();

        // Make only the first ticket's owner wrong while keeping
        // the pair structurally valid and the second ticket local.
        let other_draw = Draw::new();
        let other_script = Script::default();
        let mut other = owner(&time, &other_draw, &cell, other_script.clone());
        let other_fs = open(&mut other, Server::File);
        let foreign = ticket(&mut other, &other_script, other_fs, 1, long, None);
        let expected = if case == "deadline" {
            time.advance(Duration::from_millis(100));
            PublishError::Refused(NotSentCause::Deadline)
        } else if case == "doubt" {
            let mut now = time.sample().unwrap();
            now.doubt.boot += 1;
            time.scripted([Sample::Exact(now)]);
            PublishError::Refused(NotSentCause::ClockFailed)
        } else {
            PublishError::Stale
        };
        let writes = script.writes();
        assert_eq!(
            site.publish(
                [&foreign, &result],
                &cancel,
                |_| panic!("premature rights"),
                ()
            ),
            Err(expected),
            "{case}"
        );
        assert_eq!(script.writes(), writes);
    }
}

#[test]
fn publication_drain_counts_hints_and_pre_lookup_drops_without_routing() {
    let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), Script::default());
    let mut site = owner(&time, &draw, &cell, script.clone());
    let fs = open(&mut site, Server::File);
    let deadline = time.deadline();
    let plan = ticket(&mut site, &script, fs, 1, deadline, None);
    let result = ticket(&mut site, &script, fs, 2, deadline, Some(&plan));
    let writes = script.writes();
    script.receive_error(ErrorKind::ConnectionRefused);
    script.read(vec![0; 20]);
    let mut invalid = callback(1);
    invalid[20] = 0;
    script.read(invalid);
    script.read_at(peer(), (LOCAL.0, EndpointGeneration(8)), false, callback(1));
    script.read(callback(1));
    script.read(reply(2, b"late"));
    assert_eq!(
        site.publish([&plan, &result], &Flag::default(), |_| true, 7),
        Err(PublishError::Stale)
    );
    assert_eq!(script.unread(), 0);
    assert_eq!(site.socket_hints(), 1);
    assert_eq!(site.suspect_count(), 2);
    assert_eq!(site.acceptor_reply_refused(), 0);
    assert_eq!(site.outgoing_counts().dropped(DropReason::TooShort), 1);
    assert_eq!(site.incoming_counts().dropped(DropReason::UnknownType), 1);
    assert_eq!(
        site.incoming_counts()
            .source(peer().0.ip())
            .unwrap()
            .unmatched,
        2
    );
    assert_eq!(
        site.outgoing_counts()
            .source(peer().0.ip())
            .unwrap()
            .unmatched,
        1
    );
    site.turn();
    assert_eq!(script.writes(), writes);

    let plan = ticket(&mut site, &script, fs, 3, deadline, None);
    let result = ticket(&mut site, &script, fs, 4, deadline, Some(&plan));
    let writes = script.writes();
    let mut wrong_service = callback(1);
    wrong_service[27] = 2;
    script.read(wrong_service);
    assert_eq!(
        site.publish([&plan, &result], &Flag::default(), |_| true, 7),
        Err(PublishError::Stale)
    );
    assert_eq!(site.suspect_count(), 3);
    assert_eq!(site.incoming_counts().dropped(DropReason::NoService), 0);
    assert_eq!(
        site.incoming_counts()
            .source(peer().0.ip())
            .unwrap()
            .unmatched,
        3
    );
    assert_eq!(script.writes(), writes);
}

#[test]
fn publication_drain_rechecks_time_after_a_batch_with_a_hint() {
    for cause in [NotSentCause::Deadline, NotSentCause::ClockFailed] {
        let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), Script::default());
        let mut site = owner(&time, &draw, &cell, script.clone());
        let fs = open(&mut site, Server::File);
        let deadline = time.deadline_in(Duration::from_micros(50_500));
        let plan = ticket(&mut site, &script, fs, 1, deadline, None);
        let result = ticket(&mut site, &script, fs, 2, deadline, Some(&plan));
        script.receive_error(ErrorKind::ConnectionRefused);
        script.read(callback(1));
        if cause == NotSentCause::Deadline {
            // Expire during the receive-error batch.
            time.samples([Some(Duration::ZERO), Some(Duration::from_millis(51))]);
        } else {
            let good = time.sample().unwrap();
            let mut doubtful = good;
            doubtful.doubt.boot += 1;
            time.scripted([
                Sample::Exact(good),
                Sample::Exact(doubtful),
                Sample::Exact(doubtful),
            ]);
        }
        let writes = script.writes();
        assert_eq!(
            site.publish(
                [&plan, &result],
                &Flag::default(),
                |_| panic!("premature rights"),
                ()
            ),
            Err(PublishError::Refused(cause))
        );
        assert_eq!(site.socket_hints(), 1);
        assert_eq!(script.unread(), 0);
        assert_eq!(script.writes(), writes);
    }
}

#[test]
fn publication_drain_checks_cancel_between_reads() {
    let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), Script::default());
    let mut site = owner(&time, &draw, &cell, script.clone());
    let fs = open(&mut site, Server::File);
    let deadline = time.deadline();
    let plan = ticket(&mut site, &script, fs, 1, deadline, None);
    let result = ticket(&mut site, &script, fs, 2, deadline, Some(&plan));
    script.read(callback(1));
    script.receive_error(ErrorKind::ConnectionRefused);
    script.read(callback(2));
    let writes = script.writes();
    // Cancel outranks the failed sample that follows it, after a datagram and
    // after a receive error.
    for (read, unread, samples) in [(3, 2, 1), (4, 1, 1)] {
        let cancel = std::sync::Arc::new(Flag::default());
        let flag = cancel.clone();
        script.before_read(read, move || flag.fire());
        let good = usize::from(unread == 2) + samples;
        time.samples(vec![Some(Duration::ZERO); good].into_iter().chain([None]));
        assert_eq!(
            site.publish(
                [&plan, &result],
                cancel.as_ref(),
                |_| panic!("premature rights"),
                ()
            ),
            Err(PublishError::Refused(NotSentCause::Cancelled)),
        );
        assert_eq!(script.unread(), unread);
        time.clear();
    }
    assert_eq!(site.suspect_count(), 0);
    assert_eq!(script.writes(), writes);
}

#[test]
fn begin_and_take_finish_an_overdue_closing_first() {
    for staged in [false, true] {
        let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), Script::default());
        let mut site = owner(&time, &draw, &cell, script.clone());
        let vl = open(&mut site, Server::Location);
        open(&mut site, Server::File);
        let mut read = call(vl, time.deadline(), None);
        read.server = Server::Location;
        if staged {
            site.begin(read).unwrap();
            script.read(reply(1, b"good"));
            site.turn();
            site.close(Close::ServiceLost);
            time.advance(Duration::from_millis(51));
            assert_eq!(
                site.take().unwrap().unwrap_err(),
                CallError::Rpc(RpcError::NoReply(NoReplyCause::Closed))
            );
        } else {
            site.close(Close::ServiceLost);
            time.advance(Duration::from_millis(51));
            assert_eq!(
                site.begin(read),
                Err(RpcError::NotSent(NotSentCause::Closed))
            );
        }
    }
}

#[test]
fn take_rechecks_refusals_after_a_stale_handoff_was_staged() {
    for cause in [
        NotSentCause::Closed,
        NotSentCause::Cancelled,
        NotSentCause::ClockFailed,
        NotSentCause::Deadline,
    ] {
        let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), Script::default());
        let mut site = owner(&time, &draw, &cell, script.clone());
        let fs = open(&mut site, Server::File);
        let plan = ticket(
            &mut site,
            &script,
            fs,
            1,
            time.deadline_in(Duration::from_millis(100)),
            None,
        );
        let target = open(&mut site, Server::File);
        let cancel = std::sync::Arc::new(Flag::default());
        let mut read = call(target, time.deadline(), Some(&plan));
        read.cancel = cancel.clone();
        site.begin(read).unwrap();
        let writes = script.writes();
        site.turn();
        match cause {
            NotSentCause::Closed => site.close(Close::Connection(fs)),
            NotSentCause::Cancelled => cancel.fire(),
            NotSentCause::ClockFailed => time.samples([None]),
            NotSentCause::Deadline => time.advance(Duration::from_millis(100)),
            _ => panic!("unexpected test row"),
        }
        assert_eq!(
            site.take().unwrap().unwrap_err(),
            CallError::Rpc(RpcError::NotSent(cause))
        );
        assert_eq!(script.writes(), writes);
    }
}

#[test]
fn a_closing_outranks_a_call_that_ran_out_at_the_same_sample() {
    for close in [Close::Shutdown, Close::ServiceLost, Close::Policy(None)] {
        for cause in ["deadline", "doubt", "silence", "clock", "cancel"] {
            let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), Script::default());
            let mut site = owner(&time, &draw, &cell, script.clone());
            // This one is retired first, at a sample of its own.
            open(&mut site, Server::File);
            let fs = open(&mut site, Server::File);
            let end = Duration::from_secs(if cause == "deadline" { 1 } else { 120 });
            let cancel = std::sync::Arc::new(Flag::default());
            let mut read = call(fs, time.deadline_in(end), None);
            read.cancel = cancel.clone();
            site.begin(read).unwrap();
            site.turn();
            match cause {
                "deadline" => time.advance(end),
                "silence" => time.advance(Duration::from_secs(60)),
                "clock" => time.samples([None, None]),
                "cancel" => {
                    cancel.fire();
                    time.advance(end);
                }
                _ => {
                    let mut now = time.sample().unwrap();
                    now.doubt.boot += 1;
                    time.scripted([now, now].map(Sample::Exact));
                }
            }
            site.close(close);
            assert_eq!(
                site.take().unwrap().unwrap_err(),
                CallError::Rpc(RpcError::NoReply(NoReplyCause::Closed)),
                "{close:?} {cause}"
            );
        }
    }
}

#[test]
fn an_overdue_closing_outranks_a_location_deadline_at_the_same_sample() {
    for case in ["open", "finish", "failed finish"] {
        let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), Script::default());
        let mut site = owner(&time, &draw, &cell, script.clone());
        open(&mut site, Server::Location);
        let vl = open(&mut site, Server::Location);
        open(&mut site, Server::File);
        let end = Duration::from_millis(100);
        let mut read = call(vl, time.deadline_in(end), None);
        read.server = Server::Location;
        site.begin(read).unwrap();
        site.turn();
        site.close(Close::ServiceLost);
        if case == "failed finish" {
            time.samples([None]);
        } else {
            time.advance(end);
        }
        if case == "open" {
            let result = site.open(Server::Location, peer(), ServiceId(1), &NullClass);
            assert_eq!(result, Err(RpcError::NotSent(NotSentCause::Closed)));
        } else {
            site.finish_close();
        }
        assert_eq!(
            site.take().unwrap().unwrap_err(),
            CallError::Rpc(RpcError::NoReply(NoReplyCause::Closed)),
            "{case}"
        );
    }
}

#[test]
fn a_fired_cancel_outranks_the_clock_the_deadline_and_silence() {
    for case in ["clock", "deadline", "silence", "sibling"] {
        let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), Script::default());
        let mut site = owner(&time, &draw, &cell, script.clone());
        let vl = open(&mut site, Server::Location);
        let fs = open(&mut site, Server::File);
        let end = Duration::from_secs(if case == "silence" { 120 } else { 1 });
        let cancel = std::sync::Arc::new(Flag::default());
        let mut read = call(vl, time.deadline_in(end), None);
        read.server = Server::Location;
        read.cancel = cancel.clone();
        site.begin(read).unwrap();
        site.turn();
        cancel.fire();
        match case {
            "clock" => {
                time.samples([None]);
                site.turn();
            }
            "sibling" => {
                time.advance(end);
                site.close(Close::Connection(fs));
            }
            _ => {
                // The closing leaves this connection, and ends in time.
                time.advance(end.min(Duration::from_secs(60)));
                site.close(Close::ServiceLost);
            }
        }
        assert_eq!(
            site.take().unwrap().unwrap_err(),
            CallError::Rpc(RpcError::NoReply(NoReplyCause::Cancelled)),
            "{case}"
        );
    }
}

#[test]
fn a_cancel_during_a_read_outranks_the_datagram_it_returns() {
    for (case, bytes) in [
        ("reply", reply(1, b"done")),
        ("reply over the cap", reply(1, &[7; 65])),
        ("abort", abort()),
    ] {
        let time = std::sync::Arc::new(Time::new());
        let (draw, cell, script) = (Draw::new(), cell(), Script::default());
        let mut site = owner(&time, &draw, &cell, script.clone());
        let fs = open(&mut site, Server::File);
        let cancel = std::sync::Arc::new(Flag::default());
        let mut read = call(fs, time.deadline(), None);
        read.cancel = cancel.clone();
        site.begin(read).unwrap();
        script.read(bytes);
        let clock = time.clone();
        script.during_next_read(move || clock.scripted([Sample::Fire(Duration::ZERO, cancel)]));
        site.turn();
        assert_eq!(
            site.take().unwrap().unwrap_err(),
            CallError::Rpc(RpcError::NoReply(NoReplyCause::Cancelled)),
            "{case}"
        );
        // Only the request left, and the datagram found no call.
        assert_eq!(script.writes(), [request(1, 1)], "{case}");
        let source = site.outgoing_counts().source(peer().0.ip());
        assert_eq!(source.unwrap().unmatched, 1, "{case}");
    }
}

#[test]
fn a_cancel_during_a_read_ends_the_incoming_call_before_its_datagram_is_judged() {
    let incoming = |kind, flags, body: &[u8]| packet([81, 12, 1, 0, 2], kind, flags, 1, body);
    for (case, bytes) in [
        ("abort", incoming(4, 1, &(-1_i32).to_be_bytes())),
        ("request again", callback(1)),
    ] {
        for cancelled in [true, false] {
            let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), Script::default());
            let mut site = owner(&time, &draw, &cell, script.clone());
            let fs = open(&mut site, Server::File);
            let cancel = std::sync::Arc::new(Flag::default());
            let mut read = call(fs, time.deadline(), None);
            read.cancel = cancel.clone();
            site.begin(read).unwrap();
            script.read(callback(1));
            site.turn();
            site.turn();
            assert_eq!(script.writes().len(), 2, "{case}: request and answer");
            script.read(bytes.clone());
            if cancelled {
                script.during_next_read(move || cancel.fire());
            }
            site.turn();
            // With its sponsor gone, the answered call is no longer known.
            let source = site.incoming_counts().source(peer().0.ip());
            assert_eq!(
                source.map_or(0, |source| source.unmatched),
                u64::from(cancelled),
                "{case} cancelled={cancelled}"
            );
            assert_eq!(site.take().is_some(), cancelled, "{case}");
        }
    }
}

#[test]
fn a_cancel_during_a_failed_read_ends_the_turn() {
    let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), Script::default());
    let mut site = owner(&time, &draw, &cell, script.clone());
    let fs = open(&mut site, Server::File);
    let cancel = std::sync::Arc::new(Flag::default());
    let mut read = call(fs, time.deadline(), None);
    read.cancel = cancel.clone();
    site.begin(read).unwrap();
    script.receive_error(ErrorKind::ConnectionRefused);
    script.read(reply(1, b"done"));
    script.during_next_read(move || cancel.fire());
    assert!(!site.turn());
    assert_eq!(script.unread(), 1);
    site.turn();
    assert_eq!(
        site.take().unwrap().unwrap_err(),
        CallError::Rpc(RpcError::NoReply(NoReplyCause::Cancelled))
    );
    assert_eq!(script.unread(), 1);
}

#[test]
fn a_cancel_during_a_send_outranks_all_but_a_late_hand_off() {
    for (case, cause) in [
        ("on time", NoReplyCause::Cancelled),
        ("clock went back", NoReplyCause::Deadline),
        ("late", NoReplyCause::Deadline),
        ("no sample", NoReplyCause::Deadline),
    ] {
        let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), Script::default());
        let mut site = owner(&time, &draw, &cell, script.clone());
        let fs = open(&mut site, Server::File);
        let cancel = std::sync::Arc::new(Flag::default());
        let mut read = call(fs, time.deadline(), None);
        read.cancel = cancel.clone();
        site.begin(read).unwrap();
        let now = time.sample().unwrap();
        let mut pre = now;
        if case == "clock went back" {
            pre.awake = AwakeInstant::from_nanos(1_000_000);
        }
        time.scripted([
            Sample::Exact(now),
            Sample::Exact(pre),
            match case {
                "late" => Sample::Advance(Duration::from_secs(120)),
                "no sample" => Sample::Failed,
                _ => Sample::Exact(now),
            },
        ]);
        script.during_next_send(move || cancel.fire());
        script.read(reply(1, b"done"));
        site.turn();
        assert_eq!(
            site.take().unwrap().unwrap_err(),
            CallError::Rpc(RpcError::NoReply(cause)),
            "{case}"
        );
        assert_eq!(script.writes(), [request(1, 1)], "{case}");
    }
}

#[test]
fn publication_reports_a_cancel_before_the_failed_sample_of_the_same_read() {
    for (error, cancelled) in [(true, true), (true, false), (false, true), (false, false)] {
        let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), Script::default());
        let mut site = owner(&time, &draw, &cell, script.clone());
        let fs = open(&mut site, Server::File);
        let plan = ticket(&mut site, &script, fs, 1, time.deadline(), None);
        let result = ticket(&mut site, &script, fs, 2, time.deadline(), Some(&plan));
        let cancel = std::sync::Arc::new(Flag::default());
        if error {
            script.receive_error(ErrorKind::ConnectionRefused);
        } else {
            script.read(callback(1));
        }
        if cancelled {
            {
                let cancel = cancel.clone();
                script.during_next_read(move || cancel.fire());
            }
        }
        // The first sample checks the tickets, the second one follows the read.
        time.samples([Some(Duration::ZERO), None]);
        let cause = if cancelled {
            NotSentCause::Cancelled
        } else {
            NotSentCause::ClockFailed
        };
        assert_eq!(
            site.publish([&plan, &result], cancel.as_ref(), |_| true, "names"),
            Err(PublishError::Refused(cause)),
            "error={error} cancelled={cancelled}"
        );
    }
}

#[test]
fn a_doubtful_clock_outranks_the_passed_deadline_of_another_ticket() {
    for doubt in [true, false] {
        for step in ["hand-off", "take", "publish"] {
            let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), Script::default());
            let mut site = owner(&time, &draw, &cell, script.clone());
            let fs = open(&mut site, Server::File);
            let short = time.deadline_in(Duration::from_secs(1));
            let long = time.deadline_on(ClockKind::Awake, Duration::from_secs(120));
            // At publication the ticket with the passed deadline comes first.
            let (planned, own) = if step == "publish" {
                (short, long)
            } else {
                (long, short)
            };
            let plan = ticket(&mut site, &script, fs, 1, planned, None);
            let mut result = None;
            if step == "publish" {
                result = Some(ticket(&mut site, &script, fs, 2, own, Some(&plan)));
            } else {
                site.begin(call(fs, own, Some(&plan))).unwrap();
            }
            if step == "take" {
                script.read(reply(2, b"done"));
                site.turn();
            }
            let good = time.sample().unwrap();
            time.advance(Duration::from_secs(1));
            let mut now = time.sample().unwrap();
            now.doubt.awake += u64::from(doubt);
            let handed = step == "take";
            let error = match step {
                "hand-off" => {
                    time.scripted([good, now].map(Sample::Exact));
                    site.turn();
                    site.take().unwrap().unwrap_err()
                }
                "take" => {
                    // The completion ACK takes the first sample.
                    time.scripted([now, now].map(Sample::Exact));
                    site.take().unwrap().unwrap_err()
                }
                _ => {
                    time.scripted([Sample::Exact(now)]);
                    let cancel = Flag::default();
                    let tickets = [&plan, result.as_ref().unwrap()];
                    let Err(PublishError::Refused(cause)) =
                        site.publish(tickets, &cancel, |_| true, ())
                    else {
                        panic!("published doubt={doubt}")
                    };
                    CallError::Rpc(RpcError::NotSent(cause))
                }
            };
            let expected = match (handed, doubt) {
                (true, true) => RpcError::NoReply(NoReplyCause::ClockFailed),
                (true, false) => RpcError::NoReply(NoReplyCause::Deadline),
                (false, true) => RpcError::NotSent(NotSentCause::ClockFailed),
                (false, false) => RpcError::NotSent(NotSentCause::Deadline),
            };
            assert_eq!(error, CallError::Rpc(expected), "{step} doubt={doubt}");
        }
    }
}

#[test]
fn a_location_call_ends_at_the_entry_of_a_closing_that_spares_it() {
    let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), Script::default());
    let mut site = owner(&time, &draw, &cell, script.clone());
    let vl = open(&mut site, Server::Location);
    let fs = open(&mut site, Server::File);
    let end = Duration::from_secs(1);
    let mut read = call(vl, time.deadline_in(end), None);
    read.server = Server::Location;
    site.begin(read).unwrap();
    site.turn();
    // Without this connection the closing has nothing to retire.
    site.close(Close::Connection(fs));
    time.advance(end);
    site.close(Close::ServiceLost);
    site.close(Close::Shutdown);
    assert_eq!(
        site.take().unwrap().unwrap_err(),
        CallError::Rpc(RpcError::NoReply(NoReplyCause::Deadline))
    );
}
