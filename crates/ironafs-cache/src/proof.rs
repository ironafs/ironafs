// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Private cache keys and retained proof.

use core::time::Duration;
use ironafs_proto::{DataVersion, Decision, FileId, Operation};
use ironafs_time::{BootDeadline, BootInstant};
use ironafs_vfs::{BindingId, ContextId, CredentialGeneration};

use crate::routes::{LiveRoute, RetainedRoute, RouteScope, RouteSerial};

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
    /// An owner-issued identity for the connection's security profile and suite.
    pub security: u64,
    /// The cell's configuration generation.
    pub configuration: [u8; 16],
    /// The file within the cell.
    pub file: FileId,
}

/// The cell, protocol and configuration common to cache keys.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CacheCell {
    /// An interned cell identity supplied by the owner.
    pub cell: u64,
    /// The protocol identifier supplied by the owner.
    pub protocol: u32,
    /// The full cell configuration generation.
    pub configuration: [u8; 16],
}

impl CacheKey {
    /// Encodes the full protection profile for a combined-directory key.
    #[must_use]
    pub const fn protection_code(class: u8, level: u8, suite: u32) -> u64 {
        let [a, b, c, d] = suite.to_be_bytes();
        u64::from_be_bytes([0, 0, class, level, a, b, c, d])
    }

    fn cell_scope(self) -> CacheCell {
        CacheCell {
            cell: self.cell,
            protocol: self.protocol,
            configuration: self.configuration,
        }
    }

    pub(crate) fn route_scope(self) -> RouteScope {
        RouteScope {
            context: self.context,
            credential: self.credential,
            binding: self.binding,
            cell: self.cell_scope(),
            security: self.security,
        }
    }

    pub(crate) fn same_directory(self, other: Self) -> bool {
        self.cell_scope() == other.cell_scope() && self.file == other.file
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

/// The owner-issued identities of a server link.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LinkIdentity {
    /// Connection identity.
    pub connection: u64,
    /// Permit identity.
    pub permit: u64,
    /// Peer identity.
    pub peer: u64,
}

/// Opaque identities checked by the owner when it checks a ticket.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TicketIdentity {
    /// Owner identity.
    pub owner: u64,
    /// Endpoint generation.
    pub endpoint: u64,
    /// Link the call used.
    pub link: LinkIdentity,
    /// Call identity, kept as evidence of the checked reply.
    pub call: u64,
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

impl Observation {
    pub(crate) fn live_end(
        self,
        live: &LiveFence,
        now: BootInstant,
        cap: Duration,
        file: bool,
    ) -> Option<BootDeadline> {
        let end = self
            .permit_end
            .min(BootDeadline::after(self.first_sent, cap)?);
        (self.first_sent <= now
            && !end.has_passed(now)
            && self.ticket.owner == live.owner
            && self.ticket.endpoint == live.endpoint
            && if file {
                self.ticket.link == live.file && self.fence == live.fence
            } else {
                self.ticket.link == live.location
            })
        .then_some(end)
    }
}

/// A grant from the caller's own checked status and its qualified promise.
/// The owner evaluates the right for this operation and binds the
/// incarnation, version and lifetime to that same reply.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GrantEvidence {
    /// Ticket and first-send time for this status.
    pub observation: Observation,
    /// The checked incarnation.
    pub incarnation: u64,
    /// The checked data version.
    pub version: DataVersion,
    /// The decision for the requested operation.
    pub decision: Decision,
    /// The promise scoped to this object.
    pub promise: QualifiedPromise,
    /// End of the grant's authority.
    pub grant_end: BootDeadline,
}

/// Checked inputs to one open or image proof. Supply the entry and its
/// matching address from this request, plus its own status and any data
/// status for the same key and operation. Take first-send times, tickets,
/// count and period at the successful first hand-off and keep them
/// through retransmission. Supply the permit, grant and run bounds.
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
    /// The end of the run's authority, if it has one.
    pub run_end: Option<BootDeadline>,
}

/// File observations from this request for a proof using a kept pair.
#[derive(Clone, Copy, Debug)]
pub struct FileProofInput {
    /// The reader and object of the proof.
    pub key: CacheKey,
    /// The operation allowed by the checked grant.
    pub operation: Operation,
    /// The checked open or planning grant.
    pub status: GrantEvidence,
    /// The agreeing data grant for an image.
    pub data: Option<GrantEvidence>,
    /// The end of the run's authority, if it has one.
    pub run_end: Option<BootDeadline>,
    /// The cap on each first-send observation.
    pub first_send_cap: Duration,
}

/// Live owner state used to check every retained proof for this route.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LiveFence {
    /// Live count and period.
    pub fence: Fence,
    /// Current owner identity.
    pub owner: u64,
    /// Current endpoint generation.
    pub endpoint: u64,
    /// Live location link with its current permit and peer.
    pub location: LinkIdentity,
    /// Live file link with its current permit and peer.
    pub file: LinkIdentity,
    /// Current check of the borrowed slot, if this evidence depends on it.
    pub route: Option<RetainedRoute>,
}

