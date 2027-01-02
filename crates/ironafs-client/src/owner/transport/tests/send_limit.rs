// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The checked owner's arbitration with scripted socket outcomes.

use core::net::{Ipv4Addr, SocketAddrV4};
use std::{
    collections::VecDeque,
    io::ErrorKind,
    panic::{AssertUnwindSafe, catch_unwind},
};

use ironafs_budget::Account;
use ironafs_rx::{
    ConnId, NullClass,
    acceptor::{Acceptor, Procedure, Request},
    machine::{Failure, Local},
    packet::{SendHeader, encode_request},
};

use super::*;
use crate::{SendCutoff, SendLimit, owner::tests::Stop};

pub(in crate::owner) const FILE: SocketAddrV4 = SocketAddrV4::new(Ipv4Addr::LOCALHOST, 7010);
pub(in crate::owner) const LOCATION: SocketAddrV4 = SocketAddrV4::new(Ipv4Addr::LOCALHOST, 7011);
pub(in crate::owner) const MARK: BootInstant = BootInstant::from_nanos(5_000_000_000);
pub(in crate::owner) const END: BootInstant = BootInstant::from_nanos(10_000_000_000);
const PLAN: &[Procedure<'_>] = &[Procedure {
    request: Request::Exact(b"read"),
    reply: b"done",
    identity: false,
}];

#[track_caller]
pub(in crate::owner) fn stopped(run: impl FnOnce(), reason: SendCutoff) {
    assert_eq!(
        *catch_unwind(AssertUnwindSafe(run))
            .unwrap_err()
            .downcast::<SendCutoff>()
            .unwrap(),
        reason
    );
}

pub(in crate::owner) fn checked_send(
    peer: Peer,
    endpoints: [Peer; 2],
    refuse_destination: bool,
    before_cutoff: impl FnOnce(),
    time: &mut dyn FnMut() -> Result<(), SendCutoff>,
    attempt: impl FnOnce() -> Io<()>,
) -> CheckedSend<Io<()>> {
    assert_eq!(endpoints, [Peer(LOCATION.into()), Peer(FILE.into())]);
    if !endpoints.contains(&peer) || refuse_destination {
        return CheckedSend::Refused(SendRefusal::Destination);
    }
    before_cutoff();
    if let Err(reason) = time() {
        return CheckedSend::Refused(SendRefusal::Cutoff(reason));
    }
    let result = attempt();
    let cutoff = time().err();
    CheckedSend::Attempted { result, cutoff }
}

#[derive(Default)]
enum Change {
    #[default]
    None,
    Advance(u64),
    Signal(std::sync::Arc<Flag>),
    Regress,
    Fail,
}

impl Change {
    fn apply(self, site: &Site) {
        match self {
            Self::None => (),
            Self::Signal(watch) => watch.fire(),
            Self::Advance(nanos) => site.advance(Duration::from_nanos(nanos)),
            Self::Regress => site
                .clock
                .regress(ClockKind::Boot, Duration::from_nanos(1))
                .unwrap(),
            Self::Fail => site.clock.set_failing(ClockKind::Boot, true),
        }
    }
}

struct Attempt {
    result: Io<()>,
    after: Change,
    after_sample: Change,
}

struct Script<'a> {
    site: &'a Site,
    input: VecDeque<(Received, Vec<u8>)>,
    outcomes: VecDeque<Attempt>,
    before_socket: Change,
    change_at_attempt: Option<usize>,
    refuse_at: Option<usize>,
    refused: usize,
    attempted: Vec<Vec<u8>>,
}

impl Datagram for Script<'_> {
    fn receive(&mut self, bytes: &mut [u8]) -> Io<Received> {
        let Some((read, data)) = self.input.pop_front() else {
            return Io::WouldBlock;
        };
        bytes[..data.len()].copy_from_slice(&data);
        Io::Accepted(read)
    }

    fn send(&mut self, _: Local, _: Peer, _: &[u8]) -> Io<()> {
        panic!("lab traffic must use the checked socket")
    }

    fn send_checked(
        &mut self,
        _: Local,
        peer: Peer,
        bytes: &[u8],
        endpoints: [Peer; 2],
        time: &mut dyn FnMut() -> Result<(), SendCutoff>,
    ) -> CheckedSend<Io<()>> {
        let mut after_sample = Change::None;
        let change_now = self
            .change_at_attempt
            .is_none_or(|attempt| attempt == self.attempted.len());
        let out = checked_send(
            peer,
            endpoints,
            self.refuse_at == Some(self.attempted.len()),
            || {
                if change_now {
                    core::mem::take(&mut self.before_socket).apply(self.site);
                }
            },
            time,
            || {
                self.attempted.push(bytes.to_vec());
                let Attempt {
                    result,
                    after,
                    after_sample: post,
                } = self.outcomes.pop_front().unwrap_or(Attempt {
                    result: Io::Accepted(()),
                    after: Change::None,
                    after_sample: Change::None,
                });
                after.apply(self.site);
                after_sample = post;
                result
            },
        );
        if matches!(out, CheckedSend::Refused(_)) {
            self.refused += 1;
        } else {
            after_sample.apply(self.site);
        }
        out
    }
}

fn owner(site: &Site, mark: BootInstant) -> Owner<'_, Script<'_>> {
    owner_with_end(site, mark, END)
}

fn owner_with_end(site: &Site, mark: BootInstant, end: BootInstant) -> Owner<'_, Script<'_>> {
    site.owner_with(Script {
        site,
        input: VecDeque::new(),
        outcomes: VecDeque::new(),
        before_socket: Change::None,
        change_at_attempt: None,
        refuse_at: None,
        refused: 0,
        attempted: Vec::new(),
    })
    .with_send_limit(
        SendLimit::new(
            LOCATION,
            FILE,
            mark,
            end,
            site.clock.sample().unwrap(),
            &Stop,
        )
        .unwrap(),
    )
}

fn begin(owner: &mut Owner<'_, Script<'_>>, kind: Server, endpoint: SocketAddrV4) -> ConnId {
    let id = owner
        .open(kind, Peer(endpoint.into()), ServiceId(1), &NullClass)
        .unwrap();
    owner
        .begin(owner.io.site.read(id, kind, Duration::from_secs(20)))
        .unwrap();
    id
}

fn checked_owner(site: &Site, idle: bool) -> Owner<'_, Script<'_>> {
    let mut owner = owner(site, MARK);
    if idle {
        owner = owner
            .with_idle_service(std::sync::Arc::new(Flag::default()))
            .unwrap();
        assert_eq!(owner.receive(None), Ok(Io::WouldBlock));
    }
    owner
}

#[test]
fn idle_service_checks_outgoing_sends() {
    check_lab_owner_refuses_wrong_role_address_and_port_before_the_transport(true);
    check_lab_same_hold_repeat_rechecks_owner_after_error_or_interruption(true);
    check_lab_blocked_first_data_uses_a_fresh_checked_attempt(true);
    check_pace_ack_drops_on_would_block_and_retries_once_on_os_error(true);
    for completion in [false, true] {
        check_lab_ack_checks_the_owner_and_socket_clock(true, completion);
    }
    check_lab_refused_final_ack_ends_a_crossed_read_without_retrying(true);
}

#[test]
fn lab_owner_refuses_wrong_role_address_and_port_before_the_transport() {
    check_lab_owner_refuses_wrong_role_address_and_port_before_the_transport(false);
}

fn check_lab_owner_refuses_wrong_role_address_and_port_before_the_transport(idle: bool) {
    for (kind, peer) in [(Server::File, LOCATION), (Server::Location, FILE)]
        .into_iter()
        .flat_map(|(kind, wrong_role)| {
            let endpoint = if kind == Server::File { FILE } else { LOCATION };
            [
                (kind, wrong_role),
                (
                    kind,
                    SocketAddrV4::new(Ipv4Addr::new(127, 0, 0, 2), endpoint.port()),
                ),
                (kind, SocketAddrV4::new(*endpoint.ip(), 7012)),
            ]
        })
    {
        let site = Site::new();
        let mut owner = checked_owner(&site, idle);
        begin(&mut owner, kind, peer);
        owner.turn();
        assert_eq!(owner.io.attempted, [] as [Vec<u8>; 0], "{kind:?} to {peer}");
        assert_eq!(
            owner.take().unwrap().unwrap_err(),
            rpc(NotSentCause::Admission, false)
        );
        assert_eq!(owner.io.refused, 0);
        assert_eq!(owner.hints, 0);
    }
}

#[test]
fn lab_socket_clock_refusal_stops_without_a_possible_handoff_or_hint() {
    let site = Site::new();
    let mut owner = owner(&site, MARK);
    begin(&mut owner, Server::Location, LOCATION);
    owner.io.before_socket = Change::Advance(MARK.as_nanos());
    stopped(
        || {
            owner.turn();
        },
        SendCutoff::Mark,
    );
    assert_eq!(owner.io.refused, 1);
    assert_eq!(owner.io.attempted, [] as [Vec<u8>; 0]);
    assert_eq!(owner.hints, 0);
    assert_eq!(
        owner.active.as_ref().unwrap().refusal().cloned(),
        Some(rpc(NotSentCause::Deadline, false))
    );
}

#[test]
fn silent_mount_start_caps_its_call_at_the_sending_mark() {
    use ironafs_time::BootDeadline;
    use ironafs_vfs::{BindingId, ContextId, CredentialGeneration, Mint};

    let site = Site::new();
    let mut owner = owner(&site, MARK);
    owner.budget = usize::try_from(ironafs_proto::fs::REPLY_MAX + 64).unwrap();
    owner.io.before_socket = Change::Advance(MARK.as_nanos());
    stopped(
        || {
            let _ = crate::MountRunner::start(
                &mut owner,
                crate::MountConfig {
                    volume: b"test",
                    location: *LOCATION.ip(),
                    location_loopback_only: true,
                    file_addresses: &[*FILE.ip()],
                    binding: BindingId(1),
                    context: ContextId(1),
                    generation: CredentialGeneration(1),
                    permitted_uid: 1000,
                },
                Mint::new(),
                &ironafs_test_support::SeededRng::new(9),
                std::sync::Arc::new(ironafs_test_support::Flag::default()),
            );
        },
        SendCutoff::Mark,
    );
    assert_eq!(
        owner.active.as_ref().unwrap().deadline.boot_at(),
        Some(BootDeadline::at(MARK)),
    );
    assert_eq!(owner.io.attempted, [] as [Vec<u8>; 0]);
}

