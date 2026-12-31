// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

use ironafs_time::{AwakeInstant, BootInstant, Doubt, Stamp, Waited, WallTime};

use super::{Lost, Violation, check};
use crate::idle::cases::case;
use crate::idle::journal::{
    Observation, Observation::*, REQUEST_TIME, Receive, ResultCode, SECOND,
};

fn time(nanos: u64) -> Observation {
    Sample(stamp(nanos, 0, 0))
}

fn drained_request() -> Vec<Observation> {
    vec![
        time(0),
        Request(1),
        CoreEntered,
        Empty,
        Handed(1, 0),
        Checking,
        Empty,
        time(0),
    ]
}

fn stamp(nanos: u64, doubt: u64, episodes: u64) -> Stamp {
    Stamp {
        boot: BootInstant::from_nanos(nanos),
        awake: AwakeInstant::from_nanos(nanos),
        wall: WallTime::UNIX_EPOCH,
        doubt: Doubt {
            boot: doubt,
            awake: 0,
        },
        episodes,
    }
}

#[test]
fn oracle_claim_boundaries() {
    case();
    let second: u64 = SECOND.as_nanos().try_into().unwrap();
    let due: u64 = REQUEST_TIME.as_nanos().try_into().unwrap();
    let boundaries = [
        "final empty",
        "last input",
        "opening age",
        "stop",
        "deadline",
    ];
    for (rule, accepted) in boundaries
        .into_iter()
        .flat_map(|rule| [(rule, false), (rule, true)])
    {
        let bad = |boundary| rule == boundary && !accepted;
        let hand = due - second / 2;
        let opening = if rule == "opening age" {
            hand - second + u64::from(accepted)
        } else {
            hand
        };
        let mut trace = vec![
            time(0),
            Request(1),
            CoreEntered,
            time(opening),
            Empty,
            time(hand),
        ];
        trace.extend([Handed(1, 0), Checking]);
        trace.extend(bad("stop").then_some(Stop));
        trace.extend((!bad("final empty")).then_some(Empty));
        // The specification permits unread arrivals after the final empty.
        trace.push(Queued(Receive::Interrupted));
        trace.extend(bad("last input").then_some(Input(Receive::Interrupted)));
        trace.push(time(due - u64::from(!bad("deadline"))));
        trace.push(Claimed);
        let code = if rule == "final empty" {
            ResultCode::Absent(0)
        } else {
            ResultCode::Value(0)
        };
        for written in [true, false] {
            trace.push(Write(1, code, written));
            let expected = if accepted {
                Ok(vec![])
            } else if bad("stop") {
                Err(Violation::RequestJournal(1))
            } else {
                Err(Violation::StaleClaim(1))
            };
            assert_eq!(
                check(&trace),
                expected,
                "checker boundary {rule}, accepted write {written}"
            );
            trace.pop();
        }
    }
}

#[test]
fn checker_keeps_other_losses_after_one_is_reported() {
    case();
    let mut trace = [
        time(0),
        Request(7),
        CoreEntered,
        Drop(1),
        Drop(2),
        Queued(Receive::Error(Some(1))),
        Input(Receive::Error(Some(1))),
        Empty,
        Handed(7, 1),
        Checking,
        Empty,
        time(0),
        Claimed,
        Write(7, ResultCode::Value(1), true),
    ];
    for accepted in [true, false] {
        *trace.last_mut().unwrap() = Write(7, ResultCode::Value(1), accepted);
        assert_eq!(check(&trace), Ok(vec![Lost(7, [2].into())]));
    }
}

