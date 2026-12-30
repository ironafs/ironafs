// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Request deadlines, terminal and ordinary stops, and helper bounds.

use ironafs_test_support::{Exhaustive, Source};
use ironafs_time::{ClockKind, Waited};
use std::time::Duration;

use super::*;
use crate::idle::{
    End, MountWake, REQUEST_TIME, Site, WaitFailure, check::Violation, owner::Inject,
    wire::question,
};

#[test]
fn f94_idle_empty_device_does_not_arm_helper() {
    case();
    let mut owner = start(SEED);
    owner.wire.advance(Duration::from_mins(1));
    owner.idle_turn();
    owner.wire.advance(Duration::from_mins(1));
    owner.idle_turn();
    assert_eq!(owner.exit, None);
    handed(&mut owner);
    stage(&mut owner);
    expect_claim(&mut owner, ResultCode::Value(0));
}

#[test]
fn f94_unsupported_wait_refuses_startup() {
    case();
    let mut wire = wire::Wire::new(SEED);
    wire.wake = MountWake::Unsupported;
    assert_eq!(Owner::startup(wire).unwrap_err(), End::UnsupportedWait);
}

#[test]
fn f94_only_device_readiness_permits_a_receive() {
    case();
    let mut owner = start(SEED);
    for wake in [
        MountWake::Timeout,
        MountWake::Udp,
        MountWake::Interrupted,
        MountWake::Device,
    ] {
        let from = owner.events.len();
        if wake == MountWake::Udp {
            owner.wire.push(wire::control(2, 0));
        }
        owner.wire.wake = wake;
        owner.wait(false, None);
        let events = &owner.events[from..];
        assert_eq!(
            events.contains(&Event::At(Site::Device)),
            wake == MountWake::Device,
            "{wake:?}"
        );
        if wake == MountWake::Udp {
            assert!(events.contains(&Event::Receive));
        }
    }
    handed(&mut owner);
    stage(&mut owner);
    expect_claim(&mut owner, ResultCode::Value(0));
}

#[test]
fn f95_late_reply_after_blocked_retry_uses_arrival_deadline() {
    case();
    let mut owner = start(SEED);
    owner.begin(Work::Read, false);
    let deadline = owner.boot_deadline();
    owner.wire.advance(MS);
    owner.wire.blocked = Some(wire::Send::First);
    owner.turn();
    assert!(owner.events.contains(&Event::FirstBlocked));
    assert!(owner.wire.answer.is_none());
    owner.wire.advance(MS * 19_948); // The retry is 51 ms before the arrival deadline.
    owner.turn();
    assert!(owner.events.contains(&Event::Handed(1)));
    assert_eq!(owner.boot_deadline(), deadline);
    owner.wire.advance(MS * 52);
    owner.wire.reply();
    owner.turn();
    expect_claim(&mut owner, ResultCode::TimedOut);
}

#[test]
fn f95_first_guard_expires_with_fresh_empty_evidence() {
    case();
    let mut owner = start(SEED);
    owner.begin(Work::Read, false);
    owner.wire.advance(MS * 19_999);
    owner.wire.action = Some((Site::First, Inject::Advance(MS * 2)));
    owner.turn();
    let empty = position(&owner.events, Event::Empty);
    assert!(owner.events[empty..].contains(&Event::At(Site::First)));
    assert!(!owner.events.contains(&Event::Handed(1)));
    expect_claim(&mut owner, ResultCode::TimedOut);
}

#[test]
fn f96a_clock_fault_beats_stop_and_reaches_both_roles() {
    case();
    for kind in [ClockKind::Boot, ClockKind::Awake, ClockKind::Wall] {
        for site in [Site::Entry, Site::Claim, Site::DuringWait] {
            let mut owner = eligible();
            handed(&mut owner);
            if site == Site::Claim {
                stage(&mut owner);
            } else {
                owner.wire.push(question(4, 1, 65538));
                owner
                    .wire
                    .push(owner.wire.answer.as_ref().unwrap().part(1, 2, &[0]));
                owner.receive();
                owner.receive();
                assert_eq!(owner.rx_state(), (true, 1, true));
                owner.closing_held = true;
            }
            let start = owner.events.len();
            owner.wire.action = Some((site, Inject::StopAndFault(End::Signal, kind)));
            match site {
                Site::Entry => owner.turn(),
                Site::Claim => owner.claim(),
                _ => owner.wait(true, None),
            }
            let events = &owner.events[start..];
            assert!(position(events, Event::Counted) < position(events, Event::Closing));
            if site == Site::DuringWait {
                assert!(events.contains(&Event::PauseEnded(Waited::Cancelled)));
            }
            assert_eq!(owner.stop, Some(End::Clock));
            assert_eq!(owner.rx_state(), (false, 0, false));
            if owner.closing_held {
                assert!(!events.contains(&Event::Purged));
            } else {
                assert_eq!(events.last(), Some(&Event::Exit(false)));
            }
            assert!(writes(events).next().is_none());
            let len = owner.events.len();
            owner.wire.set_failing(kind, false);
            owner.turn();
            owner.wait(true, None);
            assert_eq!(owner.events.len(), len);
        }
    }
}

