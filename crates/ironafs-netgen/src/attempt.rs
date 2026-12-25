// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The monitor's outstanding requests (docs/specs/network-generation.md,
//! 5.8, points 6 to 8): each is an attempt, registered before its send on
//! one instance of one socket, with a sequence that instance never issues
//! again and a deadline on the awake clock.
//!
//! No clock is read here. The driver samples it and hands each sample over
//! as a value.

use core::time::Duration;

use ironafs_time::{AwakeDeadline, ClockError, Stamp};

use crate::netlink::{Dump, acknowledged_noop, dump_request};

/// How long a dump may take, from its registration to its `NLMSG_DONE`.
/// Provisional until measured (docs/specs/network-generation.md, section
/// 13, Q7): no driver runs the monitor yet, and the change that adds one
/// may change this value.
pub const DUMP_DEADLINE: Duration = Duration::from_secs(10);

/// How long a barrier's acknowledgement may take, from its registration,
/// the backlog queued before it included. Provisional until measured
/// (docs/specs/network-generation.md, section 13, Q7): no driver runs the
/// monitor yet, and the change that adds one may change this value.
pub const BARRIER_DEADLINE: Duration = Duration::from_secs(10);

/// What the driver's clock gave it: a sample, or the failure.
pub type Sample = Result<Stamp, ClockError>;

/// One of the monitor's two route sockets, and the worker that owns it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    /// Joined to the notification groups; the barrier goes out on it.
    Notify,
    /// Joined to no group; the dumps go out on it.
    Request,
}

impl Side {
    /// The other socket's side.
    #[must_use]
    pub const fn peer(self) -> Self {
        match self {
            Self::Notify => Self::Request,
            Self::Request => Self::Notify,
        }
    }
}

/// One socket the driver installed, numbered from 1 and never reused, so
/// a reply on a socket since replaced is told apart.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Instance(pub(crate) u64);

/// One attempt, numbered from 1 and never reused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AttemptId(pub(crate) u64);

/// What an attempt asks the kernel for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    /// A dump, on the request socket.
    Dump(Dump),
    /// The barrier, on the notify socket.
    Barrier,
}

impl Kind {
    /// The socket this kind goes out on.
    pub(crate) const fn side(self) -> Side {
        match self {
            Self::Dump(_) => Side::Request,
            Self::Barrier => Side::Notify,
        }
    }

    const fn duration(self) -> Duration {
        match self {
            Self::Dump(_) => DUMP_DEADLINE,
            Self::Barrier => BARRIER_DEADLINE,
        }
    }
}

/// When an attempt ends unanswered: its deadline on the awake clock, and
/// that clock's doubt count when it was set. The seams' `Deadline` is not
/// used, since its start is a request's arrival or a reply's first send,
/// and an attempt starts at its registration; both of its checks are kept.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Due {
    at: AwakeDeadline,
    latch: u64,
}

impl Due {
    /// `duration` after `now`, or `None` if that does not fit the clock.
    fn after(now: &Stamp, duration: Duration) -> Option<Self> {
        Some(Self {
            at: AwakeDeadline::after(now.awake, duration)?,
            latch: now.doubt.awake,
        })
    }

    /// Whether the attempt ends unanswered at `sample`: the sample failed,
    /// the deadline has passed, or a clock failure since the registration
    /// moved the doubt count, even if this sample is good.
    #[must_use]
    pub fn has_ended(&self, sample: &Sample) -> bool {
        sample.is_err()
            || sample.is_ok_and(|now| self.at.has_passed(now.awake) || now.doubt.awake > self.latch)
    }

    /// The time left at `now`, zero once the deadline has passed.
    #[must_use]
    pub fn remaining(&self, now: &Stamp) -> Duration {
        self.at.remaining(now.awake)
    }
}

/// One attempt, from its registration to its end.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Attempt {
    pub(crate) id: AttemptId,
    pub(crate) kind: Kind,
    pub(crate) instance: Instance,
    pub(crate) sequence: u32,
    pub(crate) due: Due,
}

