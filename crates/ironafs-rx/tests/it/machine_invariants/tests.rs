// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Seeded scripts and explicit cases for sparse transitions.

use ironafs_test_support::Property;

use ironafs_time::Doubt;

use super::script::{drain, mutated_packet, peer_ack};
use super::*;

#[test]
fn seeded_outgoing_scripts_match_the_reference() {
    Property::new("two outgoing Rx calls")
        .cases(512)
        .check(|source| source.bytes(0..=2049), |bytes| check_input(bytes));
}

#[test]
fn send_brackets_check_both_samples_and_fault_other_calls_on_missing_samples() {
    let cases = [
        (None, Some(stamp(2))),
        (Some(stamp(1)), None),
        (None, None),
        (Some(stamp(1)), Some(stamp(20_000))),
        (Some(stamp(20_000)), Some(stamp(20_001))),
        (
            Some(stamp(20_000)),
            Some(Stamp {
                doubt: Doubt { boot: 1, awake: 0 },
                ..stamp(20_001)
            }),
        ),
        (Some(stamp(2)), Some(stamp(1))),
        (
            Some(stamp(1)),
            Some(Stamp {
                boot: stamp(0).boot,
                ..stamp(2)
            }),
        ),
        (
            Some(stamp(1)),
            Some(Stamp {
                doubt: Doubt { boot: 1, awake: 0 },
                ..stamp(2)
            }),
        ),
        (
            Some(Stamp {
                doubt: Doubt { boot: 1, awake: 0 },
                ..stamp(1)
            }),
            Some(stamp(2)),
        ),
        (
            Some(stamp(1)),
            Some(Stamp {
                doubt: Doubt { boot: 0, awake: 1 },
                ..stamp(2)
            }),
        ),
        (
            Some(Stamp {
                doubt: Doubt { boot: 0, awake: 1 },
                ..stamp(1)
            }),
            Some(stamp(2)),
        ),
        (Some(stamp(1)), Some(stamp(2))),
    ];
    for (pre, post) in cases {
        for family in [AddrFamily::V4, AddrFamily::V6] {
            for handoff in [RequestResult::Accepted, RequestResult::Uncertain] {
                let mut run = Run::new(8);
                assert_eq!(run.prepare(), Some(SendKind::Request));
                if family == AddrFamily::V6 {
                    run.send(SendResult::Request(RequestResult::Accepted(Bracket {
                        pre: Some(stamp(0)),
                        post: Some(stamp(1)),
                    })));
                    assert_eq!(run.prepare(), Some(SendKind::Request));
                }
                run.send(SendResult::Request(handoff(Bracket { pre, post })));
                run.step(Some(stamp(3)), Input::Tick);
                drain(&mut run, stamp(3), 4, 4);
            }
        }
    }
}

fn live() -> Run {
    let mut run = Run::new(256);
    drain(&mut run, stamp(0), 4, 3);
    run
}

#[test]
fn due_includes_each_clock_and_every_expired_call_ends() {
    let mut run = Run::new(10);
    run.step(Some(stamp(20_000)), Input::Tick);
    assert_eq!(run.prepare(), None);

    let mut run = live();
    run.step(Some(stamp(10_001)), Input::Tick);
    assert_eq!(run.prepare(), None);
}

#[test]
fn clock_fault_ends_queued_and_handed_calls_despite_its_stamp() {
    let mut run = Run::new(8);
    assert_eq!(run.prepare(), Some(SendKind::Request));
    run.send(SendResult::Request(RequestResult::Accepted(Bracket {
        pre: Some(stamp(0)),
        post: Some(stamp(1)),
    })));
    run.step(Some(stamp(2)), Input::ClockFault);
    assert!(run.sites.iter().all(|site| site.call.is_none()));
    assert_eq!(run.prepare(), None);
}

