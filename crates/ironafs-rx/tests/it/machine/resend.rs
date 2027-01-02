// SPDX-FileCopyrightText: 2027 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Request DATA 1 retransmission through the outgoing machine.

use ironafs_rx::machine::{Failure, ResendResult};
use ironafs_rx::packet::DropReason;
use ironafs_time::AwakeInstant;

use super::receive::{completed, peer_ack};
use super::*;

fn begin(script: &mut Script<'_>, limit: u64, eligible: bool) {
    let args = Start {
        deadline: deadline(limit),
        ..start(HANDLE, CALL)
    };
    let start = if eligible {
        Input::StartWithRequestResend(args)
    } else {
        Input::Start(args)
    };
    script.at(0, start);
}

fn handed(limit: u64) -> (Script<'static>, Vec<u8>) {
    let mut script = Script::opened();
    begin(&mut script, limit, true);
    let request = script.handed(0, 0);
    (script, request)
}

#[track_caller]
pub(super) fn resend(script: &mut Script<'_>, result: ResendResult) -> Vec<u8> {
    let (action, bytes) = script.send().expect("ready request retransmission");
    assert_eq!(action.kind, SendKind::Request);
    assert!(action.retransmission);
    script.sent(action, SendResult::RequestResend(result));
    bytes
}

fn attempted(ms: u64) -> ResendResult {
    ResendResult::Attempted(Some(stamp(ms).awake))
}

#[test]
fn default_call_has_no_resend_and_keeps_its_deadline() {
    let mut script = Script::opened();
    begin(&mut script, 20_000, false);
    script.handed(0, 0);
    assert_eq!(script.machine.due().1, Some(stamp(60_000).awake));
    script.at(1_000, Input::Tick);
    assert!(script.send().is_none());
    script.at(20_000, Input::Tick);
    script.outcome(
        CALL,
        Outcome::Failed(
            Failure::DeadlineExceeded {
                clock_failed: false,
            },
            true,
        ),
    );
}

#[test]
fn first_copy_lost_resend_uses_same_call_and_payload_with_fresh_serial() {
    let (mut script, request) = handed(20_000);
    script.at(999, Input::Tick);
    assert!(script.send().is_none());
    script.at(1_000, Input::Tick);
    let copy = resend(&mut script, attempted(1_000));
    let mut expected = request.clone();
    assert_eq!(expected[21], 0x05);
    expected[16..20].copy_from_slice(&2_u32.to_be_bytes());
    expected[21] = 0x07;
    assert_eq!(copy, expected);
    script.read(1_001, &data(&copy, 1, 4, b"reply"));
    completed(&mut script, b"reply", 1_001);
    script.ack(AckResult::Accepted);
    assert!(script.send().is_none());
}

#[test]
fn resend_doubles_to_cap_without_extending_silence_or_deadline() {
    for limit in [20_000, 120_000] {
        let (mut script, _) = handed(limit);
        let end = limit.min(60_000);
        let times = [1_000, 3_000, 7_000, 15_000, 25_000, 35_000, 45_000, 55_000];
        for ms in times.into_iter().filter(|&ms| ms < end) {
            assert_eq!(script.machine.due().1, Some(stamp(ms).awake));
            script.at(ms - 1, Input::Tick);
            assert!(script.send().is_none());
            script.at(ms, Input::Tick);
            resend(&mut script, attempted(ms));
        }
        script.at(end, Input::Tick);
        assert!(script.send().is_none());
        let failure = if limit == end {
            Failure::DeadlineExceeded {
                clock_failed: false,
            }
        } else {
            Failure::Timeout
        };
        script.outcome(CALL, Outcome::Failed(failure, true));
        assert_eq!(
            script.machine.counts().request_retransmits,
            if limit == end { 4 } else { 8 }
        );
    }
}

#[test]
fn only_on_time_possible_first_handoff_arms_resend() {
    for blocked in [false, true] {
        let mut script = Script::opened();
        begin(&mut script, 20_000, true);
        if blocked {
            let packet = script.request(RequestResult::Blocked(Some(stamp(0).awake)));
            script.read(900, &data(&packet, 1, 4, b"early"));
            assert_eq!(
                script
                    .machine
                    .counts()
                    .source(PEER.0.ip())
                    .unwrap()
                    .unmatched,
                1
            );
            script.at(1_000, Input::Tick);
        }
        let ms = if blocked { 1_000 } else { 0 };
        let request = script.request(RequestResult::Uncertain(Bracket {
            pre: Some(stamp(ms)),
            post: Some(stamp(ms + 10)),
        }));
        assert_eq!(script.machine.due().1, Some(stamp(ms + 1_010).awake));
        if blocked {
            script.at(ms + 11, Input::Cancel(CALL));
            script.outcome(CALL, Outcome::Failed(Failure::Cancelled, true));
        } else {
            script.read(ms + 11, &data(&request, 1, 4, b"reply"));
            completed(&mut script, b"reply", ms + 11);
        }
    }
}

