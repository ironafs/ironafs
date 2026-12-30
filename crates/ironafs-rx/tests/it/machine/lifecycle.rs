// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Owner order, identities, send resolution and clocks.

use ironafs_rx::machine::{DrainRequired, Failure, OpenError};
use ironafs_time::BootInstant;

use super::*;

#[test]
fn open_validates_before_drawing_and_redraws_only_collisions() {
    let mut script = Script::opened();
    let mut invalid = open(ConnId(2));
    invalid.local.0 = AddrFamily::V6;
    let mut no_draw = |_: &mut [u8; 8]| panic!("refused open drew");
    script.at(0, Input::Open(invalid, &mut no_draw));
    script.at(0, Input::Open(open(HANDLE), &mut no_draw));
    invalid.local = LOCAL;
    invalid.permit = 0;
    script.at(0, Input::Open(invalid, &mut no_draw));
    assert_eq!(
        script.notices,
        [
            Notice::Opened(ConnId(2), Err(OpenError::BadEndpoint)),
            Notice::Opened(HANDLE, Err(OpenError::DuplicateHandle)),
            Notice::Opened(ConnId(2), Err(OpenError::BadEndpoint)),
        ]
    );
    script.notices.clear();

    let cases = [
        (2, 0, 7, OpenError::Redraws, 8),
        (2, 7, 0, OpenError::Redraws, 8),
        (2, 2, 1, OpenError::Redraws, 8),
        (3, 1, 1, OpenError::Redraws, 8),
        (3, 3, 1, OpenError::RandomFailed, 1),
    ];
    for (handle, epoch, wire, error, expected_draws) in cases {
        if handle == 3 {
            script.at(0, Input::Close(HANDLE));
        }
        let mut draws = 0;
        let mut draw = |bytes: &mut [u8; 8]| {
            draws += 1;
            draw_pair(epoch, wire)(bytes) && error != OpenError::RandomFailed
        };
        script.at(2_000_000, Input::Open(open(ConnId(handle)), &mut draw));
        assert_eq!(draws, expected_draws);
        assert_eq!(
            script.notices.pop(),
            Some(Notice::Opened(ConnId(handle), Err(error)))
        );
    }
    assert_eq!(script.machine.counts().redraws, 4);
    script.at(
        2_000_000,
        Input::Open(open(ConnId(3)), &mut draw_pair(0x8000_0002, 0xc000_0001)),
    );
    assert_eq!(
        script.notices.pop(),
        Some(Notice::Opened(ConnId(3), Ok(())))
    );
    let mut call = start(ConnId(3), CALL);
    call.deadline = deadline(2_120_000);
    script.at(2_000_000, Input::Start(call));
    let bytes = script.handed(2_000_000, 2_000_000);
    assert_eq!(bytes[..12], [0, 0, 0, 2, 0, 0, 0, 4, 0, 0, 0, 1]);
}

#[test]
fn identity_bound_counts_closed_pairs_before_drawing() {
    let mut script = Script::default();
    for id in 1..=4096 {
        let handle = ConnId(u64::from(id));
        script.at(0, Input::Open(open(handle), &mut draw_pair(1, id)));
        assert_eq!(script.notices.pop(), Some(Notice::Opened(handle, Ok(()))));
        script.at(0, Input::Close(handle));
    }
    script.at(0, Input::Open(open(HANDLE), &mut |_| panic!("bound drew")));
    assert_eq!(
        script.notices.pop(),
        Some(Notice::Opened(HANDLE, Err(OpenError::Bound)))
    );
    assert_eq!(script.machine.counts().bound, 1);
}

