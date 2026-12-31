// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! First-read callback transport after an outgoing call has ended.

use ironafs_rx::acceptor::{
    Acceptor, EmptyReceive, IdleConnection, IdleConnectionKey, Procedure, Request,
};
use ironafs_rx::machine::DrainRequired;
use ironafs_rx::packet::{DropReason, Frame};
use ironafs_rx::{AddrFamily, ConnId, EndpointGeneration, ServiceId};
use ironafs_time::{BootInstant, Stamp};

use super::acceptor_script::{IDENTITY, Site, ack, clock, data_start, wire};
use super::support::stamp_at;

const RESET: [u8; 48] = {
    let mut bytes = [0; 48];
    bytes[3] = 213;
    bytes
};
const QUESTION: [u8; 4] = [0, 1, 0, 2];
const PROCEDURES: [Procedure<'static>; 2] = [
    Procedure {
        request: Request::Word {
            word: 213,
            length: 48,
        },
        reply: &[],
        identity: false,
    },
    Procedure {
        request: Request::Exact(&QUESTION),
        reply: &IDENTITY,
        identity: true,
    },
];

type Idle = Acceptor<'static, IdleConnectionKey>;

fn idle() -> Idle {
    Acceptor::new_idle(ServiceId(1), &PROCEDURES).unwrap()
}

fn connection(site: Site) -> IdleConnection {
    IdleConnection {
        key: IdleConnectionKey {
            connection: site.connection,
            local: site.local,
            peer: site.peer,
        },
        accepted: Some(clock(0).awake),
    }
}

#[track_caller]
fn read(rx: &mut Idle, site: Site, now: Stamp, link: Option<IdleConnection>, bytes: &[u8]) {
    let frame = Frame::decode_routed(bytes, site.peer).unwrap();
    assert_eq!(rx.read(site.local, frame, now, link), Ok(()));
}

fn request(number: u32, identity: bool) -> Vec<u8> {
    data_start(0, number, if identity { &QUESTION } else { &RESET })
}

#[track_caller]
fn attempt(rx: &mut Idle, now: Stamp, link: IdleConnection, accepted: bool) -> Vec<u8> {
    let ready = rx.ready().unwrap();
    assert_eq!(ready.connection, link.key);
    let mut out = vec![0; 468];
    let len = rx
        .prepare(
            ready.id,
            now,
            Some(link),
            Some(EmptyReceive::from_would_block(link.key.local, now)),
            &mut out,
        )
        .unwrap()
        .unwrap();
    out.truncate(len);
    assert!(rx.sent(ready.id, accepted, now.boot));
    out
}

#[test]
fn idle_start_requires_actual_acceptance_at_the_exact_endpoint() {
    let mut rx = idle();
    let site = Site::new(1, 1);
    let link = connection(site);
    let now = clock(0);
    let q = request(1, true);
    for (route, facts) in [
        (site, None),
        (
            site,
            Some(IdleConnection {
                accepted: None,
                ..link
            }),
        ),
        (
            site,
            Some(IdleConnection {
                accepted: Some(clock(1).awake),
                ..link
            }),
        ),
        (Site::new(1, 2), Some(link)),
        (
            Site {
                local: (site.local.0, EndpointGeneration(2)),
                ..site
            },
            Some(link),
        ),
    ] {
        read(&mut rx, route, now, facts, &q);
        assert_eq!(rx.ready(), None);
    }
    assert_eq!(
        rx.counts()
            .source(site.peer.0.ip())
            .map(|counts| counts.unmatched),
        Some(5)
    );
    for (offset, reason) in [
        (27, DropReason::NoService),
        (23, DropReason::BadSecurityIndex),
    ] {
        let mut invalid = q.clone();
        invalid[offset] = 2;
        read(&mut rx, site, now, Some(link), &invalid);
        assert_eq!(rx.counts().dropped(reason), 1);
        assert_eq!(rx.ready(), None);
    }
    // The accepted request is on a connection without a live outgoing call.
    read(&mut rx, site, now, Some(link), &q);
    assert_eq!(
        attempt(&mut rx, now, link, true),
        wire(0, 1, 1, 4, 1, 1, &IDENTITY)
    );
}