#[test]
fn lab_post_sample_stops_before_repeating_or_reading() {
    for (result, change, reason) in [
        (
            Io::Accepted(()),
            Change::Advance(MARK.as_nanos()),
            SendCutoff::Mark,
        ),
        (
            Io::Error(ErrorKind::Interrupted),
            Change::Advance(END.as_nanos()),
            SendCutoff::End,
        ),
        (Io::Error(ErrorKind::Other), Change::Fail, SendCutoff::Clock),
        (Io::WouldBlock, Change::Regress, SendCutoff::Clock),
    ] {
        let site = Site::new();
        site.advance(Duration::from_nanos(1));
        let mut owner = owner(&site, MARK);
        begin(&mut owner, Server::File, FILE);
        owner.io.outcomes.push_back(Attempt {
            result,
            after: change,
            after_sample: Change::None,
        });
        stopped(
            || {
                owner.turn();
            },
            reason,
        );
        assert_eq!(owner.io.attempted.len(), 1);
        assert_eq!(owner.hints, 0, "the cutoff precedes socket error handling");
        assert_eq!(
            owner.active.as_ref().unwrap().refusal().cloned(),
            Some(rpc(NotSentCause::Deadline, result != Io::WouldBlock))
        );
    }
}

#[test]
fn lab_owner_post_sample_catches_time_after_the_socket_sample() {
    let site = Site::new();
    let mut owner = owner(&site, MARK);
    begin(&mut owner, Server::File, FILE);
    owner.io.outcomes.push_back(Attempt {
        result: Io::Accepted(()),
        after: Change::None,
        after_sample: Change::Advance(END.as_nanos()),
    });
    stopped(
        || {
            owner.turn();
        },
        SendCutoff::End,
    );
    assert_eq!(owner.io.attempted.len(), 1);
    assert_eq!(
        owner.active.as_ref().unwrap().refusal().cloned(),
        Some(rpc(NotSentCause::Deadline, true))
    );
}

#[test]
fn lab_same_hold_repeat_rechecks_owner_after_error_or_interruption() {
    check_lab_same_hold_repeat_rechecks_owner_after_error_or_interruption(false);
}

fn check_lab_same_hold_repeat_rechecks_owner_after_error_or_interruption(idle: bool) {
    for error in [ErrorKind::Other, ErrorKind::Interrupted] {
        for (owner_late, socket_late, refused) in [
            (false, false, false),
            (true, false, false),
            (false, true, false),
            (false, false, true),
        ] {
            let site = Site::new();
            let mut owner = checked_owner(&site, idle);
            begin(&mut owner, Server::File, FILE);
            let ticket = owner.make_ticket(owner.active.as_ref().unwrap()).unwrap();
            owner.io.refuse_at = refused.then_some(1);
            if socket_late {
                owner.io.change_at_attempt = Some(1);
                owner.io.before_socket = Change::Advance(MARK.as_nanos());
            }
            owner.io.outcomes.push_back(Attempt {
                result: Io::Error(error),
                after: Change::None,
                after_sample: if owner_late {
                    Change::Advance(MARK.as_nanos())
                } else {
                    Change::None
                },
            });
            if owner_late || socket_late {
                stopped(
                    || {
                        owner.turn();
                    },
                    SendCutoff::Mark,
                );
                assert_eq!(owner.io.attempted.len(), 1);
                assert_eq!(owner.io.refused, usize::from(socket_late));
                assert_eq!(
                    owner.active.as_ref().unwrap().refusal().cloned(),
                    Some(rpc(NotSentCause::Deadline, true))
                );
            } else if refused {
                owner.turn();
                assert_eq!(owner.io.attempted.len(), 1);
                assert_eq!(owner.io.refused, 1);
                assert!(
                    owner
                        .active
                        .as_ref()
                        .unwrap()
                        .ticket
                        .as_ref()
                        .unwrap()
                        .binds(&ticket)
                );
                assert_eq!(
                    owner.take().unwrap().unwrap_err(),
                    rpc(NotSentCause::Admission, true)
                );
            } else {
                owner.turn();
                assert_eq!(owner.io.attempted.len(), 2);
                assert_eq!(owner.io.attempted[0], owner.io.attempted[1]);
            }
            assert_eq!(owner.hints, 1);
        }
    }
}

#[test]
fn lab_blocked_first_data_uses_a_fresh_checked_attempt() {
    check_lab_blocked_first_data_uses_a_fresh_checked_attempt(false);
}

fn check_lab_blocked_first_data_uses_a_fresh_checked_attempt(idle: bool) {
    for late in [None, Some(false), Some(true)] {
        let site = Site::new();
        // With fresh evidence the third sample is the send's owner guard,
        // after start_batch and pre_send and before the socket's own guard.
        let owner_guard_sample = 3;
        let clock = OnSample::at(&site, owner_guard_sample);
        let mut owner = checked_owner(&site, idle);
        begin(&mut owner, Server::File, FILE);
        owner.io.outcomes.push_back(Attempt {
            result: Io::WouldBlock,
            after: Change::None,
            after_sample: Change::None,
        });
        owner.turn();
        assert!(!owner.active.as_ref().unwrap().handed);
        site.advance(Duration::from_secs(1));
        if idle {
            assert_eq!(owner.receive(None), Ok(Io::WouldBlock));
            assert!(owner.ready_at(site.clock.sample().unwrap()));
        }
        if let Some(socket_late) = late {
            if socket_late {
                owner.io.before_socket = Change::Advance(MARK.as_nanos() - 1_000_000_000);
            } else {
                owner.clock = &clock;
            }
            stopped(
                || {
                    owner.turn();
                },
                SendCutoff::Mark,
            );
            if !socket_late {
                assert_eq!(clock.samples.load(Ordering::Relaxed), owner_guard_sample);
            }
            assert_eq!(
                owner.io.refused,
                usize::from(socket_late),
                "the owner's retry guard must stop before the socket is called"
            );
            assert_eq!(owner.io.attempted.len(), 1);
        } else {
            owner.turn();
            assert_eq!(owner.io.attempted.len(), 2);
            assert_ne!(owner.io.attempted[0], owner.io.attempted[1]);
        }
        assert_eq!(owner.hints, 0);
    }
}

#[derive(Clone, Copy)]
enum AckCutoff {
    BeforeOwner,
    BeforeSocket,
    AfterSocket,
    AfterOwner,
}

const ACK_CUTOFFS: [AckCutoff; 4] = [
    AckCutoff::BeforeOwner,
    AckCutoff::BeforeSocket,
    AckCutoff::AfterSocket,
    AckCutoff::AfterOwner,
];

#[track_caller]
fn assert_ack_stops_at_mark(
    owner: &mut Owner<'_, Script<'_>>,
    cutoff: AckCutoff,
    run: impl FnOnce(&mut Owner<'_, Script<'_>>),
) {
    let late = || Change::Advance(MARK.as_nanos());
    match cutoff {
        AckCutoff::BeforeOwner => late().apply(owner.io.site),
        AckCutoff::BeforeSocket => owner.io.before_socket = late(),
        AckCutoff::AfterSocket | AckCutoff::AfterOwner => {
            owner.io.outcomes.push_back(Attempt {
                result: Io::Accepted(()),
                after: if matches!(cutoff, AckCutoff::AfterSocket) {
                    late()
                } else {
                    Change::None
                },
                after_sample: if matches!(cutoff, AckCutoff::AfterOwner) {
                    late()
                } else {
                    Change::None
                },
            });
        }
    }
    stopped(|| run(owner), SendCutoff::Mark);
    assert_eq!(
        owner.io.refused,
        usize::from(matches!(cutoff, AckCutoff::BeforeSocket))
    );
    assert_eq!(
        owner.io.attempted.len(),
        1 + usize::from(matches!(
            cutoff,
            AckCutoff::AfterSocket | AckCutoff::AfterOwner
        ))
    );
    assert_eq!(
        owner.active.as_ref().unwrap().refusal().cloned(),
        Some(rpc(NotSentCause::Deadline, true))
    );
}

#[test]
fn lab_final_ack_checks_the_owner_and_socket_clock() {
    check_lab_ack_checks_the_owner_and_socket_clock(false, true);
}

fn check_lab_ack_checks_the_owner_and_socket_clock(idle: bool, completion: bool) {
    for cutoff in ACK_CUTOFFS {
        let site = Site::new();
        let mut owner = checked_owner(&site, idle);
        let id = begin(&mut owner, Server::File, FILE);
        owner.turn();
        let mut reply = owner.io.attempted[0].clone();
        if completion {
            reply[21] = 4;
            let wire = owner.links.get(&id).copied().unwrap().wire;
            let now = owner.clock.sample().unwrap();
            owner.step(
                Input::Read {
                    local: wire.local,
                    peer: wire.peer,
                    bytes: &reply,
                },
                Some(now),
            );
            assert!(matches!(
                owner.active.as_ref().unwrap().outcome,
                Some(ironafs_rx::machine::Outcome::Completed(_))
            ));
            assert_ack_stops_at_mark(&mut owner, cutoff, |owner| {
                let _ = owner.take();
            });
        } else {
            read_reply(&mut owner, id, &reply, 1, &[0, 0]);
            assert!(owner.active.as_ref().unwrap().outcome.is_none());
            let mut bytes = [0; PACKET_MAX];
            let action = owner
                .machine
                .next_send(&mut bytes, &mut |_| panic!("unexpected notice"))
                .unwrap();
            assert_eq!(action.kind, SendKind::Ack);
            assert!(!action.completion);
            assert_eq!(&bytes[32..46], &[0, 0, 0, 3, 0, 0, 0, 2, 0, 0, 0, 0, 8, 0]);
            assert_ack_stops_at_mark(&mut owner, cutoff, |owner| {
                owner.send(action, &bytes[..action.len], &[]);
            });
        }
    }
}

#[test]
fn pace_ack_drops_on_would_block_and_retries_once_on_os_error() {
    check_pace_ack_drops_on_would_block_and_retries_once_on_os_error(false);
}

#[test]
fn idle_ack_drain_bounds_socket_attempts_and_octets() {
    for reads in [64, 65, 63] {
        for os_error in [false, true] {
            let site = Site::new();
            let mut owner = checked_owner(&site, true);
            let id = open_idle_ack_call(&site, &mut owner);
            let request = owner.io.attempted.pop().unwrap();
            read_reply(&mut owner, id, &request, 1, &[0]);
            let due = owner.machine.due().1.unwrap();
            owner.drain_sends(&[]);
            assert!(
                owner.io.attempted.is_empty(),
                "delay ACK must still be pending"
            );

            // Stage the timer ACK and a full first-read batch in one drain.
            let now = site.clock.sample().unwrap();
            site.advance(due.checked_duration_since(now.awake).unwrap());
            owner.tick(site.clock.sample().unwrap());
            read_reply(&mut owner, id, &request, 2, &vec![2; reads]);
            if os_error {
                owner.io.outcomes.extend((0..200).map(|_| Attempt {
                    result: Io::Error(ErrorKind::Other),
                    after: Change::None,
                    after_sample: Change::None,
                }));
            }
            owner.drain_sends(&[]);
            let attempts = &owner.io.attempted;
            let expected = if reads == 63 { 64 } else { 65 };
            let repeats = if os_error { 2 } else { 1 };
            assert_eq!(
                (attempts.len(), attempts.iter().map(Vec::len).sum::<usize>()),
                (expected * repeats, expected * repeats * 65),
                "idle ACK drain, {reads} reads, OS errors {os_error}"
            );
            let peer = Peer(FILE.into());
            for (index, copies) in attempts.chunks_exact(repeats).enumerate() {
                assert!(copies.iter().all(|copy| copy == &copies[0]));
                let frame = Frame::decode(&copies[0], peer).unwrap();
                let Body::Ack(ack) = frame.decode_body(NullClass).unwrap() else {
                    panic!("expected an ACK at the socket");
                };
                assert_eq!(ack.reason, if index == 0 { 8 } else { 1 });
                assert_eq!(ack.first_packet, u32::try_from(index).unwrap() + 2);
            }
            assert!(owner.active.as_ref().unwrap().outcome.is_none());
        }
    }
}