#[test]
fn start_needs_a_sample_without_new_doubt_before_it_looks_at_the_connection() {
    let doubtful = |boot, awake| {
        Some(Stamp {
            doubt: Doubt { boot, awake },
            ..stamp(2)
        })
    };
    // The first connection's calls have a boot deadline, the second's an awake one.
    for (index, now) in [
        (0, None),
        (1, None),
        (0, doubtful(1, 0)),
        (1, doubtful(0, 1)),
        (0, doubtful(0, 1)),
        (1, doubtful(1, 0)),
    ] {
        for state in 0..3 {
            let mut run = live();
            let handle = run.sites[index].open.handle;
            if state > 0 {
                run.step(Some(stamp(1)), Input::Cancel(CallId(handle.0)));
            }
            if state > 1 {
                run.step(Some(stamp(1)), Input::Close(handle));
            }
            let next = start(&run.sites[index], 9, 8, stamp(1)).unwrap();
            run.step(now, Input::Start(next));
            drain(&mut run, stamp(2), 4, 4);
        }
    }
}

#[test]
fn hearing_restarts_only_for_accepted_packets() {
    for case in 0..5 {
        let mut run = live();
        let site = &run.sites[0];
        let (local, peer) = (site.open.local, site.open.peer);
        let packets = match case {
            0 => [None, Some(peer_ack(site, 8, 0, 1, None))],
            1 => [
                Some(site.packet(1, 2, 1, 10, b"a")),
                Some(site.packet(1, 2, 2, 11, b"b")),
            ],
            2 => [None, Some(peer_ack(site, 8, 0, 3, None))],
            3 => [
                Some(peer_ack(site, 8, 0, 2, None)),
                Some(peer_ack(site, 8, 0, 1, None)),
            ],
            _ => [
                Some(site.packet(1, 4, 3, 10, b"c")),
                Some(site.packet(1, 0, 4, 11, b"d")),
            ],
        };
        run.step(Some(stamp(1)), Input::Cancel(CallId(2)));
        for (ms, packet) in [1, 9_999].into_iter().zip(packets) {
            if let Some(packet) = packet {
                run.read_packet(Some(stamp(ms)), local, peer, &packet);
            }
        }
        run.step(Some(stamp(10_002)), Input::Tick);
        drain(&mut run, stamp(10_002), 4, 3);
    }
}

#[test]
fn delay_stays_armed_across_advances_and_writable_runs_no_ack_timer() {
    let mut run = live();
    let site = &run.sites[0];
    let (local, peer) = (site.open.local, site.open.peer);
    let packets =
        [(4, 0), (1, 2), (2, 2)].map(|(seq, flags)| site.packet(1, flags, seq, 73 + seq, b"a"));
    let closes_gap = site.packet(1, 0, 3, 76, b"a");
    let one_more = site.packet(1, 0, 5, 78, b"a");
    for (ms, bytes) in [1, 2, 3].into_iter().zip(packets) {
        run.read_packet(Some(stamp(ms)), local, peer, &bytes);
        assert_eq!(run.prepare(), None);
    }
    run.step(Some(stamp(102)), Input::Writable);
    assert_eq!(run.prepare(), None);
    run.step(Some(stamp(102)), Input::Tick);
    assert_eq!(run.prepare(), Some(SendKind::Ack));
    run.send(SendResult::Ack(AckResult::Accepted));
    run.read_packet(Some(stamp(103)), local, peer, &closes_gap);
    assert_eq!(run.prepare(), Some(SendKind::Ack));
    run.send(SendResult::Ack(AckResult::Lost));
    run.read_packet(Some(stamp(104)), local, peer, &one_more);
    assert_eq!(run.prepare(), None);
    run.step(Some(stamp(204)), Input::Tick);
    assert_eq!(run.prepare(), Some(SendKind::Ack));
    run.send(SendResult::Ack(AckResult::Accepted));
    assert_eq!(run.prepare(), None);
}

