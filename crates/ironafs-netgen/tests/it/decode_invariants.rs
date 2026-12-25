// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! What must hold of any route datagram, whatever the monitor waits for
//! when it arrives (docs/specs/network-generation.md, section 10): shared
//! by the tests and the fuzz target.

use std::sync::{Arc, Mutex, PoisonError};

use ironafs_netgen::{
    Cause, Consumer, Consumers, Instance, Monitor, Move, NetworkGeneration, Reader, Received, Side,
    Stopped,
};
use ironafs_time::{AwakeInstant, BootInstant, Doubt, Stamp, WallTime};

/// The driver's receive buffer: no longer datagram is ever handed over.
pub(super) const INPUT_CAP: usize = 65_536;

/// What a started source waits for when the datagram arrives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Waiting {
    /// Nothing: the datagram is on the notify socket.
    Idle,
    /// The barrier of sequence 2, on the notify socket.
    Barrier,
    /// The link dump of sequence 3, on the request socket.
    Links,
    /// The address dump of sequence 4, on the request socket.
    Addresses,
}

/// What the datagram did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Outcome {
    /// The moves the consumers were told.
    pub(super) told: Vec<Move>,
    /// The generation then readable.
    pub(super) readable: Option<u64>,
    /// Whether what the source waited for is still outstanding.
    pub(super) waiting: bool,
}

/// A hook that keeps every move.
struct Recorder(Arc<Mutex<Vec<Move>>>);

impl Consumer for Recorder {
    fn moved(&mut self, change: Move) {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(change);
    }
}

/// A hook that keeps nothing.
struct Silent;

impl Consumer for Silent {
    fn moved(&mut self, _change: Move) {}
}

/// One good sample: time does not matter here.
fn now() -> Stamp {
    Stamp {
        boot: BootInstant::from_nanos(1),
        awake: AwakeInstant::from_nanos(1),
        wall: WallTime::UNIX_EPOCH,
        doubt: Doubt { boot: 0, awake: 0 },
        episodes: 0,
    }
}

/// One message: a header of `kind`, `flags` and `sequence`, then `body`.
pub(super) fn message(kind: u16, flags: u16, sequence: &[u8], body: &[u8]) -> Vec<u8> {
    let length = u32::try_from(body.len())
        .unwrap_or(u32::MAX)
        .saturating_add(16);
    [
        &length.to_ne_bytes()[..],
        &kind.to_ne_bytes(),
        &flags.to_ne_bytes(),
        sequence,
        &[0; 4],
        body,
    ]
    .concat()
}

/// The answer that ends a request sent as `request`: a dump's
/// `NLMSG_DONE`, or a barrier's acknowledgement.
fn answer(side: Side, request: &[u8]) -> Vec<u8> {
    let sequence = request.get(8..12).unwrap_or_default();
    match side {
        Side::Request => message(3, 2, sequence, &[0; 4]),
        Side::Notify => message(2, 0x100, sequence, &[&[0; 4], request].concat()),
    }
}

/// A monitor, its reader, and the instances of its two sockets.
pub(super) struct Source {
    pub(super) monitor: Monitor,
    pub(super) reader: Reader,
    notify: Instance,
    request: Instance,
}

impl Source {
    /// A source whose first snapshot, of nothing, is published: it took
    /// the sequences 1 and 2 on the request socket and 1 on the notify
    /// socket.
    pub(super) fn started(make: impl FnOnce(&Reader) -> Consumers) -> Result<Self, Stopped> {
        let (mut monitor, reader) = Monitor::new(make);
        let notify = monitor.installed(Side::Notify)?;
        let request = monitor.installed(Side::Request)?;
        let mut source = Self {
            monitor,
            reader,
            notify,
            request,
        };
        source.snapshot()?;
        Ok(source)
    }

    /// Answers the outstanding snapshot's dumps and its barrier.
    pub(super) fn snapshot(&mut self) -> Result<(), Stopped> {
        while self.answered(Side::Request)? {}
        self.answered(Side::Notify)?;
        Ok(())
    }

    /// Sends what `side` wants and answers it: whether it wanted anything.
    fn answered(&mut self, side: Side) -> Result<bool, Stopped> {
        let Some(sent) = self.monitor.commit(side, &now())? else {
            return Ok(false);
        };
        self.receive(side, &answer(side, sent.bytes()))?;
        Ok(true)
    }