#[test]
fn f96a_exhaustion_and_rebind_are_terminal() {
    case();
    for (count, period, end, work) in [
        (u64::MAX, 1, End::Exhausted, Work::Read),
        (0, u64::MAX, End::Exhausted, Work::Read),
        (0, 1, End::Rebind, Work::Read),
        (0, 1, End::Rebind, Work::Release),
        (0, 1, End::Cutoff, Work::Release),
    ] {
        let mut owner = start(SEED);
        if matches!(work, Work::Read) {
            handed(&mut owner);
            stage(&mut owner);
        } else {
            owner.begin(work, false);
        }
        let n = owner.events.len();
        owner.count = count;
        owner.period = period;
        if count == u64::MAX {
            owner.wire.push(question(4, 1, 213));
            owner.claim();
        } else {
            let stop = if end == End::Exhausted {
                End::Signal
            } else {
                end
            };
            owner.wire.inject(Inject::Stop(stop));
            if matches!(work, Work::Read) {
                owner.claim();
            } else {
                owner.turn();
            }
        }
        assert_eq!(owner.stop, Some(end));
        if end == End::Cutoff {
            assert_cutoff(&owner, n);
            assert_eq!((owner.count, owner.period), (count, period));
        } else {
            assert!(owner.events[n..].contains(&Event::SocketClosed));
        }
        assert!(writes(&owner.events[n..]).next().is_none());
        assert_eq!(owner.exit, Some(false));
    }
}

#[test]
fn f96b_short_pause_fault_or_doubt_exits_without_another_wait() {
    case();
    for (fault, recovery) in [
        (Inject::ClockFault(ClockKind::Boot), None),
        (Inject::ClockFault(ClockKind::Awake), None),
        (Inject::ClockFault(ClockKind::Wall), None),
        (Inject::ClockFault(ClockKind::Wall), Some(ClockKind::Wall)),
        (Inject::Regress(ClockKind::Boot), None),
    ] {
        let mut owner = start(SEED);
        owner.wire.action = Some((Site::DuringWait, fault));
        owner.wire.recover_after_wait = recovery;
        let due = owner
            .wire
            .boot()
            .checked_add(Duration::from_micros(500))
            .unwrap();
        owner.wait(false, Some(due));
        if owner.stop.is_none() {
            handed(&mut owner);
            stage(&mut owner);
            owner.claim();
        }
        assert_eq!(owner.wire.verdict(), Ok(vec![]), "independent checker");
        let first = position(&owner.events, Event::Wait(ClockKind::Boot, 500_000));
        assert_eq!(owner.stop, Some(End::Clock));
        assert_eq!(owner.events.last(), Some(&Event::Exit(false)));
        assert!(waits(&owner.events[first + 1..]).next().is_none());
    }
}

#[test]
fn f97b_idle_stop_arms_helper_for_held_closing() {
    case();
    let mut owner = start(SEED);
    owner.closing_held = true;
    owner.wire.inject(Inject::Stop(End::Signal));
    owner.turn();
    owner.wire.inject(Inject::Suspend(Duration::from_secs(60)));
    owner.wire.advance(MS * 20_000);
    owner.wire.set_failing(ClockKind::Awake, true);
    owner.receive();
    assert_eq!(owner.stop, Some(End::Clock));
    assert_eq!(owner.period, 2);
    assert_helper_exits_after(&mut owner, Duration::from_secs(10));
}

