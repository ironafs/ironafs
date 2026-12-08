// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Bounded intake of controller-acquired evidence.

mod display;
pub(crate) mod frame;
#[cfg(test)]
mod tests;

use std::io::{self, Read};
use std::time::Duration;

use crate::{
    cell::{Digest, read_prefix},
    json,
};

use display::Excerpt;

const MIB: usize = 1024 * 1024;
const EXTENT_BYTES: usize = 65_536;
const ATTEMPT_LIMIT: Duration = Duration::from_secs(120);

/// The role comes from acquisition metadata and selects the decoded-byte cap.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Role {
    Handoff,
    HostedLog,
    ReadBack,
    A6Reader,
    HostManagement,
    Extent { offset: u64 },
    UnexpectedArtifact,
}

impl Role {
    const fn cap(self) -> usize {
        match self {
            Self::Handoff => json::Role::Handoff.byte_cap(),
            Self::ReadBack => json::Role::ReadBack.byte_cap(),
            Self::HostedLog | Self::UnexpectedArtifact => 2 * MIB,
            Self::A6Reader | Self::HostManagement => 256 * 1024,
            Self::Extent { .. } => EXTENT_BYTES,
        }
    }
}

/// Identity supplied by trusted request or acquisition metadata. For an
/// unexpected artifact, `source` names the artifact.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Origin<'a> {
    pub(crate) role: Role,
    pub(crate) source: &'a str,
    pub(crate) repo: &'a str,
    pub(crate) run: u64,
    pub(crate) attempt: u64,
    pub(crate) job: u64,
    pub(crate) step: &'a str,
}

/// SHA-256 of either all bytes through EOF or a cap+1 prefix.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Fingerprint {
    Full(Digest),
    Prefix(Digest),
}

/// The measured byte count, a lower bound for a prefix.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Observation {
    pub(crate) bytes: usize,
    pub(crate) fingerprint: Fingerprint,
}

/// Why evidence is withheld.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Reason {
    Identity,
    Artifact,
    ByteLimit,
    Extent,
    Deadline,
    ReadBackBudget,
    Read(io::ErrorKind),
    Hash(io::ErrorKind),
    Utf8,
    Invalid(&'static str),
    Json,
}

/// A refusal carries acquisition metadata and any measured digest.
#[derive(Debug)]
pub(crate) struct Hold<'a> {
    pub(crate) origin: Origin<'a>,
    pub(crate) reason: Reason,
    pub(crate) observed: Option<Observation>,
}

/// Share one budget among all responses making up a read-back operation.
#[derive(Default)]
pub(crate) struct ReadBackBudget {
    bytes: usize,
}

/// An attempt shares the hosted log budget and the controller's deadline.
/// The SHA-256 provider hashes the exact supplied slice in the trusted venue.
pub(crate) struct Attempt<'a> {
    sha256: &'a dyn Fn(&[u8]) -> io::Result<Digest>,
    elapsed: &'a dyn Fn() -> Duration,
    hosted_bytes: usize,
}

impl<'a> Attempt<'a> {
    /// Starts intake with a trusted digest provider and a clock reporting
    /// elapsed time since the controller started the admission attempt.
    pub(crate) fn new(
        sha256: &'a dyn Fn(&[u8]) -> io::Result<Digest>,
        elapsed: &'a dyn Fn() -> Duration,
    ) -> Self {
        Self {
            sha256,
            elapsed,
            hosted_bytes: 0,
        }
    }

