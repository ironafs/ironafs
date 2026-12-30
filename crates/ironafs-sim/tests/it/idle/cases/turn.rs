// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Socket-gap evidence, receive gates, idle reply arbitration and waits.

use std::time::Duration;

use ironafs_time::ClockKind;

use super::*;
use crate::idle::{
    End, Site,
    owner::Inject,
    wire::{control, peer, question},
};

#[test]
fn clock_gap_requires_empty_before_draw_and_fresh_pre_receive_date() {
    case();
    let mut owner = Owner::new(SEED);
    owner.begin(Work::Read, true);
    owner.turn();
    if owner.wire.answer.is_some() {
        stage(&mut owner);
        expect_claim(&mut owner, ResultCode::Value(0));
    }
    assert!(position(&owner.events, Event::Empty) < position(&owner.events, Event::Draw));
    assert!(owner.events.contains(&Event::Handed(1)));

    owner.wire.advance(MS * 1000);
    let from = owner.events.len();
    owner.wire.push(question(4, 1, 65538));
    owner.turn();
    let events = &owner.events[from..];
    assert!(position(events, Event::Empty) < position(events, Event::ReplyAttempt(468, true)));

    for blocked in [false, true] {
        let mut owner = eligible();
        owner.begin(Work::Read, false);
        owner.wire.blocked = blocked.then_some(wire::Send::First);
        if blocked {
            owner.turn();
            owner.wire.advance(MS * 1000);
        }
        let from = owner.events.len();
        owner.wire.action = Some((Site::First, Inject::Advance(MS * 1000)));
        owner.turn();
        if owner.wire.answer.is_some() {
            stage(&mut owner);
            owner.claim();
            assert_eq!(owner.wire.verdict(), Ok(vec![]), "independent checker");
        }
        assert!(owner.events[from..].contains(&Event::Draw));
        assert!(!owner.events[from..].contains(&Event::Handed(2)));
        assert_eq!(owner.staged(), Some(ResultCode::SocketGap));
        expect_claim(&mut owner, ResultCode::Stale);
    }

    let mut owner = Owner::new(SEED);
    owner.begin(Work::Read, false);
    owner.wire.action = Some((Site::Received, Inject::Advance(MS * 1000)));
    owner.turn();
    stage(&mut owner);
    expect_claim(&mut owner, ResultCode::Value(0));
    let draw = position(&owner.events, Event::Draw);
    assert_eq!(
        owner.events[..draw]
            .iter()
            .filter(|event| **event == Event::Empty)
            .count(),
        2
    );
    assert!(owner.events.contains(&Event::Handed(1)));

    let mut owner = Owner::new(SEED);
    owner.wire.advance(MS * 900);
    owner.receive();
    owner.begin(Work::Read, true);
    owner.wire.action = Some((Site::First, Inject::Advance(MS * 100)));
    owner.turn();
    assert!(owner.events.contains(&Event::Handed(1)));

    let mut owner = start(SEED);
    for count in [0, 1] {
        owner.wire.advance(MS * 990);
        for _ in 0..1024 {
            owner.wire.push(control(2, 0));
        }
        owner.turn();
        assert_eq!(owner.count, count);
    }
}

#[test]
fn blocked_first_send_keeps_receiving_and_retry_uses_current_evidence() {
    case();
    let mut owner = eligible();
    owner.begin(Work::Read, true);
    owner.wire.blocked = Some(wire::Send::First);
    owner.turn();
    assert_eq!(owner.events.last(), Some(&Event::Tick));
    assert!(owner.events.contains(&Event::FirstBlocked));
    for tick in 1..=100 {
        owner.wire.advance(MS * 10);
        let from = owner.events.len();
        if tick == 10 {
            owner.wire.push(question(4, 1, 65538));
        }
        owner.turn();
        assert_eq!(
            replies(&owner.events[from..]),
            if tick == 10 {
                vec![(468, true)]
            } else {
                vec![]
            }
        );
        assert_eq!(
            owner.events[from..].contains(&Event::Handed(2)),
            tick == 100
        );
        assert_eq!(owner.count, 0);
    }
    stage(&mut owner);
    expect_claim(&mut owner, ResultCode::Value(0));
}