fn open_idle_ack_call(site: &Site, owner: &mut Owner<'_, Script<'_>>) -> ConnId {
    let id = owner
        .open(Server::File, Peer(FILE.into()), ServiceId(1), &NullClass)
        .unwrap();
    let mut call = site.read(id, Server::File, Duration::from_secs(20));
    call.reply_cap = 128;
    owner.begin(call).unwrap();
    owner.turn();
    assert_eq!(owner.io.attempted.len(), 1);
    id
}

fn check_pace_ack_drops_on_would_block_and_retries_once_on_os_error(idle: bool) {
    for (result, attempts, repeat_late) in [
        (Io::WouldBlock, 1, false),
        (Io::Error(ErrorKind::Other), 2, false),
        (Io::Error(ErrorKind::Other), 1, true),
    ] {
        let site = Site::new();
        let mut owner = checked_owner(&site, idle);
        let id = begin(&mut owner, Server::File, FILE);
        owner.turn();
        let request = owner.io.attempted[0].clone();
        read_reply(&mut owner, id, &request, 1, &[0, 0]);

        owner.io.outcomes.push_back(Attempt {
            result,
            after: Change::None,
            after_sample: Change::None,
        });
        if repeat_late {
            owner.io.change_at_attempt = Some(2);
            owner.io.before_socket = Change::Advance(MARK.as_nanos());
            stopped(
                || {
                    owner.turn();
                },
                SendCutoff::Mark,
            );
            assert_eq!(owner.io.refused, 1);
        } else {
            owner.turn();
            owner.turn();
        }

        let acks = &owner.io.attempted[1..];
        assert_eq!(acks.len(), attempts, "{result:?}");
        let peer = owner.links.get(&id).copied().unwrap().wire.peer;
        let check_ack = |bytes: &[u8], first, previous| {
            let frame = Frame::decode(bytes, peer).unwrap();
            let Body::Ack(ack) = frame.decode_body(NullClass).unwrap() else {
                panic!("expected a reason-8 ACK");
            };
            assert_eq!(
                (ack.reason, ack.first_packet, ack.previous_packet),
                (8, first, previous)
            );
            assert_eq!(ack.serial, 0);
            assert_eq!(ack.entries, []);
        };
        check_ack(&acks[0], 3, 2);
        for repeated in &acks[1..] {
            assert_eq!(repeated, &acks[0]);
        }

        if result == Io::WouldBlock {
            site.advance(Duration::from_millis(80));
            read_reply(&mut owner, id, &request, 2, &[0]);
            owner.turn();
            assert_eq!(owner.io.attempted.len(), 2, "repeated DATA 2");

            site.advance(Duration::from_millis(10));
            read_reply(&mut owner, id, &request, 3, &[0]);
            owner.turn();
            assert_eq!(
                owner.io.attempted.len(),
                2,
                "DATA 3 must wait for the timer"
            );
            site.advance(Duration::from_millis(99));
            owner.turn();
            assert_eq!(owner.io.attempted.len(), 2, "before the delay deadline");
            site.advance(Duration::from_millis(1));
            owner.turn();
            assert_eq!(owner.io.attempted.len(), 3, "at the delay deadline");
            check_ack(&owner.io.attempted[2], 4, 3);
        }
    }
}

#[test]
fn lab_pace_ack_checks_the_owner_and_socket_clock() {
    check_lab_ack_checks_the_owner_and_socket_clock(false, false);
}

#[test]
fn lab_refused_final_ack_ends_a_crossed_read_without_retrying() {
    check_lab_refused_final_ack_ends_a_crossed_read_without_retrying(false);
}

fn check_lab_refused_final_ack_ends_a_crossed_read_without_retrying(idle: bool) {
    let site = Site::new();
    let mut owner = checked_owner(&site, idle);
    let id = begin(&mut owner, Server::File, FILE);
    owner.turn();
    let mut reply = owner.io.attempted[0].clone();
    reply[21] = 4;
    let wire = owner.links.get(&id).copied().unwrap().wire;
    owner.io.input.push_back(queued_call(owner.local));
    owner.turn();
    let ticket = owner.active.as_ref().unwrap().ticket.as_ref().unwrap();
    assert_eq!(owner.fence_ticket(ticket), Err(crate::PublishError::Stale));
    let now = owner.clock.sample().unwrap();
    owner.step(
        Input::Read {
            local: wire.local,
            peer: wire.peer,
            bytes: &reply,
        },
        Some(now),
    );
    owner.io.refuse_at = Some(1);
    assert_eq!(
        owner.take().unwrap().unwrap_err(),
        rpc(NotSentCause::Admission, true)
    );
    assert_eq!(owner.io.attempted.len(), 1);
    assert_eq!(owner.io.refused, 1);
    assert_eq!(owner.hints, 0);
    assert!(owner.active.is_none());
    assert!(owner.take().is_none());
}

#[test]
fn lab_socket_refusal_of_an_answer_drops_the_preparation() {
    let site = Site::new();
    let mut owner = owner(&site, MARK);
    begin(&mut owner, Server::File, FILE);
    owner.turn();
    let now = owner.clock.sample().unwrap();
    let sponsor = owner.sponsor(now).unwrap();
    queue_candidate(&mut owner, now, sponsor);
    owner
        .active
        .as_mut()
        .unwrap()
        .record_refusal(rpc(NotSentCause::Admission, true), false);
    owner.io.before_socket = Change::Advance(MARK.as_nanos());
    stopped(|| owner.answer(), SendCutoff::Mark);
    assert_eq!(owner.io.attempted.len(), 1);
    assert_eq!(owner.io.refused, 1);
    assert_eq!(owner.acceptor_reply_refused(), 1);
    assert_eq!(owner.acceptor.tick(Some(now)), Ok(()));
    assert_eq!(
        owner.active.as_ref().unwrap().refusal().cloned(),
        Some(rpc(NotSentCause::Deadline, true))
    );
}

#[test]
fn lab_attempted_answer_is_accounted_before_cutoff() {
    for idle in [true, false] {
        for result in [Io::Accepted(()), Io::Error(ErrorKind::Interrupted)] {
            let site = Site::new();
            let clock = OnSample::at(&site, usize::MAX);
            let mut owner = owner(&site, MARK);
            owner.acceptor = Callbacks::Sponsored(Acceptor::new(ServiceId(1), PLAN).unwrap(), PLAN);
            if idle {
                owner = owner
                    .with_idle_service(std::sync::Arc::new(Flag::default()))
                    .unwrap();
            }
            begin(&mut owner, Server::File, FILE);
            owner.turn();
            let now = owner.clock.sample().unwrap();
            if idle {
                owner.io.input.push_back(queued_call(owner.local));
                assert_eq!(owner.receive(None), Ok(Io::Accepted(())));
            } else {
                let sponsor = owner.sponsor(now).unwrap();
                queue_candidate(&mut owner, now, sponsor);
            }
            assert!(owner.acceptor.ready().is_some());
            // The latter two samples belong to the checked socket.
            let allowed = if idle { 3 } else { 5 };
            owner.clock = &clock;
            owner.io.outcomes.push_back(Attempt {
                result,
                after: Change::Advance(END.as_nanos()),
                after_sample: Change::Fail,
            });
            stopped(|| owner.answer(), SendCutoff::End);
            assert_eq!(clock.samples.load(Ordering::Relaxed), allowed);
            assert_eq!(owner.hints, u64::from(result != Io::Accepted(())));
            assert_eq!(owner.acceptor.tick(Some(now)), Ok(()));
            assert_eq!(owner.acceptor.ready(), None);
            assert_eq!(owner.io.attempted.len(), 2);
            assert_eq!(
                owner.active.as_ref().unwrap().refusal().cloned(),
                Some(rpc(NotSentCause::Deadline, true))
            );
        }
    }
}

fn queued_call(local: Local) -> (Received, Vec<u8>) {
    let mut bytes = [0; 32];
    let len = encode_request(
        SendHeader {
            epoch: 7,
            connection: 8,
            call: 1,
            serial: 1,
            service: ServiceId(1),
        },
        b"read",
        &mut bytes,
    )
    .unwrap();
    (
        Received {
            len,
            cut: false,
            local,
            peer: Peer(FILE.into()),
        },
        bytes.to_vec(),
    )
}

#[test]
fn lab_idle_queue_is_counted_and_drained_before_a_call_can_sponsor_it() {
    let site = Site::new();
    let mut owner = owner(&site, MARK);
    owner.acceptor = Callbacks::Sponsored(Acceptor::new(ServiceId(1), PLAN).unwrap(), PLAN);
    let id = owner
        .open(Server::File, Peer(FILE.into()), ServiceId(1), &NullClass)
        .unwrap();
    let read = || site.read(id, Server::File, Duration::from_secs(20));
    owner
        .io
        .input
        .extend((0..1025).map(|_| queued_call(owner.local)));
    assert_eq!(
        owner.begin(read()),
        Err(RpcError::NotSent(NotSentCause::Admission))
    );
    assert_eq!(owner.suspect_count(), 1024);
    assert!(owner.active.is_none());
    assert_eq!(owner.io.attempted, [] as [Vec<u8>; 0]);
    assert_eq!(owner.io.input.len(), 1);
    owner.begin(read()).unwrap();
    owner.turn();
    assert!(owner.acceptor.ready().is_none());
    assert_eq!(owner.io.attempted.len(), 1);
    assert_eq!(owner.suspect_count(), 1025);
    assert!(owner.io.input.is_empty());

    owner.io.input.push_back(queued_call(owner.local));
    owner.turn();
    assert!(owner.acceptor.ready().is_some());
    owner.turn();
    assert_eq!(&owner.io.attempted[1][28..], b"done");
}