#[test]
fn f97c_stop_before_claim_writes_the_ordered_error_after_close() {
    use ResultCode::{Interrupted, Stale, TimedOut};
    case();
    for (site, end, reply) in [
        (Site::Claim, End::Signal, Some(Interrupted)),
        (Site::Settle, End::Signal, Some(TimedOut)),
        (Site::Claim, End::Policy, Some(Stale)),
        (Site::Settle, End::Policy, Some(TimedOut)),
        (Site::Device, End::Signal, Some(Interrupted)),
        (Site::Device, End::Cutoff, None),
        (Site::Device, End::Rebind, None),
        (Site::Device, End::Clock, None),
    ] {
        let mut owner = if site == Site::Device {
            start(SEED)
        } else {
            staged()
        };
        if site == Site::Settle {
            owner.wire.advance(MS * 20_000);
        }
        let action = match end {
            End::Policy => Inject::PermitLoss,
            End::Clock => Inject::ClockFault(ClockKind::Wall),
            _ => Inject::Stop(end),
        };
        let from = owner.events.len();
        owner.wire.action = Some((site, action));
        match site {
            Site::Device => owner.begin(Work::Read, false),
            _ => owner.claim(),
        }
        assert_eq!(owner.wire.verdict(), Ok(vec![]), "independent checker");
        assert_eq!(owner.stop, Some(end));
        let events = &owner.events;
        if end == End::Cutoff {
            assert_cutoff(&owner, from);
        } else {
            let closed = position(events, Event::SocketClosed);
            assert_eq!(writes(&events[..closed]).next(), None);
        }
        assert!(writes(events).eq(reply), "{site:?} {end:?}");
        assert_eq!(owner.exit, Some(false));
    }
}

#[test]
fn f97c_stop_finishes_received_release_or_forget() {
    case();
    for (work, event, reply) in [
        (Work::Release, Event::Released, Some(ResultCode::Released)),
        (Work::Forget, Event::Forgotten, None),
    ] {
        let mut owner = start(SEED);
        owner.wire.set_failing(ClockKind::Wall, true);
        owner.begin(work, false);
        owner.wire.set_failing(ClockKind::Wall, false);
        owner.wire.inject(Inject::Stop(End::Signal));
        owner.turn();
        let events = &owner.events;
        assert!(position(events, Event::SocketClosed) < position(events, event));
        assert!(writes(events).eq(reply));
    }
}

#[test]
fn f97c_stop_after_claim_keeps_the_single_write() {
    case();
    let mut owner = staged();
    owner.wire.action = Some((Site::Write, Inject::Stop(End::Signal)));
    owner.claim();
    assert_eq!(owner.stop, Some(End::Signal));
    assert_eq!(owner.exit, Some(false));
    let write = position(&owner.events, Event::Write(1, ResultCode::Value(0)));
    assert!(position(&owner.events, Event::At(Site::Write)) < write);
    assert!(writes(&owner.events).eq([ResultCode::Value(0)]));
    assert!(
        owner
            .wire
            .write_outcomes()
            .eq([(ResultCode::Value(0), true)])
    );
    assert!(write < position(&owner.events, Event::SocketClosed));
    let before = owner.events.len();
    owner.begin(Work::Read, false);
    assert_eq!(owner.events.len(), before);
    assert_eq!(owner.wire.verdict(), Ok(vec![]));
}

#[test]
fn f59_f98a_cutoff_at_write_preempts_even_a_claimed_reply() {
    case();
    for end in [End::Cutoff, End::Signal] {
        let mut owner = staged();
        owner.wire.action = Some((Site::Write, Inject::Stop(end)));
        owner.claim();
        assert_eq!(owner.stop, Some(end));
        assert_eq!(owner.exit, Some(false));
        assert_eq!(
            owner.wire.write_outcomes().count(),
            usize::from(end == End::Signal)
        );
        assert_eq!(owner.wire.verdict(), Ok(vec![]));
    }
}

#[test]
fn f59_f98a_cutoff_can_abandon_a_timeout_replacement() {
    case();
    let mut owner = staged();
    assert_eq!(owner.staged(), Some(ResultCode::Value(0)));
    owner.wire.advance(REQUEST_TIME);
    owner.wire.action = Some((Site::Write, Inject::Stop(End::Cutoff)));
    owner.claim();
    assert_eq!(owner.stop, Some(End::Cutoff));
    assert_eq!(owner.exit, Some(false));
    assert_eq!(owner.wire.write_outcomes().count(), 0);
    assert!(
        owner
            .wire
            .observations()
            .iter()
            .any(|event| matches!(event, wire::Observation::TimeoutClaimed))
    );
    assert_eq!(owner.wire.verdict(), Ok(vec![]));
}

#[test]
fn f97c_world_signal_does_not_reject_a_forget_already_in_hand() {
    use wire::Observation;

    case();
    let mut owner = eligible();
    let from = owner.wire.observations().len();
    owner.wire.inject(Inject::Stop(End::Signal));
    owner.begin(Work::Forget, false);
    owner.shutdown(End::Signal);
    assert!(matches!(
        owner.wire.observations().get(from..),
        Some([
            Observation::WorldStop,
            Observation::NoReply(2),
            Observation::Stop
        ])
    ));
    assert!(owner.events.contains(&Event::Forgotten));
    assert_eq!(owner.wire.verdict(), Ok(vec![]));
}