#[test]
fn open_rejects_mapped_ipv6_and_zero_port_before_drawing() {
    let mut script = Script::default();
    let mapped = core::net::Ipv4Addr::new(192, 0, 2, 1).to_ipv6_mapped();
    let mut invalid = open(HANDLE);
    invalid.local.0 = AddrFamily::V6;
    invalid.peer = Peer(core::net::SocketAddr::from((mapped, 7000)));
    script.at(
        0,
        Input::Open(invalid, &mut |_| panic!("invalid endpoint drew")),
    );
    invalid = open(HANDLE);
    invalid.peer.0.set_port(0);
    script.at(
        0,
        Input::Open(invalid, &mut |_| panic!("invalid endpoint drew")),
    );
    assert_eq!(
        script.notices,
        [
            Notice::Opened(HANDLE, Err(OpenError::BadEndpoint)),
            Notice::Opened(HANDLE, Err(OpenError::BadEndpoint))
        ]
    );
}

#[test]
fn start_checks_time_then_connection_then_distance_and_caps() {
    let mut script = Script::opened();
    let mut args = start(HANDLE, CALL);
    args.deadline = deadline(0);
    script.at(0, Input::Start(args));
    script.outcome(
        CALL,
        Outcome::Failed(
            Failure::DeadlineExceeded {
                clock_failed: false,
            },
            false,
        ),
    );
    args.deadline = deadline(1_800_001);
    script.at(0, Input::Start(args));
    script.outcome(CALL, Outcome::Failed(Failure::DeadlineInvalid, false));

    for bad in [
        Start {
            request: b"",
            ..start(HANDLE, CALL)
        },
        Start {
            request_cap: 6,
            ..start(HANDLE, CALL)
        },
        Start {
            request_cap: 1417,
            ..start(HANDLE, CALL)
        },
        Start {
            reply_cap: 1 << 31,
            ..start(HANDLE, CALL)
        },
        Start {
            keepalive: true,
            ..start(HANDLE, CALL)
        },
        Start {
            timeout: Some(Duration::from_secs(9)),
            ..start(HANDLE, CALL)
        },
        Start {
            timeout: Some(Duration::from_secs(601)),
            ..start(HANDLE, CALL)
        },
    ] {
        script.at(0, Input::Start(bad));
        script.outcome(CALL, Outcome::Failed(Failure::StartRefused, false));
    }
    script.at(0, Input::Start(start(HANDLE, CALL)));
    script.at(
        0,
        Input::Start(Start {
            call: CallId(2),
            ..args
        }),
    );
    script.outcome(CallId(2), Outcome::Failed(Failure::StartRefused, false));
    let bytes = script.handed(0, 0);
    assert_eq!(&bytes[8..21], b"\0\0\0\x01\0\0\0\x01\0\0\0\x01\x01");
    assert_eq!(bytes[21], 5);
    assert_eq!(&bytes[28..], b"request");
}

#[test]
fn prepared_send_defers_every_input_until_the_correct_resolution() {
    let mut script = Script::opened();
    script.at(0, Input::Start(start(HANDLE, CALL)));
    let (action, _) = script.send().unwrap();
    let mut no_draw = |_: &mut [u8; 8]| panic!("drain drew");
    for input in [
        Input::Close(HANDLE),
        Input::Cancel(CALL),
        Input::Start(start(HANDLE, CallId(2))),
        Input::Open(open(ConnId(2)), &mut no_draw),
        Input::ClockFault,
        Input::Tick,
        Input::Writable,
        raw(b""),
    ] {
        assert_eq!(
            script
                .machine
                .step(None, input, &mut |_| panic!("drain consumed input")),
            Err(DrainRequired)
        );
    }
    assert!(!script.machine.sent(
        action.id,
        SendResult::Ack(AckResult::Accepted),
        &mut |_| panic!("wrong result")
    ));
    assert!(script.send().is_none());
    script.sent(action, SendResult::Request(RequestResult::Refused));
    script.outcome(CALL, Outcome::Failed(Failure::Cancelled, false));
    assert!(!script.machine.sent(
        action.id,
        SendResult::Request(RequestResult::Refused),
        &mut |_| panic!("reused send")
    ));
    script.at(1, Input::Cancel(CALL));
    assert_eq!(script.notices, []);
    assert!(script.send().is_none());
}

