// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Bounded intake of controller-acquired evidence.
//!
//! Production must supply a SHA-256 provider whose executable or implementation
//! the controller pins. The provider receives the remaining attempt budget
//! and may decline if it cannot finish within that budget. At zero budget,
//! only a captured cap witness is offered for measurement.
//! Intake checks time between bounded reads. The controller must give any
//! single blocking read a timeout or a cancellation path.

mod digest;
mod display;
pub(crate) mod frame;
mod handoff;
#[cfg(test)]
pub(crate) mod tests;

use std::io::{self, Read};
use std::time::{Duration, Instant};

use crate::{cell::read_prefix, json};

use digest::Provider;
pub(crate) use digest::{Digest, PinnedDigest};
use display::Excerpt;

const MIB: usize = 1024 * 1024;
const TOTAL_BYTES: usize = 8 * MIB;
const READ_CHUNK: usize = 8192;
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
    /// The cap witness was read, and the budgeted provider failed to hash it.
    UnhashedPrefix,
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

/// The attempt's remaining wall-clock budget, shared with subprocesses.
#[derive(Clone)]
pub(crate) enum Clock {
    Monotonic(Instant),
    #[cfg(test)]
    Elapsed(std::rc::Rc<std::cell::Cell<Duration>>),
    #[cfg(test)]
    Sampled(std::rc::Rc<dyn Fn() -> Duration>),
}

impl std::fmt::Debug for Clock {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Clock").finish_non_exhaustive()
    }
}

impl Clock {
    #[expect(
        clippy::disallowed_methods,
        reason = "rule 7: this is the monotonic sampling seam for intake"
    )]
    pub(crate) fn remaining(&self) -> Duration {
        let elapsed = match self {
            Self::Monotonic(start) => start.elapsed(),
            #[cfg(test)]
            Self::Elapsed(elapsed) => elapsed.get(),
            #[cfg(test)]
            Self::Sampled(sample) => sample(),
        };
        ATTEMPT_LIMIT.saturating_sub(elapsed)
    }
}

/// Checks the clock before every bounded read. The outer cap reader retains
/// a cap+1 witness even when that last read consumes the remaining budget.
struct TimedReader<'a, R> {
    clock: &'a Clock,
    reader: R,
}

impl<R: Read> Read for TimedReader<'_, R> {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        if self.clock.remaining().is_zero() {
            return Err(io::ErrorKind::TimedOut.into());
        }
        let limit = out.len().min(READ_CHUNK);
        let chunk = out.get_mut(..limit).ok_or(io::ErrorKind::InvalidInput)?;
        self.reader.read(chunk)
    }
}

/// An attempt shares the hosted and artifact budgets and the controller's deadline.
pub(crate) struct Attempt<'a> {
    sha256: &'a Provider<'a>,
    clock: Clock,
    hosted_bytes: usize,
    artifact_bytes: usize,
}

impl<'a> Attempt<'a> {
    /// Uses the monotonic start of admission and the pinned SHA-256 provider.
    pub(crate) const fn new(sha256: &'a Provider<'a>, started: Instant) -> Self {
        Self::with_clock(sha256, Clock::Monotonic(started))
    }

    const fn with_clock(sha256: &'a Provider<'a>, clock: Clock) -> Self {
        Self {
            sha256,
            clock,
            hosted_bytes: 0,
            artifact_bytes: 0,
        }
    }

    #[cfg(test)]
    pub(crate) fn with_elapsed(
        sha256: &'a Provider<'a>,
        elapsed: std::rc::Rc<std::cell::Cell<Duration>>,
    ) -> Self {
        Self::with_clock(sha256, Clock::Elapsed(elapsed))
    }

    /// Borrows the same clock that bounds capture and validation.
    pub(crate) fn clock(&self) -> &Clock {
        &self.clock
    }