#[test]
fn boot_doubt_clears_evidence_and_starts_next_gap() {
    case();
    let mut owner = start(SEED);
    let old = owner.wire.sample().unwrap();
    owner.wire.advance(MS * 10);
    owner.wire.sample().unwrap();
    owner.wire.inject(Inject::Regress(ClockKind::Boot));
    assert!(!Owner::current_evidence(old, owner.wire.sample().unwrap()));
    owner.begin(Work::Read, true);
    assert_eq!(owner.count, 1);
    let from = owner.events.len();
    owner.turn();
    let events = &owner.events[from..];
    assert!(position(events, Event::Empty) < position(events, Event::Draw));
    stage(&mut owner);
    expect_claim(&mut owner, ResultCode::Value(0));

    let mut owner = start(SEED);
    owner.wire.inject(Inject::Regress(ClockKind::Boot));
    for elapsed in [0, 999, 1] {
        owner.wire.advance(MS * elapsed);
        for _ in 0..1024 {
            owner.wire.push(control(2, 0));
        }
        owner.turn();
        assert_eq!(owner.count, if elapsed == 1 { 2 } else { 1 });
    }
}

#[test]
fn read_gate_drains_before_and_between_batches_and_before_idle_reply() {
    case();
    {
        let mut owner = start(SEED);
        handed(&mut owner);
        let first = owner.wire.answer.as_ref().unwrap().part(1, 2, &[0]);
        owner.wire.push(first);
        owner.receive();
        owner.wire.advance(MS * 1000);
        let second = owner.wire.answer.as_ref().unwrap().part(2, 2, &[0]);
        for step in 0..128 {
            owner.wire.push(if step == 63 {
                second.clone()
            } else {
                control(2, 0)
            });
        }
        let third = owner.wire.answer.as_ref().unwrap().part(3, 4, &[0]);
        owner.wire.push(third);
        let from = owner.events.len();
        owner.turn();
        let events = &owner.events[from..];
        let reads_before_ack: Vec<_> = events
            .iter()
            .enumerate()
            .filter(|(_, event)| **event == Event::Ack)
            .map(|(at, _)| {
                events[..at]
                    .iter()
                    .filter(|event| **event == Event::Receive)
                    .count()
            })
            .collect();
        assert_eq!(reads_before_ack, [0, 64, 129], "ACK positions by receive");
        assert!(!events.contains(&Event::Empty));
        expect_claim(&mut owner, ResultCode::Stale);

        owner.begin(Work::Read, true);
        for _ in 0..80 {
            owner.wire.push(control(2, 0));
        }
        let from = owner.events.len();
        owner.turn();
        let events = &owner.events[from..];
        assert!(position(events, Event::Empty) < position(events, Event::Draw));
    }

    let mut owner = eligible();
    handed(&mut owner);
    owner.wire.advance(MS * 1000);
    let fragment = owner.wire.answer.as_ref().unwrap().part(1, 0, &[0]);
    owner.wire.push(fragment);
    owner.receive();
    owner.wire.push(question(4, 1, 65538));
    owner.receive();
    let from = owner.events.len();
    owner.wire.action = Some((Site::Received, Inject::Advance(MS * 100)));
    owner.turn();
    let events = &owner.events[from..];
    assert!(position(events, Event::Empty) < position(events, Event::Ack));
    assert!(position(events, Event::Ack) < position(events, Event::ReplyAttempt(468, true)));
}

#[test]
fn read_gate_expires_due_call_at_entry_before_receive() {
    case();
    let expire = Inject::Advance(MS * 20_000);
    for (planned, action) in [
        (None, expire.clone()),
        (Some(true), expire),
        (Some(false), Inject::Regress(ClockKind::Boot)),
    ] {
        let mut owner = start(SEED);
        if let Some(planned) = planned {
            owner.begin(Work::Read, planned);
            owner.wire.push(control(2, 0));
        } else {
            handed(&mut owner);
            owner.wire.reply();
        }
        owner.wire.inject(action);
        let from = owner.events.len();
        owner.turn();
        assert_eq!(owner.staged(), Some(ResultCode::TimedOut), "{planned:?}");
        let events = &owner.events[from..];
        assert!(!events.contains(&Event::Receive) && !events.contains(&Event::Draw));
        expect_claim(&mut owner, ResultCode::TimedOut);
    }
}

#[test]
fn read_gate_timeout_during_initial_drain_leaves_owner_ready() {
    case();
    let mut owner = start(SEED);
    owner.begin(Work::Read, false);
    owner.wire.push(control(2, 0));
    owner.wire.action = Some((Site::Received, Inject::Advance(MS * 20_000)));
    owner.turn();
    expect_claim(&mut owner, ResultCode::TimedOut);

    owner.idle_turn();
    handed(&mut owner);
    stage(&mut owner);
    expect_claim(&mut owner, ResultCode::Value(0));
}