/// An immutable positive grant with all its first-send observations.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RetainedProof {
    key: CacheKey,
    operation: Operation,
    input: ProofInput,
    expires: BootDeadline,
    route: Option<RouteSerial>,
}

impl RetainedProof {
    /// Keeps a proof only while the checked bounds allow retention and
    /// any planning and data grants agree on incarnation and version.
    /// Supply this reader's key, the authorised operation, the applicable
    /// first-send cap and a valid sample of the serving boot clock.
    #[must_use]
    pub fn new(
        key: CacheKey,
        operation: Operation,
        input: ProofInput,
        first_send_cap: Duration,
        now: BootInstant,
    ) -> Option<Self> {
        let mut end = input
            .run_end
            .map_or(BootInstant::from_nanos(u64::MAX), BootDeadline::instant);
        let mut bound = |observation: Observation| {
            if observation.fence != input.entry.fence || observation.first_sent > now {
                return None;
            }
            let cap = observation.first_sent.checked_add(first_send_cap)?;
            end = end.min(cap).min(observation.permit_end.instant());
            Some(())
        };
        bound(input.entry)?;
        bound(input.address)?;
        bound(input.status.observation)?;
        if let Some(data) = input.data {
            if data.incarnation != input.status.incarnation || data.version != input.status.version
            {
                return None;
            }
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
            route: None,
        })
    }

    pub(crate) fn bind_route(self, serial: RouteSerial) -> Self {
        Self {
            route: Some(serial),
            ..self
        }
    }

    /// Earliest end of a proof and its checked route. Call after matching.
    pub(crate) fn live_bound(&self, current: &LiveFence) -> BootDeadline {
        current
            .route
            .filter(|route| Some(route.serial) == self.route)
            .map_or(self.expires, |route| self.expires.min(route.end()))
    }

    /// Checks whether this open can still hold the checked location record.
    pub(crate) fn keeps_location(&self, live: &LiveRoute, holder: Option<RouteSerial>) -> bool {
        let Some(((now, location), file)) = live.sample.zip(live.location).zip(live.file) else {
            return false;
        };
        self.fence() == live.fence
            && !self.expires.has_passed(now.boot)
            && !location.expires.has_passed(now.boot)
            && !file.link.expires.has_passed(now.boot)
            && self.route.is_none_or(|serial| holder == Some(serial))
            && self.live_links(&LiveFence {
                fence: live.fence,
                owner: live.owner,
                endpoint: live.endpoint,
                location: location.identity,
                file: file.link.identity,
                route: None,
            })
    }

    /// The exact borrowed slot, when this proof depends on one.
    #[must_use]
    pub const fn route_serial(&self) -> Option<RouteSerial> {
        self.route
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

    /// The count and period at validation.
    #[must_use]
    pub const fn fence(&self) -> Fence {
        self.input.entry.fence
    }

    /// Applies a store's first-send cap while preserving any earlier expiry.
    pub(crate) fn with_first_send_cap(self, cap: Duration, now: BootInstant) -> Option<Self> {
        let bounded = Self::new(self.key, self.operation, self.input, cap, now)?;
        Some(Self {
            expires: self.expires.min(bounded.expires),
            ..self
        })
    }

    pub(crate) const fn operation(&self) -> Operation {
        self.operation
    }

    pub(crate) const fn has_data(&self) -> bool {
        self.input.data.is_some()
    }

    pub(crate) fn is_for(&self, incarnation: u64, version: DataVersion) -> bool {
        self.input.status.incarnation == incarnation && self.input.status.version == version
    }

    /// Tests the proof without renewing any observation. Supply the
    /// current key, operation, owner, endpoint, links, permits, fence and
    /// a fresh boot sample before use, after a wait and at claim. The caller
    /// must also check the handle's own right and the applicable last checks.
    #[must_use]
    pub fn matches(
        &self,
        key: CacheKey,
        operation: Operation,
        current: &LiveFence,
        now: BootInstant,
    ) -> bool {
        self.key == key
            && self.operation == operation
            && self.fence() == current.fence
            && self.route.is_none_or(|serial| {
                current
                    .route
                    .is_some_and(|route| route.matches(serial, current.fence, now))
            })
            && !self.expires.has_passed(now)
            && self.live_links(current)
    }

    pub(crate) fn live_links(&self, current: &LiveFence) -> bool {
        let live_ticket = |ticket: TicketIdentity, link| {
            ticket.owner == current.owner
                && ticket.endpoint == current.endpoint
                && ticket.link == link
        };
        live_ticket(self.input.entry.ticket, current.location)
            && live_ticket(self.input.address.ticket, current.location)
            && live_ticket(self.input.status.observation.ticket, current.file)
            && self
                .input
                .data
                .is_none_or(|data| live_ticket(data.observation.ticket, current.file))
    }
}
