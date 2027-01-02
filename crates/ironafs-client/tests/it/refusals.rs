// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Direct-owner arbitration at each action in the refusal table.

use std::{sync::Arc, time::Duration};

use ironafs_client::{CallError, Close, Context, Policy, PublishError, Server};
use ironafs_config::Protocol;
use ironafs_rx::{NoReplyCause, NotSentCause, NullClass, RpcError, ServiceId};
use ironafs_test_support::Flag;
use ironafs_time::Clock;

use super::script::{
    Draw, Sample, Script, Time, abort, answer, call, callback, cell, feedback, open, owner, peer,
    reply, request, ticket,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Action {
    Open,
    Data,
    RequestAck,
    DelayAck,
    PingAck,
    CompletionAck,
    Incoming,
    Reply,
    Abort,
    Publish,
}

#[derive(Clone, Copy, Debug)]
enum Condition {
    Good,
    Shutdown,
    Veto,
    Closing,
    ServiceLost,
    NoPolicy,
    ChangedPermit,
    Cancel,
    FailedSample,
    Doubt,
    Deadline,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Verdict {
    Opened,
    Pending,
    Replied,
    Aborted,
    Published,
    NotSent(NotSentCause),
    NoReply(NoReplyCause),
    PublishRefused(NotSentCause),
}

#[test]
fn refusal_table_orders_each_action_and_datagram() {
    use Action::*;
    use NotSentCause::{Cancelled, ClockFailed, Closed, Deadline};
    use Verdict::*;

    // In each cell the verdict is paired with the number of datagrams
    // accepted for this action. A handed request is setup for ACKs, an
    // incoming candidate and staged outcomes.
    const PUB_CLOSED: (Verdict, usize) = (PublishRefused(Closed), 0);
    const OPEN: (Verdict, usize) = (Opened, 0);
    const DATA: (Verdict, usize) = (Pending, 1);
    const ACK: (Verdict, usize) = (Pending, 1);
    const REPLY: (Verdict, usize) = (Replied, 0);
    const ABORT: (Verdict, usize) = (Aborted, 0);
    const CLOSED: (Verdict, usize) = (NotSent(Closed), 0);
    const ENDED: (Verdict, usize) = (NoReply(NoReplyCause::Closed), 0);
    const CANCEL: (Verdict, usize) = (NoReply(NoReplyCause::Cancelled), 0);
    const CLOCK: (Verdict, usize) = (NoReply(NoReplyCause::ClockFailed), 0);
    const LATE: (Verdict, usize) = (NoReply(NoReplyCause::Deadline), 0);
    const COMPLETION: (Verdict, usize) = (Replied, 1);

    // Shutdown, veto, Closing, service loss, N7, permit, cancel, sample,
    // doubt and deadline follow the positive control. Volume location
    // has its own entries for the two fileserver-only columns.
    let conditions = [
        Condition::Good,
        Condition::Shutdown,
        Condition::Veto,
        Condition::Closing,
        Condition::ServiceLost,
        Condition::NoPolicy,
        Condition::ChangedPermit,
        Condition::Cancel,
        Condition::FailedSample,
        Condition::Doubt,
        Condition::Deadline,
    ];
    #[rustfmt::skip]
    let rows = [
        (Open, [OPEN, CLOSED, CLOSED, CLOSED, CLOSED, CLOSED, OPEN, OPEN, (NotSent(ClockFailed), 0), OPEN, OPEN], [OPEN, OPEN]),
        (Data, [DATA, CLOSED, CLOSED, CLOSED, CLOSED, CLOSED, CLOSED, (NotSent(Cancelled), 0), (NotSent(ClockFailed), 0), (NotSent(ClockFailed), 0), (NotSent(Deadline), 0)], [DATA, DATA]),
        (RequestAck, [ACK, ENDED, ENDED, ENDED, ENDED, ENDED, ENDED, CANCEL, CLOCK, CLOCK, LATE], [ACK, ACK]),
        (DelayAck, [ACK, ENDED, ENDED, ENDED, ENDED, ENDED, ENDED, CANCEL, CLOCK, CLOCK, LATE], [ACK, ACK]),
        (PingAck, [ACK, ENDED, ENDED, ENDED, ENDED, ENDED, ENDED, CANCEL, CLOCK, CLOCK, LATE], [ACK, ACK]),
        (CompletionAck, [COMPLETION, ENDED, ENDED, ENDED, ENDED, ENDED, ENDED, (CANCEL.0, 1), (CLOCK.0, 1), (CLOCK.0, 1), (LATE.0, 1)], [COMPLETION, COMPLETION]),
        (Incoming, [ACK, ENDED, ENDED, ENDED, ENDED, ENDED, ENDED, CANCEL, CLOCK, CLOCK, LATE], [ENDED, ENDED]),
        (Reply, [REPLY, ENDED, ENDED, ENDED, ENDED, ENDED, ENDED, CANCEL, CLOCK, CLOCK, LATE], [REPLY, REPLY]),
        (Abort, [ABORT, ENDED, ENDED, ENDED, ENDED, ENDED, ENDED, CANCEL, CLOCK, CLOCK, LATE], [ABORT, ABORT]),
        (Publish, [(Published, 0), PUB_CLOSED, PUB_CLOSED, PUB_CLOSED, PUB_CLOSED, PUB_CLOSED, PUB_CLOSED, (PublishRefused(Cancelled), 0), (PublishRefused(ClockFailed), 0), (PublishRefused(ClockFailed), 0), (PublishRefused(Deadline), 0)], [PUB_CLOSED; 2]),
    ];
    for (action, fileserver, location) in rows {
        for kind in [Server::File, Server::Location] {
            if kind == Server::Location && matches!(action, Incoming | Publish) {
                continue;
            }
            for (condition, mut expected) in conditions.into_iter().zip(fileserver) {
                if kind == Server::Location {
                    match condition {
                        Condition::Closing => expected = location[0],
                        Condition::ServiceLost => expected = location[1],
                        _ => {}
                    }
                }
                assert_eq!(
                    action_at(action, kind, condition),
                    expected,
                    "{action:?} {kind:?} {condition:?}"
                );
            }
        }
    }
}

fn action_at(action: Action, kind: Server, condition: Condition) -> (Verdict, usize) {
    use Action::*;
    use Condition::*;
    let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), Script::default());
    let mut site = owner(&time, &draw, &cell, script.clone());
    let connection = open(&mut site, kind);
    if kind == Server::Location {
        open(&mut site, Server::File);
    }
    let cancel = Arc::new(Flag::default());
    let deadline = time.deadline();
    let mut read = call(connection, deadline, None);
    read.server = kind;
    read.cancel = cancel.clone();
    let tickets = match action {
        Open => None,
        Publish => {
            let plan = ticket(&mut site, &script, connection, 1, deadline, None);
            let result = ticket(&mut site, &script, connection, 2, deadline, Some(&plan));
            Some((plan, result))
        }
        _ => {
            site.begin(read).unwrap();
            if action != Data {
                let input = match action {
                    RequestAck => feedback(1).0,
                    DelayAck => feedback(8).0,
                    PingAck => feedback(7).0,
                    CompletionAck | Reply => reply(1, b"final"),
                    Incoming => callback(1),
                    Abort => abort(),
                    _ => panic!("unexpected test row"),
                };
                script.read(input);
                site.turn();
                assert_eq!(script.writes(), [request(1, 1)]);
                if action == Reply {
                    site.turn();
                }
            }
            None
        }
    };
    let before = script.accepted();
    if action == DelayAck && !matches!(condition, Deadline) {
        time.advance(Duration::from_millis(100));
    }
    condition.apply(&mut site, &time, &cell, &cancel, action);
    let verdict = match action {
        Open => site
            .open(kind, peer(), ServiceId(1), &NullClass)
            .map_or_else(rpc_verdict, |_| Verdict::Opened),
        Publish => {
            let (plan, result) = tickets.unwrap();
            match site.publish([&plan, &result], cancel.as_ref(), |_| true, ()) {
                Ok(()) => Verdict::Published,
                Err(PublishError::Refused(cause)) => Verdict::PublishRefused(cause),
                Err(other) => panic!("unexpected publication {other:?}"),
            }
        }
        _ => {
            if !matches!(action, Reply | Abort | CompletionAck) {
                site.turn();
            }
            match site.take() {
                None => Verdict::Pending,
                Some(Ok(result)) => {
                    assert_eq!(&*result.reply.bytes, b"final");
                    Verdict::Replied
                }
                Some(Err(CallError::Rpc(error))) => rpc_verdict(error),
                Some(Err(CallError::Stale)) => panic!("unexpected crossing"),
            }
        }
    };
    if action == Incoming {
        if verdict == Verdict::Pending {
            assert_eq!(script.writes(), [request(1, 1), answer(1)]);
        }
        let refused = matches!(
            condition,
            Shutdown | Veto | Closing | ServiceLost | NoPolicy | ChangedPermit
        );
        assert_eq!(
            site.acceptor_reply_refused(),
            u64::from(refused),
            "{condition:?}"
        );
    }
    (verdict, script.accepted() - before)
}

