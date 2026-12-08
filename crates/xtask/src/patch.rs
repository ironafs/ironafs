// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Complete text-patch grammar and pre-apply blob reconstruction.

mod grammar;

#[cfg(test)]
mod tests;

use std::collections::BTreeMap;

use crate::{
    Error,
    intake::{
        Clock, Reason,
        frame::{self, Entry, Operation},
    },
    quarantine::{Git, Kind, Mode, Oid},
};
use grammar::Section;

const BLOB_BYTES: usize = 512 * 1024;
const CHANGED_BYTES: usize = 8 * 1024 * 1024;

#[derive(Debug)]
pub(super) enum Refusal {
    Grammar(&'static str),
    Inventory,
    BaseEntry,
    BlobText,
    BlobLimit,
    Deadline,
    Hunk,
    Index,
    NoChange,
    Quarantine(Error),
}

impl From<Refusal> for Error {
    fn from(refusal: Refusal) -> Self {
        let reason = match refusal {
            Refusal::Grammar(reason) => reason,
            Refusal::Inventory => "patch sections differ from the inventory",
            Refusal::BaseEntry => "patch operation conflicts with the base entry",
            Refusal::BlobText => "changed base blob is not admitted text",
            Refusal::BlobLimit => "changed blobs exceed the byte limit",
            Refusal::Deadline => "patch reconstruction deadline expired",
            Refusal::Hunk => "hunk disagrees with exact old or new blob content",
            Refusal::Index => "index header disagrees with the blob identities",
            Refusal::NoChange => "modify section has no blob change",
            Refusal::Quarantine(error) => return error,
        };
        Self::Rules {
            check: "patch",
            violations: vec![reason.into()],
        }
    }
}

/// A complete parsed patch that agrees with the literal inventory.
#[derive(Debug)]
pub(super) struct Patch<'a> {
    diff: &'a [u8],
    sections: BTreeMap<&'a str, Section<'a>>,
}

/// Original patch bytes bound to a completed, deadline-checked reconstruction.
#[derive(Debug)]
pub(super) struct Reconstructed<'a> {
    diff: &'a [u8],
    changes: Vec<Change<'a>>,
}

impl<'a> Reconstructed<'a> {
    /// Borrows the bytes that were used to reconstruct the delta.
    pub(super) fn bytes(&self) -> &'a [u8] {
        self.diff
    }

    /// Borrows the expected changes in literal path order.
    pub(super) fn changes(&self) -> &[Change<'a>] {
        &self.changes
    }

    /// Releases the expected changes for result comparison.
    pub(super) fn into_changes(self) -> Vec<Change<'a>> {
        self.changes
    }
}

/// A reconstructed change. Every present side has regular (100644) mode.
#[derive(Debug)]
pub(super) struct Change<'a> {
    pub(super) path: &'a str,
    pub(super) op: Operation,
    pub(super) old: Option<Oid>,
    pub(super) new: Option<(Oid, Vec<u8>)>,
}

impl<'a> Patch<'a> {
    /// Parses the complete diff and reconciles its path/operation pairs.
    ///
    /// # Errors
    ///
    /// Refuses noncanonical grammar, resource limits and mismatched inventory.
    pub(super) fn parse(diff: &'a [u8], inventory: &[Entry]) -> Result<Self, Refusal> {
        if diff.len() > frame::DIFF_BYTES {
            return Err(Refusal::Grammar("diff bytes"));
        }
        let text = std::str::from_utf8(diff).map_err(|_| Refusal::Grammar("diff utf-8"))?;
        frame::validate_diff_text(text).map_err(|reason| match reason {
            Reason::Invalid(reason) => Refusal::Grammar(reason),
            _ => Refusal::Grammar("diff text"),
        })?;
        let sections = grammar::sections(text)?;
        let patch = Self { diff, sections };
        if !patch.declarations().eq(inventory
            .iter()
            .map(|entry| (entry.path.as_str(), entry.op)))
        {
            return Err(Refusal::Inventory);
        }
        Ok(patch)
    }

    /// Lists the checked path/operation pairs by literal path.
    pub(super) fn declarations(&self) -> impl Iterator<Item = (&'a str, Operation)> + '_ {
        self.sections
            .iter()
            .map(|(&path, section)| (path, section.op))
    }

    /// Reads affected old blobs and reconstructs their complete new content.
    /// The lookup must resolve literal paths in the verified, pinned base tree.
    ///
    /// # Errors
    ///
    /// Refuses inconsistent base entries, blob content, sizes and index headers.
    pub(super) fn reconstruct<'b>(
        &self,
        git: &Git,
        clock: &Clock,
        base_entry: impl Fn(&str) -> Option<(Mode, &'b Oid)>,
    ) -> Result<Reconstructed<'a>, Refusal> {
        if clock.remaining().is_zero() {
            return Err(Refusal::Deadline);
        }
        let changes = self.reconstruct_changes(&git.during(clock), base_entry);
        if clock.remaining().is_zero() {
            return Err(Refusal::Deadline);
        }
        Ok(Reconstructed {
            diff: self.diff,
            changes: changes?,
        })
    }

    fn reconstruct_changes<'b>(
        &self,
        git: &Git,
        base_entry: impl Fn(&str) -> Option<(Mode, &'b Oid)>,
    ) -> Result<Vec<Change<'a>>, Refusal> {
        let mut remaining = CHANGED_BYTES;
        let mut changes = Vec::with_capacity(self.sections.len());
        for (&path, section) in &self.sections {
            let (old, bytes) = match (section.op, base_entry(path)) {
                (Operation::Add, None) => (None, Vec::new()),
                (Operation::Modify | Operation::Delete, Some((Mode::Regular, id))) => {
                    let blob = git
                        .read_object(id, BLOB_BYTES.min(remaining))
                        .map_err(|error| match error {
                            Error::QuarantineObjectLimit => Refusal::BlobLimit,
                            error => Refusal::Quarantine(error),
                        })?;
                    if blob.kind != Kind::Blob {
                        return Err(Refusal::BaseEntry);
                    }
                    if !std::str::from_utf8(&blob.bytes)
                        .is_ok_and(|text| !text.chars().any(frame::forbidden_text))
                    {
                        return Err(Refusal::BlobText);
                    }
                    (Some(blob.id), blob.bytes)
                }
                _ => return Err(Refusal::BaseEntry),
            };
            remaining = remaining
                .checked_sub(bytes.len())
                .ok_or(Refusal::BlobLimit)?;
            let rebuilt = section.rebuild(&bytes, BLOB_BYTES.min(remaining))?;
            remaining = remaining
                .checked_sub(rebuilt.len())
                .ok_or(Refusal::BlobLimit)?;
            let new = if section.op == Operation::Delete {
                if !rebuilt.is_empty() {
                    return Err(Refusal::Hunk);
                }
                None
            } else {
                let id = git.hash_blob(&rebuilt).map_err(Refusal::Quarantine)?;
                Some((id, rebuilt))
            };
            let new_id = new.as_ref().map(|(id, _)| id);
            if let Some((declared_old, declared_new)) = &section.index
                && (declared_old.as_ref(), declared_new.as_ref()) != (old.as_ref(), new_id)
            {
                return Err(Refusal::Index);
            }
            if old.as_ref() == new_id {
                return Err(Refusal::NoChange);
            }
            changes.push(Change {
                path,
                op: section.op,
                old,
                new,
            });
        }
        Ok(changes)
    }
}