#[test]
fn oracle_each_fence_crosses_the_handoff() {
    use crate::idle::wire::control;

    case();
    let mut carrier = control(2, 0);
    carrier.report = Some(1);
    let input = |packet: Receive| vec![Queued(packet.clone()), Input(packet)];
    for (source, events) in [
        ("episode", vec![Sample(stamp(10, 0, 1))]),
        ("boot doubt", vec![Sample(stamp(9, 1, 1))]),
        ("socket gap", vec![time(1_000_000_010)]),
        ("location", vec![Location(Some(1), Some(2))]),
        ("route", vec![Route]),
        ("counted packet", input(Receive::Packet(control(3, 0)))),
        ("receive error", input(Receive::Error(None))),
        ("loss report", input(Receive::Packet(carrier))),
    ] {
        let claim_sample = events
            .iter()
            .rev()
            .find(|event| matches!(event, Sample(_)))
            .cloned()
            .unwrap_or_else(|| time(10));
        let clean = [
            vec![time(10)],
            events,
            vec![
                Request(1),
                CoreEntered,
                Empty,
                Handed(1, 1),
                Checking,
                Empty,
                claim_sample,
                Claimed,
                Write(1, ResultCode::Value(1), true),
            ],
        ];
        let crossed = [&clean[0][..], &clean[2][..4], &clean[1], &clean[2][4..]];
        assert_eq!(
            check(&crossed.concat()),
            Err(Violation::StaleClaim(1)),
            "{source}"
        );
        assert_eq!(check(&clean.concat()), Ok(vec![]), "{source}");
    }
}

#[test]
fn oracle_requires_value_at_least_as_new_as_received_change() {
    case();
    let mut change = crate::idle::wire::control(3, 0);
    change.change = Some(1);
    let input = Receive::Packet(change);
    let mut trace = vec![
        time(0),
        Request(1),
        CoreEntered,
        Queued(input.clone()),
        Input(input),
        Empty,
        Handed(1, 0),
        Checking,
        Empty,
        time(0),
        Claimed,
    ];
    trace.push(Write(1, ResultCode::Value(0), true));
    assert_eq!(check(&trace), Err(Violation::StaleClaim(1)));
    *trace.last_mut().unwrap() = Write(1, ResultCode::Value(1), true);
    assert_eq!(check(&trace), Ok(vec![]));
}

#[test]
fn oracle_boot_doubt_ends_open_deadline() {
    case();
    let mut trace = [
        time(10),
        Request(1),
        Sample(stamp(9, 1, 1)),
        CoreEntered,
        Empty,
        Handed(1, 0),
        Checking,
        Empty,
        Sample(stamp(9, 1, 1)),
        Claimed,
        Write(1, ResultCode::Value(0), true),
    ];
    assert_eq!(check(&trace), Err(Violation::StaleClaim(1)));
    trace.swap(1, 2);
    assert_eq!(check(&trace), Ok(vec![]));
}

#[test]
fn oracle_request_cannot_reopen_or_write_twice() {
    case();
    let prefix = drained_request();
    let mut reopened = prefix.clone();
    reopened.push(Request(1));
    assert_eq!(check(&reopened), Err(Violation::RequestJournal(1)));
    for accepted in [true, false] {
        let mut trace = prefix.clone();
        trace.extend([Claimed, Write(1, ResultCode::Value(0), accepted)]);
        assert_eq!(check(&trace), Ok(vec![]));
        trace.push(Write(1, ResultCode::Value(0), accepted));
        assert_eq!(check(&trace), Err(Violation::RequestJournal(1)));
        *trace.last_mut().unwrap() = Claimed;
        trace.push(Write(1, ResultCode::Value(0), accepted));
        assert!(check(&trace).is_err());
    }
}