impl Attempt {
    /// This attempt, committed to one send.
    pub(crate) fn dispatch(&self) -> Dispatch {
        Dispatch {
            id: self.id,
            instance: self.instance,
            wire: match self.kind {
                Kind::Dump(dump) => Wire::Dump(dump_request(dump, self.sequence)),
                Kind::Barrier => Wire::Barrier(acknowledged_noop(self.sequence)),
            },
        }
    }
}

/// One send an attempt was committed to: the driver makes it, without its
/// lock, on the socket instance it names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Dispatch {
    id: AttemptId,
    instance: Instance,
    wire: Wire,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Wire {
    Dump([u8; 20]),
    Barrier([u8; 16]),
}

impl Dispatch {
    /// The attempt the send is for, by which its outcome is reported.
    #[must_use]
    pub const fn id(&self) -> AttemptId {
        self.id
    }

    /// The socket instance to send on.
    #[must_use]
    pub const fn instance(&self) -> Instance {
        self.instance
    }

    /// The request's bytes, ready to send to the kernel.
    #[must_use]
    pub const fn bytes(&self) -> &[u8] {
        match &self.wire {
            Wire::Dump(bytes) => bytes,
            Wire::Barrier(bytes) => bytes,
        }
    }
}

/// How an attempt ends, once.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Outcome {
    /// Its answer was complete and good.
    Completed,
    /// A loss abandoned its snapshot. The end counts nothing; whether the
    /// loss does is the loss's own rule.
    Abandoned,
    /// The kernel marked the dump inconsistent, since what it listed changed
    /// meanwhile: a loss, but not a failed snapshot.
    Interrupted,
    /// It failed or was never answered in time, for this cause: a failed
    /// snapshot.
    Failed(crate::Loss),
}

/// The error and hangup a wait reported on a socket, until a receive
/// resolves them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Flags {
    pub(crate) hangup: bool,
}

/// One side's socket, as the state machine sees it.
#[derive(Debug)]
pub(crate) struct Socket {
    /// The instance installed, if any.
    pub(crate) instance: Option<Instance>,
    /// The next sequence this instance may issue; `None` once it has
    /// issued the last.
    pub(crate) next_sequence: Option<u32>,
    /// Whether the driver must install a new instance before the next
    /// attempt.
    pub(crate) renew: bool,
    /// Whether the driver waits before it installs that instance.
    pub(crate) pause: bool,
    /// Whether the failure behind `renew` was counted, so that a failed wait
    /// before the new instance adds nothing.
    pub(crate) counted: bool,
    pub(crate) pending: Option<Flags>,
    /// The side's one live attempt.
    pub(crate) attempt: Option<Attempt>,
}

impl Socket {
    /// No socket yet: the driver must install one.
    pub(crate) const fn absent() -> Self {
        Self {
            instance: None,
            next_sequence: None,
            renew: true,
            pause: false,
            counted: false,
            pending: None,
            attempt: None,
        }
    }

    /// A socket just made, its sequences from 1.
    pub(crate) const fn installed(instance: Instance) -> Self {
        Self {
            instance: Some(instance),
            next_sequence: Some(1),
            renew: false,
            pause: false,
            counted: false,
            pending: None,
            attempt: None,
        }
    }

    /// Registers an attempt with this instance's next sequence. `None`,
    /// and nothing is registered, if the instance has issued its last
    /// sequence, which marks it to be made again, or if the deadline does
    /// not fit the clock.
    pub(crate) fn register(&mut self, id: AttemptId, kind: Kind, now: &Stamp) -> Option<Attempt> {
        let instance = self.instance?;
        let due = Due::after(now, kind.duration())?;
        let Some(sequence) = self.next_sequence else {
            self.renew = true;
            return None;
        };
        self.next_sequence = sequence.checked_add(1);
        let attempt = Attempt {
            id,
            kind,
            instance,
            sequence,
            due,
        };
        self.attempt = Some(attempt);
        Some(attempt)
    }
}