#[test]
fn f96a_model_journals_accepted_sends_and_escalated_stop() {
    use wire::Observation;

    case();
    let mut owner = eligible();
    owner.wire.advance(MS * 1000);
    owner.wire.push(wire::question(4, 1, 65538));
    owner.turn();
    assert!(
        owner
            .events
            .iter()
            .any(|event| matches!(event, Event::ReplyAttempt(_, true)))
    );
    assert!(owner.events.contains(&Event::Ack));
    let sends = owner
        .events
        .iter()
        .filter(|event| {
            matches!(
                event,
                Event::Handed(_) | Event::Ack | Event::ReplyAttempt(_, true)
            )
        })
        .count();
    let observed = owner
        .wire
        .observations()
        .iter()
        .filter(|event| matches!(event, Observation::Sent))
        .count();
    assert_eq!(observed, sends);

    owner.closing_held = true;
    owner.shutdown(End::Signal);
    owner.shutdown(End::Rebind);
    let stops: Vec<_> = owner
        .wire
        .observations()
        .iter()
        .filter(|event| matches!(event, Observation::Stop | Observation::TerminalStop))
        .collect();
    assert!(
        matches!(
            stops.as_slice(),
            [Observation::Stop, Observation::TerminalStop]
        ),
        "{stops:?}"
    );
    assert_eq!(owner.wire.verdict(), Ok(vec![]));
}

#[test]
fn f97e_unaccepted_write_cannot_end_cleanly() {
    case();
    for end in [End::Zero, End::NoDevice] {
        let mut owner = staged();
        owner.short_write = true;
        owner.wire.action = Some((Site::Write, Inject::Stop(end)));
        owner.claim();
        assert_eq!(owner.stop, Some(end));
        assert_eq!(owner.exit, Some(false));
        let writes = owner.wire.write_outcomes();
        assert!(writes.eq([(ResultCode::Value(0), false)]));
    }
}

#[test]
fn recovered_unread_clock_fault_does_not_stop_a_claim() {
    case();
    let mut owner = staged();
    owner.wire.set_failing(ClockKind::Wall, true);
    owner.wire.set_failing(ClockKind::Wall, false);
    expect_claim(&mut owner, ResultCode::Value(0));
}

#[test]
fn f97d_releases_handle_and_node_holds_before_exit() {
    case();
    let mut owner = start(SEED);
    assert_eq!(owner.holds, (1, 1));
    owner.device_end(End::NoDevice);
    assert_eq!(owner.holds, (0, 0));
    assert!(
        position(&owner.events, Event::HoldsReleased) < position(&owner.events, Event::Exit(true))
    );
    let before = owner.events.len();
    owner.shutdown(End::Signal);
    assert_eq!(owner.stop, Some(End::NoDevice));
    assert_eq!(owner.events.len(), before);
}

#[test]
fn f97e_uncertain_final_write_is_attempted_once() {
    case();
    for work in [Work::Read, Work::Release] {
        let mut owner = if matches!(work, Work::Read) {
            staged()
        } else {
            start(SEED)
        };
        owner.short_write = true;
        if matches!(work, Work::Read) {
            owner.claim();
            owner.turn();
            assert_eq!(owner.stop, Some(End::DeviceError));
        } else {
            owner.begin(work, false);
            owner.shutdown(End::Signal);
            assert_eq!(owner.stop, Some(End::Signal));
        }
        assert_eq!(owner.exit, Some(false));
        assert!(owner.events.contains(&Event::SocketClosed));
        assert_eq!(writes(&owner.events).count(), 1);
    }
}

#[test]
fn f97f_device_read_decides_end_after_hint_and_preserves_earlier_stop() {
    case();
    for (end, clean) in [
        (End::Zero, true),
        (End::NoDevice, true),
        (End::DeviceError, false),
    ] {
        for hint in [
            None,
            Some(MountWake::DeviceError),
            Some(MountWake::DeviceHangup),
        ] {
            for earlier in [false, true] {
                let mut owner = start(SEED);
                if let Some(wake) = hint {
                    owner.wire.inject(Inject::DeviceEnd(end));
                    owner.wire.wake = wake;
                }
                if earlier {
                    owner.wire.inject(Inject::Stop(End::Signal));
                }
                let from = owner.events.len();
                if hint.is_some() {
                    owner.wait(false, None);
                } else {
                    owner.device_end(end);
                }
                let receives = owner.events[from..]
                    .iter()
                    .filter(|event| **event == Event::At(Site::Device));
                assert_eq!(receives.count(), usize::from(!earlier));
                assert_eq!(
                    owner.exit,
                    Some(clean && !earlier),
                    "{end:?}, hint {hint:?}, earlier {earlier}"
                );
                assert_eq!(owner.stop, Some(if earlier { End::Signal } else { end }));
            }
        }
    }
}

