// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Full, mode-preserving quarantine tree walks.

use std::collections::{BTreeMap, btree_map::Entry};

use super::{
    Refusal,
    policy::{fold, parents},
};
use crate::{
    intake::frame::valid_path,
    quarantine::{Git, Mode, Oid},
};

pub(super) const ENTRIES: usize = 32_768;
pub(super) const LISTING: usize = 8 * 1024 * 1024;
// A recursive NUL listing has a six-digit mode, four-byte type and
// forty-digit ID, plus two spaces, a tab and the NUL.
const RECORD_OVERHEAD: usize = 54;

pub(super) type Aliases = BTreeMap<String, (String, bool)>;
pub(super) type Tree = BTreeMap<String, (Mode, Oid)>;

pub(super) fn read(git: &Git, root: &Oid, aliases: &mut Aliases) -> Result<Tree, Refusal> {
    read_with(root, aliases, ENTRIES, LISTING, |id, cap| {
        git.tree_entries(id, cap)
    })
}

fn read_with(
    root: &Oid,
    aliases: &mut Aliases,
    mut entries: usize,
    mut listing: usize,
    mut children_of: impl FnMut(&Oid, usize) -> Result<Vec<crate::quarantine::Entry>, crate::Error>,
) -> Result<Tree, Refusal> {
    let mut leaves = Tree::new();
    let mut pending = vec![(String::new(), root.clone())];
    while let Some((prefix, tree)) = pending.pop() {
        let children = children_of(&tree, listing).map_err(|error| match error {
            crate::Error::QuarantineObjectLimit => Refusal::TreeLimit,
            error => Refusal::Quarantine(error),
        })?;
        entries = entries
            .checked_sub(children.len())
            .ok_or(Refusal::TreeLimit)?;
        for entry in children {
            let part = std::str::from_utf8(&entry.path).map_err(|_| Refusal::TreePath)?;
            if !valid_path(part) {
                return Err(Refusal::TreePath);
            }
            let path = prefix.clone() + part;
            if !valid_path(&path) {
                return Err(Refusal::TreePath);
            }
            listing = listing
                .checked_sub(path.len() + RECORD_OVERHEAD)
                .ok_or(Refusal::TreeLimit)?;
            let directory = entry.mode == Mode::Directory;
            match aliases.entry(fold(&path)) {
                Entry::Occupied(prior) if conflicts(prior.get(), &path, directory) => {
                    return Err(Refusal::Alias);
                }
                Entry::Occupied(_) => {}
                Entry::Vacant(slot) => {
                    slot.insert((path.clone(), directory));
                }
            }
            match entry.mode {
                Mode::Directory => pending.push((path + "/", entry.id)),
                Mode::Regular | Mode::Executable => {
                    if leaves.insert(path, (entry.mode, entry.id)).is_some() {
                        return Err(Refusal::Alias);
                    }
                }
                Mode::Symlink | Mode::Gitlink => return Err(Refusal::TreeMode),
            }
        }
    }
    Ok(leaves)
}

/// Refuses an add that would alias a base path or change the kind of a prefix.
pub(super) fn check_add(path: &str, aliases: &Aliases) -> Result<(), Refusal> {
    for (part, directory) in parents(path)
        .map(|part| (part, true))
        .chain([(path, false)])
    {
        if aliases
            .get(&fold(part))
            .is_some_and(|prior| conflicts(prior, part, directory))
        {
            return Err(Refusal::Alias);
        }
    }
    Ok(())
}

fn conflicts(prior: &(String, bool), path: &str, directory: bool) -> bool {
    prior.0 != path || prior.1 != directory
}

#[cfg(test)]
mod tests;