#[test]
fn oracle_matches_request_occurrences_and_rejects_arrival_after_stop() {
    case();
    let local = Write(1, ResultCode::DriverSuccess, true);
    let retired = [Request(1), local.clone(), Request(1), local];
    assert_eq!(check(&retired), Ok(vec![]));
    let replacement = [Request(1), CoreEntered, Checking, Request(2)];
    assert_eq!(check(&replacement), Err(Violation::RequestJournal(2)));
    let after_stop = [
        Request(1),
        Stop,
        Write(1, ResultCode::Interrupted, true),
        Request(2),
    ];
    assert_eq!(check(&after_stop), Err(Violation::RequestJournal(2)));
    assert_eq!(
        check(&[
            NoReply(1),
            NoReply(1),
            Request(1),
            Stop,
            Write(1, ResultCode::Interrupted, true)
        ]),
        Ok(vec![])
    );
    assert_eq!(
        check(&[Stop, NoReply(1)]),
        Err(Violation::RequestJournal(1))
    );
    assert_eq!(
        check(&[Request(1), NoReply(2)]),
        Err(Violation::RequestJournal(2))
    );

    let mut server = drained_request();
    server.extend([Claimed, Write(1, ResultCode::Value(0), true)]);
    let mut reused = server.clone();
    reused.extend([
        Request(1),
        CoreEntered,
        Checking,
        Empty,
        time(0),
        Claimed,
        Write(1, ResultCode::Value(0), true),
    ]);
    assert_eq!(check(&reused), Err(Violation::StaleClaim(1)));
    let mut reused = server.clone();
    reused.extend(server);
    assert_eq!(check(&reused), Ok(vec![]));
}

#[test]
fn oracle_requires_an_empty_and_owner_sample_during_the_final_check() {
    case();
    let mut trace = vec![
        time(0),
        Request(1),
        CoreEntered,
        Empty,
        Handed(1, 0),
        Empty,
        Checking,
        time(0),
        Claimed,
        Write(1, ResultCode::Value(0), true),
    ];
    assert_eq!(check(&trace), Err(Violation::StaleClaim(1)));
    let sample_position = trace.len() - 3;
    trace[sample_position] = Empty;
    assert_eq!(check(&trace), Err(Violation::StaleClaim(1)));
    trace.insert(sample_position + 1, WorldSample(stamp(0, 0, 0)));
    assert_eq!(check(&trace), Err(Violation::StaleClaim(1)));
    trace.insert(sample_position + 1, time(0));
    assert_eq!(check(&trace), Ok(vec![]));
}

#[test]
fn oracle_refuses_handoff_after_stop() {
    case();
    let trace = [time(0), Request(1), Empty, Stop, Handed(1, 0)];
    assert_eq!(check(&trace), Err(Violation::StaleClaim(1)));
}

#[test]
fn oracle_handoff_needs_the_open_request_and_live_deadline() {
    case();
    let due = REQUEST_TIME.as_nanos().try_into().unwrap();
    let request = [time(0), Request(1), Empty];
    for (prefix, id, expected) in [
        (vec![time(0), Empty], 1, Err(Violation::RequestJournal(1))),
        (
            [&request[..], &[Write(1, ResultCode::TimedOut, true)]].concat(),
            1,
            Err(Violation::RequestJournal(1)),
        ),
        (request.to_vec(), 2, Err(Violation::RequestJournal(2))),
        (
            [&request[..], &[time(due), Empty]].concat(),
            1,
            Err(Violation::StaleClaim(1)),
        ),
        (
            [&request[..], &[Sample(stamp(0, 1, 1)), Empty]].concat(),
            1,
            Err(Violation::StaleClaim(1)),
        ),
        (
            [&request[..], &[time(due - 1), Empty]].concat(),
            1,
            Ok(vec![]),
        ),
    ] {
        let mut trace = prefix;
        trace.push(Handed(id, 0));
        assert_eq!(check(&trace), expected, "{trace:?}");
    }
}

#[test]
fn oracle_uses_the_claim_boundary_for_stop_and_deadline() {
    case();
    let due = REQUEST_TIME.as_nanos().try_into().unwrap();
    for after_claim in [Stop, time(due)] {
        let failure = if matches!(after_claim, Stop) {
            Violation::RequestJournal(1)
        } else {
            Violation::StaleClaim(1)
        };
        let mut trace = [
            time(0),
            Request(1),
            CoreEntered,
            time(due - 1),
            Empty,
            Handed(1, 0),
            Checking,
            Empty,
            time(due - 1),
            Claimed,
            after_claim,
            Write(1, ResultCode::Value(0), true),
        ];
        assert_eq!(check(&trace), Ok(vec![]));
        let at = trace.len() - 3;
        trace.swap(at, at + 1);
        assert_eq!(check(&trace), Err(failure));
    }
}