#[test]
fn f97f_wait_failures_stop_once_before_device_receive() {
    case();
    for failure in [
        WaitFailure::DeviceInvalid,
        WaitFailure::UdpHangup,
        WaitFailure::UdpInvalid,
        WaitFailure::StopEof,
        WaitFailure::StopHangup,
        WaitFailure::StopError,
        WaitFailure::StopInvalid,
        WaitFailure::StopRead,
        WaitFailure::Poll,
    ] {
        for stop in [None, Some(End::Signal)] {
            let mut owner = start(SEED);
            if let Some(stop) = stop {
                owner.wire.action = Some((Site::DuringWait, Inject::Stop(stop)));
            }
            owner.wire.wake = MountWake::Failed(failure);
            owner.wait(false, None);
            assert_eq!(owner.stop, stop.or(Some(End::WaitFailed(failure))));
            assert_eq!(owner.exit, Some(false));
            owner.wait(false, None);
            assert_eq!(waits(&owner.events).count(), 1);
            assert!(!owner.events.contains(&Event::At(Site::Device)));
        }
    }
}

#[test]
fn stop_precedes_work_at_each_wait_and_dispatch_boundary() {
    case();
    sweep(
        |owner, site| owner.wire.action = Some((site, Inject::Stop(End::Signal))),
        |owner, site, from| {
            let events = &owner.events[from..];
            let injected = position(events, Event::At(site));
            if site == Site::Device {
                assert!(
                    position(events, Event::At(Site::Entry))
                        < position(events, Event::At(Site::Device))
                );
            }
            assert_eq!(owner.exit, Some(false));
            assert!(!events[injected..].iter().any(|event| matches!(
                event,
                Event::Handed(_)
                    | Event::Ack
                    | Event::ReplyAttempt(..)
                    | Event::Wait(..)
                    | Event::Receive
            )));
            if site == Site::AfterWait {
                assert!(!events[injected..].contains(&Event::At(Site::Entry)));
            }
            if let Some(write) = events
                .iter()
                .position(|event| matches!(event, Event::Write(..)))
            {
                assert!(position(events, Event::SocketClosed) < write);
            }
        },
    );
}

#[test]
fn break_and_report_sweep_use_the_same_dispatch_paths() {
    use crate::idle::wire::{Observation, Receive, control};
    case();
    for report in [false, true] {
        sweep(
            |owner, site| {
                let packet = owner.wire.change(super::packets::break_packet(204));
                let input = if report {
                    owner.wire.record(Observation::Drop(1));
                    let mut carrier = control(2, 0);
                    carrier.report = Some(1);
                    carrier
                } else {
                    packet
                };
                owner.wire.action = Some((site, Inject::Input(Receive::Packet(input))));
            },
            |owner, site, _| {
                assert!(owner.wire.action.is_none());
                if site == Site::Device {
                    handed(owner);
                    stage(owner);
                    expect_claim(owner, ResultCode::Value(1));
                } else if site == Site::Claim {
                    expect_write(owner, 2, ResultCode::Value(0));
                    let lost = if report {
                        owner.wire.expect_loss(2, &[1]);
                        vec![crate::idle::check::Lost(2, [1].into())]
                    } else {
                        vec![]
                    };
                    assert_eq!(owner.wire.verdict(), Ok(lost));
                    owner.turn(); // Arrival after the last empty receive takes effect here.
                    assert_eq!(owner.count, 1);
                } else if site == Site::Settle {
                    expect_write(owner, 2, ResultCode::Stale);
                } else {
                    if owner.staged().is_none() {
                        stage(owner);
                    }
                    expect_claim(owner, ResultCode::Stale);
                }
            },
        );
    }
}

fn sweep(inject: impl Fn(&mut Owner, Site), verify: impl Fn(&mut Owner, Site, usize)) {
    let paths = [
        (Site::Entry, false),
        (Site::Ack, false),
        (Site::First, false),
        (Site::Incoming, false),
        (Site::Receive, false),
        (Site::Received, false),
        (Site::Settle, false),
        (Site::Claim, false),
        (Site::BeforeWait, false),
        (Site::Pause, true),
        (Site::DuringWait, false),
        (Site::DuringWait, true),
        (Site::AfterWait, false),
        (Site::AfterWait, true),
        (Site::Device, false),
    ];
    Exhaustive::new("idle dispatch paths", paths.len() as u64).check(
        |source: &mut Source| paths[source.usize_in(0..=paths.len() - 1)],
        |&(site, pause)| {
            let mut owner = dispatch_fixture(site);
            inject(&mut owner, site);
            let from = owner.events.len();
            match site {
                Site::Settle | Site::Claim => owner.claim(),
                Site::BeforeWait | Site::Pause | Site::DuringWait | Site::AfterWait => {
                    owner.wait(pause, None);
                }
                Site::Device => owner.idle_turn(),
                _ => owner.turn(),
            }
            verify(&mut owner, site, from);
        },
    );
}

