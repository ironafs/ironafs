// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Admission of parsed patches against a pinned base and brief.

mod policy;
#[cfg(test)]
mod tests;
mod tree;

use std::collections::BTreeSet;

use crate::{
    Error,
    intake::{
        Attempt, Digest, Fingerprint, PinnedDigest, Reason,
        frame::{Handoff, Operation},
    },
    patch::{self, Change, Patch, Reconstructed},
    quarantine::{Git, Kind, Mode, Oid},
};
use policy::Policy;
pub(super) use policy::Reviewed;
use tree::Tree;

/// The controller's outstanding request and exact approvals.
pub(super) struct Brief<'a> {
    pub(super) task: &'a str,
    pub(super) base: &'a Oid,
    pub(super) paths: &'a [&'a str],
    pub(super) revision: Option<PinnedDigest>,
}

/// Literal file delta with mode and identity on each present side.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct DeltaEntry {
    pub(super) path: String,
    pub(super) op: Operation,
    pub(super) old: Option<(Mode, Oid)>,
    pub(super) new: Option<(Mode, Oid)>,
}

/// An immutable, checked result for the controller's next transition.
#[derive(Debug)]
pub(super) struct Accepted {
    pub(super) task: String,
    pub(super) base: Oid,
    pub(super) tree: Oid,
    pub(super) delta: Vec<DeltaEntry>,
    pub(super) policy: Digest,
    pub(super) frame: Digest,
    pub(super) diff: Digest,
}

#[derive(Debug)]
pub(super) enum Refusal {
    Protected,
    Copy,
    Unresolved,
    Revision,
    ClosureDigest,
    ClosureData,
    Scope,
    Identity,
    TreePath,
    TreeMode,
    TreeLimit,
    Alias,
    Executable,
    Delta,
    Deadline,
    Hash(Reason),
    Patch(patch::Refusal),
    Quarantine(Error),
}

impl From<Refusal> for Error {
    fn from(error: Refusal) -> Self {
        let reason = match error {
            Refusal::Protected => "protected path",
            Refusal::Copy => "new blob matches a protected base blob",
            Refusal::Unresolved => "protected input closure is unresolved",
            Refusal::Revision => "policy revision differs from the brief",
            Refusal::ClosureDigest => "reviewed inventory digest differs",
            Refusal::ClosureData => "invalid reviewed inventory",
            Refusal::Scope => "path is outside the brief",
            Refusal::Identity => "handoff task or base differs from the brief",
            Refusal::TreePath => "tree contains a nonportable path",
            Refusal::TreeMode => "tree contains a symlink or gitlink",
            Refusal::TreeLimit => "tree walk exceeds its limit",
            Refusal::Alias => "tree path aliases or changes directory and leaf kind",
            Refusal::Executable => "executable entry changes",
            Refusal::Delta => "applied delta differs from the reconstructed patch",
            Refusal::Deadline | Refusal::Hash(Reason::Deadline) => "admission deadline expired",
            Refusal::Hash(_) => "policy digest measurement failed",
            Refusal::Patch(error) => return error.into(),
            Refusal::Quarantine(error) => return error,
        };
        Self::Rules {
            check: "patch admission",
            violations: vec![reason.into()],
        }
    }
}

/// Returns the revision to pin in the brief for a reviewed input inventory.
///
/// # Errors
///
/// Refuses unverified inventory bytes and expired or failed measurements.
pub(super) fn policy_revision(
    attempt: &Attempt<'_>,
    reviewed: Reviewed<'_>,
) -> Result<Digest, Refusal> {
    Ok(Policy::load(attempt, Some(reviewed))?.revision)
}

/// Checks the handoff and reconstructs its expected delta before applying the
/// original patch. The controller serializes all access to this scratch index.
///
/// # Errors
///
/// Refuses unresolved or mismatched inputs, budget expiry and any delta
/// disagreement. A refusal after staging discards the scratch index.
pub(super) fn admit(
    attempt: &Attempt<'_>,
    git: &Git,
    brief: &Brief<'_>,
    handoff: &Handoff<'_>,
    reviewed: Option<Reviewed<'_>>,
) -> Result<Accepted, Refusal> {
    admit_with(attempt, git, brief, handoff, reviewed, Git::apply_patch)
}