    /// Reads a decoded stream with its independently supplied identity.
    /// The controller supplies a deadline-aware reader and digest provider.
    /// The reader reports incomplete transport as an error, and EOF only
    /// after the full decoded input.
    /// `stop` cancels acquisition at cap+1 or an already elapsed deadline.
    ///
    /// # Errors
    ///
    /// Returns a hold on an unexpected artifact, mismatch, exhausted budget,
    /// invalid data or I/O failure.
    pub(crate) fn read<'b>(
        &mut self,
        expected: Origin<'b>,
        origin: Origin<'b>,
        reader: impl Read,
        stop: impl FnOnce(),
        operation: Option<&mut ReadBackBudget>,
    ) -> Result<Evidence<'b>, Box<Hold<'b>>> {
        let budget = match (expected.role, origin.role) {
            (_, Role::UnexpectedArtifact) | (Role::HostedLog, _) => Some(&mut self.hosted_bytes),
            (Role::ReadBack, _) => Some(
                &mut operation
                    .ok_or_else(|| {
                        Box::new(Hold {
                            origin,
                            reason: Reason::ReadBackBudget,
                            observed: None,
                        })
                    })?
                    .bytes,
            ),
            _ => None,
        };
        let cap = origin.role.cap().min(expected.role.cap());
        let (bytes, observed) =
            Self::capture(self.sha256, self.elapsed, origin, reader, stop, cap, budget)?;
        let hold = |reason| {
            Box::new(Hold {
                origin,
                reason,
                observed: Some(observed),
            })
        };
        if origin.role == Role::UnexpectedArtifact {
            return Err(hold(Reason::Artifact));
        }
        if origin != expected || origin.role == Role::Handoff {
            return Err(hold(Reason::Identity));
        }
        let mut document = None;
        let excerpt = if let Role::Extent { offset } = origin.role {
            if offset != 0 || bytes.len() != EXTENT_BYTES {
                return Err(hold(Reason::Extent));
            }
            None
        } else {
            if origin.role == Role::ReadBack {
                document = Some(
                    json::parse_limited(&bytes, json::Role::ReadBack)
                        .map_err(|_| hold(Reason::Json))?,
                );
            }
            let mut text = std::str::from_utf8(&bytes).map_err(|_| hold(Reason::Utf8))?;
            Some(display::chunk(&mut text))
        };
        self.check_deadline().map_err(hold)?;
        Ok(Evidence {
            origin,
            observed,
            bytes,
            document,
            excerpt,
        })
    }

    fn check_deadline(&self) -> Result<(), Reason> {
        if (self.elapsed)() >= ATTEMPT_LIMIT {
            Err(Reason::Deadline)
        } else {
            Ok(())
        }
    }

    /// Preserves the cap+1 byte through hashing. Nothing reads beyond it.
    fn capture<'b>(
        sha256: &dyn Fn(&[u8]) -> io::Result<Digest>,
        elapsed: &dyn Fn() -> Duration,
        origin: Origin<'b>,
        reader: impl Read,
        stop: impl FnOnce(),
        mut cap: usize,
        budget: Option<&mut usize>,
    ) -> Result<(Vec<u8>, Observation), Box<Hold<'b>>> {
        let hold = |reason, observed| {
            Box::new(Hold {
                origin,
                reason,
                observed,
            })
        };
        if elapsed() >= ATTEMPT_LIMIT {
            stop();
            return Err(hold(Reason::Deadline, None));
        }
        if let Some(used) = budget.as_deref() {
            cap = cap.min((8 * MIB) - *used);
        }
        let bytes = read_prefix(reader, cap).map_err(|error| {
            let reason = if elapsed() >= ATTEMPT_LIMIT {
                Reason::Deadline
            } else {
                Reason::Read(error.kind())
            };
            hold(reason, None)
        })?;
        let over = bytes.len() > cap;
        if over {
            stop();
        }
        if let Some(used) = budget {
            // The counter clamps at exhaustion even if an over-cap prefix
            // included the witness byte.
            *used += bytes.len().min((8 * MIB) - *used);
        }
        if elapsed() >= ATTEMPT_LIMIT {
            return Err(hold(Reason::Deadline, None));
        }
        let digest = sha256(&bytes).map_err(|error| hold(Reason::Hash(error.kind()), None))?;
        let observed = Observation {
            bytes: bytes.len(),
            fingerprint: if over {
                Fingerprint::Prefix(digest)
            } else {
                Fingerprint::Full(digest)
            },
        };
        if over {
            return Err(hold(Reason::ByteLimit, Some(observed)));
        }
        if elapsed() >= ATTEMPT_LIMIT {
            return Err(hold(Reason::Deadline, Some(observed)));
        }
        Ok((bytes, observed))
    }
}

/// Bounded evidence for controller custody. Only the excerpt is display data.
pub(crate) struct Evidence<'a> {
    origin: Origin<'a>,
    observed: Observation,
    bytes: Vec<u8>,
    document: Option<json::Value>,
    excerpt: Option<Excerpt>,
}

impl<'a> Evidence<'a> {
    /// Returns the original identity and full digest record.
    pub(crate) fn record(&self) -> (Origin<'a>, Observation) {
        (self.origin, self.observed)
    }

    /// Borrows the unchanged bytes for controller custody.
    pub(crate) fn raw(&self) -> &[u8] {
        &self.bytes
    }

    /// Borrows bounded read-back JSON for endpoint-specific validation.
    pub(crate) fn document(&self) -> Option<&json::Value> {
        self.document.as_ref()
    }

    /// Borrows the bounded plain-text excerpt, when the role has one.
    pub(crate) fn excerpt(&self) -> Option<&Excerpt> {
        self.excerpt.as_ref()
    }
}