fn dispatch_fixture(site: Site) -> Owner {
    use crate::idle::wire::control;
    let mut owner = eligible();
    match site {
        Site::First => owner.begin(Work::Read, true),
        Site::Device => {}
        _ => handed(&mut owner),
    }
    match site {
        Site::Ack => {
            owner.wire.reply();
            owner.receive();
        }
        Site::Incoming => {
            owner.wire.push(question(4, 1, 65538));
            owner.receive();
        }
        Site::Settle | Site::Claim => stage(&mut owner),
        Site::Receive | Site::Received => owner.wire.push(control(2, 0)),
        _ => {}
    }
    owner
}

#[test]
fn clock_fault_at_send_guard_stops_before_packet() {
    case();
    for site in [Site::First, Site::Incoming] {
        let mut owner = eligible();
        if site == Site::First {
            owner.begin(Work::Read, false);
        } else {
            owner.wire.push(question(4, 1, 65538));
        }
        let from = owner.events.len();
        owner.wire.action = Some((site, Inject::ClockFault(ClockKind::Wall)));
        owner.turn();
        assert_eq!(owner.stop, Some(End::Clock));
        assert!(!owner.events[from..].iter().any(|event| matches!(
            event,
            Event::Handed(_) | Event::ReplyAttempt(..) | Event::Write(..)
        )));
    }
}

#[test]
fn stop_purges_both_staged_packet_kinds() {
    case();
    let mut owner = eligible();
    handed(&mut owner);
    owner.wire.push(question(4, 1, 65538));
    owner.wire.reply();
    owner.receive();
    owner.receive();
    assert_eq!(owner.rx_state(), (false, 1, true));
    let from = owner.events.len();
    owner.wire.inject(Inject::Stop(End::Signal));
    owner.turn();
    assert_eq!(replies(&owner.events[from..]), []);
    assert!(!owner.events[from..].contains(&Event::Ack));
    assert_eq!(owner.rx_state(), (false, 0, false));
    assert!(position(&owner.events, Event::Revoked) < position(&owner.events, Event::Purged));
    assert!(position(&owner.events, Event::Purged) < position(&owner.events, Event::SocketClosed));
}

#[test]
fn cutoff_precedes_clock_fault_and_ordinary_stop() {
    case();
    let mut owner = start(SEED);
    owner.wire.inject(Inject::Stop(End::Cutoff));
    owner.wire.inject(Inject::Stop(End::Signal));
    owner.turn();
    assert_eq!(owner.stop, Some(End::Cutoff));
    assert_cutoff(&owner, 0);

    let mut owner = eligible();
    handed(&mut owner);
    stage(&mut owner);
    let from = owner.events.len();
    owner.wire.inject(Inject::Stop(End::Signal));
    owner.wire.action = Some((
        Site::Settle,
        Inject::StopAndFault(End::Cutoff, ClockKind::Boot),
    ));
    owner.claim();
    assert_eq!(owner.stop, Some(End::Cutoff));
    assert_eq!(owner.exit, Some(false));
    assert!(writes(&owner.events[from..]).next().is_none());
    assert_cutoff(&owner, from);
}

fn assert_cutoff(owner: &Owner, from: usize) {
    let events = &owner.events[from..];
    let stop = position(events, Event::Stop(End::Cutoff));
    assert_eq!(
        &events[stop..],
        [Event::Stop(End::Cutoff), Event::Exit(false)]
    );
    assert_eq!(owner.holds, (1, 1));
}

#[test]
fn f95_reply_crossing_deadline_during_receive_is_dropped_without_ack() {
    case();
    let mut owner = start(SEED);
    handed(&mut owner);
    let old_link = owner.wire.answer.as_ref().unwrap().key[1];
    owner.wire.reply();
    let from = owner.events.len();
    owner.wire.action = Some((Site::Received, Inject::Advance(Duration::from_secs(20))));
    owner.turn();
    expect_claim(&mut owner, ResultCode::TimedOut);
    assert!(!owner.events[from..].contains(&Event::Ack));
    handed(&mut owner);
    assert_ne!(owner.wire.answer.as_ref().unwrap().key[1], old_link);
}

#[test]
fn cutoff_during_short_pause_precedes_clock_fault() {
    case();
    let mut owner = start(SEED);
    owner.wire.action = Some((
        Site::DuringWait,
        Inject::StopAndFault(End::Cutoff, ClockKind::Wall),
    ));
    owner.wait(true, None);
    assert_eq!(owner.stop, Some(End::Cutoff));
    assert_eq!(owner.exit, Some(false));
    assert_cutoff(&owner, 0);
    assert!(
        !owner
            .events
            .iter()
            .any(|event| matches!(event, Event::PauseEnded(_)))
    );
}