#[test]
fn lab_idle_data_cannot_answer_the_next_call_on_either_server() {
    for (kind, endpoint, other) in [
        (Server::Location, LOCATION, FILE),
        (Server::File, FILE, LOCATION),
    ] {
        let site = Site::new();
        let mut owner = owner(&site, MARK);
        let id = begin(&mut owner, kind, endpoint);
        owner.turn();
        let mut reply = owner.io.attempted[0].clone();
        reply[21] = 4;
        let read = Received {
            len: reply.len(),
            local: owner.local,
            peer: Peer(endpoint.into()),
            cut: false,
        };
        owner.io.input.push_back((read, reply.clone()));
        owner.turn();
        assert_eq!(&*owner.take().unwrap().unwrap().reply.bytes, b"read");

        let header = Header::decode(reply.first_chunk().unwrap()).unwrap();
        let next = header.call + 1;
        reply[8..12].copy_from_slice(&next.to_be_bytes());
        owner.io.input.push_back((read, reply.clone()));
        owner
            .begin(site.read(id, kind, Duration::from_secs(20)))
            .unwrap();
        owner.turn();
        assert!(owner.take().is_none(), "idle data answered the new call");

        let mut wrong_source = read;
        for source in [other, SocketAddrV4::new(*endpoint.ip(), 7012)] {
            wrong_source.peer = Peer(source.into());
            owner.io.input.push_back((wrong_source, reply.clone()));
        }
        owner.turn();
        assert!(owner.take().is_none(), "another endpoint answered the call");

        reply[28..].copy_from_slice(b"good");
        owner.io.input.push_back((read, reply));
        owner.turn();
        assert_eq!(&*owner.take().unwrap().unwrap().reply.bytes, b"good");
    }
}

#[test]
fn lab_fetch_refuses_a_full_idle_queue_before_starting_a_call() {
    let site = Site::new();
    let mut owner = owner(&site, MARK);
    let id = owner
        .open(Server::File, Peer(FILE.into()), ServiceId(1), &NullClass)
        .unwrap();
    owner
        .io
        .input
        .extend((0..1025).map(|_| queued_call(owner.local)));
    assert_eq!(
        owner
            .fetch(site.read(id, Server::File, Duration::from_millis(10)))
            .unwrap_err(),
        crate::CallError::Stale,
    );
    assert_eq!(owner.suspect_count(), 1024);
    assert_eq!(owner.io.input.len(), 1);
    assert_eq!(owner.io.attempted, [] as [Vec<u8>; 0]);
    assert!(owner.active.is_none());
}

#[test]
fn lab_begin_and_fetch_finish_overdue_closing_before_reading_idle_input() {
    for fetch in [false, true] {
        let site = Site::new();
        let mut owner = owner(&site, MARK);
        let id = owner
            .open(Server::File, Peer(FILE.into()), ServiceId(1), &NullClass)
            .unwrap();
        let policy = owner.policy;
        owner.close(Close::Policy(None));
        owner.close(Close::Policy(policy));
        owner.pending_read = Some(owner.sequence);
        owner.io.input.push_back(queued_call(owner.local));
        site.advance(Duration::from_millis(51));
        let call = site.read(id, Server::File, Duration::from_secs(1));
        let result = if fetch {
            owner.fetch(call).map(|_| ())
        } else {
            owner.begin(call).map_err(crate::CallError::Rpc)
        };
        assert_eq!(result, Err(rpc(NotSentCause::Closed, false)));
        assert!(matches!(owner.admission, crate::owner::Admission::Closed));
        assert!(owner.veto);
        assert!(owner.pending_read.is_none());
        assert_eq!(owner.io.input.len(), 1);
    }
}

#[test]
fn lab_mount_deadline_and_outgoing_poll_use_the_earlier_bound() {
    let site = Site::new();
    let mark = BootInstant::from_nanos(500_000);
    let mut owner = owner(&site, mark);
    let flag = std::sync::Arc::new(ironafs_test_support::Flag::default());
    for (duration, expected) in [
        (Duration::from_micros(10), 10_000),
        (Duration::from_secs(20), mark.as_nanos()),
    ] {
        let (_, deadline) = owner
            .mount_ingress(ironafs_vfs::RequestId(1), flag.clone(), duration)
            .unwrap();
        assert_eq!(
            deadline.unwrap().boot_at().unwrap().instant(),
            BootInstant::from_nanos(expected)
        );
    }
    let id = owner
        .open(Server::File, Peer(FILE.into()), ServiceId(1), &NullClass)
        .unwrap();
    stopped(
        || {
            let _ = owner.fetch(site.read(id, Server::File, Duration::from_secs(20)));
        },
        SendCutoff::Mark,
    );
    assert_eq!(site.clock.boot().unwrap(), mark);
    assert_eq!(owner.io.attempted.len(), 1);
}

#[test]
fn lab_poll_wait_ends_at_the_boot_mark_across_suspend() {
    let site = Site::new();
    let mark = BootInstant::from_nanos(500_000);
    let clock = OnSample {
        suspend_in_wait: Some(Duration::from_nanos(mark.as_nanos())),
        ..OnSample::at(&site, 0)
    };
    let mut owner = owner(&site, mark);
    owner.clock = &clock;
    let id = owner
        .open(Server::File, Peer(FILE.into()), ServiceId(1), &NullClass)
        .unwrap();
    let awake = clock.awake().unwrap();
    stopped(
        || {
            let _ = owner.fetch(site.read(id, Server::File, Duration::from_secs(20)));
        },
        SendCutoff::Mark,
    );
    assert_eq!(clock.boot().unwrap(), mark);
    assert_eq!(clock.awake().unwrap(), awake);
    assert_eq!(owner.io.attempted.len(), 1);
}

/// Changes a sample or suspends at a wait, independently of the transport.
struct OnSample<'a> {
    site: &'a Site,
    trips_at: usize,
    advance_at_trip: Option<Duration>,
    samples: std::sync::atomic::AtomicUsize,
    sample_override: Option<Result<Stamp, ClockError>>,
    suspend_in_wait: Option<Duration>,
    waited: AtomicBool,
}

impl<'a> OnSample<'a> {
    fn at(site: &'a Site, trips_at: usize) -> Self {
        Self {
            site,
            trips_at,
            advance_at_trip: None,
            samples: 0.into(),
            sample_override: None,
            suspend_in_wait: None,
            waited: false.into(),
        }
    }
}

impl Clock for OnSample<'_> {
    fn boot(&self) -> Result<BootInstant, ClockError> {
        self.site.clock.boot()
    }

    fn awake(&self) -> Result<AwakeInstant, ClockError> {
        self.site.clock.awake()
    }

    fn wall(&self) -> Result<WallTime, ClockError> {
        self.site.clock.wall()
    }

    fn sample(&self) -> Result<Stamp, ClockError> {
        if self.samples.fetch_add(1, Ordering::Relaxed) + 1 == self.trips_at {
            if let Some(sample) = self.sample_override {
                return sample;
            }
            self.site.advance(
                self.advance_at_trip
                    .unwrap_or(Duration::from_nanos(MARK.as_nanos())),
            );
        }
        self.site.clock.sample()
    }

    fn wait(&self, signal: &dyn Watch, deadline: &Deadline, cancel: &dyn Watch) -> Waited {
        self.waited.store(true, Ordering::Relaxed);
        if let Some(duration) = self.suspend_in_wait {
            self.site.clock.suspend(duration).unwrap();
        }
        self.site.clock.wait(signal, deadline, cancel)
    }
}

#[test]
fn lab_deadline_construction_checks_its_own_sample_before_returning_or_waiting() {
    let flag = std::sync::Arc::new(ironafs_test_support::Flag::default());
    for poll in [false, true] {
        let site = Site::new();
        site.advance(Duration::from_nanos(1));
        let now = site.clock.sample().unwrap();
        let mut doubtful = now;
        doubtful.doubt.boot += 1;
        for (sample, reason) in [
            (Ok(Stamp { boot: MARK, ..now }), SendCutoff::Mark),
            (Ok(Stamp { boot: END, ..now }), SendCutoff::End),
            (
                Ok(Stamp {
                    boot: BootInstant::from_nanos(0),
                    ..now
                }),
                SendCutoff::Clock,
            ),
            (Ok(doubtful), SendCutoff::Clock),
            (Err(ClockError::new(ClockKind::Boot)), SendCutoff::Clock),
        ] {
            let owner = owner(&site, MARK);
            let clock = OnSample {
                sample_override: Some(sample),
                ..OnSample::at(&site, 2)
            };
            let mut sampled_owner = owner;
            sampled_owner.clock = &clock;
            stopped(
                || {
                    if poll {
                        let _ = sampled_owner.poll(flag.as_ref());
                    } else {
                        let _ = sampled_owner.mount_ingress(
                            ironafs_vfs::RequestId(1),
                            flag.clone(),
                            Duration::from_secs(20),
                        );
                    }
                },
                reason,
            );
            assert!(!clock.waited.load(Ordering::Relaxed));
        }
    }
}

#[test]
fn lab_poll_reaches_the_boot_bound_during_suspend_without_advancing_awake_time() {
    for (at, reason) in [(MARK, SendCutoff::Mark), (END, SendCutoff::End)] {
        let site = Site::new();
        let clock = OnSample {
            suspend_in_wait: Some(Duration::from_nanos(at.as_nanos())),
            ..OnSample::at(&site, 0)
        };
        let mut owner = owner(&site, MARK);
        owner.clock = &clock;
        stopped(
            || {
                let _ = owner.poll(&ironafs_test_support::Flag::default());
            },
            reason,
        );
        assert!(clock.waited.load(Ordering::Relaxed));
        assert_eq!(site.clock.awake().unwrap(), AwakeInstant::from_nanos(0));
    }
}

#[test]
fn lab_owner_clock_checks_first_data_and_both_sides_of_answer_preparation() {
    let site = Site::new();
    let clock = OnSample::at(&site, 3);
    let mut owner = owner(&site, MARK);
    begin(&mut owner, Server::File, FILE);
    owner.clock = &clock;
    stopped(
        || {
            owner.turn();
        },
        SendCutoff::Mark,
    );
    assert_eq!(owner.io.attempted, [] as [Vec<u8>; 0]);
    assert_eq!(owner.io.refused, 0);

    for (sample, socket_refusals) in [(2, 0), (3, 0), (4, 1), (5, 0)] {
        let site = Site::new();
        let clock = OnSample::at(&site, sample);
        let mut owner = self::owner(&site, MARK);
        begin(&mut owner, Server::File, FILE);
        owner.turn();
        let now = owner.clock.sample().unwrap();
        let sponsor = owner.sponsor(now).unwrap();
        queue_candidate(&mut owner, now, sponsor);
        owner.clock = &clock;
        stopped(|| owner.answer(), SendCutoff::Mark);
        assert_eq!(owner.io.refused, socket_refusals, "answer sample {sample}");
        assert_eq!(
            owner.io.attempted.len(),
            if sample == 5 { 2 } else { 1 },
            "answer sample {sample}"
        );
    }
}

#[test]
fn lab_destination_refusal_is_terminal_without_counting_a_socket_error() {
    for prior in [false, true] {
        let site = Site::new();
        let mut owner = owner(&site, MARK);
        begin(&mut owner, Server::File, FILE);
        if prior {
            owner.turn();
            let now = owner.clock.sample().unwrap();
            let sponsor = owner.sponsor(now).unwrap();
            queue_candidate(&mut owner, now, sponsor);
        }
        owner.io.refuse_at = Some(usize::from(prior));
        owner.turn();
        assert_eq!(owner.io.refused, 1);
        assert_eq!(owner.io.attempted.len(), usize::from(prior));
        assert_eq!(owner.hints, 0);
        assert_eq!(
            owner.take().unwrap().unwrap_err(),
            rpc(NotSentCause::Admission, prior)
        );
    }
}