#[test]
fn idle_reply_outlives_outgoing_call_and_matches_current_connection() {
    let site = Site::new(1, 1);
    let link = connection(site);
    let now = clock(0);
    let q = request(1, false);
    let mut rx = idle();
    read(&mut rx, site, now, Some(link), &q);
    let ready = rx.ready().unwrap();

    // The owner ends its outgoing call. The guard still has the same link's
    // first DATA acceptance, even though there is no longer a call to supply.
    let now = clock(100);
    assert_eq!(rx.tick(Some(now)), Ok(()));
    assert_eq!(rx.ready(), Some(ready));
    assert_eq!(
        attempt(&mut rx, now, link, false),
        wire(0, 1, 1, 4, 1, 1, &[])
    );

    let q = request(2, true);
    for current in [
        None, // Closing, a permit loss, or a send fence.
        Some(IdleConnection {
            accepted: None,
            ..link
        }),
        Some(IdleConnection {
            accepted: Some(clock(101).awake),
            ..link
        }),
        Some(IdleConnection {
            key: IdleConnectionKey {
                connection: ConnId(90),
                ..link.key
            },
            ..link
        }),
        Some(connection(Site::new(1, 2))),
        Some(connection(Site {
            local: (site.local.0, EndpointGeneration(2)),
            ..site
        })),
    ] {
        read(&mut rx, site, now, Some(link), &q);
        let id = rx.ready().unwrap().id;
        let mut out = [0x55; 468];
        assert_eq!(
            rx.prepare(
                id,
                now,
                current,
                Some(EmptyReceive::from_would_block(link.key.local, now)),
                &mut out
            ),
            Ok(None),
            "current connection facts {current:?}"
        );
        assert_eq!(out, [0x55; 468]);
        assert_eq!(rx.ready(), None);
    }
    assert_eq!(rx.acceptor_reply_refused(), 6);
    read(&mut rx, site, now, Some(link), &q);
    assert_eq!(
        attempt(&mut rx, now, link, true),
        wire(0, 2, 1, 4, 1, 2, &IDENTITY)
    );
}

#[test]
fn idle_start_refuses_a_replacement_connection_until_retirement() {
    let site = Site::new(1, 1);
    let first = connection(site);
    let replacement = connection(Site {
        connection: ConnId(90),
        ..site
    });
    let now = clock(0);
    let mut rx = idle();
    read(&mut rx, site, now, Some(first), &request(1, false));
    assert_eq!(
        attempt(&mut rx, now, first, true),
        wire(0, 1, 1, 4, 1, 1, &[])
    );

    let next = request(2, false);
    read(&mut rx, site, now, Some(replacement), &next);
    assert_eq!(rx.ready(), None);

    assert_eq!(rx.connection_retired(first.key.connection), Ok(()));
    read(&mut rx, site, now, Some(replacement), &next);
    assert_eq!(
        attempt(&mut rx, now, replacement, true),
        wire(0, 2, 1, 4, 1, 1, &[])
    );
}

#[test]
fn idle_retirement_period_and_generation_purge_queued_and_committed_state() {
    #[derive(Clone, Copy, Debug)]
    enum End {
        Retirement,
        Period,
        Generation,
    }

    let site = Site::new(1, 1);
    let other = Site::new(2, 1);
    let link = connection(site);
    let now = clock(0);
    for end in [End::Retirement, End::Period, End::Generation] {
        let mut rx = idle();
        read(
            &mut rx,
            other,
            now,
            Some(connection(other)),
            &request(1, false),
        );
        let other_ready = rx.ready().unwrap();
        assert_eq!(rx.refuse(other_ready.id), Ok(()));
        read(&mut rx, site, now, Some(link), &request(1, false));
        assert_eq!(
            attempt(&mut rx, now, link, false),
            wire(0, 1, 1, 4, 1, 1, &[])
        );
        read(&mut rx, site, now, Some(link), &request(2, false));
        let old = rx.ready().unwrap();
        read(
            &mut rx,
            other,
            now,
            Some(connection(other)),
            &request(1, false),
        );

        match end {
            End::Retirement => assert_eq!(rx.connection_retired(site.connection), Ok(())),
            End::Period => assert_eq!(rx.purge(None), Ok(())),
            End::Generation => assert_eq!(rx.purge(Some(site.local)), Ok(())),
        }
        if matches!(end, End::Retirement) {
            assert_eq!(rx.ready().unwrap().connection, connection(other).key);
            assert_eq!(rx.refuse(rx.ready().unwrap().id), Ok(()));
        }
        assert_eq!(rx.ready(), None, "lifetime case {end:?}");
        assert_eq!(
            rx.prepare(
                old.id,
                now,
                Some(link),
                Some(EmptyReceive::from_would_block(link.key.local, now)),
                &mut [0; 468]
            ),
            Ok(None)
        );

        let next = Site {
            connection: ConnId(900),
            local: if matches!(end, End::Generation) {
                (site.local.0, EndpointGeneration(2))
            } else {
                site.local
            },
            ..site
        };
        read(&mut rx, next, now, None, &request(1, false));
        assert_eq!(rx.ready(), None);
        let next_link = connection(next);
        read(&mut rx, next, now, Some(next_link), &request(1, false));
        assert_eq!(
            attempt(&mut rx, now, next_link, true),
            wire(0, 1, 1, 4, 1, 1, &[])
        );
    }
}