#[test]
fn blocked_retry_uses_writable_or_backoff_and_a_new_serial() {
    let mut script = Script::opened();
    script.at(0, Input::Start(start(HANDLE, CALL)));
    let packet = script.request(RequestResult::Blocked(Some(stamp(0).awake)));
    script.at(0, Input::Writable);
    script.read(50, &abort(&packet, -1));
    assert_eq!(
        script
            .machine
            .counts()
            .source(PEER.0.ip())
            .unwrap()
            .unmatched,
        1
    );
    let mut time = 50;
    for (i, wait) in [1, 2, 4, 8, 10, 10].into_iter().enumerate() {
        let bytes = script.request(RequestResult::Blocked(Some(stamp(time).awake)));
        assert_eq!(bytes[19], u8::try_from(i + 2).unwrap());
        script.at(time, Input::Writable);
        assert!(script.send().is_none());
        time += wait * 1000;
        assert_eq!(script.machine.due().1, Some(stamp(time).awake));
        script.at(time - 1, Input::Tick);
        assert!(script.send().is_none());
        script.at(
            time,
            if i % 2 == 0 {
                Input::Tick
            } else {
                Input::Writable
            },
        );
    }
    let _ = script.handed(time, time + 1);
    script.at(time + 60_000, Input::Tick);
    assert_eq!(script.notices, []);
    script.at(time + 60_001, Input::Tick);
    script.outcome(CALL, Outcome::Failed(Failure::Timeout, true));
    assert!(script.send().is_none());
    script.at(time + 60_002, Input::Start(start(HANDLE, CallId(2))));
    let bytes = script.handed(time + 60_002, time + 60_002);
    assert_eq!(&bytes[8..12], &2_u32.to_be_bytes());
}

#[test]
fn late_or_missing_bracket_has_one_verdict_and_never_admits_data() {
    for fault in 0..4 {
        let mut script = Script::opened();
        script.at(
            0,
            Input::Start(Start {
                deadline: deadline(500),
                ..start(HANDLE, CALL)
            }),
        );
        let mut pre = stamp(1);
        pre.doubt.boot = u64::from(fault == 3);
        let bracket = Bracket {
            pre: (fault != 1).then_some(pre),
            post: (fault != 2).then_some(stamp(if fault == 0 { 500 } else { 2 })),
        };
        let req = script.request(RequestResult::Uncertain(bracket));
        script.outcome(
            CALL,
            Outcome::Failed(
                Failure::DeadlineExceeded {
                    clock_failed: fault != 0,
                },
                true,
            ),
        );
        assert_eq!(script.machine.counts().late, 1);
        script.read(501, &data(&req, 1, 4, b"x"));
        script.at(502, Input::Cancel(CALL));
        assert_eq!(script.notices, []);
        assert!(script.send().is_none());
    }
}

#[test]
fn missing_clock_ends_other_calls_but_cancel_and_close_take_precedence() {
    for fault in [0, 1, 2, 3, 4] {
        let mut script = Script::opened();
        let second = ConnId(2);
        script.at(0, Input::Open(open(second), &mut draw_pair(2, 2)));
        assert_eq!(script.notices.pop(), Some(Notice::Opened(second, Ok(()))));
        script.at(0, Input::Start(start(HANDLE, CALL)));
        let req = script.handed(0, 0);
        script.read(1, &data(&req, 1, 2, b"x"));
        script.at(1, Input::Start(start(second, CallId(2))));
        assert_eq!(script.ack(AckResult::Accepted)[44], 1);
        let failure = Failure::DeadlineExceeded { clock_failed: true };
        let (first, last, last_sent) = match fault {
            0 => {
                script.step(None, Input::Cancel(CALL));
                (Failure::Cancelled, failure, false)
            }
            1 => {
                script.step(None, Input::Close(HANDLE));
                (Failure::Fenced, failure, false)
            }
            2 => {
                script.step(None, raw(&abort(&req, -2)));
                (failure, failure, false)
            }
            3 => {
                let _ = script.request(RequestResult::Blocked(None));
                (failure, failure, false)
            }
            _ => {
                let _ = script.request(RequestResult::Accepted(Bracket {
                    pre: Some(stamp(1)),
                    post: None,
                }));
                (failure, failure, true)
            }
        };
        assert!(
            script
                .notices
                .contains(&Notice::Call(CALL, Outcome::Failed(first, true)))
        );
        assert!(
            script
                .notices
                .contains(&Notice::Call(CallId(2), Outcome::Failed(last, last_sent)))
        );
        assert_eq!(script.notices.len(), 2);
        assert!(script.send().is_none());
    }
}