#[test]
fn lab_refusal_after_an_indeterminate_send_preserves_possible_handoff() {
    for idle in [false, true] {
        let account = Account::new(ironafs_budget::PROCESS_BYTES);
        let site = Site::new();
        let mut owner = owner(&site, MARK);
        if idle {
            owner = owner
                .with_idle_service(std::sync::Arc::new(Flag::default()))
                .unwrap();
        }
        let mut owner = owner.with_safety(&account).unwrap();
        begin(&mut owner, Server::File, FILE);
        owner.io.refuse_at = Some(1);
        owner.io.outcomes.push_back(Attempt {
            result: Io::Error(ErrorKind::Interrupted),
            after: Change::None,
            after_sample: Change::None,
        });
        let ordinary = account
            .reserve(account.ceiling() - account.reserved())
            .unwrap();
        owner.turn();
        let result = owner.take().unwrap();
        assert_eq!(owner.io.attempted.len(), 1);
        assert_eq!(owner.io.refused, 1);
        assert_eq!(owner.hints, 1);
        assert_eq!(result.unwrap_err(), rpc(NotSentCause::Admission, true));
        assert_eq!(account.reserved(), account.ceiling());
        drop(owner);
        assert_eq!(account.reserved(), ordinary.bytes());
        drop(ordinary);
        assert_eq!(account.reserved(), 0);
    }
}

#[test]
fn lab_idle_input_is_accounted_even_if_its_sample_trips_cutoff() {
    let site = Site::new();
    let clock = OnSample::at(&site, 2);
    let mut owner = owner(&site, MARK);
    let id = owner
        .open(Server::File, Peer(FILE.into()), ServiceId(1), &NullClass)
        .unwrap();
    owner.io.input.push_back(queued_call(owner.local));
    owner.clock = &clock;
    stopped(
        || {
            let _ = owner.begin(site.read(id, Server::File, Duration::from_secs(20)));
        },
        SendCutoff::Mark,
    );
    assert_eq!(owner.suspect_count(), 1);
    assert!(owner.active.is_none());
}

#[test]
fn lab_boot_regression_and_doubt_each_require_cutoff() {
    let site = Site::new();
    site.advance(Duration::from_nanos(1));
    let owner = owner(&site, MARK);
    let now = site.clock.sample().unwrap();
    let mut limit = owner.send_limit.unwrap();
    let earlier = Stamp {
        boot: BootInstant::from_nanos(0),
        ..now
    };
    let mut doubtful = now;
    doubtful.doubt.boot += 1;
    for sample in [earlier, doubtful] {
        assert_eq!(limit.check_time(Ok(sample)), Err(SendCutoff::Clock));
    }
}

#[test]
fn clock_gap_at_checked_socket_counts_before_post_and_stops_on_exhaustion() {
    for exhausted in [true, false] {
        let site = Site::new();
        let mut owner = owner(&site, MARK)
            .with_idle_service(std::sync::Arc::new(Flag::default()))
            .unwrap();
        begin(&mut owner, Server::File, FILE);
        if exhausted {
            owner.count = u64::MAX;
        }
        owner.io.before_socket = Change::Advance(1_000_000_000);
        owner.io.outcomes.push_back(Attempt {
            result: Io::Accepted(()),
            after: Change::Advance(1_000_000_000),
            after_sample: Change::Advance(1_000_000_000),
        });
        owner.turn();
        if exhausted {
            assert_eq!(owner.stopped(), Some(crate::OwnerStop::CountExhausted));
            assert_eq!(owner.io.attempted.len(), 0);
        } else {
            assert_eq!(owner.io.attempted.len(), 1);
            assert_eq!(owner.suspect_count(), 3);
        }
    }
}

#[test]
fn f97a_stop_at_checked_socket_prevents_the_attempt() {
    let site = Site::new();
    let watch = std::sync::Arc::new(Flag::default());
    let mut owner = owner(&site, MARK).with_idle_service(watch.clone()).unwrap();
    begin(&mut owner, Server::File, FILE);
    owner.io.before_socket = Change::Signal(watch);
    owner.turn();
    assert_eq!(owner.stopped(), Some(crate::OwnerStop::Signal));
    assert_eq!(owner.count, 1);
    assert_eq!(owner.io.attempted, [] as [Vec<u8>; 0]);
}

#[test]
fn f96a_process_cutoff_precedes_signal_and_count_exhaustion() {
    let site = Site::new();
    let watch = std::sync::Arc::new(Flag::default());
    let mut owner = owner(&site, MARK).with_idle_service(watch.clone()).unwrap();
    begin(&mut owner, Server::File, FILE);
    owner.count = u64::MAX;
    watch.fire();
    site.advance(Duration::from_nanos(MARK.as_nanos()));
    stopped(
        || {
            owner.turn();
        },
        SendCutoff::Mark,
    );
    assert!(!owner.veto);
    assert_eq!(owner.io.attempted, [] as [Vec<u8>; 0]);
}

#[test]
fn refused_repeat_preserves_possible_data_handoff_and_ticket() {
    let site = Site::new();
    let mut owner = owner(&site, MARK)
        .with_idle_service(std::sync::Arc::new(Flag::default()))
        .unwrap();
    let fs = owner
        .open(Server::File, Peer(FILE.into()), ServiceId(1), &NullClass)
        .unwrap();
    owner
        .begin(site.read(fs, Server::File, Duration::from_millis(950)))
        .unwrap();
    owner.count = u64::MAX;
    owner.io.outcomes.push_back(Attempt {
        result: Io::Error(ErrorKind::Interrupted),
        after: Change::None,
        after_sample: Change::Advance(1_000_000_000),
    });
    owner.turn();
    assert_eq!(owner.stopped(), Some(crate::OwnerStop::CountExhausted));
    assert_eq!(owner.io.attempted.len(), 1);
    let call = owner.active.as_ref().unwrap();
    assert!(call.ticket.is_some());
    assert_eq!(owner.outgoing_counts().late, 1);
    assert_eq!(
        owner.take().unwrap().unwrap_err(),
        CallError::Rpc(RpcError::NoReply(NoReplyCause::Deadline))
    );
}

#[test]
fn idle_answer_refuses_at_the_checked_sockets_newer_sample() {
    check_idle_answer_boundary(900, 1000, false);
}

#[test]
fn idle_answer_expires_at_the_checked_sockets_newer_sample() {
    check_idle_answer_boundary(59_900, 60_000, false);
}

#[test]
fn idle_answer_uses_one_owner_guard_sample_before_socket_checks() {
    check_idle_answer_boundary(900, 999, true);
}

fn check_idle_answer_boundary(guard: u64, socket: u64, sends: bool) {
    let site = Site::new();
    let mut owner = owner(&site, MARK);
    owner.send_limit = Some(
        SendLimit::new(
            LOCATION,
            FILE,
            BootInstant::from_nanos(90_000_000_000),
            BootInstant::from_nanos(120_000_000_000),
            site.clock.sample().unwrap(),
            &Stop,
        )
        .unwrap(),
    );
    owner.acceptor = Callbacks::Sponsored(Acceptor::new(ServiceId(1), PLAN).unwrap(), PLAN);
    let mut owner = owner
        .with_idle_service(std::sync::Arc::new(Flag::default()))
        .unwrap();
    begin(&mut owner, Server::File, FILE);
    owner.turn();
    let (mut received, _) = queued_call(owner.local);
    let reply = crate::owner::tests::reply_to(&owner.io.attempted[0], b"done");
    received.len = reply.len();
    owner.io.input.push_back((received, reply));
    assert_eq!(owner.receive(None), Ok(Io::Accepted(())));
    assert!(owner.take().unwrap().is_ok());
    let previous_attempts = owner.io.attempted.len();
    owner.io.input.push_back(queued_call(owner.local));
    assert_eq!(owner.receive(None), Ok(Io::Accepted(())));
    assert!(owner.acceptor.ready().is_some());

    if guard > 1000 {
        site.advance(Duration::from_millis(guard - 100));
        assert_eq!(owner.receive(None), Ok(Io::WouldBlock));
        site.advance(Duration::from_millis(100));
    } else {
        site.advance(Duration::from_millis(guard));
    }
    let clock = OnSample {
        advance_at_trip: Some(Duration::from_millis(socket - guard)),
        ..OnSample::at(&site, 2)
    };
    let mut sampled_owner = owner;
    sampled_owner.clock = &clock;
    sampled_owner.answer();
    assert_eq!(
        sampled_owner.io.attempted.len(),
        previous_attempts + usize::from(sends),
        "{guard} to {socket}"
    );
    assert_eq!(
        clock.samples.load(Ordering::Relaxed),
        if sends { 4 } else { 2 }
    );
    assert!(sampled_owner.acceptor.ready().is_none());
}

#[test]
fn idle_setup_checks_the_limit_in_either_builder_order() {
    for limit_first in [true, false] {
        for failing in [true, false] {
            let site = Site::new();
            let watch = std::sync::Arc::new(Flag::default());
            let limit = SendLimit::new(
                LOCATION,
                FILE,
                MARK,
                END,
                site.clock.sample().unwrap(),
                &Stop,
            )
            .unwrap();
            let fail_clock = || {
                if failing {
                    site.clock.set_failing(ClockKind::Boot, true);
                } else {
                    site.advance(Duration::from_nanos(MARK.as_nanos()));
                }
            };
            let reason = if failing {
                SendCutoff::Clock
            } else {
                SendCutoff::Mark
            };
            if limit_first {
                let owner = site.owner().with_send_limit(limit);
                fail_clock();
                stopped(
                    || {
                        let _ = owner.with_idle_service(watch);
                    },
                    reason,
                );
            } else {
                let owner = site.owner().with_idle_service(watch).unwrap();
                fail_clock();
                stopped(
                    || {
                        let _ = owner.with_send_limit(limit);
                    },
                    reason,
                );
            }
        }
    }
}

#[test]
fn safety_funding_distinguishes_setup_from_use_in_both_builder_orders() {
    for limit_first in [true, false] {
        for used in [true, false] {
            let site = Site::new();
            let account = Account::new(ironafs_budget::PROCESS_BYTES);
            let watch = std::sync::Arc::new(Flag::default());
            let limit = SendLimit::new(
                LOCATION,
                FILE,
                MARK,
                END,
                site.clock.sample().unwrap(),
                &Stop,
            )
            .unwrap();
            let owner = site.owner();
            let owner = if limit_first {
                let mut owner = owner
                    .with_send_limit(limit)
                    .with_idle_service(watch)
                    .unwrap();
                if used {
                    owner.sample().unwrap();
                }
                owner
            } else {
                let mut owner = owner.with_idle_service(watch).unwrap();
                if used {
                    owner.sample().unwrap();
                }
                owner.with_send_limit(limit)
            };
            assert_eq!(
                owner.with_safety(&account).is_ok(),
                !used,
                "{limit_first}, {used}"
            );
            assert_eq!(account.reserved(), 0);
        }
    }
}