#[test]
fn oracle_claim_is_one_step() {
    case();
    for code in [ResultCode::Value(0), ResultCode::DeviceError(-5)] {
        let mut trace = drained_request();
        trace.extend([Claimed, Queued(Receive::Interrupted), Write(1, code, true)]);
        assert_eq!(check(&trace), Ok(vec![]), "{trace:?}");
        for inserted in [
            Sent,
            Input(Receive::Interrupted),
            Empty,
            Route,
            Location(Some(1), Some(2)),
            Wait(Waited::ClockFailed),
            Handed(1, 0),
            DiscardFileAttempt,
            Request(2),
            Claimed,
        ] {
            let mut broken = trace.clone();
            broken.insert(trace.len() - 1, inserted);
            assert_eq!(
                check(&broken),
                Err(Violation::RequestJournal(1)),
                "{broken:?}"
            );
        }
    }
}

#[test]
fn oracle_refuses_handoff_or_send_during_last_check() {
    case();
    let mut trace = drained_request();
    trace.extend([Claimed, Write(1, ResultCode::Value(0), true)]);
    let at = trace
        .iter()
        .position(|event| matches!(event, Checking))
        .unwrap();
    trace.insert(at, Sent);
    assert_eq!(check(&trace), Ok(vec![]));
    trace.swap(at, at + 1);
    assert_eq!(check(&trace), Err(Violation::StaleClaim(1)), "{trace:?}");
    trace[at + 1] = Handed(1, 0);
    assert_eq!(check(&trace), Err(Violation::StaleClaim(1)), "{trace:?}");
}

#[test]
fn oracle_world_stop_allows_only_one_receive_already_in_hand() {
    case();
    assert_eq!(check(&[WorldStop, NoReply(1), Stop]), Ok(vec![]));
    let local = Write(1, ResultCode::DriverSuccess, true);
    for trace in [
        vec![WorldStop, NoReply(1), WorldStop, NoReply(2)],
        vec![WorldStop, Request(1), local.clone(), Request(2)],
        vec![Request(1), WorldStop, local, NoReply(2)],
    ] {
        assert_eq!(
            check(&trace),
            Err(Violation::RequestJournal(2)),
            "{trace:?}"
        );
    }
    let mut claimed = drained_request();
    claimed.extend([Claimed, WorldStop, Write(1, ResultCode::Value(0), true)]);
    assert_eq!(check(&claimed), Ok(vec![]));
    claimed.push(NoReply(2));
    assert_eq!(check(&claimed), Err(Violation::RequestJournal(2)));
}

#[test]
fn oracle_no_result_can_be_newly_claimed_after_observed_stop() {
    case();
    for kind in [
        ResultCode::Interrupted,
        ResultCode::TimedOut,
        ResultCode::Stale,
        ResultCode::Released,
        ResultCode::SocketGap,
        ResultCode::Value(0),
        ResultCode::Absent(0),
        ResultCode::Unversioned,
        ResultCode::Access,
        ResultCode::Local(-5),
        ResultCode::Error(-5),
        ResultCode::DeviceError(-4),
    ] {
        let mut trace = drained_request();
        trace.extend([Stop, Claimed, Write(1, kind, true)]);
        assert_eq!(check(&trace), Err(Violation::RequestJournal(1)), "{kind:?}");
    }
    for kind in [ResultCode::Interrupted, ResultCode::DeviceError(-4)] {
        let write = Write(1, kind, true);
        let mut trace = drained_request();
        trace.extend([Claimed, Stop, write.clone()]);
        assert_eq!(check(&trace), Ok(vec![]));
        assert_eq!(check(&[Request(1), CoreEntered, Stop, write]), Ok(vec![]));
    }
}

