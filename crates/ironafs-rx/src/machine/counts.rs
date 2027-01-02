// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Fixed accounting for unmatched sources and aggregate packet refusals.

use core::net::IpAddr;

use ironafs_time::AwakeInstant;

use crate::packet::DropReason;

/// Counts associated with one source address.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SourceCounts {
    /// Misses within the rate, across all seconds.
    pub unmatched: u64,
    /// Misses above the rate.
    pub over_rate: u64,
}

#[derive(Clone, Copy)]
struct Source {
    ip: IpAddr,
    second: u64,
    used: u8,
    counts: SourceCounts,
}

/// Cumulative run counters. Traffic never evicts source rows.
pub struct Counts {
    sources: [Option<Source>; 256],
    drops: [u64; DropReason::ReplyRefused as usize + 1],
    /// Opens that ran out of redraws.
    pub redraws: u64,
    /// Opens that reached the identity bound.
    pub bound: u64,
    /// Handed requests whose bracket missed the deadline or failed.
    pub late: u64,
    /// Request DATA 1 retransmission attempts made by the owner.
    pub request_retransmits: u64,
    /// Accepted packets with a different service identifier.
    pub service_mismatch: u64,
    /// Accepted packets with a different security class index.
    pub security_index_mismatch: u64,
}

impl Default for Counts {
    fn default() -> Self {
        Self {
            sources: [None; 256],
            drops: Default::default(),
            redraws: 0,
            bound: 0,
            late: 0,
            request_retransmits: 0,
            service_mismatch: 0,
            security_index_mismatch: 0,
        }
    }
}

impl Counts {
    /// Returns the aggregate count for this reason. For unmatched packets
    /// this counts sources that could not get a row.
    #[must_use]
    pub fn dropped(&self, reason: DropReason) -> u64 {
        self.drops.get(reason as usize).copied().unwrap_or_default()
    }

    /// Returns the unmatched and over-rate counts for a tracked address.
    #[must_use]
    pub fn source(&self, ip: IpAddr) -> Option<SourceCounts> {
        self.sources
            .iter()
            .flatten()
            .find(|row| row.ip == ip)
            .map(|row| row.counts)
    }

    pub(crate) fn drop_packet(&mut self, ip: IpAddr, now: AwakeInstant, reason: DropReason) {
        if reason == DropReason::Unmatched
            && let Some(slot) = self
                .sources
                .iter_mut()
                .find(|slot| slot.is_none_or(|row| row.ip == ip))
        {
            let second = now.as_nanos() / 1_000_000_000;
            let row = slot.get_or_insert(Source {
                ip,
                second,
                used: 0,
                counts: SourceCounts::default(),
            });
            if second > row.second {
                row.second = second;
                row.used = 0;
            }
            if row.used < 100 {
                row.used = row.used.saturating_add(1);
                row.counts.unmatched = row.counts.unmatched.saturating_add(1);
            } else {
                row.counts.over_rate = row.counts.over_rate.saturating_add(1);
            }
        } else if let Some(count) = self.drops.get_mut(reason as usize) {
            *count = count.saturating_add(1);
        }
    }

    pub(crate) fn mismatches(&mut self, service: bool, index: bool) {
        self.service_mismatch = self.service_mismatch.saturating_add(u64::from(service));
        self.security_index_mismatch = self
            .security_index_mismatch
            .saturating_add(u64::from(index));
    }
}

impl core::fmt::Debug for Counts {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        formatter.debug_struct("Counts").finish_non_exhaustive()
    }
}