#[test]
fn idle_retirement_requires_an_unresolved_send_to_be_drained() {
    let site = Site::new(1, 1);
    let link = connection(site);
    let now = clock(0);
    let mut rx = idle();
    read(&mut rx, site, now, Some(link), &request(1, false));
    let id = rx.ready().unwrap().id;
    assert_eq!(
        rx.prepare(
            id,
            now,
            Some(link),
            Some(EmptyReceive::from_would_block(link.key.local, now)),
            &mut [0; 468]
        ),
        Ok(Some(28))
    );
    assert_eq!(rx.connection_retired(site.connection), Err(DrainRequired));
    assert!(rx.sent(id, true, now.boot));
    assert_eq!(rx.connection_retired(site.connection), Ok(()));
    assert_eq!(rx.due(), (None, None));
}

#[test]
fn idle_guard_rejects_missing_stale_future_and_other_era_evidence() {
    let site = Site::new(1, 1);
    let link = connection(site);
    let prepared_at = clock(999);
    let guard = clock(1000);
    let mut wrong_era = clock(999);
    wrong_era.doubt.boot = 1;
    let q = request(1, true);
    for evidence in [None, Some(clock(0)), Some(clock(1001)), Some(wrong_era)] {
        let mut rx = idle();
        read(&mut rx, site, prepared_at, Some(link), &q);
        let id = rx.ready().unwrap().id;
        assert_eq!(
            rx.prepare(
                id,
                guard,
                Some(link),
                evidence.map(|stamp| EmptyReceive::from_would_block(site.local, stamp)),
                &mut [0; 468]
            ),
            Ok(None),
            "evidence {evidence:?}"
        );
        assert_eq!(rx.acceptor_reply_refused(), 1);
        assert_eq!(rx.ready(), None);
        read(&mut rx, site, guard, Some(link), &q);
        let id = rx.ready().unwrap().id;
        assert_eq!(
            rx.prepare(
                id,
                guard,
                Some(link),
                Some(EmptyReceive::from_would_block(site.local, clock(1))),
                &mut [0; 468]
            ),
            Ok(Some(468))
        );
        assert!(rx.sent(id, true, guard.boot));
    }
}

#[test]
fn idle_guard_rejects_evidence_from_another_local_endpoint() {
    let mut site = Site::new(1, 1);
    site.local.1 = EndpointGeneration(2);
    let link = connection(site);
    let receipt = clock(1);
    let guard = clock(2);
    let question = request(1, true);
    let mut rx = idle();

    for other_local in [
        (site.local.0, EndpointGeneration(1)),
        (AddrFamily::V6, site.local.1),
    ] {
        read(&mut rx, site, guard, Some(link), &question);
        let id = rx.ready().unwrap().id;
        let empty_receive = EmptyReceive::from_would_block(other_local, receipt);
        let mut out = [0x55; 468];
        assert_eq!(
            rx.prepare(id, guard, Some(link), Some(empty_receive), &mut out),
            Ok(None)
        );
        assert_eq!(rx.ready(), None);
        assert_eq!(out, [0x55; 468]);
    }
    assert_eq!(rx.acceptor_reply_refused(), 2);

    read(&mut rx, site, guard, Some(link), &question);
    let id = rx.ready().unwrap().id;
    let empty_receive = EmptyReceive::from_would_block(site.local, receipt);
    assert_eq!(
        rx.prepare(id, guard, Some(link), Some(empty_receive), &mut [0; 468]),
        Ok(Some(468))
    );
    assert!(rx.sent(id, true, guard.boot));
}

