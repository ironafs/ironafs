// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Exact task lineage replay. The controller owns durable state, resolves
//! object ancestry and provides independently authenticated evidence.

mod record;
#[cfg(test)]
mod tests;

use crate::{
    admission::{Accepted, DeltaEntry},
    intake::frame::valid_task,
    json,
    quarantine::Oid,
};

/// Identifies a specific state in one task. Transition zero is the baseline.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Pointer {
    pub(super) task: String,
    pub(super) transition: u64,
    pub(super) tree: Oid,
}

/// Controller-supplied policy and deployed checker SHA-256 pins.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Pins {
    pub(super) policy: [u8; 32],
    pub(super) checker: [u8; 32],
}

/// A candidate baseline whose landed and clean provenance must be verified.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Baseline {
    pub(super) task: String,
    pub(super) commit: Oid,
    pub(super) tree: Oid,
}

/// Author identity and serving evidence from the controller's intake.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Author {
    pub(super) id: String,
    pub(super) served_model: Option<String>,
    pub(super) glm: bool,
}

/// The two deciding results that can support acceptance.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Outcome {
    Green,
    ExpectedRed,
}

/// The persisted transition claim. Parsing does not establish provenance.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Record {
    pub(super) result: Pointer,
    pub(super) parents: Vec<Pointer>,
    pub(super) patch: [u8; 32],
    pub(super) changes: Vec<DeltaEntry>,
    pub(super) author: Author,
    pub(super) receipt: [u8; 32],
    pub(super) outcome: Outcome,
    pub(super) pins: Pins,
}

/// Independently resolved first-parent delta and retained patch identity.
#[derive(Clone, Copy)]
pub(super) struct ResolvedDelta<'a> {
    pub(super) tree: &'a Oid,
    pub(super) patch: [u8; 32],
    pub(super) delta: &'a [DeltaEntry],
    pub(super) policy: [u8; 32],
}

/// Inputs to fresh acceptance. Ordinary patches must pass admission first.
pub(super) enum Applied<'a> {
    Patch(&'a Accepted),
    Merge(ResolvedDelta<'a>),
}

/// Independently resolved transition inputs in actual parent order.
pub(super) struct Resolved<'a, T = Applied<'a>> {
    pub(super) parents: &'a [Pointer],
    pub(super) author: &'a Author,
    pub(super) applied: T,
}

/// Exact entry the controller must bind to its authoritative journal.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum JournalEntry<'a> {
    Start {
        baseline: &'a Baseline,
        pins: Pins,
    },
    Advance {
        before: &'a Pointer,
        after: &'a Pointer,
        record: &'a [u8],
    },
    Discard {
        pointer: &'a Pointer,
        pins: Pins,
    },
}

/// The controller's authoritative, transaction-consistent journal view.
pub(super) trait Journal {
    /// Checks global task-ID non-reuse, including discarded tasks. The
    /// controller repeats this check when reserving the ID in its transaction.
    fn fresh_task(&self, task: &str) -> bool;

    /// Confirms the exact entry is in the committed history. For an advance,
    /// the record bytes and predecessor/result pointers must be bound together.
    /// Read from the authoritative transaction, excluding partial writes and
    /// objects merely staged for publication.
    fn committed(&self, entry: JournalEntry<'_>) -> bool;

    /// Checks for a committed terminal discard for this task in the same
    /// journal snapshot, including entries after the baseline.
    fn discarded(&self, task: &str) -> bool;
}

/// Verification at the controller boundary. The result is bound to the
/// complete claim, including parent order, result, authorship and both pins.
pub(super) trait Evidence {
    /// Proves the task begins at a clean landed commit with this exact tree.
    fn clean_landed(&self, baseline: &Baseline, pins: Pins) -> bool;

    /// Authenticates the receipt and checks its subject and applicable checks.
    /// Missing, failed, blocked and inconclusive evidence supply no outcome.
    fn decide(&self, record: &Record) -> Option<Outcome>;
}

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Refusal {
    Json(json::ParseError),
    Field(&'static str),
    Baseline,
    Task,
    Journal,
    Closed,
    Predecessor,
    Parents,
    Policy,
    Checker,
    Applied,
    Author,
    Evidence,
}

/// Verified restriction and deciding outcome for an exact installed pointer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Status {
    pub(super) restricted: bool,
    pub(super) outcome: Outcome,
}

/// A validated state change awaiting journal confirmation.
#[derive(Debug)]
pub(super) struct Proposal<'a> {
    next: Lineage,
    pending: Pending<'a>,
}