impl Condition {
    fn apply<'a>(
        self,
        site: &mut ironafs_client::Owner<'a, Script>,
        time: &Time,
        cell: &'a ironafs_config::CellName,
        cancel: &Flag,
        action: Action,
    ) {
        use Action::*;
        use Condition::*;
        match self {
            Good => {}
            Shutdown => site.close(Close::Shutdown),
            Veto => {
                time.samples([None]);
                site.close(Close::ServiceLost);
                site.finish_close();
            }
            Closing => site.close(Close::ServiceLost),
            ServiceLost => {
                site.close(Close::ServiceLost);
                site.finish_close();
            }
            NoPolicy => site.close(Close::Policy(None)),
            ChangedPermit => site.close(Close::Policy(Some(Policy::new(
                Context {
                    cell,
                    protocol: Protocol::Afs3,
                    configuration: 2_u128.to_be_bytes(),
                    credential: (1, 1),
                },
                None,
                None,
                false,
                false,
            )))),
            Cancel => cancel.fire(),
            FailedSample => {
                let zero = Some(Duration::ZERO);
                if matches!(action, Open | Reply | Abort | Publish) {
                    time.samples([None]);
                } else {
                    time.samples([zero, None]);
                }
            }
            Doubt => {
                let mut now = time.sample().unwrap();
                now.doubt.boot += 1;
                time.scripted([Sample::Exact(now), Sample::Exact(now)]);
            }
            Deadline => time.advance(Duration::from_secs(120)),
        }
    }
}