#[test]
fn oracle_cutoff_ends_an_outstanding_claim_without_a_write() {
    case();
    let mut trace = drained_request();
    trace.extend([Claimed, Cutoff]);
    assert_eq!(check(&trace), Ok(vec![]));
    trace.push(Write(1, ResultCode::Value(0), true));
    assert_eq!(check(&trace), Err(Violation::RequestJournal(1)));
}

#[test]
fn oracle_cutoff_can_abandon_only_an_ordered_live_claim() {
    case();
    for claim in [Claimed, ErrorClaimed, TimeoutClaimed] {
        let mut trace = drained_request();
        trace.extend([claim.clone(), Cutoff]);
        assert_eq!(check(&trace), Ok(vec![]));

        let mut unchecked = trace.clone();
        unchecked.retain(|event| !matches!(event, Checking));
        assert_eq!(check(&unchecked), Err(Violation::RequestJournal(1)));

        for stop in [Stop, TerminalStop, WorldStop] {
            let mut stopped = drained_request();
            stopped.extend([stop, claim.clone(), Cutoff]);
            assert_eq!(check(&stopped), Err(Violation::RequestJournal(1)));
        }

        let mut late = drained_request();
        late.extend([time(20_000_000_000), claim.clone(), Cutoff]);
        let expected = if matches!(claim, TimeoutClaimed) {
            Ok(vec![])
        } else {
            Err(Violation::StaleClaim(1))
        };
        assert_eq!(check(&late), expected, "{claim:?}");

        let mut sent = drained_request();
        sent.extend([claim, Sent, Cutoff]);
        assert_eq!(check(&sent), Err(Violation::RequestJournal(1)));
    }
}

#[test]
fn oracle_timeout_claim_must_precede_world_stop_for_every_ending() {
    case();
    let prefix = [
        time(0),
        Request(1),
        CoreEntered,
        time(20_000_000_000),
        Checking,
    ];
    for ending in [
        Write(1, ResultCode::TimedOut, true),
        Write(1, ResultCode::DeviceError(-110), true),
        Cutoff,
    ] {
        for (order, expected) in [
            ([TimeoutClaimed, WorldStop], Ok(vec![])),
            (
                [WorldStop, TimeoutClaimed],
                Err(Violation::RequestJournal(1)),
            ),
        ] {
            let mut trace = prefix.to_vec();
            trace.extend(order);
            trace.push(ending.clone());
            assert_eq!(check(&trace), expected, "{trace:?}");
        }
    }
}

#[test]
fn oracle_requires_a_claim_and_its_write() {
    case();
    assert!(check(&[Claimed]).is_err());
    for tail in [
        vec![Claimed],
        vec![Write(1, ResultCode::Value(0), true)],
        vec![Write(1, ResultCode::Absent(0), true)],
        vec![Claimed, Write(2, ResultCode::TimedOut, true)],
    ] {
        let mut trace = drained_request();
        trace.extend(tail);
        assert!(check(&trace).is_err(), "{trace:?}");
    }
    let ordinary_stop = [Request(1), Stop, Write(1, ResultCode::Interrupted, true)];
    assert_eq!(check(&ordinary_stop), Ok(vec![]));
}

#[test]
fn oracle_attributes_loss_at_claim() {
    case();
    let mut trace = drained_request();
    let claim = trace.len();
    trace.extend([Claimed, Drop(1), Write(1, ResultCode::Value(0), true)]);
    assert_eq!(check(&trace), Ok(vec![]));
    trace.swap(claim, claim + 1);
    assert_eq!(check(&trace), Ok(vec![Lost(1, [1].into())]));
}

#[test]
fn oracle_device_refusal_stops_future_writes_and_handoffs() {
    case();
    let mut trace = vec![time(0), Request(1)];
    trace.extend([Write(1, ResultCode::TimedOut, false), Request(2), Empty]);
    trace.push(Handed(2, 0));
    assert_eq!(check(&trace), Err(Violation::RequestJournal(2)));
    trace.pop();
    trace.extend([Claimed, Write(2, ResultCode::Interrupted, true)]);
    assert_eq!(check(&trace), Err(Violation::RequestJournal(2)));
}