#[test]
fn a33_idle_reply_outlives_call_but_not_connection_or_send_fence() {
    case();
    let mut owner = eligible();
    owner.wire.push(question(4, 3, 65538));
    owner.turn();
    assert_eq!(replies(&owner.events), [(468, true)]);

    let mut owner = start(SEED);
    handed(&mut owner);
    owner.wire.push(question(4, 4, 65538));
    assert_eq!(owner.receive(), Some(false));
    owner.wire.reply();
    assert_eq!(owner.receive(), Some(false));
    owner.turn();
    assert_eq!(replies(&owner.events), [(468, true)]);
    expect_claim(&mut owner, ResultCode::Value(0));

    for (before, deferred, reopened) in [
        (true, false, false),
        (false, false, false),
        (false, true, false),
        (false, false, true),
        (true, false, true),
    ] {
        let mut owner = eligible();
        if !before {
            owner.wire.push(question(4, 1, 65538));
            owner.receive();
        }
        if deferred {
            owner.deferred = true;
        } else {
            owner.retire();
        }
        if reopened {
            owner.open();
        }
        owner.wire.push(question(4, 1, 65538));
        owner.turn();
        assert_eq!(replies(&owner.events), []);
    }
    let mut owner = eligible();
    let mut wrong_port = question(4, 1, 65538);
    wrong_port.peer = peer(1, 7001);
    owner.wire.push(wrong_port);
    owner.turn();
    assert_eq!(replies(&owner.events), []);
}

#[test]
fn a33_idle_reply_checks_guard_time_doubt_and_stop() {
    case();
    for action in [
        Inject::PermitLoss,
        Inject::Stop(End::Policy),
        Inject::Suspend(MS * 1001),
        Inject::Advance(Duration::from_secs(60)),
        Inject::Regress(ClockKind::Boot),
        Inject::ClockFault(ClockKind::Wall),
    ] {
        let mut owner = eligible();
        owner.wire.push(question(4, 1, 65538));
        owner.receive();
        if matches!(action, Inject::PermitLoss) {
            owner.wire.advance(MS * 1000);
        }
        owner.wire.action = Some((Site::Incoming, action.clone()));
        assert!(owner.incoming());
        assert_eq!(replies(&owner.events), [], "{action:?}");
        assert!(!matches!(action, Inject::PermitLoss) || owner.stop == Some(End::Policy));
    }
}

#[test]
fn a33_idle_reply_full_socket_spends_attempt_and_does_not_retry() {
    case();
    let mut owner = eligible();
    owner.wire.blocked = Some(wire::Send::Reply);
    owner.wire.push(question(4, 4, 65538));
    owner.turn();
    owner.turn();
    assert_eq!(replies(&owner.events), [(468, false)]);

    owner.wire.push(question(8, 1, 65538));
    owner.turn();
    assert_eq!(replies(&owner.events), [(468, false)]);
    owner.wire.advance(MS * 1000);
    owner.wire.push(question(4, 4, 65538));
    owner.turn();
    owner.wire.push(question(8, 1, 65538));
    owner.turn();
    assert_eq!(replies(&owner.events), [(468, false), (468, true)]);
    owner.wire.push(question(12, 1, 213));
    owner.turn(); // The peer restarts again before acknowledging identity.
    assert_eq!(
        replies(&owner.events),
        [(468, false), (468, true), (28, true)]
    );
}

#[test]
fn wait_idle_slice_due_time_and_post_wait_resample() {
    case();
    let mut owner = start(SEED);
    for _ in 0..240 {
        owner.wait(false, None);
    }
    let observed: Vec<_> = waits(&owner.events).collect();
    assert_eq!(
        observed,
        vec![Event::Wait(ClockKind::Boot, 250_000_000); 240]
    );
    assert_eq!(owner.count, 0);

    let mut owner = start(SEED);
    owner.wire.advance(MS * 100);
    owner.idle_turn(); // An unrelated wake cannot reset the receive timer.
    owner.wait(false, None);
    assert!(
        owner
            .events
            .contains(&Event::Wait(ClockKind::Boot, 150_000_000))
    );
    owner.wire.action = Some((Site::AfterWait, Inject::ClockFault(ClockKind::Wall)));
    let from = owner.events.len();
    owner.wait(false, None);
    assert_eq!(owner.stop, Some(End::Clock));
    assert!(!owner.events[from..].contains(&Event::At(Site::Entry)));
}