fn rpc_verdict(error: RpcError) -> Verdict {
    match error {
        RpcError::NotSent(cause) => Verdict::NotSent(cause),
        RpcError::NoReply(cause) => Verdict::NoReply(cause),
        RpcError::Aborted { code, via } => {
            assert_eq!(
                (code, via.epoch, via.conn_id, via.call_number),
                (-1, 42, 4, 1)
            );
            Verdict::Aborted
        }
    }
}

struct Class {
    index: u8,
    overhead: usize,
}

impl ironafs_rx::SecurityObject for Class {
    fn index(&self) -> u8 {
        self.index
    }

    fn level(&self) -> ironafs_rx::SecurityLevel {
        ironafs_rx::SecurityLevel::None
    }

    fn overhead(&self) -> usize {
        self.overhead
    }
}

#[test]
fn open_rejects_unsupported_class_index_and_overhead() {
    let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), Script::default());
    let mut site = owner(&time, &draw, &cell, script.clone());
    for kind in [Server::File, Server::Location] {
        for class in [
            Class {
                index: 1,
                overhead: 0,
            },
            Class {
                index: 0,
                overhead: 1,
            },
        ] {
            assert_eq!(
                site.open(kind, peer(), ServiceId(1), &class),
                Err(RpcError::NotSent(NotSentCause::Security(
                    ironafs_rx::SecurityFailure::new()
                ))),
            );
        }
        open(&mut site, kind);
    }
    assert_eq!(script.writes(), [] as [Vec<u8>; 0]);
}