#[test]
fn oracle_refuses_stale_handoff_even_on_error() {
    case();
    let mut trace = vec![time(0), Request(1), Empty, time(1_000_000_000)];
    trace.extend([Handed(1, 0), Claimed, Write(1, ResultCode::TimedOut, true)]);
    assert_eq!(check(&trace), Err(Violation::StaleClaim(1)));
}

#[test]
fn oracle_requires_an_empty_receive_after_the_last_handoff() {
    case();
    let fault = Queued(Receive::Packet(super::super::wire::question(4, 1, 213)));
    for pending in [None, Some(fault)] {
        let mut trace = drained_request();
        trace.push(Handed(1, 0));
        trace.extend(pending);
        trace.extend([Claimed, Write(1, ResultCode::Value(0), true)]);
        assert_eq!(check(&trace), Err(Violation::StaleClaim(1)));
    }
}

#[test]
fn oracle_keeps_the_fence_at_the_first_handoff() {
    case();
    let mut trace = vec![time(0), Request(1), CoreEntered, Empty, Handed(1, 0), Empty];
    trace.extend([
        Route,
        Handed(1, 0),
        Checking,
        Empty,
        time(0),
        Claimed,
        Write(1, ResultCode::Value(0), true),
    ]);
    assert_eq!(check(&trace), Err(Violation::StaleClaim(1)));
}

#[test]
fn oracle_discards_one_crossed_opening_without_refreshing_the_deadline() {
    case();
    let start = [time(0), Request(1), CoreEntered, Empty, Handed(1, 7)];
    let mut clean = start.to_vec();
    clean.push(DiscardFileAttempt);
    assert_eq!(check(&clean), Err(Violation::RequestJournal(1)));

    let due = REQUEST_TIME.as_nanos().try_into().unwrap();
    let mut repeat = start.to_vec();
    repeat.extend([
        Route,
        time(due - 250_000_000),
        DiscardFileAttempt,
        Empty,
        Handed(1, 1),
    ]);
    let mut twice = repeat.clone();
    twice.extend([Route, DiscardFileAttempt]);
    assert_eq!(check(&twice), Err(Violation::RequestJournal(1)));

    for (claim_time, expected) in [(due - 1, Ok(vec![])), (due, Err(Violation::StaleClaim(1)))] {
        let mut trace = repeat.clone();
        trace.extend([
            Checking,
            Empty,
            time(claim_time),
            Claimed,
            Write(1, ResultCode::Value(1), true),
        ]);
        assert_eq!(check(&trace), expected, "claim at {claim_time}");
    }
}

#[test]
fn oracle_requires_a_live_claim_for_unversioned_server_results() {
    case();
    for code in [ResultCode::Unversioned, ResultCode::Error(-2)] {
        let write = Write(2, code, true);
        assert_eq!(
            check(&[time(0), Request(2), write.clone()]),
            Err(Violation::RequestJournal(2))
        );
        assert_eq!(
            check(&[time(0), Request(2), time(25_000_000_000), Claimed, write]),
            Err(Violation::StaleClaim(2))
        );
    }
}

#[test]
fn oracle_clock_failure_refuses_an_owed_reply() {
    case();
    for failure in [OwnerSampleFailed, Wait(Waited::ClockFailed)] {
        let mut trace = vec![time(0), Request(1), failure];
        trace.push(Write(1, ResultCode::TimedOut, true));
        assert_eq!(check(&trace), Err(Violation::RequestJournal(1)));
    }
}

#[test]
fn oracle_does_not_resume_after_an_owner_clock_failure() {
    case();
    for failure in [OwnerSampleFailed, Wait(Waited::ClockFailed)] {
        let mut trace = vec![time(0), failure.clone()];
        trace.extend(drained_request());
        trace.extend([Claimed, Write(1, ResultCode::Value(0), true)]);
        assert_eq!(check(&trace), Err(Violation::RequestJournal(1)));

        let trace = [
            time(0),
            Request(1),
            failure,
            Claimed,
            Write(1, ResultCode::TimedOut, true),
        ];
        assert_eq!(check(&trace), Err(Violation::RequestJournal(1)));
    }
}