#[derive(Debug)]
enum Pending<'a> {
    Start(&'a Baseline),
    Advance {
        before: &'a Pointer,
        record: &'a [u8],
    },
    Discard,
}

impl Proposal<'_> {
    /// Returns the exact entry for the controller's compare-and-swap.
    pub(super) fn entry(&self) -> JournalEntry<'_> {
        match self.pending {
            Pending::Start(baseline) => JournalEntry::Start {
                baseline,
                pins: self.next.pins,
            },
            Pending::Advance { before, record } => JournalEntry::Advance {
                before,
                after: &self.next.head,
                record,
            },
            Pending::Discard => JournalEntry::Discard {
                pointer: &self.next.head,
                pins: self.next.pins,
            },
        }
    }

    /// Produces a lineage proof once the authoritative journal confirms
    /// installation of this exact state change.
    ///
    /// # Errors
    ///
    /// Refuses an uncommitted or mismatched entry.
    pub(super) fn install(self, journal: &impl Journal) -> Result<Lineage, Refusal> {
        if !journal.committed(self.entry()) {
            return Err(Refusal::Journal);
        }
        Ok(self.next)
    }
}

/// An installed lineage state proved against the controller's journal.
/// A caller supplies the authoritative current pointer when using this proof.
#[derive(Debug)]
pub(super) struct Lineage {
    head: Pointer,
    status: Status,
    pins: Pins,
    closed: bool,
}