#[test]
fn idle_guard_expires_at_boot_deadline_across_suspend() {
    let site = Site::new(1, 1);
    let link = connection(site);
    let mut rx = idle();
    let q = request(1, false);
    read(&mut rx, site, clock(0), Some(link), &q);
    let ready = rx.ready().unwrap();
    let before = Stamp {
        boot: BootInstant::from_nanos(59_999_999_999),
        episodes: 1,
        ..stamp_at(60_000, 1)
    };
    let guard = Stamp {
        episodes: before.episodes,
        ..stamp_at(60_000, 1)
    };
    assert_eq!(rx.due(), (Some(guard.boot), None));
    assert_eq!(rx.tick(Some(before)), Ok(()));
    assert_eq!(rx.ready(), Some(ready));
    assert_eq!(rx.counts().dropped(DropReason::ReplyExpired), 0);
    assert_eq!(
        rx.prepare(
            ready.id,
            guard,
            Some(link),
            Some(EmptyReceive::from_would_block(link.key.local, guard)),
            &mut [0; 468]
        ),
        Ok(None)
    );
    assert_eq!(rx.counts().dropped(DropReason::ReplyExpired), 1);
    assert_eq!(rx.due(), (None, None));
    read(&mut rx, site, guard, Some(link), &q);
    assert_eq!(
        attempt(&mut rx, guard, link, true),
        wire(0, 1, 1, 4, 1, 1, &[])
    );
}

#[test]
fn idle_guard_clock_doubt_and_fault_purge_without_spending() {
    let site = Site::new(1, 1);
    let link = connection(site);
    let q = request(1, true);
    for failed in [false, true] {
        let mut rx = idle();
        read(&mut rx, site, clock(0), Some(link), &q);
        let old = rx.ready().unwrap();
        let mut guard = clock(10);
        guard.doubt.boot = 1;
        if failed {
            assert_eq!(rx.tick(None), Ok(()));
            assert_eq!(rx.ready(), None);
            assert_eq!(rx.tick(Some(guard)), Ok(()));
        } else {
            assert_eq!(
                rx.prepare(
                    old.id,
                    guard,
                    Some(link),
                    Some(EmptyReceive::from_would_block(link.key.local, guard)),
                    &mut [0; 468]
                ),
                Ok(None)
            );
        }
        assert_eq!(rx.ready(), None);
        let mut early = clock(1009);
        early.doubt.boot = 1;
        read(&mut rx, site, early, Some(link), &q);
        assert_eq!(rx.ready(), None);
        let mut boundary = clock(1010);
        boundary.doubt.boot = 1;
        read(&mut rx, site, boundary, Some(link), &q);
        assert_eq!(
            attempt(&mut rx, boundary, link, true),
            wire(0, 1, 1, 4, 1, 1, &IDENTITY)
        );
    }
}

#[test]
fn idle_full_socket_spends_number_and_quota_without_retry() {
    let site = Site::new(1, 1);
    let link = connection(site);
    let mut rx = idle();
    let q = request(1, true);
    read(&mut rx, site, clock(0), Some(link), &q);
    assert_eq!(
        attempt(&mut rx, clock(0), link, false),
        wire(0, 1, 1, 4, 1, 1, &IDENTITY)
    );
    assert_eq!(rx.ready(), None);
    assert_eq!(rx.due(), (None, None));
    read(&mut rx, site, clock(999), Some(link), &request(2, true));
    assert_eq!(rx.ready(), None);
    read(&mut rx, site, clock(1000), Some(link), &q);
    assert_eq!(rx.counts().dropped(DropReason::StaleCall), 1);
    assert_eq!(rx.ready(), None);
    read(&mut rx, site, clock(1000), Some(link), &request(2, true));
    assert_eq!(
        attempt(&mut rx, clock(1000), link, true),
        wire(0, 2, 1, 4, 1, 2, &IDENTITY)
    );
}