fn admit_with(
    attempt: &Attempt<'_>,
    git: &Git,
    brief: &Brief<'_>,
    handoff: &Handoff<'_>,
    reviewed: Option<Reviewed<'_>>,
    apply: impl FnOnce(&Git, &Reconstructed<'_>) -> Result<Oid, Error>,
) -> Result<Accepted, Refusal> {
    if attempt.clock().remaining().is_zero() {
        return Err(Refusal::Deadline);
    }
    let git = git.during(attempt.clock());
    let mut staged = false;
    let outcome = (|| {
        let Fingerprint::Full(frame) = handoff.record().1.fingerprint else {
            return Err(Refusal::Identity);
        };
        if handoff.request() != (brief.task, brief.base.as_str()) {
            return Err(Refusal::Identity);
        }
        let policy = Policy::load(attempt, reviewed)?;
        if !brief
            .revision
            .is_some_and(|pin| pin.matches(policy.revision))
        {
            return Err(Refusal::Revision);
        }
        let (diff, diff_digest) = handoff.diff();
        let patch = Patch::parse(diff, handoff.controller_declarations().0)
            .map_err(|refusal| Refusal::Patch(refusal.into()))?;
        let mut aliases = tree::Aliases::new();
        let base = tree::read(&git, brief.base, &mut aliases)?;
        let (ancestors, protected_ids) = policy.base_denials(&base);
        let authorize = |path: &str| {
            if policy.denies(path) || ancestors.contains(&policy::fold(path)) {
                Err(Refusal::Protected)
            } else if !brief.paths.contains(&path) {
                Err(Refusal::Scope)
            } else {
                Ok(())
            }
        };
        for (path, op) in patch.declarations() {
            authorize(path)?;
            if op == Operation::Add {
                tree::check_add(path, &aliases)?;
            }
            if base
                .get(path)
                .is_some_and(|(mode, _)| *mode == Mode::Executable)
            {
                return Err(Refusal::Executable);
            }
        }
        let prepared = patch
            .reconstruct(&git, attempt.clock(), |path| {
                base.get(path).map(|(mode, id)| (*mode, id))
            })
            .map_err(|error| match error {
                patch::Refusal::Deadline => Refusal::Deadline,
                error => Refusal::Patch(error),
            })?;
        if prepared
            .changes()
            .iter()
            .filter_map(|change| change.new.as_ref())
            .any(|(id, _)| protected_ids.contains(id.as_str()))
        {
            return Err(Refusal::Copy);
        }
        git.read_tree(brief.base, tree::ENTRIES)
            .map_err(Refusal::Quarantine)?;
        staged = true;
        let tree = apply(&git, &prepared).map_err(Refusal::Quarantine)?;
        let result = tree::read(&git, &tree, &mut aliases)?;
        let delta = compare(&git, &base, &result, prepared.into_changes(), authorize)?;
        Ok(Accepted {
            task: brief.task.to_owned(),
            base: brief.base.clone(),
            tree,
            delta,
            policy: policy.revision,
            frame,
            diff: diff_digest,
        })
    })();
    let outcome = if attempt.clock().remaining().is_zero() {
        Err(Refusal::Deadline)
    } else {
        outcome
    };
    if staged && outcome.is_err() {
        git.discard_index().map_err(Refusal::Quarantine)?;
    }
    outcome
}

fn compare(
    git: &Git,
    base: &Tree,
    result: &Tree,
    changes: Vec<Change<'_>>,
    authorize: impl Fn(&str) -> Result<(), Refusal>,
) -> Result<Vec<DeltaEntry>, Refusal> {
    let paths: BTreeSet<_> = base.keys().chain(result.keys()).collect();
    let mut expected = changes.into_iter();
    let mut delta = Vec::new();
    for path in paths {
        let (old, new) = (base.get(path), result.get(path));
        if old == new {
            continue;
        }
        authorize(path)?;
        if [old, new]
            .into_iter()
            .flatten()
            .any(|(mode, _)| *mode != Mode::Regular)
        {
            return Err(Refusal::Executable);
        }
        let op = match (old, new) {
            (None, Some(_)) => Operation::Add,
            (Some(_), None) => Operation::Delete,
            _ => Operation::Modify,
        };
        let change = expected.next().ok_or(Refusal::Delta)?;
        if (path.as_str(), op) != (change.path, change.op)
            || old.map(|(_, id)| id) != change.old.as_ref()
            || new.map(|(_, id)| id) != change.new.as_ref().map(|(id, _)| id)
        {
            return Err(Refusal::Delta);
        }
        if let Some((oid, bytes)) = change.new {
            let blob = git
                .read_object(&oid, bytes.len())
                .map_err(Refusal::Quarantine)?;
            if blob.kind != Kind::Blob || blob.bytes != bytes {
                return Err(Refusal::Delta);
            }
        }
        delta.push(DeltaEntry {
            path: path.clone(),
            op,
            old: old.cloned(),
            new: new.cloned(),
        });
    }
    if expected.next().is_some() {
        return Err(Refusal::Delta);
    }
    Ok(delta)
}