    /// Measures trusted policy data within the remaining attempt budget.
    pub(crate) fn measure(&self, bytes: &[u8]) -> Result<Digest, Reason> {
        let remaining = self.clock.remaining();
        if remaining.is_zero() {
            return Err(Reason::Deadline);
        }
        let result = Digest::measure(self.sha256, bytes, remaining);
        self.check_deadline()?;
        result.map_err(|error| Reason::Hash(error.kind()))
    }

    /// Reads a decoded stream with its independently supplied identity.
    /// The controller supplies a deadline-aware reader and digest provider.
    /// The reader reports incomplete transport as an error, and EOF only
    /// after the full decoded input.
    /// `stop` cancels acquisition on a missing read-back budget, read
    /// failure, cap+1 witness, or deadline reached during capture.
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
        let cap = origin.role.cap().min(expected.role.cap());
        if origin.role == Role::UnexpectedArtifact {
            let hold = match Self::capture(
                self.sha256,
                &self.clock,
                origin,
                reader,
                stop,
                cap,
                Some(&mut self.artifact_bytes),
            ) {
                Ok((_, observed)) => Box::new(Hold {
                    origin,
                    reason: Reason::Artifact,
                    observed: Some(observed),
                }),
                Err(mut hold) => {
                    if hold.reason == Reason::ByteLimit {
                        hold.reason = Reason::Artifact;
                    }
                    hold
                }
            };
            return Err(hold);
        }
        let budget = match expected.role {
            Role::HostedLog => Some(&mut self.hosted_bytes),
            Role::ReadBack => {
                let Some(operation) = operation else {
                    stop();
                    return Err(Box::new(Hold {
                        origin,
                        reason: Reason::ReadBackBudget,
                        observed: None,
                    }));
                };
                Some(&mut operation.bytes)
            }
            _ => None,
        };
        let (bytes, observed) =
            Self::capture(self.sha256, &self.clock, origin, reader, stop, cap, budget)?;
        let hold = |reason| {
            Box::new(Hold {
                origin,
                reason,
                observed: Some(observed),
            })
        };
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
        if self.clock.remaining().is_zero() {
            Err(Reason::Deadline)
        } else {
            Ok(())
        }
    }

    /// Preserves the cap+1 byte through hashing. Nothing reads beyond it.
    fn capture<'b>(
        sha256: &Provider<'_>,
        clock: &Clock,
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
        if let Some(used) = budget.as_deref() {
            cap = cap.min(TOTAL_BYTES - *used);
        }
        let bytes = match read_prefix(TimedReader { clock, reader }, cap) {
            Ok(bytes) => bytes,
            Err(error) => {
                stop();
                let reason = if clock.remaining().is_zero() {
                    Reason::Deadline
                } else {
                    Reason::Read(error.kind())
                };
                return Err(hold(reason, None));
            }
        };
        let over = bytes.len() > cap;
        let remaining = clock.remaining();
        if over || remaining.is_zero() {
            stop();
        }
        if let Some(used) = budget {
            // The counter clamps at exhaustion even when the prefix includes
            // the extra witness byte.
            *used += bytes.len().min(TOTAL_BYTES - *used);
        }
        if !over && remaining.is_zero() {
            return Err(hold(Reason::Deadline, None));
        }
        // Preserve a captured witness even at expiry. A provider that cannot
        // hash within the remaining budget can decline the measurement.
        let fingerprint = match Digest::measure(sha256, &bytes, remaining) {
            Ok(digest) if over => Fingerprint::Prefix(digest),
            Ok(digest) => Fingerprint::Full(digest),
            Err(error) => {
                let observed = over.then_some(Observation {
                    bytes: bytes.len(),
                    fingerprint: Fingerprint::UnhashedPrefix,
                });
                let reason = if clock.remaining().is_zero() {
                    Reason::Deadline
                } else {
                    Reason::Hash(error.kind())
                };
                return Err(hold(reason, observed));
            }
        };
        let observed = Observation {
            bytes: bytes.len(),
            fingerprint,
        };
        if clock.remaining().is_zero() {
            return Err(hold(Reason::Deadline, Some(observed)));
        }
        if over {
            return Err(hold(Reason::ByteLimit, Some(observed)));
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