#[test]
fn idle_reply_quotas_start_at_the_socket_attempt() {
    use ironafs_rx::packet::HEADER_SIZE;

    for identity in [true, false] {
        let procedure = Procedure {
            identity,
            reply: if identity { &[0; 440] } else { &[] },
            ..PLAN[0]
        };
        let procedures = [procedure];
        let site = Site::new();
        let mut owner = owner(&site, MARK);
        owner.acceptor = Callbacks::Sponsored(
            Acceptor::new(ServiceId(1), &procedures).unwrap(),
            &procedures,
        );
        let mut owner = owner
            .with_idle_service(std::sync::Arc::new(Flag::default()))
            .unwrap();
        let fs = begin(&mut owner, Server::File, FILE);
        owner.turn();
        let (mut received, _) = queued_call(owner.local);
        let reply = crate::owner::tests::reply_to(&owner.io.attempted[0], b"done");
        received.len = reply.len();
        owner.io.input.push_back((received, reply));
        assert_eq!(owner.receive(None), Ok(Io::Accepted(())));
        assert!(owner.take().unwrap().is_ok());
        assert!(owner.machine.is_open(fs));

        let (received, bytes) = queued_call(owner.local);
        let question = |owner: &mut Owner<'_, Script<'_>>, number: u32| {
            let mut bytes = bytes.clone();
            bytes[8..12].copy_from_slice(&number.to_be_bytes());
            owner.io.input.push_back((received, bytes));
            assert_eq!(owner.receive(None), Ok(Io::Accepted(())));
            owner.answer();
        };
        // The first reply is prepared at zero and tried at 900 ms.
        // A socket error spends quota even though nothing was accepted.
        owner.io.before_socket = Change::Advance(900_000_000);
        owner.io.outcomes.push_back(Attempt {
            result: Io::Error(ErrorKind::Interrupted),
            after: Change::None,
            after_sample: Change::None,
        });
        let before = owner.io.attempted.len();
        question(&mut owner, 1);
        assert_eq!(owner.io.attempted.len(), before + 1);
        assert_eq!(
            owner.io.attempted.last().unwrap().len(),
            HEADER_SIZE + procedure.reply.len()
        );
        assert_eq!(owner.receive(None), Ok(Io::WouldBlock));
        let limit = if identity { 1 } else { 4 };
        for number in 2..=limit {
            owner.io.outcomes.push_back(Attempt {
                result: Io::Error(ErrorKind::Interrupted),
                after: Change::None,
                after_sample: Change::None,
            });
            question(&mut owner, number);
        }
        site.advance(Duration::from_millis(999));
        assert_eq!(owner.receive(None), Ok(Io::WouldBlock));
        question(&mut owner, limit + 1);
        assert_eq!(owner.io.attempted.len(), before + limit as usize);
        site.advance(Duration::from_millis(1));
        question(&mut owner, limit + 1);
        assert_eq!(owner.io.attempted.len(), before + limit as usize + 1);
    }
}

#[test]
fn destination_refusal_after_late_attempt_keeps_the_ticket_and_cause() {
    use crate::owner::kinds::{KindFailure, link_failure};

    for (nanos, cause, kind_failure, late) in [
        (949_999_999, NotSentCause::Admission, KindFailure::Skip, 0),
        (950_000_000, NotSentCause::Deadline, KindFailure::Silence, 1),
    ] {
        for optional_kind in [true, false] {
            let site = Site::new();
            let mut owner = owner(&site, MARK)
                .with_idle_service(std::sync::Arc::new(Flag::default()))
                .unwrap();
            let fs = owner
                .open(Server::File, Peer(FILE.into()), ServiceId(1), &NullClass)
                .unwrap();
            owner
                .begin_call(
                    site.read(fs, Server::File, Duration::from_millis(950)),
                    None,
                    optional_kind.then_some(crate::owner::kinds::KindHandOff {
                        half: Duration::from_millis(100),
                        fence: (owner.count, owner.period),
                    }),
                )
                .unwrap();
            owner.io.refuse_at = Some(1);
            owner.io.outcomes.push_back(Attempt {
                result: Io::Error(ErrorKind::Interrupted),
                after: Change::Advance(nanos),
                after_sample: Change::None,
            });
            owner.turn();
            assert_eq!(owner.io.attempted.len(), 1);
            assert_eq!(owner.io.refused, 1);
            assert_eq!(owner.hints, 1);
            let call = owner.active.as_ref().unwrap();
            assert!(call.ticket.is_some());
            assert_eq!(owner.outgoing_counts().late, late);
            let error = rpc(cause, true);
            if optional_kind {
                assert_eq!(owner.deferred_file_retirement, Some(fs));
                assert!(owner.machine.is_open(fs));
                assert_eq!(link_failure(&owner, fs), Some(kind_failure), "{nanos}");
                let Outcome::Failed(failure, sent) = call.outcome.as_ref().unwrap() else {
                    panic!("expected a failed kind call");
                };
                assert_eq!(call.failure(*failure, *sent), error);
            } else {
                assert_eq!(owner.take().unwrap().unwrap_err(), error);
            }
        }
    }
}

#[test]
fn refused_idle_answer_keeps_the_final_location_verdict() {
    for cause in [NotSentCause::Cancelled, NotSentCause::Deadline] {
        check_refused_idle_answer(cause, false);
    }
    check_refused_idle_answer(NotSentCause::Deadline, true);
}

fn check_refused_idle_answer(cause: NotSentCause, handed: bool) {
    let site = Site::new();
    let mut owner = owner(&site, MARK);
    let procedures = [Procedure {
        request: Request::Exact(&crate::IDENTITY_QUESTION),
        reply: &[0; 440],
        identity: true,
    }];
    owner.acceptor = Callbacks::Sponsored(
        Acceptor::new(ServiceId(1), &procedures).unwrap(),
        &procedures,
    );
    let mut owner = owner
        .with_idle_service(std::sync::Arc::new(Flag::default()))
        .unwrap();
    let fs = begin(&mut owner, Server::File, FILE);
    owner.turn();
    let (mut received, _) = queued_call(owner.local);
    let reply = crate::owner::tests::reply_to(&owner.io.attempted[0], b"done");
    received.len = reply.len();
    owner.io.input.push_back((received, reply));
    assert_eq!(owner.receive(None), Ok(Io::Accepted(())));
    assert!(owner.take().unwrap().is_ok());

    let location = owner
        .open(
            Server::Location,
            Peer(LOCATION.into()),
            ServiceId(1),
            &NullClass,
        )
        .unwrap();
    let (received, mut question) = queued_call(owner.local);
    question[28..].copy_from_slice(&crate::IDENTITY_QUESTION);
    owner.io.input.push_back((received, question));
    let cancel = std::sync::Arc::new(Flag::default());
    let duration = Duration::from_millis(950);
    let mut call = site.read(location, Server::Location, duration);
    call.cancel = cancel.clone();
    owner.begin(call).unwrap();
    assert!(owner.acceptor.ready().is_some());

    let attempted = owner.io.attempted.len();
    owner.io.refuse_at = Some(attempted + usize::from(handed));
    if handed {
        owner.io.outcomes.push_back(Attempt {
            result: Io::Error(ErrorKind::Interrupted),
            after: Change::Advance(950_000_000),
            after_sample: Change::None,
        });
    } else if cause == NotSentCause::Cancelled {
        cancel.fire();
    } else {
        site.advance(duration);
    }
    owner.turn();
    assert_eq!(owner.io.attempted.len(), attempted + usize::from(handed));
    assert_eq!(owner.io.refused, 1 + usize::from(handed));
    assert_eq!(owner.outgoing_counts().late, u64::from(handed));
    assert_eq!(owner.acceptor.ready(), None);
    assert!(owner.machine.is_open(fs));
    assert_eq!(owner.take().unwrap().unwrap_err(), rpc(cause, handed));
}

#[test]
fn blocked_request_latches_first_send_only_on_accepted_retry() {
    let site = Site::new();
    let mut owner = checked_owner(&site, false);
    let wire = begin(&mut owner, Server::Location, LOCATION);
    owner.io.outcomes.push_back(Attempt {
        result: Io::WouldBlock,
        after: Change::Advance(10_000_000),
        after_sample: Change::None,
    });
    owner.turn();
    assert!(owner.active.as_ref().unwrap().ticket.is_none());
    owner.network_changed();
    site.advance(Duration::from_secs(1));
    let pre = site.clock.sample().unwrap();
    owner.io.outcomes.push_back(Attempt {
        result: Io::Accepted(()),
        after: Change::Advance(20_000_000),
        after_sample: Change::None,
    });
    owner.turn();
    assert_eq!(owner.io.attempted.len(), 2);
    owner.network_changed();
    let request = owner.io.attempted.last().unwrap().clone();
    read_reply(&mut owner, wire, &request, 1, &[4]);
    let result = owner.take().unwrap().unwrap();
    let ticket = result.ticket.unwrap();
    let sent = ticket.location_call(1).unwrap();
    assert_eq!(result.reply.first_sent, Some(pre));
    assert_eq!(sent.first_sent, Some(pre));
    assert_eq!(sent.network, 1);
    assert_eq!(sent.ticket.link.peer, 0x7f00_0001_1b63);

    site.advance(Duration::from_millis(100));
    let next_pre = site.clock.sample().unwrap();
    owner
        .begin(site.read(wire, Server::Location, Duration::from_secs(1)))
        .unwrap();
    owner.turn();
    let next = owner.active.as_ref().unwrap().ticket.as_ref().unwrap();
    assert_eq!(next.location_call(1).unwrap().network, 2);
    assert_eq!(next.location_call(1).unwrap().first_sent, Some(next_pre));
    assert_eq!(
        next.location_call(1).unwrap().ticket.link.peer,
        sent.ticket.link.peer
    );
    assert_eq!(ticket.location_call(1), Some(sent));
}

#[test]
fn uncertain_and_accepted_same_hold_repeats_keep_the_original_send_guard() {
    let site = Site::new();
    for repeat in [
        Io::Accepted(()),
        Io::Error(ErrorKind::Other),
        Io::WouldBlock,
    ] {
        let mut owner = checked_owner(&site, false);
        let wire = begin(&mut owner, Server::Location, LOCATION);
        site.advance(Duration::from_millis(25));
        owner.network_changed();
        let pre = site.clock.sample().unwrap();
        owner.io.outcomes.extend([
            Attempt {
                result: Io::Error(ErrorKind::Other),
                after: Change::Advance(10_000_000),
                after_sample: Change::None,
            },
            Attempt {
                result: repeat,
                after: Change::Advance(20_000_000),
                after_sample: Change::None,
            },
        ]);
        owner.turn();
        assert_eq!(owner.io.attempted.len(), 2);
        assert_eq!(owner.io.attempted[0], owner.io.attempted[1]);
        let request = owner.io.attempted[0].clone();
        read_reply(&mut owner, wire, &request, 1, &[4]);
        let result = owner.take().unwrap().unwrap();
        let sent = result.ticket.unwrap().location_call(1);
        assert!(
            sent.is_some(),
            "first-send evidence missing after {repeat:?}"
        );
        let sent = sent.unwrap();
        assert_eq!(sent.first_sent, Some(pre));
        assert_eq!(result.reply.first_sent, sent.first_sent);
        assert_eq!(sent.network, 1);
        assert_eq!(sent.ticket.link.peer, 0x7f00_0001_1b63);
    }
}