#[test]
fn receipt_stops_pending_and_ready_resends() {
    for when in [500, 1_000] {
        for case in 0..6 {
            let (mut script, request) = handed(20_000);
            if when == 1_000 {
                script.at(when, Input::Tick);
            }
            match case {
                0 => script.read(when, &peer_ack(&request, 2, 8, &[])),
                1 => script.read(when, &peer_ack(&request, 1, 8, &[1])),
                2 => script.read(when, &data(&request, 1, 0, b"prefix")),
                3 => script.read(when, &data(&request, 2, 0, b"gap")),
                4 => script.read(when, &abort(&request, -1)),
                _ => script.at(when, Input::Cancel(CALL)),
            }
            script.at(5_000, Input::Tick);
            while let Some((action, _)) = script.send() {
                assert_eq!(action.kind, SendKind::Ack, "case {case} at {when}");
                script.sent(action, SendResult::Ack(AckResult::Accepted));
            }
            assert_eq!(script.machine.counts().request_retransmits, 0);
        }
    }
}

#[test]
fn positive_report_for_original_copy_then_negative_keeps_timer_off() {
    let (mut script, request) = handed(120_000);
    script.at(1_000, Input::Tick);
    resend(&mut script, attempted(1_000));
    let mut positive = peer_ack(&request, 1, 8, &[1]);
    positive[40..44].copy_from_slice(&request[16..20]);
    script.read(1_001, &positive);
    for (ms, entries) in [(1_002, &[0][..]), (1_003, &[][..])] {
        script.read(ms, &peer_ack(&request, 1, 8, entries));
        assert_eq!(script.machine.due().1, Some(stamp(ms + 60_000).awake));
        assert_eq!(script.machine.counts().dropped(DropReason::AckBackwards), 0);
    }
    script.at(3_000, Input::Tick);
    assert!(script.send().is_none());
}

#[test]
fn only_accepted_reports_refresh_t_and_negative_reports_keep_resending() {
    for (first, entries, hears) in [(1, &[][..], true), (1, &[0][..], true), (0, &[][..], false)] {
        let (mut script, request) = handed(120_000);
        script.read(500, &peer_ack(&request, first, 8, entries));
        assert_eq!(script.machine.due().1, Some(stamp(1_000).awake));
        for ms in [1_000, 3_000, 7_000, 15_000, 25_000, 35_000, 45_000, 55_000] {
            script.at(ms, Input::Tick);
            resend(&mut script, attempted(ms));
        }
        assert_eq!(
            script.machine.due().1,
            Some(stamp(if hears { 60_500 } else { 60_000 }).awake)
        );
    }
    let (mut script, request) = handed(120_000);
    script.read(200, &peer_ack(&request, 2, 8, &[]));
    script.read(500, &peer_ack(&request, 1, 8, &[]));
    assert_eq!(script.machine.counts().dropped(DropReason::AckBackwards), 1);
    assert_eq!(script.machine.due().1, Some(stamp(60_200).awake));
}

#[test]
fn out_of_window_data_and_unused_types_leave_resend_pending() {
    let (mut script, request) = handed(20_000);
    script.read(200, &data(&request, 33, 4, b"outside"));
    for kind in [3, 5] {
        script.read(300, &packet(&request, kind, 0, 0, 10, b""));
    }
    let mut hint = abort(&request, -1);
    hint[8..12].fill(0);
    script.read(400, &hint);
    assert_eq!(script.machine.due().1, Some(stamp(1_000).awake));
    script.at(1_000, Input::Tick);
    resend(&mut script, attempted(1_000));
}

#[test]
fn late_tick_clears_due_and_next_timer_uses_the_post_sample() {
    let (mut script, _) = handed(20_000);
    assert_eq!(script.machine.due().1, Some(stamp(1_000).awake));
    script.at(10_000, Input::Tick);
    assert_eq!(script.machine.due().1, Some(stamp(60_000).awake));
    resend(&mut script, attempted(10_500));
    assert!(script.send().is_none());
    assert_eq!(script.machine.due().1, Some(stamp(12_500).awake));
}