#[test]
fn oracle_keeps_only_the_write_claimed_before_an_owner_sample_failed() {
    case();
    let mut trace = drained_request();
    trace.extend([
        Claimed,
        OwnerSampleFailed,
        Write(1, ResultCode::Value(0), true),
    ]);
    assert_eq!(check(&trace), Ok(vec![]));
    trace.push(Write(1, ResultCode::Value(0), true));
    assert_eq!(check(&trace), Err(Violation::RequestJournal(1)));
}

#[test]
fn oracle_distinguishes_world_only_sample_failure_from_stop() {
    case();
    let recovered = [
        WorldSampleFailed,
        time(0),
        Request(1),
        Claimed,
        Write(1, ResultCode::Local(0), true),
    ];
    assert_eq!(check(&recovered), Ok(vec![]));

    let mut trace = drained_request();
    trace.extend([
        WorldSampleFailed,
        time(0),
        Empty,
        Claimed,
        Write(1, ResultCode::Value(0), true),
    ]);
    assert_eq!(check(&trace), Err(Violation::StaleClaim(1)));
}

#[test]
fn oracle_local_deadline_does_not_require_socket_evidence() {
    case();
    let local = Write(1, ResultCode::Local(-13), true);
    assert_eq!(
        check(&[time(0), Request(1), Claimed, local.clone()]),
        Ok(vec![])
    );
    assert_eq!(
        check(&[time(0), Request(1), local.clone()]),
        Err(Violation::RequestJournal(1))
    );
    assert_eq!(
        check(&[time(0), Request(1), time(20_000_000_000), Claimed, local]),
        Err(Violation::StaleClaim(1))
    );
}

#[test]
fn oracle_refuses_datagram_sends_after_stop_without_a_request() {
    case();
    assert_eq!(check(&[Sent, Stop, Sent]), Err(Violation::SocketJournal));
    assert_eq!(
        check(&[Sent, OwnerSampleFailed, Sent]),
        Err(Violation::SocketJournal)
    );
}

#[test]
fn oracle_requires_a_server_claim_for_access() {
    case();
    let mut trace = drained_request();
    trace.push(Write(1, ResultCode::Access, true));
    assert_eq!(check(&trace), Err(Violation::RequestJournal(1)));
    let claim = trace.len() - 1;
    trace.insert(claim, Claimed);
    assert_eq!(check(&trace), Ok(vec![]));
    trace.insert(claim, Route);
    assert_eq!(check(&trace), Err(Violation::StaleClaim(1)));
}

#[test]
fn oracle_allows_a_deadline_only_error_with_a_queued_packet() {
    case();
    let mut trace = vec![
        time(0),
        Request(1),
        CoreEntered,
        Empty,
        Handed(1, 0),
        Queued(Receive::Packet(crate::idle::wire::question(4, 1, 213))),
        Checking,
        Claimed,
        Write(1, ResultCode::DeviceError(-5), true),
    ];
    assert_eq!(check(&trace), Ok(vec![]));

    for (claim, now, code) in [
        (ErrorClaimed, 0, ResultCode::DeviceError(-5)),
        (TimeoutClaimed, 20_000_000_000, ResultCode::TimedOut),
    ] {
        let mut deadline_only = trace[..trace.len() - 2].to_vec();
        deadline_only.extend([Sent, time(now), claim, Write(1, code, true)]);
        assert_eq!(check(&deadline_only), Ok(vec![]), "{deadline_only:?}");
    }

    // The finite model's server-error label still needs the full proof.
    *trace.last_mut().unwrap() = Write(1, ResultCode::Error(-5), true);
    assert_eq!(check(&trace), Err(Violation::StaleClaim(1)));
    *trace.last_mut().unwrap() = Write(1, ResultCode::DeviceError(-5), true);
    trace.insert(
        trace.len() - 1,
        Input(Receive::Packet(crate::idle::wire::question(4, 1, 213))),
    );
    assert_eq!(check(&trace), Err(Violation::RequestJournal(1)));
}