fn begin_eligible(owner: &mut Owner<'_, Script<'_>>) -> ConnId {
    let conn = begin(owner, Server::File, FILE);
    crate::owner::tests::select_resend(owner, b"read", Duration::from_secs(10));
    conn
}

#[test]
fn resend_keeps_uncertain_first_send_ineligible_for_callbacks() {
    let site = Site::new();
    let mut owner = owner(&site, MARK);
    let conn = begin_eligible(&mut owner);
    for _ in 0..2 {
        owner.io.outcomes.push_back(Attempt {
            result: Io::Error(ErrorKind::Other),
            after: Change::None,
            after_sample: Change::None,
        });
    }
    owner.turn();
    let ticket = owner.active.as_ref().unwrap().ticket.clone().unwrap();
    assert!(owner.active.as_ref().unwrap().handed);
    assert_eq!(owner.sponsor(site.clock.sample().unwrap()), None);
    site.advance(Duration::from_secs(1));
    owner.turn();
    assert_eq!(owner.io.attempted.len(), 3);
    let copy = owner.io.attempted.last().unwrap().clone();
    assert_eq!(copy[21], 0x07);
    assert_eq!(owner.outgoing_counts().request_retransmits, 1);
    assert_eq!(owner.sponsor(site.clock.sample().unwrap()), None);
    assert!(
        owner
            .active
            .as_ref()
            .unwrap()
            .ticket
            .as_ref()
            .unwrap()
            .same_send(&ticket)
    );
    read_reply(&mut owner, conn, &copy, 1, &[4]);
    assert_eq!(&*owner.take().unwrap().unwrap().reply.bytes, b"r");
}

#[test]
fn resend_block_and_error_each_spend_one_attempt_from_post_sample() {
    for (result, hints) in [
        (Io::WouldBlock, 0),
        (Io::Error(ErrorKind::Other), 1),
        (Io::Error(ErrorKind::Interrupted), 1),
    ] {
        let site = Site::new();
        let mut owner = owner(&site, MARK);
        begin_eligible(&mut owner);
        owner.turn();
        owner.io.outcomes.push_back(Attempt {
            result,
            after: Change::None,
            after_sample: Change::Advance(250_000_000),
        });
        site.advance(Duration::from_secs(1));
        owner.step_machine(Input::Tick, Some(site.clock.sample().unwrap()));
        owner.drain_sends(&[]);
        assert_eq!(owner.io.attempted.len(), 2);
        assert_eq!(owner.outgoing_counts().request_retransmits, 1);
        assert_eq!(owner.hints, hints);
        assert_eq!(
            owner
                .send_limit
                .as_ref()
                .unwrap()
                .check_boot_at(Some((BootInstant::from_nanos(1_000_000_000), 0))),
            Err(SendCutoff::Clock)
        );
        assert!(owner.active.as_ref().unwrap().outcome.is_none());
        site.advance(Duration::from_millis(1_999));
        owner.turn();
        assert_eq!(owner.io.attempted.len(), 2);
        site.advance(Duration::from_millis(1));
        owner.turn();
        assert_eq!(owner.io.attempted.len(), 3);
        assert_eq!(owner.outgoing_counts().request_retransmits, 2);
    }
}

#[test]
fn interrupted_resend_does_not_repeat_after_cancel_or_peer_timeout() {
    for idle in [false, true] {
        for cancel in [false, true] {
            let site = Site::new();
            let mut owner = owner_with_end(
                &site,
                BootInstant::from_nanos(20_000_000_000),
                BootInstant::from_nanos(25_000_000_000),
            );
            if idle {
                owner = owner
                    .with_idle_service(std::sync::Arc::new(Flag::default()))
                    .unwrap();
            }
            begin_eligible(&mut owner);
            let watch = std::sync::Arc::new(Flag::default());
            owner.active.as_mut().unwrap().cancel = watch.clone();
            owner.turn();
            owner.io.outcomes.push_back(Attempt {
                result: Io::Error(ErrorKind::Interrupted),
                after: if cancel {
                    Change::Signal(watch)
                } else {
                    Change::Advance(9_000_000_000)
                },
                after_sample: Change::None,
            });
            site.advance(Duration::from_secs(1));
            owner.turn();
            assert_eq!(owner.io.attempted.len(), 2, "idle={idle}, cancel={cancel}");
            assert_eq!(owner.outgoing_counts().request_retransmits, 1);
            owner.turn();
            let result = owner.take().unwrap().unwrap_err();
            if cancel {
                assert_eq!(result, rpc(NotSentCause::Cancelled, true));
            } else {
                assert_eq!(
                    result,
                    CallError::Rpc(RpcError::NoReply(NoReplyCause::PeerLost))
                );
            }
            assert_eq!(owner.io.attempted.len(), 2);
        }
    }
}

#[test]
fn socket_refusal_before_any_attempt_disarms_the_resend() {
    let site = Site::new();
    let mut owner = owner(&site, MARK);
    let conn = begin_eligible(&mut owner);
    owner.turn();
    owner.io.refuse_at = Some(1);
    site.advance(Duration::from_secs(1));
    owner.turn();
    assert_eq!(owner.io.refused, 1);
    assert_eq!(owner.io.attempted.len(), 1);
    assert_eq!(owner.hints, 0);
    assert_eq!(owner.outgoing_counts().request_retransmits, 0);
    assert!(owner.active.as_ref().unwrap().outcome.is_none());
    assert_eq!(
        owner.machine.due().1,
        Some(AwakeInstant::from_nanos(10_000_000_000))
    );
    owner.io.refuse_at = None;
    site.advance(Duration::from_secs(2));
    owner.turn();
    assert_eq!(owner.io.attempted.len(), 1);
    let request = owner.io.attempted[0].clone();
    read_reply(&mut owner, conn, &request, 1, &[4]);
    assert_eq!(&*owner.take().unwrap().unwrap().reply.bytes, b"r");
}

#[test]
fn resend_keeps_shared_ticket_checks_in_idle_service_without_socket_freshness() {
    for case in 0..3 {
        let site = Site::new();
        let mut owner = checked_owner(&site, true);
        begin_eligible(&mut owner);
        owner.turn();
        let ticket = owner.active.as_ref().unwrap().ticket.clone().unwrap();
        site.advance(Duration::from_secs(1));
        assert!(!owner.ready_at(site.clock.sample().unwrap()));
        if case == 1 {
            owner.active.as_mut().unwrap().planning = Some(ticket.clone());
        }
        if case != 0 {
            assert!(owner.advance_count());
        }
        let earlier = if case == 2 {
            std::slice::from_ref(&ticket)
        } else {
            &[]
        };
        owner.call_turn(earlier);
        assert_eq!(
            owner.io.attempted.len(),
            if case == 0 { 2 } else { 1 },
            "case {case}"
        );
        assert_eq!(
            owner.outgoing_counts().request_retransmits,
            u64::from(case == 0)
        );
        assert!(owner.active.as_ref().unwrap().outcome.is_none());
    }
}

fn resend_cutoff_sample(
    good: Stamp,
    sample: usize,
    watch: &std::sync::Arc<Flag>,
) -> (
    crate::owner::calls::tests::wait_read::SampleStep,
    Option<SendCutoff>,
) {
    use crate::owner::calls::tests::wait_read::SampleStep;

    match sample {
        0 => (
            SampleStep::Override(Err(ClockError::new(ClockKind::Boot))),
            Some(SendCutoff::Clock),
        ),
        1 => (
            SampleStep::Override(Ok(Stamp {
                boot: BootInstant::from_nanos(999_000_000),
                ..good
            })),
            Some(SendCutoff::Clock),
        ),
        2 => (
            SampleStep::Override(Ok(Stamp {
                doubt: ironafs_time::Doubt {
                    boot: good.doubt.boot + 1,
                    ..good.doubt
                },
                ..good
            })),
            Some(SendCutoff::Clock),
        ),
        3 => (
            SampleStep::Override(Ok(Stamp { boot: MARK, ..good })),
            Some(SendCutoff::Mark),
        ),
        4 => (
            SampleStep::Override(Ok(Stamp { boot: END, ..good })),
            Some(SendCutoff::End),
        ),
        5 => (SampleStep::FireCancel(watch.clone()), None),
        _ => (
            SampleStep::Override(Ok(Stamp {
                episodes: good.episodes + 1,
                ..good
            })),
            None,
        ),
    }
}

fn resend_idle_stop(sample: usize) -> crate::OwnerStop {
    if sample == 5 {
        crate::OwnerStop::Signal
    } else {
        crate::OwnerStop::CountExhausted
    }
}

#[test]
fn resend_cutoff_resolves_only_the_attempt_at_each_clock_boundary() {
    use crate::owner::calls::tests::wait_read::{SampleStep, ScriptClock};

    const SOCKET_POST: usize = 3;
    for idle in [false, true] {
        for (boundary, name) in [
            "owner pre",
            "owner destination",
            "socket pre",
            "socket post",
            "owner post",
        ]
        .into_iter()
        .enumerate()
        {
            let single = (0..=if idle { 6 } else { 4 }).map(|sample| (None, sample));
            let consecutive = (5..=6)
                .filter(|_| idle && boundary == SOCKET_POST)
                .flat_map(|stop| (0..5).map(move |sample| (Some(stop), sample)));
            for (prior_stop, sample) in single.chain(consecutive) {
                let site = Site::new();
                let clock = ScriptClock::new(&site.clock);
                let watch = std::sync::Arc::new(Flag::default());
                let account = Account::new(ironafs_budget::PROCESS_BYTES);
                let mut owner = owner(&site, MARK);
                if idle {
                    owner = owner.with_idle_service(watch.clone()).unwrap();
                }
                let mut owner = owner.with_safety(&account).unwrap();
                owner.clock = &clock;
                let connection = begin_eligible(&mut owner);
                owner.turn();
                let held = account.reserved();
                let ticket = owner.active.as_ref().unwrap().ticket.clone().unwrap();
                let accepted = owner.active.as_ref().unwrap().accepted;
                site.advance(Duration::from_secs(1));
                let good = site.clock.sample().unwrap();
                owner.check_clock_sample(Ok(good));
                owner.step_machine(Input::Tick, Some(good));
                let mut bytes = [0; PACKET_MAX];
                let action = owner
                    .machine
                    .next_send(&mut bytes, &mut |_| panic!("unexpected notice"))
                    .unwrap();
                assert!(action.retransmission);
                clock.reset_counts();
                for _ in 0..boundary {
                    clock.push_sample(SampleStep::Override(Ok(good)));
                }
                if sample == 6 || prior_stop == Some(6) {
                    owner.count = u64::MAX;
                }
                if let Some(stop) = prior_stop {
                    clock.push_sample(resend_cutoff_sample(good, stop, &watch).0);
                }
                let (step, cutoff) = resend_cutoff_sample(good, sample, &watch);
                clock.push_sample(step);
                let sent = boundary >= SOCKET_POST;
                let mut run = || owner.send(action, &bytes[..action.len], &[]);
                if let Some(reason) = cutoff {
                    stopped(run, reason);
                    let active = owner.active.as_ref().unwrap();
                    assert!(active.outcome.is_none());
                    assert_eq!(active.accepted, accepted);
                    assert!(active.ticket.as_ref().unwrap().same_send(&ticket));
                    assert_eq!(account.reserved(), held);
                    if let Some(stop) = prior_stop {
                        assert_eq!(
                            owner.idle.as_ref().unwrap().cause,
                            Some(resend_idle_stop(stop))
                        );
                    }
                    let ready = (boundary == 0 || sent).then_some(ResendState::Ready);
                    assert_eq!(
                        owner.machine.resend_state(connection),
                        ready,
                        "{name}, sample {sample}, idle={idle}"
                    );
                    assert_eq!(
                        clock.samples(),
                        boundary + 1 + usize::from(prior_stop.is_some()),
                        "{name}, sample {sample}, idle={idle}, prior_stop={prior_stop:?}"
                    );
                } else {
                    run();
                    assert_eq!(owner.stopped(), Some(resend_idle_stop(sample)));
                    assert_eq!(owner.machine.resend_state(connection), None);
                    assert!(account.reserved() < held);
                }
                assert_eq!(
                    owner.io.attempted.len(),
                    1 + usize::from(sent),
                    "{name}, sample {sample}, idle={idle}"
                );
                assert_eq!(owner.outgoing_counts().request_retransmits, u64::from(sent));
            }
        }
    }
}