    /// `side`'s socket receives `datagram`.
    pub(super) fn receive(&mut self, side: Side, datagram: &[u8]) -> Result<(), Stopped> {
        let instance = match side {
            Side::Notify => self.notify,
            Side::Request => self.request,
        };
        self.monitor
            .received(side, instance, &Ok(now()), Received::Datagram(datagram))
    }

    /// Brings a started source to where it waits for `waiting`.
    fn wait_for(&mut self, waiting: Waiting) -> Result<Side, Stopped> {
        if waiting == Waiting::Idle {
            return Ok(Side::Notify);
        }
        self.monitor.resumed()?;
        let (answered, side) = match waiting {
            Waiting::Idle | Waiting::Links => (0, Side::Request),
            Waiting::Addresses => (1, Side::Request),
            Waiting::Barrier => (2, Side::Notify),
        };
        for _ in 0..answered {
            self.answered(Side::Request)?;
        }
        self.monitor.commit(side, &now())?;
        Ok(side)
    }
}

/// Hands `input` to a source that waits for `waiting`.
fn deliver(waiting: Waiting, input: &[u8]) -> Result<Outcome, Stopped> {
    let told = Arc::new(Mutex::new(Vec::new()));
    let recorder = Recorder(Arc::clone(&told));
    let mut source = Source::started(|_| Consumers {
        negative_cache: Box::new(recorder),
        grants: Box::new(Silent),
        server_trust: Box::new(Silent),
        dns_records: Box::new(Silent),
        dns_rankings: Box::new(Silent),
        dns_late_replies: Box::new(Silent),
        dns_flat_list: Box::new(Silent),
    })?;
    let side = source.wait_for(waiting)?;
    let told = || std::mem::take(&mut *told.lock().unwrap_or_else(PoisonError::into_inner));
    told();
    source.receive(side, input)?;
    Ok(Outcome {
        told: told(),
        readable: source.reader.current().ok().map(NetworkGeneration::get),
        waiting: source.monitor.due(side).is_some(),
    })
}

/// Hands `input` to a source waiting for each thing in turn, twice, and
/// checks what must hold of any datagram. Returns what it did in each case,
/// or `None` for an input over the cap.
///
/// # Panics
///
/// Panics if one does not hold.
#[track_caller]
pub(super) fn check_input(input: &[u8]) -> Option<[Outcome; 4]> {
    if input.len() > INPUT_CAP {
        return None;
    }
    let outcome = |waiting| {
        let outcome = deliver(waiting, input);
        assert_eq!(
            outcome,
            deliver(waiting, input),
            "{waiting:?}: not repeatable"
        );
        // One datagram fails one snapshot at most, so nothing stops.
        assert!(outcome.is_ok(), "{waiting:?}: stopped");
        let outcome = outcome.unwrap_or(Outcome {
            told: Vec::new(),
            readable: None,
            waiting: false,
        });
        check_outcome(waiting, &outcome);
        outcome
    };
    Some([
        outcome(Waiting::Idle),
        outcome(Waiting::Barrier),
        outcome(Waiting::Links),
        outcome(Waiting::Addresses),
    ])
}

#[track_caller]
fn check_outcome(waiting: Waiting, outcome: &Outcome) {
    let mut told = None;
    let (mut lost, mut published) = (false, false);
    for change in &outcome.told {
        let Move::To(generation, cause) = change else {
            continue;
        };
        assert!(
            told < Some(generation.get()),
            "{waiting:?}: not a new generation"
        );
        told = Some(generation.get());
        lost |= matches!(cause, Cause::Lost(_));
        published |= *cause == Cause::Snapshot;
    }
    // What was lost is not trusted until a snapshot taken after it.
    assert!(
        !lost || outcome.readable.is_none(),
        "{waiting:?}: read after a loss"
    );
    match waiting {
        Waiting::Idle => {
            assert!(!published, "a snapshot nobody took");
            assert!(lost || outcome.readable.is_some());
        }
        // Only the acknowledgement publishes, and it ends the wait.
        Waiting::Barrier => {
            assert_eq!(published, outcome.readable.is_some());
            assert!(!(published && outcome.waiting));
        }
        // A dump's answer never publishes, and tells only of its failure.
        Waiting::Links | Waiting::Addresses => {
            assert_eq!(outcome.readable, None);
            assert_eq!(outcome.told.len(), usize::from(lost), "{waiting:?}");
        }
    }
    if let Some(readable) = outcome.readable {
        assert!(
            told.is_none_or(|told| told == readable),
            "a move not published"
        );
    }
}