#[test]
fn idle_overlap_restart_ack_and_abort_preserve_attempt_watermark() {
    let site = Site::new(1, 1);
    let link = connection(site);
    let now = clock(0);
    for first in [3, 4] {
        let mut rx = idle();
        let q = request(first, true);
        let restart = wire(4, 1, 1, 5, 1, 9, &RESET);
        read(&mut rx, site, now, Some(link), &q);
        let ready = rx.ready();
        read(&mut rx, site, now, Some(link), &q);
        read(&mut rx, site, now, Some(link), &restart);
        read(&mut rx, site, now, Some(link), &ack(0, first, 8, 0));
        assert_eq!(rx.ready(), ready);
        assert_eq!(
            attempt(&mut rx, now, link, true),
            wire(0, first, 1, 4, 1, 1, &IDENTITY)
        );
        for len in [46, 64] {
            read(&mut rx, site, now, Some(link), &ack(0, first, 8, 0)[..len]);
            assert_eq!(rx.due().0, Some(clock(60_000).boot));
        }
        if first == 4 {
            let mut long_ack = ack(0, first, 8, 0);
            long_ack.push(0);
            read(&mut rx, site, now, Some(link), &long_ack);
            assert_eq!(rx.due(), (None, None));
            read(&mut rx, site, now, Some(link), &q);
            assert_eq!(rx.ready(), None);
        }
        read(&mut rx, site, now, Some(link), &restart);
        let abort = wire(4, 1, 4, 1, 0, 0, &1_u32.to_be_bytes());
        read(&mut rx, site, now, Some(link), &abort);
        assert_eq!(rx.ready(), None);
        read(&mut rx, site, now, Some(link), &restart);
        assert_eq!(
            attempt(&mut rx, now, link, true),
            wire(4, 1, 1, 4, 1, 1, &[])
        );
        read(&mut rx, site, now, Some(link), &abort);
        assert_eq!(rx.due(), (None, None));
        read(&mut rx, site, now, Some(link), &restart);
        assert_eq!(rx.ready(), None);
        read(
            &mut rx,
            site,
            now,
            Some(link),
            &wire(4, 2, 1, 5, 1, 9, &QUESTION),
        );
        assert_eq!(rx.ready(), None, "restart must preserve the address quota");
    }
}

#[test]
fn idle_invalid_start_cannot_claim_the_slot_or_advance_the_watermark() {
    let site = Site::new(1, 1);
    let link = connection(site);
    let now = clock(0);
    let edge = 0x7fff_ffff;
    for committed in [false, true] {
        for incoming_connection in [0, 4] {
            let starts = [
                wire(incoming_connection, edge, 1, 1, 1, 9, &RESET),
                wire(incoming_connection + 1, edge, 1, 5, 1, 9, &RESET),
                wire(incoming_connection, edge, 1, 0x0d, 1, 9, &RESET),
                wire(
                    incoming_connection,
                    edge,
                    1,
                    5,
                    1,
                    9,
                    &205_u32.to_be_bytes(),
                ),
                wire(
                    incoming_connection,
                    edge,
                    1,
                    5,
                    1,
                    9,
                    &999_u32.to_be_bytes(),
                ),
                wire(incoming_connection, edge, 1, 5, 1, 9, &RESET[..47]),
            ];
            for bad in starts {
                for valid_number in [edge - 1, edge] {
                    let mut rx = idle();
                    if committed {
                        read(&mut rx, site, now, Some(link), &request(1, false));
                        assert_eq!(attempt(&mut rx, now, link, true).len(), 28);
                    }
                    read(&mut rx, site, now, Some(link), &bad);
                    assert_eq!(rx.ready(), None, "invalid frame {bad:02x?}");
                    let valid = wire(incoming_connection, valid_number, 1, 5, 1, 9, &RESET);
                    read(&mut rx, site, now, Some(link), &valid);
                    let serial = if committed && incoming_connection == 0 {
                        2
                    } else {
                        1
                    };
                    assert_eq!(
                        attempt(&mut rx, now, link, true),
                        wire(incoming_connection, valid_number, 1, 4, 1, serial, &[])
                    );
                }
            }
        }
    }
}

#[test]
fn idle_mixed_replies_fill_the_address_allowance_until_one_boot_second() {
    let site = Site::new(1, 1);
    let other = Site::new(1, 2);
    let link = connection(site);
    let other_link = connection(other);
    let now = clock(0);
    let boundary = clock(1000);
    let mut rx = idle();

    for number in 1..=4 {
        let identity = number == 1;
        let body = if identity { IDENTITY.as_slice() } else { &[] };
        read(&mut rx, site, now, Some(link), &request(number, identity));
        assert!(
            rx.ready().is_some(),
            "reply {number} refused within the 552-byte allowance"
        );
        let reply = attempt(&mut rx, now, link, true);
        assert_eq!(reply, wire(0, number, 1, 4, 1, number, body));
        assert_eq!(reply.len(), if identity { 468 } else { 28 });
    }

    // A fresh port shares the allowance, while the original port keeps its watermark.
    let fifth = request(5, false);
    for (source, connected) in [(site, link), (other, other_link)] {
        read(&mut rx, source, clock(999), Some(connected), &fifth);
        assert_eq!(rx.ready(), None);
    }
    assert_eq!(rx.counts().dropped(DropReason::OverloadDropped), 2);
    read(&mut rx, site, boundary, Some(link), &request(4, false));
    assert_eq!(rx.ready(), None);
    assert_eq!(rx.counts().dropped(DropReason::StaleCall), 1);

    // A replacement link can use the other port, proving the refusal left no slot.
    let replacement = Site {
        connection: ConnId(900),
        ..other
    };
    let replacement_link = connection(replacement);
    read(
        &mut rx,
        replacement,
        boundary,
        Some(replacement_link),
        &fifth,
    );
    assert_eq!(
        attempt(&mut rx, boundary, replacement_link, true),
        wire(0, 5, 1, 4, 1, 1, &[])
    );
    read(&mut rx, site, boundary, Some(link), &fifth);
    assert_eq!(
        attempt(&mut rx, boundary, link, true),
        wire(0, 5, 1, 4, 1, 5, &[])
    );
}

