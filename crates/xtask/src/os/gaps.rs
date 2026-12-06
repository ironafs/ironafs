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

use super::binding::{EVIDENCE, OPERAND, SOURCE_RULE};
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
        row: "linux-clock",
        clause: "source_proof(clock_private_site)",
        reason: SOURCE_RULE,
        group: "linux",
    },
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
        row: "mem-wipe",
        clause: "source_proof(wipe_exclusive_slice_and_order)",
        reason: SOURCE_RULE,
        group: "all",
    },
    Gap {
        row: "unix-nodump",
        clause: "proof(dumpable_readback)",
        reason: EVIDENCE,
        group: "linux",
    },
    // TODO(#348): the operand predicates, the roles and the guarded
    // returns; each entry leaves as the operand check establishes it.
    Gap {
        row: "linux-clock",
        clause: "arg(clock_gettime, 0, one_of(CLOCK_BOOTTIME, CLOCK_MONOTONIC))",
        reason: OPERAND,
        group: "linux",
    },
    Gap {
        row: "linux-dontdump",
        clause: "arg(madvise, 1, eq(65536))",
        reason: OPERAND,
        group: "linux",
    },
    Gap {
        row: "linux-dontdump",
        clause: "arg(madvise, 2, eq(MADV_DONTDUMP))",
        reason: OPERAND,
        group: "linux",
    },
    Gap {
        row: "linux-fdpass",
        clause: "arg(recvmsg, 2, eq(MSG_CMSG_CLOEXEC))",
        reason: OPERAND,
        group: "linux_gnu",
    },
    Gap {
        row: "linux-fdpass",
        clause: "arg(sendmsg, 2, eq(MSG_NOSIGNAL))",
        reason: OPERAND,
        group: "linux_gnu",
    },
    Gap {
        row: "linux-fdpass",
        clause: "pointee(recvmsg, 1, type(msghdr))",
        reason: OPERAND,
        group: "linux_gnu",
    },
    Gap {
        row: "linux-fdpass",
        clause: "pointee(sendmsg, 1, type(msghdr))",
        reason: OPERAND,
        group: "linux_gnu",
    },
    Gap {
        row: "linux-fdpass",
        clause: "role(received_fd) in adopt(std::os::fd::OwnedFd::from_raw_fd, received_fd, \
                 std::os::fd::OwnedFd, reviewed(fdpass_message_and_adoption), \
                 1)",
        reason: OPERAND,
        group: "linux_gnu",
    },
    Gap {
        row: "linux-mount",
        clause: "arg(mount, 3, bits(MS_NOSUID, MS_NODEV))",
        reason: OPERAND,
        group: "linux",
    },
    Gap {
        row: "linux-mount",
        clause: "pointee(mount, 2, c_string(\"fuse\"))",
        reason: OPERAND,
        group: "linux",
    },
    Gap {
        row: "linux-peercred",
        clause: "arg(peer_credentials, 1, eq(SOL_SOCKET))",
        reason: OPERAND,
        group: "linux",
    },
    Gap {
        row: "linux-peercred",
        clause: "arg(peer_credentials, 2, eq(SO_PEERCRED))",
        reason: OPERAND,
        group: "linux",
    },
    Gap {
        row: "linux-peercred",
        clause: "arg(stream_type, 1, eq(SOL_SOCKET))",
        reason: OPERAND,
        group: "linux",
    },
    Gap {
        row: "linux-peercred",
        clause: "arg(stream_type, 2, eq(SO_TYPE))",
        reason: OPERAND,
        group: "linux",
    },
    Gap {
        row: "linux-peercred",
        clause: "pointee(peer_credentials, 3, type(ucred))",
        reason: OPERAND,
        group: "linux",
    },
    Gap {
        row: "linux-peercred",
        clause: "pointee(peer_credentials, 4, eq(size_of(ucred)))",
        reason: OPERAND,
        group: "linux",
    },
    Gap {
        row: "linux-peercred",
        clause: "pointee(stream_type, 3, type(core::ffi::c_int))",
        reason: OPERAND,
        group: "linux",
    },
    Gap {
        row: "linux-peercred",
        clause: "pointee(stream_type, 4, eq(size_of(core::ffi::c_int)))",
        reason: OPERAND,
        group: "linux",
    },
    Gap {
        row: "linux-peercred",
        clause: "role(peer_credentials) in call(getsockopt, peer_credentials, 1)",
        reason: OPERAND,
        group: "linux",
    },
    Gap {
        row: "linux-peercred",
        clause: "role(stream_type) in call(getsockopt, stream_type, 1)",
        reason: OPERAND,
        group: "linux",
    },
    Gap {
        row: "linux-random",
        clause: "arg(syscall, 0, eq(SYS_getrandom))",
        reason: OPERAND,
        group: "linux",
    },
    Gap {
        row: "linux-random",
        clause: "arg(syscall, 2, at_least(0))",
        reason: OPERAND,
        group: "linux",
    },
    Gap {
        row: "linux-random",
        clause: "arg(syscall, 2, at_most(256))",
        reason: OPERAND,
        group: "linux",
    },
    Gap {
        row: "linux-random",
        clause: "arg(syscall, 3, eq(0))",
        reason: OPERAND,
        group: "linux",
    },
    Gap {
        row: "linux-random",
        clause: "operand_type(syscall, every, core::ffi::c_long)",
        reason: OPERAND,
        group: "linux",
    },
    Gap {
        row: "linux-statvfs",
        clause: "pointee(fstatvfs, 1, type(statvfs))",
        reason: OPERAND,
        group: "linux",
    },
    Gap {
        row: "linux-udp6",
        clause: "arg(bind, 2, eq(size_of(sockaddr_in6)))",
        reason: OPERAND,
        group: "linux",
    },
    Gap {
        row: "linux-udp6",
        clause: "arg(setsockopt, 1, eq(IPPROTO_IPV6))",
        reason: OPERAND,
        group: "linux",
    },
    Gap {
        row: "linux-udp6",
        clause: "arg(setsockopt, 2, eq(IPV6_V6ONLY))",
        reason: OPERAND,
        group: "linux",
    },
    Gap {
        row: "linux-udp6",
        clause: "arg(setsockopt, 4, eq(size_of(core::ffi::c_int)))",
        reason: OPERAND,
        group: "linux",
    },
    Gap {
        row: "linux-udp6",
        clause: "arg(socket, 0, eq(AF_INET6))",
        reason: OPERAND,
        group: "linux",
    },
    Gap {
        row: "linux-udp6",
        clause: "arg(socket, 1, bits(SOCK_DGRAM, SOCK_CLOEXEC))",
        reason: OPERAND,
        group: "linux",
    },
    Gap {
        row: "linux-udp6",
        clause: "arg(socket, 2, eq(0))",
        reason: OPERAND,
        group: "linux",
    },
    Gap {
        row: "linux-udp6",
        clause: "guarded_return(socket, \
                 at_least(0)) in adopt(std::os::fd::OwnedFd::from_raw_fd, \
                 udp_socket, std::os::fd::OwnedFd, guarded_return(socket, \
                 at_least(0)), 1)",
        reason: OPERAND,
        group: "linux",
    },
    Gap {
        row: "linux-udp6",
        clause: "pointee(bind, 1, fields(sin6_family, AF_INET6, sin6_scope_id, 0))",
        reason: OPERAND,
        group: "linux",
    },
    Gap {
        row: "linux-udp6",
        clause: "pointee(bind, 1, type(sockaddr_in6))",
        reason: OPERAND,
        group: "linux",
    },
    Gap {
        row: "linux-udp6",
        clause: "pointee(setsockopt, 3, eq(1))",
        reason: OPERAND,
        group: "linux",
    },
    Gap {
        row: "linux-udp6",
        clause: "pointee(setsockopt, 3, type(core::ffi::c_int))",
        reason: OPERAND,
        group: "linux",
    },
    Gap {
        row: "linux-udp6",
        clause: "role(udp_socket) in adopt(std::os::fd::OwnedFd::from_raw_fd, udp_socket, \
                 std::os::fd::OwnedFd, guarded_return(socket, at_least(0)), 1)",
        reason: OPERAND,
        group: "linux",
    },
    Gap {
        row: "mem-wipe",
        clause: "arg(core::ptr::write_volatile, 1, eq(0))",
        reason: OPERAND,
        group: "all",
    },
    Gap {
        row: "mem-wipe",
        clause: "arg(core::sync::atomic::compiler_fence, 0, \
                 eq(core::sync::atomic::Ordering::SeqCst))",
        reason: OPERAND,
        group: "all",
    },
    Gap {
        row: "mem-wipe",
        clause: "operand_type(core::ptr::write_volatile, 1, u8)",
        reason: OPERAND,
        group: "all",
    },
    Gap {
        row: "unix-nodump",
        clause: "arg(get_dumpable, 0, eq(PR_GET_DUMPABLE))",
        reason: OPERAND,
        group: "linux",
    },
    Gap {
        row: "unix-nodump",
        clause: "arg(set_dumpable, 0, eq(PR_SET_DUMPABLE))",
        reason: OPERAND,
        group: "linux",
    },
    Gap {
        row: "unix-nodump",
        clause: "arg(set_dumpable, 1, eq(0))",
        reason: OPERAND,
        group: "linux",
    },
    Gap {
        row: "unix-nodump",
        clause: "arg(setrlimit, 0, eq(RLIMIT_CORE))",
        reason: OPERAND,
        group: "linux",
    },
    Gap {
        row: "unix-nodump",
        clause: "operand_type(get_dumpable, after(0), core::ffi::c_ulong)",
        reason: OPERAND,
        group: "linux",
    },
    Gap {
        row: "unix-nodump",
        clause: "operand_type(set_dumpable, after(0), core::ffi::c_ulong)",
        reason: OPERAND,
        group: "linux",
    },
    Gap {
        row: "unix-nodump",
        clause: "pointee(setrlimit, 1, fields(rlim_cur, 0, rlim_max, 0))",
        reason: OPERAND,
        group: "linux",
    },
    Gap {
        row: "unix-nodump",
        clause: "role(get_dumpable) in call(prctl, get_dumpable, 1)",
        reason: OPERAND,
        group: "linux",
    },
    Gap {
        row: "unix-nodump",
        clause: "role(set_dumpable) in call(prctl, set_dumpable, 1)",
        reason: OPERAND,
        group: "linux",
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