#[test]
fn policy_loss_at_first_send_ack_or_incoming_closes_before_error() {
    case();
    for site in [Site::First, Site::Ack, Site::Incoming] {
        let mut owner = dispatch_fixture(site);
        let from = owner.events.len();
        owner.wire.action = Some((site, Inject::PermitLoss));
        owner.turn();
        let events = &owner.events[from..];
        assert!(!events.contains(&Event::Ack) && replies(events).is_empty());
        assert_eq!(owner.stop, Some(End::Policy));
        let closed = position(events, Event::SocketClosed);
        assert!(closed < position(events, Event::Write(2, ResultCode::Stale)));
        assert_eq!(owner.exit, Some(false));
    }
    let mut owner = eligible();
    owner.wire.inject(Inject::PermitLoss);
    owner.wire.push(question(4, 1, 65538));
    owner.receive();
    assert!(!owner.rx_state().2);
    owner.retire();
    owner.begin(Work::Read, true);
    assert!(!owner.connection_live);
}

#[test]
fn deferred_retirement_discards_queued_ack() {
    case();
    for (lose_permit, expected) in [(false, ResultCode::Value(0)), (true, ResultCode::Stale)] {
        let mut owner = dispatch_fixture(Site::Ack);
        owner.deferred = true;
        if lose_permit {
            owner.wire.inject(Inject::PermitLoss);
        }
        let from = owner.events.len();
        owner.turn();
        assert!(!owner.events[from..].contains(&Event::Ack));
        assert_eq!(owner.rx_state().1, 0);
        assert_eq!(owner.staged(), Some(expected));
    }
}

#[test]
fn helper_gets_full_stop_interval_with_a_request_in_hand() {
    case();
    let mut owner = start(SEED);
    handed(&mut owner);
    owner.wire.advance(Duration::from_secs(10));
    owner.closing_held = true;
    owner.wire.inject(Inject::Stop(End::Signal));
    owner.turn();
    assert_helper_exits_after(&mut owner, Duration::from_secs(30));
}

#[test]
fn first_ordinary_stop_is_kept_until_a_terminal_one() {
    case();
    for first in [End::NoDevice, End::Zero, End::DeviceError] {
        for later in [End::Signal, End::Policy] {
            let mut owner = start(SEED);
            owner.closing_held = true;
            owner.shutdown(first);
            owner.shutdown(later);
            assert_eq!(owner.stop, Some(first), "{later:?} after {first:?}");
            owner.shutdown(End::Clock);
            assert_eq!(owner.stop, Some(End::Clock));
        }
    }
    let mut owner = start(SEED);
    owner.wire.inject(Inject::Stop(End::NoDevice));
    owner.wire.inject(Inject::Stop(End::Signal));
    assert_eq!(owner.wire.stop, Some(End::NoDevice));
}

fn assert_helper_exits_after(owner: &mut Owner, remaining: Duration) {
    owner.wire.advance(remaining.checked_sub(MS).unwrap());
    owner.closing_timeout();
    assert_eq!(owner.exit, None);
    owner.wire.advance(MS);
    let from = owner.events.len();
    let holds = owner.holds;
    owner.closing_timeout();
    assert_eq!(owner.exit, Some(false));
    assert_eq!(owner.events[from..], [Event::Exit(false)]);
    assert_eq!(owner.holds, holds);
    owner.closing_timeout();
    assert_eq!(owner.events[from..], [Event::Exit(false)]);
}

#[test]
fn closing_counts_input_and_cannot_send() {
    case();
    let mut owner = eligible();
    owner.wire.push(question(4, 1, 65538));
    owner.receive();
    owner.closing_held = true;
    owner.wire.inject(Inject::Stop(End::Signal));
    owner.turn();
    let before = owner.count;
    owner.wire.push(question(4, 2, 213));
    owner.receive();
    owner.incoming();
    assert_eq!(owner.count, before + 1);
    assert_eq!(replies(&owner.events), []);
}

#[test]
fn received_break_counts_before_stop_discards_it() {
    case();
    let mut owner = start(SEED);
    owner.wire.push(question(4, 1, 213));
    owner.wire.action = Some((Site::Received, Inject::Stop(End::Signal)));
    owner.turn();
    let received = position(&owner.events, Event::At(Site::Received));
    let counted = position(&owner.events[received..], Event::Counted) + received;
    assert!(counted < position(&owner.events, Event::Stop(End::Signal)));
}