#[test]
fn wait_short_pause_wakes_for_doubt_or_earlier_boot_due() {
    case();
    for action in [Inject::Regress(ClockKind::Boot), Inject::WallJump] {
        let mut owner = start(SEED);
        let from = owner.events.len();
        owner.wire.action = Some((Site::BeforeWait, action));
        owner.wait(true, None);
        assert!(waits(&owner.events[from..]).next().is_none());
        assert!(owner.events[from..].contains(&Event::At(Site::Entry)));
        assert_eq!(owner.count, 1);
        let from = owner.events.len();
        for _ in 0..3 {
            owner.wait(true, None);
        }
        let pause = Event::Wait(ClockKind::Awake, 1_000_000);
        assert!(waits(&owner.events[from..]).eq([pause; 3]));

        let due = owner.wire.boot().checked_add(MS * 3).unwrap();
        owner
            .wire
            .inject(Inject::Suspend(Duration::from_micros(2750)));
        let from = owner.events.len();
        owner.wait(false, Some(due));
        assert!(waits(&owner.events[from..]).eq([Event::Wait(ClockKind::Boot, 250_000)]));
    }
}

#[test]
fn wait_resumes_before_dispatch_and_expires_overdue_boot_work() {
    case();
    let mut owner = start(SEED);
    handed(&mut owner);
    let from = owner.events.len();
    owner.wire.action = Some((Site::DuringWait, Inject::Suspend(Duration::from_secs(21))));
    owner.wait(false, None);
    assert!(waits(&owner.events[from..]).eq([Event::Wait(ClockKind::Awake, 1_000_000)]));
    assert!(
        position(&owner.events[from..], Event::At(Site::AfterWait))
            < position(&owner.events[from..], Event::Settled)
    );
    assert_eq!(owner.staged(), Some(ResultCode::TimedOut));
    expect_claim(&mut owner, ResultCode::TimedOut);
}

#[test]
fn a33_idle_reply_expires_on_boot_time_even_after_fresh_empty_receive() {
    case();
    let mut owner = eligible();
    owner.wire.push(question(4, 3, 65538));
    owner.receive();
    let awake = owner.wire.awake().unwrap();
    owner.wire.inject(Inject::Suspend(Duration::from_secs(60)));
    assert_eq!(owner.wire.awake().unwrap(), awake);
    assert_eq!(owner.receive(), Some(true));
    assert!(owner.incoming());
    assert_eq!(replies(&owner.events), []);
    owner.wire.push(question(4, 3, 65538));
    owner.turn();
    assert_eq!(replies(&owner.events), [(468, true)]);
}

#[test]
fn a33_idle_quota_counts_attempts_across_restart() {
    case();
    let mut owner = eligible();
    for number in 1..=5 {
        owner.wire.push(question(number * 4, 1, 213));
        owner.turn();
    }
    assert_eq!(replies(&owner.events), [(28, true); 4]);
    owner.wire.advance(MS * 1000);
    owner.wire.push(question(20, 1, 213));
    owner.turn();
    assert_eq!(replies(&owner.events), [(28, true); 5]);
}

#[test]
fn a33_boot_doubt_purges_queue_and_resets_quota_at_boundary() {
    case();
    let mut owner = eligible();
    owner.wire.push(question(4, 1, 65538));
    owner.turn();
    owner.wire.push(question(4, 2, 213));
    owner.receive();
    assert!(owner.queued_packets().1);
    owner.wire.inject(Inject::Regress(ClockKind::Boot));
    let from = owner.events.len();
    owner.turn();
    assert!(!owner.events[from..].contains(&Event::At(Site::Incoming)));
    owner.wire.advance(MS * 999);
    owner.wire.push(question(4, 3, 213));
    owner.turn();
    assert_eq!(replies(&owner.events), [(468, true)]);
    owner.wire.advance(MS);
    owner.wire.push(question(4, 4, 65538));
    owner.turn();
    assert_eq!(replies(&owner.events), [(468, true), (468, true)]);
}

#[test]
fn ready_batch_services_reply_before_reading_next_packet() {
    case();
    let mut owner = eligible();
    owner.wire.push(question(4, 1, 65538));
    owner.wire.push(control(2, 0));
    owner.turn();
    assert_eq!(replies(&owner.events), [(468, true)]);
    assert_eq!(owner.wire.queued(), 1);
}