#[test]
fn prepared_resend_refuses_t_cancel_retirement_and_wrong_destination() {
    for case in 0..4 {
        let site = Site::new();
        let mut owner = owner(&site, MARK);
        owner.send_limit = Some(
            SendLimit::new(
                LOCATION,
                FILE,
                BootInstant::from_nanos(20_000_000_000),
                BootInstant::from_nanos(25_000_000_000),
                site.clock.sample().unwrap(),
                &Stop,
            )
            .unwrap(),
        );
        let conn = begin_eligible(&mut owner);
        owner.turn();
        site.advance(Duration::from_secs(1));
        owner.tick(site.clock.sample().unwrap());
        let mut bytes = [0; PACKET_MAX];
        let copy = owner
            .machine
            .next_send(&mut bytes, &mut |_| panic!("unexpected verdict"))
            .unwrap();
        assert!(copy.retransmission);
        match case {
            0 => site.advance(Duration::from_secs(9)),
            1 => {
                let flag = std::sync::Arc::new(Flag::default());
                flag.fire();
                owner.active.as_mut().unwrap().cancel = flag;
            }
            2 => owner.deferred_file_retirement = Some(conn),
            _ => owner.active.as_mut().unwrap().link.kind = Server::Location,
        }
        owner.send(copy, &bytes[..copy.len], &[]);
        assert_eq!(owner.io.attempted.len(), 1, "case {case}");
        assert_eq!(owner.outgoing_counts().request_retransmits, 0);
        if case == 0 {
            assert_eq!(
                owner.active.as_ref().unwrap().outcome,
                Some(Outcome::Failed(Failure::Timeout, true))
            );
        } else {
            assert!(owner.active.as_ref().unwrap().outcome.is_none());
            assert_eq!(
                owner.machine.due().1,
                Some(AwakeInstant::from_nanos(10_000_000_000))
            );
        }
    }
}

#[test]
fn good_resend_post_sample_leaves_t_for_the_next_turn() {
    let site = Site::new();
    let mut owner = owner(&site, MARK);
    owner.send_limit = Some(
        SendLimit::new(
            LOCATION,
            FILE,
            BootInstant::from_nanos(20_000_000_000),
            BootInstant::from_nanos(25_000_000_000),
            site.clock.sample().unwrap(),
            &Stop,
        )
        .unwrap(),
    );
    begin_eligible(&mut owner);
    owner.turn();
    owner.io.outcomes.push_back(Attempt {
        result: Io::Accepted(()),
        after: Change::None,
        after_sample: Change::Advance(9_000_000_000),
    });
    site.advance(Duration::from_secs(1));
    owner.turn();
    assert_eq!(owner.outgoing_counts().request_retransmits, 1);
    assert!(owner.active.as_ref().unwrap().outcome.is_none());
    owner.turn();
    assert_eq!(
        owner.active.as_ref().unwrap().outcome,
        Some(Outcome::Failed(Failure::Timeout, true))
    );
}

#[test]
fn late_resend_turn_emits_one_copy_and_sets_next_due_from_post() {
    let site = Site::new();
    let mark = BootInstant::from_nanos(30_000_000_000);
    let end = BootInstant::from_nanos(35_000_000_000);
    let mut owner = owner_with_end(&site, mark, end);
    let conn = begin(&mut owner, Server::File, FILE);
    crate::owner::tests::select_resend(&mut owner, b"read", Duration::from_secs(60));
    owner.turn();
    site.advance(Duration::from_secs(10));
    owner.io.outcomes.push_back(Attempt {
        result: Io::Accepted(()),
        after: Change::None,
        after_sample: Change::Advance(250_000_000),
    });
    owner.turn();
    assert_eq!(owner.io.attempted.len(), 2);
    assert_eq!(owner.outgoing_counts().request_retransmits, 1);
    assert_eq!(
        owner.machine.due().1,
        Some(AwakeInstant::from_nanos(12_250_000_000))
    );
    assert_eq!(owner.active.as_ref().unwrap().link.wire.handle, conn);
}

#[test]
fn idle_receive_boundary_stops_before_consuming_a_ready_resends_reply() {
    let site = Site::new();
    let mut owner = checked_owner(&site, true);
    begin_eligible(&mut owner);
    owner.turn();
    site.advance(Duration::from_secs(1));
    let batch = site.clock.sample().unwrap();
    owner.tick(batch);
    let reply = crate::owner::tests::reply_to(&owner.io.attempted[0], b"ok");
    owner.io.input.push_back((
        Received {
            len: reply.len(),
            cut: false,
            local: owner.local,
            peer: Peer(FILE.into()),
        },
        reply,
    ));
    assert_eq!(owner.receive_after(batch), Ok(None));
    assert_eq!(owner.io.input.len(), 1);
    owner.turn();
    assert_eq!(owner.outgoing_counts().request_retransmits, 1);
    assert_eq!(owner.io.input.len(), 0);
    let Some(Outcome::Completed(reply)) = &owner.active.as_ref().unwrap().outcome else {
        panic!("expected the received reply to be staged");
    };
    assert_eq!(&*reply.bytes, b"ok");
}

#[test]
fn serial_resends_fit_the_shared_request_and_lab_mark_bounds() {
    for window in [20, 90] {
        let site = Site::new();
        let mark_secs = if window == 20 { 90 } else { window };
        let mark = BootInstant::from_nanos(mark_secs * 1_000_000_000);
        let end = mark.checked_add(Duration::from_secs(5)).unwrap();
        let mut owner = owner_with_end(&site, mark, end);
        let conn = owner
            .open(Server::File, Peer(FILE.into()), ServiceId(1), &NullClass)
            .unwrap();
        for elapsed in 0..window {
            owner
                .begin(site.read(conn, Server::File, Duration::from_secs(window - elapsed)))
                .unwrap();
            crate::owner::tests::select_resend(&mut owner, b"read", Duration::from_secs(60));
            owner.turn();
            let request = owner.io.attempted.last().unwrap().clone();
            assert_eq!(request[21], 0x05);
            site.advance(Duration::from_secs(1));
            if elapsed + 1 < window {
                owner.turn();
                assert_eq!(owner.io.attempted.last().unwrap()[21], 0x07);
                read_reply(&mut owner, conn, &request, 1, &[4]);
                owner.take().unwrap().unwrap();
            } else if window == 90 {
                stopped(
                    || {
                        owner.turn();
                    },
                    SendCutoff::Mark,
                );
            } else {
                owner.turn();
                assert_eq!(
                    owner.take().unwrap().unwrap_err(),
                    CallError::Rpc(RpcError::NoReply(NoReplyCause::Deadline)),
                );
            }
        }
        assert_eq!(owner.outgoing_counts().request_retransmits, window - 1);
        assert_eq!(
            u64::try_from(
                owner
                    .io
                    .attempted
                    .iter()
                    .filter(|bytes| bytes[21] == 0x07)
                    .count()
            )
            .unwrap(),
            window - 1,
        );
    }
}

#[test]
fn blocked_first_sends_and_resends_share_the_request_attempt_bound() {
    use ironafs_rx::packet::{Header, OutgoingAck, encode_ack};

    for (window, attempts, copies) in [(20, 9, 4), (60, 13, 8), (120, 19, 14)] {
        let site = Site::new();
        let mut owner = owner_with_end(
            &site,
            BootInstant::from_nanos(125_000_000_000),
            BootInstant::from_nanos(130_000_000_000),
        );
        let conn = owner
            .open(Server::File, Peer(FILE.into()), ServiceId(1), &NullClass)
            .unwrap();
        owner
            .begin(site.read(conn, Server::File, Duration::from_secs(window)))
            .unwrap();
        crate::owner::tests::select_resend(&mut owner, b"read", Duration::from_secs(60));
        for result in [
            Io::WouldBlock,
            Io::WouldBlock,
            Io::WouldBlock,
            Io::Error(ErrorKind::Other),
        ] {
            owner.io.outcomes.push_back(Attempt {
                result,
                after: Change::None,
                after_sample: Change::None,
            });
        }
        for second in 0..=window {
            if matches!(second, 50 | 100) {
                let head = Header::decode(owner.io.attempted[3].first_chunk().unwrap()).unwrap();
                let mut ack = [0; PACKET_MAX];
                let len = encode_ack(
                    SendHeader {
                        epoch: head.epoch,
                        connection: head.connection,
                        call: head.call,
                        serial: 1,
                        service: head.service,
                    },
                    OutgoingAck::Delay { first_packet: 1 },
                    &mut ack,
                )
                .unwrap();
                ack[21] &= !1;
                owner.io.input.push_back((
                    Received {
                        len,
                        cut: false,
                        local: owner.local,
                        peer: Peer(FILE.into()),
                    },
                    ack[..len].to_vec(),
                ));
            }
            owner.turn();
            if second == 3 {
                assert_eq!(
                    owner.io.attempted.len(),
                    3,
                    "still waiting after the third block"
                );
            }
            site.advance(Duration::from_secs(1));
        }
        assert_eq!(owner.io.attempted.len(), attempts, "{window} s");
        assert_eq!(owner.outgoing_counts().request_retransmits, copies);
        assert_eq!(
            owner.take().unwrap().unwrap_err(),
            rpc(NotSentCause::Deadline, true)
        );
    }
}