impl Lineage {
    /// Proposes a clean baseline with a globally unused task ID.
    ///
    /// # Errors
    ///
    /// Refuses reused IDs, missing pins and unverified baselines.
    pub(super) fn start<'a>(
        baseline: &'a Baseline,
        pins: Pins,
        evidence: &impl Evidence,
        journal: &impl Journal,
    ) -> Result<Proposal<'a>, Refusal> {
        let proposal = Self::baseline(baseline, pins, evidence)?;
        if !journal.fresh_task(&baseline.task) {
            return Err(Refusal::Task);
        }
        Ok(proposal)
    }

    /// Restores the verified baseline of a committed task for replay.
    ///
    /// # Errors
    ///
    /// Refuses missing pins, unverified baselines, missing journal entries
    /// and tasks with a committed terminal discard.
    pub(super) fn restore(
        baseline: &Baseline,
        pins: Pins,
        evidence: &impl Evidence,
        journal: &impl Journal,
    ) -> Result<Self, Refusal> {
        let installed = Self::baseline(baseline, pins, evidence)?.install(journal)?;
        if journal.discarded(&baseline.task) {
            return Err(Refusal::Closed);
        }
        Ok(installed)
    }

    fn baseline<'a>(
        baseline: &'a Baseline,
        pins: Pins,
        evidence: &impl Evidence,
    ) -> Result<Proposal<'a>, Refusal> {
        if pins.policy == [0; 32] {
            return Err(Refusal::Policy);
        }
        if pins.checker == [0; 32] {
            return Err(Refusal::Checker);
        }
        if !valid_task(&baseline.task) || !evidence.clean_landed(baseline, pins) {
            return Err(Refusal::Baseline);
        }
        Ok(Proposal {
            pending: Pending::Start(baseline),
            next: Self {
                head: Pointer {
                    task: baseline.task.clone(),
                    transition: 0,
                    tree: baseline.tree.clone(),
                },
                status: Status {
                    restricted: false,
                    outcome: Outcome::Green,
                },
                pins,
                closed: false,
            },
        })
    }

    /// Returns the pointer represented by this installed state.
    pub(super) fn pointer(&self) -> &Pointer {
        &self.head
    }

    /// Checks the independently expected pointer and deployment.
    ///
    /// # Errors
    ///
    /// Refuses closed tasks and mismatched pointers or pins.
    pub(super) fn require(&self, expected: &Pointer, pins: Pins) -> Result<Status, Refusal> {
        if self.closed {
            return Err(Refusal::Closed);
        }
        if &self.head != expected {
            return Err(Refusal::Predecessor);
        }
        self.check_pins(pins)?;
        Ok(self.status)
    }

    /// Prepares a successor from fresh patch admission or a reviewed merge.
    ///
    /// # Errors
    ///
    /// Refuses mismatched or missing provenance, pins, delta or evidence.
    pub(super) fn advance<'a>(
        &'a self,
        bytes: &'a [u8],
        resolved: &Resolved<'_>,
        extra: &[&Self],
        evidence: &impl Evidence,
    ) -> Result<Proposal<'a>, Refusal> {
        let record = Record::parse(bytes)?;
        let (first, rest) = record.parents.split_first().ok_or(Refusal::Parents)?;
        let applied = match resolved.applied {
            Applied::Patch(accepted) if rest.is_empty() => {
                if accepted.task != first.task || accepted.base != first.tree {
                    return Err(Refusal::Applied);
                }
                ResolvedDelta {
                    tree: &accepted.tree,
                    patch: *accepted.diff.as_bytes(),
                    delta: &accepted.delta,
                    policy: *accepted.policy.as_bytes(),
                }
            }
            Applied::Merge(delta) if !rest.is_empty() => delta,
            _ => return Err(Refusal::Applied),
        };
        let resolved = Resolved {
            parents: resolved.parents,
            author: resolved.author,
            applied,
        };
        self.prepare(bytes, &record, &resolved, extra, evidence)
    }

    /// Replays an already committed transition using independently resolved
    /// objects and authenticated evidence from its original acceptance.
    ///
    /// # Errors
    ///
    /// Refuses mismatched provenance or absence of the complete journal entry.
    pub(super) fn replay(
        &self,
        bytes: &[u8],
        resolved: &Resolved<'_, ResolvedDelta<'_>>,
        extra: &[&Self],
        evidence: &impl Evidence,
        journal: &impl Journal,
    ) -> Result<Self, Refusal> {
        let record = Record::parse(bytes)?;
        self.prepare(bytes, &record, resolved, extra, evidence)?
            .install(journal)
    }

    fn prepare<'a>(
        &'a self,
        bytes: &'a [u8],
        record: &Record,
        resolved: &Resolved<'_, ResolvedDelta<'_>>,
        extra: &[&Self],
        evidence: &impl Evidence,
    ) -> Result<Proposal<'a>, Refusal> {
        let (first, rest) = record.parents.split_first().ok_or(Refusal::Parents)?;
        let mut restricted = self.require(first, record.pins)?.restricted;
        if record.parents != resolved.parents || rest.len() != extra.len() {
            return Err(Refusal::Parents);
        }
        for (parent, proof) in rest.iter().zip(extra) {
            let status = proof
                .require(parent, record.pins)
                .map_err(|error| match error {
                    Refusal::Policy | Refusal::Checker => error,
                    _ => Refusal::Parents,
                })?;
            restricted |= status.restricted;
        }
        let ResolvedDelta {
            tree,
            patch,
            delta,
            policy,
        } = resolved.applied;
        if policy != self.pins.policy {
            return Err(Refusal::Policy);
        }
        if (&record.result.tree, record.patch, record.changes.as_slice()) != (tree, patch, delta)
            || delta.is_empty() != (*tree == first.tree)
            || (rest.is_empty() && delta.is_empty())
        {
            return Err(Refusal::Applied);
        }
        if &record.author != resolved.author {
            return Err(Refusal::Author);
        }
        if evidence.decide(record) != Some(record.outcome) {
            return Err(Refusal::Evidence);
        }
        Ok(Proposal {
            pending: Pending::Advance {
                before: &self.head,
                record: bytes,
            },
            next: Self {
                head: record.result.clone(),
                status: Status {
                    restricted: restricted || record.author.glm,
                    outcome: record.outcome,
                },
                pins: self.pins,
                closed: false,
            },
        })
    }

    /// Prepares a terminal entry for the expected pointer and deployment.
    ///
    /// # Errors
    ///
    /// Refuses a stale pointer, obsolete pins or an already discarded task.
    pub(super) fn discard(&self, expected: &Pointer, pins: Pins) -> Result<Proposal<'_>, Refusal> {
        let status = self.require(expected, pins)?;
        Ok(Proposal {
            pending: Pending::Discard,
            next: Self {
                head: self.head.clone(),
                status,
                pins: self.pins,
                closed: true,
            },
        })
    }

    /// Proposes a new task from an installed discard and a verified baseline.
    ///
    /// # Errors
    ///
    /// Refuses an active task, reused identity, missing pins or unverified baseline.
    pub(super) fn restart<'a>(
        &self,
        baseline: &'a Baseline,
        pins: Pins,
        evidence: &impl Evidence,
        journal: &impl Journal,
    ) -> Result<Proposal<'a>, Refusal> {
        if !self.closed || baseline.task == self.head.task {
            return Err(Refusal::Baseline);
        }
        Self::start(baseline, pins, evidence, journal)
    }

    fn check_pins(&self, pins: Pins) -> Result<(), Refusal> {
        if self.pins.policy != pins.policy {
            return Err(Refusal::Policy);
        }
        if self.pins.checker != pins.checker {
            return Err(Refusal::Checker);
        }
        Ok(())
    }
}
