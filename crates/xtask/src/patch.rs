// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Complete text-patch grammar and pre-apply blob reconstruction.

mod grammar;

#[cfg(test)]
mod tests;

use crate::{
    Error,
    intake::Clock,
    patch_text::{Operation, forbidden_text},
    quarantine::{Git, Kind, Mode, Oid},
};
pub(super) use grammar::Patch;
use grammar::{BLOB_BYTES, Refusal as GrammarRefusal};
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

impl From<GrammarRefusal> for Refusal {
    fn from(refusal: GrammarRefusal) -> Self {
        match refusal {
            GrammarRefusal::Grammar(reason) => Self::Grammar(reason),
            GrammarRefusal::Inventory => Self::Inventory,
            GrammarRefusal::Hunk => Self::Hunk,
            GrammarRefusal::BlobLimit => Self::BlobLimit,
        }
    }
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
                        .is_ok_and(|text| !text.chars().any(forbidden_text))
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
