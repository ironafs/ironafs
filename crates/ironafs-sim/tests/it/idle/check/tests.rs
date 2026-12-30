// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

use ironafs_time::{AwakeInstant, BootInstant, Doubt, WallTime};

use super::{Observation::*, *};
use crate::idle::cases::case;

fn time(nanos: u64) -> Observation {
    stamp(nanos, 0, 0)
}

fn drained_request() -> Vec<Observation> {
    vec![time(0), Request(1), Empty, Handed(1, 0), Empty]
}

fn stamp(nanos: u64, doubt: u64, episodes: u64) -> Observation {
    Sample(Stamp {
        boot: BootInstant::from_nanos(nanos),
        awake: AwakeInstant::from_nanos(nanos),
        wall: WallTime::UNIX_EPOCH,
        doubt: Doubt {
            boot: doubt,
            awake: 0,
        },
        episodes,
    })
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
        let mut trace = vec![time(0), Request(1), time(opening), Empty, time(hand)];
        trace.push(Handed(1, 0));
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
        Drop(1),
        Drop(2),
        Queued(Receive::Error(Some(1))),
        Input(Receive::Error(Some(1))),
        Empty,
        Handed(7, 1),
        Empty,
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
        ("episode", vec![stamp(10, 0, 1)]),
        ("boot doubt", vec![stamp(9, 1, 1)]),
        ("socket gap", vec![time(1_000_000_010)]),
        ("location", vec![Location(Some(1), Some(2))]),
        ("route", vec![Route]),
        ("counted packet", input(Receive::Packet(control(3, 0)))),
        ("receive error", input(Receive::Error(None))),
        ("loss report", input(Receive::Packet(carrier))),
    ] {
        let clean = [
            vec![time(10)],
            events,
            vec![
                Request(1),
                Empty,
                Handed(1, 1),
                Empty,
                Claimed,
                Write(1, ResultCode::Value(1), true),
            ],
        ];
        let crossed = [&clean[0][..], &clean[2][..3], &clean[1], &clean[2][3..]];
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
        Queued(input.clone()),
        Input(input),
        Empty,
        Handed(1, 0),
        Empty,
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
        stamp(9, 1, 1),
        Empty,
        Handed(1, 0),
        Empty,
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
            [&request[..], &[stamp(0, 1, 1), Empty]].concat(),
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
        let mut trace = [
            time(0),
            Request(1),
            time(due - 1),
            Empty,
            Handed(1, 0),
            Empty,
            Claimed,
            after_claim,
            Write(1, ResultCode::Value(0), true),
        ];
        assert_eq!(check(&trace), Ok(vec![]));
        trace.swap(6, 7);
        assert_eq!(check(&trace), Err(Violation::StaleClaim(1)));
    }
}

#[test]
fn oracle_claim_is_one_step() {
    case();
    for inserted in [
        Input(Receive::Interrupted),
        Empty,
        Route,
        Location(Some(1), Some(2)),
        Wait(Waited::ClockFailed),
        Handed(1, 0),
        Request(2),
        Claimed,
    ] {
        let mut trace = drained_request();
        trace.extend([Claimed, Queued(Receive::Interrupted), inserted]);
        trace.push(Write(1, ResultCode::Value(0), true));
        let expected = Err(Violation::RequestJournal(1));
        assert_eq!(check(&trace), expected, "{trace:?}");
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
    trace.extend([Claimed, Drop(1), Write(1, ResultCode::Value(0), true)]);
    assert_eq!(check(&trace), Ok(vec![]));
    trace.swap(5, 6);
    assert_eq!(check(&trace), Ok(vec![Lost(1, [1].into())]));
}

#[test]
fn oracle_device_refusal_stops_future_writes_and_handoffs() {
    case();
    let mut trace = vec![time(0), Request(1)];
    trace.extend([Write(1, ResultCode::TimedOut, false), Request(2), Empty]);
    trace.push(Handed(2, 0));
    assert_eq!(check(&trace), Err(Violation::StaleClaim(2)));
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
