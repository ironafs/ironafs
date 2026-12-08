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

/// Controller evidence for the exact applied tree and first-parent delta.
pub(super) enum Applied<'a> {
    Patch(&'a Accepted),
    /// From a controller-reviewed merge whose objects were independently
    /// resolved. The patch digest covers the retained first-parent diff.
    Merge {
        tree: &'a Oid,
        patch: [u8; 32],
        delta: &'a [DeltaEntry],
    },
}

/// Independently resolved input for a transition, in actual parent order.
/// Derive these facts from the trusted store, intake and journal.
pub(super) struct Resolved<'a> {
    pub(super) parents: &'a [Pointer],
    pub(super) author: &'a Author,
    pub(super) applied: Applied<'a>,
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
    Closed,
    Predecessor,
    Parents,
    Policy,
    Checker,
    Applied,
    Author,
    Evidence,
}

/// An in-memory proof produced by replay. The private journal decides whether
/// this proposed state becomes current.
#[derive(Debug)]
pub(super) struct Lineage {
    head: Pointer,
    restricted: bool,
    pins: Pins,
    closed: bool,
}

impl Lineage {
    /// Starts a fresh task. The journal allocates globally unique task IDs.
    ///
    /// # Errors
    ///
    /// Refuses an invalid task or a baseline without verified clean provenance.
    pub(super) fn start(
        baseline: &Baseline,
        pins: Pins,
        evidence: &impl Evidence,
    ) -> Result<Self, Refusal> {
        if !valid_task(&baseline.task) || !evidence.clean_landed(baseline, pins) {
            return Err(Refusal::Baseline);
        }
        Ok(Self {
            head: Pointer {
                task: baseline.task.clone(),
                transition: 0,
                tree: baseline.tree.clone(),
            },
            restricted: false,
            pins,
            closed: false,
        })
    }

    /// Returns the pointer to publish with a validated transition.
    pub(super) fn pointer(&self) -> &Pointer {
        &self.head
    }

    /// Returns the restriction for an independently expected exact pointer.
    ///
    /// # Errors
    ///
    /// Refuses closed tasks and any mismatch in the task, transition or tree.
    pub(super) fn require(&self, expected: &Pointer) -> Result<bool, Refusal> {
        if self.closed {
            return Err(Refusal::Closed);
        }
        if &self.head != expected {
            return Err(Refusal::Predecessor);
        }
        Ok(self.restricted)
    }

    /// Prepares a successor without changing the current proof. Every extra
    /// parent must have its own complete authorized replay, in parent order.
    ///
    /// # Errors
    ///
    /// Refuses mismatched or missing provenance, pins, delta or evidence.
    pub(super) fn advance(
        &self,
        bytes: &[u8],
        resolved: &Resolved<'_>,
        extra: &[&Self],
        evidence: &impl Evidence,
    ) -> Result<Self, Refusal> {
        let record = Record::parse(bytes)?;
        let (first, rest) = record.parents.split_first().ok_or(Refusal::Parents)?;
        let mut restricted = self.require(first)?;
        if self.head.task != record.result.task
            || self.head.transition.checked_add(1) != Some(record.result.transition)
        {
            return Err(Refusal::Predecessor);
        }
        self.check_pins(record.pins)?;
        if record.parents != resolved.parents || rest.len() != extra.len() {
            return Err(Refusal::Parents);
        }
        for (parent, proof) in rest.iter().zip(extra) {
            self.check_pins(proof.pins)?;
            restricted |= proof.require(parent).map_err(|_| Refusal::Parents)?;
        }
        let (tree, patch, delta) = match &resolved.applied {
            Applied::Patch(accepted) if rest.is_empty() => {
                if accepted.task != first.task || accepted.base != first.tree {
                    return Err(Refusal::Applied);
                }
                if accepted.policy.as_bytes() != &self.pins.policy {
                    return Err(Refusal::Policy);
                }
                if accepted.tree == first.tree || accepted.delta.is_empty() {
                    return Err(Refusal::Applied);
                }
                (
                    &accepted.tree,
                    *accepted.diff.as_bytes(),
                    accepted.delta.as_slice(),
                )
            }
            Applied::Merge { tree, patch, delta } if !rest.is_empty() => (*tree, *patch, *delta),
            _ => return Err(Refusal::Applied),
        };
        if (&record.result.tree, record.patch, record.changes.as_slice()) != (tree, patch, delta)
            || delta.is_empty() != (*tree == first.tree)
        {
            return Err(Refusal::Applied);
        }
        if &record.author != resolved.author {
            return Err(Refusal::Author);
        }
        if evidence.decide(&record) != Some(record.outcome) {
            return Err(Refusal::Evidence);
        }
        Ok(Self {
            head: record.result.clone(),
            restricted: restricted || record.author.glm,
            pins: self.pins,
            closed: false,
        })
    }

    /// Prepares a terminal state for the exact current pointer.
    ///
    /// # Errors
    ///
    /// Refuses a stale pointer or an already discarded task.
    pub(super) fn discard(&self, expected: &Pointer) -> Result<Self, Refusal> {
        self.require(expected)?;
        Ok(Self {
            head: self.head.clone(),
            restricted: self.restricted,
            pins: self.pins,
            closed: true,
        })
    }

    /// Starts a distinct task after discarding this one.
    ///
    /// # Errors
    ///
    /// Refuses an active task, reuse of its identity or an unverified baseline.
    pub(super) fn restart(
        &self,
        baseline: &Baseline,
        pins: Pins,
        evidence: &impl Evidence,
    ) -> Result<Self, Refusal> {
        if !self.closed || baseline.task == self.head.task {
            return Err(Refusal::Baseline);
        }
        Self::start(baseline, pins, evidence)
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
