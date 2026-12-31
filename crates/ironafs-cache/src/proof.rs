// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Private cache keys and retained proof.

use core::time::Duration;
use ironafs_proto::{Decision, FileId, Operation};
use ironafs_time::{BootDeadline, BootInstant};
use ironafs_vfs::{BindingId, ContextId, CredentialGeneration};

#[cfg(test)]
pub(crate) mod tests;

/// The reader, binding and object to which private evidence belongs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CacheKey {
    /// The opener's credential context.
    pub context: ContextId,
    /// The generation of that context's credentials.
    pub credential: CredentialGeneration,
    /// The attachment holding the open.
    pub binding: BindingId,
    /// An interned cell identity supplied by the owner.
    pub cell: u64,
    /// The protocol identifier supplied by the owner.
    pub protocol: u32,
    /// The cell's configuration generation.
    pub configuration: [u8; 16],
    /// The file within the cell.
    pub file: FileId,
}

impl CacheKey {
    pub(crate) fn same_directory(self, other: Self) -> bool {
        self.cell == other.cell
            && self.protocol == other.protocol
            && self.configuration == other.configuration
            && self.file == other.file
    }
}

/// Authority to interpret a promise's form, object and lifetime.
/// The qualified decoder must supply the converted lifetime. There is no
/// public mint.
///
/// ```compile_fail,E0423
/// use core::time::Duration;
/// use ironafs_cache::proof::PromiseQualification;
///
/// let qualification = PromiseQualification(Duration::from_secs(1));
/// ```
#[derive(Debug)]
pub struct PromiseQualification(Duration);

/// A qualified promise with a positive lifetime from first send.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct QualifiedPromise(Duration);

impl QualifiedPromise {
    /// Takes a qualified conversion to a duration. Zero keeps no proof.
    #[must_use]
    pub fn new(qualification: &PromiseQualification) -> Option<Self> {
        (!qualification.0.is_zero()).then_some(Self(qualification.0))
    }
}

/// The run's suspicion count and admission period at first send.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fence {
    /// Run-wide suspicion count.
    pub count: u64,
    /// Admission period.
    pub period: u64,
}

/// Opaque identities checked by the owner when it checks a ticket.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TicketIdentity {
    /// Owner identity.
    pub owner: u64,
    /// Connection identity.
    pub connection: u64,
    /// Call identity.
    pub call: u64,
    /// Permit identity.
    pub permit: u64,
    /// Endpoint generation.
    pub endpoint: u64,
    /// Peer identity.
    pub peer: u64,
}

/// A ticket-checked observation and its time bounds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Observation {
    /// Time of the first successful hand-off.
    pub first_sent: BootInstant,
    /// Count and period at that hand-off.
    pub fence: Fence,
    /// Identities of the checked ticket.
    pub ticket: TicketIdentity,
    /// End of the permit's authority.
    pub permit_end: BootDeadline,
}

/// The status of a listing observation and its qualified promise.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GrantEvidence {
    /// Ticket and first-send time for this status.
    pub observation: Observation,
    /// The decision for the requested operation.
    pub decision: Decision,
    /// The promise scoped to this object.
    pub promise: QualifiedPromise,
    /// End of the grant's authority.
    pub grant_end: BootDeadline,
}

/// Checked inputs to one open or image proof.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ProofInput {
    /// The location entry.
    pub entry: Observation,
    /// The matching address reply.
    pub address: Observation,
    /// The open or planning status.
    pub status: GrantEvidence,
    /// The agreeing data status for an image.
    pub data: Option<GrantEvidence>,
    /// The end of the lab run's authority.
    pub lab_end: BootDeadline,
}

/// The values that must still match when the proof is used.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ProofFence {
    /// Live count and period.
    pub fence: Fence,
    /// Entry ticket.
    pub entry: TicketIdentity,
    /// Address ticket.
    pub address: TicketIdentity,
    /// Status ticket.
    pub status: TicketIdentity,
    /// Data ticket, for an image.
    pub data: Option<TicketIdentity>,
}

/// An immutable positive grant with all its first-send observations.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RetainedProof {
    key: CacheKey,
    operation: Operation,
    input: ProofInput,
    expires: BootDeadline,
}

impl RetainedProof {
    /// Keeps a proof only while all its checked bounds allow retention.
    #[must_use]
    pub fn new(
        key: CacheKey,
        operation: Operation,
        input: ProofInput,
        now: BootInstant,
    ) -> Option<Self> {
        let mut end = input.lab_end.instant();
        let mut bound = |observation: Observation| {
            if observation.fence != input.entry.fence || observation.first_sent > now {
                return None;
            }
            let cap = observation
                .first_sent
                .checked_add(Duration::from_secs(30))?;
            end = end.min(cap).min(observation.permit_end.instant());
            Some(())
        };
        bound(input.entry)?;
        bound(input.address)?;
        bound(input.status.observation)?;
        if let Some(data) = input.data {
            bound(data.observation)?;
        }
        for grant in [Some(input.status), input.data].into_iter().flatten() {
            if grant.decision != Decision::Granted {
                return None;
            }
            let promise_end = grant.observation.first_sent.checked_add(grant.promise.0)?;
            end = end.min(promise_end).min(grant.grant_end.instant());
        }
        let expires = BootDeadline::at(end);
        (!expires.has_passed(now)).then_some(Self {
            key,
            operation,
            input,
            expires,
        })
    }

    /// The proof's unchanged expiry.
    #[must_use]
    pub const fn expires(&self) -> BootDeadline {
        self.expires
    }

    /// The reader and object of the proof.
    #[must_use]
    pub const fn key(&self) -> CacheKey {
        self.key
    }

    /// The original values for comparison with the owner's live fence.
    #[must_use]
    pub fn fence(&self) -> ProofFence {
        ProofFence {
            fence: self.input.entry.fence,
            entry: self.input.entry.ticket,
            address: self.input.address.ticket,
            status: self.input.status.observation.ticket,
            data: self.input.data.map(|grant| grant.observation.ticket),
        }
    }

    pub(crate) const fn has_data(&self) -> bool {
        self.input.data.is_some()
    }

    /// Tests the proof without renewing any observation.
    #[must_use]
    pub fn matches(
        &self,
        key: CacheKey,
        operation: Operation,
        current: &ProofFence,
        now: BootInstant,
    ) -> bool {
        self.key == key
            && self.operation == operation
            && self.fence() == *current
            && !self.expires.has_passed(now)
    }
}
