// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Every mix of a refusal, a cancel, a failed or doubtful boot clock, a passed
//! deadline and silence that can end one unplanned call, at every step that
//! can end it, against the order of seams-and-scheduling.md, 5.4, point 4.

use std::{sync::Arc, time::Duration};

use ironafs_client::{CallError, Close, Server};
use ironafs_rx::{NoReplyCause, NotSentCause, NullClass, RpcError, ServiceId};
use ironafs_test_support::Flag;

use super::script::{Draw, Script, Time, call, cell, open, owner, packet, peer};

/// How far a call is when its causes arrive.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Stage {
    Queued,
    Handed,
    /// Handed, with its reply waiting in the socket.
    Replied,
}

/// What time does to the call before the step.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Trouble {
    Nothing,
    FailedSample,
    Doubt,
    Deadline,
    Silence,
}

/// The step that first sees the causes.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Step {
    Turn,
    Take,
    Open,
    CloseSibling,
    CloseOwn,
    ServiceLost,
    NoPolicy,
    Shutdown,
    /// The rest meet a closing that began before the causes, and that spares
    /// the call unless it cannot finish in its bound.
    FinishInTime,
    TurnInTime,
    TakeInTime,
    OpenInTime,
    FinishLate,
    TurnLate,
    TakeLate,
    OpenLate,
}

const STAGES: [Stage; 3] = [Stage::Queued, Stage::Handed, Stage::Replied];
const TROUBLES: [Trouble; 5] = [
    Trouble::Nothing,
    Trouble::FailedSample,
    Trouble::Doubt,
    Trouble::Deadline,
    Trouble::Silence,
];
const STEPS: [Step; 16] = [
    Step::Turn,
    Step::Take,
    Step::Open,
    Step::CloseSibling,
    Step::CloseOwn,
    Step::ServiceLost,
    Step::NoPolicy,
    Step::Shutdown,
    Step::FinishInTime,
    Step::TurnInTime,
    Step::TakeInTime,
    Step::OpenInTime,
    Step::FinishLate,
    Step::TurnLate,
    Step::TakeLate,
    Step::OpenLate,
];

impl Step {
    const fn closing(self) -> bool {
        self.late()
            || matches!(
                self,
                Self::FinishInTime | Self::TurnInTime | Self::TakeInTime | Self::OpenInTime
            )
    }

    const fn late(self) -> bool {
        matches!(
            self,
            Self::FinishLate | Self::TurnLate | Self::TakeLate | Self::OpenLate
        )
    }

    /// Whether this step refuses the call's connection.
    fn refuses(self, kind: Server, trouble: Trouble) -> bool {
        let unmeasured = trouble == Trouble::FailedSample;
        match self {
            Self::Turn | Self::Take | Self::Open | Self::CloseSibling => false,
            Self::CloseOwn | Self::NoPolicy | Self::Shutdown => true,
            // An entry without a sample ends every connection.
            Self::ServiceLost => kind == Server::File || unmeasured,
            // A failed sample at an open is no finish of the closing.
            Self::OpenInTime | Self::OpenLate if unmeasured => false,
            _ => self.late() || unmeasured || trouble == Trouble::Doubt,
        }
    }
}

/// Refused, then cancelled, then the clock, then the deadline, then silence.
fn expected(refused: bool, cancelled: bool, trouble: Trouble, handed: bool) -> Option<CallError> {
    let (unsent, unanswered) = if refused {
        (NotSentCause::Closed, NoReplyCause::Closed)
    } else if cancelled {
        (NotSentCause::Cancelled, NoReplyCause::Cancelled)
    } else {
        match trouble {
            Trouble::Nothing => return None,
            Trouble::FailedSample | Trouble::Doubt => {
                (NotSentCause::ClockFailed, NoReplyCause::ClockFailed)
            }
            Trouble::Deadline => (NotSentCause::Deadline, NoReplyCause::Deadline),
            Trouble::Silence => {
                return Some(CallError::Rpc(RpcError::NoReply(NoReplyCause::PeerLost)));
            }
        }
    };
    Some(CallError::Rpc(if handed {
        RpcError::NoReply(unanswered)
    } else {
        RpcError::NotSent(unsent)
    }))
}

