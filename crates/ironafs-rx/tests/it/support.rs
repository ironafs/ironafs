// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Independent wire and time fixtures for Rx scripts.

use ironafs_rx::ServiceId;
use ironafs_time::{AwakeInstant, BootInstant, Doubt, Stamp, WallTime};

pub(super) fn stamp(ms: u64) -> Stamp {
    stamp_at(ms, ms)
}

/// The two clocks differ by the time asleep.
pub(super) fn stamp_at(boot: u64, awake: u64) -> Stamp {
    Stamp {
        boot: BootInstant::from_nanos(boot * 1_000_000),
        awake: AwakeInstant::from_nanos(awake * 1_000_000),
        wall: WallTime::UNIX_EPOCH,
        doubt: Doubt { boot: 0, awake: 0 },
        episodes: 0,
    }
}

/// Writes the fixture header and body without consulting the codec.
pub(super) fn datagram(
    words: [u32; 5],
    kind: u8,
    flags: u8,
    service: ServiceId,
    body: &[u8],
) -> Vec<u8> {
    let mut bytes = Vec::new();
    for word in words {
        bytes.extend(word.to_be_bytes());
    }
    bytes.extend([kind, flags, 0, 0, 0, 0]);
    bytes.extend(service.0.to_be_bytes());
    bytes.extend_from_slice(body);
    bytes
}