#[test]
fn startup_fails_for_each_clock_without_panic() {
    case();
    for kind in [ClockKind::Boot, ClockKind::Awake, ClockKind::Wall] {
        let mut wire = wire::Wire::new(SEED);
        wire.set_failing(kind, true);
        assert_eq!(Owner::startup(wire).unwrap_err(), End::Clock);
    }
}

#[test]
fn final_drain_checks_wall_jump_and_boot_deadline() {
    case();
    for (site, action) in [
        (Site::Received, Inject::WallJump),
        (Site::Claim, Inject::WallJump),
        (Site::Received, Inject::Advance(MS * 1000)),
        (Site::Settle, Inject::Advance(MS * 1000)),
    ] {
        let mut owner = staged();
        owner.wire.action = Some((site, action));
        expect_claim(&mut owner, ResultCode::Stale);
    }
    let mut owner = start(SEED);
    owner.begin(Work::Read, false);
    owner.wire.advance(MS * 19_900);
    owner.turn();
    stage(&mut owner);
    owner.wire.action = Some((Site::Received, Inject::Advance(MS * 200)));
    expect_claim(&mut owner, ResultCode::TimedOut);

    owner.wire.action = Some((Site::Received, Inject::WallJump));
    let before = owner.count;
    owner.receive();
    assert_eq!(owner.count, before + 1);
}

#[test]
fn world_judges_a_claim_taken_without_a_last_sample() {
    case();
    for (action, stale) in [
        (Inject::Stop(End::Signal), true),
        (Inject::WallJump, true),
        (Inject::Advance(MS * 1000), true),
        (Inject::Regress(ClockKind::Boot), true),
        (Inject::ClockFault(ClockKind::Awake), true),
        (Inject::Advance(MS), false),
    ] {
        let mut owner = staged();
        let id = owner.request_id();
        let label = format!("{action:?}");
        owner.wire.record(wire::Observation::Checking);
        assert_eq!(owner.receive(), Some(true));
        owner.wire.inject(action);
        owner.wire.claim(ResultCode::Value(0));
        owner.wire.write(id, ResultCode::Value(0), false);
        let expected = if stale {
            Err(Violation::StaleClaim(id))
        } else {
            Ok(vec![])
        };
        assert_eq!(owner.wire.verdict(), expected, "{label}");
        // The world would refuse this deliberately faulty trace once more on drop.
        std::mem::forget(owner);
    }
}

fn writes(events: &[Event]) -> impl Iterator<Item = ResultCode> + '_ {
    events.iter().filter_map(|event| match *event {
        Event::Write(_, result) => Some(result),
        _ => None,
    })
}

#[test]
fn device_end_during_claim_refuses_the_only_write() {
    case();
    let mut owner = staged();
    owner.wire.action = Some((Site::Claim, Inject::DeviceEnd(End::NoDevice)));
    owner.claim();
    owner.turn();
    assert_eq!(owner.wire.verdict(), Ok(vec![]), "independent checker");
    assert!(
        owner
            .wire
            .write_outcomes()
            .eq([(ResultCode::Value(0), false)])
    );
    assert_eq!(owner.exit, Some(false));
    assert_eq!(owner.stop, Some(End::DeviceError));
    assert!(owner.events.contains(&Event::SocketClosed));
}

#[test]
fn wire_edges_refuse_missed_scripted_sites() {
    use std::panic::{AssertUnwindSafe, catch_unwind};

    case();
    for (site, edge) in [
        (Site::Receive, Site::Receive),
        (Site::Settle, Site::Receive),
        (Site::First, Site::First),
        (Site::Received, Site::First),
        (Site::Received, Site::Claim),
        (Site::Settle, Site::Claim),
        (Site::Claim, Site::Claim),
        (Site::Write, Site::Claim),
    ] {
        let mut wire = wire::Wire::new(SEED);
        wire.request(1, Work::Read);
        wire.action = Some((site, Inject::Advance(MS)));
        let failure = catch_unwind(AssertUnwindSafe(|| match edge {
            Site::Receive => {
                wire.pop();
            }
            Site::First => {
                wire.handed(1, [0, 0, 1]);
            }
            _ => {
                wire.write(1, ResultCode::TimedOut, false);
            }
        }));
        wire.action = None;
        assert_eq!(
            failure.unwrap_err().downcast_ref::<String>().unwrap(),
            &format!("wire edge passed scripted site {site:?}")
        );
    }
}

#[test]
fn first_send_refusal_still_visits_the_scripted_guard() {
    case();
    let mut owner = start(SEED);
    owner.begin(Work::Read, true);
    owner.wire.record(wire::Observation::Route);
    owner.route_changed();
    owner.wire.action = Some((Site::First, Inject::WallJump));
    owner.turn();
    expect_claim(&mut owner, ResultCode::Stale);
}
