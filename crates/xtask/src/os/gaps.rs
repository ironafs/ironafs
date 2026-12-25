// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The pinned list of what `check-os` does not yet establish on the
//! implemented rows (`binding::unchecked`): each clause, its reason and the
//! targets it is a gap on. The evidence and source rules are #343's; the
//! operand predicates, the roles and the guarded returns #348's.
//!
//! The list is held equal to the gaps the check finds, both ways, on the
//! targets the run built: a gap the list does not hold fails (a new
//! obligation cannot slip in as a gap unseen), and an entry that is no
//! longer a gap fails (the list cannot rot). Changing the list is a change
//! of what the check proves, reviewed with the change that makes it.

use std::collections::{BTreeMap, BTreeSet};

use super::binding::{EVIDENCE, OPERAND};
use super::contract::group;

#[cfg(test)]
mod tests;

/// One pinned gap: its targets are a group of ADR 0005 point 5.3
/// (`contract::group`), so the list names no triple the check does not use.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Gap {
    pub(crate) row: &'static str,
    pub(crate) clause: &'static str,
    pub(crate) reason: &'static str,
    pub(crate) group: &'static str,
}

impl Gap {
    /// The triples of the gap's group; none if it names no group.
    pub(crate) fn targets(&self) -> &'static [&'static str] {
        group(self.group).unwrap_or_default()
    }
}

/// The gaps of the implemented rows.
// TODO(#343): each entry leaves with the check that establishes it.
pub(crate) const PINNED: &[Gap] = &[
    Gap {
        row: "linux-dontdump",
        clause: "proof(dontdump_owned_aligned_buffer)",
        reason: EVIDENCE,
        group: "linux",
    },
    Gap {
        row: "linux-fdpass",
        clause: "proof(fdpass_message_and_adoption)",
        reason: EVIDENCE,
        group: "linux_gnu",
    },
    Gap {
        row: "linux-fdpass",
        clause: "reviewed(fdpass_message_and_adoption) in adopt(std::os::fd::OwnedFd::from_raw_fd, \
                 received_fd, std::os::fd::OwnedFd, reviewed(fdpass_message_and_adoption), 1)",
        reason: EVIDENCE,
        group: "linux_gnu",
    },
    Gap {
        row: "linux-mount",
        clause: "proof(fuse_mount_options)",
        reason: EVIDENCE,
        group: "linux",
    },
    Gap {
        row: "linux-peercred",
        clause: "proof(linux_peercred_borrow_and_outputs)",
        reason: EVIDENCE,
        group: "linux",
    },
    Gap {
        row: "linux-random",
        clause: "proof(getrandom_buffer)",
        reason: EVIDENCE,
        group: "linux",
    },
    Gap {
        row: "linux-rtnetlink",
        clause: "proof(netlink_bind_groups)",
        reason: EVIDENCE,
        group: "linux",
    },
    Gap {
        row: "linux-rtnetlink",
        clause: "proof(netlink_receive_and_truncation)",
        reason: EVIDENCE,
        group: "linux",
    },
    Gap {
        row: "linux-rtnetlink",
        clause: "proof(netlink_poll_roles)",
        reason: EVIDENCE,
        group: "linux",
    },
    Gap {
        row: "linux-rtnetlink",
        clause: "proof(netlink_descriptor_adoption)",
        reason: EVIDENCE,
        group: "linux",
    },
    Gap {
        row: "linux-statvfs",
        clause: "proof(statvfs_chunk_store_descriptor)",
        reason: EVIDENCE,
        group: "linux",
    },
    Gap {
        row: "linux-udp6",
        clause: "proof(udp6_bound_and_owned)",
        reason: EVIDENCE,
        group: "linux",
    },
    Gap {
        row: "unix-nodump",
        clause: "proof(dumpable_readback)",
        reason: EVIDENCE,
        group: "linux",
    },
    // TODO(#348): remove when the handoff evidence is current on both GNU targets.
    Gap {
        row: "linux-fdpass",
        clause: "role(received_fd) in adopt(std::os::fd::OwnedFd::from_raw_fd, received_fd, \
                 std::os::fd::OwnedFd, reviewed(fdpass_message_and_adoption), \
                 1)",
        reason: OPERAND,
        group: "linux_gnu",
    },
];

/// The gaps found, by row, clause and reason, with their targets
/// (`os::unchecked`).
pub(crate) type Found = BTreeMap<(String, String, &'static str), Vec<String>>;

/// How the gaps `found` on the `built` targets depart from `pinned`, both
/// ways, one diagnostic per gap and target.
pub(crate) fn problems(found: &Found, pinned: &[Gap], built: &BTreeSet<&str>) -> Vec<String> {
    let mut problems = Vec::new();
    // The list itself: each entry once, on a group of point 5.3.
    let mut entries = BTreeSet::new();
    for gap in pinned {
        if group(gap.group).is_none() {
            problems.push(format!(
                "the pinned list of gaps gives `{}` `{}` the targets `{}`, no group of ADR 0005 \
                 point 5.3",
                gap.row, gap.clause, gap.group
            ));
        }
        if !entries.insert((gap.row, gap.clause, gap.reason)) {
            problems.push(format!(
                "the pinned list of gaps holds `{}` `{}` ({}) twice",
                gap.row, gap.clause, gap.reason
            ));
        }
    }
    let pinned_on = |row: &str, clause: &str, reason: &str, target: &str| {
        pinned.iter().any(|gap| {
            gap.row == row
                && gap.clause == clause
                && gap.reason == reason
                && gap.targets().contains(&target)
        })
    };
    for ((row, clause, reason), targets) in found {
        let mut seen = BTreeSet::new();
        for target in targets {
            if !seen.insert(target) {
                problems.push(format!(
                    "{target}: `{row}` has `{clause}` not yet checked ({reason}) twice"
                ));
                continue;
            }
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
        for target in gap
            .targets()
            .iter()
            .filter(|target| built.contains(*target))
        {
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