#[test]
fn requested_ping_before_data_preserves_pace() {
    for answer in [AckResult::Accepted, AckResult::Lost] {
        let mut run = live();
        let site = &run.sites[0];
        let (local, peer) = (site.open.local, site.open.peer);
        let pings = [0, 2].map(|flags| peer_ack(site, 6, flags, 1, None));
        let data = [1, 2].map(|seq| site.packet(1, 0, seq, 73 + seq, b"a"));
        run.read_packet(Some(stamp(1)), local, peer, &pings[0]);
        assert_eq!(run.prepare(), None);
        run.read_packet(Some(stamp(2)), local, peer, &pings[1]);
        assert_eq!(run.prepare(), Some(SendKind::Ack));
        run.send(SendResult::Ack(answer));
        run.read_packet(Some(stamp(3)), local, peer, &data[0]);
        assert_eq!(run.prepare(), None);
        run.read_packet(Some(stamp(4)), local, peer, &data[1]);
        assert_eq!(run.prepare(), Some(SendKind::Ack));
        run.send(SendResult::Ack(AckResult::Accepted));
        assert_eq!(run.prepare(), None);
    }
}

#[test]
fn requested_ack_after_gap_close_counts_every_contiguous_packet() {
    let mut run = live();
    let site = &run.sites[0];
    let (local, peer) = (site.open.local, site.open.peer);
    let [first, gap, closes_gap, next] = [(1, 0), (3, 0), (2, 2), (4, 0)]
        .map(|(seq, flags)| site.packet(1, flags, seq, 73 + seq, b"a"));
    for (ms, packet) in [(1, first), (2, gap)] {
        run.read_packet(Some(stamp(ms)), local, peer, &packet);
        assert_eq!(run.prepare(), None);
    }
    run.read_packet(Some(stamp(3)), local, peer, &closes_gap);
    assert_eq!(run.prepare(), Some(SendKind::Ack));
    run.send(SendResult::Ack(AckResult::Accepted));
    run.read_packet(Some(stamp(4)), local, peer, &next);
    assert_eq!(run.prepare(), None);
    run.step(Some(stamp(103)), Input::Tick);
    assert_eq!(run.prepare(), None);
    run.step(Some(stamp(104)), Input::Tick);
    assert_eq!(run.prepare(), Some(SendKind::Ack));
    run.send(SendResult::Ack(AckResult::Accepted));
    assert_eq!(run.prepare(), None);
}

#[test]
fn window_includes_31_ahead_and_empty_final_completes() {
    let mut run = live();
    let site = &run.sites[0];
    let (local, peer) = (site.open.local, site.open.peer);
    let packet = |seq, flags, body| site.packet(1, flags, seq, seq + 9, body);
    let packets: Vec<_> = core::iter::once(packet(33, 4, b"z"))
        .chain(core::iter::once(packet(32, 4, b"")))
        .chain((1..32).map(|n| packet(n, 2, b"a")))
        .collect();
    for bytes in packets {
        run.read_packet(Some(stamp(1)), local, peer, &bytes);
    }
    assert_eq!(run.prepare(), Some(SendKind::Ack));
    run.send(SendResult::Ack(AckResult::Accepted));
    assert_eq!(run.prepare(), None);
}

#[test]
fn ending_or_closing_one_call_preserves_the_other_calls_acks() {
    for end in 0..4 {
        let mut run = live();
        let packets = run.sites.each_ref().map(|site| {
            (
                site.open.local,
                site.open.peer,
                site.packet(1, if end == 3 { 6 } else { 2 }, 1, 111, b"a"),
            )
        });
        for (local, peer, bytes) in packets {
            run.read_packet(Some(stamp(1)), local, peer, &bytes);
        }
        match end {
            0 => {
                let site = &run.sites[0];
                let packet = site.packet(4, 0, 0, 7, &(-7_i32).to_be_bytes());
                run.read_packet(Some(stamp(2)), site.open.local, site.open.peer, &packet);
            }
            1 => run.step(Some(stamp(2)), Input::Cancel(CallId(1))),
            _ => run.step(Some(stamp(2)), Input::Close(ConnId(1))),
        }
        assert_eq!(run.prepare(), Some(SendKind::Ack));
        run.send(SendResult::Ack(AckResult::Refused));
        assert_eq!(run.prepare(), None);
    }
}