#[test]
fn queued_request_has_no_silence_timeout_and_refused_ack_does_not_cancel() {
    let mut script = Script::opened();
    script.at(
        0,
        Input::Start(Start {
            timeout: Some(Duration::from_secs(10)),
            ..start(HANDLE, CALL)
        }),
    );
    let _ = script.request(RequestResult::Blocked(Some(stamp(0).awake)));
    script.at(11_000, Input::Tick);
    assert_eq!(script.notices, []);
    let req = script.handed(11_000, 11_001);
    script.read(11_002, &data(&req, 1, 2, b"x"));
    assert_eq!(script.ack(AckResult::Refused)[44], 1);
    script.read(11_003, &abort(&req, -13));
    assert!(matches!(
        script.notices.as_slice(),
        [Notice::Call(CALL, Outcome::Aborted(-13, _))]
    ));
}

#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "rule 7: both clocks are scripted"
)]
fn boot_doubt_only_ends_boot_deadlines_and_pre_is_first_sent() {
    let mut script = Script::opened();
    let second = ConnId(2);
    script.at(0, Input::Open(open(second), &mut draw_pair(1, 2)));
    assert_eq!(script.notices.pop(), Some(Notice::Opened(second, Ok(()))));
    let awake = Deadline::awake_after(&stamp(0), &stamp(0), Duration::from_secs(100)).unwrap();
    script.at(0, Input::Start(start(HANDLE, CALL)));
    script.at(
        0,
        Input::Start(Start {
            deadline: awake,
            ..start(second, CallId(2))
        }),
    );
    let _ = script.handed(1, 2);
    let mut post = stamp(4);
    post.boot = BootInstant::from_nanos(0);
    post.doubt.boot = 1;
    let req = script.request(RequestResult::Accepted(Bracket {
        pre: Some(stamp(3)),
        post: Some(post),
    }));
    let reply = data(&req, 1, 4, b"awake");
    let mut read = stamp(5);
    read.doubt.boot = 1;
    script.step(Some(read), raw(&reply));
    let [
        Notice::Call(CALL, Outcome::Failed(Failure::DeadlineExceeded { clock_failed: true }, true)),
        Notice::Call(CallId(2), Outcome::Completed(reply)),
    ] = script.notices.as_slice()
    else {
        panic!("unexpected verdicts: {:?}", script.notices);
    };
    assert_eq!(reply.first_sent, Some(stamp(3)));
    assert_eq!(reply.via.received, Some(read));
}

#[test]
fn full_live_tables_refuse_an_open_and_keep_every_connection() {
    let mut script = Script::default();
    for id in 1..=4096 {
        let handle = ConnId(u64::from(id));
        script.at(0, Input::Open(open(handle), &mut draw_pair(1, id)));
        assert_eq!(script.notices.pop(), Some(Notice::Opened(handle, Ok(()))));
    }
    let refused = ConnId(4097);
    script.at(0, Input::Open(open(refused), &mut |_| panic!("bound drew")));
    assert_eq!(
        script.notices.pop(),
        Some(Notice::Opened(refused, Err(OpenError::Bound)))
    );
    assert!(!script.machine.is_open(refused));
    for id in 1..=4096 {
        assert!(script.machine.is_open(ConnId(id)));
    }
}
