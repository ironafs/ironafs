// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Schema and literal path validation for the handoff frame.

#[cfg(test)]
pub(crate) mod tests;

use std::io::Read;

use super::handoff;
use super::{Attempt, Digest, Excerpt, Hold, Observation, Origin, Reason, Role, display};
pub(crate) use crate::patch_text::{Entry, Operation, valid_path, valid_task};

/// Handoff bound to the outstanding request, with the decoded diff intact.
pub(crate) struct Handoff<'a> {
    origin: Origin<'a>,
    frame: Observation,
    task: String,
    base_tree: String,
    diff: String,
    diff_digest: Digest,
    inventory: Vec<Entry>,
    departures: Vec<String>,
}

/// One numbered plain-text part, carrying the full decoded diff's metadata.
pub(crate) struct DiffExcerpt {
    pub(crate) part: usize,
    pub(crate) total: usize,
    pub(crate) bytes: usize,
    pub(crate) lines: usize,
    pub(crate) digest: Digest,
    pub(crate) excerpt: Excerpt,
}

impl<'a> Handoff<'a> {
    /// Returns the origin and full raw-frame observation.
    pub(crate) fn record(&self) -> (Origin<'a>, Observation) {
        (self.origin, self.frame)
    }

    /// Returns the task and base bound to this handoff.
    pub(crate) fn request(&self) -> (&str, &str) {
        (&self.task, &self.base_tree)
    }

    /// Borrows the unchanged decoded diff with its full digest.
    pub(crate) fn diff(&self) -> (&[u8], Digest) {
        (self.diff.as_bytes(), self.diff_digest)
    }

    /// Borrows literal inventory for patch reconciliation and the original
    /// departure strings for controller custody. Seat display uses excerpts.
    pub(crate) fn controller_declarations(&self) -> (&[Entry], &[String]) {
        (&self.inventory, &self.departures)
    }

    /// Renders one path excerpt per inventory entry, with its operation.
    pub(crate) fn inventory_excerpts(&self) -> impl Iterator<Item = (Operation, Excerpt)> + '_ {
        self.inventory
            .iter()
            .map(|entry| (entry.op, display::chunk(&mut entry.path.as_str())))
    }

    /// Renders one plain-text excerpt per departure, in frame order.
    pub(crate) fn departure_excerpts(&self) -> impl Iterator<Item = Excerpt> + '_ {
        self.departures
            .iter()
            .map(|line| display::chunk(&mut line.as_str()))
    }

    /// Renders every part of the diff in order. Seat delivery requires all
    /// parts and a plain-text renderer with markup and linkification off.
    pub(crate) fn diff_excerpts(&self) -> Vec<DiffExcerpt> {
        let mut chunks = Vec::new();
        let mut remaining = self.diff.as_str();
        while !remaining.is_empty() {
            chunks.push(display::chunk(&mut remaining));
        }
        let total = chunks.len();
        let lines = self.diff.split_terminator('\n').count();
        chunks
            .into_iter()
            .enumerate()
            .map(|(index, excerpt)| DiffExcerpt {
                part: index + 1,
                total,
                bytes: self.diff.len(),
                lines,
                digest: self.diff_digest,
                excerpt,
            })
            .collect()
    }
}

impl Attempt<'_> {
    /// Binds acquisition identity, task and base tree to the outstanding
    /// request. The controller provides the origin and owns the deadline.
    ///
    /// # Errors
    ///
    /// Returns a hold for malformed, mismatched, incomplete or over-limit input.
    pub(crate) fn handoff<'a>(
        &self,
        expected_origin: Origin<'a>,
        origin: Origin<'a>,
        expected: (&str, &str),
        reader: impl Read,
        stop: impl FnOnce(),
    ) -> Result<Handoff<'a>, Box<Hold<'a>>> {
        let (bytes, frame) = Self::capture(
            self.sha256,
            &self.clock,
            origin,
            reader,
            stop,
            origin.role.cap().min(Role::Handoff.cap()),
            None,
        )?;
        let hold = |reason| {
            Box::new(Hold {
                origin,
                reason,
                observed: Some(frame),
            })
        };
        if origin != expected_origin || origin.role != Role::Handoff {
            return Err(hold(Reason::Identity));
        }
        handoff::parse(&bytes, expected, |fields| {
            let handoff::Fields {
                task,
                base_tree,
                diff,
                inventory,
                departures,
            } = fields;
            let remaining = self.clock.remaining();
            if remaining.is_zero() {
                return Err(hold(Reason::Deadline));
            }
            let diff_digest =
                Digest::measure(self.sha256, diff.as_bytes(), remaining).map_err(|error| {
                    hold(
                        self.check_deadline()
                            .err()
                            .unwrap_or(Reason::Hash(error.kind())),
                    )
                })?;
            self.check_deadline().map_err(hold)?;
            Ok(Handoff {
                origin,
                frame,
                task: task.to_owned(),
                base_tree: base_tree.to_owned(),
                diff: diff.to_owned(),
                diff_digest,
                inventory,
                departures,
            })
        })
        .map_err(|refusal| {
            hold(match refusal {
                handoff::Refusal::Json(_) => Reason::Json,
                handoff::Refusal::Invalid(reason) => Reason::Invalid(reason),
            })
        })?
    }
}