#[test]
fn overdue_partial_ack_is_suppressed_at_guard() {
    case();
    let mut owner = start(SEED);
    handed(&mut owner);
    owner
        .wire
        .push(owner.wire.answer.as_ref().unwrap().part(1, 2, &[0]));
    let from = owner.events.len();
    owner.wire.action = Some((Site::Ack, Inject::Advance(Duration::from_secs(20))));
    owner.turn();
    expect_claim(&mut owner, ResultCode::TimedOut);
    assert!(!owner.events[from..].contains(&Event::Ack));
}

#[test]
fn pause_rechecks_its_sample_and_due_time() {
    case();
    for action in [Inject::Regress(ClockKind::Boot), Inject::WallJump] {
        let mut owner = start(SEED);
        let from = owner.events.len();
        owner.wire.action = Some((Site::Pause, action));
        owner.wait(true, None);
        assert!(waits(&owner.events[from..]).next().is_none());
        assert!(owner.events[from..].contains(&Event::At(Site::Entry)));
        assert_eq!(owner.count, 1);

        let due = owner
            .wire
            .boot()
            .checked_add(Duration::from_micros(800))
            .unwrap();
        owner.wire.action = Some((Site::Pause, Inject::Advance(Duration::from_micros(300))));
        let from = owner.events.len();
        owner.wait(false, Some(due));
        assert!(waits(&owner.events[from..]).eq([Event::Wait(ClockKind::Boot, 500_000)]));
    }
}

#[test]
fn due_idle_receive_runs_up_to_one_millisecond_early() {
    case();
    let mut owner = start(SEED);
    owner.wire.advance(Duration::from_micros(249_500));
    let from = owner.events.len();
    owner.wait(false, None);
    assert!(owner.events[from..].contains(&Event::Empty));
    assert!(!owner.events[from..].contains(&Event::At(Site::Pause)));
    assert!(waits(&owner.events[from..]).next().is_none());
}

#[test]
fn short_suspend_expires_boot_deadline_without_an_episode() {
    case();
    let mut owner = start(SEED);
    handed(&mut owner);
    owner.wire.advance(MS * 19_999);
    let episodes = owner.wire.sample().unwrap().episodes;
    owner.wire.action = Some((Site::DuringWait, Inject::Suspend(MS * 20)));
    owner.wait(false, None);
    assert_eq!(owner.wire.sample().unwrap().episodes, episodes);
    expect_claim(&mut owner, ResultCode::TimedOut);
}

#[test]
fn suspends_accumulate_until_sampled() {
    case();
    let mut owner = start(SEED);
    for _ in 0..2 {
        owner.wire.inject(Inject::Suspend(MS * 600));
    }
    owner.turn();
    assert_eq!(owner.count, 2); // One episode and one socket gap.
}

#[test]
fn two_episodes_in_one_sample_count_once_plus_gap() {
    case();
    let mut owner = start(SEED);
    let before = owner.wire.sample().unwrap().episodes;
    owner.wire.inject(Inject::Suspend(MS * 1500));
    owner.wire.inject(Inject::WallJump);
    owner.turn();
    assert_eq!(owner.wire.sample().unwrap().episodes, before + 2);
    assert_eq!(owner.count, 2);
}

#[test]
fn incoming_expiry_ends_a_ready_batch() {
    case();
    let mut owner = eligible();
    owner.wire.push(question(4, 1, 65538));
    owner.turn();
    owner.wire.advance(MS * 59_999);
    owner.turn();
    owner.wire.push(control(2, 0));
    owner.wire.push(control(2, 0));
    owner.wire.action = Some((Site::Received, Inject::Advance(MS)));
    owner.turn();
    assert_eq!(owner.wire.queued(), 1);
}

#[test]
fn reply_ack_with_trailer_count_flag_does_not_end_live_slot() {
    case();
    let mut owner = eligible();
    let question = question(4, 1, 65538);
    owner.wire.push(question);
    owner.turn();
    owner.wire.push(plain_callback_ack(9, 37));
    owner.receive();
    assert!(owner.incoming_live());
    owner.wire.push(plain_callback_ack(1, 36));
    owner.receive();
    assert!(owner.incoming_live());
    owner.wire.push(plain_callback_ack(1, 37));
    owner.receive();
    assert!(!owner.incoming_live());
}

fn plain_callback_ack(flags: u8, size: usize) -> wire::Datagram {
    let mut body = vec![0; size];
    body[7] = 2;
    body[16] = 8;
    wire::Datagram::new(
        wire::SERVER,
        wire::packet([42, 4, 1, 0, 2], 2, flags, &body),
    )
}