#[test]
fn suspend_changes_boot_expiry_but_not_the_resend_clock() {
    for boot in [5_500, 25_500] {
        let (mut script, _) = handed(20_000);
        let resumed = Stamp {
            boot: stamp(boot).boot,
            ..stamp(500)
        };
        script.step(Some(resumed), Input::Tick);
        assert!(script.send().is_none());
        if boot == 5_500 {
            let awake_due = Stamp {
                boot: stamp(6_000).boot,
                ..stamp(1_000)
            };
            script.step(Some(awake_due), Input::Tick);
            resend(&mut script, ResendResult::Attempted(Some(awake_due.awake)));
        } else {
            script.outcome(
                CALL,
                Outcome::Failed(
                    Failure::DeadlineExceeded {
                        clock_failed: false,
                    },
                    true,
                ),
            );
        }
    }
}

#[test]
fn due_overflow_disarms_without_ending_call() {
    let mut script = Script::opened();
    begin(&mut script, 20_000, true);
    let now = Stamp {
        awake: AwakeInstant::from_nanos(u64::MAX - 1),
        ..stamp(0)
    };
    let request = script.request(RequestResult::Accepted(Bracket {
        pre: Some(now),
        post: Some(now),
    }));
    assert_eq!(script.machine.due().1, None);
    script.step(Some(now), Input::Tick);
    assert!(script.send().is_none());
    assert_eq!(script.notices, []);
    script.step(Some(now), raw(&data(&request, 1, 4, b"reply")));
    assert!(matches!(
        script.notices.as_slice(),
        [Notice::Call(CALL, Outcome::Completed(_))]
    ));
}

#[test]
fn refusal_disarms_without_settling_and_attempts_wait_for_tick() {
    let (mut script, _) = handed(20_000);
    script.at(1_000, Input::Writable);
    assert!(script.send().is_none());
    script.at(1_000, Input::Tick);
    resend(&mut script, attempted(1_010));
    script.at(3_010, Input::Writable);
    assert!(script.send().is_none());
    script.at(3_010, Input::Tick);
    resend(&mut script, ResendResult::Refused);
    assert_eq!(script.notices, []);
    assert_eq!(script.machine.counts().request_retransmits, 1);
    assert_eq!(script.machine.due().1, Some(stamp(60_000).awake));
    script.at(19_999, Input::Tick);
    assert!(script.send().is_none());
    script.at(20_000, Input::Tick);
    script.outcome(
        CALL,
        Outcome::Failed(
            Failure::DeadlineExceeded {
                clock_failed: false,
            },
            true,
        ),
    );
}

#[test]
fn failed_resend_sample_counts_attempt_then_ends_live_calls() {
    let (mut script, _) = handed(20_000);
    let second = ConnId(2);
    script.at(0, Input::Open(open(second), &mut draw_pair(2, 2)));
    assert_eq!(script.notices.pop(), Some(Notice::Opened(second, Ok(()))));
    script.at(0, Input::Start(start(second, CallId(2))));
    script.handed(0, 0);
    script.at(1_000, Input::Tick);
    resend(&mut script, ResendResult::Attempted(None));
    let failure = Failure::DeadlineExceeded { clock_failed: true };
    assert_eq!(
        script.notices,
        [
            Notice::Call(CALL, Outcome::Failed(failure, true)),
            Notice::Call(CallId(2), Outcome::Failed(failure, true)),
        ]
    );
    assert_eq!(script.machine.counts().request_retransmits, 1);
}

#[test]
fn wrong_send_resolution_leaves_prepared_resend_outstanding() {
    let (mut script, _) = handed(20_000);
    script.at(1_000, Input::Tick);
    let (action, _) = script.send().unwrap();
    assert!(!script.machine.sent(
        action.id,
        SendResult::Request(RequestResult::Refused),
        &mut |_| panic!("wrong resolution produced a verdict"),
    ));
    assert!(script.send().is_none());
    script.sent(action, SendResult::RequestResend(ResendResult::Refused));
}

#[test]
fn idle_timeout_overtakes_prepared_resend_without_spending_an_attempt() {
    let (mut script, _) = handed(120_000);
    script.at(1_000, Input::Tick);
    let (action, _) = script.send().unwrap();
    assert!(!script.machine.prepared_call_expired(stamp(59_999)));
    assert!(script.machine.prepared_call_expired(stamp(60_000)));
    script.sent(action, SendResult::RequestResend(ResendResult::Refused));
    assert_eq!(script.notices, []);
    assert_eq!(script.machine.counts().request_retransmits, 0);
    script.at(60_000, Input::Tick);
    script.outcome(CALL, Outcome::Failed(Failure::Timeout, true));
    assert!(script.send().is_none());
}