/// Runs one mix. Returns what went wrong, if anything did.
#[track_caller]
fn check(
    kind: Server,
    sibling_first: bool,
    stage: Stage,
    cancelled: bool,
    trouble: Trouble,
    step: Step,
) -> Option<String> {
    let (time, draw, cell, script) = (Time::new(), Draw::new(), cell(), Script::default());
    let mut site = owner(&time, &draw, &cell, script.clone());
    let mut sibling = None;
    if sibling_first {
        sibling = Some(open(&mut site, Server::File));
    }
    let own = open(&mut site, kind);
    let sibling = sibling.unwrap_or_else(|| open(&mut site, Server::File));

    let end = Duration::from_secs(if trouble == Trouble::Deadline { 1 } else { 120 });
    let cancel = Arc::new(Flag::default());
    let mut read = call(own, time.deadline_in(end), None);
    read.server = kind;
    read.cancel = cancel.clone();
    site.begin(read).unwrap();
    if stage != Stage::Queued {
        site.turn();
    }

    // The causes arrive just inside or just past the bound of a closing.
    let gap = Duration::from_millis(if step.late() { 60 } else { 30 });
    let due = match trouble {
        Trouble::Deadline => Duration::from_secs(1),
        Trouble::Silence => Duration::from_secs(60),
        _ => gap,
    };
    time.advance(due.checked_sub(gap).unwrap());
    if step.closing() {
        site.close(Close::ServiceLost);
    }
    time.advance(gap);
    match trouble {
        Trouble::FailedSample => time.samples([None]),
        Trouble::Doubt => time.regress(Duration::from_millis(1)),
        _ => {}
    }
    if cancelled {
        cancel.fire();
    }
    if stage == Stage::Replied {
        let connection = if sibling_first { 8 } else { 4 };
        script.read(packet([42, connection, 1, 1, 5], 1, 4, 1, b"done"));
    }

    let mut verdict = None;
    match step {
        Step::Turn | Step::TurnInTime | Step::TurnLate => drop(site.turn()),
        Step::Take | Step::TakeInTime | Step::TakeLate => verdict = site.take(),
        Step::Open | Step::OpenInTime | Step::OpenLate => {
            let _ = site.open(Server::Location, peer(), ServiceId(1), &NullClass);
        }
        Step::CloseSibling => site.close(Close::Connection(sibling)),
        Step::CloseOwn => site.close(Close::Connection(own)),
        Step::ServiceLost => site.close(Close::ServiceLost),
        Step::NoPolicy => site.close(Close::Policy(None)),
        Step::Shutdown => site.close(Close::Shutdown),
        Step::FinishInTime | Step::FinishLate => site.finish_close(),
    }
    for _ in 0..2 {
        verdict = verdict.or_else(|| site.take());
        if verdict.is_none() {
            site.turn();
        }
    }
    verdict = verdict.or_else(|| site.take());

    let refused = step.refuses(kind, trouble);
    let handed = stage != Stage::Queued;
    let expected = expected(refused, cancelled, trouble, handed);
    let again = site.take().is_some();
    let verdict_ok = verdict.as_ref().is_some_and(Result::is_ok);
    let actual = verdict.map(Result::err);
    let right = match (&expected, &actual) {
        (Some(expected), Some(Some(actual))) => actual == expected,
        (None, Some(None)) => stage == Stage::Replied,
        (None, None) => stage != Stage::Replied,
        _ => false,
    };
    // The request leaves only from a call with nothing against it, and its
    // completion ACK only while the connection is not refused.
    let writes = script.writes();
    let request = handed || expected.is_none();
    let right = right
        && writes.first().is_some_and(|bytes| bytes[20] == 1) == request
        && writes.len() <= usize::from(request) + usize::from(verdict_ok)
        && writes.iter().skip(1).all(|bytes| bytes[20] == 2);
    (!right || again).then(|| {
        format!(
            "{kind:?} sibling_first={sibling_first} {stage:?} cancelled={cancelled} \
             {trouble:?} {step:?}: {actual:?} for {expected:?}, again={again}"
        )
    })
}

#[test]
fn every_mix_of_refusal_cancel_clock_deadline_and_silence_ends_a_call_in_the_one_order() {
    let mut rows = 0;
    let mut wrong = Vec::new();
    for kind in [Server::File, Server::Location] {
        for sibling_first in [true, false] {
            for stage in STAGES {
                for cancelled in [true, false] {
                    for trouble in TROUBLES {
                        for step in STEPS {
                            // Silence needs a request in flight. A closing
                            // for good ends a fileserver call at its entry.
                            if (trouble == Trouble::Silence && stage == Stage::Queued)
                                || (step.closing() && kind == Server::File)
                            {
                                continue;
                            }
                            wrong.extend(check(
                                kind,
                                sibling_first,
                                stage,
                                cancelled,
                                trouble,
                                step,
                            ));
                            rows += 1;
                        }
                    }
                }
            }
        }
    }
    assert!(
        wrong.is_empty(),
        "{} wrong:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
    assert_eq!(rows, 1344);
}
