// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests for which mode bits cross the contract.

use super::Mode;
use crate::VfsError;

#[test]
fn mode_keeps_the_twelve_permission_and_set_id_bits() {
    for bits in [0, 0o644, 0o1777, 0o4755, 0o2755, 0o7777] {
        assert_eq!(Mode::new(bits).map(|mode| u32::from(mode.bits())), Ok(bits));
    }
}

#[test]
fn mode_refuses_any_bit_above_the_twelve() {
    // A regular file's type bit, each single bit above the twelve, and a
    // value that would fit the twelve if its high bits were dropped.
    for bits in [
        0o100_644,
        0o10_000,
        1 << 16,
        1 << 31,
        0x1_0000 | 0o644,
        u32::MAX,
    ] {
        assert_eq!(Mode::new(bits), Err(VfsError::OutOfRange), "{bits:o}");
    }
}
