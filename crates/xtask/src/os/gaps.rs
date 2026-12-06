// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The pinned list of what `check-os` does not yet establish on the
//! implemented rows (`binding::unchecked`): each clause, its reason and the
//! targets it is a gap on.
//!
//! The list is held equal to the gaps the check finds, both ways, on the
//! targets the run built: a gap the list does not hold fails (a new
//! obligation cannot slip in as a gap unseen), and an entry that is no
//! longer a gap fails (the list cannot rot). Changing the list is a change
//! of what the check proves, reviewed with the change that makes it.

use std::collections::{BTreeMap, BTreeSet};

use super::binding::{EVIDENCE, SOURCE_RULE};

#[cfg(test)]
mod tests;

/// One pinned gap.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Gap {
    pub(crate) row: &'static str,
    pub(crate) clause: &'static str,
    pub(crate) reason: &'static str,
    pub(crate) targets: &'static [&'static str],
}

const LINUX: &[&str] = &[
    "aarch64-unknown-linux-gnu",
    "aarch64-unknown-linux-musl",
    "x86_64-unknown-linux-gnu",
    "x86_64-unknown-linux-musl",
];

const LINUX_GNU: &[&str] = &["aarch64-unknown-linux-gnu", "x86_64-unknown-linux-gnu"];

const ALL: &[&str] = &[
    "aarch64-apple-darwin",
    "aarch64-pc-windows-msvc",
    "aarch64-unknown-linux-gnu",
    "aarch64-unknown-linux-musl",
    "x86_64-pc-windows-msvc",
    "x86_64-unknown-linux-gnu",
    "x86_64-unknown-linux-musl",
];

/// The gaps of the implemented rows.
// TODO(#180): each entry leaves with the check that establishes it.
pub(crate) const PINNED: &[Gap] = &[
    Gap {
        row: "linux-clock",
        clause: "source_proof(clock_private_site)",
        reason: SOURCE_RULE,
        targets: LINUX,
    },
    Gap {
        row: "linux-dontdump",
        clause: "proof(dontdump_owned_aligned_buffer)",
        reason: EVIDENCE,
        targets: LINUX,
    },
    Gap {
        row: "linux-fdpass",
        clause: "proof(fdpass_message_and_adoption)",
        reason: EVIDENCE,
        targets: LINUX_GNU,
    },
    Gap {
        row: "linux-fdpass",
        clause: "reviewed(fdpass_message_and_adoption) in adopt(std::os::fd::OwnedFd::from_raw_fd, \
                 received_fd, std::os::fd::OwnedFd, reviewed(fdpass_message_and_adoption), 1)",
        reason: EVIDENCE,
        targets: LINUX_GNU,
    },
    Gap {
        row: "linux-mount",
        clause: "proof(fuse_mount_options)",
        reason: EVIDENCE,
        targets: LINUX,
    },
    Gap {
        row: "linux-peercred",
        clause: "proof(linux_peercred_borrow_and_outputs)",
        reason: EVIDENCE,
        targets: LINUX,
    },
    Gap {
        row: "linux-random",
        clause: "proof(getrandom_buffer)",
        reason: EVIDENCE,
        targets: LINUX,
    },
    Gap {
        row: "linux-statvfs",
        clause: "proof(statvfs_chunk_store_descriptor)",
        reason: EVIDENCE,
        targets: LINUX,
    },
    Gap {
        row: "linux-udp6",
        clause: "proof(udp6_bound_and_owned)",
        reason: EVIDENCE,
        targets: LINUX,
    },
    Gap {
        row: "mem-wipe",
        clause: "source_proof(wipe_exclusive_slice_and_order)",
        reason: SOURCE_RULE,
        targets: ALL,
    },
    Gap {
        row: "unix-nodump",
        clause: "proof(dumpable_readback)",
        reason: EVIDENCE,
        targets: LINUX,
    },
];

/// The gaps found, by row, clause and reason, with their targets
/// (`os::unchecked`).
pub(crate) type Found = BTreeMap<(String, String, &'static str), Vec<String>>;

/// How the gaps `found` on the `built` targets depart from `pinned`, both
/// ways, one diagnostic per gap and target.
pub(crate) fn problems(found: &Found, pinned: &[Gap], built: &BTreeSet<&str>) -> Vec<String> {
    let mut problems = Vec::new();
    let pinned_on = |row: &str, clause: &str, reason: &str, target: &str| {
        pinned.iter().any(|gap| {
            gap.row == row
                && gap.clause == clause
                && gap.reason == reason
                && gap.targets.contains(&target)
        })
    };
    for ((row, clause, reason), targets) in found {
        for target in targets {
            if !pinned_on(row, clause, reason, target) {
                problems.push(format!(
                    "{target}: `{row}` has `{clause}` not yet checked ({reason}), which the pinned \
                     list of gaps does not hold: a new gap is a change of what check-os proves \
                     (os::gaps)"
                ));
            }
        }
    }
    for gap in pinned {
        for target in gap.targets.iter().filter(|target| built.contains(*target)) {
            let still = found
                .get(&(gap.row.to_owned(), gap.clause.to_owned(), gap.reason))
                .is_some_and(|targets| targets.iter().any(|found| found == target));
            if !still {
                problems.push(format!(
                    "{target}: the pinned list of gaps holds `{}` `{}` ({}), which is no longer a \
                     gap: remove it from os::gaps",
                    gap.row, gap.clause, gap.reason
                ));
            }
        }
    }
    problems
}
