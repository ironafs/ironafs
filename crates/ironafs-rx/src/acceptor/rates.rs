// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! First-read send allowance on the boot clock, independent of slots.

use core::{net::IpAddr, time::Duration};

use ironafs_time::BootInstant;

use super::service::REPLY_MAX;
use crate::packet::HEADER_SIZE;

pub(super) const SECOND: Duration = Duration::from_secs(1);
const ATTEMPTS: usize = 32;
const _: () = assert!(ATTEMPTS * (REPLY_MAX + HEADER_SIZE) == 14_976);

#[derive(Clone, Copy)]
pub(super) struct Attempt {
    pub ip: IpAddr,
    pub at: BootInstant,
    pub identity: bool,
    pub len: usize,
}

#[derive(Default)]
pub(super) struct Rates([Option<Attempt>; ATTEMPTS]);

impl Rates {
    pub(super) fn age(&mut self, now: BootInstant) {
        for entry in &mut self.0 {
            if entry.is_some_and(|old| {
                now.checked_duration_since(old.at)
                    .is_some_and(|age| age >= SECOND)
            }) {
                *entry = None;
            }
        }
    }

    /// At most one address per stamp needs storage.
    pub(super) fn vacancy(&mut self, next: Attempt) -> Option<&mut Option<Attempt>> {
        let mut peer_bytes = next.len;
        let mut peer = 0_u8;
        let mut vacant = None;
        for entry in &mut self.0 {
            if let Some(old) = entry {
                if old.ip == next.ip {
                    if old.identity && next.identity {
                        return None;
                    }
                    peer = peer.checked_add(1)?;
                    peer_bytes = peer_bytes.checked_add(old.len)?;
                }
            } else if vacant.is_none() {
                vacant = Some(entry);
            }
        }
        if peer >= 4 || peer_bytes > 552 {
            return None;
        }
        vacant
    }
}