#[test]
fn cancel_and_close_report_whether_each_call_was_handed() {
    for close in [false, true] {
        let end = || {
            if close {
                Input::Close(ConnId(1))
            } else {
                Input::Cancel(CallId(1))
            }
        };
        for state in 0..4 {
            let mut run = Run::new(8);
            if state > 0 {
                assert_eq!(run.prepare(), Some(SendKind::Request));
                run.step(Some(stamp(0)), end());
                let result = match state {
                    1 => RequestResult::Blocked(Some(stamp(0).awake)),
                    _ => RequestResult::Accepted(Bracket {
                        pre: Some(stamp(0)),
                        post: Some(stamp(1)),
                    }),
                };
                run.send(SendResult::Request(result));
            }
            if state == 3 {
                let site = &run.sites[0];
                let packet = site.packet(1, 4, 1, 73, b"");
                run.read_packet(Some(stamp(1)), site.open.local, site.open.peer, &packet);
            }
            run.step(Some(stamp(2)), end());
            drain(&mut run, stamp(2), 4, 4);
        }
    }
}

#[test]
fn duplicate_call_handle_is_refused_even_on_an_idle_connection() {
    let mut run = live();
    run.step(Some(stamp(1)), Input::Cancel(CallId(2)));
    let duplicate = start(&run.sites[1], 1, 8, stamp(1)).unwrap();
    run.step(Some(stamp(1)), Input::Start(duplicate));
    assert_eq!(run.prepare(), None);
    run.step(Some(stamp(2)), Input::Cancel(CallId(1)));
}

#[test]
fn every_peer_header_and_body_byte_and_endpoint_can_vary_on_both_families() {
    for family in 0..2 {
        for (selector, kind) in [(0, 1), (1, 4), (2, 2)] {
            let base = live();
            let site = &base.sites[family];
            let baseline = match kind {
                1 => site.packet(1, 6, 1, 73, b"data"),
                2 => peer_ack(site, 6, 2, 1, Some(1)),
                _ => site.packet(4, 0, 0, 73, &(-7_i32).to_be_bytes()),
            };
            for change in 0..baseline.len() + 8 {
                let mut run = live();
                let (local, peer, changed) =
                    mutated_packet(site, selector, u8::try_from(change).unwrap());
                if change >= 8 {
                    let mut expected = baseline.clone();
                    expected[change - 8] ^= 0x81;
                    assert_eq!(changed, expected);
                } else if change <= 5 || (change == 6 && family == 1) {
                    assert_ne!((local, peer), (site.open.local, site.open.peer));
                    assert_eq!(changed, baseline);
                } else if change == 7 {
                    assert_eq!(changed, baseline[..28]);
                }
                run.read_packet(Some(stamp(1)), local, peer, &changed);
                drain(&mut run, stamp(1), 4, 3);
            }
        }
        for kind in 0..=63 {
            let mut run = live();
            let (local, peer, bytes) = mutated_packet(&run.sites[family], kind * 4 + 3, 255);
            assert_eq!(bytes[20], kind);
            run.read_packet(Some(stamp(1)), local, peer, &bytes);
            drain(&mut run, stamp(1), 4, 3);
        }
    }
}

#[test]
fn abort_count_uses_only_the_ending_reads_stamp() {
    for (ms, earlier_end) in [(10_001, false), (20_000, false), (10_001, true)] {
        let mut run = live();
        let site = &run.sites[0];
        let (local, peer) = (site.open.local, site.open.peer);
        let bytes = site.packet(4, 0, 0, 73, &(-7_i32).to_be_bytes());
        if earlier_end {
            run.step(Some(stamp(ms)), Input::Tick);
        }
        run.read_packet(Some(stamp(ms)), local, peer, &bytes);
        run.read_packet(Some(stamp(ms)), local, peer, &bytes);
    }
}

#[test]
fn in_order_empty_final_completes() {
    let mut run = live();
    let site = &run.sites[0];
    let (local, peer) = (site.open.local, site.open.peer);
    let packets = [
        site.packet(1, 0, 1, 73, b"x"),
        site.packet(1, 4, 2, 74, b""),
    ];
    for bytes in packets {
        run.read_packet(Some(stamp(1)), local, peer, &bytes);
    }
    assert_eq!(run.prepare(), Some(SendKind::Ack));
    run.send(SendResult::Ack(AckResult::Accepted));
    assert_eq!(run.prepare(), None);
}