#[test]
fn oracle_device_error_requires_a_check_or_stop_for_a_core_request() {
    case();
    let write = Write(1, ResultCode::DeviceError(-116), true);
    assert_eq!(check(&[Request(1), write.clone()]), Ok(vec![]));
    for claim in [None, Some(Claimed), Some(ErrorClaimed)] {
        let mut trace = vec![Request(1), CoreEntered];
        trace.extend(claim);
        trace.push(write.clone());
        assert_eq!(check(&trace), Err(Violation::RequestJournal(1)));
    }
    for event in [Checking, Stop] {
        assert_eq!(
            check(&[Request(1), CoreEntered, event, write.clone()]),
            Ok(vec![])
        );
    }
}

#[test]
fn oracle_driver_local_writes_need_one_request_and_no_core_claim() {
    case();
    let success = Write(1, ResultCode::DriverSuccess, true);
    assert_eq!(check(&[Request(1), success.clone()]), Ok(vec![]));
    assert_eq!(
        check(&[Request(1), CoreEntered, success]),
        Err(Violation::RequestJournal(1))
    );

    let error = Write(1, ResultCode::DeviceError(-95), true);
    assert_eq!(check(&[Request(1), error.clone()]), Ok(vec![]));
    assert_eq!(
        check(std::slice::from_ref(&error)),
        Err(Violation::RequestJournal(1))
    );
    assert_eq!(
        check(&[Request(1), error.clone(), error.clone()]),
        Err(Violation::RequestJournal(1))
    );
    for claim in [Claimed, ErrorClaimed] {
        assert_eq!(
            check(&[Request(1), claim, error.clone()]),
            Err(Violation::RequestJournal(1))
        );
    }
}

#[test]
fn oracle_refuses_either_error_claim_after_either_stop() {
    case();
    for stop in [Stop, TerminalStop] {
        for claim in [Claimed, ErrorClaimed] {
            let trace = [
                Request(1),
                CoreEntered,
                Checking,
                stop.clone(),
                claim,
                Write(1, ResultCode::DeviceError(-4), true),
            ];
            assert_eq!(
                check(&trace),
                Err(Violation::RequestJournal(1)),
                "{trace:?}"
            );
        }
    }
}

#[test]
fn oracle_allows_only_a_preterminal_error_claim_to_write_at_stop() {
    case();
    let write = Write(1, ResultCode::DeviceError(-110), true);
    let mut trace = vec![
        Request(1),
        CoreEntered,
        Checking,
        ErrorClaimed,
        TerminalStop,
        write,
    ];
    assert_eq!(check(&trace), Ok(vec![]));
    trace.remove(3);
    assert_eq!(check(&trace), Err(Violation::RequestJournal(1)));
}

#[test]
fn oracle_server_success_needs_a_valid_sample_and_deadline() {
    case();
    let mut trace = drained_request();
    trace.extend([
        WorldSampleFailed,
        Claimed,
        Write(1, ResultCode::Value(0), true),
    ]);
    assert_eq!(check(&trace), Err(Violation::StaleClaim(1)));

    let trace = [WorldSampleFailed, Request(1), time(0), Empty, Handed(1, 0)];
    assert_eq!(check(&trace), Err(Violation::StaleClaim(1)));
}

#[test]
fn oracle_error_claim_does_not_authorise_server_success() {
    case();
    for code in [ResultCode::Value(0), ResultCode::Unversioned] {
        let trace = drained_request();
        for (claim, expected) in [
            (Claimed, Ok(vec![])),
            (ErrorClaimed, Err(Violation::RequestJournal(1))),
            (TimeoutClaimed, Err(Violation::RequestJournal(1))),
        ] {
            let mut claimed = trace.clone();
            claimed.extend([claim, Write(1, code, true)]);
            assert_eq!(check(&claimed), expected);
        }
    }
}