#[test]
fn idle_quota_refusal_preserves_a_committed_slot_and_frees_a_new_slot() {
    let site = Site::new(1, 1);
    let other = Site::new(1, 2);
    let link = connection(site);
    let other_link = connection(other);
    let now = clock(0);
    let boundary = clock(1000);

    for committed in [false, true] {
        for incoming_connection in [0, 4] {
            let mut rx = idle();
            if committed {
                read(&mut rx, site, now, Some(link), &request(1, false));
                assert_eq!(attempt(&mut rx, now, link, true).len(), 28);
            }
            let last_other = if committed { 3 } else { 4 };
            for number in 1..last_other {
                read(
                    &mut rx,
                    other,
                    now,
                    Some(other_link),
                    &request(number, false),
                );
                assert_eq!(attempt(&mut rx, now, other_link, true).len(), 28);
            }
            read(
                &mut rx,
                other,
                now,
                Some(other_link),
                &request(last_other, false),
            );

            let q = wire(incoming_connection, 3, 1, 5, 1, 9, &RESET);
            read(&mut rx, site, now, Some(link), &q);
            assert_eq!(attempt(&mut rx, now, other_link, true).len(), 28);
            let waiting = rx.ready().unwrap();
            assert_eq!(
                rx.prepare(
                    waiting.id,
                    now,
                    Some(link),
                    Some(EmptyReceive::from_would_block(link.key.local, now)),
                    &mut [0; 468]
                ),
                Ok(None)
            );
            assert_eq!(rx.ready(), None);

            read(&mut rx, site, clock(999), Some(link), &q);
            assert_eq!(rx.ready(), None);
            assert_eq!(rx.counts().dropped(DropReason::OverloadDropped), 2);
            let current = if committed {
                read(&mut rx, site, boundary, Some(link), &request(1, false));
                assert_eq!(rx.counts().dropped(DropReason::StaleCall), 1);
                link
            } else {
                connection(Site {
                    connection: ConnId(900),
                    ..site
                })
            };
            read(&mut rx, site, boundary, Some(current), &q);
            let serial = if committed && incoming_connection == 0 {
                2
            } else {
                1
            };
            assert_eq!(
                attempt(&mut rx, boundary, current, true),
                wire(incoming_connection, 3, 1, 4, 1, serial, &[])
            );
        }
    }
}

#[test]
fn idle_identity_allowance_survives_every_slot_lifetime_boundary() {
    let site = Site::new(1, 1);
    let mut rx = idle();
    let now = clock(0);
    let link = connection(site);
    read(&mut rx, site, now, Some(link), &request(1, true));
    assert_eq!(attempt(&mut rx, now, link, true).len(), 468);
    assert_eq!(rx.connection_retired(site.connection), Ok(()));
    assert_eq!(rx.purge(Some(site.local)), Ok(()));
    assert_eq!(rx.purge(None), Ok(()));

    let next = Site {
        local: (site.local.0, EndpointGeneration(2)),
        ..Site::new(1, 2)
    };
    let next_link = connection(next);
    let restart = wire(4, 1, 1, 5, 1, 9, &QUESTION);
    read(&mut rx, next, clock(999), Some(next_link), &restart);
    assert_eq!(rx.ready(), None);
    assert_eq!(rx.counts().dropped(DropReason::OverloadDropped), 1);
    read(&mut rx, next, clock(1000), Some(next_link), &restart);
    assert_eq!(
        attempt(&mut rx, clock(1000), next_link, true),
        wire(4, 1, 1, 4, 1, 1, &IDENTITY)
    );
}
